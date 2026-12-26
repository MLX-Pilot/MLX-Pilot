"""Checks for the Windows inference gate's evidence parser."""
import importlib.util
from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest

spec = importlib.util.spec_from_file_location(
    'desktop_inference', Path(__file__).with_name('desktop-inference.py'))
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)


class InferenceEvidence(unittest.TestCase):
    def test_webview_waits_for_one_page_only(self):
        page = object()
        context = SimpleNamespace(pages=[page])
        self.assertIs(gate.webview_page(context), page)
        context.pages.clear()

        def publish(event, timeout):
            self.assertEqual(event, 'page')
            self.assertGreater(timeout, 0)
            context.pages.append(page)

        context.wait_for_event = publish
        self.assertIs(gate.webview_page(context), page)
        context.pages.append(object())
        with self.assertRaises(ValueError):
            gate.webview_page(context)

    def test_failed_model_copy_cleans_only_its_profile(self):
        with TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            sentinel = root / 'keep.txt'
            sentinel.touch()
            args = SimpleNamespace(evidence=root, models=root / 'missing', llamacpp=False)
            with self.assertRaises(FileNotFoundError):
                with gate.profile(args, {}):
                    self.fail('Missing model accepted')
            self.assertEqual(list(root.iterdir()), [sentinel])

    def test_only_single_provider_alias_is_equivalent(self):
        payload = {'model_id': 'ollama::qwen3:0.6b', 'options': {'temperature': 0.2}}
        raw = dict(payload, model_id='qwen3:0.6b')
        self.assertEqual(gate.canonical(payload), raw)
        self.assertNotEqual(gate.canonical(payload), gate.canonical(dict(raw, options={})))
        for other in ('llama::qwen3:0.6b', 'ollama::qwen3:4b', 'ollama::ollama::qwen3:0.6b'):
            with self.assertRaises(AssertionError):
                gate.canonical(dict(payload, model_id=other))

    def test_llamacpp_profile_needs_no_ollama_and_preserves_source(self):
        with TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            source = root / 'local.gguf'
            source.write_bytes(b'GGUF test fixture')
            args = SimpleNamespace(evidence=root, gguf=source, llamacpp=True)
            with gate.profile(args, {}) as state:
                self.assertFalse((state / 'ollama').exists())
                self.assertEqual((state / 'models' / gate.GGUF).read_bytes(), source.read_bytes())
            self.assertTrue(source.exists())
            source.write_bytes(b'invalid')
            with self.assertRaises(ValueError):
                with gate.profile(args, {}):
                    self.fail('accepted a non-GGUF file')

    def test_complete_stream_required(self):
        chunk = {'event': 'answer_delta', 'delta': 'hello'}
        done = {'event': 'done', 'status': 'completed', 'generation_tps': 42}
        self.assertEqual(gate.details([chunk, chunk, done])['answer_deltas'], 2)
        for invalid in ([chunk, done], [chunk, chunk], [chunk, chunk, done, done], [chunk, chunk, {**done, 'generation_tps': 0}]):
            with self.assertRaises(AssertionError):
                gate.details(invalid)
        compat = {'event': 'done', 'status': 'completed', 'completion_tokens': 1, 'latency_ms': 5}
        self.assertEqual(gate.details([chunk, compat], streaming=False, compat=True)['answer'], 'hello')

    def test_distribution_uses_observations_only(self):
        rows = [{'speed': 10}, {'speed': 14}, {'speed': 12, 'unavailable': 0}]
        self.assertEqual(gate.summarize(rows), {
            'speed': {'median': 12, 'min': 10, 'max': 14, 'stdev': 2},
        })


if __name__ == '__main__':
    unittest.main()
