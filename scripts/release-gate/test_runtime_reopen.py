"""Regression tests for the installed desktop readiness evidence."""
import importlib.util
import io
import json
from pathlib import Path
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location(
    'runtime_reopen', Path(__file__).with_name('runtime-reopen.py'))
runtime_reopen = importlib.util.module_from_spec(spec)
spec.loader.exec_module(runtime_reopen)

BASE = 'http://127.0.0.1:1143'
LAUNCH = 'a' * 32


def record(endpoint=BASE, event='webview_daemon_connected', launch_id=LAUNCH):
    return '1778200000000 [INFO] event: ' + json.dumps({
        'event': event, 'endpoint': endpoint, 'launch_id': launch_id,
    }) + '\n'


class LinuxStartupTests(unittest.TestCase):
    def test_only_requested_model_starts_ollama(self):
        spec = importlib.util.spec_from_file_location(
            'linux_smoke', Path(__file__).with_name('linux-package-smoke.py'))
        smoke = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(smoke)

        def state(ready):
            return io.BytesIO(json.dumps({'daemon_ready': True, 'provider_ready': ready}).encode())

        with patch.object(smoke, 'urlopen', side_effect=[state(False), state(False),
                                                         io.BytesIO(b'{}'), state(True)]) as call:
            self.assertFalse(smoke.wait_for_runtime(BASE, None)['provider_ready'])
            self.assertEqual(call.call_count, 1)
            self.assertTrue(smoke.wait_for_runtime(BASE, 'qwen3:0.6b')['provider_ready'])
            request = call.call_args_list[2].args[0]
            self.assertEqual(request.full_url, BASE + '/runtime/startup/retry')
            self.assertEqual(json.loads(request.data), {'provider': 'ollama'})


class WebviewConnectionTests(unittest.TestCase):
    def test_structured_event_is_locale_independent(self):
        for message in ('Connected to', 'Conectado em', 'Conectado ao', '接続済み'):
            with self.subTest(message=message):
                log = f'1778200000000 [INFO] daemon: {message} {BASE}\n' + record()
                self.assertTrue(runtime_reopen.webview_connected(log, BASE, LAUNCH))

    def test_legacy_messages_are_not_evidence(self):
        for message in ('Connected to', 'Conectado em', 'Conectado ao'):
            with self.subTest(message=message):
                self.assertFalse(runtime_reopen.webview_connected(
                    f'1778200000000 [INFO] daemon: {message} {BASE}\n', BASE, LAUNCH))

    def test_endpoint_must_match_exactly(self):
        for endpoint in (BASE + '0', BASE + '/', BASE + '/health',
                         'http://127.0.0.1:11435', 'http://localhost:1143'):
            with self.subTest(endpoint=endpoint):
                self.assertFalse(runtime_reopen.webview_connected(record(endpoint), BASE, LAUNCH))

    def test_unrelated_or_malformed_events_are_rejected(self):
        for log in ('', record(event='daemon_ready'),
                    f'1778200000000 [INFO] embedded daemon binding to {BASE}\n',
                    '1778200000000 [INFO] event: {broken\n',
                    '1778200000000 [INFO] event: []\n',
                    '1778200000000 [INFO] event: {"event":"webview_daemon_connected"}\n',
                    record().replace('[INFO]', '[WARN]'),
                    record().replace('event: ', 'ui: event: '),
                    record().replace('"endpoint":', '"unexpected":'),
                    record().replace('"endpoint":', '"event": "wrong", "endpoint":'),
                    record().rstrip(),
                    record().rstrip() + ' unrelated\n'):
            with self.subTest(log=log):
                self.assertFalse(runtime_reopen.webview_connected(log, BASE, LAUNCH))

    def test_previous_launch_is_rejected_even_on_same_endpoint(self):
        old = record(launch_id='b' * 32)
        self.assertFalse(runtime_reopen.webview_connected(old, BASE, LAUNCH))
        self.assertTrue(runtime_reopen.webview_connected(old + record(), BASE, LAUNCH))

    def test_mixed_log_accepts_only_matching_event(self):
        log = record('http://127.0.0.1:11435') + '1 [INFO] event: {\n' + record()
        self.assertTrue(runtime_reopen.webview_connected(log, BASE, LAUNCH))


if __name__ == '__main__':
    unittest.main()
