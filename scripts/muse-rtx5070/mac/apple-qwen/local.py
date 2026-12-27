"""Loopback, single user message, no shared prefix cache, no tools."""
import json
from http.server import BaseHTTPRequestHandler, HTTPServer


def validate(body, model_id):
    messages = body.get("messages")
    options = body.get("chat_template_kwargs") or {}
    if not (body.get("model") == model_id and body.get("stream") is True
            and body.get("temperature") == 0 and body.get("seed", 42) == 42
            and options.get("enable_thinking") is False
            and options.get("reasoning_effort") == "off"
            and not body.get("tools")
            and isinstance(messages, list) and len(messages) == 1
            and isinstance(messages[0], dict) and set(messages[0]) == {"role", "content"}
            and messages[0]["role"] == "user" and isinstance(messages[0]["content"], str)
            and type(body.get("max_tokens")) is int and 1 <= body["max_tokens"] <= 3072):
        raise ValueError("unsupported request")


def serve(weights, port, model_id, grouped, staged=False):
    import mlx.core as mx
    import mlx_lm
    from mlx_lm.sample_utils import make_sampler
    from ngram import offload

    mx.set_cache_limit(256 * 1024**2)
    model, tokenizer = mlx_lm.load(str(weights), lazy=True)
    mapped = offload(model, weights, grouped=grouped)
    if staged:
        from staged import materialize
        materialize(model.parameters())
    else:
        mx.eval(model.parameters())
    sampler = make_sampler(temp=0)
    print("Q4_PLE", json.dumps({"mapped_bytes": mapped, "grouped": grouped}), flush=True)

    class Client(BaseHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def header(self, mime):
            self.send_response(200)
            self.send_header("Content-Type", mime)
            self.send_header("Connection", "close")
            self.end_headers()

        def do_GET(self):
            if self.path != "/health":
                return self.send_error(404)
            self.header("application/json")
            self.wfile.write(b'{"status":"ok"}')

        def event(self, row):
            self.wfile.write(b"data: " + json.dumps(row, allow_nan=False).encode() + b"\n\n")
            self.wfile.flush()

        def do_POST(self):
            if self.path != "/v1/chat/completions":
                return self.send_error(404)
            try:
                length = int(self.headers.get("Content-Length", "0"))
                if not 0 < length <= 1_000_000:
                    raise ValueError("invalid request size")
                data = json.loads(self.rfile.read(length))
                validate(data, model_id)
                limit = data["max_tokens"]
                prompt = tokenizer.apply_chat_template(
                    data["messages"], add_generation_prompt=True, enable_thinking=False,
                    reasoning_effort="off",
                )
                if (len(prompt) + limit > 4096 or
                        "Reasoning effort is set to off." not in tokenizer.decode(prompt)):
                    raise ValueError("context overflow or incorrect thinking mode")
            except (ValueError, TypeError, KeyError, AttributeError):
                return self.send_error(400)
            mx.reset_peak_memory()
            mx.random.seed(42)
            self.header("text/event-stream")
            for step in mlx_lm.stream_generate(model, tokenizer, prompt, max_tokens=limit,
                                               sampler=sampler, prefill_step_size=512):
                if step.text:
                    self.event({"choices": [{"delta": {"content": step.text}}]})
            stats = dict(
                prompt_tokens=step.prompt_tokens, completion_tokens=step.generation_tokens,
                generation_tokens_per_second=step.generation_tps,
                prompt_tokens_per_second=step.prompt_tps,
                prompt_tokens_details={"cached_tokens": 0},
                peak_mlx_bytes=mx.get_peak_memory(),
            )
            print("Q4_MLX", json.dumps(stats), flush=True)
            self.event({"choices": [{"delta": {}, "finish_reason": step.finish_reason}],
                        "usage": stats})
            self.wfile.write(b"data: [DONE]\n\n")
            self.wfile.flush()

    with HTTPServer(("127.0.0.1", port), Client) as http:
        http.serve_forever()
