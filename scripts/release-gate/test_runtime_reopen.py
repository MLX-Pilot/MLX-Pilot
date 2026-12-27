"""Regression tests for the installed desktop readiness evidence."""
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch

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


class OfflineRuntimeTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.src = self.root / 'source'
        self.dest = self.root / 'result'
        self.executable = self.src / 'versions/0.30.7/ollama'
        self.executable.parent.mkdir(parents=True)
        self.executable.write_bytes(b'fake executable')
        self.active = {'version': '0.30.7', 'executable_relative_path': 'ollama',
                       'executable_sha256': hashlib.sha256(self.executable.read_bytes()).hexdigest()}
        (self.src / 'active.json').write_text(json.dumps(self.active))
        manifest = self.src / 'models/manifests/registry.ollama.ai/library/qwen3/0.6b'
        manifest.parent.mkdir(parents=True)
        digest = hashlib.sha256(b'test').hexdigest()
        item = {'digest': 'sha256:' + digest, 'size': 4}
        manifest.write_text(json.dumps({'config': item, 'layers': [item]}))
        self.blob = self.src / 'models/blobs' / ('sha256-' + digest)
        self.blob.parent.mkdir()
        self.blob.write_bytes(b'test')
        for name in ('process.json', 'runtime-state.json', 'logs', 'install.lock'):
            (self.src / name).write_text('private')

    def test_only_payload_is_copied_and_local_library_links_are_relocated(self):
        link = self.executable.parent / 'lib.dylib'
        try:
            link.symlink_to('ollama')
        except OSError as err:
            self.skipTest(str(err))
        runtime_reopen.copy_offline_runtime(self.src, self.dest, 'qwen3:0.6b')
        self.assertEqual({p.name for p in self.dest.iterdir()}, {'models', 'versions', 'active.json'})
        copied = self.dest / link.relative_to(self.src)
        self.assertEqual(copied.resolve(), self.dest / self.executable.relative_to(self.src))
        copied.write_bytes(b'changed')
        self.assertEqual(self.executable.read_bytes(), b'fake executable')

    def test_reject_external_absolute_or_traversing_symlinks(self):
        link = self.executable.parent / 'bad'
        for i, target in enumerate((self.executable, '../../../source/process.json')):
            try:
                link.symlink_to(target)
            except OSError as err:
                self.skipTest(str(err))
            with self.assertRaises(ValueError):
                runtime_reopen.copy_offline_runtime(self.src, self.root / f'bad-{i}', 'qwen3:0.6b')
            link.unlink()

    def test_reject_overlap_manifest_escape_and_corrupt_model_before_launch(self):
        with self.assertRaises(ValueError):
            runtime_reopen.copy_offline_runtime(self.src, self.src / 'nested', 'qwen3:0.6b')
        self.assertFalse((self.src / 'nested').exists())
        for path in ('../../process.json', str(self.executable)):
            with self.assertRaises(ValueError):
                runtime_reopen.offline_executable(self.src, dict(self.active, executable_relative_path=path))
        self.blob.write_bytes(b'bad!')
        with self.assertRaises(ValueError):
            runtime_reopen.copy_offline_runtime(self.src, self.dest, 'qwen3:0.6b')

    def run_gate(self, offline, second_answer='hello'):
        args = ['runtime-reopen.py', str(self.executable), str(self.dest)]
        if offline:
            args.extend(['--offline-runtime', str(self.src)])
        launches, activations, pulls = [], [], []

        def fake_app(cmd, env, **kwargs):
            launches.append(env.copy())
            self.assertEqual(env['APP_OLLAMA_AUTO_INSTALL'], 'false' if offline else 'true')
            base = 'http://' + env['APP_BIND_ADDR']
            Path(env['MLX_PILOT_DESKTOP_LOG']).write_text(record(base, launch_id=env['MLX_PILOT_DESKTOP_LAUNCH_ID']))
            runtime = Path(env['APP_OLLAMA_RUNTIME_ROOT'])
            self.assertFalse(runtime.is_relative_to(self.src))
            if not offline and len(launches) == 1:
                runtime_reopen.copy_offline_runtime(self.src, runtime, 'qwen3:0.6b')
            snapshot = dict(provider_ready=True, process_origin='managed', bytes_downloaded=0,
                            executable_path=str(runtime / 'versions/0.30.7/ollama'),
                            model_available=True, model_warmup_succeeded=True, selected_model='qwen3:0.6b')
            (runtime / 'runtime-state.json').write_text(json.dumps(snapshot))
            return Mock(**{'poll.return_value': None})

        def fake_request(base, route, body=None, timeout=None):
            if route == '/runtime/startup':
                live = len(launches) == len(activations)
                return dict(app_ready=True, ready=live, providers=[dict(provider='ollama', ready=live,
                            phase='ready' if live else 'idle')])
            if route == '/runtime/startup/retry':
                activations.append(body)
            elif route == '/api/pull':
                pulls.append(body)
                return {'status': 'success'}
            elif route == '/chat':
                return dict(provider='ollama', message=dict(content='ok' if len(launches) == 1 else second_answer))
            else:
                self.assertIn(route, ('/health', '/models', '/models/all', '/agent/providers'))
            return {}

        with patch.object(runtime_reopen.subprocess, 'Popen', side_effect=fake_app), \
                patch.object(runtime_reopen, 'request', side_effect=fake_request), \
                patch.object(sys, 'argv', args), patch('builtins.print'):
            runtime_reopen.main()
        self.assertEqual([a['install'] for a in activations], [not offline, False])
        self.assertEqual(len(pulls), 0 if offline else 1)
        report = json.loads((self.dest / 'report.json').read_bytes())
        self.assertEqual(report['status'], 'pass')
        self.assertEqual(len(report['launches']), 2)
        self.assertNotEqual(launches[0]['MLX_PILOT_DESKTOP_LAUNCH_ID'], launches[1]['MLX_PILOT_DESKTOP_LAUNCH_ID'])
        for launch in report['launches']:
            for key in ('webview_connected', 'daemon_ready', 'runtime_api_ready', 'inference_verified'):
                self.assertTrue(launch[key])
            self.assertTrue(launch['answer'].strip())

    def test_offline_uses_neither_install_nor_pull_on_either_launch(self):
        self.run_gate(True)
        self.assertEqual((self.src / 'runtime-state.json').read_text(), 'private')

    def test_default_still_installs_and_pulls_once(self):
        self.run_gate(False)

    def test_second_launch_requires_a_nonempty_answer(self):
        with self.assertRaisesRegex(AssertionError, 'non-empty'):
            self.run_gate(True, ' ')
        report = json.loads((self.dest / 'report.json').read_bytes())
        self.assertEqual(report['status'], 'fail')
        self.assertFalse(report['launches'][1]['inference_verified'])


if __name__ == '__main__':
    unittest.main()
