#!/usr/bin/env python3
"""Exercise managed Ollama installation and reuse through the installed desktop.

This test downloads the actual approved runtime on its first launch. It preserves
that state for a second launch and checks that the active installation is reused.
Use --model to also pull a small real model and request a response via the daemon.
"""
import argparse
import hashlib
from http.client import HTTPException
import json
import os
from pathlib import Path
import re
import socket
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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('evidence', type=Path)
    parser.add_argument('--model', default='qwen3:0.6b')
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    evidence = args.evidence.resolve()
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
    # These are the shipping defaults. The explicit assertion prevents the test
    # from silently inheriting the disabled-install setup of other QA scripts.
    env.update(APP_OLLAMA_AUTO_START='true', APP_OLLAMA_AUTO_INSTALL='true')
    results = {'status': 'fail', 'binary': str(binary), 'launches': []}
    manifest_before = None
    try:
        for attempt in (1, 2):
            daemon_base = f'http://127.0.0.1:{port()}'
            env['APP_BIND_ADDR'] = daemon_base.removeprefix('http://')
            desktop_log = evidence / f'desktop-{attempt}.log'
            env['MLX_PILOT_DESKTOP_LOG'] = str(desktop_log)
            launch_id = uuid4().hex
            env['MLX_PILOT_DESKTOP_LAUNCH_ID'] = launch_id
            current = {'attempt': attempt, 'phases': [], 'launch_id': launch_id,
                       'runtime_api_ready': False, 'webview_connected': False,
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
                    initial = activate(daemon_base, 'ollama', install=attempt == 1)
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
                    executable = runtime / 'versions' / active['version'] / active['executable_relative_path']
                    with executable.open('rb') as stream:
                        assert hashlib.file_digest(stream, 'sha256').hexdigest() == active['executable_sha256']
                    current.update(installed_version=active['version'], managed_runtime=True)
                    if attempt == 1:
                        manifest_before = {key: value for key, value in active.items() if key != 'validated_at_epoch_ms'}
                        print(f'Pulling model {args.model}', flush=True)
                        inference_request(ollama_base, '/api/pull', {'model': args.model, 'stream': False},
                                          current, 'model_pull', timeout=900)
                    else:
                        assert {key: value for key, value in active.items() if key != 'validated_at_epoch_ms'} == manifest_before, 'Reopen replaced the validated installation'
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
        results['status'] = 'pass'
    except Exception as error:
        results['error'] = str(error)
        raise
    finally:
        (evidence / 'report.json').write_text(json.dumps(results, indent=2, ensure_ascii=False) + '\n')
        print(json.dumps(results, ensure_ascii=False), flush=True)


if __name__ == '__main__':
    main()
