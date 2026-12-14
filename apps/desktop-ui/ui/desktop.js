(() => {
  const root = document.documentElement;
  const byId = id => document.getElementById(id);
  const t = MLXPilotLocale.createTranslator('app');
  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  const quality = byId('visual-quality');
  const theme = byId('desktop-theme');
  const motion = byId('motion-off');
  const stage = document.querySelector('.core-stage');
  const app = byId('app');

  function read(key) {
    try { return localStorage.getItem('mlxPilot:' + key); } catch { return null; }
  }
  function save(key, value) {
    try { localStorage.setItem('mlxPilot:' + key, value); } catch { /* Session only. */ }
  }

  function applyAppearance() {
    root.dataset.theme = theme.value;
    root.dataset.quality = quality.value;
    const paused = document.hidden || !document.hasFocus();
    const limited = quality.value === 'adaptive' && (app.matches('[data-chat-busy],[data-agent-busy]') || navigator.hardwareConcurrency <= 2);
    const off = reduce.matches || motion.checked || quality.value === 'performance';
    const wasOff = root.dataset.motion === 'off';
    root.dataset.motion = (paused || limited || off) ? 'off' : 'on';
    if (root.dataset.motion === 'off') resetTilt();
    else if (wasOff) {
      // Restoring motion must not replay entrance effects on content already on screen.
      for (const animation of app.getAnimations({ subtree: true })) {
        if (animation instanceof CSSAnimation && Number.isFinite(animation.effect.getComputedTiming().endTime)) animation.finish();
      }
    }
    byId('quality-description').textContent = reduce.matches
      ? t('Reduced motion is enabled by the operating system.')
      : quality.value === 'adaptive'
        ? t('Effects pause during generation and on low-power devices.')
        : quality.value === 'cinematic'
          ? t('Full depth and pointer response while this window is active.')
          : t('Static interface. No decorative animations or 3D effects.');
  }
  for (const control of [quality, theme, motion]) {
    const value = read(control.id);
    if (control === motion) control.checked = value === 'true';
    else if (Array.from(control.options).some(opt => opt.value === value)) control.value = value;
    control.addEventListener('change', () => {
      save(control.id, control === motion ? control.checked : control.value);
      applyAppearance();
    });
  }
  function resetTilt() {
    stage.style.removeProperty('--roll');
    stage.style.removeProperty('--pitch');
  }
  stage.addEventListener('pointermove', event => {
    if (root.dataset.motion !== 'on' || event.pointerType === 'touch') return;
    const rect = stage.getBoundingClientRect();
    const amplitude = quality.value === 'cinematic' ? 36 : 19;
    stage.style.setProperty('--roll', ((event.clientX - rect.left) / rect.width - .5) * amplitude + 'deg');
    stage.style.setProperty('--pitch', ((event.clientY - rect.top) / rect.height - .5) * amplitude + 'deg');
  });
  stage.addEventListener('pointerleave', resetTilt);
  document.addEventListener('visibilitychange', applyAppearance);
  window.addEventListener('focus', applyAppearance);
  window.addEventListener('blur', applyAppearance);
  reduce.addEventListener('change', applyAppearance);
  new MutationObserver(applyAppearance).observe(app, {
    attributeFilter: ['data-chat-busy', 'data-agent-busy'],
  });
  applyAppearance();

  const jump = byId('settings-jump');
  const headings = document.querySelectorAll('#panel-settings .settings-card > h3');
  headings.forEach((heading, index) => jump.add(new Option(heading.textContent, index)));
  jump.addEventListener('change', () => {
    if (!jump.value) return;
    const card = headings[Number(jump.value)].parentElement;
    card.scrollIntoView({ block: 'start' });
    card.querySelector('input, select, button:enabled')?.focus({ preventScroll: true });
    jump.value = '';
  });

  const toggle = document.querySelector('.sessions-toggle');
  const compact = matchMedia('(max-width: 840px)');
  const divider = byId('sidebar-resize');
  function setCollapsed(collapsed) {
    app.classList.toggle('collapsed', collapsed);
    if (compact.matches) toggle.removeAttribute('aria-expanded');
    else toggle.setAttribute('aria-expanded', String(!collapsed));
  }
  function setWidth(px) {
    const width = Math.min(384, Math.max(208, Math.round(px)));
    app.style.setProperty('--sidebar-width', width + 'px');
    divider.setAttribute('aria-valuenow', width);
  }
  setCollapsed(read('collapsed') === 'true');
  compact.addEventListener('change', () => setCollapsed(app.classList.contains('collapsed')));
  toggle.addEventListener('click', event => {
    if (compact.matches) return;
    event.preventDefault();
    const collapsed = !app.classList.contains('collapsed');
    setCollapsed(collapsed);
    save('collapsed', collapsed);
  });
  divider.setAttribute('aria-valuemin', 208);
  divider.setAttribute('aria-valuemax', 384);
  setWidth(Number(read('sidebarWidth')) || 252);
  divider.addEventListener('pointerdown', e => {
    if (e.button === 0) divider.setPointerCapture(e.pointerId);
  });
  divider.addEventListener('pointermove', e => {
    if (divider.hasPointerCapture(e.pointerId)) setWidth(e.clientX);
  });
  divider.addEventListener('lostpointercapture', () => save('sidebarWidth', divider.getAttribute('aria-valuenow')));
  divider.addEventListener('keydown', e => {
    const value = Number(divider.getAttribute('aria-valuenow'));
    const next = { ArrowLeft: value - 12, ArrowRight: value + 12, Home: 208, End: 384 }[e.key];
    if (next == null) return;
    e.preventDefault();
    setWidth(next);
    save('sidebarWidth', divider.getAttribute('aria-valuenow'));
  });

  const searchKey = value => value.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase().trim();
  const filter = byId('filter-sessions');
  function filterSessions() {
    const query = searchKey(filter.value);
    const items = byId('chat-history').querySelectorAll('.history-item');
    for (const item of items) item.hidden = !searchKey(item.querySelector('.history-label').textContent).includes(query);
    byId('sessions-empty').hidden = !items.length || Array.from(items).some(item => !item.hidden);
  }
  filter.addEventListener('input', filterSessions);
  new MutationObserver(filterSessions).observe(byId('chat-history'), { childList: true });

  const dialog = byId('commands');
  const search = byId('command-search');
  const results = byId('command-results');
  const open = byId('open-commands');
  if (navigator.platform.startsWith('Mac')) open.querySelector('kbd').textContent = '⌘ P';
  function highlight(index) {
    const count = results.childElementCount;
    if (!count) return;
    const item = results.children[(index + count) % count];
    results.querySelector('[aria-selected=true]')?.setAttribute('aria-selected', 'false');
    item.setAttribute('aria-selected', 'true');
    search.setAttribute('aria-activedescendant', item.id);
    item.scrollIntoView({ block: 'nearest' });
  }
  function renderCommands() {
    const query = searchKey(search.value);
    const options = document.createDocumentFragment();
    search.removeAttribute('aria-activedescendant');
    const history = app.dataset.activePanel === 'agent'
      ? '#btn-new-session, #agent-session-list .agent-session-item'
      : '#btn-new-chat, #chat-history .history-item';
    const buttons = document.querySelectorAll('.tab-bar [data-panel], ' + history + ', #model-menu button[data-model]');
    for (const button of buttons) {
      const session = button.querySelector('.history-label, .agent-session-name');
      const model = button.querySelector('.model-menu-name');
      const label = (session || model || button).textContent.trim();
      const kind = model ? t('Model') : session ? t('Session') : t('Navigate');
      if (!searchKey(label + ' ' + kind + ' ' + (button.dataset.model || '')).includes(query)) continue;
      const item = document.createElement('div');
      item.id = 'cmd-' + options.childElementCount;
      item.setAttribute('role', 'option');
      item.textContent = label;
      const tag = document.createElement('small');
      tag.textContent = kind;
      item.append(tag);
      item.addEventListener('click', () => {
        if (!button.isConnected) return renderCommands();
        dialog.close();
        button.click();
      });
      options.append(item);
    }
    results.replaceChildren(options);
    dialog.querySelector('p').hidden = !!results.childElementCount;
    highlight(0);
  }
  open.addEventListener('click', () => {
    search.value = '';
    dialog.showModal();
    renderCommands();
  });
  dialog.addEventListener('close', () => results.replaceChildren());
  dialog.addEventListener('click', e => { if (e.target === dialog) dialog.close(); });
  search.addEventListener('input', renderCommands);
  search.addEventListener('keydown', e => {
    if (e.isComposing) return;
    const selected = results.querySelector('[aria-selected=true]');
    if (e.key === 'Enter') {
      e.preventDefault();
      selected?.click();
    } else if (['ArrowDown', 'ArrowUp'].includes(e.key)) {
      e.preventDefault();
      highlight(Array.from(results.children).indexOf(selected) + (e.key === 'ArrowDown' ? 1 : -1));
    }
  });
  document.addEventListener('keydown', e => {
    if (e.isComposing || e.defaultPrevented || e.altKey || !(e.ctrlKey || e.metaKey)) return;
    if (e.key.toLowerCase() === 'p' && !document.querySelector('dialog[open]') && !app.classList.contains('hidden')) {
      e.preventDefault();
      open.click();
    }
  });
})();
