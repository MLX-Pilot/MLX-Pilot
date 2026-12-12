const wave5Text = globalThis.MLXPilotLocale?.createTranslator("wave5") ??
  ((message, ...values) => typeof message === "string" ? message : String.raw({ raw: message }, ...values));

/* MLX Pilot — Wave 5 features (Deep Research + Hardware Fit).
 *
 * Self-contained module loaded after app.js + wave1.js. Reuses the daemon
 * URL pattern, API helper, esc(), CSS theme variables, and the generic
 * tab switching in app.js (panels with class `.panel` + id `panel-<name>`
 * are shown/hidden automatically).
 */
(function () {
  'use strict';

  // ── daemon client (mirror wave1.js) ────────────────────────────────────
  const DEFAULT_DAEMON_URL = 'http://127.0.0.1:11435';
  function daemonUrl() {
    return (
      window.__MLX_PILOT_DAEMON_URL__ ||
      (function () {
        try { return localStorage.getItem('mlxPilotDaemonUrl'); } catch (_) { return null; }
      })() ||
      DEFAULT_DAEMON_URL
    );
  }

  async function api(path, opts) {
    opts = opts || {};
    const headers = Object.assign({ 'Content-Type': 'application/json' }, opts.headers || {});
    const res = await fetch(daemonUrl() + path, Object.assign({}, opts, { headers }));
    if (!res.ok) {
      let message = 'HTTP ' + res.status;
      try { const body = await res.json(); if (body && body.error) message = body.error; } catch (_) {}
      throw new Error(message);
    }
    const ct = res.headers.get('content-type') || '';
    return ct.indexOf('application/json') >= 0 ? res.json() : res.text();
  }

  function esc(value) {
    return String(value == null ? '' : value)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }
  function $(id) { return document.getElementById(id); }

  // ═════════════════════════════════════════════════════════════════════════
  // DEEP RESEARCH
  // ═════════════════════════════════════════════════════════════════════════

  const researchJobs = {}; // jobId -> { es, phase, pct }

  // ── Populate model selector from /models/all (unified local+cloud) ────
  async function populateResearchModels() {
    const sel = $('research-model');
    if (!sel) return;
    try {
      const groups = await api('/models/all');
      if (!Array.isArray(groups)) return;
      const selected = sel.value;
      sel.innerHTML = wave5Text('<option value="auto">Auto (detect)</option>');
      for (const g of groups) {
        if (!g.models || !g.models.length) continue;
        const optgroup = document.createElement('optgroup');
        optgroup.label = g.label + (g.configured ? '' : wave5Text(' (not configured)'));
        for (const m of g.models) {
          const opt = document.createElement('option');
          opt.value = m.id;
          opt.textContent = m.label + (m.badge === 'cloud' ? ' ☁' : '');
          if (g.kind === 'cloud' && !g.configured) opt.disabled = true;
          optgroup.appendChild(opt);
        }
        sel.appendChild(optgroup);
      }
      if ([...sel.options].some(option => option.value === selected && !option.disabled)) sel.value = selected;
    } catch (e) {
      console.warn('wave5: failed to load models for research selector', e);
    }
  }

  // ── Start research ─────────────────────────────────────────────────────
  async function startResearch() {
    const query = $('research-query').value.trim();
    if (!query) { $('research-query').focus(); return; }

    const btn = $('btn-research-start');
    const msg = $('research-start-msg');
    btn.disabled = true;
    btn.textContent = wave5Text('Starting...');
    msg.textContent = '';

    const payload = {
      query: query,
      max_rounds: parseInt($('research-rounds').value) || 3,
      search_provider: $('research-provider').value || null,
      model_id: $('research-model').value || null,
      category: $('research-category').value || null
    };

    try {
      const res = await api('/api/research/start', { method: 'POST', body: JSON.stringify(payload) });

      // Check for fail-fast error response
      if (res.error) {
        msg.textContent = res.message || wave5Text('Could not start research');
        msg.style.color = '#ff7a8a';
        btn.disabled = false;
        btn.innerHTML = wave5Text('<svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2"><circle cx="10" cy="10" r="7"/><path d="M10 6v8M6 10h8"/></svg> Start research');
        return;
      }

      if (!res?.job_id) throw new Error(wave5Text('Could not start research'));
      attachResearchJob(res.job_id);
    } catch (e) {
      msg.textContent = e.message;
      msg.style.color = '#ff7a8a';
    }
    btn.disabled = false;
    btn.innerHTML = wave5Text('<svg viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2"><circle cx="10" cy="10" r="7"/><path d="M10 6v8M6 10h8"/></svg> Start research');
  }

  // ── SSE streaming ──────────────────────────────────────────────────────
  function attachResearchJob(jobId) {
    const es = new EventSource(daemonUrl() + '/api/research/stream/' + jobId);
    researchJobs[jobId] = { es, phase: 'queued' };

    es.onmessage = function (e) {
      try {
        const d = JSON.parse(e.data);
        researchJobs[jobId].phase = d.phase || 'running';
        researchJobs[jobId].pct = d.percent;
        researchJobs[jobId].msg = d.message || '';
        renderResearchJobs();
        if (['done', 'error', 'cancelled'].includes(d.phase)) finish();
      } catch (_) {}
    };
    es.onerror = () => {
      $('research-start-msg').textContent = wave5Text('Progress stream interrupted. Refresh the library to check for results.');
      finish();
    };
    function finish() {
      es.close();
      if (researchJobs[jobId]?.phase === 'error') $('research-start-msg').textContent = researchJobs[jobId].msg || wave5Text('Error');
      setTimeout(function () {
        delete researchJobs[jobId];
        renderResearchJobs();
        loadResearchLibrary();
      }, 2000);
    }
    renderResearchJobs();
  }

  // ── Cancel ─────────────────────────────────────────────────────────────
  async function cancelResearch(jobId) {
    try {
      await api('/api/research/cancel/' + jobId, { method: 'POST' });
      if (researchJobs[jobId]) {
        researchJobs[jobId].es.close();
        delete researchJobs[jobId];
        renderResearchJobs();
        loadResearchLibrary();
      }
    } catch (e) { $('research-start-msg').textContent = e.message; }
  }

  // ── Render job cards ───────────────────────────────────────────────────
  function renderResearchJobs() {
    const container = $('research-jobs-list');
    const ids = Object.keys(researchJobs);
    if (!ids.length) { container.replaceChildren(); $('research-jobs-section').style.display = 'none'; return; }
    $('research-jobs-section').style.display = $('research-report-viewer').style.display === 'none' ? 'block' : 'none';

    const labels = {
      queued: wave5Text('Waiting...'), starting: wave5Text('Starting...'), planning: wave5Text('Planning'),
      searching: wave5Text('Searching'), extracting: wave5Text('Extracting'), synthesizing: wave5Text('Synthesizing'),
      deciding: wave5Text('Deciding'), finalizing: wave5Text('Finalizing'), done: wave5Text('Completed'),
      cancelled: wave5Text('Canceled'), error: wave5Text('Error')
    };
    for (const row of [...container.children]) if (!researchJobs[row.dataset.job]) row.remove();
    for (const id of ids) {
      const job = researchJobs[id];
      if (!job.row) {
        const row = document.createElement('div');
        row.className = 'wave5-job-card';
        row.dataset.job = id;
        row.innerHTML = `<div class="head"><span class="id">#${esc(id.slice(0,8))}</span><strong role="status"></strong></div>
          <progress max="100"></progress><p></p><button class="wave1-btn danger sm">${wave5Text('Cancel')}</button>`;
        row.querySelector('button').addEventListener('click', () => cancelResearch(id));
        container.append(row);
        job.row = row;
      }
      const label = labels[job.phase] || job.phase;
      const progress = job.row.querySelector('progress');
      progress.setAttribute('aria-label', label);
      if (Number.isFinite(job.pct)) progress.value = job.pct;
      else progress.removeAttribute('value');
      job.row.querySelector('strong').textContent = label + (Number.isFinite(job.pct) ? ' · ' + job.pct + '%' : '');
      job.row.querySelector('p').textContent = job.msg || '';
      job.row.querySelector('button').hidden = ['done', 'cancelled', 'error'].includes(job.phase);
    }
  }

  // ── Library ────────────────────────────────────────────────────────────
  async function loadResearchLibrary() {
    var container = $('research-library-list');
    if (!container) return;
    try {
      var sessions = await api('/api/research/library');
      if (!Array.isArray(sessions) || !sessions.length) {
        container.innerHTML = wave5Text('<div class="wave1-empty">No completed research yet</div>');
        return;
      }
      container.innerHTML = sessions.map(function (s) {
        var date = s.created_at ? new Date(s.created_at).toLocaleDateString(document.documentElement.lang || wave5Text('en-US')) : '';
        var badge = s.status === 'done' ? wave5Text('<span style="color:var(--green,#3fb950);font-size:11px">Completed</span>') :
                    s.status === 'error' ? wave5Text('<span style="color:#ff7a8a;font-size:11px">Error</span>') :
                    '<span style="color:var(--text-tertiary);font-size:11px">' + esc(s.status) + '</span>';
        return '<button type="button" class="wave5-lib-item" data-report="' + esc(s.id) + '">' +
          '<span>' + esc((s.query || '').slice(0,90)) + (s.query && s.query.length > 90 ? '…' : '') +
          '<span class="meta">' + date + ' · ' + (s.rounds||0) + wave5Text(' rounds') + ' · ' + (s.sources||0) + wave5Text(' sources') + (s.category ? ' · ' + esc(s.category) : '') + '</span></span>' +
          badge + '</button>';
      }).join('');
    } catch (e) {
      console.error('wave5: library load failed', e);
      container.innerHTML = wave5Text('<div class="wave1-empty" style="color:#ff7a8a">Could not load the research library</div>');
    }
  }

  // ── Report viewer ──────────────────────────────────────────────────────
  function viewResearchReport(sessionId) {
    $('research-form-card').style.display = 'none';
    $('research-jobs-section').style.display = 'none';
    $('research-library-list').style.display = 'none';
    $('btn-refresh-library').parentElement.style.display = 'none';
    var viewer = $('research-report-viewer');
    viewer.style.display = 'block';
    viewer.dataset.sessionId = sessionId;
    $('research-report-iframe').title = wave5Text('Research report');
    $('research-report-iframe').src = daemonUrl() + '/api/research/report/' + sessionId;
    $('btn-report-back').focus();
    viewer.scrollIntoView?.({ block: 'start' });
  }

  function backToLibrary() {
    $('research-report-viewer').style.display = 'none';
    $('research-form-card').style.display = '';
    $('research-jobs-section').style.display = Object.keys(researchJobs).length ? 'block' : 'none';
    $('research-library-list').style.display = '';
    $('btn-refresh-library').parentElement.style.display = '';
    $('btn-refresh-library').focus();
    loadResearchLibrary();
  }

  async function spinoffResearch() {
    var sessionId = $('research-report-viewer').dataset.sessionId;
    if (!sessionId) return;
    try {
      var res = await api('/api/research/spinoff/' + sessionId, { method: 'POST' });
      if (res && res.session_id) {
        document.dispatchEvent(new CustomEvent('mlx:open-chat-session', { detail: res.session_id }));
      }
    } catch (e) { console.error(e); }
  }

  async function deleteResearch() {
    var sessionId = $('research-report-viewer').dataset.sessionId;
    if (!sessionId || !confirm(wave5Text('Delete this research session?'))) return;
    try {
      await api('/api/research/' + sessionId, { method: 'DELETE' });
      backToLibrary();
    } catch (e) { console.error(e); }
  }

  // ═════════════════════════════════════════════════════════════════════════
  // HARDWARE & MODEL FIT
  // ═════════════════════════════════════════════════════════════════════════

  const GPU_PRESETS = [
    { id: 'current', name: wave5Text('Use detected hardware'), vramGb: null, backend: null },
    { id: 'rtx-5090', name: 'NVIDIA GeForce RTX 5090', vramGb: 32, backend: 'cuda' },
    { id: 'rtx-5080', name: 'NVIDIA GeForce RTX 5080', vramGb: 16, backend: 'cuda' },
    { id: 'rtx-5070', name: 'NVIDIA GeForce RTX 5070', vramGb: 12, backend: 'cuda' },
    { id: 'rtx-4090', name: 'NVIDIA GeForce RTX 4090', vramGb: 24, backend: 'cuda' },
    { id: 'rtx-4080', name: 'NVIDIA GeForce RTX 4080', vramGb: 16, backend: 'cuda' },
    { id: 'rtx-4070', name: 'NVIDIA GeForce RTX 4070', vramGb: 12, backend: 'cuda' },
    { id: 'rtx-3090', name: 'NVIDIA GeForce RTX 3090', vramGb: 24, backend: 'cuda' },
    { id: 'rtx-3080', name: 'NVIDIA GeForce RTX 3080', vramGb: 10, backend: 'cuda' },
    { id: 'rtx-3060', name: 'NVIDIA GeForce RTX 3060', vramGb: 12, backend: 'cuda' },
    { id: 'rx-9070-xt', name: 'AMD Radeon RX 9070 XT', vramGb: 16, backend: 'rocm' },
    { id: 'rx-7900-xtx', name: 'AMD Radeon RX 7900 XTX', vramGb: 24, backend: 'rocm' },
    { id: 'rx-7900-xt', name: 'AMD Radeon RX 7900 XT', vramGb: 20, backend: 'rocm' },
    { id: 'rx-7800-xt', name: 'AMD Radeon RX 7800 XT', vramGb: 16, backend: 'rocm' },
    { id: 'rx-7700-xt', name: 'AMD Radeon RX 7700 XT', vramGb: 12, backend: 'rocm' },
    { id: 'custom', name: 'Personalizada', vramGb: null, backend: null }
  ];

  // Apple Silicon Macs, newest first within each device. `memoryGb` lists the
  // unified memory sizes Apple sells for that chip in that device (first one
  // is the base config). The daemon looks up bandwidth and CPU cores by chip
  // name (crates/hardware-fit, apple_silicon_spec), so chips must be "M<n>"
  // optionally followed by Pro/Max/Ultra.
  const MAC_PRESETS = [
    { device: 'MacBook Air', chip: 'M5', memoryGb: [16, 24, 32] },
    { device: 'MacBook Air', chip: 'M4', memoryGb: [16, 24, 32] },
    { device: 'MacBook Air', chip: 'M3', memoryGb: [8, 16, 24] },
    { device: 'MacBook Air', chip: 'M2', memoryGb: [8, 16, 24] },
    { device: 'MacBook Air', chip: 'M1', memoryGb: [8, 16] },
    { device: 'MacBook Pro', chip: 'M5 Max', memoryGb: [36, 48, 64, 128] },
    { device: 'MacBook Pro', chip: 'M5 Pro', memoryGb: [24, 48, 64] },
    { device: 'MacBook Pro', chip: 'M5', memoryGb: [16, 24, 32] },
    { device: 'MacBook Pro', chip: 'M4 Max', memoryGb: [36, 48, 64, 128] },
    { device: 'MacBook Pro', chip: 'M4 Pro', memoryGb: [24, 48] },
    { device: 'MacBook Pro', chip: 'M4', memoryGb: [16, 24, 32] },
    { device: 'MacBook Pro', chip: 'M3 Max', memoryGb: [36, 48, 64, 96, 128] },
    { device: 'MacBook Pro', chip: 'M3 Pro', memoryGb: [18, 36] },
    { device: 'MacBook Pro', chip: 'M3', memoryGb: [8, 16, 24] },
    { device: 'MacBook Pro', chip: 'M2 Max', memoryGb: [32, 64, 96] },
    { device: 'MacBook Pro', chip: 'M2 Pro', memoryGb: [16, 32] },
    { device: 'MacBook Pro', chip: 'M2', memoryGb: [8, 16, 24] },
    { device: 'MacBook Pro', chip: 'M1 Max', memoryGb: [32, 64] },
    { device: 'MacBook Pro', chip: 'M1 Pro', memoryGb: [16, 32] },
    { device: 'MacBook Pro', chip: 'M1', memoryGb: [8, 16] },
    { device: 'Mac mini', chip: 'M6', memoryGb: [16, 24, 32] },
    { device: 'Mac mini', chip: 'M5 Pro', memoryGb: [24, 48, 64] },
    { device: 'Mac mini', chip: 'M4 Pro', memoryGb: [24, 48, 64] },
    { device: 'Mac mini', chip: 'M4', memoryGb: [16, 24, 32] },
    { device: 'Mac mini', chip: 'M2 Pro', memoryGb: [16, 32] },
    { device: 'Mac mini', chip: 'M2', memoryGb: [8, 16, 24] },
    { device: 'Mac mini', chip: 'M1', memoryGb: [8, 16] },
    { device: 'Mac Studio', chip: 'M5 Ultra', memoryGb: [96, 256, 512] },
    { device: 'Mac Studio', chip: 'M5 Max', memoryGb: [36, 48, 64, 128] },
    { device: 'Mac Studio', chip: 'M3 Ultra', memoryGb: [96, 256, 512] },
    { device: 'Mac Studio', chip: 'M4 Max', memoryGb: [36, 48, 64, 128] },
    { device: 'Mac Studio', chip: 'M2 Ultra', memoryGb: [64, 128, 192] },
    { device: 'Mac Studio', chip: 'M2 Max', memoryGb: [32, 64, 96] },
    { device: 'Mac Studio', chip: 'M1 Ultra', memoryGb: [64, 128] },
    { device: 'Mac Studio', chip: 'M1 Max', memoryGb: [32, 64] },
    { device: 'iMac', chip: 'M6', memoryGb: [16, 24, 32] },
    { device: 'iMac', chip: 'M4', memoryGb: [16, 24, 32] },
    { device: 'iMac', chip: 'M3', memoryGb: [8, 16, 24] },
    { device: 'iMac', chip: 'M1', memoryGb: [8, 16] },
    { device: 'Mac Pro', chip: 'M2 Ultra', memoryGb: [64, 128, 192] }
  ].map(function (p) {
    var slug = function (s) { return s.toLowerCase().replace(/[^a-z0-9]+/g, '-'); };
    return {
      id: 'mac-' + slug(p.device) + '-' + slug(p.chip),
      device: p.device,
      chipName: 'Apple ' + p.chip,
      label: p.device + ' (' + p.chip + ')',
      memoryGb: p.memoryGb
    };
  });

  function findMacPreset(id) {
    return MAC_PRESETS.find(function (p) { return p.id === id; }) || null;
  }

  // Adds one <optgroup> per Mac device just before "Personalizada".
  function populateMacPresets() {
    var select = $('hw-sim-gpu-preset');
    var customOption = select.querySelector('option[value="custom"]');
    var groups = {};
    MAC_PRESETS.forEach(function (p) {
      if (!groups[p.device]) {
        groups[p.device] = document.createElement('optgroup');
        groups[p.device].label = 'Mac · ' + p.device;
        select.insertBefore(groups[p.device], customOption);
      }
      var option = document.createElement('option');
      option.value = p.id;
      option.textContent = p.label;
      groups[p.device].appendChild(option);
    });
  }

  // A Mac has one unified memory pool, so the discrete-GPU fields (count,
  // VRAM, system RAM, backend) give way to a single memory picker.
  function setMacMode(preset) {
    var isMac = !!preset;
    ['hw-sim-gpu-count-box', 'hw-sim-vram-box', 'hw-sim-ram-preset-box', 'hw-sim-backend-box'].forEach(function (id) {
      $(id).style.display = isMac ? 'none' : '';
    });
    $('hw-sim-mac-memory-box').style.display = isMac ? 'block' : 'none';
    $('hw-sim-mac-note').style.display = isMac ? 'block' : 'none';

    var memorySelect = $('hw-sim-mac-memory');
    memorySelect.innerHTML = '';
    if (!isMac) return;

    $('hw-sim-ram-preset').value = 'current';
    $('hw-sim-ram-custom-box').style.display = 'none';
    $('hw-sim-ram-custom').value = '';
    preset.memoryGb.forEach(function (gb) {
      var option = document.createElement('option');
      option.value = String(gb);
      option.textContent = gb + ' GB';
      memorySelect.appendChild(option);
    });
  }

  var hwProfile = null;
  var hwSimulation = null;

  function parseOptionalInt(raw) {
    if (raw === '' || raw == null) return null;
    var n = parseInt(raw, 10);
    return Number.isNaN(n) ? null : n;
  }

  function parseOptionalFloat(raw) {
    if (raw === '' || raw == null) return null;
    var n = parseFloat(raw);
    return Number.isNaN(n) ? null : n;
  }

  function updateModeBadge() {
    var badge = $('hw-mode-badge');
    if (!badge) return;
    if (hwSimulation) {
      badge.textContent = wave5Text('Mode: Simulated') + (hwSimulation.deviceLabel ? ' · ' + hwSimulation.deviceLabel : '');
      badge.style.background = 'rgba(57, 208, 216, 0.15)';
      badge.style.borderColor = 'var(--cyan,#39d0d8)';
      badge.style.color = 'var(--cyan,#39d0d8)';
      badge.style.fontWeight = '700';
    } else {
      badge.textContent = wave5Text('Mode: Detected');
      badge.style.background = 'var(--bg-deep,#0c0c18)';
      badge.style.borderColor = 'var(--border,#2a2a44)';
      badge.style.color = 'var(--text-tertiary,#8a8aa0)';
      badge.style.fontWeight = '600';
    }
  }

  function onGpuPresetChange() {
    var presetId = $('hw-sim-gpu-preset').value;
    var customBox = $('hw-sim-gpu-custom-box');
    var vramInput = $('hw-sim-vram');
    var backendSelect = $('hw-sim-backend');
    var countInput = $('hw-sim-gpu-count');

    var macPreset = findMacPreset(presetId);
    setMacMode(macPreset);
    if (macPreset) {
      customBox.style.display = 'none';
      $('hw-sim-gpu-custom-name').value = '';
      vramInput.value = '';
      backendSelect.value = '';
      return;
    }

    if (presetId === 'custom') {
      customBox.style.display = 'block';
      if (!countInput.value || countInput.value === '0') countInput.value = '1';
    } else if (presetId === 'current') {
      customBox.style.display = 'none';
      $('hw-sim-gpu-custom-name').value = '';
      vramInput.value = '';
      backendSelect.value = '';
    } else {
      customBox.style.display = 'none';
      $('hw-sim-gpu-custom-name').value = '';
      var preset = GPU_PRESETS.find(function (p) { return p.id === presetId; });
      if (preset) {
        if (preset.vramGb != null) vramInput.value = preset.vramGb;
        if (preset.backend) backendSelect.value = preset.backend;
        if (!countInput.value || countInput.value === '0') countInput.value = '1';
      }
    }
  }

  function onRamPresetChange() {
    var ramPreset = $('hw-sim-ram-preset').value;
    var customBox = $('hw-sim-ram-custom-box');
    if (ramPreset === 'custom') {
      customBox.style.display = 'block';
    } else {
      customBox.style.display = 'none';
      $('hw-sim-ram-custom').value = '';
    }
  }

  function onBackendChange() {
    var backend = $('hw-sim-backend').value;
    var countInput = $('hw-sim-gpu-count');
    var vramInput = $('hw-sim-vram');
    if (backend === 'cpu') {
      countInput.value = '0';
      vramInput.value = '';
    } else if (backend && (countInput.value === '0' || !countInput.value)) {
      countInput.value = '1';
    }
  }

  function buildHardwareOverrideParams() {
    if (!hwSimulation) return '';
    var p = '&manual_mode=true';
    if (hwSimulation.gpuName) p += '&manual_gpu_name=' + encodeURIComponent(hwSimulation.gpuName);
    if (hwSimulation.gpuCount != null) p += '&manual_gpu_count=' + hwSimulation.gpuCount;
    if (hwSimulation.vramGb != null) p += '&manual_vram_gb=' + hwSimulation.vramGb;
    if (hwSimulation.ramGb != null) p += '&manual_ram_gb=' + hwSimulation.ramGb;
    if (hwSimulation.backend) p += '&manual_backend=' + encodeURIComponent(hwSimulation.backend);
    if (hwSimulation.unifiedMemoryGb != null) p += '&manual_unified_memory_gb=' + hwSimulation.unifiedMemoryGb;
    if (hwSimulation.ignoreDetectedGpu) p += '&ignore_detected_gpu=true';
    if (hwSimulation.ignoreDetectedRam) p += '&ignore_detected_ram=true';
    return p;
  }

  function readSimulationFromForm() {
    var presetId = $('hw-sim-gpu-preset').value;

    var macPreset = findMacPreset(presetId);
    if (macPreset) {
      var memoryGb = parseOptionalFloat($('hw-sim-mac-memory').value);
      if (memoryGb == null || macPreset.memoryGb.indexOf(memoryGb) < 0) {
        throw new Error(wave5Text('Select unified memory for the ') + macPreset.label + '.');
      }
      return {
        deviceLabel: macPreset.label + ' · ' + memoryGb + ' GB',
        gpuName: macPreset.chipName,
        unifiedMemoryGb: memoryGb,
        gpuCount: null,
        vramGb: null,
        ramGb: null,
        backend: null,
        ignoreDetectedGpu: true,
        ignoreDetectedRam: true
      };
    }

    var customName = $('hw-sim-gpu-custom-name').value.trim();
    var gpuCount = parseOptionalInt($('hw-sim-gpu-count').value);
    var vramGb = parseOptionalFloat($('hw-sim-vram').value);
    var ramPreset = $('hw-sim-ram-preset').value;
    var ramGb = null;
    if (ramPreset === 'custom') {
      ramGb = parseOptionalFloat($('hw-sim-ram-custom').value);
    } else if (ramPreset !== 'current') {
      ramGb = parseOptionalFloat(ramPreset);
    }
    var backend = $('hw-sim-backend').value || null;

    var gpuName = null;
    var isPreset = presetId !== 'current' && presetId !== 'custom';
    if (isPreset) {
      var preset = GPU_PRESETS.find(function (p) { return p.id === presetId; });
      if (preset) {
        gpuName = preset.name;
        if (!backend && preset.backend) backend = preset.backend;
        if (vramGb == null && preset.vramGb != null) vramGb = preset.vramGb;
      }
    } else if (presetId === 'custom') {
      gpuName = customName || wave5Text('Custom GPU');
    }

    if (gpuCount == null) {
      if (backend === 'cpu') gpuCount = 0;
      else if (gpuName || vramGb != null) gpuCount = 1;
    }

    if (gpuCount != null && (gpuCount < 0 || gpuCount > 8)) {
      throw new Error(wave5Text('GPU count must be between 0 and 8.'));
    }
    if (gpuCount != null && gpuCount > 0 && (vramGb == null || vramGb <= 0)) {
      throw new Error(wave5Text('Enter a VRAM amount greater than zero for each GPU.'));
    }
    if (ramPreset === 'custom' && (ramGb == null || ramGb < 4)) {
      throw new Error(wave5Text('Custom simulated RAM must be at least 4 GB.'));
    }
    if (ramGb != null && ramGb < 4) {
      throw new Error(wave5Text('Simulated RAM must be at least 4 GB.'));
    }
    if (backend === 'cpu' && gpuCount != null && gpuCount > 0) {
      throw new Error(wave5Text('The CPU-only backend requires zero GPUs.'));
    }
    if (gpuCount != null && gpuCount > 0 && !backend) {
      throw new Error(wave5Text('Select a backend to simulate a GPU.'));
    }

    var isGpuSimulated = presetId !== 'current' || (gpuCount != null && gpuCount >= 0) || vramGb != null || backend != null;
    var isRamSimulated = ramGb != null;

    if (!isGpuSimulated && !isRamSimulated) {
      return null;
    }

    return {
      gpuName: gpuName,
      gpuCount: gpuCount,
      vramGb: vramGb,
      ramGb: ramGb,
      backend: backend,
      ignoreDetectedGpu: isGpuSimulated,
      ignoreDetectedRam: isRamSimulated
    };
  }

  // ── Scan hardware ──────────────────────────────────────────────────────
  async function scanHardware(fresh) {
    if (fresh) {
      hwSimulation = null;
      updateModeBadge();
    }
    const request = ++rankingRequest;
    profilesRequest++;
    $('hw-models-section').style.display = 'none';
    $('hw-cards').innerHTML = wave5Text('<div class="wave1-empty">Scanning hardware...</div>');
    try {
      const hardware = await api('/api/hwfit/system?fresh=' + fresh);
      if (request !== rankingRequest) return;
      hwProfile = hardware;
      updateModeBadge();
      renderHardwareCards();
      loadModelRanking();
      $('hw-models-section').style.display = 'block';
    } catch (e) {
      if (request !== rankingRequest) return;
      hwProfile = null;
      $('hw-cards').innerHTML = wave5Text('<div class="wave1-empty" style="color:#ff7a8a">Could not scan hardware: ') + esc(e.message) + '</div>';
    }
  }

  // The daemon reports memory capacity, not live GPU utilization.
  function renderHardwareCards() {
    const h = hwProfile;
    const unified = h.platform === 'macos' && h.primary_backend === 'metal' && !h.is_cpu_only;
    const fmt = value => Number.isFinite(value) ? value.toLocaleString(document.documentElement.lang, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) : '—';
    const free = h.ram_gb > 0 && h.available_ram_gb >= 0 && h.available_ram_gb <= h.ram_gb && Number.isFinite(h.available_ram_gb)
      ? Math.round(h.available_ram_gb * 100 / h.ram_gb) : null;
    const devices = (h.gpus || []).map(gpu =>
      `<strong>${esc(gpu.name)}</strong>${h.gpus.length > 1 ? `<span>${fmt(gpu.vram_gb)} GB · ${esc(gpu.backend.toUpperCase())}</span>` : ''}`).join('');
    const time = new Date(h.detected_at);
    const gpu = unified
      ? wave5Text('Integrated GPU · ') + fmt(h.total_vram_gb) + wave5Text(' GB available to the GPU')
      : fmt(h.total_vram_gb) + ' GB VRAM';
    const memory = unified ? wave5Text('Unified memory') : 'RAM';
    const label = hwSimulation ? wave5Text('Simulated availability') : wave5Text('Available');
    $('hw-cards').innerHTML = `
      <div class="hardware-map">
        <div class="ram-view">
          <div class="ram-gauge" aria-hidden="true">
            <svg viewBox="0 0 120 120" fill="none">
              <circle cx="60" cy="60" r="56" stroke="var(--border-hover)" stroke-dasharray="1 4" stroke-width="5" />
              <circle cx="60" cy="60" r="47" stroke="var(--border)" stroke-width="8" />
              ${free !== null ? `<circle cx="60" cy="60" r="47" stroke="var(--cyan)" stroke-width="8" pathLength="100" stroke-dasharray="${free} 100" transform="rotate(-90 60 60)" />` : ''}
            </svg>
            <b>${free !== null ? free + '%' : '—'}</b>
          </div>
          <div><small>${memory} · ${label}</small>
            <strong>${fmt(h.available_ram_gb)} <span>/ ${fmt(h.ram_gb)} GB</span></strong>
            <span>${unified ? wave5Text('Unified memory') + wave5Text(' · shared by CPU and GPU') : esc(h.platform)}</span>
            ${!hwSimulation && !Number.isNaN(time.getTime()) ? `<time>${wave5Text('Snapshot')} · ${time.toLocaleTimeString(document.documentElement.lang)}</time>` : ''}
          </div>
        </div>
        <div><small>CPU</small><strong>${esc(h.cpu_name)}</strong><span>${esc(h.cpu_cores)} ${wave5Text('cores')}</span></div>
        <div><small>GPU · ${esc(h.primary_backend.toUpperCase())}</small>
          ${devices || `<strong>${wave5Text('No GPU detected (CPU only)')}</strong>`}
          ${devices ? `<span>${gpu}${unified && h.ram_gb > 0 ? ' · ≈' + Math.round(h.total_vram_gb / h.ram_gb * 100) + wave5Text('% of unified memory') : ''}</span>` : ''}
        </div>
      </div>`;
  }

  const profileRow = document.createElement('tr');
  profileRow.className = 'hw-profile-row';
  const profileCell = profileRow.insertCell();
  profileCell.colSpan = 8;
  // Keep the same profiles element and ID across ranking refreshes.
  const profilesSection = $('hw-profiles-section');
  const profilesList = $('hw-profiles-list');
  profileCell.appendChild(profilesSection);
  let rankingRequest = 0;
  let profilesRequest = 0;
  async function loadModelRanking() {
    const request = ++rankingRequest;
    profilesRequest++;
    profileRow.hidden = true;
    const tbody = $('hw-model-table-body');
    tbody.innerHTML = wave5Text('<tr><td colspan="8" class="wave1-empty">Ranking models...</td></tr>');
    try {
      const params = new URLSearchParams({ sort: $('hw-sort').value, use_case: $('hw-use-case').value, fit_only: $('hw-fit-only').checked });
      const data = await api('/api/hwfit/models?' + params + buildHardwareOverrideParams());
      if (request !== rankingRequest) return;
      if (!Array.isArray(data.models)) throw new Error(wave5Text('Invalid ranking data'));
      if (data.hardware) {
        hwProfile = data.hardware;
        renderHardwareCards();
      }
      updateModeBadge();
      tbody.innerHTML = data.models.map(m => {
        const score = Number.isFinite(m.composite_score) ? Math.round(m.composite_score) : null;
        const name = m.model.name || m.model.id;
        const info = [m.model.id !== name && m.model.id, m.model.has_vision && wave5Text('Vision'), m.model.is_moe && 'MoE'].filter(Boolean);
        const fit = { excellent: wave5Text('Excellent'), good: wave5Text('Good'), tight: wave5Text('Tight'), poor: wave5Text('Poor'), impossible: wave5Text('Insufficient') };
        return `<tr data-fit="${esc(m.fit_level)}">
          <td><button type="button" aria-controls="hw-profiles-section" aria-expanded="false">${esc(name)}</button>
          <small>${esc(info.join(' · '))}</small></td>
          <td>${m.model.params_b.toFixed(1)}B</td>
          <td>${esc(m.recommended_quant)}<small>${m.estimated_ctx ? m.estimated_ctx.toLocaleString(document.documentElement.lang) + ' ctx' : ''}</small></td>
          <td>${m.estimated_vram_gb.toFixed(1)} GB</td>
          <td>${m.estimated_tps.toFixed(0)} tok/s</td>
          <td>${esc(fit[m.fit_level] || m.fit_level)}</td>
          <td><div class="fit-score">${score ?? '—'}${score !== null ? `<span aria-hidden="true"><i style="width:${Math.max(0, Math.min(score, 100))}%"></i></span>` : ''}</div></td>
          <td><button type="button" class="wave1-btn ghost sm" data-download>${wave5Text('Download ').trim()}</button></td></tr>`;
      }).join('') || `<tr><td colspan="8" class="wave1-empty">${wave5Text('No models match these settings.')}</td></tr>`;
      tbody.querySelectorAll('tr[data-fit]').forEach((row, i) => {
        const rating = data.models[i];
        for (let col = 1; col <= 6; col++) row.cells[col].dataset.metric = headings[col].textContent;
        row.addEventListener('click', event => {
          if (event.target.closest('[data-download]')) return downloadModel(rating.model.id);
          const current = tbody.querySelector('[aria-expanded="true"]');
          const trigger = row.querySelector('[aria-controls]');
          current?.setAttribute('aria-expanded', 'false');
          if (current === trigger) {
            profilesRequest++;
            profileRow.hidden = true;
            return;
          }
          trigger.setAttribute('aria-expanded', 'true');
          row.after(profileRow);
          profileRow.hidden = false;
          showServeProfiles(rating);
        });
      });
    } catch (e) {
      if (request !== rankingRequest) return;
      if (!hwProfile) $('hw-cards').textContent = wave5Text('Could not apply the simulation');
      console.error('wave5: model ranking failed', e);
      tbody.innerHTML = wave5Text('<tr><td colspan="8" class="wave1-empty" style="color:#ff7a8a">Could not load model rankings</td></tr>');
    }
  }

  // ── Serve profiles ─────────────────────────────────────────────────────
  async function showServeProfiles({ model, warning }) {
    const request = ++profilesRequest;
    profilesSection.style.display = 'block';
    const list = profilesList;
    profilesSection.querySelector('h3').textContent = wave5Text('Serving profiles') + ' · ' + model.name;
    list.innerHTML = wave5Text('<div class="wave1-empty">Loading serving profiles...</div>');

    try {
      const query = new URLSearchParams({ model_id: model.id, params_b: model.params_b, architecture: model.architecture,
        is_moe: Boolean(model.is_moe), context_length: model.context_length || 4096 });
      if (model.default_quant) query.set('default_quant', model.default_quant);
      if (model.active_params_b) query.set('active_params_b', model.active_params_b);
      const profiles = await api('/api/hwfit/profiles?' + query + buildHardwareOverrideParams());
      if (request !== profilesRequest) return;

      if (!profiles.length) { list.textContent = wave5Text('No profiles available for this model.'); return; }
      list.innerHTML = (warning ? `<p class="hw-warning">${esc(warning)}</p>` : '') + profiles.map(function (p) {
        var bg = p.fits ? 'var(--bg-elevated,#16162a)' : 'rgba(255,122,138,0.08)';
        return '<div class="wave5-profile-card" style="background:' + bg + '">' +
          '<div style="font-weight:700;font-size:13px;margin-bottom:8px">' + esc(p.name) + '</div>' +
          '<div style="font-size:12px;color:var(--text-secondary);line-height:1.7">' +
          '<div>Quant: <strong>' + esc(p.quant) + '</strong></div>' +
          '<div>' + wave5Text('GPU layers') + ' <strong>' + (p.n_gpu_layers === -1 ? wave5Text('All') : p.n_gpu_layers) + '</strong></div>' +
          '<div>Cache: <strong>' + esc(p.cache_type) + '</strong></div>' +
          wave5Text('<div>Context: <strong>') + p.context_size.toLocaleString(document.documentElement.lang || 'en-US') + '</strong></div>' +
          '<div>' + wave5Text('Est. memory') + ' <strong>' + p.estimated_vram_gb.toFixed(1) + ' GB</strong></div>' +
          (p.note ? '<div style="margin-top:6px;font-style:italic;color:var(--text-tertiary);font-size:11px">' + esc(p.note) + '</div>' : '') +
          '</div></div>';
      }).join('');
    } catch (e) {
      if (request !== profilesRequest) return;
      list.innerHTML = wave5Text('<div class="wave1-empty" style="color:#ff7a8a">Could not load serving profiles</div>');
    }
    profilesSection.scrollIntoView?.({ block: 'nearest' });
  }

  // ── Simulate hardware ──────────────────────────────────────────────────
  async function applySimulatedHardware() {
    try {
      var sim = readSimulationFromForm();
      if (!sim) {
        await resetHardwareSimulation();
        return;
      }
      hwSimulation = sim;
      hwProfile = null;
      $('hw-cards').innerHTML = wave5Text('<div class="wave1-empty">Scanning hardware...</div>');
      updateModeBadge();
      $('hw-models-section').style.display = 'block';
      await loadModelRanking();
    } catch (e) {
      console.error('wave5: simulation failed', e);
      alert(e.message || wave5Text('Could not apply the simulation'));
    }
  }

  async function resetHardwareSimulation() {
    hwSimulation = null;
    $('hw-sim-gpu-preset').value = 'current';
    setMacMode(null);
    $('hw-sim-gpu-custom-box').style.display = 'none';
    $('hw-sim-gpu-custom-name').value = '';
    $('hw-sim-gpu-count').value = '1';
    $('hw-sim-vram').value = '';
    $('hw-sim-ram-preset').value = 'current';
    $('hw-sim-ram-custom-box').style.display = 'none';
    $('hw-sim-ram-custom').value = '';
    $('hw-sim-backend').value = '';
    updateModeBadge();
    await scanHardware(false);
  }

  // ── Download model via catalog ─────────────────────────────────────────
  async function downloadModel(modelId) {
    if (!confirm(wave5Text('Download ') + modelId + '?')) return;
    try {
      const res = await api('/catalog/downloads', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ model_id: modelId, source: 'huggingface' })
      });
      if (!res?.id && !res?.job_id) throw new Error(wave5Text('Could not start download.'));
      alert(wave5Text('Download started: ') + (res.id || res.job_id));
    } catch (e) { alert(e.message); }
  }

  // ═════════════════════════════════════════════════════════════════════════
  // EVENT BINDINGS + INIT
  // ═════════════════════════════════════════════════════════════════════════



  const ranking = $('hw-models-section');
  const tools = ranking.querySelector('.wave1-toolbar');
  tools.insertAdjacentHTML('beforeend', `<label class="wave1-chk"><input type="checkbox" id="hw-fit-only">${wave5Text('Filter by fit')}</label>`);
  tools.insertAdjacentHTML('afterend', `<p class="fit-note">${wave5Text('Estimates for the selected hardware and task. Open a model to inspect serving profiles.')}</p>`);
  ranking.querySelector('h3').removeAttribute('style');
  ranking.querySelector('h3').textContent = wave5Text('Model estimates');
  const headings = ranking.querySelectorAll('th');
  headings[1].textContent = wave5Text('Parameters');
  headings[2].textContent = wave5Text('Quantization');
  headings[3].textContent = wave5Text('Est. memory');
  headings[4].textContent = wave5Text('Est. speed');
  headings[5].textContent = wave5Text('Fit');
  headings[6].textContent = wave5Text('Score');
  $('hw-sort').querySelector('[value="score"]').textContent = wave5Text('Score');
  $('panel-hardware').querySelector('h2').textContent = wave5Text('Hardware & model fit');
  $('hw-fit-only').addEventListener('change', loadModelRanking);
  $('hw-sort').setAttribute('aria-label', wave5Text('Sort models'));
  $('hw-use-case').setAttribute('aria-label', wave5Text('Task'));
  $('hw-cards').setAttribute('aria-live', 'polite');
  $('research-model').setAttribute('aria-label', wave5Text('Research model'));
  $('panel-research').querySelector('h2').textContent = wave5Text('Deep research');
  $('research-query').placeholder = wave5Text('Example: How do local models handle long documents?');
  for (const option of $('research-rounds').options) option.textContent = option.value + wave5Text(' rounds');
  $('research-provider').setAttribute('aria-label', wave5Text('Search provider'));
  $('research-category').setAttribute('aria-label', wave5Text('Category'));
  $('research-rounds').setAttribute('aria-label', wave5Text('Research rounds'));
  $('research-start-msg').setAttribute('role', 'status');
  $('research-library-list').setAttribute('aria-live', 'polite');

  // Button bindings
  $('btn-research-start').addEventListener('click', startResearch);
  $('research-library-list').addEventListener('click', event => {
    const report = event.target.closest('[data-report]');
    if (report) viewResearchReport(report.dataset.report);
  });
  $('btn-refresh-library').addEventListener('click', loadResearchLibrary);
  $('btn-report-back').addEventListener('click', backToLibrary);
  $('btn-report-pdf').addEventListener('click', function () { window.print(); });
  $('btn-report-html').addEventListener('click', function () {
    var sid = $('research-report-viewer').dataset.sessionId;
    if (sid) window.open(daemonUrl() + '/api/research/report/' + sid, '_blank');
  });
  $('btn-report-spinoff').addEventListener('click', spinoffResearch);
  $('btn-report-delete').addEventListener('click', deleteResearch);

  populateMacPresets();
  $('btn-hw-scan').addEventListener('click', function () { scanHardware(true); });
  $('btn-hw-sim-apply').addEventListener('click', applySimulatedHardware);
  $('btn-hw-sim-reset').addEventListener('click', resetHardwareSimulation);
  $('hw-sim-gpu-preset').addEventListener('change', onGpuPresetChange);
  $('hw-sim-ram-preset').addEventListener('change', onRamPresetChange);
  $('hw-sim-backend').addEventListener('change', onBackendChange);
  $('hw-sort').addEventListener('change', loadModelRanking);
  $('hw-use-case').addEventListener('change', loadModelRanking);

  // Tab-aware init: populate models + scan hardware when respective tab opens.
  // We hook into the existing switchTab by listening for clicks on tabs.
  document.querySelectorAll('.tab[data-panel]').forEach(function (tab) {
    tab.addEventListener('click', function () {
      var panel = tab.dataset.panel;
      if (panel === 'research') {
        populateResearchModels();
        loadResearchLibrary();
      }
      if (panel === 'hardware') {
        if (!hwProfile) scanHardware(false);
        else { updateModeBadge(); renderHardwareCards(); loadModelRanking(); }
      }
    });
  });

  console.log('Wave 5: Deep Research + Hardware Fit ready');
})();
