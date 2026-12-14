const wave1Text = globalThis.MLXPilotLocale?.createTranslator("wave1") ??
  ((message, ...values) => typeof message === "string" ? message : String.raw({ raw: message }, ...values));

/* MLX Pilot — Wave 1 features (Presets, Memory, History, Compare).
 *
 * Self-contained module loaded after app.js. It reuses the same daemon URL and
 * the generic tab switching in app.js (panels with class `.panel` + id
 * `panel-<name>` are shown/hidden automatically), and talks to the daemon's
 * /agent/presets, /agent/memory, /agent/sessions and /compare endpoints.
 */
(function () {
  'use strict';

  // ── daemon client ──────────────────────────────────────────────────────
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

  // ── tiny DOM helpers ────────────────────────────────────────────────────
  function esc(value) {
    return String(value == null ? '' : value)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }
  function $(id) { return document.getElementById(id); }
  function fmtDate(iso) {
    if (!iso) return '';
    const d = new Date(iso);
    if (isNaN(d.getTime())) return '';
    return d.toLocaleString(document.documentElement.lang || 'en-US');
  }
  let toastTimer = null;
  function toast(message, kind) {
    let box = $('wave1-toast');
    if (!box) {
      box = document.createElement('div');
      box.id = 'wave1-toast';
      box.setAttribute('role', 'status');
    }
    (document.querySelector('.wave1-modal[open]:last-child') || document.body).appendChild(box);
    box.textContent = message;
    box.className = 'wave1-toast show' + (kind === 'error' ? ' error' : '');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(function () { box.className = 'wave1-toast'; }, 2800);
  }

  // ── generic modal ────────────────────────────────────────────────────────
  function openModal(title, bodyHtml, onMount) {
    const dialog = document.createElement('dialog');
    dialog.className = 'wave1-modal';
    dialog.setAttribute('aria-label', title);
    dialog.innerHTML = `<h3>${esc(title)}<button type="button" class="wave1-btn ghost sm">×</button></h3><div class="mbody">${bodyHtml}</div>`;
    const close = () => dialog.close();
    const dismiss = dialog.querySelector('h3 button');
    dismiss.setAttribute('aria-label', globalThis.MLXPilotLocale?.createTranslator('index')('Cancel') ?? 'Cancel');
    dismiss.addEventListener('click', close);
    dialog.addEventListener('close', () => dialog.remove());
    dialog.setAttribute('closedby', 'any');
    dialog.querySelectorAll('[data-f]').forEach(input => {
      input.id = 'wave1-' + input.dataset.f;
      input.closest('.wave1-field').querySelector('label').htmlFor = input.id;
    });
    dialog.querySelector('input')?.setAttribute('autofocus', '');
    $('wave1-modal-root').appendChild(dialog);
    onMount(dialog.querySelector('.mbody'), close);
    dialog.showModal();
  }

  // ════════════════════════════════════════════════════════════════════════
  // PRESETS
  // ════════════════════════════════════════════════════════════════════════
  let presetCache = [];

  async function loadPresets() {
    try { presetCache = await api('/agent/presets'); } catch (_) { presetCache = []; }
    return presetCache;
  }

  function renderPresetMenu(menu) {
    if (!menu) {
      document.querySelectorAll('.preset-menu:not(.hidden)').forEach(renderPresetMenu);
      return;
    }
    let html = '';
    if (!presetCache.length) {
      html += wave1Text('<div class="preset-item" style="cursor:default;color:var(--text-tertiary,#8a8aa0)">No presets yet</div>');
    } else {
      presetCache.forEach(function (p) {
        html += `<button type="button" class="preset-item" data-apply="${esc(p.id)}">
          <span class="pname">${esc(p.name)}${p.favorite ? ' ★' : ''}</span>
          ${p.description ? `<span class="pdesc">${esc(p.description)}</span>` : ''}</button>`;
      });
    }
    html += '<div class="divider"></div>';
    html += `<button type="button" class="preset-item" data-manage="1"><span class="pname">${wave1Text('Manage presets')}…</span></button>`;
    menu.innerHTML = html;
  }

  function applyPresetToInput(preset, prefix) {
    const input = $(prefix ? 'agent-command-input' : 'chat-input');
    if (!input) { toast(wave1Text('Open Chat to use a preset'), 'error'); return; }
    const current = input.value || '';
    let composed = '';
    if (preset.system_prompt && preset.system_prompt.trim()) composed += preset.system_prompt.trim() + '\n\n';
    composed += (preset.prefix || '') + current + (preset.suffix || '');
    input.value = composed;
    input.dispatchEvent(new Event('input', { bubbles: true }));
    input.focus();
    const chip = $(prefix + 'preset-toggle');
    const label = $(prefix + 'preset-active-label');
    if (label) label.textContent = preset.name.length > 14 ? preset.name.slice(0, 13) + '…' : preset.name;
    if (chip) chip.classList.add('preset-on');
    toast('Preset "' + preset.name + wave1Text('" applied to the message'));
  }

  function presetFormHtml(p) {
    p = p || {};
    return wave1Text`
      <div class="wave1-field"><label>Name *</label><input class="wave1-input" data-f="name" value="${esc(p.name)}" placeholder="Example: Code reviewer"></div>
      <div class="wave1-field"><label>Description</label><input class="wave1-input" data-f="description" value="${esc(p.description)}"></div>
      <div class="wave1-field"><label>System prompt</label><textarea class="wave1-textarea" data-f="system_prompt" rows="3">${esc(p.system_prompt)}</textarea></div>
      <div class="two">
        <div class="wave1-field"><label>Prefix (before the message)</label><input class="wave1-input" data-f="prefix" value="${esc(p.prefix)}"></div>
        <div class="wave1-field"><label>Suffix (after the message)</label><input class="wave1-input" data-f="suffix" value="${esc(p.suffix)}"></div>
      </div>
      <div class="two">
        <div class="wave1-field"><label>Preferred model (optional)</label><input class="wave1-input" data-f="model_id" value="${esc(p.model_id)}"></div>
        <div class="wave1-field"><label>Tags (comma-separated)</label><input class="wave1-input" data-f="tags" value="${esc((p.tags||[]).join(', '))}"></div>
      </div>
      <div class="two">
        <div class="wave1-field"><label>Temperature</label><input class="wave1-input" type="number" step="0.05" min="0" max="2" data-f="temperature" value="${p.temperature != null ? p.temperature : ''}"></div>
        <div class="wave1-field"><label>Max tokens</label><input class="wave1-input" type="number" min="1" data-f="max_tokens" value="${p.max_tokens != null ? p.max_tokens : ''}"></div>
      </div>
      <div class="wave1-field"><label><input type="checkbox" data-f="favorite" ${p.favorite ? 'checked' : ''}> Favorite</label></div>
    `;
  }

  function collectPreset(scope, base) {
    const get = function (f) { const e = scope.querySelector(`[data-f="${f}"]`); return e ? e.value : ''; };
    const num = function (f) { const v = get(f).trim(); return v === '' ? null : Number(v); };
    const out = Object.assign({}, base || {});
    out.name = get('name').trim();
    out.description = get('description').trim();
    out.system_prompt = get('system_prompt');
    out.prefix = get('prefix');
    out.suffix = get('suffix');
    out.model_id = get('model_id').trim();
    out.tags = get('tags').split(',').map(function (t) { return t.trim(); }).filter(Boolean);
    out.temperature = num('temperature');
    out.max_tokens = num('max_tokens');
    const fav = scope.querySelector('[data-f="favorite"]');
    out.favorite = !!(fav && fav.checked);
    return out;
  }

  function openPresetManager() {
    openModal(wave1Text('Manage presets'), wave1Text('<div class="manager-list"></div><div class="mfoot"><button class="wave1-btn" data-new>+ New preset</button></div>'), function (body) {
      function refresh() {
        const list = body.querySelector('.manager-list');
        if (!presetCache.length) { list.innerHTML = wave1Text('<div class="wave1-empty">No presets yet. Create your first one.</div>'); return; }
        list.innerHTML = presetCache.map(function (p) {
          return wave1Text`<div class="wave1-card"><div class="row"><div>
            <div class="title">${esc(p.name)}${p.favorite ? ' ★' : ''}</div>
            <div class="preview">${esc((p.description || p.system_prompt || '').slice(0, 120))}</div></div>
            <div class="wave1-actions">
              <button class="wave1-btn ghost sm" data-edit="${esc(p.id)}">Edit</button>
              <button class="wave1-btn danger sm" data-del="${esc(p.id)}">Delete</button>
            </div></div></div>`;
        }).join('');
      }
      refresh();
      body.addEventListener('click', async function (e) {
        const editId = e.target.getAttribute && e.target.getAttribute('data-edit');
        const delId = e.target.getAttribute && e.target.getAttribute('data-del');
        if (e.target.hasAttribute && e.target.hasAttribute('data-new')) { openPresetEditor(null, refresh); }
        else if (editId) { openPresetEditor(presetCache.find(function (p) { return p.id === editId; }), refresh); }
        else if (delId) {
          if (!confirm(wave1Text('Delete this preset?'))) return;
          try { await api('/agent/presets/' + delId, { method: 'DELETE' }); await loadPresets(); refresh(); renderPresetMenu(); toast(wave1Text('Preset deleted')); }
          catch (err) { toast(err.message, 'error'); }
        }
      });
    });
  }

  function openPresetEditor(preset, after) {
    openModal(preset ? wave1Text('Edit preset') : wave1Text('New preset'),
      presetFormHtml(preset) + wave1Text('<div class="mfoot"><button class="wave1-btn ghost" data-cancel>Cancel</button><button class="wave1-btn" data-save>Save</button></div>'),
      function (body, close) {
        body.querySelector('[data-cancel]').addEventListener('click', close);
        body.querySelector('[data-save]').addEventListener('click', async function () {
          const payload = collectPreset(body, preset || {});
          if (!payload.name) { toast(wave1Text('Name is required'), 'error'); return; }
          try {
            await api('/agent/presets', { method: 'POST', body: JSON.stringify(payload) });
            await loadPresets(); renderPresetMenu(); close();
            if (after) after();
            toast(wave1Text('Preset saved'));
          } catch (err) { toast(err.message, 'error'); }
        });
      });
  }

  function bindPresetPicker(prefix) {
    const toggle = $(prefix + 'preset-toggle');
    const menu = $(prefix + 'preset-menu');
    if (!toggle || !menu) return;
    const picker = $(prefix + 'preset-picker');
    function showMenu(open) {
      if (open) renderPresetMenu(menu);
      toggle.setAttribute('aria-expanded', String(open));
      menu.classList.toggle('hidden', !open);
      if (open) menu.querySelector('button').focus();
    }
    toggle.addEventListener('click', () => showMenu(menu.classList.contains('hidden')));
    picker.addEventListener('keydown', event => {
      if (event.key !== 'Escape' || menu.classList.contains('hidden')) return;
      event.preventDefault();
      showMenu(false);
      toggle.focus();
    });
    picker.addEventListener('focusout', event => {
      if (event.relatedTarget && !picker.contains(event.relatedTarget)) showMenu(false);
    });
    menu.addEventListener('click', function (e) {
      const applyId = e.target.closest && e.target.closest('[data-apply]');
      const manage = e.target.closest && e.target.closest('[data-manage]');
      if (manage) { showMenu(false); toggle.focus(); openPresetManager(); return; }
      if (applyId) {
        const p = presetCache.find(function (x) { return x.id === applyId.getAttribute('data-apply'); });
        showMenu(false);
        if (p) applyPresetToInput(p, prefix);
      }
    });
    document.addEventListener('click', function (e) {
      if (!menu.classList.contains('hidden') && !picker.contains(e.target)) showMenu(false);
    }, true);
  }

  function initPresets() {
    bindPresetPicker('');
    bindPresetPicker('agent-');
    loadPresets();
  }

  // ════════════════════════════════════════════════════════════════════════
  // MEMORY
  // ════════════════════════════════════════════════════════════════════════
  const memoryState = { query: '', pinnedOnly: false };
  let memoryRequest = 0;

  function memoryRootHtml() {
    return wave1Text`
      <div class="wave1-head">
        <div><h2>Memory</h2><div class="sub">Persistent knowledge the agent can retrieve later using hybrid keyword search.</div></div>
        <button class="wave1-btn" id="mem-add">+ Add memory</button>
      </div>
      <div class="wave1-toolbar">
        <input class="wave1-input grow" id="mem-search" placeholder="Search memory…" value="${esc(memoryState.query)}">
        <button class="wave1-btn ghost ${memoryState.pinnedOnly ? 'active' : ''}" id="mem-pinned">${memoryState.pinnedOnly ? wave1Text('★ Pinned') : wave1Text('☆ Pinned only')}</button>
        <button class="wave1-btn ghost" id="mem-refresh">Refresh</button>
      </div>
      <div id="mem-list"></div>`;
  }

  function renderMemoryList(records) {
    const list = $('mem-list');
    if (!list) return;
    if (!records.length) { list.innerHTML = wave1Text('<div class="wave1-empty">No memories found.</div>'); return; }
    list.innerHTML = records.map(function (r) {
      const pinned = (r.pin_state === 'pinned');
      const preview = (r.preview != null ? r.preview : r.content) || '';
      return wave1Text`<div class="wave1-card"><div class="row"><div style="flex:1">
        <div class="title">${esc(r.title || wave1Text('(untitled)'))}</div>
        <div class="preview">${esc(preview.slice(0, 400))}</div>
        <div class="wave1-badges">
          ${r.kind ? `<span class="wave1-badge">${r.kind === 'note' ? wave1Text('Note') : esc(r.kind)}</span>` : ''}
          ${r.scope ? `<span class="wave1-badge">${r.scope === 'long_term' ? wave1Text('Long term') : esc(r.scope)}</span>` : ''}
          ${(r.tags || []).map(function (t) { return `<span class="wave1-badge accent">${esc(t)}</span>`; }).join('')}
          ${r.created_at ? `<span class="wave1-badge">${esc(fmtDate(r.created_at))}</span>` : ''}
        </div></div>
        <div class="wave1-actions">
          <button class="wave1-btn ghost sm" data-pin="${esc(r.id)}">${pinned ? '★' : '☆'}</button>
          <button class="wave1-btn danger sm" data-del="${esc(r.id)}">Delete</button>
        </div></div></div>`;
    }).join('');
    list.querySelectorAll('[data-pin]').forEach((button, i) => {
      const record = records[i];
      button.setAttribute('aria-label', wave1Text('Pin'));
      button.setAttribute('aria-pressed', String(record.pin_state === 'pinned'));
      const card = button.closest('.wave1-card');
      if (Number.isFinite(record.score)) {
        const match = document.createElement('span');
        match.className = 'memory-score';
        match.textContent = [record.semantic && wave1Text('Semantic match'), wave1Text('Search score') + ' ' + record.score].filter(Boolean).join(' · ');
        card.querySelector('.wave1-badges').prepend(match);
      }
      const preview = card.querySelector('.preview');
      if (record.preview != null || record.content?.length > 400) {
        const more = document.createElement('button');
        more.type = 'button';
        more.className = 'memory-expand';
        more.textContent = wave1Text('Read more');
        more.setAttribute('aria-expanded', 'false');
        const summary = preview.textContent;
        more.addEventListener('click', async () => {
          const expand = more.getAttribute('aria-expanded') !== 'true';
          more.disabled = true;
          try {
            if (expand && record.content == null) {
              const full = await api('/agent/memory/' + encodeURIComponent(record.id));
              record.content = full.content;
            }
            preview.textContent = expand ? record.content : summary;
            more.textContent = expand ? wave1Text('Show less') : wave1Text('Read more');
            more.setAttribute('aria-expanded', String(expand));
          } catch (err) { toast(err.message, 'error'); }
          finally { more.disabled = false; }
        });
        preview.after(more);
      }
    });
  }

  async function refreshMemory() {
    const list = $('mem-list');
    const request = ++memoryRequest;
    if (list) list.innerHTML = wave1Text('<div class="wave1-empty">Loading…</div>');
    try {
      let records;
      if (memoryState.query.trim()) {
        // Search hits omit pin_state. Resolve pins against the daemon's filtered list.
        const [hits, pinned] = await Promise.all([
          api('/agent/memory/search?q=' + encodeURIComponent(memoryState.query) + '&limit=50'),
          api('/agent/memory?pinned=true')
        ]);
        const ids = new Set(pinned.map(record => record.id));
        records = hits.filter(hit => !memoryState.pinnedOnly || ids.has(hit.id));
        records.forEach(hit => { if (ids.has(hit.id)) hit.pin_state = 'pinned'; });
      } else {
        records = await api('/agent/memory?limit=200' + (memoryState.pinnedOnly ? '&pinned=true' : ''));
      }
      if (request === memoryRequest) renderMemoryList(records);
    } catch (err) {
      if (list && request === memoryRequest) list.innerHTML = wave1Text('<div class="wave1-empty">Error: ') + esc(err.message) + '</div>';
    }
  }

  function openMemoryEditor() {
    openModal(wave1Text('Add memory'), wave1Text`
      <div class="wave1-field"><label>Title</label><input class="wave1-input" data-f="title" placeholder="Example: Preferred technology stack"></div>
      <div class="wave1-field"><label>Content *</label><textarea class="wave1-textarea" data-f="content" rows="4"></textarea></div>
      <div class="two">
        <div class="wave1-field"><label>Type</label><input class="wave1-input" data-f="kind" value="note"></div>
        <div class="wave1-field"><label>Tags (comma-separated)</label><input class="wave1-input" data-f="tags"></div>
      </div>
      <div class="mfoot"><button class="wave1-btn ghost" data-cancel>Cancel</button><button class="wave1-btn" data-save>Save</button></div>
    `, function (body, close) {
      body.querySelector('[data-cancel]').addEventListener('click', close);
      body.querySelector('[data-save]').addEventListener('click', async function () {
        const get = function (f) { const e = body.querySelector(`[data-f="${f}"]`); return e ? e.value : ''; };
        const payload = {
          title: get('title').trim(),
          content: get('content').trim(),
          kind: get('kind').trim() || 'note',
          tags: get('tags').split(',').map(function (t) { return t.trim(); }).filter(Boolean),
        };
        if (!payload.content) { toast(wave1Text('Content is required'), 'error'); return; }
        try { await api('/agent/memory', { method: 'POST', body: JSON.stringify(payload) }); close(); refreshMemory(); toast(wave1Text('Memory added')); }
        catch (err) { toast(err.message, 'error'); }
      });
    });
  }

  function initMemoryPanel() {
    const root = $('memoria-root');
    if (!root) return;
    root.innerHTML = memoryRootHtml();
    $('mem-list').setAttribute('aria-live', 'polite');
    $('mem-search').setAttribute('aria-label', $('mem-search').placeholder);
    $('mem-pinned').setAttribute('aria-pressed', String(memoryState.pinnedOnly));
    let searchTimer = null;
    $('mem-search').addEventListener('input', function (e) {
      memoryState.query = e.target.value;
      clearTimeout(searchTimer);
      searchTimer = setTimeout(refreshMemory, 250);
    });
    $('mem-pinned').addEventListener('click', function () {
      memoryState.pinnedOnly = !memoryState.pinnedOnly;
      this.classList.toggle('active', memoryState.pinnedOnly);
      this.setAttribute('aria-pressed', String(memoryState.pinnedOnly));
      this.textContent = memoryState.pinnedOnly ? wave1Text('★ Pinned') : wave1Text('☆ Pinned only');
      refreshMemory();
    });
    $('mem-refresh').addEventListener('click', refreshMemory);
    $('mem-add').addEventListener('click', openMemoryEditor);
    $('mem-list').addEventListener('click', async function (e) {
      const pin = e.target.getAttribute && e.target.getAttribute('data-pin');
      const del = e.target.getAttribute && e.target.getAttribute('data-del');
      if (pin) {
        const isPinned = e.target.getAttribute('aria-pressed') === 'true';
        try { await api('/agent/memory/' + pin + '/pin', { method: 'POST', body: JSON.stringify({ pinned: !isPinned }) }); refreshMemory(); }
        catch (err) { toast(err.message, 'error'); }
      } else if (del) {
        if (!confirm(wave1Text('Delete this memory?'))) return;
        try { await api('/agent/memory/' + del, { method: 'DELETE' }); refreshMemory(); toast(wave1Text('Memory deleted')); }
        catch (err) { toast(err.message, 'error'); }
      }
    });
    refreshMemory();
  }

  // ════════════════════════════════════════════════════════════════════════
  // COMPARE
  // ════════════════════════════════════════════════════════════════════════
  let availableModels = [];
  let currentComparison = null;
  let revealModels = false;
  let comparisonSettings = null;
  let comparisonRequest = 0;

  async function loadModels() {
    try {
      const models = await api('/models');
      availableModels = Array.isArray(models) ? models : [];
    } catch (_) { availableModels = []; }
    return availableModels;
  }

  function compareRootHtml() {
    return `
      <div class="wave1-head">
        <div><h2>${wave1Text('Compare models')}</h2><p class="sub">${wave1Text('Run the same prompt in parallel, compare responses and vote for one.')}</p></div>
      </div>
      <details id="cmp-setup" open>
        <summary>${wave1Text('Setup and history')}</summary>
        <div class="compare-workbench">
        <form id="cmp-form">
          <label class="wave1-label" for="cmp-prompt">${wave1Text('Prompt')}</label>
          <textarea class="wave1-textarea" id="cmp-prompt" required rows="3" placeholder="${wave1Text('What would you like to test?')}"></textarea>
          <details class="compare-system">
            <summary>${wave1Text('System prompt (optional)')}</summary>
            <textarea class="wave1-textarea" id="cmp-system" rows="2" aria-label="${wave1Text('System prompt (optional)')}"></textarea>
          </details>
          <div class="cmp-model-head">
            <strong id="cmp-model-label">${wave1Text('Select at least two models')}</strong>
            <button type="button" class="wave1-btn ghost sm" id="cmp-refresh-models">${wave1Text('Refresh models')}</button>
          </div>
          <div class="wave1-checkboxes" role="group" aria-labelledby="cmp-model-label" id="cmp-models"></div>
          <div class="wave1-row-controls">
            <label class="wave1-chk"><input type="checkbox" id="cmp-blind" checked> ${wave1Text('Blind comparison')}</label>
            <label class="wave1-label">${wave1Text('Temperature')} <input class="wave1-input" id="cmp-temp" type="number" step="0.05" min="0" max="2" value="0.7"></label>
            <label class="wave1-label">${wave1Text('Max tokens')} <input class="wave1-input" id="cmp-max" type="number" min="1" value="512"></label>
            <button class="wave1-btn" id="cmp-run" type="submit">${wave1Text('Compare')}</button>
          </div>
        </form>
        <section class="compare-log"><h3>${wave1Text('Comparison history')}</h3><div id="cmp-history"></div></section>
        </div>
      </details>
      <section id="cmp-result" tabindex="-1" aria-label="${wave1Text('Results')}"></section>`;
  }

  function renderModelCheckboxes() {
    const box = $('cmp-models');
    if (!box) return;
    if (!availableModels.length) { box.innerHTML = wave1Text('<span class="wave1-label">No models available. Download models from the Models tab.</span>'); return; }
    const selected = new Set([...box.querySelectorAll('input:checked')].map(input => input.value));
    box.innerHTML = availableModels.map(function (m) {
      const id = m.id || m.path || m.name;
      return `<label class="wave1-chk"><input type="checkbox" value="${esc(id)}" ${selected.has(id) ? 'checked' : ''}> ${esc(m.name || id)}</label>`;
    }).join('');
  }

  function latencyChart(cmp, blind) {
    const samples = cmp.entries.filter(e => !e.error && Number.isFinite(e.latency_ms) && e.latency_ms >= 0);
    const maximum = Math.max(1, ...samples.map(e => e.latency_ms));
    const settings = comparisonSettings
      ? [wave1Text('Temperature') + ' ' + (comparisonSettings.temperature ?? '—'), wave1Text('Max tokens') + ' ' + (comparisonSettings.max_tokens ?? '—')].join(' · ')
      : wave1Text('Generation settings were not saved with this run.');
    const bars = samples.map(e => `<button class="latency-row" type="button" data-response="${esc(e.label)}">
      <strong>${esc(e.label)}</strong>
      <span class="latency-name">${blind ? wave1Text('Hidden model') : esc([e.model_id, e.provider_id].filter(Boolean).join(' · '))}</span>
      <span class="latency-track" aria-hidden="true"><i style="width:${e.latency_ms * 100 / maximum}%"></i></span>
      <span class="latency-value">${e.latency_ms.toLocaleString(document.documentElement.lang)} ms</span>
    </button>`).join('');
    return `<div class="comparison-chart">
      <header><h3>${wave1Text('Response latency')}</h3>
        <button type="button" id="cmp-export" class="wave1-btn ghost sm">${wave1Text('Export metrics')} · JSON</button>
      </header>
      <p>${esc(fmtDate(cmp.created_at))} · ${settings}</p>
      ${bars || `<div class="wave1-empty">${wave1Text('No completed responses with latency data.')}</div>`}
      <p>${wave1Text('Total time per request, measured in parallel. Output length and runtime conditions may differ. Failed requests are excluded.')}</p>
    </div>`;
  }

  function exportMetrics(cmp) {
    const blind = cmp.blind && !revealModels;
    const data = {
      created_at: cmp.created_at, parallel: true, requested_settings: comparisonSettings,
      entries: cmp.entries.map(e => ({
        label: e.label, model_id: blind ? undefined : e.model_id, provider_id: blind ? undefined : e.provider_id,
        failed: Boolean(e.error), latency_ms: e.error ? null : e.latency_ms
      }))
    };
    const link = document.createElement('a');
    link.href = URL.createObjectURL(new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' }));
    link.download = 'mlx-pilot-latency.json';
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 1000);
  }

  function renderComparison(cmp) {
    currentComparison = cmp;
    const result = $('cmp-result');
    if (!result) return;
    const blind = cmp.blind && !revealModels;
    const panes = cmp.entries.map(function (e) {
      const isWinner = cmp.winner_label && cmp.winner_label === e.label;
      const modelLine = blind ? wave1Text('<span class="model">model hidden</span>') : `<span class="model">${esc(e.model_id)}${e.provider_id ? ' · ' + esc(e.provider_id) : ''}</span>`;
      const body = e.error
        ? wave1Text`<span class="err">Error: ${blind ? wave1Text('Request failed. Reveal models for details.') : esc(e.error)}</span>`
        : esc(e.content || wave1Text('(empty)'));
      return `<div tabindex="-1" data-label="${esc(e.label)}" class="wave1-pane ${isWinner ? 'winner' : ''}">
        <div class="phead"><span class="label">${esc(e.label)}</span>${modelLine}</div>
        <div class="pbody">${body}</div>
        <div class="pfoot">
          <button class="wave1-btn ghost sm" ${e.error ? 'disabled' : ''} aria-pressed="${Boolean(isWinner)}" data-vote="${esc(e.label)}">${isWinner ? wave1Text('✓ Preferred') : wave1Text('Vote for this response')}</button>
          <span class="model" style="margin-left:auto">${!e.error && Number.isFinite(e.latency_ms) ? (e.latency_ms.toLocaleString(document.documentElement.lang) + ' ms') : ''}</span>
        </div></div>`;
    }).join('');
    result.innerHTML = wave1Text`<div class="wave1-grid">${panes}</div>
      <div class="wave1-row-controls">
        <button class="wave1-btn ghost sm" id="cmp-reveal">${cmp.blind ? (revealModels ? wave1Text('Hide models') : wave1Text('Reveal models')) : wave1Text('Models visible')}</button>
        <button class="wave1-btn ghost sm" id="cmp-synth">Synthesize (AI judge)</button>
        <span class="wave1-label" style="margin-left:auto">${cmp.winner_label ? wave1Text('Vote: ') + esc(cmp.winner_label) : ''}</span>
      </div>
      ${cmp.synthesis ? wave1Text`<div class="wave1-card" style="margin-top:12px"><div class="title">Judge's synthesis</div><div class="preview">${esc(cmp.synthesis)}</div></div>` : '<div id="cmp-synth-slot"></div>'}`;
    result.insertAdjacentHTML('afterbegin', latencyChart(cmp, blind));
    if (!cmp.blind) $('cmp-reveal').hidden = true;
  }

  function openComparison(cmp) {
    renderComparison(cmp);
    $('cmp-setup').open = false;
    $('comparar-root').scrollTop = 0;
    if ($('panel-comparar').classList.contains('active')) $('cmp-result').focus({ preventScroll: true });
  }

  async function refreshCompareHistory() {
    const box = $('cmp-history');
    if (!box) return;
    try {
      const items = await api('/compare/history?limit=50');
      if (!items.length) { box.innerHTML = wave1Text('<div class="wave1-empty">No comparisons yet.</div>'); return; }
      box.innerHTML = items.map(function (c) {
        return wave1Text`<div class="wave1-card"><div class="row"><div style="flex:1">
          <div class="title">${esc((c.prompt || '').slice(0, 90))}</div>
          <div class="wave1-badges">
            <span class="wave1-badge">${c.entries.length} models</span>
            ${c.blind ? wave1Text('<span class="wave1-badge">blind</span>') : ''}
            ${c.winner_label ? wave1Text`<span class="wave1-badge accent">vote: ${esc(c.winner_label)}</span>` : ''}
            <span class="wave1-badge">${esc(fmtDate(c.created_at))}</span>
          </div></div>
          <div class="wave1-actions">
            <button class="wave1-btn ghost sm" data-open="${esc(c.id)}">Open</button>
            <button class="wave1-btn danger sm" data-del="${esc(c.id)}">Delete</button>
          </div></div></div>`;
      }).join('');
    } catch (err) { box.innerHTML = wave1Text('<div class="wave1-empty">Error: ') + esc(err.message) + '</div>'; }
  }

  function initComparePanel() {
    const root = $('comparar-root');
    if (!root) return;
    if ($('cmp-form')) {
      refreshCompareHistory();
      loadModels().then(renderModelCheckboxes);
      return;
    }
    root.innerHTML = compareRootHtml();
    renderModelCheckboxes();
    if (!availableModels.length) loadModels().then(renderModelCheckboxes);

    $('cmp-refresh-models').addEventListener('click', function () { loadModels().then(renderModelCheckboxes); });
    $('cmp-form').addEventListener('submit', async function (event) {
      event.preventDefault();
      const prompt = $('cmp-prompt').value.trim();
      const selected = Array.prototype.slice.call($('cmp-models').querySelectorAll('input:checked')).map(function (i) { return i.value; });
      if (!prompt) { toast(wave1Text('Enter a prompt'), 'error'); return; }
      if (selected.length < 2) { toast(wave1Text('Select at least two models'), 'error'); return; }
      const request = ++comparisonRequest;
      const btn = $('cmp-run'); btn.disabled = true; btn.textContent = wave1Text('Comparing…');
      $('cmp-result').innerHTML = wave1Text('<div class="wave1-empty">Generating responses…</div>');
      revealModels = false;
      currentComparison = null;
      const settings = {
        temperature: $('cmp-temp').value ? $('cmp-temp').valueAsNumber : null,
        max_tokens: $('cmp-max').value ? $('cmp-max').valueAsNumber : null,
      };
      try {
        const cmp = await api('/compare/run', { method: 'POST', body: JSON.stringify({
          prompt: prompt,
          system_prompt: $('cmp-system').value,
          models: selected,
          blind: $('cmp-blind').checked,
          ...settings,
        }) });
        if (request !== comparisonRequest) return;
        comparisonSettings = settings;
        openComparison(cmp);
        refreshCompareHistory();
      } catch (err) { if (request === comparisonRequest) $('cmp-result').innerHTML = wave1Text('<div class="wave1-empty">Error: ') + esc(err.message) + '</div>'; }
      finally { btn.disabled = false; btn.textContent = wave1Text('Compare'); }
    });

    $('cmp-result').addEventListener('click', async function (e) {
      const clicked = e.target.closest('[data-response]');
      if (clicked) {
        const pane = [...$('cmp-result').querySelectorAll('[data-label]')].find(item => item.dataset.label === clicked.dataset.response);
        pane?.focus();
        return;
      }
      if (e.target.id === 'cmp-export') { exportMetrics(currentComparison); return; }
      const request = comparisonRequest;
      const vote = e.target.getAttribute && e.target.getAttribute('data-vote');
      if (vote && currentComparison) {
        try { await api('/compare/' + currentComparison.id + '/vote', { method: 'POST', body: JSON.stringify({ winner_label: vote }) });
          if (request !== comparisonRequest) return;
          currentComparison.winner_label = vote;
          renderComparison(currentComparison);
          $('cmp-result').querySelector('[aria-pressed="true"]')?.focus();
          refreshCompareHistory(); }
        catch (err) { toast(err.message, 'error'); }
      } else if (e.target.id === 'cmp-reveal' && currentComparison) {
        revealModels = !revealModels; renderComparison(currentComparison); $('cmp-reveal').focus();
      } else if (e.target.id === 'cmp-synth' && currentComparison) {
        const judge = availableModels[0] && (availableModels[0].id || availableModels[0].path);
        if (!judge) { toast(wave1Text('No model available to synthesize responses'), 'error'); return; }
        e.target.disabled = true; e.target.textContent = wave1Text('Synthesizing…');
        try { const updated = await api('/compare/' + currentComparison.id + '/synthesize', { method: 'POST', body: JSON.stringify({ model_id: judge }) });
          if (request === comparisonRequest) renderComparison(updated); }
        catch (err) { toast(err.message, 'error'); e.target.disabled = false; e.target.textContent = wave1Text('Synthesize (AI judge)'); }
      }
    });

    $('cmp-history').addEventListener('click', async function (e) {
      const open = e.target.getAttribute && e.target.getAttribute('data-open');
      const del = e.target.getAttribute && e.target.getAttribute('data-del');
      if (open) {
        const request = ++comparisonRequest;
        try {
          const cmp = await api('/compare/' + encodeURIComponent(open));
          if (request !== comparisonRequest) return;
          comparisonSettings = null;
          revealModels = false;
          openComparison(cmp);
        }
        catch (err) { toast(err.message, 'error'); }
      } else if (del) {
        if (!confirm(wave1Text('Delete this comparison?'))) return;
        try {
          await api('/compare/' + encodeURIComponent(del), { method: 'DELETE' });
          if (currentComparison?.id === del) {
            currentComparison = null;
            comparisonRequest++;
            $('cmp-result').replaceChildren();
            $('cmp-setup').open = true;
          }
          refreshCompareHistory();
        } catch (err) { toast(err.message, 'error'); }
      }
    });

    refreshCompareHistory();
  }

  // ════════════════════════════════════════════════════════════════════════
  // HISTORY
  // ════════════════════════════════════════════════════════════════════════
  let sessionsCache = [];
  let historyState = { query: '', showArchived: false, selectedId: null };

  function historyRootHtml() {
    return wave1Text`
      <div class="wave1-head">
        <div><h2>Conversation history</h2><div class="sub">Organize, search, fork, edit, and export your conversations.</div></div>
      </div>
      <div class="wave1-toolbar">
        <input class="wave1-input grow" id="hist-search" placeholder="Search by name…" value="${esc(historyState.query)}">
        <button class="wave1-btn ghost ${historyState.showArchived ? 'active' : ''}" id="hist-archived">${historyState.showArchived ? wave1Text('Hide archived conversations') : wave1Text('Show archived conversations')}</button>
        <button class="wave1-btn ghost" id="hist-refresh">Refresh</button>
      </div>
      <div class="wave1-split">
        <div class="wave1-list-pane" id="hist-list"></div>
        <div class="wave1-detail-pane" id="hist-detail"><div class="wave1-empty">Select a conversation to view its transcript.</div></div>
      </div>`;
  }

  function renderSessionList() {
    const list = $('hist-list');
    if (!list) return;
    let items = sessionsCache.slice();
    if (!historyState.showArchived) items = items.filter(function (s) { return !s.archived; });
    const q = historyState.query.trim().toLowerCase();
    if (q) items = items.filter(function (s) { return (s.name || '').toLowerCase().indexOf(q) >= 0 || (s.summary || '').toLowerCase().indexOf(q) >= 0; });
    items.sort(function (a, b) {
      if (!!b.pinned !== !!a.pinned) return b.pinned ? 1 : -1;
      return new Date(b.updated_at) - new Date(a.updated_at);
    });
    if (!items.length) { list.innerHTML = wave1Text('<div class="wave1-empty">No conversations.</div>'); return; }
    list.innerHTML = items.map(function (s) {
      return wave1Text`<div class="wave1-card" style="cursor:pointer" data-open="${esc(s.id)}"><div class="row"><div style="flex:1">
        <div class="title">${s.pinned ? '📌 ' : ''}${esc(s.name || wave1Text('Untitled'))}</div>
        <div class="wave1-badges">
          ${s.model_id ? `<span class="wave1-badge">${esc(s.model_id)}</span>` : ''}
          <span class="wave1-badge">${s.message_count} messages</span>
          ${s.folder ? `<span class="wave1-badge accent">${esc(s.folder)}</span>` : ''}
          ${s.archived ? wave1Text('<span class="wave1-badge">archived</span>') : ''}
          <span class="wave1-badge">${esc(fmtDate(s.updated_at || s.created_at))}</span>
        </div></div></div>
        <div class="wave1-actions" style="margin-top:8px">
          <button class="wave1-btn ghost sm" data-pin="${esc(s.id)}">${s.pinned ? wave1Text('Unpin') : wave1Text('Pin')}</button>
          <button class="wave1-btn ghost sm" data-folder="${esc(s.id)}">Folder</button>
          <button class="wave1-btn ghost sm" data-fork="${esc(s.id)}">Fork</button>
          <button class="wave1-btn ghost sm" data-archive="${esc(s.id)}">${s.archived ? wave1Text('Unarchive') : wave1Text('Archive')}</button>
          <button class="wave1-btn ghost sm" data-export="${esc(s.id)}">Export ▾</button>
          <button class="wave1-btn danger sm" data-del="${esc(s.id)}">Delete</button>
        </div></div>`;
    }).join('');
    // Keep the translated card template intact and make its title keyboard-accessible.
    list.querySelectorAll('[data-open]').forEach(card => {
      const title = card.querySelector('.title');
      const button = document.createElement('button');
      button.className = 'title';
      button.textContent = title.textContent;
      button.setAttribute('aria-controls', 'hist-detail');
      title.replaceWith(button);
      const disclosure = document.createElement('details');
      const summary = document.createElement('summary');
      summary.textContent = wave1Text('Actions');
      summary.setAttribute('aria-label', wave1Text('Actions') + ' · ' + title.textContent);
      disclosure.append(summary, card.querySelector('.wave1-actions'));
      card.append(disclosure);
    });
    highlightSession();
  }

  function highlightSession() {
    $('hist-list').querySelectorAll('[data-open]').forEach(card => {
      if (card.dataset.open === historyState.selectedId) card.setAttribute('aria-current', 'true');
      else card.removeAttribute('aria-current');
    });
  }

  async function refreshSessions() {
    const list = $('hist-list');
    if (list) list.innerHTML = wave1Text('<div class="wave1-empty">Loading…</div>');
    try { sessionsCache = await api('/agent/sessions'); renderSessionList(); }
    catch (err) { if (list) list.innerHTML = wave1Text('<div class="wave1-empty">Error: ') + esc(err.message) + '</div>'; }
  }

  function renderMessageMetrics(metrics) {
    if (!metrics) return '';
    const rows = [
      [wave1Text('Time to first token'), metrics.time_to_first_token_ms, 'ms'],
      [wave1Text('Prefill'), metrics.prompt_tps, 'tok/s'],
      [wave1Text('Decode'), metrics.generation_tps, 'tok/s'],
      [wave1Text('Generated tokens'), metrics.completion_tokens, ''],
      [wave1Text('Total time'), metrics.latency_ms, 'ms']
    ].filter(([, value, unit]) => Number.isFinite(value) && value >= 0 && (unit !== 'tok/s' || value > 0));
    if (!rows.length) return '';
    return `<div class="history-metrics">${rows.map(([name, value, unit]) =>
      `<span>${name}<b>${value.toLocaleString(document.documentElement.lang, { maximumFractionDigits: 2 })} ${unit}</b></span>`
    ).join('')}</div>`;
  }

  async function openTranscript(id) {
    historyState.selectedId = id;
    const detail = $('hist-detail');
    highlightSession();
    detail.innerHTML = wave1Text('<div class="wave1-empty">Loading transcript…</div>');
    detail.tabIndex = -1;
    detail.focus();
    try {
      const rows = await api('/agent/sessions/' + encodeURIComponent(id) + '/messages');
      if (historyState.selectedId !== id) return;
      const msgs = rows.map(row => row.message ? { ...row.message, event_id: row.event_id } : row)
        .filter(m => (m.content || '').trim() || m.kind === 'tool_call');
      if (!msgs.length) { detail.innerHTML = wave1Text('<div class="wave1-empty">This conversation has no messages.</div>'); return; }
      const roles = { user: wave1Text('User'), assistant: wave1Text('Assistant'), system: wave1Text('System'), tool: wave1Text('Tool') };
      detail.innerHTML = msgs.map(function (m) {
        return wave1Text`<div class="wave1-msg" data-eid="${esc(m.event_id)}">
          <div class="mrole"><span>${esc(roles[m.role] || m.role)}${m.kind && m.kind !== m.role ? ' · ' + esc(m.kind) : ''}</span>
          <span class="wave1-actions">
            <button class="wave1-btn ghost sm" data-edit="${esc(m.event_id)}">Edit</button>
            <button class="wave1-btn ghost sm" data-trunc="${esc(m.event_id)}">Delete following messages</button>
            <button class="wave1-btn danger sm" data-delmsg="${esc(m.event_id)}">×</button>
          </span></div>
          <div class="mcontent">${esc(m.content)}</div></div>`;
      }).join('');
      const sessionTitle = document.createElement('h3');
      sessionTitle.textContent = sessionsCache.find(session => session.id === id)?.name || wave1Text('Untitled');
      detail.prepend(sessionTitle);
      detail.querySelectorAll('.wave1-msg').forEach((row, index) => {
        const metrics = msgs[index].metadata_json?.chat_metrics;
        if (metrics) row.insertAdjacentHTML('beforeend', renderMessageMetrics(metrics));
      });
      detail.querySelectorAll('[data-delmsg]').forEach(button => button.setAttribute('aria-label', wave1Text('Delete this message?')));
    } catch (err) {
      if (historyState.selectedId === id) detail.innerHTML = wave1Text('<div class="wave1-empty">Error: ') + esc(err.message) + '</div>';
    }
  }

  function downloadExport(id, format) {
    const url = daemonUrl() + '/agent/sessions/' + id + '/download?format=' + format;
    fetch(url).then(function (r) { if (!r.ok) throw new Error('HTTP ' + r.status); return r.blob().then(function (b) { return { b: b, r: r }; }); }).then(function (o) {
      const cd = o.r.headers.get('content-disposition') || '';
      const m = cd.match(/filename="?([^"]+)"?/);
      const a = document.createElement('a');
      a.href = URL.createObjectURL(o.b);
      a.download = m ? m[1] : ('session.' + format);
      document.body.appendChild(a); a.click(); a.remove();
      setTimeout(function () { URL.revokeObjectURL(a.href); }, 1000);
    }).catch(function (err) { toast(err.message, 'error'); });
  }

  function initHistoryPanel() {
    const root = $('historico-root');
    if (!root) return;
    historyState.selectedId = null;
    root.innerHTML = historyRootHtml();
    $('hist-search').setAttribute('aria-label', $('hist-search').placeholder);
    $('hist-archived').setAttribute('aria-pressed', String(historyState.showArchived));
    $('hist-detail').setAttribute('aria-live', 'polite');
    let timer = null;
    $('hist-search').addEventListener('input', function (e) { historyState.query = e.target.value; clearTimeout(timer); timer = setTimeout(renderSessionList, 200); });
    $('hist-archived').addEventListener('click', function () {
      historyState.showArchived = !historyState.showArchived;
      this.setAttribute('aria-pressed', String(historyState.showArchived));
      this.classList.toggle('active', historyState.showArchived);
      this.textContent = historyState.showArchived ? wave1Text('Hide archived conversations') : wave1Text('Show archived conversations');
      renderSessionList();
    });
    $('hist-refresh').addEventListener('click', refreshSessions);

    $('hist-list').addEventListener('click', async function (e) {
      const t = e.target;
      if (t.closest('details') && !t.closest('button')) return;
      const attr = function (n) { return t.getAttribute && t.getAttribute(n); };
      const id = attr('data-pin') || attr('data-folder') || attr('data-fork') || attr('data-archive') || attr('data-export') || attr('data-del');
      try {
        if (attr('data-pin')) { const s = sessionsCache.find(function (x) { return x.id === id; }); await api('/agent/sessions/' + id + '/flags', { method: 'POST', body: JSON.stringify({ pinned: !s.pinned }) }); await refreshSessions(); }
        else if (attr('data-archive')) { const s = sessionsCache.find(function (x) { return x.id === id; }); await api('/agent/sessions/' + id + '/flags', { method: 'POST', body: JSON.stringify({ archived: !s.archived }) }); await refreshSessions(); }
        else if (attr('data-folder')) { const f = prompt(wave1Text('Folder name (leave blank to remove):'), ''); if (f !== null) { await api('/agent/sessions/' + id + '/flags', { method: 'POST', body: JSON.stringify({ folder: f }) }); await refreshSessions(); } }
        else if (attr('data-fork')) { const out = await api('/agent/sessions/' + id + '/fork', { method: 'POST', body: JSON.stringify({}) }); toast(wave1Text('Conversation fork created')); await refreshSessions(); if (out.new_session_id) openTranscript(out.new_session_id); }
        else if (attr('data-export')) { const fmt = prompt(wave1Text('Format: md, json, txt, or html'), 'md'); if (fmt) downloadExport(id, fmt.trim()); }
        else if (attr('data-del')) {
          if (!confirm(wave1Text('Delete this conversation?'))) return;
          await api('/agent/sessions/' + id, { method: 'DELETE' });
          if (historyState.selectedId === id) {
            historyState.selectedId = null;
            $('hist-detail').innerHTML = wave1Text('<div class="wave1-empty">Select a conversation.</div>');
          }
          await refreshSessions();
        }
        else { const open = attr('data-open') || (t.closest('[data-open]') && t.closest('[data-open]').getAttribute('data-open')); if (open) openTranscript(open); }
      } catch (err) { toast(err.message, 'error'); }
    });

    $('hist-detail').addEventListener('click', async function (e) {
      const t = e.target;
      const eid = (t.getAttribute && (t.getAttribute('data-edit') || t.getAttribute('data-trunc') || t.getAttribute('data-delmsg')));
      const sid = historyState.selectedId;
      if (!eid || !sid) return;
      try {
        if (t.getAttribute('data-edit')) {
          const msgEl = t.closest('.wave1-msg').querySelector('.mcontent');
          const current = msgEl.textContent;
          const next = prompt(wave1Text('Edit message:'), current);
          if (next !== null) { await api('/agent/sessions/' + sid + '/messages/' + eid, { method: 'PATCH', body: JSON.stringify({ content: next }) }); openTranscript(sid); }
        } else if (t.getAttribute('data-trunc')) {
          if (confirm(wave1Text('Delete all messages after this one?'))) { await api('/agent/sessions/' + sid + '/truncate', { method: 'POST', body: JSON.stringify({ event_id: Number(eid) }) }); openTranscript(sid); refreshSessions(); }
        } else if (t.getAttribute('data-delmsg')) {
          if (confirm(wave1Text('Delete this message?'))) { await api('/agent/sessions/' + sid + '/messages/' + eid, { method: 'DELETE' }); openTranscript(sid); refreshSessions(); }
        }
      } catch (err) { toast(err.message, 'error'); }
    });

    refreshSessions();
  }

  // ── wiring ───────────────────────────────────────────────────────────────
  function bindTab(panel, init) {
    const btn = document.querySelector('[data-panel="' + panel + '"]');
    if (btn) btn.addEventListener('click', init);
  }

  function boot() {
    initPresets();
    bindTab('memoria', initMemoryPanel);
    bindTab('comparar', initComparePanel);
    bindTab('historico', initHistoryPanel);
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', boot);
  } else {
    boot();
  }
})();
