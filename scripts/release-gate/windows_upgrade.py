"""Exercise a real in-place NSIS upgrade on a clean GitHub-hosted Windows VM."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

PREVIOUS = '0.2.0'
OLD_SETUP = '5d22f0de6021bdbb85bbad7fcede9f0a598a8bb9429136530231904a13905498'
OLD_DESKTOP = 'a2b57847577680622327b712bfeb2079238eec833c65d006b7a2e2e552ecca09'
UNINSTALL = r'Software\Microsoft\Windows\CurrentVersion\Uninstall\MLX Pilot'
PREFERENCES = {'llamacpp_context_size': 8192, 'catalog_search_limit': 13}
SESSION = f'Windows upgrade {PREVIOUS}'


def manual_profiles(state):
    # Use the Windows path identity and manual settings from strata-profile-bench.test.mjs.
    model = state / 'models' / 'Q3_K' / 'Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf'
    key = hashlib.sha256(('\\\\?\\' + str(model)).encode()).hexdigest()
    for context, strategy in ((4096, 'mtp'), (8192, 'dflash2')):
        folder = state / 'strata' / 'profiles' / f'{key}-{context}'
        profile = {'mtp': True, 'qwen4_mtp_mode': 'on', 'drafting': strategy,
                   'user_args': ['--prefill', '1024', '--vram-reserve-mib', '1536', '--spec', '3']}
        data = json.dumps(profile, separators=(',', ':')).encode() + b'\r\n'
        yield folder / 'strata-qwen4-35b-a3b-gsq-rco-q3_k.json', data


def check_hash(path, expected):
    with path.open('rb') as stream:
        if hashlib.file_digest(stream, 'sha256').hexdigest() != expected.lower():
            raise ValueError(f'Unexpected SHA-256 for {path.name}')


def registration():
    import winreg
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, UNINSTALL) as key:
            return (winreg.QueryValueEx(key, 'DisplayVersion')[0],
                    Path(winreg.QueryValueEx(key, 'InstallLocation')[0].strip('"')))
    except FileNotFoundError:
        return None


class WindowsUpgrade:
    def __init__(self, binary, evidence):
        if (not __debug__ or os.name != 'nt' or os.getenv('GITHUB_ACTIONS') != 'true'
                or os.getenv('RUNNER_ENVIRONMENT') != 'github-hosted'
                or os.getenv('RUNNER_OS') != 'Windows' or os.getenv('RUNNER_ARCH') != 'X64'):
            raise RuntimeError('This installation gate requires a GitHub-hosted Windows x64 VM')
        root = Path(os.environ['RUNNER_TEMP']).resolve(strict=True)
        if (binary != root / 'upgrade-app' / 'mlx-ollama-desktop.exe'
                or evidence != root / 'upgrade-evidence' or ' ' in str(root)
                or binary.parent.exists() or registration() is not None):
            raise RuntimeError('Expected a clean runner and isolated paths')
        version = os.environ['RELEASE_VERSION']
        if not re.fullmatch(r'[0-9]+\.[0-9]+\.[0-9]+', version) or version == PREVIOUS:
            raise ValueError('Invalid target version')
        self.binary = binary
        self.target = version
        self.setup = root / 'candidate' / f'MLX-Pilot-{version}-windows-x64-setup.exe'
        self.setup_hash = os.environ['SETUP_SHA256'].lower()
        self.desktop_hash = os.environ['DESKTOP_SHA256'].lower()
        self.launches = []
        self.report = evidence / 'upgrade.json'
        self.write('fail')
        check_hash(self.setup, self.setup_hash)
        previous = root / f'MLX-Pilot-{PREVIOUS}-windows-x64-setup.exe'
        check_hash(previous, OLD_SETUP)
        subprocess.run([previous, '/S', f'/D={binary.parent}'], check=True, timeout=240,
                       creationflags=subprocess.CREATE_NO_WINDOW)
        self.verify_install(PREVIOUS, OLD_DESKTOP)

    def write(self, status):
        summary = {'status': status, 'sha': os.environ['GITHUB_SHA'], 'from': PREVIOUS, 'to': self.target,
                   'previous_setup_sha256': OLD_SETUP, 'setup_sha256': self.setup_hash,
                   'launches': self.launches}
        self.report.write_text(json.dumps(summary, indent=2) + '\n', encoding='utf-8')

    def verify_install(self, version, expected):
        if registration() != (version, self.binary.parent):
            raise AssertionError('Unexpected registered version or installation directory')
        check_hash(self.binary, expected)

    def install_candidate(self):
        self.verify_install(PREVIOUS, OLD_DESKTOP)
        self.verify_profiles()
        check_hash(self.setup, self.setup_hash)
        # Let NSIS rediscover the previous installation, without supplying /D again.
        subprocess.run([self.setup, '/S', '/UPDATE'], check=True, timeout=240,
                       creationflags=subprocess.CREATE_NO_WINDOW)
        self.verify_install(self.target, self.desktop_hash)
        self.verify_profiles()

    def verify_profiles(self):
        for path, digest in self.profiles.items():
            check_hash(path, digest)

    def verify(self, request, base, runtime, model_sha, current):
        first = current['attempt'] == 1
        version, digest = (PREVIOUS, OLD_DESKTOP) if first else (self.target, self.desktop_hash)
        self.verify_install(version, digest)
        if first:
            request(base, '/config', {**request(base, '/config'), **PREFERENCES})
            self.profiles = {}
            for path, data in manual_profiles(runtime.parent):
                path.parent.mkdir(parents=True, exist_ok=True)
                with path.open('xb') as stream:
                    stream.write(data)
                self.profiles[path] = hashlib.sha256(data).hexdigest()
            self.session = request(base, '/agent/sessions', {'name': SESSION})['id']
            self.messages = [('user', 'Say hello in one short sentence. /no_think'),
                             ('assistant', current['answer'])]
            for role, content in self.messages:
                request(base, f'/agent/sessions/{self.session}/messages', {'role': role, 'content': content})
            self.model_sha = model_sha
        if model_sha != self.model_sha:
            raise AssertionError('Model manifest changed')
        self.verify_profiles()
        disk = json.loads((runtime.parent / 'settings.json').read_bytes())
        for config in (disk, request(base, '/config')):
            if any(config.get(k) != v for k, v in PREFERENCES.items()):
                raise AssertionError('Saved preferences changed')
        meta = next(row for row in request(base, '/agent/sessions') if row['id'] == self.session)
        messages = request(base, f'/agent/sessions/{self.session}/messages')
        if (meta['name'] != SESSION or meta['message_count'] != 2
                or [(m['role'], m['content']) for m in messages] != self.messages):
            raise AssertionError('Saved conversation changed')
        ids = [m['event_id'] for m in messages]
        if first:
            self.ids = ids
        if ids != self.ids or len(set(ids)) != 2 or not all(isinstance(i, int) for i in ids):
            raise AssertionError('Conversation event identifiers changed')
        self.launches.append({'version': version, 'desktop_sha256': digest,
                              'runtime': current['installed_version'], 'model_manifest_sha256': model_sha,
                              'settings_verified': True, 'history_verified': True,
                              'manual_profile_files_verified': len(self.profiles),
                              'webview_connected': current['webview_connected'],
                              'inference_verified': current['inference_verified'],
                              'model': current['inference']['chat']['model_id']})
        self.write('fail')

    def finish(self):
        if [item['version'] for item in self.launches] != [PREVIOUS, self.target, self.target]:
            raise AssertionError('Expected three successful launches')
        self.write('pass')
