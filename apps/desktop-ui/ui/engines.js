(() => {
  'use strict';
  const $ = id => document.getElementById('engines-' + id);
  const locale = window.MLXPilotLocale;
  const t = locale?.createTranslator('engines') || (text => text);
  const numbers = new Intl.NumberFormat(locale?.language, { maximumFractionDigits: 1 });
  const num = value => Number.isFinite(value) ? numbers.format(value) : '—';
  const mib = value => Number.isFinite(value) ? num(value) + ' MiB' : '—';
  const time = seconds => [Math.floor(seconds / 3600), Math.floor(seconds / 60) % 60, seconds % 60]
    .map(n => String(n).padStart(2, '0')).join(':');
  const join = (...items) => items.filter(Boolean).join(' · ');
  const short = id => id?.slice(0, 8) || t('Default');
  const stateNames = {
    ready: 'Serving', stopped: 'Stopped', installing: 'Installing', starting: 'Starting',
    stopping: 'Stopping', not_installed: 'Not installed', queued: 'Queued', running: 'Running',
    cancelled: 'Cancelled', interrupted: 'Interrupted', failed: 'Failed', error: 'Failed',
    timeout: 'Time limit reached', done: 'Finished', recommended: 'Recommended',
    no_gain: 'No proven improvement', quarantined: 'Disabled after runtime failure',
  };
  const displayState = state => t(stateNames[state] || state || 'Unknown');
  let invoke, visible = false, pending = false, poll, cancelling, sequence = 0;
  let inventory, preview, job;
  const request = (action, args = {}) => invoke('engine_request', { request: { action, ...args } });
  const model = () => inventory?.models.find(m => m.id === $('model').value);
  const runs = () => inventory?.history.filter(run => run.model === model()?.id) || [];
  const selected = () => runs().find(run => run.id === $('run').value);
  const drafting = () => $('suite').value === 'drafting';
  const runtimeProfile = () => $('suite').value === 'runtime';
  const running = () => ['queued', 'running'].includes(job?.status);
  const occupied = () => ['ready', 'starting', 'stopping', 'installing'].includes(inventory?.runtime?.phase);

  function el(tag, value, className) {
    const element = document.createElement(tag);
    if (value != null) element.textContent = value;
    if (className) element.className = className;
    return element;
  }

  function message(id, value) {
    $(id).textContent = value || '';
    $(id).hidden = !value;
  }

  function facts(rows) {
    const dl = el('dl');
    for (const [name, value] of rows) {
      if (value != null && value !== '') dl.append(el('dt', t(name)), el('dd', value));
    }
    return dl;
  }

  function details(title, content) {
    const block = el('details');
    block.append(el('summary', t(title)), content);
    return block;
  }

  const amount = (n, divisor = 2 ** 20, unit = 'MiB') =>
    Number.isFinite(n) ? num(n / divisor) + ' ' + unit : t('Unverified');
  const gb = n => amount(n, 1, 'GB');
  const memoryStates = {
    unverified: 'Unverified', degraded: 'Memory limits exceeded', sampled: 'Sampled',
    critical: 'Critical pressure', within_log_precision: 'Within reported precision',
    over_budget: 'Above budget', over_plan: 'Above plan', not_applicable: 'Not applicable',
  };
  const observed = key => t(memoryStates[key] || 'Unverified');

  function renderStrataMemory(launch) {
    const plan = launch?.metal_expert_cache;
    if (!plan) return;
    const actual = launch.metal_observed || {};
    const vm = actual.system || {};
    const state = el('p', join(t('Metal memory'), observed(actual.state)));
    if (['critical', 'degraded'].includes(actual.state)) state.className = 'engine-warning';
    $('runtime').append(state, details('Memory plan and observations', facts([
      ['Initial expert budget', amount(plan.budget_bytes)],
      ['Initial cache', join(amount(actual.cache_gib, 1 / 1024), observed(actual.cache_status))],
      ['Arena floor', amount(plan.arena_floor_bytes, 1e9, 'GB')],
      ['Engine arena plan', gb(actual.engine_planned_arena_gb)],
      ['Measured arena', join(gb(actual.arena_gb), observed(actual.arena_status))],
      ['Footprint / limit', gb(actual.footprint_gb) + ' / ' + gb(actual.footprint_cap_gb)],
      ['KV estimate', amount(plan.estimated_kv_bytes)], ['KV allocation', observed(actual.kv_status)],
      ['Pressure / peak', num(vm.pressure) + ' / ' + num(vm.pressure_max)],
      ['System swap increase', amount(vm.swap_growth_bytes)],
    ])));
  }

  let memoryEpoch = 0;
  function invalidatePlan() {
    memoryEpoch++;
    $('omlx-result').replaceChildren();
    $('omlx-check').disabled = false;
  }
  const reasons = {
    critical_pressure: 'Critical pressure', pressure_not_normal: 'Memory pressure is not normal.',
    vm_churn: 'Swap or compression is growing too quickly.',
    insufficient_headroom: 'Too little memory for this configuration.',
    vm_activity: 'Reserved extra memory for system activity.',
    expert_offload: 'Load missing experts from SSD.', resident: 'All experts fit the estimate.',
  };
  const memoryForm = $('omlx-form');
  memoryForm.addEventListener('input', invalidatePlan);
  memoryForm.addEventListener('change', invalidatePlan);
  memoryForm.addEventListener('submit', async event => {
    event.preventDefault();
    if (!visible || !inventory?.omlx_preview || $('omlx-check').disabled || !memoryForm.reportValidity()) return;
    const epoch = ++memoryEpoch;
    const field = key => $('omlx-' + key).value;
    const options = {
      bits: Number(field('bits')), context: Number(field('context')),
      resident_slots: Number(field('slots')) || null, chunk_mib: Number(field('chunk')) || null,
      kv_bits: Number(field('kv')) || null, allow_kv8: field('kv') === 'auto8',
    };
    const result = $('omlx-result');
    result.replaceChildren(el('p', t('Checking available memory…')));
    $('omlx-check').disabled = true;
    try {
      const response = await request('omlx_plan', { options });
      if (epoch !== memoryEpoch || !visible) return;
      const plan = response.plan;
      const load = plan.action === 'load';
      const choice = load ? plan : response.reference;
      const status = el('p', t(load ? 'Estimated to fit' : 'Load deferred'), load ? null : 'engine-warning');
      result.replaceChildren(status, el('p', t(reasons[plan.reason] || 'Unverified')));
      if (!load) result.append(el('p', t('Reference only. Automatic fields show the starting configuration.')));
      result.append(facts([
        ['Memory budget', plan.budget_bytes ? amount(plan.budget_bytes, 2 ** 30, 'GiB') : '—'],
        ['Estimated peak', amount(choice.estimated_peak_bytes, 2 ** 30, 'GiB')],
        ['Resident weights', amount(choice.resident_bytes, 2 ** 30, 'GiB')],
        ['Expert slots per layer', choice.resident_slots + ' / 256'],
        ['Load batch', amount(choice.chunk_bytes)], ['Context', num(options.context)],
        ['KV estimate', join(choice.kv_bits === 16 ? 'BF16' : 'affine' + choice.kv_bits, amount(choice.kv_bytes))],
      ]));
      if (load) {
        // Only numeric choices and booleans from the form may enter this command.
        // Never interpolate server text, a model path or a user-supplied name.
        const name = 'mxq-auto' + (options.bits === 4 ? '-bit4' : '')
          + ([4, 8].includes(options.kv_bits) ? '-kv' + options.kv_bits : '');
        const command = `python3 -B "$MAC/replay.py" --omlx-plan '${JSON.stringify(options)}' ${name}:q53:m4-$(date +%s)`;
        result.append(el('p', t('Run from the private lab with MAC set. The loader checks the weights and memory again.')),
          el('code', command, 'engine-lab-command'));
      }
    } catch (error) {
      if (epoch === memoryEpoch && visible) result.replaceChildren(el('p', error?.message || String(error), 'engine-warning'));
    } finally {
      if (epoch === memoryEpoch) $('omlx-check').disabled = false;
    }
  });

  function renderHardware(hw, runtime) {
    const p = hw.profile;
    const unified = p.primary_backend === 'metal';
    $('max-vram').disabled = unified;
    $('max-vram').closest('label').hidden = unified;
    if (unified) $('max-vram').value = '';
    const memory = (free, total) => num(free) + ' / ' + num(total) + ' GiB ' + t('free / total');
    const gpus = (p.gpus || []).map((gpu, i) => ['GPU ' + (i + 1), join(gpu.name, gpu.backend,
      gpu.compute_capability && 'SM ' + gpu.compute_capability,
      gpu.bandwidth_gb_s && num(gpu.bandwidth_gb_s) + ' GB/s',
      !unified && i > 0 && num(gpu.vram_gb) + ' GiB')]);
    $('hardware').replaceChildren(facts([
      ['System', join(hw.os_version || p.platform, hw.arch)],
      ['CPU', join(p.cpu_name, num(p.cpu_cores) + ' ' + t('cores'), num(hw.cpu_threads) + ' threads')],
      [unified ? 'Unified memory' : 'RAM', memory(p.available_ram_gb, p.ram_gb)],
      ...(gpus.length ? gpus : [['GPU', t('Unknown')]]),
      ['VRAM', !unified && gpus.length ? memory(hw.free_vram_mib == null ? null : hw.free_vram_mib / 1024, p.gpus[0].vram_gb) : null],
      ['Driver', join(hw.driver || t('Unknown'), hw.compute_capability && 'CUDA SM ' + hw.compute_capability)],
    ]), details('Hardware details', facts([
      ['SIMD', hw.simd?.join(' · ') || t('Unknown')],
      ['PCIe', hw.pcie_width ? (hw.pcie_generation || '') + ' ×' + hw.pcie_width : t('Unknown')],
      ['DXGI budget', mib(hw.dxgi_available_mib)], ['Available commit', mib(hw.commit_free_mib)],
      ['Local scan', p.detected_at && new Date(p.detected_at).toLocaleString(locale?.language)],
    ])));
    const launch = runtime.launch_profile;
    $('runtime').replaceChildren(facts([
      ['Strata', join(runtime.version, displayState(runtime.phase))],
      ['Model', runtime.model_id], ['Run', runtime.engine_run && short(runtime.engine_run)],
      ['Context', runtime.context], ['KV / PLE', join(launch?.configured_kv, launch?.configured_ple)],
      ['Drafting', runtime.drafting_decision?.effective || launch?.configured_drafting],
      ['Fallback', runtime.engine_fallback],
      ['Build kit', inventory.kit ? t('Available') : t('Not installed')],
    ]));
  }

  function renderPreview() {
    const host = $('reference');
    host.replaceChildren();
    if (!preview) return;
    const { info, reference, memory } = preview;
    host.append(facts([
      ['Target', join(info.architecture, info.quantization, info.model_bytes && num(info.model_bytes / 2 ** 30) + ' GiB', !drafting() && 'CUDA sm_120')],
      ['MoE', join(num(info.layers) + ' ' + t('layers'), num(info.experts) + ' ' + t('experts'), 'top-' + num(info.top_k))],
      ['Reference', join('Strata', reference.drafting, t('Context') + ' ' + reference.context, '×' + reference.parallel)],
      ['Parameters', reference.args?.join(' ') || t('Default')],
    ]));
    if (memory) host.append(details(reference.context === 8192 ? 'Estimated placement at 8K' : 'Estimated placement at 4K', facts([
      ['GPU experts', mib(memory.gpu_expert_mib)], ['RAM experts', mib(memory.ram_expert_mib)],
      ['File-backed experts', mib(memory.file_expert_mib)], ['KV', mib(memory.kv_mib)],
      ['Likely bottleneck', memory.bottleneck === 'file_io' ? t('File access') : memory.bottleneck?.toUpperCase()],
    ])));
  }

  function table(title, headers, rows) {
    const frame = el('div', null, 'engine-table');
    frame.tabIndex = 0;
    const grid = el('table');
    grid.append(el('caption', t(title)));
    const heading = grid.createTHead().insertRow();
    for (const label of headers) {
      const cell = el('th', t(label));
      cell.scope = 'col';
      heading.append(cell);
    }
    const body = grid.createTBody();
    for (const [name, ...cells] of rows) {
      const tr = body.insertRow();
      const first = el('th', name);
      first.scope = 'row';
      tr.append(first);
      for (const value of cells) tr.insertCell().textContent = value;
    }
    frame.append(grid);
    return frame;
  }

  const scenarios = {
    short: 'Short', long: 'Long', repeat: 'Repeated', json60: 'JSON × 60',
    quality: 'Accuracy', code: 'Code', prosa: 'Portuguese', novo: 'New prompt',
    extenso: '2K output', extended: 'Long context', json: 'JSON', loja: 'Stationery', tools: 'Tools',
    rp: 'Purchase and inventory', continuation: 'Follow-up',
  };
  const reasonNames = {
    'no-measurable-gain': 'No measurable gain',
    'rp-0': 'Purchase and inventory', 'continuation-0': 'Follow-up',
  };
  const delta = (a, b) => a > 0 && Number.isFinite(b)
    ? (b > a ? '+' : '') + num(b - a) + ' (' + num((b / a - 1) * 100) + '%)' : '—';
  const change = ratio => ratio > 0 && Number.isFinite(ratio)
    ? (ratio > 1 ? '+' : '') + num((ratio - 1) * 100) + '%' : '—';

  function profileSettings(profile) {
    const p = profile.tuning;
    return join('Prefill ' + profile.prefill, t('VRAM reserve') + ' ' + mib(profile.reserve),
      'PCIe ' + num(p.pcie_pct) + '%', 'MTP ' + num(p.spec) + ' (min-p ' + num(p.min_p_pct) + '%)',
      'ADAPT_FETCH ' + num(p.adapt_fetch), 'W8A8 ' + t(p.w8a8 ? 'Yes' : 'No'),
      'CPU_SHARE_MAX ' + num(p.cpu_share_max));
  }

  function comparisons(run) {
    const trials = run.trials || [];
    const blocks = document.createDocumentFragment();
    const runtime = run.spec?.suite === 'runtime';
    if (runtime) {
      const candidate = run.plan?.manifest?.profile;
      if (candidate?.tuning) blocks.append(facts([['Candidate profile', profileSettings(candidate)]]));
      if (run.adaptive_fetch_available === false) {
        blocks.append(el('p', t('Adaptive transfers were inactive in the reference run. The calibration skipped this option.')));
      }
      if (run.skipped?.length) blocks.append(facts([['Profiles skipped due to memory limits', num(run.skipped.length)]]));
      if (trials.length) {
        blocks.append(details('Expert transfers', table('Expert memory by trial', [
          'Trial', 'Full RAM copy', 'Partial RAM copy (GiB)', 'VRAM slots', 'Reads from file', 'Cache hit rate',
        ], trials.map(({ name, trace }) => [
          name, trace?.full_arena == null ? '—' : t(trace.full_arena ? 'Yes' : 'No'),
          num(trace?.resident_gib), num(trace?.cache_slots), num(trace?.file_reads),
          trace?.hit_rate == null ? '—' : num(trace.hit_rate) + '%',
        ]))));
      }
      const profiles = trials.filter(trial => trial.mode?.profile?.tuning);
      if (profiles.length) blocks.append(details('Tested profiles', facts(profiles.map(trial =>
        [trial.name, profileSettings(trial.mode.profile)]))));
      if (trials.some(row => row.first_request)) {
        blocks.append(details('First request and repeated prompt', table('Rates in tok/s and latencies in ms', [
          'Trial', 'Startup', 'First TTFT', 'First total', 'Repeated TTFT', 'Repeated total', 'Cached',
        ], trials.map(({name, startup_ms, first_request, groups}) => [
          name, num(startup_ms), num(first_request?.ttft), num(first_request?.total),
          num(groups.repeat?.ttft), num(groups.repeat?.total), num(groups.repeat?.cached_tokens),
        ]))));
      }
    }
    if (run.drafting) {
      blocks.append(el('p', join(t('Drafting'), run.drafting.winner?.toUpperCase() || t('No recommendation'),
        !run.drafting.dflash2_candidate && t('No compatible local DFlash2 pack detected.'))));
      blocks.append(table('Median decode (tok/s)', ['Drafting', '512 tokens', '2,048 tokens', 'Draft acceptance'],
        trials.map(({name, groups}) => [name.toUpperCase(), num(groups.novo?.decode), num(groups.extenso?.decode),
          ['novo', 'extenso'].map(key => groups[key]?.acceptance == null ? '—' : num(groups[key].acceptance * 100) + '%').join(' / ')])));
    }
    for (const round of ['1', '2', 'historico']) {
      const [a, b, c] = ['A', 'B', 'C'].map(key =>
        trials.find(trial => trial.name === (round === 'historico' ? 'historico-' + key : key + round)));
      if (!a || !(runtime ? b : c)) continue;
      if (runtime) {
        const rows = [a, b].flatMap(trial => ['short', 'long'].map(key => {
          const group = trial.groups[key];
          return [join(trial === a ? t('A · Reference') : t('B · Tuned'), t(scenarios[key])), num(group?.prefill), num(group?.decode),
            num(group?.ttft), num(group?.total)];
        }));
        blocks.append(table(t('Round') + ' ' + round,
          ['Trial', 'Prefill (tok/s)', 'Decode (tok/s)', 'TTFT (ms)', 'Total (ms)'], rows));
        continue;
      }
      const rows = [];
      for (const key of Object.keys(scenarios)) {
        const base = a.groups[key]?.decode;
        const specialized = c.groups[key]?.decode;
        if (!base) continue;
        rows.push([t(scenarios[key]), num(base), num(b?.groups[key]?.decode), num(specialized), delta(base, specialized)]);
      }
      const title = round === 'historico' ? t('Historical sequence') : t('Round') + ' ' + round;
      blocks.append(table(join(title, t('Median decode (tok/s)')),
        ['Scenario', 'A · Reference', 'B · Tuned', 'C · Specialized', 'Δ C / A'], rows));
    }
    if (trials.length) {
      const measurements = trials.flatMap(trial => Object.entries(trial.groups).map(([key, s]) => [
        join(trial.name, t(scenarios[key] || key)), num(s.n), num(s.decode), num(s.decode_p95),
        num(s.prefill), num(s.e2e), num(s.ttft), num(s.ttft_p95), num(s.total), num(s.total_p95),
        s.graded ? s.correct + '/' + s.graded : '—', s.acceptance == null ? '—' : num(100 * s.acceptance) + '%',
        num(s.new_tokens), num(s.cached_tokens),
      ]));
      blocks.append(details('All scenarios', table('Rates in tok/s and latencies in ms', [
        'Trial', 'N', 'Decode p50', 'Decode p95', 'Prefill', 'E2E', 'TTFT', 'TTFT p95', 'Total',
        'Total p95', 'Correct', 'Draft acceptance', 'Generated', 'Cached',
      ], measurements)));
      blocks.append(details('Resource use and kernel execution', table('Peaks in MiB and times in ms', [
        'Trial', 'Startup', 'Compilation', 'RAM (RSS)', 'VRAM', 'Lowest free RAM',
        'Kernel loaded', 'Dispatches', 'Audited', 'Mismatches', 'Cache hit rate',
      ], trials.map(({name, startup_ms, mode, memory, trace}) => [
        name, num(startup_ms), num(mode?.module?.compile_ms), num(memory?.rss_mib), num(memory?.vram_mib),
        num(memory?.min_free_mib), trace?.loaded == null ? '—' : t(trace.loaded ? 'Yes' : 'No'),
        num(trace?.down), num(trace?.audited), num(trace?.mismatches),
        trace?.hit_rate == null ? '—' : num(trace.hit_rate) + '%',
      ]))));
    }
    if (run.comparisons?.length) {
      const title = run.drafting ? 'Outputs of 512 and 2,048 tokens' : 'Short and long prompts combined';
      const validation = details('Validation', table(title, [
        'Trial', 'Decode rate change', 'Total time change', 'Changed answers', 'Unstable reference', 'Reasons',
      ], run.comparisons.map(({base, candidate, score}) => [
        base + ' → ' + candidate, change(score.speedup), change(1 / score.total_speedup),
        num(score.changed_answers?.length), num(score.unstable_reference?.length),
        score.reasons?.map(reason => t(reasonNames[reason] || reason)).join(' · ') || '—',
      ])));
      if (run.comparisons.some(row => row.score.total_speedup > 0)) {
        validation.append(el('p', t('A recommendation requires at least 2% faster generation or 2% less total time, with quality and stability checks.')));
      }
      blocks.append(validation);
    }
    return blocks;
  }

  function renderRun() {
    const run = selected();
    const host = $('results');
    host.replaceChildren();
    if (!run) return;
    const outcome = run.state === 'no_gain'
      ? t('No proven improvement. The current configuration was kept.')
      : displayState(run.state);
    host.append(el('p', outcome, run.state === 'recommended' ? 'engine-positive' : 'engine-warning'));
    if (run.error) host.append(el('p', run.error));
    host.append(el('p', join(run.hardware?.profile?.gpus?.[0]?.name, run.hardware?.driver, run.plan?.symbol,
      run.plan?.manifest?.threads && run.plan.manifest.threads + ' threads',
      run.abi, run.elapsed != null && time(run.elapsed))), comparisons(run));
  }

  function renderHistory(prefer) {
    const selector = $('run');
    const current = selector.value;
    const history = runs();
    selector.replaceChildren(...history.map(run => new Option(join(run.started + ' UTC', run.spec?.suite,
      displayState(run.state), short(run.id), run.id === preview?.active && t('Active')), run.id)));
    if (!history.length) selector.add(new Option(t('No tests for this model'), ''));
    else selector.value = [prefer, current].find(id => history.some(run => run.id === id)) || history[0].id;
    const active = history.find(run => run.id === preview?.active);
    $('binding').textContent = preview ? join(t('Next compatible Strata session'), short(preview.active),
      active?.plan?.manifest?.context && t('Context') + ' ' + active.plan.manifest.context,
      active?.state === 'quarantined' && displayState(active.state),
      t('Revision') + ' ' + preview.revision, preview.active && t('Restore to') + ' ' + short(preview.previous),
      preview.draft_active && t('Drafting preference at 8K') + ' ' + short(preview.draft_active)) : '';
    renderRun();
  }

  function renderJob() {
    $('job').hidden = !job;
    if (!job) return;
    const p = job.progress || {};
    const phase = running() ? (cancelling === job.id ? t('Cancelling') : p.phase) : null;
    const label = phase || displayState(job.result?.state || job.status);
    if ($('phase').textContent !== label) $('phase').textContent = label;
    $('cancel').hidden = !running();
    if (Number.isFinite(p.percent)) $('progress').value = p.percent;
    else $('progress').removeAttribute('value');
    const end = running() ? Date.now() : Date.parse(job.finished_at);
    const elapsed = Math.floor((end - Date.parse(job.started_at)) / 1000);
    $('elapsed').textContent = join(time(Math.max(elapsed || 0, p.elapsed || 0)), Number.isFinite(p.percent) && num(p.percent) + '%');
    message('message', job.error || p.message);
    $('log').textContent = (p.recent || []).map(event =>
      join(time(event.elapsed), event.phase, event.message)).join('\n');
    const { sample, usage } = p.details || {};
    $('telemetry').textContent = join(
      sample && t(scenarios[sample.group] || sample.group), sample && num(sample.decode) + ' tok/s',
      sample && 'TTFT ' + num(sample.ttft) + ' ms', usage && 'RSS ' + mib(usage.rss_mib),
      usage && 'VRAM ' + mib(usage.vram_mib), usage && t('Free RAM') + ' ' + mib(usage.available_mib));
  }

  function updateControls() {
    const current = model();
    const needsKit = !drafting() && !runtimeProfile();
    const locked = pending || running() || occupied() || !preview || preview.model !== current?.id;
    const blocked = !current ? t('No installed model found.')
      : !current.compatible ? t('Select the prepared Qwen4 GSQ-RCO Q3_K model.')
      : preview?.blocked || (needsKit && !inventory.kit && t('The local build kit is missing.'))
      || (occupied() && t('Stop the active Strata session and refresh before continuing.'));
    message('blocked', inventory && blocked);
    $('refresh').disabled = pending;
    $('model').disabled = pending || running() || !inventory?.models.length;
    $('limits').disabled = pending || running();
    $('build-note').hidden = !needsKit;
    $('draft-note').hidden = !drafting();
    $('runtime-note').hidden = !runtimeProfile();
    $('build').textContent = t(drafting() ? 'Compare drafting' : runtimeProfile() ? 'Calibrate Strata' : 'Build and test');
    $('build').disabled = locked || !!blocked;
    $('cancel').disabled = pending || !running() || cancelling === job?.id;
    $('run').disabled = pending || !runs().length;
    const run = selected();
    const draftRun = run?.spec?.suite === 'drafting';
    const runtimeRun = run?.spec?.suite === 'runtime';
    $('apply').hidden = draftRun;
    $('apply').textContent = t(runtimeRun ? 'Apply profile' : 'Apply engine');
    $('apply').disabled = locked || draftRun || !!blocked || !!preview?.draft_active
      || (!runtimeRun && !inventory?.kit)
      || run?.state !== 'recommended' || preview.active === run.id;
    $('draft-apply').hidden = !draftRun;
    $('draft-apply').disabled = locked || !draftRun || run?.state !== 'recommended' || !run.drafting?.winner
      || !!preview.active || preview.draft_active === run.id;
    $('draft-reset').hidden = !preview?.draft_active;
    $('draft-reset').disabled = locked || !preview?.draft_active;
    $('restore').disabled = $('reset').disabled = locked || !preview?.active;
  }

  async function loadModel(prefer) {
    preview = null;
    try {
      if (model()?.compatible) preview = await request('preview', {
        model: model().id, ...(['extended','drafting','runtime'].includes($('suite').value) ? { suite: $('suite').value } : {}),
      });
    } finally {
      renderPreview();
      renderHistory(prefer);
    }
  }

  async function refresh(prefer) {
    const previous = $('model').value;
    preview = null;
    const [data, status] = await Promise.all([request('inventory'), request('status')]);
    if (!inventory && !data.kit && data.hardware.compute_capability === '12.0') $('suite').value = 'runtime';
    inventory = data;
    job = status;
    renderJob();
    renderHardware(data.hardware, data.runtime);
    renderStrataMemory(data.runtime.launch_profile);
    invalidatePlan();
    $('omlx').hidden = !data.omlx_preview;
    const models = data.models;
    $('model').replaceChildren(...models.map(m =>
      new Option(join(m.name, m.compatible ? t('Compatible') : t('Unsupported')), m.id)));
    $('model').value = (models.find(m => m.id === previous) || models.find(m => m.compatible) || models[0])?.id || '';
    await loadModel(prefer || job?.id);
  }

  async function observe() {
    const current = sequence;
    const status = await request('status');
    if (current !== sequence) return;
    job = status;
    renderJob();
    if (!running()) {
      pending = true;
      updateControls();
      await refresh(status?.id);
    }
  }

  // A passive status read must never steal keyboard focus from Cancel.
  async function perform(task) {
    if (!visible || pending) return;
    clearTimeout(poll);
    const current = ++sequence;
    pending = task !== observe;
    if (pending) {
      updateControls();
      message('error', '');
    }
    try {
      await task();
    } catch (error) {
      if (current === sequence) {
        message('error', error?.message || String(error));
        if (pending && visible) $('error').focus();
      }
    } finally {
      if (current === sequence) {
        pending = false;
        updateControls();
        if (visible && running()) poll = setTimeout(() => perform(observe), 1500);
      }
    }
  }

  $('model').addEventListener('change', () => perform(loadModel));
  $('suite').addEventListener('change', () => {
    if (model()?.compatible && (!preview || !!preview.drafting !== drafting() || !!preview.runtime_profile !== runtimeProfile()
        || (preview.reference.context === 8192) !== (drafting() || $('suite').value === 'extended'))) {
      void perform(() => loadModel(selected()?.id));
    } else updateControls();
  });
  $('refresh').addEventListener('click', () => perform(refresh));
  $('run').addEventListener('change', () => {
    renderRun();
    updateControls();
  });
  $('build').addEventListener('click', () => {
    for (const input of $('limits').querySelectorAll('input')) if (!input.reportValidity()) return;
    const spec = {
      model: model().id, suite: $('suite').value, minutes: $('minutes').valueAsNumber,
      min_ram_mib: $('min-ram').valueAsNumber,
      max_vram_mib: $('max-vram').value ? $('max-vram').valueAsNumber : null,
    };
    void perform(async () => {
      const { id } = await request('build', { spec });
      job = { id, status: 'queued' };
      renderJob();
      if (visible) $('phase').focus();
      await observe();
    });
  });
  $('cancel').addEventListener('click', () => perform(async () => {
    const { id } = job;
    await request('cancel', { id });
    cancelling = id;
    if (visible) $('phase').focus();
    await observe();
  }));
  for (const action of ['draft-apply', 'draft-reset']) {
    $(action).addEventListener('click', () => perform(async () => {
      const id = action === 'draft-apply' ? selected().id : null;
      await request('set_drafting', { model: model().id, revision: preview.draft_revision, id });
      await refresh(id || selected()?.id);
    }));
  }
  for (const action of ['apply', 'restore', 'reset']) {
    $(action).addEventListener('click', () => perform(async () => {
      const data = { model: model().id, revision: preview.revision };
      if (action === 'apply') data.id = selected().id;
      const result = await request(action, data);
      await refresh(result.active);
    }));
  }

  window.openEngines = nativeInvoke => {
    visible = true;
    invoke = nativeInvoke;
    return perform(refresh);
  };
  window.closeEngines = () => {
    visible = false;
    invalidatePlan();
    clearTimeout(poll);
  };
})();
