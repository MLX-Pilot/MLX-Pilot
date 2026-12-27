#!/usr/bin/env python3
"""Exercise managed Ollama installation and reuse through the installed desktop.

This test downloads the actual approved runtime on its first launch. It preserves
that state for a second launch and checks that the active installation is reused.
Use --model to select the test model. With --offline-runtime, both launches reuse
an isolated copy of an existing QA installation and model, without installing or pulling.
"""
import argparse
import hashlib
from http.client import HTTPException
import json
import os
from pathlib import Path
import re
import socket
import shutil
import subprocess
import time
from urllib.error import HTTPError
from urllib.request import Request, urlopen
from uuid import uuid4

MAX_ERROR_BYTES = 64 * 1024


def port():
    with socket.socket() as sock:
        sock.bind(('127.0.0.1', 0))
        return sock.getsockname()[1]


def request(base, route, body=None, timeout=10):
    data = None if body is None else json.dumps(body).encode()
    req = Request(base + route, data, {'Content-Type': 'application/json'})
    with urlopen(req, timeout=timeout) as response:
        return json.load(response)


def inference_request(base, route, body, current, stage, timeout):
    """Record the actual failure, never retry or substitute a different provider."""
    evidence = {'route': route, 'outcome': 'fail'}
    current.setdefault('inference', {})[stage] = evidence
    current['inference_verified'] = False
    started = time.monotonic()
    try:
        result = request(base, route, body, timeout=timeout)
        if stage == 'model_pull':
            if not isinstance(result, dict) or result.get('status') != 'success' or result.get('error'):
                raise AssertionError(f'Model pull did not succeed: {repr(result)[:1024]}')
        elif stage == 'chat':
            if not isinstance(result, dict):
                raise AssertionError('Chat did not return a JSON object')
            message = result.get('message')
            content = message.get('content') if isinstance(message, dict) else None
            if not isinstance(content, str) or not content.strip():
                raise AssertionError('Chat returned no non-empty answer')
            if result.get('provider') != 'ollama' or result.get('error'):
                raise AssertionError('Expected a successful response from Ollama')
            evidence.update(provider=result['provider'], model_id=result.get('model_id'))
            current['inference_verified'] = True
        else:
            raise ValueError(f'Unknown inference stage: {stage}')
        evidence['outcome'] = 'pass'
        return result
    except HTTPError as error:
        evidence['http_status'] = error.code
        # Keep bounded evidence, including the daemon's structured error body.
        try:
            with error:
                raw = error.read(MAX_ERROR_BYTES + 1)
            evidence['body_truncated'] = len(raw) > MAX_ERROR_BYTES
            evidence['body'] = raw[:MAX_ERROR_BYTES].decode('utf-8', errors='replace')
        except (OSError, HTTPException) as read_error:
            evidence['body_read_error'] = str(read_error)
        raise
    except Exception as error:
        evidence['error'] = str(error)
        raise
    finally:
        evidence['seconds'] = round(time.monotonic() - started, 3)


def stop(process):
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=15)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def webview_connected(log_text, daemon_base, launch_id):
    expected = {'event': 'webview_daemon_connected', 'endpoint': daemon_base, 'launch_id': launch_id}
    # The app may be writing the final line while the gate reads the file.
    for line in log_text.split('\n')[:-1]:
        match = re.fullmatch(r'[0-9]+ \[INFO\] event: (.+)', line)
        if not match:
            continue
        try:
            fields = json.loads(match[1], object_pairs_hook=tuple)
        except (ValueError, RecursionError):
            continue
        if isinstance(fields, tuple) and len(fields) == len(expected) and dict(fields) == expected:
            return True
    return False


def activate(base, provider, *, install=False):
    # A read-only client must not start any engine or trigger discovery.
    for route in ('/health', '/models', '/models/all', '/agent/providers'):
        request(base, route, timeout=30)
    initial = request(base, '/runtime/startup')
    assert initial['app_ready'] and not initial['ready'], initial
    assert all(p['phase'] == 'idle' and not p['ready'] for p in initial['providers']), initial
    request(base, '/runtime/startup/retry', {'provider': provider, 'install': install}, timeout=60)
    return initial


def manifest_identity(active):
    return {key: value for key, value in active.items() if key != 'validated_at_epoch_ms'}


def validate_tree(tree):
    # Ollama ships relative dylib links. Keep those inside this tree without
    # following links into unrelated user data or persisting absolute links.
    if tree.is_symlink() or not tree.is_dir() or getattr(tree, 'is_junction', lambda: False)():
        raise ValueError('Expected a regular runtime directory')
    for item in tree.rglob('*'):
        if item.is_symlink():
            link = item.readlink()
            if (link.anchor or '..' in link.parts or not item.resolve(strict=True).is_relative_to(tree)
                    or not item.is_file()):
                raise ValueError('Unsafe offline runtime link')
        elif getattr(item, 'is_junction', lambda: False)() or not (item.is_file() or item.is_dir()):
            raise ValueError('Unexpected offline runtime entry')


def offline_executable(runtime, active):
    version = active['version']
    relative = Path(active['executable_relative_path'])
    if (not re.fullmatch(r'[a-zA-Z0-9][a-zA-Z0-9.+_-]*', version)
            or relative.anchor or '..' in relative.parts):
        raise ValueError('Invalid offline runtime manifest')
    versions = runtime / 'versions'
    executable = (versions / version / relative).resolve(strict=True)
    if not executable.is_relative_to(versions / version) or not executable.is_file():
        raise ValueError('Expected a managed executable inside the copied version')
    with executable.open('rb') as stream:
        if hashlib.file_digest(stream, 'sha256').hexdigest() != active['executable_sha256']:
            raise ValueError('Offline executable digest mismatch')
    return executable


def copy_offline_runtime(source, runtime, model):
    source = source.resolve(strict=True)
    runtime = runtime.resolve()
    if runtime.is_relative_to(source):
        raise ValueError('Offline evidence must be outside the source directory')
    active = source / 'active.json'
    if active.is_symlink() or not active.is_file():
        raise ValueError('Expected a regular active.json')
    runtime.mkdir()
    shutil.copyfile(active, runtime / 'active.json')
    for name in ('versions', 'models'):
        validate_tree(source / name)
        shutil.copytree(source / name, runtime / name, symlinks=True)
        validate_tree(runtime / name)
    manifest = json.loads((runtime / 'active.json').read_bytes())
    offline_executable(runtime, manifest)

    verify_model(runtime, model)
    return manifest_identity(manifest)


def verify_model(runtime, model):
    # Check every referenced blob against both its declared size and its SHA-256.
    parts = model.split('/')
    name, _, tag = parts.pop().partition(':')
    if not parts:
        parts = ['registry.ollama.ai', 'library']
    elif len(parts) == 1:
        parts.insert(0, 'registry.ollama.ai')
    parts.extend([name, tag or 'latest'])
    if len(parts) != 4 or any(not re.fullmatch(r'[a-zA-Z0-9][a-zA-Z0-9._-]*', p) for p in parts):
        raise ValueError('Invalid local Ollama model name')
    store = runtime / 'models'
    raw = (store / 'manifests').joinpath(*parts).read_bytes()
    data = json.loads(raw)
    if not data['layers']:
        raise ValueError('Missing local Ollama model layers')
    for item in [data['config'], *data['layers']]:
        digest = item['digest']
        if not re.fullmatch('sha256:[0-9a-f]{64}', digest):
            raise ValueError('Invalid local model digest')
        blob = store / 'blobs' / digest.replace(':', '-')
        with blob.open('rb') as stream:
            if blob.stat().st_size != item['size'] or hashlib.file_digest(stream, 'sha256').hexdigest() != digest[7:]:
                raise ValueError('Incomplete or corrupted local model')
    return hashlib.sha256(raw).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('evidence', type=Path)
    parser.add_argument('--model', default='qwen3:0.6b')
    parser.add_argument('--offline-runtime', type=Path, help='existing managed Ollama QA directory with local model')
    parser.add_argument('--windows-upgrade', action='store_true', help='CI only: test the previous NSIS and upgrade')
    args = parser.parse_args()
    if args.windows_upgrade and args.offline_runtime:
        parser.error('The Windows upgrade test must bootstrap its own runtime')
    binary = args.binary.resolve(strict=not args.windows_upgrade)
    evidence = args.evidence.resolve()
    offline = args.offline_runtime is not None
    if offline and evidence.is_relative_to(args.offline_runtime.resolve(strict=True)):
        parser.error('Evidence must be outside the offline runtime')
    evidence.mkdir(parents=True, exist_ok=False)
    state = evidence / 'state'
    state.mkdir()
    runtime = state / 'ollama'
    ollama_base = f'http://127.0.0.1:{port()}'
    env = {**os.environ,
           'APP_SETTINGS_PATH': str(state / 'settings.json'),
           'APP_AGENT_WORKSPACE': str(state / 'workspace'),
           'APP_MODELS_DIR': str(state / 'models'),
           'APP_REMOTE_DOWNLOADS_DIR': str(state / 'downloads'),
           'APP_OLLAMA_RUNTIME_ROOT': str(runtime),
           'OLLAMA_MODELS': str(runtime / 'models'),
           'APP_OLLAMA_BASE_URL': ollama_base,
           'APP_LOCAL_PROVIDER': 'ollama',
           'APP_AGENT_PROVIDER': 'ollama',
           'APP_AGENT_MODEL': args.model,
           'XDG_DATA_HOME': str(state / 'data'),
           'XDG_CONFIG_HOME': str(state / 'config')}
    env.update(APP_OLLAMA_AUTO_START='true', APP_OLLAMA_AUTO_INSTALL='false' if offline else 'true')
    if offline:
        env.update(APP_LLAMACPP_AUTO_INSTALL='false', OLLAMA_NO_CLOUD='1', HOME=str(state), USERPROFILE=str(state))
    results = {'status': 'fail', 'binary': str(binary), 'offline_runtime': offline, 'launches': []}
    manifest_before = None
    try:
        if offline:
            manifest_before = copy_offline_runtime(args.offline_runtime, runtime, args.model)
        upgrade = None
        if args.windows_upgrade:
            from windows_upgrade import WindowsUpgrade
            upgrade = WindowsUpgrade(binary, evidence)
        for attempt in ((1, 2, 3) if upgrade else (1, 2)):
            if upgrade and attempt == 2:
                upgrade.install_candidate()
            daemon_base = f'http://127.0.0.1:{port()}'
            env['APP_BIND_ADDR'] = daemon_base.removeprefix('http://')
            desktop_log = evidence / f'desktop-{attempt}.log'
            env['MLX_PILOT_DESKTOP_LOG'] = str(desktop_log)
            launch_id = uuid4().hex
            env['MLX_PILOT_DESKTOP_LAUNCH_ID'] = launch_id
            current = {'attempt': attempt, 'phases': [], 'launch_id': launch_id,
                       'runtime_api_ready': False, 'daemon_ready': False, 'webview_connected': False,
                       'inference_verified': False, 'status': 'fail'}
            results['launches'].append(current)
            with (evidence / f'console-{attempt}.log').open('w') as log:
                app = subprocess.Popen([str(binary)], env=env, cwd=state, stdout=log, stderr=log)
                started = time.monotonic()
                try:
                    deadline = started + (1500 if attempt == 1 else 120)
                    while time.monotonic() < deadline:
                        assert app.poll() is None, f'Desktop exited with {app.returncode}'
                        if desktop_log.exists() and webview_connected(desktop_log.read_text(errors='replace'), daemon_base, launch_id):
                            current['webview_connected'] = True
                            break
                        time.sleep(.25)
                    else:
                        raise AssertionError('Native WebView did not connect to the embedded daemon')
                    current['interactive_seconds'] = round(time.monotonic() - started, 3)
                    initial = activate(daemon_base, 'ollama', install=not offline and attempt == 1)
                    current['daemon_ready'] = initial['app_ready'] is True
                    (evidence / f'startup-idle-{attempt}.json').write_text(json.dumps(initial, indent=2))
                    current['phases'].append('idle')
                    ready = False
                    while time.monotonic() < deadline:
                        assert app.poll() is None, f'Desktop exited with {app.returncode}'
                        try:
                            startup = request(daemon_base, '/runtime/startup')
                            (evidence / f'startup-{attempt}.json').write_text(json.dumps(startup, indent=2))
                            ollama = next(p for p in startup['providers'] if p['provider'] == 'ollama')
                            phase = ollama['phase']
                            if not current['phases'] or current['phases'][-1] != phase:
                                current['phases'].append(phase)
                                print(f'Launch {attempt}: {phase}', flush=True)
                            if offline and phase in ('downloading', 'installing'):
                                raise AssertionError('Offline runtime attempted installation')
                            if phase in ('failed', 'cancelled', 'install_required'):
                                raise AssertionError(ollama.get('error') or ollama)
                            ready = ollama['ready']
                            if ready:
                                break
                        except (OSError, ValueError):
                            pass
                        time.sleep(.5)
                    assert ready, 'Managed Ollama did not become ready before the QA deadline'
                    current['runtime_api_ready'] = True
                    current['ready_after_seconds'] = round(time.monotonic() - started, 2)
                    active = json.loads((runtime / 'active.json').read_text())
                    runtime_state = json.loads((runtime / 'runtime-state.json').read_text())
                    assert runtime_state['provider_ready'] and runtime_state['process_origin'] == 'managed'
                    if offline:
                        executable = offline_executable(runtime, active)
                        if (Path(runtime_state['executable_path']).resolve(strict=True) != executable
                                or runtime_state['bytes_downloaded'] != 0 or not current['daemon_ready']):
                            raise AssertionError('Expected the copied offline runtime and a ready daemon')
                    else:
                        executable = runtime / 'versions' / active['version'] / active['executable_relative_path']
                        with executable.open('rb') as stream:
                            assert hashlib.file_digest(stream, 'sha256').hexdigest() == active['executable_sha256']
                    current.update(installed_version=active['version'], managed_runtime=True)
                    if attempt == 1 and not offline:
                        manifest_before = manifest_identity(active)
                        print(f'Pulling model {args.model}', flush=True)
                        inference_request(ollama_base, '/api/pull', {'model': args.model, 'stream': False},
                                          current, 'model_pull', timeout=900)
                    else:
                        if manifest_identity(active) != manifest_before:
                            raise AssertionError('Reopen replaced the validated installation')
                        assert 'downloading' not in current['phases'] and 'installing' not in current['phases'], current
                        current['reused_active_manifest'] = True
                    answer = inference_request(daemon_base, '/chat', {
                        'model_id': f'ollama::{args.model}',
                        'messages': [{'role': 'user', 'content': 'Say hello in one short sentence. /no_think'}],
                        'options': {'temperature': 0, 'max_tokens': 128, 'thinking': False},
                    }, current, 'chat', timeout=180)
                    snapshot = json.loads((runtime / 'runtime-state.json').read_text())
                    assert snapshot['provider_ready'] and snapshot['model_available'] and snapshot['model_warmup_succeeded'], snapshot
                    assert snapshot['selected_model'] == args.model, snapshot
                    current['answer'] = answer['message']['content']
                    if upgrade:
                        if (answer['model_id'] != args.model or active['version'] != '0.30.7'
                                or Path(snapshot['executable_path']).resolve(strict=True) != offline_executable(runtime, active)
                                or (attempt > 1 and snapshot['bytes_downloaded'] != 0)):
                            raise AssertionError('Unexpected upgrade model or managed runtime')
                        upgrade.verify(request, daemon_base, runtime, verify_model(runtime, args.model), current)
                    current['status'] = 'pass'
                finally:
                    # The next launch overwrites runtime-state.json. Keep the
                    # model evidence for each launch even when /chat fails.
                    try:
                        snapshot = json.loads((runtime / 'runtime-state.json').read_text())
                        if isinstance(snapshot, dict) and current['runtime_api_ready']:
                            for key in ('selected_model', 'model_available', 'model_warmup_succeeded',
                                        'recovery_attempted', 'step'):
                                current[key] = snapshot.get(key)
                    except (OSError, ValueError):
                        pass
                    stop(app)
        if upgrade:
            upgrade.finish()
        results['status'] = 'pass'
    except Exception as error:
        results['error'] = str(error)
        raise
    finally:
        (evidence / 'report.json').write_text(json.dumps(results, indent=2, ensure_ascii=False) + '\n')
        print(json.dumps(results, ensure_ascii=False), flush=True)


if __name__ == '__main__':
    main()
