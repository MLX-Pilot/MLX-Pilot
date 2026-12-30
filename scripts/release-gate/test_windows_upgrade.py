"""No registry writes, NSIS invocation, model download or live daemon in these tests."""
import hashlib
import importlib.util
import json
import os
from pathlib import Path, PureWindowsPath
import tempfile
import unittest
from unittest.mock import patch

from windows_upgrade import PREFERENCES, PREVIOUS, SESSION, WindowsUpgrade, check_hash, manual_profiles

spec = importlib.util.spec_from_file_location('runtime_reopen', Path(__file__).with_name('runtime-reopen.py'))
reopen = importlib.util.module_from_spec(spec)
spec.loader.exec_module(reopen)


class UpgradeTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        root = Path(directory.name)
        self.binary = root / 'app.exe'
        self.binary.write_bytes(b'desktop')
        self.settings = root / 'settings.json'
        self.runtime = root / 'ollama'
        self.messages = []
        self.prefs = {}
        self.gate = object.__new__(WindowsUpgrade)
        self.gate.target = '0.2.1'
        self.gate.desktop_hash = 'd' * 64
        self.gate.launches = []
        self.gate.setup_hash = 'e' * 64
        self.gate.report = root / 'upgrade.json'
        self.gate.binary = self.binary
        env = patch.dict(os.environ, GITHUB_SHA='f' * 40)
        env.start()
        self.addCleanup(env.stop)

    def api(self, base, route, body=None):
        if route == '/config':
            if body:
                self.prefs = body
                self.settings.write_text(json.dumps(body))
            return self.prefs
        if route == '/agent/sessions':
            if body:
                self.assertEqual(body['name'], SESSION)
                return {'id': 'fixture'}
            return [{'name': SESSION, 'id': 'fixture', 'message_count': len(self.messages)}]
        self.assertEqual(route, '/agent/sessions/fixture/messages')
        if body:
            self.messages.append({**body, 'event_id': len(self.messages) + 1})
        return self.messages

    def verify(self, attempt, model_sha='a' * 64):
        with patch.object(self.gate, 'verify_install'):
            self.gate.verify(self.api, '', self.runtime, model_sha, {
                'attempt': attempt, 'answer': 'fixture-answer', 'installed_version': '0.30.7',
                'inference': {'chat': {'model_id': 'qwen3:0.6b'}},
                'webview_connected': True, 'inference_verified': True})

    def test_rejects_non_ci_installation(self):
        with patch.dict(os.environ, GITHUB_ACTIONS='false'), patch('subprocess.run') as run:
            with self.assertRaises(RuntimeError):
                WindowsUpgrade(self.binary, self.runtime)
            run.assert_not_called()

    def test_profile_identity_matches_windows_engine_builder(self):
        state = PureWindowsPath('D:/a/_temp/upgrade-evidence/state')
        key = '2fc7ff97ca1378b83a34c3b953058add052da0db560668f3bd7b805e58316432'
        profiles = {path.parent.name: json.loads(data)['drafting'] for path, data in manual_profiles(state)}
        self.assertEqual(profiles, {key + '-4096': 'mtp', key + '-8192': 'dflash2'})

    def test_detects_manual_profile_overwrite_or_loss(self):
        self.verify(1)
        mtp, dflash = self.gate.profiles
        data = mtp.read_bytes()
        mtp.write_bytes(data.replace(b'1024', b'2048'))
        with self.assertRaisesRegex(ValueError, 'SHA-256'):
            self.verify(2)
        mtp.write_bytes(data)
        self.verify(2)
        dflash.unlink()
        with self.assertRaises(FileNotFoundError):
            self.verify(3)

    def test_checks_payload_and_registration(self):
        digest = hashlib.sha256(b'desktop').hexdigest()
        check_hash(self.binary, digest.upper())
        with self.assertRaises(ValueError):
            check_hash(self.binary, '0' * 64)
        with patch('windows_upgrade.registration', return_value=(PREVIOUS, self.binary.parent)):
            self.gate.verify_install(PREVIOUS, digest)
            with self.assertRaises(AssertionError):
                self.gate.verify_install(self.gate.target, digest)

    def test_requires_reopen_and_does_not_export_content(self):
        self.verify(1)
        self.verify(2)
        with self.assertRaises(AssertionError):
            self.gate.finish()
        self.verify(3)
        self.gate.finish()
        report = self.gate.report.read_text()
        self.assertEqual(json.loads(report)['status'], 'pass')
        self.assertNotIn('fixture-answer', report)

    def test_rejects_profile_history_and_model_changes(self):
        self.verify(1)
        with self.assertRaisesRegex(AssertionError, 'manifest'):
            self.verify(2, 'b' * 64)
        self.settings.write_text('{}')
        with self.assertRaisesRegex(AssertionError, 'preferences'):
            self.verify(2)
        self.settings.write_text(json.dumps(PREFERENCES))
        self.messages[0]['event_id'] = 7
        with self.assertRaisesRegex(AssertionError, 'identifiers'):
            self.verify(2)
        self.messages[1]['content'] = 'replacement'
        with self.assertRaisesRegex(AssertionError, 'conversation'):
            self.verify(2)

    def test_rejects_changed_model_bytes_with_same_length(self):
        model = self.runtime / 'models'
        meta = model / 'manifests/registry.ollama.ai/library/qwen3/0.6b'
        meta.parent.mkdir(parents=True)
        digest = hashlib.sha256(b'abc').hexdigest()
        item = {'digest': 'sha256:' + digest, 'size': 3}
        meta.write_text(json.dumps({'config': item, 'layers': [item]}))
        blob = model / 'blobs' / ('sha256-' + digest)
        blob.parent.mkdir()
        blob.write_bytes(b'abc')
        self.assertEqual(reopen.verify_model(self.runtime, 'qwen3:0.6b'), hashlib.sha256(meta.read_bytes()).hexdigest())
        blob.write_bytes(b'def')
        with self.assertRaises(ValueError):
            reopen.verify_model(self.runtime, 'qwen3:0.6b')
