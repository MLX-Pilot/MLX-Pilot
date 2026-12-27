#!/usr/bin/env python3
"""Windows release check. Requires playwright, psutil and a local model.

For a standalone Windows build, pass --llamacpp --gguf PATH without Ollama.

Use a fresh evidence directory per run. Only the isolated application's WebView2
receives a loopback debugging port. Never attach to a running user instance.
"""
import argparse
from contextlib import contextmanager
import ctypes
from ctypes import wintypes
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import time
from urllib.request import Request, urlopen
from urllib.error import HTTPError
from uuid import uuid4

spec = importlib.util.spec_from_file_location('runtime_reopen', Path(__file__).with_name('runtime-reopen.py'))
reopen = importlib.util.module_from_spec(spec)
spec.loader.exec_module(reopen)

PROMPT = 'List the integers from 1 through 48 in ascending order separated by commas. No other text. /no_think'
OLLAMA_ID = 'qwen3:0.6b'
MODEL = 'ollama::' + OLLAMA_ID
GGUF = 'qwen3-gate.gguf'
clock = time.perf_counter


def save(path, data):
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + '\n', encoding='utf-8')


def sha(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def copy_model(store, dest):
    manifest = Path('manifests/registry.ollama.ai/library/qwen3/0.6b')
    data = json.loads((store / manifest).read_bytes())
    (dest / manifest.parent).mkdir(parents=True)
    (dest / 'blobs').mkdir()
    shutil.copyfile(store / manifest, dest / manifest)
    for entry in [data['config'], *data['layers']]:
        digest = entry['digest'].removeprefix('sha256:')
        assert len(digest) == 64 and all(c in '0123456789abcdef' for c in digest)
        path = Path('blobs') / ('sha256-' + digest)
        shutil.copyfile(store / path, dest / path)
        assert sha(dest / path) == digest
    return data['layers'][0]['digest']


def window(pid):
    handles = []
    user = ctypes.windll.user32

    @ctypes.WINFUNCTYPE(ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p)
    def collect(hwnd, _):
        owner = ctypes.c_ulong()
        user.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user.IsWindowVisible(hwnd) and user.GetWindowTextLengthW(hwnd):
            handles.append(hwnd)
        return 1

    user.EnumWindows(collect, 0)
    assert len(handles) == 1, f'Expected one visible window owned by {pid}, got {len(handles)}'
    return handles[0]


def wait(test, seconds=45):
    deadline = clock() + seconds
    while clock() < deadline:
        try:
            result = test()
            if result:
                return result
        except (OSError, ValueError, psutil.NoSuchProcess):
            pass
        time.sleep(.15)
    raise TimeoutError(f'No result from {test} after {seconds} s')


def listen(pid, port):
    return any(c.status == 'LISTEN' and c.laddr == ('127.0.0.1', port)
               for c in psutil.Process(pid).net_connections('tcp'))


def webview_page(context):
    # The WebView2 debugging port can be ready before the first page exists.
    if not context.pages:
        context.wait_for_event('page', timeout=90000)
    page, = context.pages
    return page


@contextmanager
def launch(binary, runtime, folder, state, attempt, pw, run, llamacpp=False):
    log = folder / f'desktop-{attempt}.log'
    daemon, engine, cdp, llama = (reopen.port() for _ in range(4))
    assert len({daemon, engine, cdp, llama}) == 4
    base = f'http://127.0.0.1:{daemon}'
    server = f'http://127.0.0.1:{engine}'
    launch_id = uuid4().hex
    provider = 'llamacpp' if llamacpp else 'ollama'
    llama_url = f'http://127.0.0.1:{llama}'
    run.update(endpoint=base, launch_id=launch_id, engine=llama_url if llamacpp else server)
    env = {k: os.environ[k] for k in ('SystemRoot', 'PATH', 'WINDIR', 'ProgramFiles', 'ProgramFiles(x86)',
                                      'ProgramData', 'ComSpec', 'PATHEXT', 'NUMBER_OF_PROCESSORS',
                                      'SystemDrive', 'USERNAME', 'USERDOMAIN', 'ProgramW6432') if k in os.environ}
    env.update(USERPROFILE=str(state), HOME=str(state), LOCALAPPDATA=str(state / 'AppData/Local'),
               APPDATA=str(state / 'AppData/Roaming'), TEMP=str(state / 'tmp'), TMP=str(state / 'tmp'),
               APP_SETTINGS_PATH=str(state / 'settings.json'), APP_AGENT_WORKSPACE=str(state / 'workspace'),
               APP_MODELS_DIR=str(state / 'models'), APP_REMOTE_DOWNLOADS_DIR=str(state / 'downloads'),
               APP_BIND_ADDR=f'127.0.0.1:{daemon}', MLX_PILOT_DESKTOP_LOG=str(log),
               MLX_PILOT_DESKTOP_LAUNCH_ID=launch_id, APP_OLLAMA_RUNTIME_ROOT=str(state / 'ollama'),
               APP_OLLAMA_SYSTEM_EXECUTABLE=str(runtime), APP_OLLAMA_BASE_URL=server, OLLAMA_MODELS=str(state / 'ollama/models'), OLLAMA_NO_CLOUD='1',
               OLLAMA_CONTEXT_LENGTH='4096', OLLAMA_NUM_PARALLEL='1', APP_OLLAMA_AUTO_INSTALL='false',
               APP_OLLAMA_STARTUP_TIMEOUT_SECS='180',
               APP_OLLAMA_AUTO_START='false' if llamacpp else 'true', APP_MLX_AIRLLM_ENABLED='false',
               APP_LLAMACPP_AUTO_INSTALL='false', APP_LLAMACPP_AUTO_START='true' if llamacpp else 'false',
               APP_LLAMACPP_BASE_URL=llama_url, APP_LOCAL_PROVIDER=provider,
               APP_AGENT_PROVIDER=provider, APP_AGENT_MODEL=GGUF if llamacpp else OLLAMA_ID, APP_AGENT_AIRGAPPED='true',
               APP_HF_API_BASE='http://127.0.0.1:1', WEBVIEW2_USER_DATA_FOLDER=str(state / 'webview'),
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=(
                   f'--remote-debugging-port={cdp} --remote-debugging-address=127.0.0.1 '
                   '--disable-background-networking --disable-component-update'))
    if llamacpp:
        env.pop('APP_OLLAMA_SYSTEM_EXECUTABLE')
        env['APP_LLAMACPP_EXTRA_ARGS'] = '-np 1 --slots -lv 4'
    started = clock()
    with (folder / f'console-{attempt}.log').open('w') as log_file:
        app = subprocess.Popen([str(binary)], env=env, cwd=state, stdout=log_file, stderr=log_file)
    run['pid'] = app.pid
    process = psutil.Process(app.pid)
    browser = page = None
    try:
        wait(lambda: any(p.name() == 'msedgewebview2.exe' and listen(p.pid, cdp)
                         for p in process.children(recursive=True) if p.is_running()), 120)
        browser = pw.chromium.connect_over_cdp(f'http://127.0.0.1:{cdp}', timeout=90000)
        page = webview_page(browser.contexts[0])
        page.wait_for_url(lambda url: url.startswith(('http://tauri.localhost/', 'https://tauri.localhost/')),
                          wait_until='domcontentloaded', timeout=90000)
        print('Native page', page.url, flush=True)
        wait(lambda: log.exists() and reopen.webview_connected(log.read_text(errors='replace'), base, launch_id), 90)
        run['connected_ms'] = round((clock() - started) * 1000)
        assert listen(app.pid, daemon)
        run['webview_connected'] = True
        assert page.evaluate('window.__MLX_PILOT_DAEMON_URL__') == base
        run.update(webview=page.url, version=browser.version)
        page.on('pageerror', lambda e: run.setdefault('exceptions', []).append(str(e)))
        page.set_default_timeout(60000)
        page.locator('#splash').wait_for(state='hidden', timeout=120000)
        run['visible_ms'] = round((clock() - started) * 1000)
        startup_snapshot = reopen.request(base, '/runtime/startup')
        # Only older reference binaries lack the new idle lifecycle.
        if not llamacpp and not any(p.get('phase') == 'idle' for p in startup_snapshot['providers']) and 'install_path' not in startup_snapshot['providers'][0]:
            run['legacy_startup'] = True
        else:
            run['idle'] = reopen.activate(base, provider)
        startup = wait(lambda: ready(base, folder / f'startup-{attempt}.json', provider), 210)
        run['ready_ms'] = round((clock() - started) * 1000)
        if not llamacpp:
            assert startup['pid'] in [p.pid for p in process.children()] and listen(startup['pid'], engine)
        run['runtime'] = {k: startup.get(k) for k in ('provider','version','pid','process_origin','gpu_name','backend')}
        assert reopen.request(base, '/health')['provider_ready']
        if llamacpp:
            assert not (state / 'ollama/runtime-state.json').exists()
        assert reopen.request(base, '/config')['local_provider'] == provider
        save(folder / f'hardware-{attempt}.json', reopen.request(base, '/api/hwfit/system'))
        print('Native readiness', run, flush=True)
        page.screenshot(path=folder / f'home-{attempt}.png')
        # The catalog was read while idle. Reload the WebView after out-of-band activation.
        page.reload(wait_until='domcontentloaded')
        page.locator('#splash').wait_for(state='hidden', timeout=120000)
        page.locator('[data-panel=chat]').click()
        page.locator('#panel-chat.active').wait_for()
        toggle = page.locator('#web-search-toggle')
        if toggle.get_attribute('aria-pressed') == 'true' or 'active' in toggle.get_attribute('class').split():
            toggle.click()
        assert toggle.get_attribute('aria-pressed') != 'true' and 'active' not in toggle.get_attribute('class').split()
        stage = page.locator('.core-stage')
        if stage.is_visible():
            stage.hover(position={'x': 20, 'y': 20})
            run['core'] = stage.evaluate("""el => ({
                motion:document.documentElement.dataset.motion,
                roll:el.style.getPropertyValue('--roll'), pitch:el.style.getPropertyValue('--pitch')
            })""")
            if run['core']['motion'] == 'on':
                assert run['core']['roll'] and run['core']['pitch']
            page.screenshot(path=folder / f'core-{attempt}.png')
        page.locator('#model-trigger').click()
        expected = GGUF if llamacpp else OLLAMA_ID
        page.locator(f'#model-menu [data-model*="{expected}"]').first.wait_for()
        run['choices'] = page.locator('#model-menu [data-model]').evaluate_all('els => els.map(el => el.dataset.model)')
        run['catalog'] = [{k: m.get(k) for k in ('id', 'name', 'provider')} for m in reopen.request(base, '/models')]
        assert len(run['catalog']) == 1 and run['catalog'][0]['id'] == expected, run['catalog']
        if not llamacpp:
            assert run['catalog'][0]['provider'] == 'ollama'
        # The original UI also offered the qualified alias for a single provider.
        selected = MODEL if not llamacpp and MODEL in run['choices'] else expected
        model = page.locator(f'#model-menu [data-model="{selected}"]')
        page.screenshot(path=folder / f'model-{attempt}.png')
        run['selected'] = model.get_attribute('data-model')
        model.click()
        page.screenshot(path=folder / f'chat-{attempt}.png')
        yield page, process
    except Exception:
        if page and not page.is_closed():
            try:
                page.screenshot(path=folder / 'failure.png', timeout=10000)
            except Exception:
                pass
        raise
    finally:
        if app.poll() is None:
            children = process.children(recursive=True)
            try:
                if browser and browser.is_connected():
                    browser.close()
                ctypes.windll.user32.PostMessageW(window(app.pid), 0x10, 0, 0)
                app.wait(30)
                run['closed'] = app.returncode == 0
            finally:
                reopen.stop(app)
                _, alive = psutil.wait_procs(children, timeout=30)
                run['surviving_children'] = [p.name() for p in alive if p.is_running()]
                for child in alive:
                    if child.is_running() and child.name() in ('ollama.exe', 'llama-server.exe'):
                        child.terminate()
        run['ports_released'] = not any(c.status == 'LISTEN' and c.laddr.port in (daemon, engine, cdp, llama)
                                        for c in psutil.net_connections('tcp'))
    assert run.get('closed') and not run['surviving_children'] and run['ports_released'], run


def ready(base, target, name='ollama'):
    snapshot = reopen.request(base, '/runtime/startup')
    save(target, snapshot)
    provider = next(item for item in snapshot['providers'] if item['provider'] == name)
    assert provider['phase'] != 'failed', provider.get('error')
    return provider if provider['ready'] else None


def summarize(rows):
    summary = {}
    for key in rows[0]:
        values = [r[key] for r in rows if type(r.get(key)) in (float, int)]
        if len(values) == len(rows):
            summary[key] = dict(median=round(statistics.median(values), 3), min=min(values),
                                max=max(values), stdev=round(statistics.stdev(values), 3))
    return summary


def details(events, streaming=True, compat=False):
    chunks = [e['delta'] for e in events if e['event'] == 'answer_delta']
    assert len(chunks) >= (2 if streaming else 1) and ''.join(chunks).strip(), events[-1:]
    done = events[-1]
    assert sum(e['event'] in ('done', 'error') for e in events) == 1, events[-2:]
    assert done['event'] == 'done' and done['status'] == 'completed', done
    assert (done['completion_tokens'] > 0 and done['latency_ms'] > 0) if compat else done['generation_tps'] > 0, done
    return {**done, 'answer_deltas': len(chunks), 'answer': ''.join(chunks)}


def direct(base, payload):
    req = Request(base + '/chat/stream', json.dumps(payload).encode(), {'Content-Type': 'application/json'})
    start = clock()
    first = token = None
    events = []
    with urlopen(req, timeout=90) as res:
        for line in res:
            event = json.loads(line)
            if event['event'] in ('thinking_delta', 'answer_delta') and event['delta'].strip() and not token:
                token = clock()
            if event['event'] == 'answer_delta' and not first:
                first = clock()
            events.append(event)
    return dict(details(events), first_answer_ms=round((first - start) * 1000, 2), ttft_ms=round((token - start)*1000, 2),
                wall_ms=round((clock() - start) * 1000, 2))


def canonical(payload):
    assert payload['model_id'] in (MODEL, OLLAMA_ID), payload['model_id']
    return dict(payload, model_id=OLLAMA_ID)


def message(page, base, prompt, *, new=True, minimized=False, hwnd=None, model=MODEL):
    if new:
        page.locator('#btn-new-chat').click()
    page.locator('#chat-input').fill(prompt)
    n = page.locator('#chat-messages .msg-metrics').count()
    page.evaluate("""() => {
        const root = document.querySelector('#chat-messages');
        const stat = window.checkFrames = {times: [], start: 0, first: 0, changes: 0};
        const seen = root.querySelectorAll('.assistant-message').length;
        const observer = new MutationObserver(() => {
            const msg = root.querySelectorAll('.assistant-message')[seen];
            const content = msg?.querySelector('.msg-content');
            if (msg?.querySelector('.thinking-content')?.textContent.trim()) stat.token ||= performance.now();
            if (content?.textContent.trim() && !content.querySelector('.thinking-indicator')) {
                stat.first ||= performance.now();
                stat.token ||= stat.first;
                const {quality, motion} = document.documentElement.dataset;
                stat.render ||= {quality, motion, focus:document.hasFocus(), visible:!document.hidden};
                if (stat.text !== content.textContent) {
                    stat.text = content.textContent;
                    stat.changes++;
                }
            }
        });
        document.querySelector('#send-btn').addEventListener('click', () => {
            observer.observe(root,{childList:true,subtree:true,characterData:true});
            stat.start = performance.now();
            function frame(t) {
                stat.times.push(t);
                if (!stat.stop) requestAnimationFrame(frame);
            }
            requestAnimationFrame(frame);
        },{once:true, capture:true});
        stat.finish = () => { observer.disconnect(); stat.stop = true; };
    }""")
    with page.expect_response(lambda r: r.url == base + '/chat/stream' and r.request.method == 'POST',
                              timeout=60000) as response:
        page.locator('#send-btn').click()
    stream = response.value
    assert stream.ok, stream.status
    payload = stream.request.post_data_json
    assert payload['model_id'] in ((MODEL, OLLAMA_ID) if model == MODEL else (model,))
    assert payload['messages'][-1]['content'] == prompt, payload
    if minimized:
        ctypes.windll.user32.ShowWindow(hwnd, 6)
        assert ctypes.windll.user32.IsIconic(hwnd)
    try:
        events = [json.loads(line) for line in stream.body().splitlines() if line]
        row = details(events, streaming=prompt == PROMPT, compat=model != MODEL)
    finally:
        if minimized:
            ctypes.windll.user32.ShowWindow(hwnd, 9)
    page.locator('#chat-messages .msg-metrics').nth(n).wait_for(timeout=30000)
    stat = page.evaluate("""() => {
        const s = window.checkFrames;
        s.finish();
        return {times:s.times, changes:s.changes, first:s.first-s.start, ttft:s.token-s.start,
                wall:performance.now()-s.start, render:s.render};
    }""")
    times = stat['times']
    assert stat['first'] > 0 and stat['changes'], 'No visible answer'
    gaps = sorted(b-a for a,b in zip(times, times[1:]))
    row.update(first_answer_ms=round(stat['first'], 2), ttft_ms=round(stat['ttft'], 2), wall_ms=round(stat['wall'], 2),
               dom_changes=stat['changes'], frames=len(times), render=stat['render'])
    if gaps and not minimized:
        row.update(frame_p95_ms=round(gaps[int(.95 * len(gaps))], 2), frame_max_ms=round(max(gaps), 2))
    return row, payload

def prepare():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('evidence', type=Path)
    parser.add_argument('ollama', type=Path, nargs='?')
    parser.add_argument('models', type=Path, nargs='?')
    parser.add_argument('--gguf', type=Path, help='Use a local Qwen3 GGUF without an Ollama installation')
    parser.add_argument('--before', type=Path)
    parser.add_argument('--repetitions', type=int, default=5)
    parser.add_argument('--smoke', action='store_true', help='Exercise functionality without collecting a benchmark')
    parser.add_argument('--llamacpp', action='store_true', help='Run one completion with the bundled llama.cpp server')
    args = parser.parse_args()
    assert os.name == 'nt' and args.repetitions >= 3
    assert not args.llamacpp or not (args.before or args.smoke)
    args.binary = args.binary.resolve(strict=True)
    if args.gguf:
        if not args.llamacpp or args.ollama or args.models:
            parser.error('--gguf replaces both Ollama paths and requires --llamacpp')
        args.gguf = args.gguf.resolve(strict=True)
    else:
        if not args.ollama or not args.models:
            parser.error('provide both Ollama paths or --llamacpp --gguf PATH')
        args.ollama = args.ollama.resolve(strict=True)
    args.evidence = args.evidence.resolve()
    args.evidence.mkdir(parents=True, exist_ok=False)
    report = dict(status='FAIL', platform=platform.platform(), arch=platform.machine(),
                  model=GGUF if args.llamacpp else MODEL, quantization=None if args.gguf else 'Q4_K_M',
                  binary=str(args.binary), binary_sha256=sha(args.binary), ollama_sha256=sha(args.ollama) if args.ollama else None,
                  runs=[], samples={}, summaries={})
    return args, report


@contextmanager
def profile(args, report):
    state = args.evidence / 'state'
    state.mkdir()
    try:
        for directory in ('tmp', 'workspace', 'models', 'downloads', 'AppData/Local', 'AppData/Roaming'):
            (state / directory).mkdir(parents=True)
        if args.llamacpp and args.gguf:
            with args.gguf.open('rb') as source:
                if source.read(4) != b'GGUF':
                    raise ValueError('Not a GGUF model')
            report['model_digest'] = 'sha256:' + sha(args.gguf)
            shutil.copyfile(args.gguf, state / 'models' / GGUF)
            assert 'sha256:' + sha(state / 'models' / GGUF) == report['model_digest']
        else:
            report['model_digest'] = copy_model(args.models, state / 'ollama/models')
        if args.llamacpp and not args.gguf:
            blob = report['model_digest'].replace(':', '-')
            (state / 'models' / GGUF).hardlink_to(state / 'ollama/models/blobs' / blob)
        yield state
    finally:
        # Isolated profiles contain private keys generated by Ollama and WebView2 caches.
        if state.resolve() == args.evidence / 'state':
            shutil.rmtree(state)


def resources(root):
    cpu, rss = 0, 0
    by_name = {}
    for p in [root, *root.children(recursive=True)]:
        try:
            usage = p.cpu_times()
            cpu += usage.user + usage.system
            size, name = p.memory_info().rss, p.name()
            rss += size
            by_name[name] = by_name.get(name, 0) + size
        except psutil.NoSuchProcess:
            continue
    return clock(), cpu, rss, {name: round(value / 2**20, 2) for name, value in by_name.items()}


def gpu():
    try:
        lib = ctypes.CDLL('nvml.dll')
        device = ctypes.c_void_p()
        if lib.nvmlInit_v2() or lib.nvmlDeviceGetHandleByIndex_v2(0, ctypes.byref(device)):
            return None

        def read():
            workload = (ctypes.c_uint * 2)()
            memory = (ctypes.c_ulonglong * 3)()
            if lib.nvmlDeviceGetUtilizationRates(device, workload) or lib.nvmlDeviceGetMemoryInfo(device, memory):
                return {}
            return dict(gpu_pct=workload[0], vram_mib=round(memory[2] / 2**20, 2))

        return read
    except (OSError, AttributeError):
        return None


def bench(page, process, run, args, report):
    modes = ['adaptive', 'cinematic', 'performance'] if args.before else ['original']
    base = run['endpoint']
    hwnd = window(process.pid)
    read_gpu = gpu()
    start, cpu, _, _ = resources(process)
    page.wait_for_timeout(2000)
    end, total, rss, by_name = resources(process)
    report['idle'] = dict(cpu_pct=round((total-cpu)/(end-start)/psutil.cpu_count()*100, 2),
                          rss_mib=round(rss/2**20, 2), rss_by_exe_mib=by_name, **(read_gpu() if read_gpu else {}))
    for mode in [*modes, 'minimized', 'daemon']:
        print('Benchmark', mode, flush=True)
        if args.before:
            quality = page.locator('#visual-quality')
            if not quality.is_visible():
                page.locator('#sections-toggle').click()
                page.locator('[data-panel=settings]').click()
            quality.select_option(mode if mode in modes else 'adaptive')
            page.locator('[data-panel=chat]').click()
        samples = report['samples'][mode] = []
        for i in range(args.repetitions + 1):
            t, cpu, _, _ = resources(process)
            if mode == 'daemon':
                row = direct(base, report['payload'])
            else:
                row, payload = message(page, base, PROMPT, minimized=mode == 'minimized', hwnd=hwnd)
                assert payload == report.setdefault('payload', payload), 'Chat request changed'
                if args.before and mode in modes:
                    render = row['render']
                    assert render['quality'] == mode, render
                    if mode != 'cinematic':
                        assert render['motion'] == 'off', render
                    elif render['motion'] != 'on':
                        report['cinematic_paused'] = True
            gpu_sample = read_gpu() if read_gpu else {}
            end, total, rss, by_name = resources(process)
            row.update(cpu_pct=round((total-cpu)/(end-t)/psutil.cpu_count()*100, 2),
                       rss_mib=round(rss/2**20, 2), rss_by_exe_mib=by_name, **gpu_sample)
            print(mode, i, row['generation_tps'], row['wall_ms'], flush=True)
            if i == 0:
                report.setdefault('warm_up', {})[mode] = row
                if 'loaded' not in report:
                    loaded, = reopen.request(run['engine'], '/api/ps')['models']
                    report['loaded'] = {k: loaded.get(k) for k in
                                        ('name', 'digest', 'size', 'size_vram', 'context_length', 'details')}
                    assert loaded['name'] == OLLAMA_ID
                    assert loaded['details']['quantization_level'] == report['quantization']
                    assert loaded['context_length'] == 4096
            else:
                samples.append(row)
        report['summaries'][mode] = summarize(samples)
        save(args.evidence / 'report.json', report)
        if mode in modes:
            page.screenshot(path=args.evidence / f'chat-{mode}.png')


def scenarios(page, folder, run, process):
    base = run['endpoint']
    trace = run['functional'] = {}
    first, _ = message(page, base, 'Remember the word ORBIT. Say only ORBIT. /no_think')
    second, payload = message(page, base, 'Repeat my previous word. /no_think', new=False)
    assert len(payload['messages']) == 3 and 'ORBIT' in payload['messages'][0]['content']
    assert payload['messages'][1]['content'].strip() == first['answer'].strip()
    trace.update(memory=second, context_messages=3)
    page.locator('#btn-new-chat').click()
    page.locator('#chat-input').fill('Write a detailed numbered list of 500 large cities including their country and region. /no_think')
    with page.expect_event('requestfailed', predicate=lambda r: r.url == base + '/chat/stream', timeout=30000) as failed:
        page.locator('#send-btn').click()
        page.wait_for_function("document.querySelector('#chat-messages .assistant-message .msg-content')?.innerText.length > 40")
        page.screenshot(path=folder / 'stream.png')
        if page.locator('#stop-chat').count():
            hwnd = window(process.pid)
            rect = wintypes.RECT()
            user = ctypes.windll.user32
            assert user.GetWindowRect(hwnd, ctypes.byref(rect))
            assert user.SetWindowPos(hwnd, 0, 0, 0, 1040, 700, 6)
            try:
                page.locator('#sections-toggle').click()
                page.locator('[data-panel=settings]').click()
                page.locator('#visual-quality').select_option('performance')
                page.locator('[data-panel=chat]').click()
                trace['resize_during_generation'] = page.evaluate('[innerWidth,innerHeight]')
                page.screenshot(path=folder / 'stream-small.png')
            finally:
                assert user.SetWindowPos(hwnd, 0, 0, 0, rect.right-rect.left, rect.bottom-rect.top, 6)
            page.locator('#stop-chat').click()
        else:
            page.keyboard.press('Control+.')
    trace['aborted'] = failed.value.failure
    def interrupted():
        for session in reopen.request(base, '/agent/sessions'):
            messages = reopen.request(base, '/agent/sessions/' + session['id'])
            if any((m.get('metadata_json') or {}).get('chat_interrupted') for m in messages):
                return session['id']
    trace['interrupted_session'] = wait(interrupted, 10)
    page.screenshot(path=folder / 'interrupted.png')
    trace['resumed'], _ = message(page, base, 'Say only RECONNECTED. /no_think')
    try:
        reopen.request(base, '/chat', dict(payload, model_id='llama::missing-gate-model.gguf'))
    except HTTPError as err:
        assert 400 <= err.code < 500 and json.load(err)['error']
        trace['missing_model_http'] = err.code
    else:
        raise AssertionError('Missing model accepted')
    trace['saved_sessions'] = [s['id'] for s in reopen.request(base, '/agent/sessions')]
    page.locator('#chat-history .history-item').nth(1).click()
    page.locator('#chat-messages .assistant-message').first.wait_for()
    trace['navigation'] = []
    for tab in ('settings', 'hardware', 'chat'):
        if not page.locator(f'[data-panel="{tab}"]').is_visible():
            page.locator('#sections-toggle').click()
        page.locator(f'[data-panel="{tab}"]').click()
        page.locator(f'#panel-{tab}.active').wait_for()
        page.wait_for_timeout(400)
        page.screenshot(path=folder / f'{tab}.png')
        trace['navigation'].append(tab)


def recovery(page, process, run, args):
    base, engine = run['endpoint'], run['engine']
    port = int(engine.rsplit(':', 1)[1])
    child = next(p for p in process.children() if p.pid == run['runtime']['pid'])
    assert Path(child.exe()).samefile(args.ollama) and listen(child.pid, port)
    reopen.request(engine, '/api/generate', {'model': OLLAMA_ID, 'keep_alive': 0, 'stream': False})
    wait(lambda: all(p.name() == 'conhost.exe' for p in child.children())
         and not reopen.request(engine, '/api/ps')['models'])
    # Simulate loss only after the private engine released its worker.
    assert child.ppid() == process.pid and listen(child.pid, port)
    child.terminate()
    child.wait(30)
    assert listen(process.pid, int(base.rsplit(':', 1)[1]))
    run['failed_engine_pid'] = child.pid
    reopen.request(base, '/runtime/startup/retry', {'provider': 'ollama'})
    restarted = wait(lambda: next((p.pid for p in process.children() if p.pid != child.pid
                                   and p.name() == 'ollama.exe' and listen(p.pid, port)), None), 210)
    startup = wait(lambda: ready(base, args.evidence / 'recovery.json'), 210)
    assert startup['pid'] == restarted
    run['restarted_engine_pid'] = restarted
    run['recovered_answer'], _ = message(page, base, 'Reply only RECOVERED. /no_think')


def main():
    global psutil
    import psutil
    from playwright.sync_api import sync_playwright

    if not __debug__:
        raise RuntimeError('The desktop gate requires Python assertions.')
    args, report = prepare()
    try:
        with profile(args, report) as state, sync_playwright() as pw:
            for attempt in (1, 2):
                run = {}
                report['runs'].append(run)
                with launch(args.binary, args.ollama, args.evidence, state, attempt, pw, run, args.llamacpp) as (page, process):
                    if args.before:
                        assert 'idle' in run, 'The new build did not start idle'
                        assert run['choices'] == [OLLAMA_ID] and run['selected'] == OLLAMA_ID, run['choices']
                    if args.llamacpp:
                        run['completion'], report['payload'] = message(
                            page, run['endpoint'], PROMPT, model=run['selected'])
                        assert run['completion']['dom_changes'] > 1, run['completion']
                        child = next(p for p in process.children() if p.name() == 'llama-server.exe')
                        assert Path(child.exe()).samefile(args.binary.parent / 'llamacpp/llama-server.exe')
                        assert listen(child.pid, int(run['engine'].rsplit(':', 1)[1]))
                        run['runtime'].update(pid=child.pid, sha256=sha(Path(child.exe())))
                        assert not run.get('exceptions'), run
                        assert not (state / 'ollama/runtime-state.json').exists()
                        log = state / 'tmp/mlx-pilot-llamacpp.log'
                        shutil.copyfile(log, args.evidence / 'llamacpp.log')
                        page.screenshot(path=args.evidence / 'llama.png')
                        break
                    if attempt == 1:
                        if args.smoke:
                            run['smoke'], report['payload'] = message(page, run['endpoint'], PROMPT)
                            save(args.evidence / 'report.json', report)
                        else:
                            bench(page, process, run, args, report)
                        scenarios(page, args.evidence, run, process)
                    else:
                        previous = report['runs'][0]['functional']
                        ids = [s['id'] for s in reopen.request(run['endpoint'], '/agent/sessions')]
                        assert set(previous['saved_sessions']).issubset(ids)
                        run['retained_sessions'] = len(ids)
                        run['reopened_answer'], _ = message(page, run['endpoint'], 'Reply only OK. /no_think')
                        recovery(page, process, run, args)
                    assert not run.get('exceptions'), run
        if args.before and not args.smoke:
            before = json.loads(args.before.read_bytes())
            assert before['status'] == 'PASS' and len(before['samples']['original']) == args.repetitions
            assert canonical(before['payload']) == canonical(report['payload']), 'Chat request changed'
            for key in ('model_digest', 'ollama_sha256', 'arch', 'platform', 'loaded'):
                assert before[key] == report[key], key
            for key in ('version', 'gpu_name', 'backend'):
                assert before['runs'][0]['runtime'][key] == report['runs'][0]['runtime'][key], key
            ref = before['summaries']
            report['change_pct'] = {}
            for mode, values in report['summaries'].items():
                previous = ref.get(mode, ref['original'])
                report['change_pct'][mode] = {
                    key: round((data['median'] / previous[key]['median'] - 1) * 100, 2)
                    for key, data in values.items() if key in previous and previous[key]['median']
                }
            report['investigate'] = [mode for mode, delta in report['change_pct'].items() if delta['generation_tps'] < -5]
            if report.get('cinematic_paused'):
                report['investigate'].append('cinematic motion paused')
        report['status'] = 'REVIEW' if report.get('investigate') else 'PASS'
    except Exception as exc:
        report['error'] = str(exc)
        raise
    finally:
        save(args.evidence / 'report.json', report)
        print('Result', report['status'], args.evidence, flush=True)


if __name__ == '__main__':
    main()
