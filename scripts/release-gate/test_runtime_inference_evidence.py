"""Regression coverage for inference evidence, using a local HTTP server."""
import importlib.util
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread
import unittest
from unittest.mock import patch
from urllib.error import HTTPError

spec = importlib.util.spec_from_file_location(
    'runtime_reopen', Path(__file__).with_name('runtime-reopen.py'))
gate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gate)


class StartupTests(unittest.TestCase):
    def test_explicit_activation_is_scoped_and_requires_idle(self):
        for phase in ('idle', 'ready'):
            state = {'app_ready': True, 'ready': False, 'providers': [{'phase': phase, 'ready': False}]}
            with patch.object(gate, 'request', return_value=state) as request:
                if phase == 'idle':
                    gate.activate('base', 'ollama')
                    request.assert_called_with('base', '/runtime/startup/retry',
                                               {'provider': 'ollama', 'install': False}, timeout=60)
                else:
                    with self.assertRaises(AssertionError):
                        gate.activate('base', 'ollama', install=True)
                    self.assertFalse(any('/retry' in c.args[1] for c in request.call_args_list))


class InferenceEvidenceTests(unittest.TestCase):
    def setUp(self):
        self.calls = []
        self.reply = (200, b'{"provider":"ollama","model_id":"tiny","message":{"content":"Hello"}}')
        owner = self

        class Handler(BaseHTTPRequestHandler):
            def do_POST(self):
                body = self.rfile.read(int(self.headers['Content-Length']))
                owner.calls.append((self.path, json.loads(body)))
                status, raw = owner.reply
                self.send_response(status)
                self.send_header('Content-Type', 'application/json')
                self.send_header('Content-Length', str(len(raw)))
                self.end_headers()
                self.wfile.write(raw)

            def log_message(self, *args):
                pass

        self.server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
        self.thread = Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()
        self.base = f'http://127.0.0.1:{self.server.server_port}'
        self.current = {'runtime_api_ready': True, 'inference_verified': False}

    def tearDown(self):
        self.server.shutdown()
        self.server.server_close()
        self.thread.join()

    def call(self, stage='chat', route='/chat'):
        return gate.inference_request(self.base, route, {'model_id': 'ollama::tiny'},
                                      self.current, stage, timeout=2)

    def test_503_preserves_body_and_is_never_retried(self):
        raw = b'{"error":"llama-server segmentation fault"}'
        self.reply = (503, raw)
        with self.assertRaises(HTTPError) as caught:
            self.call()
        self.assertEqual(caught.exception.code, 503)
        self.assertEqual(len(self.calls), 1)
        evidence = self.current['inference']['chat']
        self.assertEqual(evidence['http_status'], 503)
        self.assertEqual(evidence['body'], raw.decode())
        self.assertEqual(evidence['outcome'], 'fail')
        self.assertTrue(self.current['runtime_api_ready'])
        self.assertFalse(self.current['inference_verified'])

    def test_permanent_http_errors_never_retry(self):
        for status in (400, 404, 500, 504):
            with self.subTest(status=status):
                self.calls.clear()
                self.reply = (status, b'{"error":"permanent"}')
                with self.assertRaises(HTTPError):
                    self.call()
                self.assertEqual(len(self.calls), 1)
                self.assertEqual(self.current['inference']['chat']['http_status'], status)

    def test_successful_chat_records_answer_and_outcome(self):
        result = self.call()
        self.assertEqual(result['message']['content'], 'Hello')
        self.assertEqual(self.current['inference']['chat']['outcome'], 'pass')
        self.assertTrue(self.current['inference_verified'])
        self.assertEqual(self.current['inference']['chat']['model_id'], 'tiny')
        self.assertEqual(len(self.calls), 1)

    def test_empty_or_invalid_answer_is_not_success(self):
        for raw in (b'{"message":{"content":"  "}}', b'{}', b'[]', b'not json',
                    b'{"message":{"content":123}}',
                    b'{"provider":"other","message":{"content":"Hello"}}',
                    b'{"provider":"ollama","message":{"content":"Hello"},"error":"failed"}'):
            with self.subTest(raw=raw):
                self.calls.clear()
                self.reply = (200, raw)
                with self.assertRaises((ValueError, AssertionError)):
                    self.call()
                self.assertEqual(len(self.calls), 1)
                self.assertEqual(self.current['inference']['chat']['outcome'], 'fail')
                self.assertFalse(self.current['inference_verified'])

    def test_pull_must_report_success_and_does_not_imply_chat_success(self):
        self.reply = (200, b'{"status":"success"}')
        self.call('model_pull', '/api/pull')
        self.assertEqual(self.current['inference']['model_pull']['outcome'], 'pass')
        self.assertFalse(self.current['inference_verified'])
        self.reply = (200, b'{"status":"failed"}')
        with self.assertRaises(AssertionError):
            self.call('model_pull', '/api/pull')
        self.assertEqual(self.current['inference']['model_pull']['outcome'], 'fail')
        self.assertEqual(len(self.calls), 2)

    def test_large_non_json_error_is_bounded(self):
        self.reply = (503, b'x' * 70000)
        with self.assertRaises(HTTPError):
            self.call()
        evidence = self.current['inference']['chat']
        self.assertTrue(evidence['body_truncated'])
        self.assertEqual(len(evidence['body']), 65536)
        self.assertEqual(len(self.calls), 1)


if __name__ == '__main__':
    unittest.main()
