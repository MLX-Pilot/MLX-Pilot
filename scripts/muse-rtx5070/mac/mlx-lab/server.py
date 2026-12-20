#!/usr/bin/env python3
"""Local, one-request-at-a-time Muse adapter for the Rust benchmark."""
import argparse
import hashlib
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
from pathlib import Path
import signal
import subprocess
import sys

from routing import EOS, Messages

TEMPLATE_SHA = "ea996e9c9830d740c1527fbd51a3dd88ef2633bbfce9a6e969b2d617af5f5be3"
HERE = Path(__file__).resolve().parent
MEMORY = ("peak_mlx_bytes", "load_mlx_bytes", "kv_bytes", "draft_kv_bytes",
          "active_bytes", "cache_bytes", "offloaded_bytes", "requested_bytes",
          "projections_per_decode", "affine_matrices", "load_ms", "prefill_ms",
          "draft_ms", "verify_ms", "draft_n_raw", "n_verifications")


class Prompts:
    def __init__(self, model):
        from tokenizers import Tokenizer
        from transformers.utils.chat_template_utils import render_jinja_template
        self.render_jinja_template = render_jinja_template
        self.template = (model / "chat_template.jinja").read_text()
        if hashlib.sha256(self.template.encode()).hexdigest() != TEMPLATE_SHA:
            raise ValueError("Unexpected Muse template")
        self.tok = Tokenizer.from_file(str(model / "tokenizer.json"))
        suite = json.loads((HERE.parent / "suite.json").read_text())
        for row, expected in zip(suite["main"], [170, 185]):
            rendered = self.render([{"role": "user", "content": row["prompt"]}])
            actual = len(self.encode(rendered))
            if actual != expected:
                raise ValueError(f"Prompt length mismatch: {actual} vs {expected}")

    def encode(self, text):
        return self.tok.encode(text, add_special_tokens=False).ids

    def plain(self, text):
        # The single-threaded lab server never changes treatment of control
        # IDs for a model request. Restore the normal route for the template.
        previous = self.tok.encode_special_tokens
        try:
            self.tok.encode_special_tokens = True
            return self.encode(text)
        finally:
            self.tok.encode_special_tokens = previous

    def render(self, messages):
        if (not isinstance(messages, list) or len(messages) != 1
                or messages[0].get("role") != "user"
                or not isinstance(messages[0].get("content"), str)):
            raise ValueError("Expected one user message")
        rendered, _ = self.render_jinja_template(
            conversations=[messages], chat_template=self.template,
            add_generation_prompt=True, reasoning_effort="low",
            current_date="2026-12-19", bos_token="<|begin_of_text|>",
            eos_token="<|end_of_text|>")
        text = rendered[0]
        if not text.endswith("<|start|>assistant") or "Reasoning strength: 8." not in text:
            raise ValueError("Expected original Muse low template")
        return text


class Native:
    """This process only tokenizes and translates stdio, MLX lives in Rust/C++."""

    def __init__(self, args):
        cmd = [args.binary, args.model, "--stdio", "--batch", str(args.step)]
        if "fused" in args.profile:
            cmd += ["--fuse"]
        if "ssd" in args.profile:
            cmd += ["--ssd-embed"]
        if args.profile.endswith("dflash2"):
            cmd += ["--draft", args.draft, "--window", str(args.window), "--p-min", str(args.p_min)]
        self.proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        try:
            signal.signal(signal.SIGTERM, self.terminate)
            if args.resident_pid:
                with args.resident_pid.open("x") as f:
                    print(self.proc.pid, file=f)
            if not self.read().get("ready"):
                raise ValueError("Native server failed to load")
        except BaseException:
            self.close()
            raise

    def terminate(self, sig, frame):
        raise SystemExit(128 + sig)

    def read(self):
        line = self.proc.stdout.readline()
        if not line:
            raise RuntimeError("Native backend terminated")
        return json.loads(line)

    def generate(self, prompt, limit, stats):
        print(json.dumps(dict(input_ids=prompt, max_tokens=limit)), file=self.proc.stdin, flush=True)
        count = 0
        while True:
            row = self.read()
            if row.get("done"):
                if row["tokens"] != count:
                    raise ValueError("Bad native token count")
                for src, dst in [("prefill", "prompt_per_second"), ("decode", "predicted_per_second"),
                                 ("peak_bytes", "peak_mlx_bytes"), ("kv_bytes", "kv_bytes")]:
                    if row.get(src) is not None:
                        stats[dst] = row[src]
                for key in (*MEMORY, "draft_n", "draft_n_accepted"):
                    if row.get(key) is not None:
                        stats[key] = row[key]
                break
            count += 1
            yield row["token"]

    def close(self):
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()
        self.proc.stdin.close()
        self.proc.stdout.close()


def validate(payload):
    if (payload.get("model") != "muse" or payload.get("temperature") != 0
            or payload.get("stream") is not True or payload.get("seed") != 42
            or payload.get("reasoning_effort") != "low"
            or payload.get("cache_prompt") is not False or payload.get("tools")
            or type(payload.get("max_tokens")) is not int or payload["max_tokens"] < 1):
        raise ValueError("Unsupported request")


def events(engine, tok, ids, limit):
    parser = Messages(tok)
    stats = {}
    finished = False
    count = 0
    for token in engine.generate(ids, limit, stats):
        if type(token) is not int or token < 0 or count >= limit or finished:
            raise ValueError("Invalid generated token")
        count += 1
        finished = token in EOS
        delta = parser.push(token)
        if delta:
            yield {"choices": [{"delta": delta}]}
    if not finished and count != limit:
        raise ValueError("Truncated stream")
    usage = dict(prompt_tokens=len(ids), completion_tokens=count,
                 prompt_tokens_details={"cached_tokens": 0},
                 completion_tokens_details=dict(reasoning_tokens=parser.reasoning_tokens,
                                                visible_tokens=parser.visible_tokens))
    for field in MEMORY:
        if field in stats:
            usage[field] = stats.pop(field)
    yield dict(choices=[dict(delta={}, finish_reason="stop" if finished else "length")],
               usage=usage, timings=dict(stats, cache_n=0))


class Adapter(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def reply(self, status, obj):
        raw = json.dumps(obj).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def do_GET(self):
        self.reply(200 if self.path == "/health" else 404, {})

    def do_POST(self):
        prompts = self.server.prompts
        try:
            size = int(self.headers.get("Content-Length", 0))
            if not 0 < size <= 1_048_576:
                return self.reply(400, {})
            payload = json.loads(self.rfile.read(size))
            if self.path == "/tokenize":
                return self.reply(200, {"tokens": prompts.plain(payload["content"])})
            if self.path == "/apply-template":
                return self.reply(200, {"prompt": prompts.render(payload["messages"])})
            if self.path != "/v1/chat/completions":
                return self.reply(404, {})
            validate(payload)
            ids = prompts.encode(prompts.render(payload["messages"]))
            limit = payload["max_tokens"]
            if len(ids) + limit > 4096:
                return self.reply(400, {})
        except (ValueError, TypeError, KeyError, AttributeError):
            return self.reply(400, {})
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        try:
            for event in events(self.server.engine, prompts.tok, ids, limit):
                self.wfile.write(b"data: " + json.dumps(event).encode() + b"\n\n")
            self.wfile.write(b"data: [DONE]\n\n")
        except Exception as e:
            import traceback
            origin = traceback.extract_tb(e.__traceback__)[-1]
            print(f"Generation halted: {type(e).__name__} {Path(origin.filename).name}:{origin.lineno}",
                  file=sys.stderr, flush=True)
            raise SystemExit(2) from None


def main():
    os.umask(0o077)
    os.environ.update(HF_HUB_OFFLINE="1", TRANSFORMERS_OFFLINE="1", TOKENIZERS_PARALLELISM="false")
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--port", required=True, type=int)
    ap.add_argument("--model", required=True, type=Path)
    ap.add_argument("--binary", type=Path)
    ap.add_argument("--draft", type=Path)
    ap.add_argument("--p-min", type=float, default=0.4)
    ap.add_argument("--resident-pid", type=Path)
    ap.add_argument("--step", type=int, default=128)
    ap.add_argument("--window", type=int, default=3)
    ap.add_argument("--profile", default="baseline", choices=[
        "baseline", "fused", "kv8", "fused-kv8", "ring8", "fused-ring8",
        "serial", "fused-serial", "lookup", "fused-lookup", "dflash2", "fused-dflash2",
        "ssd", "fused-ssd", "ssd-dflash2", "fused-ssd-dflash2",
        "native", "native-fused", "native-ssd", "native-fused-ssd",
        "native-dflash2", "native-fused-dflash2", "native-ssd-dflash2", "native-fused-ssd-dflash2"])
    args = ap.parse_args()
    if not 1 <= args.step <= 512 or not 1 <= args.window <= 15 or not 0 <= args.p_min <= 1:
        ap.error("Bad step or speculative window")
    if args.profile.endswith("dflash2") != bool(args.draft):
        ap.error("Supply --draft only for DFlash2 profiles")
    if args.profile.startswith("native") != bool(args.binary):
        ap.error("Supply --binary only for native profiles")
    with HTTPServer(("127.0.0.1", args.port), Adapter, bind_and_activate=False) as server:
        server.server_bind()
        if args.binary:
            server.engine = Native(args)
        try:
            server.prompts = Prompts(args.model)
            if not args.binary:
                from engine import Engine
                server.engine = Engine(args)
            server.server_activate()
            server.serve_forever()
        finally:
            if args.binary:
                server.engine.close()


if __name__ == "__main__":
    main()
