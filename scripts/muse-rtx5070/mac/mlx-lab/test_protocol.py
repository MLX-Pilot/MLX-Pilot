"""No model or MLX required. Synthetic protocol and child-process fixtures."""
import json
from pathlib import Path
import signal
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from routing import Messages, proposal, verified
from server import Native, events, validate


class FakeDecoder:
    def step(self, tok, token):
        return {
            1: " to=self", 2: "assistant", 3: " to=user", 4: "ok",
            5: " to=other", 6: "synthetic", 7: " ",
        }[token]


class FakeTokenizer:
    def token_to_id(self, text):
        return {"<|start|>": 10, "<|message|>": 11, "<|eom|>": 12}[text]


class Fake:
    def __init__(self, ids):
        self.ids = ids

    def generate(self, prompt, limit, stats):
        stats.update(peak_mlx_bytes=1024, kv_bytes=123, predicted_per_second=10)
        yield from self.ids


class Protocol(unittest.TestCase):
    def setUp(self):
        m = SimpleNamespace(DecodeStream=FakeDecoder)
        overlay = patch.dict(sys.modules, {"tokenizers.decoders": m})
        overlay.start()
        self.addCleanup(overlay.stop)

    def test_private_route_is_redacted(self):
        codes = [1, 11, 6, 12, 10, 2, 3, 11, 4, 200008]
        stream = list(events(Fake(codes), FakeTokenizer(), [], 24))
        self.assertNotIn("synthetic", json.dumps(stream))
        self.assertEqual(stream[0]["choices"][0]["delta"], {"reasoning_content": "*" * 9})
        self.assertEqual(stream[1]["choices"][0]["delta"], {"content": "ok"})
        end = stream[-1]
        self.assertEqual(end["usage"]["completion_tokens"], 10)
        self.assertEqual(end["usage"]["kv_bytes"], 123)
        self.assertEqual(end["usage"]["completion_tokens_details"],
                         dict(reasoning_tokens=1, visible_tokens=1))
        self.assertEqual(end["timings"]["cache_n"], 0)
        self.assertEqual(end["choices"][0]["finish_reason"], "stop")

    def test_partial_reasoning_is_not_an_answer(self):
        codes = [1, 11, 6]
        stream = list(events(Fake(codes), FakeTokenizer(), [], 3))
        self.assertEqual(stream[-1]["choices"][0]["finish_reason"], "length")
        self.assertNotIn("content", stream[0]["choices"][0]["delta"])
        self.assertEqual(stream[-1]["usage"]["completion_tokens_details"]["visible_tokens"], 0)

    def test_malformed_events_fail_closed(self):
        for ids in ([5, 11, 6], [6, 11], [1, 11, 10], [3, 11, 200008, 6], [3, 11, 4]):
            with self.subTest(ids=ids), self.assertRaises(ValueError):
                list(events(Fake(ids), FakeTokenizer(), [], 8))

    def test_rejects_unsupported_inputs(self):
        payload = dict(model="muse", temperature=0, stream=True, seed=42,
                       reasoning_effort="low", cache_prompt=False, max_tokens=50)
        validate(payload)
        for key, wrong in (("stream", False), ("max_tokens", -1), ("tools", [{}]),
                           ("reasoning_effort", "high"), ("cache_prompt", True)):
            with self.subTest(key=key), self.assertRaises(ValueError):
                validate({**payload, key: wrong})

    def test_lookup_prefix_and_correction(self):
        ids = [2, 3, 4, 5, 6, 7, 3, 4, 9, 2, 3, 4]
        self.assertEqual(proposal(ids, 3), [5, 6, 7])
        self.assertEqual(proposal([3, 4], 5), [])
        self.assertEqual(verified([5, 6, 7], [5, 0, 7, 7]), ([5, 0], 1))
        self.assertEqual(verified([5, 6, 7], [5, 6, 7, 8]), ([5, 6, 7, 8], 3))
        self.assertEqual(verified([200008], [200008, 7]), ([200008], 0))
        with self.assertRaises(ValueError):
            verified([1], [1])

    def test_native_stdio(self):
        original = signal.getsignal(signal.SIGTERM)
        self.addCleanup(signal.signal, signal.SIGTERM, original)
        with tempfile.TemporaryDirectory() as root:
            path = Path(root)
            binary = path / "worker"
            binary.write_text("""#!/usr/bin/env python3
import sys,json
print('{"ready":true}', flush=True)
for line in sys.stdin:
    request = json.loads(line)
    assert request == {"input_ids":[1, 2], "max_tokens":5}
    for token in [3,11,4,200008]:
        print(json.dumps({"token":token}), flush=True)
    print('{"done":true, "tokens":4, "peak_bytes":500}', flush=True)
""")
            binary.chmod(0o700)
            pid = path / "resident"
            engine = Native(SimpleNamespace(binary=binary, model=path, step=128,
                                            profile="native-fused-ssd", resident_pid=pid))
            try:
                self.assertEqual(int(pid.read_text()), engine.proc.pid)
                result = list(events(engine, FakeTokenizer(), [1, 2], 5))
                self.assertEqual(result[-1]["usage"]["peak_mlx_bytes"], 500)
            finally:
                engine.close()


if __name__ == "__main__":
    unittest.main()
