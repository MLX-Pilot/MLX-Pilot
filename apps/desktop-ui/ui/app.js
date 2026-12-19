const appText = globalThis.MLXPilotLocale?.createTranslator("app") ??
  ((message, ...values) => typeof message === "string" ? message : String.raw({ raw: message }, ...values));

/* ============================================================
   MLX PILOT — Orbital Command
   Fully functional frontend with backend API integration
   ============================================================ */

(function () {
  'use strict';

  const DEFAULT_DAEMON_URL = 'http://127.0.0.1:11435';
  const DAEMON_READY_EVENT = 'mlx-pilot-daemon-ready';
  const API_DEFAULT_TIMEOUT_MS = 8000;
  const API_SLOW_TIMEOUT_MS = 20000;
  const MODEL_CACHE_KEY = 'mlxPilotModelCache';
  const CURRENT_MODEL_KEY = 'mlxPilotCurrentModel';

  const AGENT_LOCAL_PROVIDER_CHOICE = 'mlx-pilot-local';
  const CLOUD_PROVIDER_DEFAULTS = {
    anthropic: {
      label: 'Anthropic',
      modelId: 'claude-3.5-sonnet',
      secretKeys: ['ANTHROPIC_API_KEY'],
    },
    openai: {
      label: 'OpenAI',
      modelId: 'gpt-4o-mini',
      secretKeys: ['OPENAI_API_KEY'],
    },
    openrouter: {
      label: 'OpenRouter',
      modelId: 'openai/gpt-4o-mini',
      secretKeys: ['OPENROUTER_API_KEY'],
    },
    deepseek: {
      label: 'DeepSeek',
      modelId: 'deepseek-chat',
      secretKeys: ['DEEPSEEK_API_KEY'],
    },
    groq: {
      label: 'Groq',
      modelId: 'llama-3.3-70b-versatile',
      secretKeys: ['GROQ_API_KEY'],
    },
    gemini: {
      label: 'Gemini',
      modelId: 'gemini-2.0-flash',
      secretKeys: ['GEMINI_API_KEY', 'GOOGLE_API_KEY'],
    },
    zai: {
      label: 'ZAI',
      modelId: 'glm-4.5',
      secretKeys: ['ZAI_API_KEY'],
    },
    perplexity: {
      label: 'Perplexity',
      modelId: 'sonar-pro',
      secretKeys: ['PERPLEXITY_API_KEY'],
    },
  };
  const AGENT_PROVIDER_PROFILE_TYPES = [
    { value: 'ollama', label: 'Ollama (local)' },
    { value: 'mlx', label: 'MLX (local)' },
    { value: 'omlx', label: 'oMLX (local)' },
    { value: 'llamacpp', label: 'llama.cpp (local)' },
    { value: 'strata', label: 'Strata (local)' },
    { value: 'openai', label: 'OpenAI' },
    { value: 'anthropic', label: 'Anthropic' },
    { value: 'openrouter', label: 'OpenRouter' },
    { value: 'deepseek', label: 'DeepSeek' },
    { value: 'groq', label: 'Groq' },
    { value: 'gemini', label: 'Gemini' },
    { value: 'zai', label: 'ZAI' },
    { value: 'perplexity', label: 'Perplexity' },
  ];
  function readStorage(key) {
    try {
      return localStorage.getItem(key);
    } catch {
      return null;
    }
  }

  function readJsonStorage(key, fallback) {
    const raw = readStorage(key);
    if (!raw) return fallback;
    try {
      return JSON.parse(raw);
    } catch {
      return fallback;
    }
  }

  const cachedModels = readJsonStorage(MODEL_CACHE_KEY, []);
  const cachedCurrentModel = readStorage(CURRENT_MODEL_KEY);

  // -- State --------------------------------------------------
  const state = {
    daemonUrl: window.__MLX_PILOT_DAEMON_URL__ || readStorage('mlxPilotDaemonUrl') || DEFAULT_DAEMON_URL,
    models: Array.isArray(cachedModels) ? cachedModels : [],
    modelsLoaded: Array.isArray(cachedModels) && cachedModels.length > 0,
    modelsLoading: false,
    modelLoadError: '',
    modelsStale: true,
    modelsPromise: null,
    currentModel: cachedCurrentModel || null,
    messages: [],
    isStreaming: false,
    streamController: null,
    webSearchEnabled: false,
    airllmEnabled: false,
    healthOk: false,
    healthBackends: [],
    provider: '',
    runtimeStartup: null,
    daemonConfig: null,
    catalogModels: [],
    downloads: [],
    downloadsLoading: false,
    downloadRefreshTimer: null,
    agentConfig: null,
    agentSessions: [],
    currentSessionId: null,
    auditEntries: [],
    auditFilter: 'all',
    plugins: [],
    skills: [],
    tools: [],
    channels: [],
    environmentVars: [],
    // Workflows nativos (mlx-flow).
    flows: [],
    flowCatalog: { nodes: [], tools: [] },
    flowDisplayCatalog: { nodes: [] },
    flowRun: null,
    flowRuns: [],
    flowEditor: {
      initialized: false,
      flow: null,
      selectedNodeId: null,
      connectingFrom: null,
      validation: null,
      advancedOpen: false,
      viewport: { x: 80, y: 80, zoom: 1 },
      drag: null,
      history: [],
      historyIndex: -1,
      savedSnapshot: null,
    },
    agentProviderOptions: [],
    consoleEntries: [],
    desktopLogEntries: [],
    desktopRuntimeInfo: null,
    pendingAgentShortcut: null,
    activeDiscoverTab: 'catalog',
    activePanel: 'chat',
  };

  const originalConsole = {
    log: console.log.bind(console),
    info: console.info.bind(console),
    warn: console.warn.bind(console),
    error: console.error.bind(console),
  };

  async function nativeInvoke(command, args = {}) {
    const invoke = window.__TAURI__?.core?.invoke || window.__TAURI__?.tauri?.invoke;
    if (typeof invoke !== 'function') {
      return Promise.reject(new Error(appText('Tauri runtime unavailable')));
    }
    return invoke(command, args);
  }

  function stringifyConsoleArg(value) {
    if (value instanceof Error) return value.stack || value.message;
    if (typeof value === 'string') return value;
    try {
      return JSON.stringify(value);
    } catch {
      return String(value);
    }
  }

  function pushConsoleEntry(level, source, message) {
    const entry = {
      time: new Date().toISOString(),
      level: String(level || 'info').toLowerCase(),
      source: source || 'ui',
      message: String(message || '').replace(/\s+/g, ' ').trim(),
    };
    state.consoleEntries.push(entry);
    if (state.consoleEntries.length > 300) state.consoleEntries.shift();
    void nativeInvoke('desktop_log_append', {
      level: entry.level,
      message: `${entry.source}: ${entry.message}`,
    }).catch(() => {});
    renderConsole();
  }

  ['log', 'info', 'warn', 'error'].forEach((level) => {
    console[level] = (...args) => {
      originalConsole[level](...args);
      pushConsoleEntry(level === 'log' ? 'info' : level, 'ui', args.map(stringifyConsoleArg).join(' '));
    };
  });

  window.addEventListener('error', (event) => {
    pushConsoleEntry('error', 'window', `${event.message || appText('Error with no message')} ${event.filename || ''}:${event.lineno || 0}`);
  });

  window.addEventListener('unhandledrejection', (event) => {
    pushConsoleEntry('error', 'promise', stringifyConsoleArg(event.reason || appText('Promise rejected without a reason')));
  });

  function stripModelDecoration(value) {
    return String(value || '')
      .trim()
      .replace(/\s+\[(Ollama|MLX|oMLX|llama\.cpp|Strata)\]$/i, '')
      .trim();
  }

  function humanizeModelLabel(value) {
    return stripModelDecoration(value).replace(/^(ollama|mlx|omlx|llama|strata)::/i, '').trim();
  }

  function normalizeProviderId(provider) {
    const normalized = String(provider || '').trim().toLowerCase();
    if (!normalized) return '';
    if (normalized === AGENT_LOCAL_PROVIDER_CHOICE || normalized === 'mlx-pilot') return 'mlx-pilot';
    if (normalized.includes('ollama')) return 'ollama';
    if (normalized === 'omlx') return 'omlx';
    if (normalized === 'mlx' || normalized.includes('mlx')) return 'mlx';
    if (normalized.includes('llama')) return 'llamacpp';
    if (normalized.includes('anthropic')) return 'anthropic';
    if (normalized.includes('openrouter')) return 'openrouter';
    if (normalized.includes('deepseek')) return 'deepseek';
    if (normalized.includes('groq')) return 'groq';
    if (normalized.includes('gemini') || normalized.includes('google')) return 'gemini';
    if (normalized.includes('zai') || normalized.includes('zhipu')) return 'zai';
    if (normalized.includes('perplexity')) return 'perplexity';
    if (normalized.includes('openai')) return 'openai';
    if (normalized === 'local' || normalized === 'auto') return normalized;
    return normalized;
  }

  function isLocalProvider(provider) {
    const normalized = normalizeProviderId(provider);
    return normalized === 'mlx-pilot'
      || normalized === 'ollama'
      || normalized === 'mlx'
      || normalized === 'omlx'
      || normalized === 'llamacpp'
      || normalized === 'strata'
      || normalized === 'local'
      || normalized === 'auto';
  }

  function providerDisplayName(provider) {
    const normalized = normalizeProviderId(provider);
    if (isLocalProvider(normalized)) return 'MLX-Pilot';
    if (normalized === 'openai') return 'OpenAI';
    if (normalized === 'anthropic') return 'Anthropic';
    if (normalized === 'openrouter') return 'OpenRouter';
    if (normalized === 'deepseek') return 'DeepSeek';
    if (normalized === 'groq') return 'Groq';
    if (normalized === 'gemini') return 'Gemini';
    if (normalized === 'zai') return 'ZAI';
    if (normalized === 'perplexity') return 'Perplexity';
    return normalized ? normalized.charAt(0).toUpperCase() + normalized.slice(1) : 'MLX-Pilot';
  }

  function providerPrefix(provider) {
    const normalized = String(provider || '').trim().toLowerCase();
    if (normalized.includes('ollama')) return 'ollama::';
    if (normalized === 'mlx-pilot') return '';
    if (normalized === 'omlx') return 'omlx::';
    if (normalized === 'mlx' || normalized.includes('mlx')) return 'mlx::';
    if (normalized.includes('llama')) return 'llama::';
    if (normalized === 'strata') return 'strata::';
    return '';
  }

  function inferModelProvider(modelId, fallback = '') {
    const raw = String(modelId || '').trim().toLowerCase();
    const prefix = /^(ollama|mlx|omlx|llama|strata)::/.exec(raw)?.[1]
      || providerPrefix(fallback || state.models.find(model => model.id === modelId)?.provider).slice(0, -2);
    return normalizeProviderId(prefix) || fallback || state.agentConfig?.provider || state.provider || 'configured';
  }

  function resolveModelId(candidate, provider = '') {
    const raw = stripModelDecoration(candidate);
    if (!raw) return '';

    const prefix = providerPrefix(provider);
    if ((prefix === 'strata::' || prefix === 'omlx::') && !raw.includes('::')) return `${prefix}${raw}`;

    const candidates = prefix && !raw.includes('::')
      ? state.models.filter(model => providerPrefix(model.provider) === prefix || model.id.startsWith(prefix))
      : state.models;
    const exact = candidates.find(model =>
      model.id === raw
      || (raw.includes('::') && providerPrefix(model.provider) + model.id === raw)
      || model.name === raw
      || stripModelDecoration(model.id) === raw
      || stripModelDecoration(model.name) === raw
    );
    if (exact) return exact.id;

    if (!raw.includes('::')) {
      const suffixMatch = candidates.find(model => model.id.endsWith(`::${raw}`));
      if (suffixMatch) return suffixMatch.id;
    }

    if (prefix && !raw.startsWith(prefix) && !raw.includes('::') && !raw.includes('/') && !raw.includes('\\')) {
      return `${prefix}${raw}`;
    }

    return raw;
  }

  function resolveChatModelId(id) {
    return state.models.some(model => model.id === id) ? id : resolveModelId(id, state.agentConfig?.provider);
  }

  function activeModelId() {
    return state.currentModel ? resolveChatModelId(state.currentModel)
      : resolveModelId(state.agentConfig?.model_id, state.agentConfig?.provider);
  }

  function activeAgentModelId() {
    return resolveModelId(state.agentConfig?.model_id || state.currentModel || '', state.agentConfig?.provider)
      || activeModelId();
  }

  function currentPanelId() {
    return state.activePanel || document.querySelector('.tab.active')?.dataset.panel || 'chat';
  }

  function isAgentPanelActive() {
    return currentPanelId() === 'agent';
  }

  function modelCapabilityMode(model) {
    if (!model) return 'unknown';

    const explicit = String(model.agent_tool_mode || '').trim().toLowerCase();
    if (explicit) return explicit;
    if (model.is_available === false) return 'unknown';

    const provider = String(model.provider || inferModelProvider(model.id, '')).trim().toLowerCase();
    const label = `${model.id || ''} ${model.name || ''}`.toLowerCase();
    if (provider !== 'ollama') return 'chat_only';
    if (/(embed|embedding|nomic-embed|mxbai-embed)/.test(label)) return 'chat_only';
    if (/(deepseek-r1|dolphin3|dolphin-mixtral|mythomax)/.test(label)) return 'chat_only';
    if (/(llama3\.1|qwen2\.5|qwen2\.5-coder|qwen3:8b|qwen3:14b|qwen3\.5:9b)/.test(label)) return 'tool_ready';
    return 'unknown';
  }

  function modelCapabilityReason(model) {
    if (model?.agent_tool_reason) return model.agent_tool_reason;
    const mode = modelCapabilityMode(model);
    if (mode === 'tool_ready') return appText('Supports tool calling in the Agent.');
    if (mode === 'chat_only') return appText('Suitable for basic chat in this runtime.');
    return appText('Tool compatibility has yet to be verified.');
  }

  function isToolReadyModel(model) {
    return modelCapabilityMode(model) === 'tool_ready';
  }

  function recommendedAgentModelId() {
    const isLocal = model => isLocalProvider(model.provider || inferModelProvider(model.id, ''));
    const preferred = state.models.find(model =>
      isToolReadyModel(model)
      && isLocal(model)
      && (model.agent_recommended || /qwen3\.5:9b/i.test(`${model.id || ''} ${model.name || ''}`))
    );
    if (preferred) return preferred.id;
    const toolReady = state.models.find(model => isToolReadyModel(model) && isLocal(model));
    if (toolReady) return toolReady.id;
    // No tool-ready model (e.g. local llama.cpp): fall back to the first available local model.
    return state.models.find(isLocal)?.id || '';
  }

  function configuredEnvironmentKeys() {
    return new Set(
      (state.environmentVars || [])
        .filter(variable => variable && variable.present)
        .map(variable => String(variable.key || '').trim().toUpperCase())
        .filter(Boolean),
    );
  }

  function profileHasConfiguredSecret(profile) {
    if (!profile) return false;
    if (isLocalProvider(profile.provider)) return true;
    if (String(profile.api_key_ref || '').trim()) return true;
    const secretKeys = CLOUD_PROVIDER_DEFAULTS[normalizeProviderId(profile.provider)]?.secretKeys || [];
    const configuredKeys = configuredEnvironmentKeys();
    return secretKeys.some((key) => configuredKeys.has(key));
  }

  function defaultCloudModelForProvider(provider) {
    const normalized = normalizeProviderId(provider);
    if (
      state.agentConfig
      && normalizeProviderId(state.agentConfig.provider) === normalized
      && String(state.agentConfig.model_id || '').trim()
    ) {
      return state.agentConfig.model_id;
    }
    return CLOUD_PROVIDER_DEFAULTS[normalized]?.modelId || '';
  }

  function slugifyProfileId(value) {
    return String(value || '')
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '');
  }

  function createProviderProfileDraft(seed = {}) {
    const provider = normalizeProviderId(seed.provider || 'openai') || 'openai';
    const fallbackId = `${provider}-${Date.now()}`;
    return {
      id: String(seed.id || slugifyProfileId(seed.description) || fallbackId),
      description: String(seed.description || ''),
      provider,
      model_id: String(seed.model_id || defaultCloudModelForProvider(provider) || ''),
      base_url: String(seed.base_url || ''),
      api_key_ref: seed.api_key_ref != null ? String(seed.api_key_ref) : '',
      runtime_variant: String(seed.runtime_variant || state.agentConfig?.runtime_variant || 'classic'),
      custom_headers: seed.custom_headers || {},
    };
  }

  function syncProviderProfileRow(row) {
    if (!row) return;
    const providerInput = row.querySelector('[data-field="provider"]');
    const modelInput = row.querySelector('[data-field="model_id"]');
    const baseUrlInput = row.querySelector('[data-field="base_url"]');
    const secretInput = row.querySelector('[data-field="api_key_ref"]');
    const statusNode = row.querySelector('.agent-provider-profile-status');
    const useButton = row.querySelector('[data-action="use"]');
    const provider = normalizeProviderId(providerInput?.value || 'openai') || 'openai';
    const profile = {
      provider,
      api_key_ref: secretInput?.value || '',
    };
    const isLocal = isLocalProvider(provider);
    const omlxOption = providerInput.querySelector('option[value="omlx"]');
    omlxOption.disabled = !state.daemonConfig?.omlx_enabled;
    baseUrlInput.closest('.config-field').hidden = provider === 'omlx';
    secretInput.closest('.config-field').hidden = provider === 'omlx';

    if (modelInput && !String(modelInput.value || '').trim()) {
      modelInput.value = defaultCloudModelForProvider(provider) || '';
    }
    if (baseUrlInput && !String(baseUrlInput.value || '').trim() && provider === 'ollama') {
      baseUrlInput.placeholder = 'http://127.0.0.1:11434';
    } else if (baseUrlInput) {
      baseUrlInput.placeholder = provider === 'openai' ? 'https://api.openai.com/v1' : appText('Optional');
    }

    if (statusNode) {
      if (isLocal) {
        statusNode.textContent = 'Local';
      } else if (profileHasConfiguredSecret(profile)) {
        statusNode.textContent = appText('Secret configured');
      } else {
        statusNode.textContent = appText('Secret missing');
      }
    }
    if (useButton) {
      useButton.disabled = provider === 'omlx' ? omlxOption.disabled : !isLocal && !profileHasConfiguredSecret(profile);
    }
  }

  function renderAgentProviderProfiles() {
    const list = document.getElementById('agent-provider-profile-list');
    const note = document.getElementById('agent-provider-profiles-note');
    if (!list) return;

    const profiles = Array.isArray(state.agentConfig?.provider_profiles)
      ? state.agentConfig.provider_profiles
      : [];
    const activeProfileId = String(state.agentConfig?.provider_profile_id || '').trim();

    list.innerHTML = '';
    if (profiles.length === 0) {
      list.innerHTML = appText('<div class="agent-empty-copy">No profiles saved yet</div>');
    } else {
      profiles.forEach((profile) => {
        const draft = createProviderProfileDraft(profile);
        const row = document.createElement('div');
        row.className = 'plugin-item';
        row.dataset.profileId = draft.id;
        const providerOptions = AGENT_PROVIDER_PROFILE_TYPES
          .map((option) => `<option value="${esc(option.value)}"${option.value === draft.provider ? ' selected' : ''}>${esc(option.label)}</option>`)
          .join('');
        const isActive = draft.id === activeProfileId;
        row.innerHTML = appText`
          <div class="plugin-info" style="width:100%">
            <div style="display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap;margin-bottom:10px">
              <span class="plugin-name">${esc(draft.id)}</span>
              <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap">
                <span class="agent-meta-pill">${isActive ? appText('Active') : appText('Saved')}</span>
                <span class="agent-meta-pill agent-provider-profile-status">${isLocalProvider(draft.provider) ? 'Local' : (profileHasConfiguredSecret(draft) ? appText('Secret configured') : appText('Secret missing'))}</span>
                <button class="action-btn" type="button" data-action="use"${!isLocalProvider(draft.provider) && !profileHasConfiguredSecret(draft) ? ' disabled' : ''}>Use in Agent</button>
                <button class="action-btn danger" type="button" data-action="remove">Remove</button>
              </div>
            </div>
            <div class="config-fields">
              <div class="config-field">
                <label>Profile ID</label>
                <input type="text" class="input" data-field="id" value="${esc(draft.id)}" placeholder="openai-prod" />
              </div>
              <div class="config-field">
                <label>Provider</label>
                <select class="input" data-field="provider">${providerOptions}</select>
              </div>
              <div class="config-field">
                <label>Model ID</label>
                <input type="text" class="input" data-field="model_id" value="${esc(draft.model_id)}" placeholder="gpt-4o-mini" />
              </div>
              <div class="config-field">
                <label>Base URL</label>
                <input type="text" class="input" data-field="base_url" value="${esc(draft.base_url)}" placeholder="Optional" />
              </div>
              <div class="config-field">
                <label>Secret Ref</label>
                <input type="text" class="input" data-field="api_key_ref" value="${esc(draft.api_key_ref || '')}" placeholder="OPENAI_API_KEY" />
              </div>
              <div class="config-field">
                <label>Runtime</label>
                <select class="input" data-field="runtime_variant"></select>
              </div>
              <div class="config-field" style="grid-column:1 / -1">
                <label>Description</label>
                <input type="text" class="input" data-field="description" value="${esc(draft.description)}" placeholder="Production cloud profile" />
              </div>
            </div>
          </div>`;
        const runtime = row.querySelector('[data-field="runtime_variant"]');
        runtime.add(new Option(appText('Classic'), 'classic', false, draft.runtime_variant === 'classic'));
        runtime.add(new Option(appText('MLX-Pilot Agent'), 'internal', false, draft.runtime_variant === 'internal'));
        runtime.add(new Option(appText('Step-by-step planning (OODA)'), 'ooda', false, draft.runtime_variant === 'ooda'));
        list.appendChild(row);
        row.querySelectorAll('[data-field]').forEach((input) => {
          input.addEventListener('input', () => syncProviderProfileRow(row));
          input.addEventListener('change', () => syncProviderProfileRow(row));
        });
      });
    }

    list.querySelectorAll('[data-action="remove"]').forEach((button) => {
      button.addEventListener('click', () => {
        button.closest('[data-profile-id]')?.remove();
        if (!list.children.length) {
          list.innerHTML = appText('<div class="agent-empty-copy">No profiles saved yet</div>');
        }
      });
    });

    list.querySelectorAll('[data-action="use"]').forEach((button) => {
      button.addEventListener('click', async () => {
        const profileId = button.closest('[data-profile-id]')?.dataset.profileId;
        if (!profileId) return;
        await activateAgentProviderProfile(profileId);
      });
    });

    list.querySelectorAll('[data-profile-id]').forEach((row) => syncProviderProfileRow(row));

    if (note) {
      const active = profiles.find((profile) => profile.id === activeProfileId);
      note.textContent = active
        ? appText`Active profile: ${active.id} (${providerDisplayName(active.provider)}).`
        : appText('Edit the provider, model, endpoint, and secret reference. Activate a profile to use its backend in the Agent.');
    }
  }

  function readAgentProviderProfilesFromDom() {
    const rows = Array.from(document.querySelectorAll('#agent-provider-profile-list [data-profile-id]'));
    const existingProfiles = new Map(
      (state.agentConfig?.provider_profiles || []).map((profile) => [String(profile.id || ''), profile]),
    );
    const profiles = [];
    const seenIds = new Set();

    rows.forEach((row, index) => {
      const provider = normalizeProviderId(row.querySelector('[data-field="provider"]')?.value || 'openai') || 'openai';
      const inputId = row.querySelector('[data-field="id"]')?.value || '';
      const id = slugifyProfileId(inputId) || `${provider}-${index + 1}`;
      if (seenIds.has(id)) {
        throw new Error(appText`Duplicate profile ID: ${id}`);
      }
      seenIds.add(id);
      const previous = existingProfiles.get(String(row.dataset.profileId || '')) || existingProfiles.get(id) || {};
      profiles.push({
        ...previous,
        id,
        description: String(row.querySelector('[data-field="description"]')?.value || '').trim(),
        provider,
        model_id: String(row.querySelector('[data-field="model_id"]')?.value || '').trim() || defaultCloudModelForProvider(provider),
        base_url: provider === 'omlx' ? '' : String(row.querySelector('[data-field="base_url"]')?.value || '').trim(),
        api_key_ref: provider === 'omlx' ? null : String(row.querySelector('[data-field="api_key_ref"]')?.value || '').trim() || null,
        runtime_variant: String(row.querySelector('[data-field="runtime_variant"]')?.value || 'classic').trim() || 'classic',
        custom_headers: provider === 'omlx' ? {} : previous.custom_headers || {},
      });
    });

    return profiles;
  }

  function buildAgentProviderOptions() {
    const profiles = Array.isArray(state.agentConfig?.provider_profiles)
      ? state.agentConfig.provider_profiles
      : [];
    const options = [];
    const localProfiles = profiles.filter((profile) => isLocalProvider(profile.provider));
    const preferredLocalProfile =
      localProfiles.find((profile) => normalizeProviderId(profile.provider) === normalizeProviderId(state.agentConfig?.provider))
      || localProfiles[0]
      || null;
    const localModelId = resolveModelId(
      isLocalProvider(state.agentConfig?.provider)
        ? state.agentConfig?.model_id
        : (recommendedAgentModelId() || state.currentModel || preferredLocalProfile?.model_id || ''),
      preferredLocalProfile?.provider || state.agentConfig?.provider || 'ollama',
    );

    options.push({
      value: AGENT_LOCAL_PROVIDER_CHOICE,
      label: 'MLX-Pilot',
      provider: 'mlx-pilot',
      kind: 'local',
      profileId: preferredLocalProfile?.id || null,
      modelId: localModelId,
      description: appText('Local models are grouped under the MLX-Pilot runtime.'),
    });

    const selectedProfileId = String(state.agentConfig?.provider_profile_id || '').trim();
    const groupedProfiles = new Map();
    profiles
      .filter((profile) => !isLocalProvider(profile.provider) && profileHasConfiguredSecret(profile))
      .forEach((profile) => {
        const providerId = normalizeProviderId(profile.provider);
        const existing = groupedProfiles.get(providerId);
        if (!existing || existing.id !== selectedProfileId) {
          groupedProfiles.set(providerId, profile);
        }
        if (profile.id === selectedProfileId) {
          groupedProfiles.set(providerId, profile);
        }
      });

    groupedProfiles.forEach((profile, providerId) => {
      options.push({
        value: `cloud:${providerId}`,
        label: providerDisplayName(providerId),
        provider: providerId,
        kind: 'cloud',
        profileId: profile.id || null,
        modelId: profile.model_id || defaultCloudModelForProvider(providerId),
        description: profile.model_id || providerDisplayName(providerId),
      });
    });

    Object.entries(CLOUD_PROVIDER_DEFAULTS).forEach(([providerId, descriptor]) => {
      if (groupedProfiles.has(providerId)) return;
      const configuredKeys = configuredEnvironmentKeys();
      const hasSecret = descriptor.secretKeys.some((key) => configuredKeys.has(key));
      const usingGlobalAgentSecret =
        normalizeProviderId(state.agentConfig?.provider) === providerId
        && Boolean(String(state.agentConfig?.api_key_ref || state.agentConfig?.api_key || '').trim());
      if (!hasSecret && !usingGlobalAgentSecret) return;
      options.push({
        value: `cloud:${providerId}`,
        label: descriptor.label,
        provider: providerId,
        kind: 'cloud',
        profileId: null,
        modelId: defaultCloudModelForProvider(providerId),
        description: appText('Secret configured in the local environment.'),
      });
    });

    state.agentProviderOptions = options;
    return options;
  }

  function currentAgentProviderChoiceValue() {
    const options = state.agentProviderOptions.length ? state.agentProviderOptions : buildAgentProviderOptions();
    if (isLocalProvider(state.agentConfig?.provider)) {
      return AGENT_LOCAL_PROVIDER_CHOICE;
    }
    const providerId = normalizeProviderId(state.agentConfig?.provider);
    const selectedProfileId = String(state.agentConfig?.provider_profile_id || '').trim();
    const matched =
      options.find((option) => option.provider === providerId && option.profileId && option.profileId === selectedProfileId)
      || options.find((option) => option.provider === providerId);
    return matched?.value || AGENT_LOCAL_PROVIDER_CHOICE;
  }

  function selectedAgentProviderOption() {
    const select = document.getElementById('agent-provider-select');
    const choiceValue = select?.value || currentAgentProviderChoiceValue();
    const options = state.agentProviderOptions.length ? state.agentProviderOptions : buildAgentProviderOptions();
    return options.find((option) => option.value === choiceValue) || options[0] || null;
  }

  function renderAgentProviderSelector() {
    const select = document.getElementById('agent-provider-select');
    const note = document.getElementById('agent-provider-note');
    if (!select) return;

    const options = buildAgentProviderOptions();
    const currentValue = currentAgentProviderChoiceValue();

    select.innerHTML = '';
    options.forEach((option) => {
      const node = document.createElement('option');
      node.value = option.value;
      node.textContent = option.kind === 'local'
        ? `${option.label} (local)`
        : `${option.label} (${String(option.modelId || appText('default model'))})`;
      select.appendChild(node);
    });

    if (options.some((option) => option.value === currentValue)) {
      select.value = currentValue;
    } else if (options[0]) {
      select.value = options[0].value;
    }

    const selected = selectedAgentProviderOption();
    if (!note) return;
    if (!selected) {
      note.textContent = appText('Select a provider for the Agent.');
    } else if (selected.kind === 'local') {
      note.textContent = appText('Local models appear as MLX-Pilot. Choose the Agent model in the model picker.');
    } else {
      note.textContent = appText`${selected.label} appears once its secret is configured. Default model: ${String(selected.modelId || '-')}.`;
    }
  }

  function visibleModelsForCurrentPanel() {
    if (!isAgentPanelActive()) return state.models;
    const providerOption = selectedAgentProviderOption();
    if (providerOption?.kind === 'cloud') {
      const cloudModelId = resolveModelId(
        providerOption.modelId || state.agentConfig?.model_id || '',
        providerOption.provider,
      );
      if (!cloudModelId) return [];
      const current = state.models.find((model) => model.id === cloudModelId);
      return current ? [current] : [];
    }
    // Show every local model — tool-readiness is surfaced as a badge, never used to hide models.
    return state.models.filter((model) =>
      isLocalProvider(model.provider || inferModelProvider(model.id, ''))
    );
  }

  function capabilityBadge(mode) {
    if (mode === 'tool_ready') return { label: appText('Tool-ready'), tone: 'tool-ready' };
    if (mode === 'chat_only') return { label: appText('Chat-only'), tone: 'chat-only' };
    return { label: appText('Check compatibility'), tone: 'unknown' };
  }

  function agentConfigModelId(modelId, provider = '') {
    const resolvedId = resolveModelId(modelId, provider);
    const inferredProvider = inferModelProvider(resolvedId || modelId, provider);
    const raw = stripModelDecoration(resolvedId || modelId);
    if (inferredProvider === 'ollama') return raw.replace(/^ollama::/i, '');
    if (inferredProvider === 'mlx') return raw.replace(/^mlx::/i, '');
    if (inferredProvider === 'omlx') return raw.replace(/^omlx::/i, '');
    if (inferredProvider === 'llamacpp') return raw.replace(/^llama::/i, '');
    if (inferredProvider === 'strata') return raw.replace(/^strata::/i, '');
    return raw;
  }

  async function persistAgentModelSelection(modelId) {
    const resolvedId = resolveChatModelId(modelId);
    if (!resolvedId) return false;

    const model = state.models.find(entry => entry.id === resolvedId);
    const provider = inferModelProvider(resolvedId, model?.provider || state.agentConfig?.provider || 'llamacpp');
    const payload = {
      provider,
      model_id: agentConfigModelId(resolvedId, provider),
    };

    if (
      state.agentConfig
      && state.agentConfig.provider === payload.provider
      && state.agentConfig.model_id === payload.model_id
    ) {
      return true;
    }

    try {
      await updateAgentConfig(payload);
      return true;
    } catch (error) {
      console.error('Agent model save failed:', error);
      return false;
    } finally {
      renderAgentProviderSelector();
      hydrateModelShell();
      updateAgentWorkspaceSummary();
    }
  }

  function ensureAgentCompatibleModel() {
    const providerOption = selectedAgentProviderOption();
    if (providerOption?.kind === 'cloud') {
      if (providerOption.modelId) {
        ensureVisibleModel(providerOption.modelId, providerOption.provider);
      }
      return true;
    }

    const agentModel = activeAgentModelId();
    if (agentModel.startsWith('omlx::') && !state.daemonConfig?.omlx_enabled) return false;
    const current = state.models.find(model => model.id === agentModel);
    if (current && isLocalProvider(current.provider || inferModelProvider(current.id, ''))) return true;

    const fallbackId = recommendedAgentModelId();
    if (!fallbackId) return false;

    selectModel(fallbackId);
    return true;
  }

  // -- API ----------------------------------------------------
  async function api(path, opts = {}) {
    const url = (state.daemonUrl || DEFAULT_DAEMON_URL) + path;
    // Executar um fluxo pode envolver varias chamadas ao modelo, entao ganha o
    // teto maior; as demais rotas de /flows sao operacoes de arquivo.
    const flowRunRequest = /^\/flows\/[^/]+\/run$/.test(path);
    const longRequest =
      path.startsWith('/chat')
      || path.startsWith('/agent/run')
      || path.startsWith('/catalog/downloads');
    const inferredTimeoutMs = flowRunRequest
      ? 600000
      : longRequest
        ? 120000
        : API_DEFAULT_TIMEOUT_MS;
    const { timeoutMs = inferredTimeoutMs, headers: requestHeaders = {}, ...fetchOpts } = opts;
    const headers = { ...requestHeaders };

    // OCR can inspect a private draft before the user has chosen to upload it.
    if (path === '/vision/ocr') {
      const endpoint = URL.canParse(url) ? new URL(url) : null;
      if (!endpoint || !['http:', 'https:'].includes(endpoint.protocol) ||
          !/^(?:localhost|127(?:\.\d{1,3}){3}|\[::1\])$/.test(endpoint.hostname) ||
          endpoint.username || endpoint.password || endpoint.search || endpoint.hash || endpoint.pathname !== path) {
        throw new Error(appText('Text extraction requires a local daemon. Your image was not sent.'));
      }
      fetchOpts.redirect = 'error';
    }

    if (fetchOpts.body != null && !(fetchOpts.body instanceof FormData) && !Object.keys(headers).some(key => key.toLowerCase() === 'content-type')) {
      headers['Content-Type'] = 'application/json';
    }

    const controller = new AbortController();
    const timeoutId = setTimeout(() => controller.abort(), timeoutMs);
    const cancel = () => controller.abort();
    if (opts.signal?.aborted) cancel();
    opts.signal?.addEventListener('abort', cancel, { once: true });

    try {
      const res = await fetch(url, {
        ...fetchOpts,
        headers,
        signal: controller.signal,
      });
      if (res.status === 204 || res.status === 205) return null;
      if (!res.ok) {
        let msg = `HTTP ${res.status}`;
        try {
          const body = await res.json();
          if (body.error || body.message) {
            const code = body.error_code ? `${body.error_code}: ` : '';
            const main = body.error || body.message;
            const details = typeof body.details === 'string'
              ? body.details
              : body.details ? JSON.stringify(body.details) : '';
            msg = details && details !== main ? `${code}${main}: ${details}` : `${code}${main}`;
          }
        } catch (error) {
          if (error?.name === 'AbortError') throw error;
        }
        throw new Error(msg);
      }
      const text = await res.text();
      if (!text) return null;
      try { return JSON.parse(text); } catch { return { message: text }; }
    } catch (error) {
      if (error?.name === 'AbortError' && !opts.signal?.aborted) {
        throw new Error(appText`Timed out accessing ${path}`);
      }
      throw error;
    } finally {
      clearTimeout(timeoutId);
      opts.signal?.removeEventListener('abort', cancel);
    }

  }

  // -- Splash -------------------------------------------------
  const splash = document.getElementById('splash');
  const appEl = document.getElementById('app');
  function revealApp() {
    if (!splash || !appEl) return;
    splash.hidden = true;
    appEl.classList.remove('hidden');
  }

  function runtimeProviderStatus(modelId, fallbackProvider = '') {
    const provider = inferModelProvider(modelId, fallbackProvider);
    const normalized = provider === 'llama' || provider === 'llama.cpp' ? 'llamacpp' : provider;
    const snapshot = state.runtimeStartup?.providers;
    const providers = Array.isArray(snapshot) ? snapshot : state.healthBackends;
    return providers.find(entry => entry?.provider === normalized) || null;
  }

  function updateSelectedRuntimeStatus() {
    const agent = isAgentPanelActive();
    const model = agent ? activeAgentModelId() : activeModelId();
    const runtime = model ? runtimeProviderStatus(model, agent ? state.agentConfig?.provider : '') : null;
    renderRuntimeNotice(runtime);
    const readiness = runtime?.ready ? appText('Ready')
      : runtime?.phase === 'idle' ? appText('On demand')
      : providerPending(runtime) ? appText('Starting') : appText('Not ready');
    const description = runtime ? `${startupProviderLabel(runtime.provider)} · ${readiness}` : '';
    const status = document.getElementById('selected-runtime-status');
    const trigger = document.getElementById('model-trigger');
    if (status && status.textContent !== description) status.textContent = description;
    const runtimeButton = document.getElementById('welcome-runtime');
    if (runtimeButton && !agent) {
      runtimeButton.hidden = false;
      runtimeButton.textContent = description || (model ? currentModelLabel() : appText('Select a model'));
      runtimeButton.dataset.ready = String(!!runtime?.ready);
    }
    if (trigger) trigger.title = [description, runtime?.error].filter(Boolean).join(' — ');
    return description;
  }

  function ensureRuntimeReadyForModel(modelId, fallbackProvider = '') {
    const provider = inferModelProvider(modelId, fallbackProvider);
    if (!isLocalProvider(provider)) return;
    if (provider === 'omlx' && !state.daemonConfig?.omlx_enabled) {
      throw new Error(appText('Enable oMLX in Settings or choose a different model.'));
    }
    const runtime = runtimeProviderStatus(modelId, fallbackProvider);
    if (!runtime || runtime.ready || runtime.phase === 'idle') return;
    const cause = runtime.error || runtime.message || appText('local provider unavailable');
    throw new Error(appText`${startupProviderLabel(runtime.provider)} is not ready: ${cause}`);
  }

  function startupProviderLabel(provider) {
    return {
      ollama: 'Ollama',
      llamacpp: 'llama.cpp',
      mlx: 'MLX',
      omlx: 'oMLX',
      strata: 'Strata',
    }[provider] || provider;
  }

  function renderStartupStatus(snapshot) {
    if (!snapshot) return;
    state.runtimeStartup = snapshot;
    state.healthOk = snapshot.ready === true || ['ready', 'idle', 'install_required', 'cancelled'].includes(snapshot.phase);
    updateStatusBadge(state.healthOk, snapshot.degraded && snapshot.phase !== 'offline' ? 'degraded' : snapshot.phase);
    const message = document.getElementById('startup-message');
    const meta = document.getElementById('startup-meta');
    const progress = document.getElementById('startup-progress');
    const fill = document.getElementById('startup-progress-fill');
    const providers = document.getElementById('startup-providers');
    const cancel = document.getElementById('startup-cancel');
    const retry = document.getElementById('startup-retry');
    const technical = document.getElementById('startup-technical');
    const percent = Number(snapshot.progress_percent);
    const determinate = snapshot.progress_percent != null && Number.isFinite(percent);

    if (message) message.textContent = snapshot.message || appText('Preparing local providers');
    if (progress && fill) {
      progress.classList.toggle('indeterminate', !determinate);
      if (determinate) {
        const normalized = Math.max(0, Math.min(100, percent));
        fill.style.width = `${normalized}%`;
        fill.style.transform = 'none';
        progress.setAttribute('aria-valuenow', String(Math.round(normalized)));
      } else {
        fill.style.width = '';
        fill.style.transform = '';
        progress.removeAttribute('aria-valuenow');
      }
    }
    if (meta) {
      if (determinate && snapshot.bytes_total) {
        const speed = snapshot.bytes_per_second ? ` · ${fmtBytes(snapshot.bytes_per_second)}/s` : '';
        meta.textContent = appText`${Math.round(percent)}% · ${fmtBytes(snapshot.bytes_downloaded)} of ${fmtBytes(snapshot.bytes_total)}${speed}`;
      } else {
        meta.textContent = snapshot.step ? snapshot.step.replaceAll('_', ' ') : appText('Checking');
      }
    }
    if (providers) {
      providers.innerHTML = (snapshot.providers || []).map(provider => `
        <span class="startup-provider ${esc(provider.phase)}" title="${esc(provider.error || provider.message || '')}">
          ${esc(startupProviderLabel(provider.provider))}: ${provider.ready ? appText('ready') : provider.phase === 'unsupported' ? appText('not applicable') : esc(provider.phase)}
        </span>
      `).join('');
    }
    if (cancel) cancel.hidden = !snapshot.can_cancel;
    if (retry) retry.hidden = !['failed', 'cancelled', 'degraded'].includes(snapshot.phase);
    if (technical) {
      technical.textContent = JSON.stringify({
        phase: snapshot.phase,
        operation_id: snapshot.operation_id,
        providers: snapshot.providers,
        error: snapshot.error,
      }, null, 2);
    }
  }

  function renderRuntimeNotice(runtime) {
    const snapshot = state.runtimeStartup;
    if (!snapshot) return;
    const notice = document.getElementById('runtime-notice');
    const offline = snapshot.phase === 'offline';
    const preparing = providerPending(runtime);
    const install = runtime?.phase === 'install_required';
    const failure = runtime?.applicable !== false && !runtime?.ready && (runtime?.error || install || ['failed', 'cancelled'].includes(runtime?.phase));
    notice.hidden = !offline && !preparing && !failure;
    document.getElementById('runtime-diagnostics').hidden = !failure;
    setText('runtime-affected', failure ? [appText('Not ready'), startupProviderLabel(runtime.provider)].join(' · ') : '');
    setText('runtime-notice-text', failure ? runtime.error || runtime.message : '');
    const percent = runtime?.provider === 'ollama' ? snapshot.progress_percent : null;
    setText('runtime-progress', offline ? snapshot.message : preparing
      ? `${appText('Preparing local runtimes')} · ${runtime.message || snapshot.message || runtime.phase}${Number.isFinite(percent) ? ` · ${Math.round(percent)}%` : ''}`
      : '');
    const action = document.getElementById('runtime-retry');
    action.hidden = preparing && !snapshot.can_cancel;
    action.dataset.provider = runtime?.provider || '';
    action.dataset.runtimeAction = preparing ? 'cancel' : install ? 'install' : 'retry';
    action.textContent = preparing ? appText('Cancel') : install ? appText('Install Ollama') : appText('Retry');
  }

  let startupSkipped = false;
  let runtimePoll = null;
  const providerPending = provider => provider?.applicable !== false
    && ['checking', 'downloading', 'installing', 'updating', 'starting', 'validating'].includes(provider?.phase);
  const runtimePending = snapshot => snapshot?.providers?.some(providerPending);

  document.getElementById('startup-open')?.addEventListener('click', () => {
    startupSkipped = true;
    revealApp();
  });

  function monitorRuntimePreparation() {
    if (runtimePoll || !runtimePending(state.runtimeStartup)) return;
    let polling = false;
    let failures = 0;
    runtimePoll = setInterval(async () => {
      if (polling) return;
      polling = true;
      try {
        const snapshot = await api('/runtime/startup', { timeoutMs: 5000 });
        renderStartupStatus(snapshot);
        failures = 0;
        if (!runtimePending(snapshot)) {
          clearInterval(runtimePoll);
          runtimePoll = null;
          await loadModels({ force: true });
          if (state.activeDiscoverTab === 'engines') void loadEngines();
        }
      } catch (error) {
        pushConsoleEntry('warn', 'startup', error.message);
        if (++failures >= 4) {
          clearInterval(runtimePoll);
          runtimePoll = null;
        }
      } finally {
        polling = false;
      }
    }, 1500);
  }

  async function waitForRuntimeStartup() {
    let consecutiveErrors = 0;
    while (true) {
      try {
        const snapshot = await api('/runtime/startup', { timeoutMs: 5000 });
        consecutiveErrors = 0;
        renderStartupStatus(snapshot);
        if (startupSkipped || snapshot?.app_ready || ['failed', 'cancelled'].includes(snapshot?.phase)) {
          return snapshot;
        }
      } catch (error) {
        consecutiveErrors += 1;
        if (consecutiveErrors >= 4) {
          const failed = {
            phase: 'failed',
            step: 'failed',
            message: appText('Could not retrieve startup status'),
            app_ready: true,
            degraded: true,
            can_cancel: false,
            providers: [],
            error: error.message,
          };
          renderStartupStatus(failed);
          return failed;
        }
      }
      await new Promise(resolve => setTimeout(resolve, 450));
    }
  }

  async function requestRuntime(button, runtime, action) {
    if (!runtime || button.disabled) return;
    const provider = runtime.provider;
    const install = action === 'install';
    if (install) {
      const details = [appText('Install Ollama?'), runtime.install_version,
        runtime.install_size_bytes ? fmtBytes(runtime.install_size_bytes) : appText('Download size unavailable'), runtime.install_path];
      if (provider !== 'ollama' || runtime.phase !== 'install_required' || !confirm(details.filter(Boolean).join('\n'))) return;
    }
    button.disabled = true;
    try {
      const snapshot = await api('/runtime/startup/' + (action === 'cancel' ? 'cancel' : 'retry'), {
        method: 'POST', body: JSON.stringify(install ? { provider, install } : { provider }),
      });
      renderStartupStatus(snapshot);
      monitorRuntimePreparation();
      if (!runtimePending(snapshot)) await loadModels({ force: true });
      if (state.activeDiscoverTab === 'engines') await loadEngines();
    } catch (error) {
      pushConsoleEntry('error', 'startup', error.message);
      alert(error.message);
    } finally {
      button.disabled = false;
    }
  }

  document.getElementById('startup-cancel')?.addEventListener('click', event => {
    void requestRuntime(event.currentTarget, state.runtimeStartup?.providers?.find(providerPending), 'cancel');
  });

  document.getElementById('runtime-retry')?.addEventListener('click', async event => {
    const button = event.currentTarget;
    if (state.runtimeStartup?.phase === 'offline') {
      button.disabled = true;
      try { await bootSequence(); } finally { button.disabled = false; }
      return;
    }
    const runtime = state.runtimeStartup?.providers?.find(p => p.provider === button.dataset.provider);
    await requestRuntime(button, runtime, button.dataset.runtimeAction);
  });

  document.getElementById('startup-retry')?.addEventListener('click', event => {
    const failed = state.runtimeStartup?.providers?.find(p => p.applicable !== false && !p.ready && p.error);
    void requestRuntime(event.currentTarget, failed, 'retry');
  });

  async function refreshRuntimeStatus() {
    try {
      renderStartupStatus(await api('/runtime/startup', { timeoutMs: 5000 }));
      monitorRuntimePreparation();
    } catch (error) {
      pushConsoleEntry('warn', 'startup', error.message);
    }
  }

  function updateSidebarDaemonUrl(label) {
    const sidebarUrl = document.getElementById('sidebar-daemon-url');
    if (!sidebarUrl) return;

    if (label) {
      sidebarUrl.textContent = label;
      return;
    }

    if (!state.daemonUrl) {
      sidebarUrl.textContent = appText('Daemon disconnected');
      return;
    }

    sidebarUrl.textContent = `Daemon ${state.daemonUrl.replace(/^https?:\/\//, '')}`;
  }

  function updateSidebarConnectionStatus(online) {
    const dot = document.querySelector('.connection-status .status-dot');
    if (!dot) return;
    dot.classList.toggle('online', online);
    dot.classList.toggle('offline', !online);
  }

  const chatSidebar = document.getElementById('chat-sidebar');
  const compactChat = window.matchMedia?.('(max-width: 840px)');
  function syncChatSidebar() {
    chatSidebar.toggleAttribute('popover', !!compactChat?.matches);
  }
  compactChat?.addEventListener('change', syncChatSidebar);
  syncChatSidebar();

  function syncShellLayout(target) {
    if (!appEl) return;
    if (chatSidebar.hasAttribute('popover')) chatSidebar.hidePopover?.();
    appEl.dataset.activePanel = target;
    appEl.classList.toggle('chat-sidebar-visible', target === 'chat');
  }

  function saveModelCache() {
    try {
      localStorage.setItem(MODEL_CACHE_KEY, JSON.stringify(state.models));
      const resolvedModel = activeModelId();
      if (resolvedModel) {
        localStorage.setItem(CURRENT_MODEL_KEY, resolvedModel);
      }
    } catch {
      /* ignore storage errors */
    }
  }

  function ensureVisibleModel(modelId, provider) {
    const normalizedId = resolveModelId(modelId, provider);
    if (!normalizedId) return;
    if (normalizedId.startsWith('omlx::') && !state.daemonConfig?.omlx_enabled) return;

    const cached = readJsonStorage(MODEL_CACHE_KEY, []);
    const previous = Array.isArray(cached) ? cached.find(model => model.id === normalizedId) : null;
    const displayName = previous?.name || humanizeModelLabel(modelId) || normalizedId;

    if (state.models.some(model => model.id === normalizedId)) return;

    state.models = [
      ...state.models,
      {
        id: normalizedId,
        name: displayName,
        provider: inferModelProvider(normalizedId, provider),
        path: normalizedId,
        is_available: false,
        agent_tool_mode: null,
        agent_tool_reason: null,
        agent_recommended: false,
      },
    ];
  }

  const agentActions = document.querySelector('.chat-input-actions').cloneNode(true);
  agentActions.querySelectorAll('[id]').forEach(el => { el.id = 'agent-' + el.id; });
  agentActions.querySelectorAll('[aria-controls]').forEach(el => {
    el.setAttribute('aria-controls', 'agent-' + el.getAttribute('aria-controls'));
  });
  agentActions.querySelector('#agent-stop-chat').id = 'stop-agent';
  document.querySelector('.agent-input-box').classList.add('chat-input-wrapper');
  document.getElementById('agent-send-btn').remove();
  document.querySelector('.agent-input-box').append(agentActions);
  document.getElementById('agent-command-input').classList.add('chat-input');
  document.querySelector('.agent-input-zone').append(document.querySelector('.chat-hint').cloneNode(true));
  document.querySelector('.agent-input-zone').prepend(Object.assign(document.createElement('button'), {
    id: 'agent-jump-latest', type: 'button', hidden: true, textContent: '↓',
    title: appText('Go to latest message'), ariaLabel: appText('Go to latest message'),
  }));

  const composers = Object.fromEntries(['chat', 'agent'].map(panel => [
    panel, mountAttachmentComposer(panel),
  ]));
  let agentStreamController = null;
  const reasoningEffort = document.getElementById('reasoning-effort');
  const agentReasoningEffort = document.getElementById('agent-reasoning-effort');
  const effortLabels = {
    off: appText('Off'), on: appText('On'), minimal: appText('Minimal'), low: appText('Low'),
    medium: appText('Medium'), high: appText('High'), xhigh: appText('Extra high'), max: appText('Max'),
  };

  function composerModel(panel) {
    const id = panel === 'agent' ? activeAgentModelId() : activeModelId();
    const provider = panel === 'agent' ? normalizeProviderId(state.agentConfig?.provider) : inferModelProvider(id, '');
    return state.models.find(m => m.id === id && (!provider || m.provider === provider))
      || state.models.find(m => m.id === id);
  }

  function composerToggle(panel, action) {
    const id = action === 'web' ? 'web-search-toggle' : 'airllm-toggle';
    return document.getElementById((panel === 'agent' ? 'agent-' : '') + id);
  }

  function composerAirllm(panel) {
    return composerModel(panel)?.provider === 'mlx' && composerToggle(panel, 'airllm')?.classList.contains('active');
  }

  function renderReasoningPicker() {
    for (const panel of ['chat', 'agent']) {
      const model = composerModel(panel);
      const select = panel === 'chat' ? reasoningEffort : agentReasoningEffort;
      const picker = select.closest('label');
      const label = document.getElementById(panel === 'chat' ? 'reasoning-label' : 'agent-reasoning-label');
      const levels = Array.isArray(model?.reasoning_levels)
        ? model.reasoning_levels.filter(level => typeof level === 'string' && Object.hasOwn(effortLabels, level))
        : [];
      const airllmToggle = composerToggle(panel, 'airllm');
      airllmToggle.hidden = model?.provider !== 'mlx';
      select.replaceChildren();
      picker.hidden = !levels.length || composerAirllm(panel);
      if (!picker.hidden) {
        const profile = panel === 'agent' && !isLocalProvider(model.provider)
          ? String(state.agentConfig?.provider_profile_id || '') : '';
        const key = 'mlxPilotReasoningEffort:' + model.provider + ':' + (profile ? profile + ':' : '') + model.id;
        const saved = readStorage(key);
        const fallback = levels.includes(model.reasoning_default) ? effortLabels[model.reasoning_default] : '';
        select.add(new Option(appText('Default') + (fallback ? ' (' + fallback + ')' : ''), ''));
        for (const level of new Set(levels)) select.add(new Option(effortLabels[level], level));
        if (levels.includes(saved)) select.value = saved;
        const update = () => {
          label.textContent = select.selectedOptions[0]?.textContent || '';
          picker.classList.toggle('active', !!select.value);
        };
        update();
        select.onchange = () => {
          update();
          try {
            if (select.value) localStorage.setItem(key, select.value);
            else localStorage.removeItem(key);
          } catch { /* Session only. */ }
          renderReasoningPicker();
        };
      } else {
        select.onchange = null;
      }
      renderAttachmentComposer(panel);
    }
  }

  function attachmentVision(panel) {
    if (composerAirllm(panel)) return 'unsupported';
    const model = composerModel(panel);
    if (!model || !isLocalProvider(model.provider)) return 'unsupported';
    return model.vision_status || (model.vision === true ? 'ready' : 'unsupported');
  }

  function mountAttachmentComposer(panel) {
    const input = document.getElementById(panel === 'chat' ? 'chat-input' : 'agent-command-input');
    const wrapper = input.closest('.chat-input-wrapper');
    const media = document.createElement('div');
    media.className = 'composer-attachments';
    media.hidden = true;
    media.setAttribute('aria-label', appText('Attachments'));
    const notice = document.createElement('p');
    notice.className = 'composer-attachment-notice';
    notice.setAttribute('role', 'status');
    notice.hidden = true;
    const row = document.createElement('div');
    row.className = 'composer-editor';
    const picker = document.createElement('input');
    picker.type = 'file';
    picker.multiple = true;
    picker.hidden = true;
    picker.accept = '.png,.jpeg,.jpg,.webp,.pdf,.txt,.md,.csv';
    const plus = Object.assign(document.createElement('button'), {
      type: 'button', className: 'toggle-chip composer-attach', hidden: true, textContent: '+',
    });
    input.before(media, notice, row);
    row.append(plus, input, picker);
    const composer = {
      input, plus, media, notice, session: null, drafts: new Map(), processing: false,
      draft: { text: '', files: [], scope: null, message: '' },
    };
    plus.addEventListener('click', async () => {
      if (attachmentVision(panel) === 'ready') { picker.click(); return; }
      if (attachmentVision(panel) !== 'setup' || composer.processing) return;
      const model = composerModel(panel);
      const draft = composer.draft;
      composer.processing = true;
      renderAttachmentComposer(panel);
      try {
        const info = await api('/runtime/strata/vision?model_id=' + encodeURIComponent(model.id));
        if (composerModel(panel)?.id !== model.id) return;
        if (info.download_bytes && Number.isFinite(info.available_bytes) && info.available_bytes < info.download_bytes) {
          throw new Error(appText('There is not enough disk space for the vision component.'));
        }
        const details = [
          info.download_bytes ? appText`Download size ${fmtBytes(info.download_bytes)}` : '',
          Number.isFinite(info.available_bytes) ? appText`Disk space available ${fmtBytes(info.available_bytes)}` : '',
          info.reload_required ? appText('The runtime will reload the model.') : '',
        ].filter(Boolean).join('\n');
        if (!window.confirm([appText('Enable vision?'), details].filter(Boolean).join('\n'))) return;
        setAttachmentNotice(panel, appText('Preparing vision…'), draft);
        await api('/runtime/strata/vision', {
          method: 'POST', body: JSON.stringify({ model_id: model.id }), timeoutMs: 900000,
        });
        await loadModels({ force: true });
        setAttachmentNotice(panel, '', draft);
        input.focus();
      } catch (error) {
        setAttachmentNotice(panel, error.message, draft);
      } finally {
        composer.processing = false;
        renderAttachmentComposer(panel);
      }
    });
    picker.addEventListener('change', () => {
      queueAttachments(panel, picker.files);
      picker.value = '';
      input.focus();
    });
    input.addEventListener('paste', event => {
      const clipboard = event.clipboardData;
      const files = clipboard?.files?.length ? [...clipboard.files]
        : [...(clipboard?.items || [])].filter(item => item.kind === 'file').map(item => item.getAsFile()).filter(Boolean);
      if (!files.length) return;
      event.preventDefault();
      queueAttachments(panel, files);
      const text = clipboard.getData('text/plain');
      if (text) {
        input.setRangeText(text, input.selectionStart, input.selectionEnd, 'end');
        input.dispatchEvent(new Event('input', { bubbles: true }));
      }
    });
    for (const kind of ['dragenter', 'dragover', 'drop']) {
      wrapper.addEventListener(kind, event => {
        if (!event.dataTransfer || !Array.from(event.dataTransfer.types || []).includes('Files')) return;
        event.preventDefault();
        event.stopPropagation();
        if (kind === 'drop') queueAttachments(panel, event.dataTransfer.files);
      });
    }
    return composer;
  }

  function setAttachmentNotice(panel, message, draft = composers[panel].draft) {
    draft.message = message;
    if (composers[panel].draft === draft) renderAttachmentComposer(panel);
  }

  function queueAttachments(panel, files, normalized = false) {
    const composer = composers[panel];
    const vision = attachmentVision(panel);
    if (!['ready', 'setup', 'unknown', 'checking'].includes(vision)) {
      setAttachmentNotice(panel, appText('Choose a model that can receive images and files.'));
      return;
    }
    const draft = composer.draft;
    let unsupported = false;
    for (let file of files || []) {
      if (!/\.(png|jpe?g|webp|pdf|txt|md|csv)$/i.test(file.name) && !/^image\/(png|jpeg|webp)$/.test(file.type)) {
        unsupported = true;
        continue;
      }
      if (draft.files.some(item => item.file === file)) continue;
      // Local drag-and-drop may omit the MIME type even for supported images.
      if (!file.type || file.type === 'application/octet-stream') {
        const ext = /\.(png|jpe?g|webp)$/i.exec(file.name)?.[1].toLowerCase();
        if (ext) file = new File([file], file.name, { type: 'image/' + (ext === 'jpg' ? 'jpeg' : ext) });
      }
      draft.files.push({ file, name: file.name || appText('Image'), mime: file.type, size: file.size, normalized });
    }
    if (panel === 'agent' && draft.files.length) state.pendingAgentShortcut = null;
    setAttachmentNotice(panel, unsupported ? appText('Supported formats are PNG, JPEG, WebP, PDF, TXT, Markdown and CSV.') : '');
  }

  function changeComposerSession(panel, session, adoptDraft = false) {
    const composer = composers[panel];
    if (composer.session === session) return;
    composer.draft.text = composer.input.value;
    if (adoptDraft) {
      composer.drafts.delete(composer.session);
    } else {
      composer.drafts.set(composer.session, composer.draft);
      composer.draft = composer.drafts.get(session) || { text: '', files: [], scope: null, message: '' };
      composer.input.value = composer.draft.text;
      resizeTextArea(composer.input);
      if (panel === 'agent') state.pendingAgentShortcut = null;
    }
    composer.session = session;
    renderAttachmentComposer(panel);
  }

  function renderAttachmentComposer(panel) {
    const { draft, media, notice, plus, processing } = composers[panel];
    const vision = attachmentVision(panel);
    plus.hidden = vision !== 'ready' && vision !== 'setup';
    plus.disabled = processing;
    plus.title = appText(vision === 'setup' ? 'Enable vision' : 'Add attachments');
    plus.setAttribute('aria-label', plus.title);
    notice.textContent = draft.message || (draft.files.length && vision !== 'ready'
      ? appText(vision === 'setup' ? 'Enable vision to send these attachments.'
        : 'The selected model cannot receive these attachments yet.') : '');
    notice.hidden = !notice.textContent;
    media.hidden = !draft.files.length;
    const rendered = composers[panel].renderedFiles || [];
    if (rendered.length === draft.files.length && rendered.every((item, index) => item === draft.files[index])) return;
    composers[panel].renderedFiles = [...draft.files];
    media.querySelectorAll('img').forEach(image => URL.revokeObjectURL?.(image.src));
    media.replaceChildren(...draft.files.map(item => attachmentChip(item, () => {
      const index = draft.files.indexOf(item);
      if (index >= 0) draft.files.splice(index, 1);
      setAttachmentNotice(panel, '');
      composers[panel].input.focus();
    }, file => {
      const index = draft.files.indexOf(item);
      if (index < 0 || composers[panel].draft !== draft || (panel === 'chat' ? state.isStreaming : agentStreamController)) {
        throw new Error(appText('Reopen this image in the current draft after sending finishes.'));
      }
      // A crop is a new attachment. Never carry over a previous upload ID or scope.
      const original = item.original || item.file;
      draft.files[index] = {
        file, name: file.name, mime: file.type, size: file.size, normalized: item.normalized,
        original: file === original ? undefined : original,
      };
      setAttachmentNotice(panel, '');
      return media.children[index].querySelector('.attachment-preview');
    })));
  }

  function attachmentRoute(id, scope, path = '') {
    return '/api/uploads/' + encodeURIComponent(id) + path + '?scope=' + encodeURIComponent(scope);
  }

  async function attachmentBlob(item) {
    if (item.file) return item.file;
    const res = await fetch(state.daemonUrl + attachmentRoute(item.id, item.scope, '/raw'));
    if (!res.ok) throw new Error(appText('This file is unavailable. Attach it again to resend it.'));
    return res.blob();
  }

  async function copyAttachmentImage(item) {
    const blob = await attachmentBlob(item);
    if (blob.type === 'image/png') {
      await navigator.clipboard.write([new ClipboardItem({ [blob.type]: blob })]);
      return;
    }
    const bitmap = await createImageBitmap(blob);
    try {
      const canvas = document.createElement('canvas');
      canvas.width = bitmap.width;
      canvas.height = bitmap.height;
      canvas.getContext('2d').drawImage(bitmap, 0, 0);
      const png = await new Promise(resolve => canvas.toBlob(resolve, 'image/png'));
      if (!png) throw new Error(appText('Copy failed'));
      await navigator.clipboard.write([new ClipboardItem({ 'image/png': png })]);
    } finally { bitmap.close(); }
  }

  async function openAttachmentImage(item, trigger, replace) {
    const blob = await attachmentBlob(item);
    return MLXPilotImageInspector.open({
      blob, name: item.name, normalized: !item.file || item.normalized, original: item.original,
      trigger, replace, api, t: appText,
    });
  }

  function openAttachmentDialog(label, content, trigger) {
    const dialog = document.createElement('dialog');
    dialog.className = 'attachment-dialog';
    dialog.setAttribute('aria-label', label);
    const close = Object.assign(document.createElement('button'), {
      className: 'toggle-chip', type: 'button', textContent: appText('Close'),
    });
    close.onclick = () => dialog.close();
    dialog.addEventListener('close', () => {
      dialog.remove();
      trigger.focus();
    }, { once: true });
    dialog.append(close, content);
    document.body.append(dialog);
    dialog.showModal();
  }

  function attachmentChip(item, remove, replace) {
    const chip = document.createElement('div');
    chip.className = 'attachment-chip';
    const name = Object.assign(document.createElement('span'), { textContent: item.name || appText('Attachment') });
    const status = document.createElement('span');
    status.className = 'attachment-chip-status';
    status.setAttribute('role', 'status');
    chip.title = item.size ? item.name + ' · ' + fmtBytes(item.size) : item.name;
    chip.append(name, status);
    if (item.mime?.startsWith('image/')) {
      const preview = Object.assign(document.createElement('button'), {
        type: 'button', className: 'attachment-preview', ariaLabel: appText`View ${item.name}`,
      });
      preview.onclick = () => void openAttachmentImage(item, preview, replace).catch(e => { status.textContent = e.message; });
      function thumbnail(blob) {
        if (!URL.createObjectURL) return;
        const url = URL.createObjectURL(blob);
        const image = Object.assign(document.createElement('img'), { alt: '', src: url });
        if (item.file) {
          item.imageCheck = image.decode().then(() => {
            if (MLXPilotImageInspector.tooLarge(blob.size, image.naturalWidth, image.naturalHeight)) {
              status.textContent = appText('Crop before sending');
              return status.textContent;
            }
          }).catch(() => appText('Could not open this image.'));
        } else {
          image.onload = image.onerror = () => URL.revokeObjectURL(url);
        }
        preview.append(image);
      }
      if (item.file) thumbnail(item.file);
      else attachmentBlob(item).then(blob => {
        if (preview.isConnected) thumbnail(blob);
      }).catch(e => { status.textContent = e.message; });
      const copy = () => void copyAttachmentImage(item).then(() => {
        status.textContent = appText('Copied');
      }).catch(() => { status.textContent = appText('Copy failed'); });
      preview.onkeydown = event => {
        if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'c') {
          event.preventDefault();
          copy();
        }
      };
      const copyButton = Object.assign(document.createElement('button'), {
        type: 'button', className: 'attachment-action', textContent: '⧉',
        title: appText('Copy image'), ariaLabel: appText('Copy image'),
      });
      copyButton.onclick = copy;
      chip.prepend(preview);
      chip.append(copyButton);
    } else if (item.id && item.scope) {
      const viewText = appText('View text used from this file');
      const textButton = Object.assign(document.createElement('button'), {
        type: 'button', className: 'attachment-action', textContent: '≡',
        title: viewText, ariaLabel: viewText,
      });
      textButton.onclick = async () => {
        try {
          const extracted = await api(attachmentRoute(item.id, item.scope, '/extract'));
          const content = Object.assign(document.createElement('pre'), { textContent: extracted.content });
          openAttachmentDialog(viewText + ' · ' + item.name, content, textButton);
        } catch (error) {
          status.textContent = error.message;
        }
      };
      chip.append(textButton);
    }
    if (remove) {
      const button = Object.assign(document.createElement('button'), {
        type: 'button', className: 'attachment-action', textContent: '×',
        ariaLabel: appText`Remove ${item.name}`,
      });
      button.onclick = remove;
      chip.append(button);
    }
    return chip;
  }

  async function uploadDraftAttachments(draft, signal) {
    if (!draft.files.length) return [];
    draft.scope ||= crypto.randomUUID();
    const items = [...draft.files];
    for (const item of items) {
      const error = await item.imageCheck;
      signal.throwIfAborted();
      if (error) throw new Error(item.name + ' · ' + error);
    }
    for (const item of items) {
      if (item.id && item.scope === draft.scope) continue;
      const body = new FormData();
      body.set('scope', draft.scope);
      body.set('file', item.file);
      Object.assign(item, await api('/api/uploads', { method: 'POST', body, signal, timeoutMs: 120000 }), { scope: draft.scope });
    }
    return items;
  }

  function attachmentMetadata(message) {
    let metadata = message.metadata_json;
    if (typeof metadata === 'string') {
      try { metadata = JSON.parse(metadata); } catch { metadata = {}; }
    }
    return {
      scope: message.attachment_scope || metadata?.attachment_scope,
      attachments: message.attachments || metadata?.attachments || [],
    };
  }

  function renderMessageAttachments(element, message) {
    const { scope, attachments } = attachmentMetadata(message);
    if (!attachments.length || !scope) return;
    const list = document.createElement('div');
    list.className = 'message-attachments';
    for (const entry of attachments) {
      const id = typeof entry === 'string' ? entry : entry?.id;
      if (!id) continue;
      const placeholder = document.createElement('span');
      placeholder.className = 'attachment-chip';
      placeholder.textContent = entry.name || appText('Attachment');
      list.append(placeholder);
      const item = typeof entry === 'string' ? api(attachmentRoute(id, scope)) : Promise.resolve(entry);
      void item.then(meta => placeholder.replaceWith(attachmentChip({ ...meta, id, scope }))).catch(() => {
        placeholder.textContent = appText('Attachment unavailable');
      });
    }
    element.querySelector('.msg-content').before(list);
  }

  function validateComposerAttachments(panel) {
    const draft = composers[panel].draft;
    const historical = panel === 'agent' ? agentHistoryHasAttachments
      : state.messages.some(message => attachmentMetadata(message).attachments.length);
    if (!draft.files.length && !historical) return;
    if (attachmentVision(panel) !== 'ready') {
      throw new Error(appText('Choose a compatible model or enable vision to send this conversation with attachments.'));
    }
  }

  function hydrateModelShell() {
    const configuredModel = resolveModelId(state.agentConfig?.model_id || '', state.agentConfig?.provider);
    if (configuredModel) {
      ensureVisibleModel(configuredModel, state.agentConfig?.provider);
    }
    if (!state.currentModel && configuredModel && isLocalProvider(state.agentConfig?.provider)) {
      state.currentModel = configuredModel;
    }

    renderAgentProviderSelector();
    renderModelPicker();
    if (activeModelId()) setText('current-model', currentModelLabel());
    renderInstalledModels();
    updateAgentWorkspaceSummary();
  }

  function waitForInjectedDaemonUrl(timeoutMs = 900) {
    if (window.__MLX_PILOT_DAEMON_URL__) {
      return Promise.resolve(window.__MLX_PILOT_DAEMON_URL__);
    }

    return new Promise(resolve => {
      let settled = false;
      let timer = null;

      const handler = (event) => {
        if (settled) return;
        settled = true;
        window.removeEventListener(DAEMON_READY_EVENT, handler);
        if (timer) clearTimeout(timer);
        resolve(event?.detail?.url || window.__MLX_PILOT_DAEMON_URL__ || null);
      };

      window.addEventListener(DAEMON_READY_EVENT, handler);
      timer = setTimeout(() => {
        if (settled) return;
        settled = true;
        window.removeEventListener(DAEMON_READY_EVENT, handler);
        resolve(window.__MLX_PILOT_DAEMON_URL__ || null);
      }, timeoutMs);
    });
  }

  async function probeDaemon(url, timeoutMs = 1200) {
    if (!url) return null;

    const controller = new AbortController();
    const timeoutId = setTimeout(() => controller.abort(), timeoutMs);
    try {
      const healthUrl = new URL(url + '/health');
      if (!['http:', 'https:'].includes(healthUrl.protocol) || healthUrl.username ||
          healthUrl.password || healthUrl.search || healthUrl.hash) return null;

      const response = await fetch(healthUrl.href, {
        method: 'GET',
        headers: { Accept: 'application/json' },
        signal: controller.signal,
        cache: 'no-store',
        redirect: 'error',
      });

      if (response.status !== 200 || response.redirected || response.url !== healthUrl.href) return null;

      const health = JSON.parse(await response.text());
      // All daemon health phases prove connectivity, even if no provider is ready.
      if (!['ok', 'idle', 'starting', 'degraded', 'failed'].includes(health?.status) ||
          typeof health.provider !== 'string' || !health.provider.trim() ||
          typeof health.provider_ready !== 'boolean' || typeof health.degraded !== 'boolean') return null;
      return { health, endpoint: healthUrl.href.slice(0, -'/health'.length) };
    } catch {
      return null;
    } finally {
      clearTimeout(timeoutId);
    }
  }

  function daemonCandidates(...urls) {
    return [...new Set(urls.filter(Boolean).map(url => url.trim()).filter(Boolean))];
  }

  async function resolveDaemonConnection() {
    const injectedUrl = await waitForInjectedDaemonUrl();
    const candidates = daemonCandidates(
      injectedUrl,
      window.__MLX_PILOT_DAEMON_URL__,
      readStorage('mlxPilotDaemonUrl'),
      state.daemonUrl,
      DEFAULT_DAEMON_URL
    );

    for (const candidate of candidates) {
      let connection = await probeDaemon(candidate);
      // The embedded daemon starts on a separate thread and may bind after the WebView loads.
      if (!connection && injectedUrl && candidate === injectedUrl) {
        for (const waitMs of [200, 400, 800, 1200, 1600]) {
          await new Promise(resolve => setTimeout(resolve, waitMs));
          connection = await probeDaemon(candidate);
          if (connection) break;
        }
      }
      if (!connection) continue;
      const { health, endpoint } = connection;
      if (window.__TAURI__) {
        // The native logger acknowledges persistence. A logger failure must not block the UI.
        void nativeInvoke('desktop_webview_daemon_connected', { endpoint }).catch(error => {
          originalConsole.warn('Could not record WebView daemon connection:', error);
        });
      }

      state.daemonUrl = candidate;
      window.listenTaskReminders?.(candidate);
      state.healthOk = ['ok', 'idle'].includes(health?.status);
      state.provider = health?.provider || 'auto';
      state.healthBackends = Array.isArray(health?.backends) ? health.backends : [];
      try { localStorage.setItem('mlxPilotDaemonUrl', candidate); } catch { /* Session only. */ }
      updateSidebarDaemonUrl();
      updateStatusBadge(state.healthOk, health?.status);
      pushConsoleEntry('info', 'daemon', appText`Connected to ${candidate}`);
      return health;
    }

    state.daemonUrl = candidates[0] || DEFAULT_DAEMON_URL;
    state.healthOk = false;
    state.provider = '';
    state.healthBackends = [];
    updateSidebarDaemonUrl(appText`Daemon ${state.daemonUrl.replace(/^https?:\/\//, '')} unavailable`);
    updateStatusBadge(false, 'offline');
    pushConsoleEntry('warn', 'daemon', appText`No daemon responded. Tried: ${candidates.join(', ')}`);
    return null;
  }

  async function bootSequence() {
    const health = await resolveDaemonConnection();
    if (!health) {
      const history = document.getElementById('chat-history');
      if (!state.agentSessions.length) {
        const note = document.createElement('p');
        note.className = 'history-note';
        note.textContent = appText('Sessions unavailable while offline.');
        history.replaceChildren(note);
      }
      renderStartupStatus({
        phase: 'offline',
        step: 'failed',
        message: appText('Local daemon unavailable'),
        app_ready: true,
        degraded: true,
        providers: [],
        error: appText('No daemon endpoint responded.'),
      });
      revealApp();
      return;
    }

    await waitForRuntimeStartup();
    monitorRuntimePreparation();
    revealApp();

    await Promise.allSettled([
      loadDaemonConfig(),
      loadAgentConfig(),
      loadSessions(),
    ]);

    void Promise.allSettled([
      loadModels({ force: true }),
      loadPlugins(),
      loadSkills(),
      loadTools(),
      loadChannels(),
      loadAudit(),
      loadEnvironment(),
      loadConsoleSnapshot(),
    ]);
  }

  async function startApp() {
    syncShellLayout(document.querySelector('.tab.active')?.dataset.panel || 'chat');
    hydrateModelShell();
    await bootSequence();
  }

  void startApp();

  function updateStatusBadge(online, phase = online ? 'ready' : 'offline') {
    appEl.dataset.runtime = phase;
    const degraded = phase === 'degraded';
    const starting = phase === 'starting'
      || ['checking', 'downloading', 'installing', 'updating', 'validating'].includes(phase);
    const label = online ? 'Online' : degraded ? appText('Degraded') : starting ? appText('Starting') : phase === 'failed' ? appText('No runtime') : 'Offline';
    const badge = document.getElementById('status-badge');
    if (badge) {
      badge.innerHTML = `<span class="badge-dot ${online ? 'online' : 'offline'}"></span><span>${label}</span>`;
      badge.style.background = online ? 'var(--green-soft)' : degraded || starting ? 'var(--amber-soft)' : 'var(--rose-soft)';
      badge.style.color = online ? 'var(--green)' : degraded || starting ? 'var(--amber)' : 'var(--rose)';
    }

    const runtimeBadge = document.getElementById('agent-daemon-status');
    if (runtimeBadge) {
      runtimeBadge.textContent = label;
      runtimeBadge.classList.toggle('status-online', online);
      runtimeBadge.classList.toggle('status-offline', !online);
    }

    updateSidebarConnectionStatus(phase !== 'offline');
    updateAgentWorkspaceSummary();
  }


  function setText(id, value) {
    const el = document.getElementById(id);
    if (el) el.textContent = value;
  }

  function currentModelLabel() {
    const selectedId = activeModelId();
    const selected = state.models.find(m => m.id === selectedId);
    const label = selected?.name || humanizeModelLabel(selectedId);
    return label.replace(/^mlx-community\//, '') || appText('No model selected');
  }

  function currentAgentModelLabel() {
    const selectedId = activeAgentModelId();
    const selected = state.models.find((model) => model.id === selectedId);
    if (selected) return selected.name || selected.id;
    return humanizeModelLabel(selectedId || state.agentConfig?.model_id || state.currentModel || '') || appText('No model selected');
  }

  function currentProviderLabel() {
    const selected = selectedAgentProviderOption();
    if (selected?.kind === 'local') return 'MLX-Pilot';
    if (selected?.label) return selected.label;
    return providerDisplayName(state.agentConfig?.provider || state.provider || 'auto');
  }

  function enabledSkillsCount() {
    return state.skills.filter(skill => skill.active || skill.enabled).length;
  }

  function enabledToolsCount() {
    return state.tools.filter(tool => tool.enabled !== false).length;
  }

  function enabledPluginsCount() {
    return state.plugins.filter(plugin => plugin.enabled).length;
  }

  let renderedAgentSession = null;
  let agentHistoryRequest = 0;
  let agentHistoryHasAttachments = false;
  let agentHistoryLoad = Promise.resolve();

  function renderAgentChatEmptyState() {
    const box = document.getElementById('agent-chat-messages');
    const template = document.getElementById('agent-empty-template');
    if (!box || !template) return;
    renderedAgentSession = state.currentSessionId;
    changeComposerSession('agent', state.currentSessionId);
    agentHistoryHasAttachments = false;
    agentHistoryLoad = Promise.resolve();
    agentHistoryRequest++;
    box.replaceChildren(template.content.cloneNode(true));
  }

  function loadAgentConversation(sessionId) {
    agentHistoryLoad = readAgentConversation(sessionId);
    return agentHistoryLoad;
  }

  async function readAgentConversation(sessionId) {
    const box = document.getElementById('agent-chat-messages');
    if (!box || !sessionId) return;
    const request = ++agentHistoryRequest;
    renderedAgentSession = sessionId;
    changeComposerSession('agent', sessionId);
    agentHistoryHasAttachments = false;
    const note = document.createElement('p');
    note.className = 'agent-thread-note';
    note.textContent = appText('Loading conversation…');
    box.replaceChildren(note);
    try {
      const messages = await api(`/agent/sessions/${encodeURIComponent(sessionId)}`);
      if (request !== agentHistoryRequest || state.currentSessionId !== sessionId) return;
      const visible = (Array.isArray(messages) ? messages : []).filter(message =>
        ['user', 'assistant'].includes(message.role)
          && (String(message.content || '').trim() || attachmentMetadata(message).attachments.length)
      );
      for (const message of visible) {
        const { attachments, scope } = attachmentMetadata(message);
        if (attachments.length) {
          agentHistoryHasAttachments = true;
          composers.agent.draft.scope ||= scope;
        }
      }
      if (!visible.length) { renderAgentChatEmptyState(); return; }
      box.replaceChildren();
      for (const message of visible) {
        const assistant = message.role === 'assistant';
        const element = addMessage(message.role, assistant ? '' : message.content, box, message);
        if (assistant) {
          renderAssistantOutput(element, {
            rawAnswer: message.content, streamedThinking: message.metadata_json?.reasoning || '', finalize: true,
          });
          addMetrics(element, message.metadata_json?.chat_metrics || {});
          if (message.metadata_json?.chat_interrupted) markInterruptedAnswer(element);
        }
      }
      box.scrollTop = box.scrollHeight;
    } catch (error) {
      if (request !== agentHistoryRequest) return;
      renderedAgentSession = null;
      note.textContent = appText('Could not load conversation: ') + error.message;
    }
  }

  function ensureAgentChatReady() {
    const box = document.getElementById('agent-chat-messages');
    if (!box) return null;
    if (box.querySelector('.agent-chat-empty, .agent-thread-note')) box.replaceChildren();
    return box;
  }

  function resizeTextArea(el, maxHeight = 160) {
    if (!el) return;
    el.style.height = 'auto';
    el.style.height = Math.min(el.scrollHeight, maxHeight) + 'px';
  }

  function updateAgentWorkspaceSummary() {
    const currentSession = state.agentSessions.find(session => session.id === state.currentSessionId) || null;
    const execMode = state.agentConfig?.execution_mode;
    const approvalMode = state.agentConfig?.approval_mode;
    const modelLabel = currentAgentModelLabel();
    const providerLabel = currentProviderLabel();

    setText('agent-session-count', String(state.agentSessions.filter(s => s.origin_kind !== 'chat').length));
    setText('agent-provider-pill', providerLabel);
    setText('agent-model-pill', humanizeModelLabel(modelLabel).replace(/^mlx-community\//, '') || appText('Select a model'));
    setText('agent-current-session', currentSession?.name?.trim() || appText('New conversation'));
    setText('agent-current-model', modelLabel);
    setText('agent-current-provider', `Provider ${providerLabel}`);
    setText('agent-current-execution', execMode ? `Exec ${execMode}` : '');
    setText('agent-current-approval', approvalMode ? `Approval ${approvalMode}` : '');
    const executionLabel = policyLabel('exec', execMode) || appText('Permissions');
    const approvalLabel = policyLabel('approval', approvalMode) || appText('unavailable');
    setText('agent-composer-policy', executionLabel);
    const policyControl = document.getElementById('agent-policy-control');
    if (policyControl) {
      const policyDescription = appText`${executionLabel}. Approval: ${approvalLabel}. Configure permissions`;
      policyControl.title = policyDescription;
      policyControl.setAttribute('aria-label', policyDescription);
    }
    const selectedRuntime = updateSelectedRuntimeStatus();
    const modelControl = document.getElementById('agent-model-control');
    if (modelControl) {
      modelControl.title = [appText`Select a model · ${providerLabel}`, selectedRuntime].filter(Boolean).join(' · ');
      modelControl.setAttribute('aria-label', appText`Select a model: ${modelLabel}`);
    }
    setText('agent-channel-count', String(state.channels.length));
    setText('agent-plugin-count', String(enabledPluginsCount()));
    setText('agent-skill-count', String(enabledSkillsCount()));
    setText('agent-tool-count', String(enabledToolsCount()));
    setText('agent-audit-count', String(state.auditEntries.length));

    const exportBtn = document.getElementById('btn-export-session');
    if (exportBtn) exportBtn.disabled = !state.currentSessionId;
    renderReasoningPicker();
  }

  // -- Daemon Config (/config) --------------------------------
  const omlxEnabled = document.getElementById('set-omlx-enabled');
  const omlxUrl = document.getElementById('set-omlx-url');
  const omlxTest = document.getElementById('test-omlx');

  function omlxChanged() {
    return omlxEnabled.checked !== state.daemonConfig?.omlx_enabled
      || (omlxEnabled.checked && omlxUrl.value.trim() !== state.daemonConfig.omlx_base_url);
  }

  function updateOmlxControls() {
    const changed = omlxChanged();
    omlxUrl.disabled = !omlxEnabled.checked;
    omlxTest.disabled = !omlxEnabled.checked || changed;
    setText('omlx-status', changed ? appText('Apply all settings to save the oMLX connection.') : '');
  }

  function populateOmlx(config) {
    if (typeof config.omlx_enabled !== 'boolean') return;
    omlxEnabled.disabled = false;
    omlxEnabled.checked = config.omlx_enabled;
    omlxUrl.value = config.omlx_base_url;
    updateOmlxControls();
    document.querySelectorAll('#agent-provider-profile-list [data-profile-id]').forEach(syncProviderProfileRow);
  }

  omlxEnabled.addEventListener('change', updateOmlxControls);
  omlxUrl.addEventListener('input', updateOmlxControls);
  omlxTest.addEventListener('click', async () => {
    const config = state.daemonConfig;
    if (!config?.omlx_enabled || omlxChanged()) return;
    omlxTest.disabled = true;
    setText('omlx-status', appText('Checking oMLX…'));
    try {
      const result = await api('/runtime/omlx');
      if (state.daemonConfig !== config || omlxChanged()) return;
      if (!result?.enabled || !Array.isArray(result.models)) throw new Error();
      setText('omlx-status', result.models.length
        ? appText('Connected to oMLX. Available models') + ' · ' + result.models.length
        : appText('Connected to oMLX. No chat models are available.'));
      refreshModelsInBackground();
    } catch {
      if (state.daemonConfig === config && !omlxChanged()) {
        setText('omlx-status', appText('Could not connect. Check oMLX, the local address and OMLX_API_KEY.'));
      }
    } finally {
      omlxTest.disabled = !omlxEnabled.checked || omlxChanged();
    }
  });

  async function loadDaemonConfig() {
    try {
      const config = await api('/config');
      state.daemonConfig = config;
      populateSettings(config);
    } catch (e) {
      console.error('Config load failed:', e);
    }
  }

  function populateSettings(c) {
    if (!c) return;
    const set = (id, val) => { const el = document.getElementById(id); if (el && val != null) el.value = val; };
    const setCheck = (id, val) => { const el = document.getElementById(id); if (el) el.checked = !!val; };

    set('set-mlx-cmd', c.mlx_command);
    set('set-mlx-prefix', c.mlx_prefix_args);
    set('set-mlx-timeout', c.mlx_timeout_secs);
    populateOmlx(c);
    set('set-llamacpp-binary', c.llamacpp_server_binary);
    set('set-llamacpp-url', c.llamacpp_base_url);
    set('set-llamacpp-ctx', c.llamacpp_context_size);
    setCheck('set-llamacpp-autostart', c.llamacpp_auto_start);
    setCheck('set-llamacpp-autoinstall', c.llamacpp_auto_install);

    const threshold = c.mlx_airllm_threshold_percent ?? 70;
    set('set-airllm-threshold', threshold);
    const tv = document.getElementById('set-airllm-threshold-val');
    if (tv) tv.textContent = threshold + '%';
    set('set-airllm-python', c.mlx_airllm_python_command);
    set('set-airllm-runner', c.mlx_airllm_runner);
  }

  async function saveDaemonConfig() {
    try {
      // Gather from settings inputs
      const c = {};
      const updateOmlx = !omlxEnabled.disabled && omlxChanged();
      if (updateOmlx) {
        c.omlx_enabled = omlxEnabled.checked;
        if (c.omlx_enabled) {
          const url = omlxUrl.value.trim();
          const port = /^http:\/\/(?:127\.0\.0\.1|localhost|\[::1\]):(\d+)\/v1\/?$/.exec(url)?.[1];
          if (!(Number(port) >= 1 && Number(port) <= 65535)) {
            setText('omlx-status', appText('Use a local HTTP address with a port from 1 to 65535 and the /v1 path.'));
            omlxUrl.focus();
            return false;
          }
          c.omlx_base_url = url;
        }
      }
      const get = (id) => { const el = document.getElementById(id); return el ? el.value : undefined; };
      const getNum = (id) => { const v = get(id); return v != null && v !== '' ? Number(v) : undefined; };
      const getCheck = (id) => { const el = document.getElementById(id); return el ? el.checked : undefined; };
      if (get('set-mlx-cmd')) c.mlx_command = get('set-mlx-cmd');
      if (get('set-mlx-prefix')) c.mlx_prefix_args = get('set-mlx-prefix');
      if (getNum('set-mlx-timeout')) c.mlx_timeout_secs = getNum('set-mlx-timeout');
      if (get('set-llamacpp-binary')) c.llamacpp_server_binary = get('set-llamacpp-binary');
      if (get('set-llamacpp-url')) c.llamacpp_base_url = get('set-llamacpp-url');
      if (getNum('set-llamacpp-ctx')) c.llamacpp_context_size = getNum('set-llamacpp-ctx');
      c.llamacpp_auto_start = getCheck('set-llamacpp-autostart');
      c.llamacpp_auto_install = getCheck('set-llamacpp-autoinstall');
      if (getNum('set-airllm-threshold')) c.mlx_airllm_threshold_percent = getNum('set-airllm-threshold');
      if (get('set-airllm-python')) c.mlx_airllm_python_command = get('set-airllm-python');
      if (get('set-airllm-runner')) c.mlx_airllm_runner = get('set-airllm-runner');

      // Agent choices are saved separately, but /config replaces the whole settings file.
      if (updateOmlx) await agentConfigWrite;
      const current = updateOmlx ? await api('/config') : state.daemonConfig;
      const payload = { ...current, ...c };
      const saved = await api('/config', { method: 'POST', body: JSON.stringify(payload) });
      state.daemonConfig = { ...payload, ...saved };
      if (updateOmlx) {
        populateOmlx(state.daemonConfig);
        await state.modelsPromise?.catch(() => {});
        invalidateModels();
        refreshModelsInBackground();
      }
      return true;
    } catch (e) {
      console.error('Save config failed:', e);
      return false;
    }
  }

  // -- Agent Config (/agent/config) ---------------------------
  let agentConfigWrite = Promise.resolve();
  let agentConfigVersion = 0;

  function updateAgentConfig(fields) {
    const version = ++agentConfigVersion;
    agentConfigWrite = agentConfigWrite.catch(() => {}).then(async () => {
      const current = await api('/agent/config');
      const payload = { ...current, ...fields };
      const saved = await api('/agent/config', { method: 'POST', body: JSON.stringify(payload) });
      state.agentConfig = saved || payload;
    }).finally(() => {
      if (version === agentConfigVersion) {
        agentConfigWrite = Promise.resolve();
        populateAgentPolicy(state.agentConfig);
        updateAgentWorkspaceSummary();
      }
    });
    return agentConfigWrite;
  }

  async function loadAgentConfig() {
    try {
      const version = agentConfigVersion;
      await agentConfigWrite.catch(() => {});
      const config = await api('/agent/config');
      if (version !== agentConfigVersion) return;
      state.agentConfig = config;
      const configuredModel = resolveModelId(config?.model_id, config?.provider);
      if (configuredModel) {
        ensureVisibleModel(configuredModel, config.provider);
        if (!state.currentModel && isLocalProvider(config?.provider)) state.currentModel = configuredModel;
      }
      populateAgentPolicy(config);
      renderAgentProviderSelector();
      renderAgentProviderProfiles();
      hydrateModelShell();
      if (configuredModel) {
        const configuredEntry = state.models.find(model => model.id === configuredModel);
        if (configuredEntry && isLocalProvider(config?.provider) && !isToolReadyModel(configuredEntry)) {
          ensureAgentCompatibleModel();
        }
      }
      updateAgentWorkspaceSummary();
    } catch (e) {
      console.error('Agent config load failed:', e);
    }
  }

  function policyRadioValue(group, raw) {
    const value = String(raw ?? '').trim().toLowerCase();
    if (group === 'exec') {
      if (['read_only', 'readonly', 'read-only'].includes(value)) return 'read-only';
      if (['dry_run', 'dryrun', 'dry-run'].includes(value)) return 'dry-run';
    }
    return group === 'approval' && value === 'risk-based' ? 'risk_based' : value;
  }

  function policyLabel(group, raw) {
    const value = policyRadioValue(group, raw);
    const radio = Array.from(document.getElementsByName(group)).find(input => input.value === value);
    return radio?.closest('label')?.textContent.trim() || raw;
  }

  function populateAgentPolicy(config) {
    for (const [group, key] of [['exec', 'execution_mode'], ['approval', 'approval_mode']]) {
      const raw = config?.[key];
      const value = policyRadioValue(group, raw);
      let found = false;
      for (const radio of document.getElementsByName(group)) {
        radio.checked = radio.value === value;
        radio.disabled = !config;
        radio.closest('.radio-card')?.classList.toggle('selected', radio.checked);
        if (radio.checked) found = true;
      }
      const unknown = document.getElementById(`agent-${group}-unknown`);
      unknown.hidden = !raw || found;
      unknown.textContent = unknown.hidden ? '' : appText`Configured value: ${raw}`;
    }
  }

  async function saveAgentProviderSelection(choiceValue) {
    const option = (state.agentProviderOptions || []).find((entry) => entry.value === choiceValue);
    if (!option || !state.agentConfig) return false;

    try {
      const payload = {};
      if (option.kind === 'local') {
        let localModelId = resolveModelId(
          state.currentModel || state.agentConfig.model_id || option.modelId || recommendedAgentModelId(),
          state.agentConfig.provider,
        );
        let localModel = state.models.find((model) => model.id === localModelId);
        if (
          !localModel
          || !isLocalProvider(localModel.provider || inferModelProvider(localModel.id, ''))
        ) {
          localModelId = recommendedAgentModelId()
            || option.modelId
            || state.models.find((model) =>
              isLocalProvider(model.provider || inferModelProvider(model.id, ''))
            )?.id
            || '';
          localModel = state.models.find((model) => model.id === localModelId);
        }
        if (!localModelId) return false;

        const provider = inferModelProvider(
          localModelId,
          localModel?.provider || payload.provider || state.agentConfig?.provider || 'llamacpp',
        );
        payload.provider = provider;
        payload.model_id = agentConfigModelId(localModelId, provider);
        payload.provider_profile_id = option.profileId || '';
        state.currentModel = localModelId;
      } else {
        payload.provider = option.provider;
        payload.model_id = agentConfigModelId(
          option.modelId || defaultCloudModelForProvider(option.provider),
          option.provider,
        );
        payload.provider_profile_id = option.profileId || '';
        ensureVisibleModel(payload.model_id, payload.provider);
      }

      await updateAgentConfig(payload);
      renderAgentProviderSelector();
      renderAgentProviderProfiles();
      hydrateModelShell();
      updateAgentWorkspaceSummary();
      return true;
    } catch (error) {
      console.error('Agent provider save failed:', error);
      return false;
    }
  }

  async function activateAgentProviderProfile(profileId) {
    const profile = (state.agentConfig?.provider_profiles || []).find((entry) => String(entry.id || '') === String(profileId || ''));
    if (!profile || !state.agentConfig) return false;
    if (!isLocalProvider(profile.provider) && !profileHasConfiguredSecret(profile)) {
      alert(appText('Configure this provider\'s secret before activating the profile in the Agent.'));
      return false;
    }

    try {
      const payload = {
        provider: profile.provider,
        provider_profile_id: profile.id,
        model_id: agentConfigModelId(profile.model_id, profile.provider),
      };
      if (String(profile.base_url || '').trim()) payload.base_url = profile.base_url;
      if (profile.api_key_ref) payload.api_key_ref = profile.api_key_ref;
      if (profile.runtime_variant) payload.runtime_variant = profile.runtime_variant;

      if (isLocalProvider(profile.provider)) {
        const resolvedLocalModel = resolveModelId(profile.model_id, profile.provider);
        if (resolvedLocalModel) {
          state.currentModel = resolvedLocalModel;
          ensureVisibleModel(resolvedLocalModel, profile.provider);
        }
      } else {
        ensureVisibleModel(profile.model_id, profile.provider);
      }

      await updateAgentConfig(payload);
      renderAgentProviderSelector();
      renderAgentProviderProfiles();
      hydrateModelShell();
      updateAgentWorkspaceSummary();
      return true;
    } catch (error) {
      console.error('Provider profile activation failed:', error);
      return false;
    }
  }

  async function saveAgentProviderProfiles() {
    if (!state.agentConfig) return false;

    try {
      const profiles = readAgentProviderProfilesFromDom();
      const payload = { provider_profiles: profiles };
      const activeProfileStillExists = profiles.some((profile) => profile.id === state.agentConfig.provider_profile_id);
      if (!activeProfileStillExists) {
        payload.provider_profile_id = '';
      }

      await updateAgentConfig(payload);
      renderAgentProviderSelector();
      renderAgentProviderProfiles();
      hydrateModelShell();
      updateAgentWorkspaceSummary();

      const btn = document.getElementById('agent-save-provider-profiles');
      if (btn) {
        btn.textContent = appText('Profiles saved!');
        setTimeout(() => {
          btn.textContent = appText('Save profiles');
        }, 1800);
      }
      return true;
    } catch (error) {
      alert(error instanceof Error ? error.message : String(error));
      return false;
    }
  }

  // Save agent policy when radio buttons change
  document.querySelectorAll('input[name="exec"], input[name="approval"]').forEach(r => {
    r.addEventListener('change', async () => {
      if (!r.checked || !state.agentConfig) return;
      const key = r.name === 'exec' ? 'execution_mode' : 'approval_mode';
      try {
        await updateAgentConfig({ [key]: r.value });
      } catch (error) {
        alert(appText('Could not save the policy: ') + error.message);
      }
    });
  });

  document.getElementById('agent-provider-select')?.addEventListener('change', async (event) => {
    const nextValue = event.target?.value;
    if (!nextValue) return;
    const ok = await saveAgentProviderSelection(nextValue);
    if (!ok) {
      renderAgentProviderSelector();
    }
  });

  document.getElementById('agent-add-provider-profile')?.addEventListener('click', () => {
    const list = document.getElementById('agent-provider-profile-list');
    if (!list) return;
    const isEmpty = list.querySelector('.agent-empty-copy');
    if (isEmpty) list.innerHTML = '';

    const profiles = Array.isArray(state.agentConfig?.provider_profiles)
      ? state.agentConfig.provider_profiles
      : [];
    const draft = createProviderProfileDraft({
      id: `openai-${profiles.length + 1}`,
      provider: 'openai',
      model_id: defaultCloudModelForProvider('openai'),
      description: '',
      api_key_ref: 'OPENAI_API_KEY',
    });

    state.agentConfig = {
      ...(state.agentConfig || {}),
      provider_profiles: [...profiles, draft],
    };
    renderAgentProviderProfiles();
  });

  document.getElementById('agent-save-provider-profiles')?.addEventListener('click', () => {
    void saveAgentProviderProfiles();
  });

  // Provider profiles collapse toggle
  document.getElementById('agent-toggle-provider-profiles')?.addEventListener('click', () => {
    const container = document.getElementById('agent-provider-profile-container');
    const btn = document.getElementById('agent-toggle-provider-profiles');
    if (!container || !btn) return;
    const hidden = container.style.display === 'none';
    container.style.display = hidden ? '' : 'none';
    btn.innerHTML = hidden ? appText('&#9660; Collapse') : appText('&#9654; Expand');
  });

  // -- Models -------------------------------------------------
  let strataRuntime = null;
  let strataActionPending = false;
  const phaseLabels = {
    idle: 'On demand', install_required: 'Not installed', cancelled: 'Canceled',
    not_installed: 'Not installed', installing: 'Installing', stopped: 'Stopped',
    starting: 'Starting', ready: 'Ready', busy: 'Busy', stopping: 'Stopping',
    failed: 'Failed', updating: 'Updating', unsupported: 'Unavailable',
    downloading: 'Downloading', checking: 'Checking', validating: 'Checking',
  };

  async function loadEngines() {
    const list = document.getElementById('engine-list');
    const refresh = document.getElementById('refresh-engines');
    if (refresh.disabled) return;
    refresh.disabled = true;
    list.setAttribute('aria-busy', 'true');
    if (!list.childElementCount) list.textContent = appText('Checking inference engines…');
    try {
      const [startup, strata] = await Promise.allSettled([api('/runtime/startup'), api('/runtime/strata')]);
      if (startup.value) {
        renderStartupStatus(startup.value);
        monitorRuntimePreparation();
      }
      const engines = new Map();
      for (const info of startup.value?.providers || []) {
        if (info.provider) engines.set(info.provider, info);
      }
      if (strata.value?.phase) engines.set('strata', strata.value);
      const warnings = [startup, strata].filter(result => result.status === 'rejected');
      list.innerHTML = warnings.map(result => `<p class="library-warning">${esc(result.reason.message)}</p>`).join('');
      if (!engines.size && !warnings.length) list.textContent = appText('No engine information available.');
      for (const [provider, info] of engines) {
        const row = document.createElement('article');
        const ready = info.ready || ['ready', 'busy'].includes(info.phase);
        const phase = phaseLabels[info.phase] || (ready ? 'Ready' : 'Unknown');
        const metrics = [
          info.version || info.external_server_version, info.backend, info.gpu_name,
          info.vram_bytes > 0 ? `${fmtBytes(info.vram_bytes)} VRAM` : '', info.model_id,
        ].filter(Boolean);
        const models = state.models.filter(model => model.is_available && inferModelProvider(model.id, model.provider) === provider);
        row.className = 'engine-row';
        row.dataset.provider = provider;
        row.dataset.ready = String(Boolean(ready));
        row.innerHTML = `
          <div><h3>${esc(startupProviderLabel(provider))}</h3><span>${esc(appText(phase))}</span></div>
          <div>
            ${metrics.length ? `<p class="engine-spec">${esc(metrics.join(' · '))}</p>` : ''}
            <p>${esc(info.error || info.message || '')}</p>
          </div>
          ${models.length ? `<button type="button" class="action-btn">${appText('View models')} · ${models.length}</button>` : ''}`;
        row.querySelector('button')?.addEventListener('click', () => {
          document.getElementById('installed-filter').value = 'available';
          document.getElementById('installed-search').value = startupProviderLabel(provider);
          document.getElementById('tab-installed').click();
          document.getElementById('installed-search').focus();
        });
        if (!ready && info.applicable !== false && ['ollama', 'llamacpp', 'mlx'].includes(provider)) {
          const actions = document.createElement('div');
          const addAction = (action, label) => {
            const button = document.createElement('button');
            button.type = 'button';
            button.className = 'action-btn';
            button.dataset.runtimeAction = action;
            button.textContent = appText(label);
            button.addEventListener('click', () => requestRuntime(button, info, action));
            actions.appendChild(button);
          };
          if (providerPending(info)) {
            if (startup.value.can_cancel) addAction('cancel', 'Cancel');
          } else {
            addAction('retry', provider === 'ollama' ? 'Connect Ollama' : info.phase === 'idle' ? 'Start' : 'Retry');
            if (info.phase === 'install_required') addAction('install', 'Install Ollama');
          }
          const modelsButton = row.querySelector('button');
          if (modelsButton) actions.appendChild(modelsButton);
          row.appendChild(actions);
        }
        list.appendChild(row);
      }
    } finally {
      refresh.disabled = false;
      list.removeAttribute('aria-busy');
    }
  }

  document.getElementById('refresh-engines').addEventListener('click', loadEngines);
  document.getElementById('manage-strata').addEventListener('click', () => {
    switchTab('settings');
    document.getElementById('strata-context-size').focus();
  });

  function renderStrataRuntime(message = '') {
    const phase = strataRuntime?.phase;
    document.getElementById('strata-runtime-card').dataset.phase = phase || 'unknown';
    const phaseLabel = phase ? appText(phaseLabels[phase] || phase) : '';
    const status = document.getElementById('strata-runtime-status');
    status.textContent = message || [phaseLabel, strataRuntime?.version, strataRuntime?.model_id, strataRuntime?.message]
      .filter(Boolean).join(' · ');

    const running = phase === 'ready' || phase === 'busy';
    const changing = ['installing', 'starting', 'stopping', 'updating'].includes(phase);
    const unavailable = !phase || phase === 'unsupported' || changing;
    const actions = document.getElementById('strata-runtime-actions');
    actions.querySelector('[data-strata-action="install"]').disabled = strataActionPending || unavailable || running;
    actions.querySelector('[data-strata-action="start"]').disabled = strataActionPending || unavailable || phase === 'not_installed' || running || !activeModelId();
    actions.querySelector('[data-strata-action="stop"]').disabled = strataActionPending || !(running || phase === 'starting');
    actions.querySelector('[data-strata-action="refresh"]').disabled = strataActionPending;
  }

  async function loadStrataMetrics(runtime) {
    const panel = document.getElementById('strata-telemetry');
    const list = document.getElementById('strata-metrics');
    panel.hidden = true;
    if (!['ready', 'busy'].includes(runtime?.phase)) return;
    const snapshot = await api('/runtime/strata/metrics').catch(() => null);
    if (strataRuntime !== runtime || strataActionPending) return;

    list.replaceChildren();
    const valid = value => Number.isFinite(value) && value >= 0;
    const append = (label, value) => {
      const row = document.createElement('li');
      row.textContent = label;
      if (value) {
        const metric = document.createElement('strong');
        metric.textContent = value;
        row.append(' · ', metric);
      }
      list.appendChild(row);
    };
    const number = (label, value, format) => {
      if (valid(value)) append(label, format(value));
    };
    const memory = (label, used, total) => {
      if (valid(used) || valid(total)) {
        append(label, `${valid(used) ? fmtBytes(used) : '—'} / ${valid(total) ? fmtBytes(total) : '—'}`);
      }
    };
    const localNumber = value => value.toLocaleString(document.documentElement.lang, { maximumFractionDigits: 3 });

    if (snapshot?.schema_version === 1) {
      const rate = value => `${localNumber(value)} tok/s`;
      number(appText('Answer speed'), snapshot.rates?.answer_tok_s, rate);
      number(appText('Prefill speed'), snapshot.rates?.prefill_tok_s, rate);
      number(appText('Context limit'), snapshot.model?.context, value => `${localNumber(value)} ${appText('tokens')}`);
      number(appText('Active requests'), snapshot.work?.active, localNumber);
      number(appText('Queued requests'), snapshot.work?.queued, localNumber);
      if (Array.isArray(snapshot.recent)) {
        number(appText('First engine token (last request)'), snapshot.recent[0]?.first_engine_token_s, value => `${localNumber(value)} s`);
      }
      memory('RAM', snapshot.ram?.used, snapshot.ram?.total);
      if (Array.isArray(snapshot.devices)) {
        for (const device of snapshot.devices.slice(0, 16)) {
          const name = typeof device?.name === 'string' && device.name ? device.name : 'GPU';
          memory(`${name} VRAM`, device?.mem_used, device?.mem_total);
          number(`${name} ${appText('utilization')}`, device?.util, value => `${localNumber(value)}%`);
        }
      }
    }
    if (!list.childElementCount) append(appText('Strata telemetry is unavailable.'));
    panel.hidden = false;
  }

  async function loadStrataRuntime() {
    try {
      const runtime = await api('/runtime/strata');
      if (strataActionPending) return;
      strataRuntime = runtime;
      renderStrataRuntime();
      void loadStrataMetrics(runtime);
    } catch (error) {
      if (!strataActionPending) renderStrataRuntime(error.message);
    }
  }

  async function runStrataAction(action, modelId) {
    if (strataActionPending) throw new Error(appText('A Strata operation is already in progress.'));
    strataActionPending = true;
    renderStrataRuntime(appText('Strata operation in progress…'));
    document.getElementById('strata-telemetry').hidden = true;
    let errorMessage = '';
    try {
      const start = { model_id: modelId };
      if (action === 'start') {
        const context = document.getElementById('strata-context-size');
        if (!context.validity.valid) {
          throw new Error(appText('Enter a whole-number context size between 4096 and 131072.'));
        }
        if (context.value !== '') start.context_size = context.valueAsNumber;
      }
      strataRuntime = await api(`/runtime/strata/${action}`, {
        method: 'POST',
        body: action === 'start' ? JSON.stringify(start) : undefined,
        timeoutMs: 900000,
      });
      invalidateModels();
      if (state.activePanel !== 'discover') refreshModelsInBackground();
      return strataRuntime;
    } catch (error) {
      errorMessage = error.message;
      throw error;
    } finally {
      strataActionPending = false;
      renderStrataRuntime(errorMessage);
      if (state.activePanel === 'settings') void loadStrataMetrics(strataRuntime);
    }
  }

  document.getElementById('strata-runtime-actions')?.addEventListener('click', (event) => {
    const action = event.target.closest('button[data-strata-action]')?.dataset.strataAction;
    if (action === 'refresh') void loadStrataRuntime();
    else if (action) void runStrataAction(action, activeModelId()).catch(() => {});
  });

  async function loadModels({ force = false } = {}) {
    if (state.modelsLoading) return state.modelsPromise;
    if (!force && state.modelsLoaded && !state.modelsStale) return state.models;

    state.modelsLoading = true;
    state.modelLoadError = '';
    renderInstalledModels();

    state.modelsPromise = (async () => {
      try {
        const models = await api('/models');
        state.models = Array.isArray(models) ? models : [];
        if (state.daemonConfig?.default_agent_config && !readStorage(CURRENT_MODEL_KEY)) {
          const local = state.models.find(model => model.is_available && inferModelProvider(model.id, model.provider) === 'llamacpp');
          if (local) {
            state.currentModel = local.id;
            setText('current-model', currentModelLabel());
          }
        }
        if (state.agentConfig?.model_id) ensureVisibleModel(state.agentConfig.model_id, state.agentConfig.provider);
        if (state.currentModel) {
          state.currentModel = resolveChatModelId(state.currentModel);
          ensureVisibleModel(state.currentModel, inferModelProvider(state.currentModel));
        }
        if (state.agentConfig && (!state.agentConfig.model_id || isAgentPanelActive())) {
          ensureAgentCompatibleModel();
        }
        state.modelsLoaded = true;
        state.modelsStale = false;
        saveModelCache();
        renderModelPicker();
        updateSelectedRuntimeStatus();
        return state.models;
      } catch (e) {
        console.error('Models load failed:', e);
        state.modelLoadError = e.message;
        if (!state.modelsLoaded) {
          state.models = [];
          renderModelPicker();
        }
        throw e;
      } finally {
        state.modelsLoading = false;
        state.modelsPromise = null;
        renderInstalledModels();
      }
    })();

    return state.modelsPromise;
  }

  function invalidateModels() {
    state.modelsStale = true;
  }

  function refreshModelsInBackground() {
    if (state.modelsLoading) return;
    void loadModels({ force: true }).catch(() => {});
  }

  function showInstalledModels() {
    renderInstalledModels();
    if (!state.modelsLoaded || state.modelsStale) refreshModelsInBackground();
  }

  function renderModelPicker() {
    renderReasoningPicker();
    const modelId = isAgentPanelActive() ? activeAgentModelId() : activeModelId();
    setText('current-model', isAgentPanelActive() ? currentAgentModelLabel() : currentModelLabel());
    const menu = document.getElementById('model-menu');
    if (!menu) return;
    menu.innerHTML = '';
    const visibleModels = visibleModelsForCurrentPanel();
    if (visibleModels.length === 0) {
      menu.innerHTML = appText('<div class="model-menu-item" style="pointer-events:none;color:var(--text-tertiary)">No models found</div>');
      return;
    }
    visibleModels.forEach(m => {
      const badge = capabilityBadge(modelCapabilityMode(m));
      const item = document.createElement('button');
      item.type = 'button';
      item.className = 'model-menu-item' + (modelId === m.id ? ' selected' : '');
      item.setAttribute('aria-current', String(modelId === m.id));
      item.dataset.model = m.id;
      item.title = modelCapabilityReason(m);
      item.innerHTML = `
        <span class="model-menu-info">
          <span class="model-menu-name">${esc(m.name || m.id)}</span>
          <span class="model-menu-meta">${esc(m.provider || '')}</span>
        </span>
        <span class="model-capability-badge ${badge.tone}">${badge.label}</span>`;
      item.addEventListener('click', () => {
        selectModel(m.id, { persistAgentConfig: isAgentPanelActive() });
        showModelMenu(false);
        modelTrigger.focus();
      });
      menu.appendChild(item);
    });
    if (!state.currentModel && visibleModels.length > 0) {
      selectModel(visibleModels[0].id);
    }
  }

  function selectModel(id, { persistAgentConfig = false } = {}) {
    const resolvedId = resolveChatModelId(id);
    if (persistAgentConfig) {
      void persistAgentModelSelection(resolvedId || id);
      return;
    }
    state.currentModel = resolvedId || id;
    try {
      localStorage.setItem(CURRENT_MODEL_KEY, state.currentModel);
    } catch {
      /* ignore storage errors */
    }
    setText('current-model', currentModelLabel());
    renderModelPicker();
    updateAgentWorkspaceSummary();
  }

  function renderModelBackends(container, modelId, { selected, choices }) {
    const compatibilityLabels = {
      Compatible: 'Compatible', CompatibleWithWarnings: 'Compatible with warnings',
      RequiresConversion: 'Requires conversion', RequiresAdditionalArtifacts: 'Requires additional files',
      InsufficientMemory: 'Insufficient memory', UnsupportedArchitecture: 'Unsupported architecture',
      UnsupportedQuantization: 'Unsupported quantization', BackendUnavailable: 'Unavailable', Unknown: 'Unknown',
    };
    const compatible = choice => ['Compatible', 'CompatibleWithWarnings'].includes(choice.state);
    const engineChoices = choices.filter(choice => choice.backend !== 'auto');
    const options = engineChoices.map(choice =>
      `<option value="${esc(choice.backend)}"${compatible(choice) ? '' : ' disabled'}>${esc(startupProviderLabel(choice.backend))}</option>`
    ).join('');
    const descriptions = engineChoices.map(choice => {
      const label = appText(compatibilityLabels[choice.state] || 'Unknown');
      const description = [label, choice.reason].filter(Boolean).join(' · ');
      return `<li data-compatibility="${esc(choice.state)}"><strong>${esc(startupProviderLabel(choice.backend))}</strong> <span>${esc(description)}</span></li>`;
    }).join('');
    const strataChoice = engineChoices.find(choice => choice.backend === 'strata');
    container.innerHTML = `
      <ul class="model-backend-choices">${descriptions}</ul>
      <div class="backend-controls">
        <label>${appText('Preferred inference engine')}
          <select class="input"><option value="auto">${appText('Automatic')}</option>${options}</select>
        </label>
        <button type="button" class="action-btn"${strataChoice && compatible(strataChoice) ? '' : ' disabled'}>${appText('Start with Strata')}</button>
      </div>
      <p role="status"></p>`;

    const select = container.querySelector('select');
    const status = container.querySelector('[role="status"]');
    select.value = selected || 'auto';
    const selectedLabel = select.selectedOptions[0]?.textContent;
    container.previousElementSibling.textContent = [appText('Inference engine'), selectedLabel].filter(Boolean).join(' · ');
    select.addEventListener('change', async () => {
      container.dataset.loading = 'true';
      select.disabled = true;
      try {
        const updated = await api('/models/backend', {
          method: 'POST', body: JSON.stringify({ model_id: modelId, backend: select.value }), timeoutMs: 50000,
        });
        renderModelBackends(container, modelId, updated);
        container.querySelector('select').focus();
        container.querySelector('[role="status"]').textContent = appText('Inference engine saved.');
      } catch (error) {
        select.value = selected || 'auto';
        select.disabled = false;
        status.textContent = error.message;
      } finally {
        delete container.dataset.loading;
      }
    });

    const start = container.querySelector('button');
    start.addEventListener('click', async () => {
      start.disabled = true;
      status.textContent = appText('Starting Strata…');
      try {
        const runtime = await runStrataAction('start', modelId);
        status.textContent = runtime?.message || appText('Strata status updated.');
      } catch (error) {
        status.textContent = error.message;
      } finally {
        start.disabled = false;
      }
    });
  }

  async function loadModelBackends(details, modelId) {
    const container = details.querySelector('.model-backend-panel');
    if (!details.open || container.dataset.loading) return;
    container.dataset.loading = 'true';
    container.textContent = appText('Checking inference engines…');
    try {
      const params = new URLSearchParams({ model_id: modelId });
      const report = await api(`/models/backend?${params}`, { timeoutMs: 50000 });
      renderModelBackends(container, modelId, report);
    } catch (error) {
      container.textContent = error.message;
    } finally {
      delete container.dataset.loading;
    }
  }

  function renderInstalledModels() {
    const list = document.getElementById('installed-list');
    const count = document.getElementById('installed-count');
    if (!list) return;
    const loading = state.modelsLoading && !state.modelsLoaded;
    document.getElementById('refresh-installed').disabled = state.modelsLoading;
    const query = document.getElementById('installed-search').value.trim().toLowerCase();
    const filter = document.getElementById('installed-filter').value;
    const supportsTools = m => m.is_available && m.agent_tool_mode === 'tool_ready';
    const matches = state.models.filter(m => {
      if (filter === 'available' && !m.is_available) return false;
      if (filter === 'tools' && !supportsTools(m)) return false;
      // Searching for Llama must not match every Ollama provider prefix.
      const provider = inferModelProvider(m.id, m.provider);
      return provider === query || startupProviderLabel(provider).toLowerCase() === query
        || [m.id, m.name].some(text => humanizeModelLabel(text).toLowerCase().includes(query))
        || (query.includes('::') && m.id.toLowerCase().includes(query));
    });
    const suffix = state.modelsLoading ? appText(' • refreshing...') : '';
    count.textContent = state.modelLoadError ? appText('Could not refresh models.') + ' ' + state.modelLoadError
      : loading ? appText('Loading models...')
      : appText`${matches.length} installed model${matches.length !== 1 ? 's' : ''} • ${matches.filter(supportsTools).length} Tool-ready${suffix}`;

    if (!matches.length) {
      list.replaceChildren();
      if (loading || state.modelLoadError) return;
      const empty = !state.models.length;
      list.innerHTML = `<div class="library-empty"><p>${empty ? appText('No models installed') : appText('No models match these filters.')}</p>
        <button type="button" class="action-btn">${empty ? appText('Browse catalog') : appText('Clear filters')}</button></div>`;
      list.querySelector('button').addEventListener('click', () => {
        if (empty) {
          document.getElementById('tab-catalog').click();
          catalogSearch.focus();
        } else {
          document.getElementById('installed-search').value = '';
          document.getElementById('installed-filter').value = 'all';
          document.getElementById('installed-search').focus();
          renderInstalledModels();
        }
      });
      return;
    }
    const rows = document.createDocumentFragment();
    matches.forEach(m => {
      const badge = capabilityBadge(m.agent_tool_mode);
      const reason = m.agent_tool_mode ? modelCapabilityReason(m) : appText('Tool compatibility has yet to be verified.');
      const item = document.createElement('article');
      item.className = 'installed-item';
      const provider = inferModelProvider(m.id, m.provider);
      const canCheckBackend = provider !== 'omlx' && m.is_available !== false && isLocalProvider(provider);
      const name = humanizeModelLabel(m.name || m.id);
      item.innerHTML = `
        ${modelIcon(name)}
        <div class="installed-info">
          <h3 class="installed-name">${esc(name)}</h3>
          <span class="installed-meta">${esc(startupProviderLabel(provider))} · ${appText(m.is_available ? 'Available' : 'Unavailable')}</span>
          <span class="model-capability-badge ${badge.tone}" title="${esc(reason)}">${badge.label}</span>
        </div>
        <div class="installed-actions">
          <button class="action-btn" data-act="chat" data-id="${esc(m.id)}">Chat</button>
          ${provider === 'strata' || provider === 'omlx' ? '' : `<button class="action-btn danger" data-act="del" data-id="${esc(m.id)}">${appText('Remove')}</button>`}
        </div>
        <details class="model-backends">
          <summary>${canCheckBackend ? appText('Inference engine') : appText('Model details')}</summary>
          ${canCheckBackend ? '<div class="model-backend-panel" aria-live="polite"></div>' : ''}
          <p>${esc(reason)}</p><code>${esc(m.id)}</code>
        </details>`;
      rows.appendChild(item);
      const details = item.querySelector('.model-backends');
      if (canCheckBackend) details.addEventListener('toggle', () => void loadModelBackends(details, m.id));
    });
    list.replaceChildren(rows);
    list.querySelectorAll('[data-act="chat"]').forEach(b => b.addEventListener('click', () => { selectModel(b.dataset.id); switchTab('chat'); }));
    list.querySelectorAll('[data-act="del"]').forEach(b => b.addEventListener('click', async () => {
      if (!confirm(appText`Remove model ${b.dataset.id}?`)) return;
      try {
        await api(`/models/${encodeURIComponent(b.dataset.id)}`, { method: 'DELETE' });
        invalidateModels();
        refreshModelsInBackground();
      } catch (e) { alert(appText('Error: ') + e.message); }
    }));
  }

  function isWebSearchEnabled() {
    const toggle = document.getElementById('web-search-toggle');
    if (toggle) return toggle.classList.contains('active');
    return Boolean(state.webSearchEnabled);
  }

  function renderWebSearchContext(searchResponse) {
    const results = Array.isArray(searchResponse?.results) ? searchResponse.results : [];
    if (!results.length) return '';

    const lines = results.slice(0, 5).map((result, index) => {
      const title = String(result.title || '').trim();
      const url = String(result.url || '').trim();
      const description = String(result.description || '').trim();
      return [
        `${index + 1}. ${title || url || appText('Untitled result')}`,
        url ? `URL: ${url}` : '',
        description ? appText`Summary: ${description}` : '',
      ].filter(Boolean).join('\n');
    });

    return [
      appText('Recent web search context. Use these results in your answer and identify information from the web.'),
      appText`Query: ${searchResponse.query || ''}`,
      '',
      lines.join('\n\n'),
    ].join('\n');
  }

  async function requestWebContext(text, signal) {
    const response = await api('/web/brave/search', {
      method: 'POST', signal, timeoutMs: API_SLOW_TIMEOUT_MS,
      body: JSON.stringify({ query: text, max_results: 5 }),
    });
    return { context: renderWebSearchContext(response), count: Array.isArray(response?.results) ? response.results.length : 0 };
  }

  async function buildWebAugmentedMessages(userText, messages, signal, enabled) {
    if (!enabled || !userText.trim() || signal.aborted) return messages;

    try {
      const { context: webContext, count: resultCount } = await requestWebContext(userText, signal);
      if (!webContext) {
        if (state.messages === messages) addSystemMsg(appText('The web search returned no relevant results.'));
        return messages;
      }
      if (state.messages === messages) addSystemMsg(appText`Web search added to the context (${resultCount} result${resultCount === 1 ? '' : 's'}).`);
      return [
        { role: 'system', content: webContext },
        ...messages,
      ];
    } catch (error) {
      if (signal.aborted) throw error;
      if (state.messages === messages) addSystemMsg(appText`Web search could not run: ${error.message}`);
      pushConsoleEntry('warn', 'web', appText`Web search failed: ${error.message}`);
      return messages;
    }
  }

  // -- Catalog ------------------------------------------------
  const ACTIVE_DOWNLOAD_STATUSES = new Set(['queued', 'running', 'cancelling']);

  function downloadPercent(job) {
    if (job.status === 'completed') return 100;
    if (!job.bytes_total && !job.total_files && !job.progress_percent) return null;
    if (!Number.isFinite(job.progress_percent)) return null;
    return Math.floor(Math.max(0, Math.min(100, job.progress_percent)));
  }

  function downloadCaption(job) {
    const percent = downloadPercent(job);
    return downloadStatusLabel(job.status) + (percent === null ? '' : ` ${percent}%`);
  }

  function transferFigures(job) {
    const figures = [];
    if (job.bytes_total > 0) figures.push(appText`${fmtBytes(job.bytes_downloaded || 0)} of ${fmtBytes(job.bytes_total)}`);
    if (job.total_files > 0) figures.push(appText`${job.completed_files || 0} of ${job.total_files} files`);
    if (job.status === 'running' && job.started_at && job.bytes_downloaded > 0) {
      const elapsed = (Date.now() - job.started_at) / 1000;
      if (elapsed >= 1) {
        const speed = job.bytes_downloaded / elapsed;
        figures.push(`${appText('Average')} ${fmtBytes(speed)}/s`);
        const remaining = job.bytes_total - job.bytes_downloaded;
        if (remaining > 0) figures.push(`≈ ${fmtDuration(Math.ceil(remaining / speed))} ${appText('remaining')}`);
      }
    }
    return figures.join(' · ');
  }

  function downloadStatusLabel(status) {
    return {
      queued: appText('Queued'),
      running: appText('Downloading'),
      cancelling: appText('Canceling'),
      completed: appText('Completed'),
      failed: appText('Failed'),
      cancelled: appText('Canceled'),
    }[status] || String(status || appText('Waiting'));
  }

  function activeDownloadForModel(source, modelId) {
    return state.downloads.find(job =>
      job.source === source
      && job.model_id === modelId
      && ACTIVE_DOWNLOAD_STATUSES.has(job.status)
    );
  }

  function upsertDownload(job) {
    if (!job?.id || !job.model_id || !job.status) throw new Error(appText('Invalid download response.'));
    state.downloads = [
      job,
      ...state.downloads.filter(entry => entry.id !== job.id),
    ];
  }

  function scheduleDownloadRefresh() {
    if (state.downloadRefreshTimer) {
      clearTimeout(state.downloadRefreshTimer);
      state.downloadRefreshTimer = null;
    }
    if (!state.downloads.some(job => ACTIVE_DOWNLOAD_STATUSES.has(job.status))) return;
    state.downloadRefreshTimer = setTimeout(() => {
      state.downloadRefreshTimer = null;
      void loadDownloads();
    }, document.hidden || state.activePanel !== 'discover' ? 5000 : 800);
  }

  async function loadDownloads() {
    if (state.downloadsLoading) return;
    state.downloadsLoading = true;
    const previous = state.downloads;
    try {
      const jobs = await api('/catalog/downloads');
      // A newer POST may have started or cancelled a transfer while this GET was in flight.
      if (previous !== state.downloads) return;
      if (!Array.isArray(jobs) || jobs.some(job => !job?.id || !job.model_id || !job.status)) {
        throw new Error(appText('Invalid download response.'));
      }
      state.downloads = jobs;
      const completedNow = state.downloads.some(job =>
        job.status === 'completed' && previous.some(old => old.id === job.id && ACTIVE_DOWNLOAD_STATUSES.has(old.status))
      );
      setText('download-warning', '');
      renderDownloads();
      if (completedNow) {
        invalidateModels();
        refreshModelsInBackground();
      }
    } catch (error) {
      document.getElementById('catalog-download-panel').hidden = false;
      setText('download-warning', appText('Could not refresh downloads.') + ' ' + error.message);
    } finally {
      state.downloadsLoading = false;
      scheduleDownloadRefresh();
    }
  }

  async function cancelDownload(jobId) {
    const current = state.downloads.find(job => job.id === jobId);
    if (!current?.can_cancel) return;
    upsertDownload({ ...current, status: 'cancelling', can_cancel: false });
    renderDownloads();
    try {
      const job = await api(`/catalog/downloads/${encodeURIComponent(jobId)}/cancel`, { method: 'POST' });
      upsertDownload(job);
      setText('download-warning', '');
    } catch (error) {
      upsertDownload(current);
      setText('download-warning', appText('Could not cancel the download: ') + error.message);
    }
    renderDownloads();
    scheduleDownloadRefresh();
  }

  function renderDownloads() {
    const panel = document.getElementById('catalog-download-panel');
    const list = document.getElementById('catalog-download-list');
    const summary = document.getElementById('catalog-download-summary');
    const active = state.downloads.filter(job => ACTIVE_DOWNLOAD_STATUSES.has(job.status));
    const recent = state.downloads.filter(job => !ACTIVE_DOWNLOAD_STATUSES.has(job.status));
    panel.hidden = !state.downloads.length && !document.getElementById('download-warning').textContent;
    const label = active.length ? appText`${active.length} in progress`
      : appText`${recent.length} recent download${recent.length === 1 ? '' : 's'}`;
    if (summary.textContent !== label) summary.textContent = label;

    // Preserve focused controls, expanded details and progress animations across polls.
    const rows = new Map([...list.children].map(row => [row.dataset.job, row]));
    [...active, ...recent.slice(0, 6)].forEach((job, index) => {
      let row = rows.get(job.id);
      rows.delete(job.id);
      if (!row) {
        row = document.createElement('div');
        row.dataset.job = job.id;
        row.innerHTML = `<div class="download-row-header">
            <span class="download-row-name">${esc(job.model_id)}</span>
            <span class="download-status"></span>
          </div>
          <div class="download-progress-track" role="progressbar" aria-label="${esc(job.model_id)}" aria-valuemin="0" aria-valuemax="100">
            <div class="download-progress-fill"></div>
          </div>
          <div class="download-row-meta"><span class="download-figures"></span></div>
          <p class="download-current-file"></p>`;
      }
      if (list.children[index] !== row) list.insertBefore(row, list.children[index] || null);
      row.className = `download-row ${job.status}`;
      const status = row.querySelector('.download-status');
      status.className = `download-status ${job.status}`;
      status.textContent = downloadCaption(job);
      const percent = downloadPercent(job);
      const track = row.querySelector('.download-progress-track');
      if (percent === null) track.removeAttribute('aria-valuenow');
      else track.setAttribute('aria-valuenow', String(percent));
      track.firstElementChild.style.width = percent === null ? '' : `${percent}%`;
      row.querySelector('.download-figures').textContent = transferFigures(job);
      row.querySelector('.download-current-file').textContent = job.error || job.current_file || '';
      const cancel = row.querySelector('button');
      if (job.can_cancel && ACTIVE_DOWNLOAD_STATUSES.has(job.status)) {
        if (!cancel) {
          const button = document.createElement('button');
          button.type = 'button';
          button.dataset.downloadCancel = job.id;
          button.className = 'download-cancel-btn';
          button.textContent = appText('Cancel');
          button.setAttribute('aria-label', `${appText('Cancel')} ${job.model_id}`);
          button.addEventListener('click', () => void cancelDownload(job.id));
          row.querySelector('.download-row-meta').appendChild(button);
        }
      } else cancel?.remove();
    });
    rows.forEach(row => row.remove());
    syncDownloadButtons();
  }

  let catalogRequest = 0;
  let lastQuery = '';
  const submittingDownloads = new Set();

  async function searchCatalog(query) {
    const request = ++catalogRequest;
    const container = document.getElementById('catalog-results');
    const status = document.getElementById('catalog-status');
    lastQuery = query;
    state.catalogModels = [];
    document.getElementById('catalog-empty').hidden = true;
    container.replaceChildren();
    container.setAttribute('aria-busy', 'true');
    status.textContent = appText('Searching Hugging Face…');
    document.getElementById('catalog-sort').disabled = true;
    document.querySelectorAll('[data-family]').forEach(button => {
      button.setAttribute('aria-pressed', String(query.toLowerCase() === button.dataset.family));
    });
    try {
      const models = await api(`/catalog/models?source=huggingface&query=${encodeURIComponent(query)}&limit=20`, { timeoutMs: 50000 });
      if (request !== catalogRequest) return;
      if (!Array.isArray(models) || models.some(m => typeof m?.model_id !== 'string' || !m.model_id)) {
        throw new Error(appText('Invalid catalog response.'));
      }
      state.catalogModels = models;
      renderCatalog();
    } catch (e) {
      if (request !== catalogRequest) return;
      lastQuery = '';
      status.textContent = appText('Could not search Hugging Face.') + ' ' + e.message;
      document.getElementById('catalog-empty').hidden = false;
      document.querySelector('.catalog-retry').hidden = false;
    } finally {
      if (request === catalogRequest) container.removeAttribute('aria-busy');
    }
  }

  async function startDownload(source, modelId) {
    if (activeDownloadForModel(source, modelId) || submittingDownloads.has(modelId)) return;
    submittingDownloads.add(modelId);
    syncDownloadButtons();
    try {
      const job = await api('/catalog/downloads', { method: 'POST', body: JSON.stringify({ source, model_id: modelId }) });
      upsertDownload(job);
      setText('download-warning', '');
      invalidateModels();
      const panel = document.getElementById('catalog-download-panel');
      panel.open = true;
      renderDownloads();
      panel.scrollIntoView?.({ block: 'nearest' });
      scheduleDownloadRefresh();
    } catch (e) {
      document.getElementById('catalog-download-panel').hidden = false;
      document.getElementById('catalog-download-panel').open = true;
      setText('download-warning', appText('Download failed: ') + e.message);
      document.getElementById('download-warning').scrollIntoView?.({ block: 'nearest' });
    } finally {
      submittingDownloads.delete(modelId);
      syncDownloadButtons();
    }
  }

  function syncDownloadButtons() {
    document.querySelectorAll('#catalog-results .download-btn').forEach(button => {
      const { src, mid } = button.dataset;
      const job = activeDownloadForModel(src, mid);
      const pending = submittingDownloads.has(mid);
      const caption = job ? downloadCaption(job) : pending ? appText('Starting') : appText('Download');
      const label = button.querySelector('span');
      if (label.textContent !== caption) label.textContent = caption;
      button.disabled = Boolean(job || pending);
    });
  }

  function renderCatalog() {
    const container = document.getElementById('catalog-results');
    const sort = document.getElementById('catalog-sort');
    const models = [...state.catalogModels].sort((a, b) => sort.value === 'size_bytes'
      ? (a.size_bytes || Infinity) - (b.size_bytes || Infinity)
      : (b[sort.value] || 0) - (a[sort.value] || 0));
    sort.disabled = models.length < 2;
    document.getElementById('catalog-empty').hidden = models.length > 0;
    document.querySelector('.catalog-retry').hidden = true;
    setText('catalog-status', models.length
      ? `${appText('Search results')} · ${models.length} — ${appText('Download includes all files in the repository.')}`
      : appText('No results. Try a different model name or family.'));
    const cards = document.createDocumentFragment();
    models.forEach(m => {
      const card = document.createElement('article');
      card.className = 'model-card';
      const name = m.name || m.model_id;
      const tags = Array.isArray(m.tags) ? m.tags.filter(tag => typeof tag === 'string') : [];
      const size = m.size_bytes > 0 ? fmtBytes(m.size_bytes) : '—';
      const modified = Date.parse(m.last_modified);
      const date = Number.isFinite(modified) ? new Date(modified).toLocaleDateString(document.documentElement.lang) : '';
      card.innerHTML = `
        ${modelIcon(name)}
        <div class="model-card-info">
          <h3>${esc(name)}</h3>
          <span class="model-card-source">${esc([m.author || m.source, m.task].filter(Boolean).join(' · '))}</span>
        </div>
        <button class="download-btn" data-src="huggingface" data-mid="${esc(m.model_id)}">
          <svg aria-hidden="true" viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.7"><path d="M8 2v9M4 8l4 4 4-4M2 14h12"/></svg>
          <span></span>
        </button>
        <dl class="model-card-stats">
          <div><dt>${appText('Repository size')}</dt><dd>${esc(size)}</dd></div>
          <div><dt>${appText('Downloads')}</dt><dd>${esc(fmtNum(m.downloads ?? 0))}</dd></div>
          <div><dt>${appText('Likes')}</dt><dd>${esc(fmtNum(m.likes ?? 0))}</dd></div>
        </dl>
        <details class="catalog-specs">
          <summary>${appText('Model details')}</summary>
          <code>${esc(m.model_id)}</code>
          ${m.summary ? `<p>${esc(m.summary)}</p>` : ''}
          ${date ? `<p>${appText('Updated')} · ${esc(date)}</p>` : ''}
          ${tags.length ? `<div class="model-tags">${tags.map(tag => `<span>${esc(tag)}</span>`).join('')}</div>` : ''}
        </details>`;
      cards.appendChild(card);
    });
    container.replaceChildren(cards);
    syncDownloadButtons();
  }

  document.getElementById('catalog-results').addEventListener('click', event => {
    const button = event.target.closest('.download-btn');
    if (button) void startDownload(button.dataset.src, button.dataset.mid);
  });

  // -- Chat Streaming -----------------------------------------
  let chatSessionId = null;
  let chatHistoryRequest = 0;
  let chatHistoryLoading = false;

  function appendChatMessage(sessionId, message) {
    return api(`/agent/sessions/${encodeURIComponent(sessionId)}/messages`, {
      method: 'POST', body: JSON.stringify(message),
    });
  }

  function setGenerating(active) {
    state.isStreaming = active;
    reasoningEffort.disabled = active;
    state.streamController = active ? new AbortController() : null;
    document.getElementById('send-btn').hidden = active;
    document.getElementById('stop-chat').hidden = !active;
    appEl.toggleAttribute('data-chat-busy', active);
  }

  async function sendChatMessage(text) {
    const draft = composers.chat.draft;
    if ((!text.trim() && !draft.files.length) || state.isStreaming || chatHistoryLoading) return;
    const modelId = activeModelId();
    const options = { temperature: 0.2, airllm_enabled: Boolean(composerAirllm('chat')) };
    const webSearch = isWebSearchEnabled();
    if (reasoningEffort.value) options.reasoning_effort = reasoningEffort.value;
    if (!modelId) { addSystemMsg(appText('Select a model first.')); return; }
    try {
      validateComposerAttachments('chat');
      ensureRuntimeReadyForModel(modelId);
    } catch (error) {
      if (draft.files.length) setAttachmentNotice('chat', error.message, draft);
      else addSystemMsg(error.message);
      return;
    }

    const messages = state.messages;
    const userMessage = { role: 'user', content: text };
    let sessionId = chatSessionId;
    let assistantEl;
    setGenerating(true);
    const signal = state.streamController.signal;
    try {
      const files = await uploadDraftAttachments(draft, signal);
      signal.throwIfAborted();
      if (files.length) Object.assign(userMessage, { attachments: files.map(file => file.id), attachment_scope: draft.scope });
      if (!sessionId) {
        const session = await api('/agent/sessions', { method: 'POST', body: JSON.stringify({ origin_kind: 'chat' }), signal });
        if (!session?.id) throw new Error(appText('Could not create the conversation.'));
        sessionId = session.id;
        if (state.messages === messages) {
          chatSessionId = sessionId;
          changeComposerSession('chat', sessionId, true);
        }
      }
      await appendChatMessage(sessionId, userMessage);
      messages.push(userMessage);
      const sent = new Set(files);
      draft.files = draft.files.filter(item => !sent.has(item));
      setAttachmentNotice('chat', '', draft);

      if (state.messages === messages) {
        addMessage('user', text, undefined, userMessage);
        const input = document.getElementById('chat-input');
        if (input?.value === text) { input.value = ''; input.style.height = 'auto'; }
        document.querySelector('.welcome-message')?.remove();
        assistantEl = addMessage('assistant', '');
        assistantEl.classList.add('generating');
        updateStreamStatus(assistantEl, 'thinking');
      }
      void loadSessions();

      const payload = {
        model_id: modelId,
        messages: await buildWebAugmentedMessages(text, messages, signal, webSearch),
        ...(draft.scope ? { attachment_scope: draft.scope } : {}),
        options,
      };
      signal.throwIfAborted();
      const res = await fetch(state.daemonUrl + '/chat/stream', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
        signal,
      });

      if (!res.ok) throw new Error(`HTTP ${res.status} ${await res.text()}`.trim());
      const { answer, metrics, interrupted } = await readChatStream(res, assistantEl, signal);
      if (answer) {
        const message = { role: 'assistant', content: answer };
        messages.push(message);
        const numericMetrics = Object.fromEntries(Object.entries(metrics).filter(([, value]) => Number.isFinite(value)));
        try {
          await appendChatMessage(sessionId, { ...message, metrics: numericMetrics, interrupted: Boolean(interrupted) });
          if (interrupted) markInterruptedAnswer(assistantEl);
        } finally {
          addMetrics(assistantEl, metrics);
        }
        if (chatSessionId === sessionId && state.messages !== messages) await loadChatSessionIntoView(sessionId);
        void loadSessions();
      } else {
        addMetrics(assistantEl, metrics);
      }
      if (interrupted) throw interrupted;
    } catch (e) {
      if (state.messages === messages) {
        if (e.name === 'AbortError') addSystemMsg(appText('Generation interrupted.'));
        else addSystemMsg(appText`Error: ${e.message}`);
      }
      if (e.name !== 'AbortError') console.error('Chat:', e);
    } finally {
      assistantEl?.classList.remove('generating');
      if (assistantEl?.querySelector('.thinking-indicator')) assistantEl.querySelector('.msg-content').replaceChildren();
      if (!assistantEl?.querySelector('.msg-content')?.textContent && !assistantEl?.querySelector('.thinking-content')) assistantEl?.remove();
      setGenerating(false);
      void refreshRuntimeStatus();
    }
  }

  async function readChatStream(res, assistantEl, signal) {
    let buf = '', streamedThinking = '', rawAnswer = '', metrics = {};
    let interrupted = null;
    let reader;
    let frame = 0;
    let painted = false;
    function paint() {
      frame = 0;
      painted = true;
      if (assistantEl?.isConnected) renderAssistantOutput(assistantEl, { rawAnswer, streamedThinking });
    }
    function schedule() {
      if (frame || !assistantEl?.isConnected) return;
      if (painted && window.requestAnimationFrame) frame = requestAnimationFrame(paint);
      else paint();
    }
    try {
      reader = res.body.getReader();
      const decoder = createStreamDecoder();
      while (true) {
        const { done, value } = await reader.read();
        signal.throwIfAborted();
        if (done) throw new Error(appText('The response stream ended early.'));
        buf += decoder.decode(value, { stream: true });
        const lines = buf.split('\n');
        buf = lines.pop() || '';
        for (const line of lines) {
          if (!line.trim()) continue;
          const evt = JSON.parse(line);
          if (evt.event === 'status') {
            updateStreamStatus(assistantEl, evt.status);
          } else if (evt.event === 'thinking_delta') {
            streamedThinking += evt.delta || '';
            schedule();
          } else if (evt.event === 'answer_delta') {
            rawAnswer += evt.delta || '';
            schedule();
          } else if (evt.event === 'metrics') {
            metrics = { ...metrics, ...evt };
          } else if (evt.event === 'done') {
            if (evt.status && evt.status !== 'completed') throw new Error(evt.message || evt.status);
            metrics = { ...metrics, ...evt };
            const { answer } = renderAssistantOutput(assistantEl, { rawAnswer, streamedThinking, finalize: true });
            return { answer, metrics };
          } else if (evt.event === 'error') {
            throw new Error(evt.message || appText('Unknown error'));
          }
        }
      }
    } catch (error) {
      interrupted = error;
      if (!signal.aborted) void reader?.cancel?.().catch(() => {});
    } finally {
      if (frame) cancelAnimationFrame(frame);
    }
    const { answer } = renderAssistantOutput(assistantEl, { rawAnswer, streamedThinking, finalize: true });
    return { answer, metrics: {}, interrupted };
  }

  function markInterruptedAnswer(el) {
    const time = el?.querySelector('.msg-time');
    if (time) time.textContent += ' · ' + appText('Incomplete response');
  }

  // -- Message DOM helpers ------------------------------------
  function addMessage(role, content, container = document.getElementById('chat-messages'), message = {}) {
    if (!container) return null;
    const div = document.createElement('div');
    div.className = `message ${role}-message`;
    const letter = role === 'user' ? 'U' : container.id === 'agent-chat-messages' ? '›_' : 'AI';
    const cls = role === 'assistant' ? ' assistant' : '';
    const parsedTime = message.timestamp ? new Date(message.timestamp) : null;
    const now = parsedTime && Number.isFinite(parsedTime.getTime()) ? parsedTime : new Date();
    const time = `${String(now.getHours()).padStart(2,'0')}:${String(now.getMinutes()).padStart(2,'0')}`;
    div.innerHTML = `<div class="msg-avatar${cls}">${letter}</div><div class="msg-body"><div class="msg-content markdown-body">${esc(content)}</div><div class="msg-time">${time}</div></div>`;
    const follow = container.scrollHeight - container.clientHeight - container.scrollTop < 72;
    container.appendChild(div);
    if (follow && !chatHistoryLoading) container.scrollTop = container.scrollHeight;
    if (role === 'user') {
      const panel = container.id === 'agent-chat-messages' ? 'agent' : 'chat';
      const attachmentInfo = attachmentMetadata(message);
      if (!String(content || '').trim()) div.querySelector('.msg-content').hidden = true;
      renderMessageAttachments(div, message);
      const action = document.createElement('button');
      action.className = 'message-action';
      action.type = 'button';
      action.textContent = appText('Reuse prompt');
      action.addEventListener('click', async () => {
        const { input, draft } = composers[panel];
        if (input.value) input.setRangeText(content, input.selectionStart, input.selectionEnd, 'end');
        else input.value = content;
        input.dispatchEvent(new Event('input'));
        input.focus();
        if (!attachmentInfo.attachments.length || !attachmentInfo.scope) return;
        try {
          const files = await Promise.all(attachmentInfo.attachments.map(async entry => {
            const id = typeof entry === 'string' ? entry : entry.id;
            const meta = typeof entry === 'string' ? await api(attachmentRoute(id, attachmentInfo.scope)) : entry;
            const blob = await attachmentBlob({ id, scope: attachmentInfo.scope });
            return new File([blob], meta.name, { type: meta.mime || blob.type });
          }));
          if (composers[panel].draft === draft) queueAttachments(panel, files, true);
        } catch (error) {
          setAttachmentNotice(panel, error.message, draft);
        }
      });
      div.querySelector('.msg-time').after(action);
    }
    return div;
  }

  function addSystemMsg(text) {
    const container = document.getElementById('chat-messages');
    if (!container) return;
    const div = document.createElement('div');
    div.className = 'chat-notice';
    div.setAttribute('role', 'status');
    div.textContent = text;
    container.appendChild(div);
    container.scrollTop = container.scrollHeight;
  }

  // Load a previous conversation into the Chat view and render its transcript.
  async function loadChatSessionIntoView(sessionId) {
    const container = document.getElementById('chat-messages');
    if (!container) return;
    const request = ++chatHistoryRequest;
    chatSessionId = sessionId;
    changeComposerSession('chat', sessionId);
    chatHistoryLoading = true;
    state.messages = [];
    container.innerHTML = appText('<div style="text-align:center;padding:24px;font-size:12px;color:var(--text-tertiary)">Loading conversation...</div>');
    try {
      const messages = await api(`/agent/sessions/${encodeURIComponent(sessionId)}`);
      if (request !== chatHistoryRequest) return;
      container.innerHTML = '';
      const visible = (Array.isArray(messages) ? messages : []).filter(m => {
        const role = m && m.role;
        return (role === 'user' || role === 'assistant')
          && (String(m.content || '').trim() || attachmentMetadata(m).attachments.length);
      });
      state.messages = visible.map(message => {
        const { role, content } = message;
        const { scope, attachments } = attachmentMetadata(message);
        if (!attachments.length) return { role, content };
        composers.chat.draft.scope ||= scope;
        return { role, content, attachments, attachment_scope: scope };
      });
      if (!visible.length) {
        addSystemMsg(appText('This conversation contains no visible messages.'));
        return;
      }
      visible.forEach(m => {
        const role = m.role === 'assistant' ? 'assistant' : 'user';
        const el = addMessage(role, role === 'assistant' ? '' : m.content, container, m);
        if (role === 'assistant' && el) {
          updateAnswer(el, m.content);
          addMetrics(el, m.metadata_json?.chat_metrics || {});
          if (m.metadata_json?.chat_interrupted) markInterruptedAnswer(el);
        }
      });
      container.scrollTop = container.scrollHeight;
    } catch (e) {
      if (request !== chatHistoryRequest) return;
      container.innerHTML = '';
      addSystemMsg(appText('Could not load conversation: ') + e.message);
    } finally {
      if (request === chatHistoryRequest) chatHistoryLoading = false;
    }
  }

  const renderedMarkdown = new WeakMap();

  function writeMessageMarkdown(element, text) {
    if (renderedMarkdown.get(element) === text) return;
    element.innerHTML = renderMarkdown(text);
    renderedMarkdown.set(element, text);
  }

  function updateStreamStatus(el, status) {
    const c = el?.querySelector('.msg-content');
    if (!c || !['thinking', 'answering'].includes(status)) return;
    renderedMarkdown.delete(c);
    if (status === 'thinking') c.innerHTML = appText('<div class="thinking-indicator"><span>Generating</span><span class="dots"><span>.</span><span>.</span><span>.</span></span></div>');
    else c.innerHTML = '';
  }

  function updateThinking(el, text) {
    if (!el) return;
    const normalized = String(text || '').trim();
    const body = el.querySelector('.msg-body');
    if (!body) return;
    let toggle = el.querySelector('.msg-thinking-toggle');
    let block = el.querySelector('.msg-thinking');
    if (!normalized) {
      toggle?.remove();
      block?.remove();
      return;
    }
    if (!block) {
      toggle = document.createElement('button');
      toggle.type = 'button';
      toggle.className = 'msg-thinking-toggle';
      toggle.setAttribute('aria-expanded', 'true');
      toggle.innerHTML = appText('<span class="thinking-chevron">&#9662;</span><span class="thinking-label">Thinking</span>');
      block = document.createElement('div');
      block.className = 'msg-thinking';
      block.innerHTML = `<div class="thinking-content markdown-body"></div>`;
      toggle.addEventListener('click', () => {
        const collapsed = toggle.classList.toggle('collapsed');
        toggle.setAttribute('aria-expanded', String(!collapsed));
        block.style.display = collapsed ? 'none' : 'block';
      });
      body.insertBefore(block, body.firstChild);
      body.insertBefore(toggle, block);
    }
    writeMessageMarkdown(block.querySelector('.thinking-content'), normalized);
  }

  function updateAnswer(el, text) {
    const c = el?.querySelector('.msg-content');
    if (c) writeMessageMarkdown(c, text);
  }

  function joinThinkingSections(...sections) {
    return sections
      .map(section => String(section || '').trim())
      .filter(Boolean)
      .join('\n\n')
      .trim();
  }

  function splitThinkingBlocks(text) {
    const source = String(text || '').replace(/\r\n?/g, '\n');
    if (!source) return { thinking: '', answer: '' };

    const thinkingParts = [];
    const answerParts = [];
    const regex = /<think>([\s\S]*?)<\/think>/gi;
    let cursor = 0;
    let match;

    while ((match = regex.exec(source))) {
      answerParts.push(source.slice(cursor, match.index));
      thinkingParts.push(match[1]);
      cursor = regex.lastIndex;
    }

    const tail = source.slice(cursor);
    const lowerTail = tail.toLowerCase();
    const openIndex = lowerTail.indexOf('<think>');
    if (openIndex >= 0) {
      answerParts.push(tail.slice(0, openIndex));
      thinkingParts.push(tail.slice(openIndex + '<think>'.length));
    } else {
      answerParts.push(tail);
    }

    const answer = answerParts.join('').replace(/<\/?think>/gi, '').trim();
    const thinking = thinkingParts.join('\n\n').replace(/<\/?think>/gi, '').trim();
    return { thinking, answer };
  }

  function renderAssistantOutput(el, { rawAnswer = '', streamedThinking = '', finalize = false } = {}) {
    const box = el?.parentElement;
    const follow = box && !chatHistoryLoading && box.scrollHeight - box.clientHeight - box.scrollTop < 72;
    const parsed = splitThinkingBlocks(rawAnswer);
    const combinedThinking = joinThinkingSections(streamedThinking, parsed.thinking);
    if (combinedThinking) updateThinking(el, combinedThinking);
    if (finalize) {
      const label = el?.querySelector('.thinking-label');
      if (label) label.textContent = appText('Reasoning');
      el?.querySelector('.thinking-indicator')?.remove();
    }

    const answerText = parsed.answer;
    const hasThinkMarkup = /<\/?think>/i.test(rawAnswer);
    if (answerText || (finalize && rawAnswer.trim() && !hasThinkMarkup)) {
      updateAnswer(el, answerText || rawAnswer);
    }

    if (follow) box.scrollTop = box.scrollHeight;
    return { thinking: combinedThinking, answer: answerText || (!hasThinkMarkup ? String(rawAnswer || '').trim() : '') };
  }

  function createStreamDecoder() {
    const Decoder = window.TextDecoder || globalThis.TextDecoder;
    if (!Decoder) throw new Error(appText('Streaming unavailable: TextDecoder is missing'));
    return new Decoder();
  }

  function agentActivity(el) {
    const body = el?.querySelector('.msg-body');
    if (!body) return null;
    let activity = body.querySelector('.agent-activity');
    if (!activity) {
      activity = document.createElement('details');
      activity.className = 'agent-activity';
      const summary = document.createElement('summary');
      summary.textContent = appText('Agent activity');
      activity.append(summary);
      body.prepend(activity);
    }
    return activity;
  }

  function updateAgentActivity(el, line) {
    if (!line) return;
    const activity = agentActivity(el);
    if (!activity) return;
    const step = document.createElement('p');
    step.textContent = line;
    activity.append(step);
  }

  function agentApprovalCard(assistantEl, id) {
    return [...(assistantEl?.querySelectorAll('[data-approval-id]') || [])].find(card => card.dataset.approvalId === id);
  }

  function showAgentApproval(assistantEl, approval, signal) {
    const id = approval?.id;
    if (!id || agentApprovalCard(assistantEl, id)) return;
    const activity = agentActivity(assistantEl);
    if (!activity) return;
    const card = document.createElement('section');
    card.className = 'agent-approval';
    card.dataset.approvalId = id;
    card.setAttribute('aria-label', appText('Tool approval required'));
    const heading = document.createElement('strong');
    heading.textContent = appText('Tool approval required') + ' · ' + (approval.tool_name || '');
    const details = document.createElement('p');
    details.textContent = [approval.description, approval.params_summary, approval.risk].filter(Boolean).join(' · ');
    const controls = document.createElement('div');
    controls.className = 'agent-approval-controls';
    const status = document.createElement('span');
    status.setAttribute('role', 'status');
    const buttons = [];
    for (const [decision, label] of [['allow_once', 'Allow once'], ['deny', 'Deny']]) {
      const button = Object.assign(document.createElement('button'), {
        type: 'button', className: 'toggle-chip', textContent: appText(label),
      });
      buttons.push(button);
      controls.append(button);
      button.onclick = async () => {
        buttons.forEach(item => { item.disabled = true; });
        try {
          await api('/agent/approve', { method: 'POST', body: JSON.stringify({ id, decision }), signal });
          if (!card.dataset.resolved) status.textContent = appText('Decision sent');
        } catch (error) {
          if (signal.aborted || card.dataset.resolved) return;
          status.textContent = error.message;
          buttons.forEach(item => { item.disabled = false; });
        }
      };
    }
    signal.addEventListener('abort', () => {
      buttons.forEach(item => { item.disabled = true; });
      status.textContent = appText('Generation interrupted.');
    }, { once: true });
    card.append(heading, details, controls, status);
    activity.append(card);
    activity.open = true;
  }

  async function sendAgentMessageStreaming(payload, assistantEl, signal) {
    let streamedThinking = '';
    let rawAnswer = '';
    let metrics = {};
    let review;
    let reader;
    try {
      const res = await fetch(state.daemonUrl + '/agent/stream', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ ...payload, streaming: true }),
        signal,
      });
      if (!res.ok) {
        if ([404, 405, 501].includes(res.status)) return null;
        throw new Error(`HTTP ${res.status} ${await res.text()}`.trim());
      }

      reader = res.body?.getReader?.();
      if (!reader) throw new Error(appText('The response stream ended early.'));
      const decoder = createStreamDecoder();
      let buffer = '';
      let runId;
      for (;;) {
        const { value, done } = await reader.read();
        signal.throwIfAborted();
        if (done) throw new Error(appText('The response stream ended early.'));
        buffer += decoder.decode(value, { stream: true });
        const lines = buffer.split('\n');
        buffer = lines.pop() || '';
        for (const line of lines) {
          if (!line.trim()) continue;
          const evt = JSON.parse(line);
          if (evt.run_id) {
            runId ||= evt.run_id;
            if (evt.run_id !== runId) continue;
          }
          if (evt.session_id) metrics.session_id = evt.session_id;
          if (evt.event === 'status' && !rawAnswer) {
            updateStreamStatus(assistantEl, evt.status);
          } else if (evt.event === 'thinking_delta') {
            streamedThinking += evt.delta || '';
            renderAssistantOutput(assistantEl, { rawAnswer, streamedThinking });
          } else if (evt.event === 'answer_delta') {
            rawAnswer += evt.delta || '';
            renderAssistantOutput(assistantEl, { rawAnswer, streamedThinking });
          } else if (evt.event === 'answer_reset') {
            rawAnswer = '';
            streamedThinking = '';
            updateThinking(assistantEl, '');
            updateStreamStatus(assistantEl, 'thinking');
          } else if (evt.event === 'activity_delta') {
            updateAgentActivity(assistantEl, evt.delta || evt.message);
          } else if (evt.event === 'approval_required') {
            showAgentApproval(assistantEl, evt.approval, signal);
          } else if (evt.event === 'approval_resolved') {
            const card = agentApprovalCard(assistantEl, evt.approval_id);
            if (card) {
              card.dataset.resolved = 'true';
              card.querySelectorAll('button').forEach(item => { item.disabled = true; });
              card.querySelector('[role=status]').textContent = appText('Approval resolved');
            }
          } else if (evt.event === 'filename_review') {
            review = JSON.parse(evt.message);
          } else if (evt.event === 'tool_call_started') {
            pushConsoleEntry('info', 'agent-tool', appText`Started: ${evt.tool || '?'}`);
            updateAgentActivity(assistantEl, appText`Running tool '${evt.tool || '?'}'...`);
          } else if (evt.event === 'tool_call_completed') {
            pushConsoleEntry('info', 'agent-tool', appText`Completed: ${evt.tool || '?'}`);
            updateAgentActivity(assistantEl, appText`Tool '${evt.tool || '?'}' completed`);
          } else if (evt.event === 'tool_call_denied') {
            pushConsoleEntry('warn', 'agent-tool', appText`Denied: ${evt.tool || '?'}`);
            updateAgentActivity(assistantEl, appText`Tool '${evt.tool || '?'}' denied`);
          } else if (evt.event === 'metrics') {
            metrics = { ...metrics, ...evt };
          } else if (evt.event === 'done') {
            if (evt.status && evt.status !== 'completed') throw new Error(evt.message || evt.status);
            metrics = { ...metrics, ...evt };
            const { answer } = renderAssistantOutput(assistantEl, { rawAnswer, streamedThinking, finalize: true });
            addMetrics(assistantEl, metrics);
            return { answer, metrics, review, session_id: metrics.session_id || payload.session_id || null };
          } else if (evt.event === 'error') {
            throw new Error(evt.message || appText('Agent streaming failed'));
          }
        }
      }
    } catch (error) {
      if (rawAnswer) {
        renderAssistantOutput(assistantEl, { rawAnswer, streamedThinking, finalize: true });
        markInterruptedAnswer(assistantEl);
        addMetrics(assistantEl, metrics);
      }
      return { error, session_id: metrics.session_id || payload.session_id || null };
    } finally {
      void reader?.cancel?.()?.catch(() => {});
      assistantEl?.querySelectorAll('.agent-approval button').forEach(button => { button.disabled = true; });
    }
  }

  function addAnswerCopy(footer, markdown) {
    const button = document.createElement('button');
    button.className = 'message-action answer-copy';
    button.type = 'button';
    button.setAttribute('aria-label', appText('Copy answer'));
    button.innerHTML = `<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <g><rect x="8" y="8" width="13" height="13" rx="2"/><path d="M15 5V4a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h1"/></g>
      <path class="copy-success" d="m4 12 5 5L20 6"/><path class="copy-error" d="m6 6 12 12M18 6 6 18"/>
    </svg>`;
    const feedback = document.createElement('span');
    feedback.className = 'copy-feedback';
    feedback.setAttribute('role', 'status');
    let reset;
    button.addEventListener('click', async () => {
      try {
        await navigator.clipboard.writeText(markdown);
        button.dataset.result = 'success';
        feedback.textContent = appText('Copied');
      } catch {
        button.dataset.result = 'error';
        feedback.textContent = appText('Copy failed');
      }
      clearTimeout(reset);
      reset = setTimeout(() => {
        delete button.dataset.result;
        feedback.textContent = '';
      }, 1600);
    });
    footer.append(button, feedback);
  }

  function addMetrics(el, m) {
    const body = el?.querySelector('.msg-body');
    if (!body) return;
    const locale = document.documentElement.lang;
    const measured = value => Number.isFinite(value) && value >= 0;
    const number = (value, digits = 2) => value.toLocaleString(locale, { maximumFractionDigits: digits });
    const count = value => measured(value) ? number(value, 0) : '';
    const duration = value => measured(value) ? (value < 1000 ? `${number(value)} ms` : `${number(value / 1000)} s`) : '';
    const rate = value => Number.isFinite(value) && value > 0
      ? `${value.toLocaleString(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 })} tokens/s` : '';
    const metric = (label, value) => value === '' ? ''
      : `<span class="metric"><span class="metric-label">${appText(label)}</span> <span class="metric-value">${value}</span></span>`;
    let h = '';
    h += metric('Decode', rate(m.generation_tps));
    h += metric('Total tokens', count(m.total_tokens));
    h += metric('End-to-end time', duration(m.latency_ms));
    if (m.airllm_used) h += appText`<span class="metric"><span class="metric-label">AIRLLM</span> <span class="metric-value">Active</span></span>`;
    h += metric('Iterations', count(m.iterations));
    h += metric('Tools', count(m.tool_calls_made));
    const rows = [
      ['Prompt tokens', count(m.prompt_tokens)],
      ['Generated tokens', count(m.completion_tokens)],
      ['Reasoning tokens', count(m.reasoning_tokens)],
      ['Model load', duration(m.model_load_duration_ms)],
      ['Time to first token', duration(m.time_to_first_token_ms)],
      ['Time to first answer', duration(m.time_to_first_answer_ms)],
      ['Prefill time', duration(m.prefill_duration_ms)],
      ['Prefill speed', rate(m.prompt_tps)],
      ['Decode time', duration(m.decode_duration_ms)],
      ['End-to-end speed', rate(m.end_to_end_tps)],
    ].filter(([, value]) => value !== '').map(([label, value]) => `<dt>${appText(label)}</dt><dd>${value}</dd>`).join('');
    if (rows) h += `<details class="msg-timing-details"><summary>${appText('Performance details')}</summary><dl>${rows}</dl></details>`;
    const markdown = renderedMarkdown.get(body.querySelector('.msg-content'));
    body.querySelector('.msg-metrics, .msg-actions')?.remove();
    if (!h && !markdown) return;
    const div = document.createElement('div');
    div.className = h ? 'msg-metrics' : 'msg-actions';
    div.innerHTML = h;
    if (markdown) addAnswerCopy(div, markdown);
    body.appendChild(div);
  }

  // -- Sessions (sidebar history) -----------------------------
  async function loadSessions() {
    try {
      const sessions = await api('/agent/sessions');
      state.agentSessions = Array.isArray(sessions) ? sessions : [];
      const agents = state.agentSessions.filter(s => s.origin_kind !== 'chat');
      if (!agents.some(session => session.id === state.currentSessionId)) state.currentSessionId = agents[0]?.id || null;
      if (state.activePanel === 'agent' && state.currentSessionId && renderedAgentSession !== state.currentSessionId) void loadAgentConversation(state.currentSessionId);
      renderSidebarHistory();
    } catch {
      state.agentSessions = [];
      state.currentSessionId = null;
      renderSidebarHistory();
    }
  }

  function renderSidebarHistory() {
    renderSessionCollection(document.getElementById('chat-history'), 'sidebar');
    renderSessionCollection(document.getElementById('agent-session-list'), 'agent');
    updateAgentWorkspaceSummary();
  }

  function renderSessionCollection(container, variant) {
    if (!container) return;
    container.innerHTML = '';
    // Older local sessions have no surface marker and remain accessible in both lists.
    const sessions = state.agentSessions.filter(s => variant === 'agent'
      ? s.origin_kind !== 'chat'
      : !s.origin_kind || ['chat', 'local'].includes(s.origin_kind));
    if (sessions.length === 0) {
      container.innerHTML = variant === 'agent'
        ? appText('<p class="agent-rail-empty">No saved conversations.</p>')
        : appText('<div style="padding:8px 12px;font-size:12px;color:var(--text-tertiary)">No sessions yet</div>');
      return;
    }
    sessions.forEach(s => {
      const item = document.createElement('button');
      item.type = 'button';
      const name = s.name || appText`Session ${s.id?.substring(0, 6) || '?'}`;
      const count = s.message_count || 0;
      const active = s.id === (variant === 'sidebar' && state.activePanel === 'chat' ? chatSessionId : state.currentSessionId);
      item.setAttribute('aria-current', String(active));
      if (variant === 'agent') {
        item.dataset.sessionId = s.id;
        item.className = 'agent-session-item' + (active ? ' active' : '');
        item.innerHTML = appText`<span class="agent-session-name" title="${esc(name)}">${esc(name)}</span>
          <span class="agent-session-count" aria-label="${count} messages">${fmtNum(count)}</span>`;
      } else {
        item.className = 'history-item' + (active ? ' active' : '');
        item.innerHTML = `<svg aria-hidden="true" viewBox="0 0 20 20" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"><path d="M3 4h14v10H8l-5 3z"/></svg>
          <span class="history-label" title="${esc(name)}">${esc(name)}</span>
          <span class="history-count">${fmtNum(count)}</span>`;
      }
      item.addEventListener('click', event => {
        if (variant === 'agent') {
          state.currentSessionId = s.id;
          if (renderedAgentSession !== s.id) void loadAgentConversation(s.id);
        } else {
          switchTab('chat');
          void loadChatSessionIntoView(s.id);
          if (compactChat?.matches) chatInput.focus();
        }
        renderSidebarHistory();
        if (event.detail === 0) container.querySelector('button.active')?.focus();
      });
      const row = document.createElement('div');
      row.className = 'session-row';
      row.append(item);
      for (const [action, label, icon] of [
        ['rename', appText('Rename conversation'), 'M3 13 13 3l4 4L7 17H3zM11 5l4 4'],
        ['delete', appText('Delete conversation'), 'M3 5h14M7 5V2h6v3M5 5l1 13h8l1-13M8 8v7m4-7v7'],
      ]) {
        const button = document.createElement('button');
        button.type = 'button';
        button.className = 'session-action';
        button.dataset.sessionAction = action;
        button.title = label;
        button.setAttribute('aria-label', label + ' · ' + name);
        button.innerHTML = `<svg aria-hidden="true" viewBox="0 0 20 20" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.5"><path d="${icon}"/></svg>`;
        button.addEventListener('click', async () => {
          if (state.isStreaming || agentStreamController) return alert(appText('Wait for the response to finish.'));
          const rename = action === 'rename';
          const next = rename ? prompt(label, name)?.trim() : null;
          if (rename ? !next || next === name : !confirm(label + ' · ' + name + '?')) return;
          try {
            await api(`/agent/sessions/${encodeURIComponent(s.id)}`, rename
              ? { method: 'PATCH', body: JSON.stringify({ name: next }) }
              : { method: 'DELETE' });
            if (!rename && chatSessionId === s.id) document.getElementById('btn-new-chat').click();
            if (!rename && state.currentSessionId === s.id) {
              state.currentSessionId = null;
              renderAgentChatEmptyState();
            }
            await loadSessions();
          } catch (error) { alert(appText('Error: ') + error.message); }
        });
        row.append(button);
      }
      container.appendChild(row);
    });
  }

  // -- Plugins ------------------------------------------------
  async function loadPlugins() {
    try {
      const plugins = await api('/agent/plugins');
      state.plugins = Array.isArray(plugins) ? plugins : [];
      renderPlugins();
    } catch { state.plugins = []; renderPlugins(); }
  }

  function renderPlugins() {
    const list = document.getElementById('plugin-list');
    if (!list) {
      updateAgentWorkspaceSummary();
      return;
    }
    list.innerHTML = '';
    if (state.plugins.length === 0) {
      list.innerHTML = appText('<div class="agent-empty-copy">No plugins</div>');
      updateAgentWorkspaceSummary();
      return;
    }
    state.plugins.forEach(p => {
      const id = p.id || p.plugin_id || p.name || '?';
      const item = document.createElement('div');
      item.className = 'plugin-item';
      item.innerHTML = `
        <div class="plugin-toggle ${p.enabled ? 'active' : ''}" data-pid="${esc(id)}"><div class="toggle-knob"></div></div>
        <div class="plugin-info"><span class="plugin-name">${esc(id)}</span><span class="plugin-desc">${esc(p.description || '')}</span></div>`;
      list.appendChild(item);
    });
    list.querySelectorAll('.plugin-toggle').forEach(t => {
      t.addEventListener('click', async () => {
        const id = t.dataset.pid;
        const enable = !t.classList.contains('active');
        try {
          await api(enable ? '/agent/plugins/enable' : '/agent/plugins/disable', { method: 'POST', body: JSON.stringify({ plugin_id: id }) });
          const plugin = state.plugins.find(entry => (entry.id || entry.plugin_id || entry.name || '?') === id);
          if (plugin) plugin.enabled = enable;
          t.classList.toggle('active', enable);
          updateAgentWorkspaceSummary();
        } catch (e) { alert(appText('Error: ') + e.message); }
      });
    });
    updateAgentWorkspaceSummary();
  }

  // -- Skills -------------------------------------------------
  async function loadSkills() {
    try {
      const data = await api('/agent/skills/check');
      state.skills = Array.isArray(data?.skills) ? data.skills : [];
      renderSkills();
    } catch { state.skills = []; renderSkills(); }
  }

  function renderSkills() {
    const list = document.getElementById('skills-list');
    if (!list) {
      updateAgentWorkspaceSummary();
      return;
    }
    list.innerHTML = '';
    if (state.skills.length === 0) {
      list.innerHTML = appText('<div class="agent-empty-copy">No skills</div>');
      updateAgentWorkspaceSummary();
      return;
    }
    state.skills.forEach(s => {
      const chip = document.createElement('span');
      chip.className = `skill-chip ${s.active || s.enabled ? 'active' : ''}`;
      chip.textContent = s.name;
      chip.title = s.description || '';
      chip.addEventListener('click', async () => {
        try {
          await api(s.active || s.enabled ? '/agent/skills/disable' : '/agent/skills/enable', { method: 'POST', body: JSON.stringify({ skill: s.name }) });
          s.active = !(s.active || s.enabled);
          s.enabled = s.active;
          chip.classList.toggle('active', s.active);
          updateAgentWorkspaceSummary();
        } catch (e) { alert(appText('Error: ') + e.message); }
      });
      list.appendChild(chip);
    });
    updateAgentWorkspaceSummary();
  }

  // -- Tools --------------------------------------------------
  async function loadTools() {
    try {
      const tools = await api('/agent/tools');
      state.tools = Array.isArray(tools) ? tools : [];
      renderTools();
    } catch { state.tools = []; renderTools(); }
  }

  function renderTools() {
    const grid = document.getElementById('tools-grid');
    if (!grid) {
      updateAgentWorkspaceSummary();
      return;
    }
    grid.innerHTML = '';
    if (state.tools.length === 0) {
      grid.innerHTML = appText('<span style="color:var(--text-tertiary);font-size:12px">No tools</span>');
      updateAgentWorkspaceSummary();
      return;
    }
    state.tools.forEach(t => {
      const chip = document.createElement('div');
      chip.className = t.enabled ? 'tool-chip' : 'tool-chip disabled';
      chip.textContent = t.name;
      chip.title = t.description || '';
      grid.appendChild(chip);
    });
    updateAgentWorkspaceSummary();
  }

  // -- Channels -----------------------------------------------
  async function loadChannels() {
    try {
      const channels = await api('/agent/channels', { headers: { 'x-channel-protocol-version': 'v1' } });
      state.channels = Array.isArray(channels) ? channels : [];
      renderChannels();
    } catch { state.channels = []; renderChannels(); }
  }

  function renderChannels() {
    updateAgentWorkspaceSummary();
  }

  let channelPanelController;
  async function openChannelPanel() {
    try {
      if (!channelPanelController) {
        channelPanelController = import('./agent-channels.js').then(({ mountChannelPanel }) =>
          mountChannelPanel(api)
        );
      }
      await (await channelPanelController).loadChannels();
    } catch (error) {
      channelPanelController = null;
      setText('agent-channel-form-feedback', appText('Could not load channels: ') + error.message);
    }
  }

  // -- Audit --------------------------------------------------
  async function loadAudit() {
    try {
      const data = await api('/agent/audit?limit=30');
      state.auditEntries = data?.entries || [];
      renderAuditFeed();
    } catch { state.auditEntries = []; renderAuditFeed(); }
  }

  function renderAuditFeed() {
    const feed = document.getElementById('audit-feed');
    if (!feed) {
      updateAgentWorkspaceSummary();
      return;
    }
    feed.innerHTML = '';
    if (state.auditEntries.length === 0) {
      feed.innerHTML = appText('<div style="padding:16px;text-align:center;color:var(--text-tertiary)">No events</div>');
      updateAgentWorkspaceSummary();
      return;
    }
    const entriesWithType = state.auditEntries.map(entry => {
      let dot = 'success';
      let typeClass = 'type-success';
      if (entry.status === 'denied' || entry.status === 'error') { dot = 'error'; typeClass = 'type-error'; }
      else if (entry.event_type === 'approval' || entry.status === 'ask') { dot = 'approval'; typeClass = 'type-approval'; }
      else if (entry.tool_name) {
        const tn = String(entry.tool_name).toLowerCase();
        if (tn.includes('bash') || tn.includes('exec') || tn.includes('shell')) { dot = 'tool'; typeClass = 'type-bash'; }
        else { dot = 'tool'; typeClass = 'type-tool'; }
      }
      return { entry, dot, typeClass };
    });

    const filter = state.auditFilter || 'all';
    const filtered = filter === 'all'
      ? entriesWithType
      : entriesWithType.filter(e => {
          if (filter === 'tool') return e.typeClass === 'type-tool';
          if (filter === 'bash') return e.typeClass === 'type-bash';
          if (filter === 'approval') return e.typeClass === 'type-approval';
          if (filter === 'error') return e.typeClass === 'type-error';
          return true;
        });

    if (filtered.length === 0) {
      feed.innerHTML = appText('<div style="padding:16px;text-align:center;color:var(--text-tertiary)">No events match this filter</div>');
      updateAgentWorkspaceSummary();
      return;
    }

    filtered.forEach(({ entry, dot, typeClass }) => {
      const item = document.createElement('div');
      item.className = `audit-item ${typeClass}`;
      let time = '';
      if (entry.timestamp) { try { time = new Date(entry.timestamp).toLocaleTimeString(document.documentElement.lang || appText('en-US'), { hour: '2-digit', minute: '2-digit', second: '2-digit' }); } catch { /* ok */ } }
      item.innerHTML = `
        <span class="audit-dot ${dot}"></span>
        <div class="audit-body">
          <span class="audit-action">${esc(entry.event_type || 'event')}${entry.tool_name ? `: <code>${esc(entry.tool_name)}</code>` : ''}</span>
          <span class="audit-detail">${esc(entry.summary || entry.status || '')}</span>
          <span class="audit-time">${time}</span>
        </div>`;
      feed.appendChild(item);
    });
    updateAgentWorkspaceSummary();
  }

  // -- Console ------------------------------------------------
  function formatConsoleEntry(entry) {
    const time = entry?.time
      ? new Date(entry.time).toLocaleTimeString(document.documentElement.lang || appText('en-US'), { hour: '2-digit', minute: '2-digit', second: '2-digit' })
      : '--:--:--';
    return `${time} [${String(entry?.level || 'info').toUpperCase()}] ${entry?.source || 'ui'} - ${entry?.message || ''}`;
  }

  function normalizeNativeLogLine(line) {
    const raw = String(line || '').trim();
    const match = raw.match(/^(\d{10,})\s+(\[[^\]]+\])\s+(.*)$/);
    if (!match) return raw;
    const date = new Date(Number(match[1]));
    const time = Number.isNaN(date.getTime())
      ? match[1]
      : date.toLocaleTimeString(document.documentElement.lang || appText('en-US'), { hour: '2-digit', minute: '2-digit', second: '2-digit' });
    return `${time} ${match[2]} native - ${match[3]}`;
  }

  function consoleText() {
    const uiLines = state.consoleEntries.map(formatConsoleEntry);
    const nativeLines = state.desktopLogEntries.map(normalizeNativeLogLine);
    return [
      '== UI ==',
      ...(uiLines.length ? uiLines : [appText('No UI events in this session.')]),
      '',
      '== Native ==',
      ...(nativeLines.length ? nativeLines : [appText('The native log is unavailable or empty.')]),
    ].join('\n');
  }

  function renderConsole() {
    const feed = document.getElementById('console-feed');
    if (!feed) return;
    const textValue = consoleText();
    feed.textContent = textValue;
    feed.scrollTop = feed.scrollHeight;

    const count = document.getElementById('console-entry-count');
    if (count) {
      count.textContent = appText`${state.consoleEntries.length + state.desktopLogEntries.length} lines`;
    }
  }

  function renderConsoleStatus(health) {
    const healthEl = document.getElementById('console-health');
    const daemonUrlEl = document.getElementById('console-daemon-url');
    const processEl = document.getElementById('console-process');
    const runtimeEl = document.getElementById('console-runtime');
    const logPathEl = document.getElementById('console-log-path');
    const refreshedEl = document.getElementById('console-last-refresh');
    const runtime = state.desktopRuntimeInfo || {};

    if (healthEl) healthEl.textContent = health ? 'Online' : 'Offline';
    if (daemonUrlEl) daemonUrlEl.textContent = state.daemonUrl || runtime.daemon_url || '-';
    if (processEl) processEl.textContent = runtime.pid ? `PID ${runtime.pid}` : appText('Browser');
    if (runtimeEl) runtimeEl.textContent = runtime.embedded_daemon_enabled === false ? appText('External daemon') : appText('Embedded daemon');
    if (logPathEl) logPathEl.textContent = runtime.log_path || appText('Unavailable in the browser');
    if (refreshedEl) refreshedEl.textContent = appText`Updated ${new Date().toLocaleTimeString(document.documentElement.lang || appText('en-US'), { hour: '2-digit', minute: '2-digit', second: '2-digit' })}`;
  }

  async function loadConsoleSnapshot() {
    const health = await probeDaemon(state.daemonUrl, 900);
    try {
      state.desktopRuntimeInfo = await nativeInvoke('desktop_runtime_info');
    } catch {
      state.desktopRuntimeInfo = null;
    }

    try {
      const snapshot = await nativeInvoke('desktop_log_snapshot', { limit: 220 });
      state.desktopLogEntries = Array.isArray(snapshot?.entries) ? snapshot.entries : [];
      if (snapshot?.path && !state.desktopRuntimeInfo) {
        state.desktopRuntimeInfo = { log_path: snapshot.path };
      }
    } catch {
      state.desktopLogEntries = [];
    }

    renderConsoleStatus(health);
    renderConsole();
  }

  async function clearConsole() {
    state.consoleEntries = [];
    state.desktopLogEntries = [];
    try {
      await nativeInvoke('desktop_log_clear');
    } catch {
      /* Browser preview has no native log to clear. */
    }
    pushConsoleEntry('info', 'console', appText('Console cleared'));
    renderConsole();
  }

  // -- Environment --------------------------------------------
  async function loadEnvironment() {
    try {
      const data = await api('/environment?reveal=false');
      state.environmentVars = data?.variables || [];
      renderEnvironment();
      renderAgentProviderSelector();
      renderAgentProviderProfiles();
    } catch (e) {
      console.error('Environment load failed:', e);
      state.environmentVars = [];
      renderEnvironment();
      renderAgentProviderSelector();
      renderAgentProviderProfiles();
    }
  }

  function renderEnvironment() {
    const table = document.getElementById('env-table');
    if (!table) return;
    table.innerHTML = '';
    if (state.environmentVars.length === 0) {
      table.innerHTML = appText('<div style="padding:16px;text-align:center;color:var(--text-tertiary)">No variables</div>');
      return;
    }
    state.environmentVars.forEach(v => {
      const row = document.createElement('div');
      row.className = 'env-row';
      const displayValue = v.is_secret
        ? (v.present ? (v.masked || '') : '')
        : (v.value || '');
      row.innerHTML = `
        <span class="env-key">${esc(v.key)}</span>
        <input
          type="${v.is_secret ? 'password' : 'text'}"
          class="input env-val"
          value="${esc(displayValue)}"
          aria-label="${esc(v.key)}"
          data-key="${esc(v.key)}"
          data-secret="${v.is_secret ? 'true' : 'false'}"
          data-present="${v.present ? 'true' : 'false'}"
          data-initial-value="${esc(v.value || '')}"
          data-masked-value="${esc(v.masked || '')}"
          data-dirty="false"
          data-revealed="false"
        />
        ${v.is_secret ? `<button class="action-btn reveal-btn"${v.present ? '' : ' disabled'}>${v.present ? appText('Reveal') : appText('No secret')}</button>` : ''}`;
      table.appendChild(row);
    });
    const syncSecretButton = (input, btn) => {
      if (!input || !btn) return;
      const hasStoredSecret = input.dataset.present === 'true';
      const revealed = input.dataset.revealed === 'true';
      const hasDraft = String(input.value || '').trim() !== '' && input.dataset.dirty === 'true';
      if (revealed) {
        btn.disabled = false;
        btn.textContent = appText('Hide');
        return;
      }
      if (hasStoredSecret) {
        btn.disabled = false;
        btn.textContent = appText('Reveal');
        return;
      }
      btn.disabled = !hasDraft;
      btn.textContent = hasDraft ? appText('Show') : appText('No secret');
    };

    table.querySelectorAll('.env-row').forEach((row) => {
      const input = row.querySelector('.env-val');
      const btn = row.querySelector('.reveal-btn');
      if (!input) return;

      const hiddenBaseline = () => (
        input.dataset.secret === 'true'
          ? (input.dataset.present === 'true' ? (input.dataset.maskedValue || '') : '')
          : (input.dataset.initialValue || '')
      );

      input.addEventListener('input', () => {
        const baseline = input.dataset.revealed === 'true'
          ? (input.dataset.initialValue || '')
          : hiddenBaseline();
        input.dataset.dirty = input.value !== baseline ? 'true' : 'false';
        syncSecretButton(input, btn);
      });

      syncSecretButton(input, btn);
    });

    table.querySelectorAll('.reveal-btn').forEach(btn => {
      btn.addEventListener('click', async () => {
        const input = btn.previousElementSibling;
        if (!input) return;
        if (input.dataset.revealed === 'true') {
          input.type = 'password';
          input.dataset.revealed = 'false';
          if (input.dataset.dirty !== 'true') {
            input.value = input.dataset.present === 'true' ? (input.dataset.maskedValue || '') : '';
          }
          syncSecretButton(input, btn);
          return;
        }

        if (input.dataset.dirty === 'true') {
          input.type = 'text';
          input.dataset.revealed = 'true';
          syncSecretButton(input, btn);
          return;
        }

        if (input.dataset.present !== 'true') {
          syncSecretButton(input, btn);
          return;
        }

        try {
          const data = await api('/environment?reveal=true');
          const found = (data?.variables || []).find(v => v.key === input.dataset.key);
          if (found?.present) {
            input.value = found.value || '';
            input.dataset.initialValue = found.value || '';
            input.type = 'text';
            input.dataset.revealed = 'true';
            input.dataset.dirty = 'false';
          }
        } catch {
          /* ok */
        }
        syncSecretButton(input, btn);
      });
    });
  }

  async function saveEnvironment() {
    const vals = {};
    document.querySelectorAll('#env-table .env-val').forEach(input => {
      if (!input.dataset.key) return;
      const isSecret = input.dataset.secret === 'true';
      const dirty = input.dataset.dirty === 'true';
      const revealed = input.dataset.revealed === 'true';
      const current = String(input.value || '');
      const initial = String(input.dataset.initialValue || '');

      if (isSecret) {
        if (dirty || (revealed && current !== initial)) {
          vals[input.dataset.key] = current;
        }
        return;
      }

      if (dirty || current !== initial) {
        vals[input.dataset.key] = current;
      }
    });
    if (Object.keys(vals).length === 0) { alert(appText('No variables were revealed for editing.')); return; }
    try {
      await api('/environment', { method: 'POST', body: JSON.stringify({ values: vals }) });
      await loadEnvironment();
      const btn = document.getElementById('save-env-btn');
      if (btn) { btn.textContent = appText('Saved!'); setTimeout(() => { btn.textContent = appText('Save variables'); }, 2000); }
    } catch (e) { alert(appText('Error: ') + e.message); }
  }

  // -- Workflows nativos (mlx-flow) ---------------------------
  // O editor trabalha direto no formato `mlxflow.v1`: nos com `kind`, arestas
  // explicitas com porta de origem, e posicao como { x, y }. A paleta e o
  // formulario do inspetor sao montados a partir do catalogo que o daemon
  // publica em /flows/node-types, entao um no novo no Rust aparece aqui sem
  // precisar mexer neste arquivo.

  const FLOW_NODE_WIDTH = 210;
  const FLOW_NODE_HEIGHT = 78;

  function flowUid() {
    if (globalThis.crypto?.randomUUID) return globalThis.crypto.randomUUID();
    return `id-${Date.now()}-${Math.random().toString(16).slice(2)}`;
  }

  function flowClone(value) {
    return JSON.parse(JSON.stringify(value));
  }

  function flowAttr(value) {
    return String(value ?? '')
      .replace(/&/g, '&amp;')
      .replace(/"/g, '&quot;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;');
  }

  function blankFlow(name = appText('New workflow')) {
    return {
      schema: 'mlxflow.v1',
      id: '',
      name,
      description: '',
      active: false,
      nodes: [],
      edges: [],
      settings: { timeout_secs: 300, max_parallel: 8, save_runs: true },
    };
  }

  // -- Campos dinamicos: provedor, modelo e ferramentas ------
  // O catalogo do daemon so diz de onde vem as opcoes (`options_source`); quem
  // resolve e a UI, que ja mantem provedores, modelos e chaves configuradas
  // para as outras abas. E isso que faz um no `agent.run` nascer apontando para
  // a mesma IA que esta selecionada no resto do MLX Pilot.

  const FLOW_LOCAL_GROUP = 'Local (MLX Pilot)';
  const FLOW_CLOUD_GROUP = 'Cloud';

  function flowAgentProviderOptions() {
    return state.agentProviderOptions.length ? state.agentProviderOptions : buildAgentProviderOptions();
  }

  function flowLocalModels() {
    return state.models
      .filter(model => isLocalProvider(model.provider || inferModelProvider(model.id, '')))
      .slice()
      .sort((a, b) => humanizeModelLabel(a.id).localeCompare(humanizeModelLabel(b.id), document.documentElement.lang || appText('en-US')));
  }

  /// Provedores em dois grupos: o runtime local e as nuvens ja configuradas.
  function flowProviderOptionGroups() {
    const groups = [];

    const localProviders = [...new Set(
      state.models
        .map(model => normalizeProviderId(model.provider || inferModelProvider(model.id, '')))
        .filter(provider => provider && isLocalProvider(provider)),
    )].sort();
    const localFallback = localProviders.length ? localProviders : ['ollama'];
    groups.push({
      label: FLOW_LOCAL_GROUP,
      options: localFallback.map(provider => ({
        value: provider,
        label: `MLX Pilot - ${provider}`,
        profileId: '',
      })),
    });

    const cloud = flowAgentProviderOptions().filter(option => option.kind !== 'local');
    if (cloud.length) {
      groups.push({
        label: FLOW_CLOUD_GROUP,
        options: cloud.map(option => ({
          value: option.provider,
          label: option.label,
          profileId: option.profileId || '',
        })),
      });
    }
    return groups;
  }

  /// Modelos nos mesmos dois grupos: instalados localmente e os das nuvens
  /// configuradas. Escolher um modelo daqui ja define o provedor.
  function flowModelOptionGroups() {
    const groups = [];

    const local = flowLocalModels();
    if (local.length) {
      groups.push({
        label: FLOW_LOCAL_GROUP,
        options: local.map(model => ({
          value: model.id,
          label: humanizeModelLabel(model.id) + (model.is_available === false ? appText(' (not installed)') : ''),
          provider: normalizeProviderId(model.provider || inferModelProvider(model.id, 'ollama')),
          profileId: '',
        })),
      });
    }

    const cloudOptions = [];
    flowAgentProviderOptions()
      .filter(option => option.kind !== 'local')
      .forEach(option => {
        const seen = new Set();
        [option.modelId, defaultCloudModelForProvider(option.provider)]
          .concat(
            state.models
              .filter(model => normalizeProviderId(model.provider) === option.provider)
              .map(model => model.id),
          )
          .filter(Boolean)
          .forEach(modelId => {
            if (seen.has(modelId)) return;
            seen.add(modelId);
            cloudOptions.push({
              value: modelId,
              label: `${option.label} - ${humanizeModelLabel(modelId)}`,
              provider: option.provider,
              profileId: option.profileId || '',
            });
          });
      });
    if (cloudOptions.length) groups.push({ label: FLOW_CLOUD_GROUP, options: cloudOptions });

    return groups;
  }

  function flowToolOptionGroups() {
    return [{
      label: '',
      options: (state.flowCatalog.tools || []).map(name => ({ value: name, label: name })),
    }];
  }

  function flowMcpServers() {
    return state.flowCatalog.mcp_servers || [];
  }

  function flowMcpServerOptionGroups() {
    return [{
      label: '',
      options: flowMcpServers()
        .filter(server => server.enabled !== false)
        .map(server => ({
          value: server.name,
          label: server.description ? `${server.name} - ${server.description}` : server.name,
        })),
    }];
  }

  /// Ferramentas do servidor escolhido no proprio no. A lista vem da ultima
  /// sondagem; sem sondagem ainda, fica vazia e o usuario clica em Testar.
  function flowMcpToolOptionGroups(node) {
    const wanted = String(node?.parameters?.server || '').trim().toLowerCase();
    const server = flowMcpServers().find(item => String(item.name || '').toLowerCase() === wanted);
    return [{
      label: '',
      options: (server?.tools || []).map(tool => ({
        value: tool.name,
        label: tool.description ? `${tool.name} - ${tool.description}` : tool.name,
      })),
    }];
  }

  function flowFieldOptionGroups(field, node) {
    switch (field.options_source) {
      case 'agent_providers': return flowProviderOptionGroups();
      case 'agent_models': return flowModelOptionGroups();
      case 'flow_tools': return flowToolOptionGroups();
      case 'mcp_servers': return flowMcpServerOptionGroups();
      case 'mcp_tools': return flowMcpToolOptionGroups(node);
      default: return [{ label: '', options: field.options || [] }];
    }
  }

  /// Provedor e modelo ativos no resto do app, usados como ponto de partida de
  /// um no `agent.run` recem-criado.
  function flowActiveAgentSelection() {
    const options = flowAgentProviderOptions();
    const current = options.find(option => option.value === currentAgentProviderChoiceValue()) || options[0];
    if (!current) return { provider: '', model_id: '', provider_profile_id: '' };
    if (current.kind === 'local') {
      const modelId = activeAgentModelId() || current.modelId || '';
      return {
        provider: normalizeProviderId(inferModelProvider(modelId, state.agentConfig?.provider || 'ollama')),
        model_id: modelId,
        provider_profile_id: '',
      };
    }
    return {
      provider: current.provider,
      model_id: current.modelId || defaultCloudModelForProvider(current.provider),
      provider_profile_id: current.profileId || '',
    };
  }

  /// Mantem campos dependentes coerentes depois de uma alteracao.
  function flowSyncAgentSelection(node, changedKey) {
    if (node.kind === 'mcp.call' && changedKey === 'server') {
      // Trocar de servidor invalida a ferramenta escolhida no anterior.
      const tools = flowMcpToolOptionGroups(node).flatMap(group => group.options);
      if (!tools.some(option => option.value === node.parameters.tool)) {
        node.parameters.tool = tools[0]?.value || '';
      }
      return;
    }
    if (node.kind !== 'agent.run') return;

    if (changedKey === 'model_id') {
      const modelId = String(node.parameters.model_id || '');
      const match = flowModelOptionGroups()
        .flatMap(group => group.options)
        .find(option => option.value === modelId);
      node.parameters.provider = match
        ? match.provider
        : normalizeProviderId(inferModelProvider(modelId, node.parameters.provider || 'ollama'));
      node.parameters.provider_profile_id = match?.profileId || '';
      return;
    }

    if (changedKey === 'provider') {
      const provider = normalizeProviderId(node.parameters.provider);
      const providerOption = flowProviderOptionGroups()
        .flatMap(group => group.options)
        .find(option => option.value === provider);
      node.parameters.provider_profile_id = providerOption?.profileId || '';

      // Trocar de provedor invalida um modelo que pertencia ao anterior.
      const models = flowModelOptionGroups()
        .flatMap(group => group.options)
        .filter(option => option.provider === provider);
      const stillValid = models.some(option => option.value === node.parameters.model_id);
      if (!stillValid) node.parameters.model_id = models[0]?.value || '';
    }
  }

  function flowDescriptor(kind, display = false) {
    const { nodes } = display ? state.flowDisplayCatalog : state.flowCatalog;
    return nodes.find(item => item.kind === kind) || {
      kind: String(kind || 'desconhecido'),
      label: String(kind || appText('Unknown')).split('.').pop(),
      group: appText('Unknown'),
      description: appText('Node type is not registered with the daemon.'),
      color: '#8899b0',
      glyph: '??',
      inputs: ['main'],
      outputs: ['main'],
      defaults: {},
      fields: [],
    };
  }

  function normalizeFlowForEditor(source) {
    const flow = source && typeof source === 'object' && !Array.isArray(source)
      ? flowClone(source)
      : blankFlow();
    flow.schema = 'mlxflow.v1';
    flow.id = String(flow.id || '');
    flow.name = String(flow.name || appText('New workflow'));
    flow.description = String(flow.description || '');
    flow.active = Boolean(flow.active);
    flow.nodes = Array.isArray(flow.nodes) ? flow.nodes : [];
    flow.edges = Array.isArray(flow.edges) ? flow.edges : [];
    flow.settings = flow.settings && typeof flow.settings === 'object' && !Array.isArray(flow.settings)
      ? flow.settings
      : blankFlow().settings;

    const usedIds = new Set();
    const usedNames = new Set();
    flow.nodes.forEach((node, index) => {
      let id = String(node?.id || flowUid());
      while (usedIds.has(id)) id = flowUid();
      usedIds.add(id);
      node.id = id;

      let name = String(node.name || appText`Node ${index + 1}`).trim() || appText`Node ${index + 1}`;
      // Nomes precisam ser unicos: sao a chave de $node["..."].
      let suffix = 2;
      while (usedNames.has(name)) name = `${node.name} ${suffix++}`;
      usedNames.add(name);
      node.name = name;

      node.kind = String(node.kind || 'debug.log');
      node.parameters = node.parameters && typeof node.parameters === 'object' && !Array.isArray(node.parameters)
        ? node.parameters
        : {};
      const position = node.position && typeof node.position === 'object' ? node.position : {};
      node.position = {
        x: Number.isFinite(Number(position.x)) ? Number(position.x) : 240 + index * 260,
        y: Number.isFinite(Number(position.y)) ? Number(position.y) : 200,
      };
      node.disabled = Boolean(node.disabled);
      node.on_error = node.on_error === 'continue' ? 'continue' : 'stop';
    });

    const nodeIds = new Set(flow.nodes.map(node => node.id));
    flow.edges = flow.edges
      .filter(edge => edge && nodeIds.has(edge.from) && nodeIds.has(edge.to) && edge.from !== edge.to)
      .map(edge => ({
        id: String(edge.id || flowUid()),
        from: edge.from,
        from_port: String(edge.from_port || 'main'),
        to: edge.to,
        to_port: String(edge.to_port || 'main'),
      }));
    return flow;
  }

  function flowEditorNodeById(nodeId) {
    return state.flowEditor.flow?.nodes?.find(node => node.id === nodeId) || null;
  }

  function flowUniqueNodeName(base, excludeId = null) {
    const names = new Set((state.flowEditor.flow?.nodes || [])
      .filter(node => node.id !== excludeId)
      .map(node => node.name));
    if (!names.has(base)) return base;
    let suffix = 2;
    while (names.has(`${base} ${suffix}`)) suffix += 1;
    return `${base} ${suffix}`;
  }

  function flowEditorSnapshot() {
    return JSON.stringify(state.flowEditor.flow || blankFlow());
  }

  function flowEditorResetHistory(saved) {
    const snapshot = flowEditorSnapshot();
    state.flowEditor.history = [snapshot];
    state.flowEditor.historyIndex = 0;
    state.flowEditor.savedSnapshot = saved ? snapshot : null;
  }

  function flowEditorCheckpoint() {
    const editor = state.flowEditor;
    const snapshot = flowEditorSnapshot();
    if (editor.history[editor.historyIndex] !== snapshot) {
      editor.history = editor.history.slice(0, editor.historyIndex + 1);
      editor.history.push(snapshot);
      if (editor.history.length > 60) editor.history.shift();
      editor.historyIndex = editor.history.length - 1;
    }
    renderFlowEditor();
  }

  function flowEditorLoad(flow, { saved = true, fit = true } = {}) {
    const editor = state.flowEditor;
    editor.flow = normalizeFlowForEditor(flow);
    editor.selectedNodeId = null;
    editor.connectingFrom = null;
    editor.drag = null;
    editor.validation = null;
    flowEditorResetHistory(saved);
    renderFlowEditor();
    if (fit) requestAnimationFrame(() => flowEditorFitView());
  }

  function flowEditorNew() {
    const flow = blankFlow();
    const trigger = flowDescriptor('trigger.manual', true);
    flow.nodes.push({
      id: flowUid(),
      name: trigger.label,
      kind: 'trigger.manual',
      parameters: flowClone(trigger.defaults || {}),
      position: { x: 280, y: 240 },
      disabled: false,
      on_error: 'stop',
    });
    flowEditorLoad(flow, { saved: false });
  }

  function flowEditorSaveState() {
    const label = document.getElementById('flow-save-state');
    const undo = document.getElementById('flow-undo-btn');
    const redo = document.getElementById('flow-redo-btn');
    const run = document.getElementById('flow-run-btn');
    const remove = document.getElementById('flow-delete-btn');
    const editor = state.flowEditor;
    const isSaved = Boolean(editor.savedSnapshot) && editor.savedSnapshot === flowEditorSnapshot();
    if (label) {
      label.className = `workflow-save-state ${isSaved ? 'saved' : editor.historyIndex > 0 || editor.flow?.id ? 'dirty' : ''}`;
      label.textContent = isSaved ? appText('Saved') : editor.flow?.id ? appText('Modified') : editor.historyIndex > 0 ? appText('Unsaved') : appText('New');
    }
    if (undo) undo.disabled = editor.historyIndex <= 0;
    if (redo) redo.disabled = editor.historyIndex >= editor.history.length - 1;
    // Executar exige um fluxo gravado: o motor le do disco.
    if (run) run.disabled = !editor.flow?.id || !isSaved;
    if (remove) remove.hidden = !editor.flow?.id;
  }

  function renderFlowPalette(query = '') {
    const palette = document.getElementById('flow-node-palette');
    if (!palette) return;
    const needle = String(query || '').trim().toLowerCase();
    const matches = state.flowDisplayCatalog.nodes.filter(item =>
      `${item.label} ${item.group} ${item.kind} ${item.description}`.toLowerCase().includes(needle));
    if (!matches.length) {
      palette.innerHTML = appText('<div class="flow-empty">No nodes found</div>');
      return;
    }
    const groups = new Map();
    matches.forEach(item => {
      if (!groups.has(item.group)) groups.set(item.group, []);
      groups.get(item.group).push(item);
    });
    palette.innerHTML = [...groups.entries()].map(([group, items]) => `
      <div class="workflow-palette-group">${esc(group)}</div>
      ${items.map(item => `
        <button class="workflow-palette-item" type="button" draggable="true" data-flow-node-kind="${flowAttr(item.kind)}" style="--node-color:${flowAttr(item.color)}" title="${flowAttr(item.description)}">
          <span class="workflow-node-glyph">${esc(item.glyph)}</span>
          <span><strong>${esc(item.label)}</strong><span>${esc(item.kind)}</span></span>
        </button>
      `).join('')}
    `).join('');
  }

  /// Coordenada de uma porta de saida, distribuida ao longo da borda direita.
  function flowOutputPortOffset(index, total) {
    if (total <= 1) return FLOW_NODE_HEIGHT / 2;
    const step = FLOW_NODE_HEIGHT / (total + 1);
    return step * (index + 1);
  }

  function flowEdgePath(source, sourcePortIndex, sourcePortTotal, target) {
    const x1 = source.position.x + FLOW_NODE_WIDTH;
    const y1 = source.position.y + flowOutputPortOffset(sourcePortIndex, sourcePortTotal);
    const x2 = target.position.x;
    const y2 = target.position.y + FLOW_NODE_HEIGHT / 2;
    const bend = Math.max(72, Math.abs(x2 - x1) * 0.48);
    return `M ${x1} ${y1} C ${x1 + bend} ${y1}, ${x2 - bend} ${y2}, ${x2} ${y2}`;
  }

  function renderFlowCanvas() {
    const editor = state.flowEditor;
    const flow = editor.flow || blankFlow();
    const scene = document.getElementById('flow-canvas-scene');
    const nodesLayer = document.getElementById('flow-nodes');
    const edgesLayer = document.getElementById('flow-connections');
    const empty = document.getElementById('flow-canvas-empty');
    const zoomLabel = document.getElementById('flow-zoom-label');
    if (scene) {
      const { x, y, zoom } = editor.viewport;
      scene.style.transform = `translate(${x}px, ${y}px) scale(${zoom})`;
    }
    if (zoomLabel) zoomLabel.textContent = `${Math.round(editor.viewport.zoom * 100)}%`;
    if (empty) empty.hidden = flow.nodes.length > 0;

    // Estado do ultimo run, para colorir os nos pelo que aconteceu.
    const runByNode = new Map((state.flowRun?.nodes || []).map(item => [item.node_id, item]));
    const issuesByNode = new Map();
    (editor.validation?.issues || []).forEach(issue => {
      (issue.node_ids || []).forEach(id => {
        if (!issuesByNode.has(id)) issuesByNode.set(id, issue);
      });
    });

    if (nodesLayer) {
      nodesLayer.innerHTML = flow.nodes.map(node => {
        const descriptor = flowDescriptor(node.kind, true);
        const selected = node.id === editor.selectedNodeId;
        const outputs = descriptor.outputs || ['main'];
        const inputPort = (descriptor.inputs || []).length === 0
          ? ''
          : appText`<button class="workflow-node-port input" type="button" data-port="input" data-node-id="${flowAttr(node.id)}" aria-label="Connect input"></button>`;
        const outputPorts = outputs.map((port, index) => {
          const connecting = editor.connectingFrom?.nodeId === node.id && editor.connectingFrom?.port === port;
          const top = flowOutputPortOffset(index, outputs.length);
          const label = outputs.length > 1 ? `<span class="workflow-port-label">${esc(port)}</span>` : '';
          return appText`<button class="workflow-node-port output ${connecting ? 'connecting' : ''}" type="button" data-port="output" data-node-id="${flowAttr(node.id)}" data-port-name="${flowAttr(port)}" style="top:${top}px" aria-label="Connect output ${flowAttr(port)}">${label}</button>`;
        }).join('');
        const run = runByNode.get(node.id);
        const issue = issuesByNode.get(node.id);
        const statusClass = issue ? 'invalid' : run ? `run-${run.status}` : '';
        const meta = run
          ? `${esc(flowStatusLabel(run.status))} - ${run.output_count} item${run.output_count === 1 ? '' : 's'}`
          : `${Object.keys(node.parameters || {}).length} ${appText('parameter')}${Object.keys(node.parameters || {}).length === 1 ? '' : 's'}`;
        return `
          <article class="workflow-node ${selected ? 'selected' : ''} ${node.disabled ? 'disabled' : ''} ${statusClass}" data-node-id="${flowAttr(node.id)}" style="left:${node.position.x}px;top:${node.position.y}px;--node-color:${flowAttr(descriptor.color)}" title="${flowAttr(issue?.message || descriptor.description)}">
            ${inputPort}
            <div class="workflow-node-head">
              <span class="workflow-node-glyph">${esc(descriptor.glyph)}</span>
              <span><strong>${esc(node.name)}</strong><span>${esc(descriptor.label)}</span></span>
            </div>
            <div class="workflow-node-meta">${meta}</div>
            ${outputPorts}
          </article>
        `;
      }).join('');
    }

    if (edgesLayer) {
      const byId = new Map(flow.nodes.map(node => [node.id, node]));
      edgesLayer.innerHTML = flow.edges.map(edge => {
        const source = byId.get(edge.from);
        const target = byId.get(edge.to);
        if (!source || !target) return '';
        const outputs = flowDescriptor(source.kind).outputs || ['main'];
        const portIndex = Math.max(0, outputs.indexOf(edge.from_port));
        const path = flowEdgePath(source, portIndex, outputs.length, target);

        // Quantos itens passaram por esta aresta na ultima execucao, como o
        // rotulo que o n8n mostra sobre a conexao.
        const carried = runByNode.get(edge.from)?.output?.[edge.from_port]?.total;
        const midX = (source.position.x + FLOW_NODE_WIDTH + target.position.x) / 2;
        const midY = (source.position.y + flowOutputPortOffset(portIndex, outputs.length)
          + target.position.y + FLOW_NODE_HEIGHT / 2) / 2;
        const badge = Number.isFinite(carried)
          ? `<text class="workflow-connection-count" x="${midX}" y="${midY - 6}" text-anchor="middle">${carried} item${carried === 1 ? '' : 's'}</text>`
          : '';

        return `
          <g class="workflow-connection-group ${edge.from_port === 'false' ? 'branch-false' : ''}" data-edge-id="${flowAttr(edge.id)}">
            <path class="workflow-connection-hit" d="${path}"></path>
            <path class="workflow-connection-line" d="${path}"></path>
            ${badge}
          </g>
        `;
      }).join('');
    }
  }

  function flowFieldControl(node, field) {
    const value = node.parameters?.[field.key];
    const id = `flow-field-${field.key}`;
    const help = field.help ? `<span class="workflow-inspector-muted">${esc(field.help)}</span>` : '';
    const attrs = `id="${flowAttr(id)}" data-field-key="${flowAttr(field.key)}" data-field-kind="${flowAttr(field.kind)}"`;
    // Cada campo tem seu proprio espaco de erro: um JSON invalido precisa ser
    // reportado ao lado do campo, e nao numa caixa que pode estar recolhida.
    const errorSlot = `<div class="workflow-parameter-error" data-field-error="${flowAttr(field.key)}"></div>`;
    let control;
    switch (field.kind) {
      case 'boolean':
        return `
          <label class="workflow-inspector-toggle">
            <input type="checkbox" ${attrs} ${value ? 'checked' : ''} />
            <span>${esc(field.label)}</span>
          </label>
          ${help}
        `;
      case 'number':
        control = `<input class="input" type="number" ${attrs} value="${flowAttr(value ?? '')}" />`;
        break;
      case 'select': {
        const groups = flowFieldOptionGroups(field, node);
        const current = String(value ?? '');
        const known = groups.some(group => group.options.some(option => option.value === current));
        // Um valor vindo do JSON que nao esta na lista viraria selecao vazia e
        // seria perdido no proximo change; mostra como opcao propria.
        const orphan = current && !known
          ? appText`<option value="${flowAttr(current)}" selected>${esc(current)} (outside the list)</option>`
          : '';
        // Sem valor guardado, o navegador marcaria a primeira opcao e a tela
        // mostraria uma escolha que o no nao tem. Um vazio explicito mantem a
        // exibicao honesta ate alguem escolher.
        const blank = current
          ? ''
          : appText('<option value="" selected>Select…</option>');
        const body = groups.map(group => {
          const items = group.options.map(option =>
            `<option value="${flowAttr(option.value)}" ${current === option.value ? 'selected' : ''}>${esc(option.label)}</option>`
          ).join('');
          if (!items) return '';
          return group.label ? `<optgroup label="${flowAttr(group.label)}">${items}</optgroup>` : items;
        }).join('');
        control = `<select class="input" ${attrs}>${blank}${orphan}${body || appText('<option value="">Nothing available</option>')}</select>`;
        break;
      }
      case 'textarea':
      case 'expression':
        control = `<textarea class="input ${field.kind === 'expression' ? 'workflow-expression-input' : ''}" rows="3" spellcheck="false" ${attrs}>${esc(value ?? '')}</textarea>`;
        break;
      case 'json':
        control = `<textarea class="input workflow-expression-input" rows="5" spellcheck="false" ${attrs}>${esc(value === undefined ? '' : JSON.stringify(value, null, 2))}</textarea>`;
        break;
      default:
        control = `<input class="input" type="text" ${attrs} value="${flowAttr(value ?? '')}" placeholder="${flowAttr(field.placeholder || '')}" />`;
    }
    return `
      <div class="settings-field">
        <label for="${flowAttr(id)}">${esc(field.label)}${field.required ? ' *' : ''}</label>
        ${control}
        ${errorSlot}
        ${help}
      </div>
    `;
  }

  function renderFlowInspector() {
    const inspector = document.getElementById('flow-inspector');
    if (!inspector) return;
    const node = flowEditorNodeById(state.flowEditor.selectedNodeId);
    if (!node) {
      inspector.innerHTML = appText('<div class="workflow-inspector-empty"><div class="workflow-pane-title">Properties</div><span>No node selected</span></div>');
      return;
    }
    const descriptor = flowDescriptor(node.kind, true);
    const outgoing = (state.flowEditor.flow?.edges || []).filter(edge => edge.from === node.id);
    const byId = new Map((state.flowEditor.flow?.nodes || []).map(item => [item.id, item]));
    const run = (state.flowRun?.nodes || []).find(item => item.node_id === node.id);

    inspector.innerHTML = appText`
      <div class="workflow-node-selected" style="--node-color:${flowAttr(descriptor.color)}">
        <div class="workflow-node-head workflow-inspector-head">
          <span class="workflow-node-glyph">${esc(descriptor.glyph)}</span>
          <span><strong>${esc(node.name)}</strong><span>${esc(node.kind)}</span></span>
          <button class="workflow-icon-btn" id="flow-delete-node-btn" type="button" title="Delete node" aria-label="Delete node">&times;</button>
        </div>
        <div class="workflow-inspector-form">
          <div class="settings-field">
            <label for="flow-node-name">Name</label>
            <input class="input" id="flow-node-name" value="${flowAttr(node.name)}" />
            <span class="workflow-inspector-muted">Used in expressions $node["${flowAttr(node.name)}"].</span>
          </div>
          ${descriptor.fields.filter(field => !field.advanced).map(field => flowFieldControl(node, field)).join('')}
          <details class="workflow-inspector-advanced" ${state.flowEditor.advancedOpen ? 'open' : ''}>
            <summary>Advanced</summary>
            ${descriptor.fields.filter(field => field.advanced).map(field => flowFieldControl(node, field)).join('')}
            <label class="workflow-inspector-toggle">
              <input id="flow-node-disabled" type="checkbox" ${node.disabled ? 'checked' : ''} />
              <span>Node disabled (passes input through)</span>
            </label>
            <div class="settings-field">
              <label for="flow-node-on-error">On error</label>
              <select class="input" id="flow-node-on-error">
                <option value="stop" ${node.on_error !== 'continue' ? 'selected' : ''}>Stop the run</option>
                <option value="continue" ${node.on_error === 'continue' ? 'selected' : ''}>Continue with input</option>
              </select>
            </div>
            <div class="settings-field">
              <label for="flow-node-retries">Attempts</label>
              <input class="input" id="flow-node-retries" type="number" min="1" max="10" value="${flowAttr(node.retry?.max_attempts || 1)}" />
            </div>
            <div class="settings-field">
              <label for="flow-node-parameters">Parameters (raw JSON)</label>
              <textarea class="input workflow-expression-input" id="flow-node-parameters" rows="6" spellcheck="false">${esc(JSON.stringify(node.parameters || {}, null, 2))}</textarea>
              <div class="workflow-parameter-error" id="flow-parameter-error"></div>
              <button class="action-btn" id="flow-apply-parameters-btn" type="button">Apply JSON</button>
            </div>
          </details>
          <div class="settings-field">
            <label>Outputs</label>
            <div class="workflow-node-connections">
              ${outgoing.map(edge => `
                <button class="workflow-connection-row" type="button" data-remove-edge="${flowAttr(edge.id)}">
                  <span>${esc(edge.from_port === 'main' ? '' : `${edge.from_port} -> `)}${esc(byId.get(edge.to)?.name || edge.to)}</span>
                  <span>&times;</span>
                </button>
              `).join('') || appText('<span class="workflow-inspector-muted">No connections</span>')}
            </div>
          </div>
          ${run ? appText`
            <div class="settings-field">
              <label>Last run</label>
              <div class="flow-node-run ${flowAttr(run.status)}">
                <strong>${esc(flowStatusLabel(run.status))}</strong>
                <span>${run.duration_ms} ms - ${run.attempts} tentativa${run.attempts === 1 ? '' : 's'}</span>
                ${run.error ? `<span class="flow-run-error">${esc(run.error)}</span>` : ''}
              </div>
              <pre class="flow-run-output">${esc(JSON.stringify(run.output ?? {}, null, 2))}</pre>
            </div>
          ` : ''}
        </div>
      </div>
    `;
  }

  function flowStatusLabel(status) {
    return {
      success: appText('Success'),
      failed: appText('Failed'),
      skipped: appText('Skipped'),
      disabled: appText('Disabled'),
      pending: appText('Not run'),
      running: appText('Running'),
      cancelled: appText('Canceled'),
      timed_out: appText('Timed out'),
    }[status] || String(status || '-');
  }

  function renderFlowValidation() {
    const box = document.getElementById('flow-validation');
    if (!box) return;
    const report = state.flowEditor.validation;
    if (!report || !report.issues?.length) {
      box.hidden = Boolean(!report);
      box.className = 'flow-validation ok';
      box.innerHTML = report ? appText('<span class="status-dot online"></span><span>Valid workflow</span>') : '';
      return;
    }
    box.hidden = false;
    box.className = `flow-validation ${report.valid ? 'warn' : 'error'}`;
    box.innerHTML = report.issues.map(issue => `
      <div class="flow-validation-row ${flowAttr(issue.severity)}">
        <span class="status-dot ${issue.severity === 'error' ? 'offline' : ''}"></span>
        <span>${esc(issue.message)}</span>
      </div>
    `).join('');
  }

  function renderFlowEditor() {
    if (!state.flowEditor.flow) return;
    const name = document.getElementById('flow-editor-name');
    const active = document.getElementById('flow-active-toggle');
    if (name && document.activeElement !== name) name.value = state.flowEditor.flow.name;
    if (active) active.checked = Boolean(state.flowEditor.flow.active);
    renderFlowCanvas();
    renderFlowInspector();
    renderFlowValidation();
    flowEditorSaveState();
  }

  function flowEditorAddNode(kind, position = null) {
    const descriptor = state.flowCatalog.nodes.find(item => item.kind === kind);
    if (!descriptor || !state.flowEditor.flow) return;
    const viewport = document.getElementById('flow-canvas-viewport');
    const view = state.flowEditor.viewport;
    const fallback = viewport
      ? [(viewport.clientWidth / 2 - view.x) / view.zoom - FLOW_NODE_WIDTH / 2, (viewport.clientHeight / 2 - view.y) / view.zoom - FLOW_NODE_HEIGHT / 2]
      : [320, 240];
    const [x, y] = (position || fallback).map(value => Math.max(24, Math.round(value / 20) * 20));
    const node = {
      id: flowUid(),
      name: flowUniqueNodeName(flowDescriptor(kind, true).label),
      kind: descriptor.kind,
      parameters: flowClone(descriptor.defaults || {}),
      position: { x, y },
      disabled: false,
      on_error: 'stop',
    };
    // Um no de agente ja nasce apontando para a IA ativa no resto do app.
    if (node.kind === 'agent.run') {
      Object.assign(node.parameters, flowActiveAgentSelection());
    }
    if (node.kind === 'tool.call' && !node.parameters.tool) {
      node.parameters.tool = (state.flowCatalog.tools || [])[0] || '';
    }
    // Um no MCP nasce apontando para o primeiro servidor habilitado e a
    // primeira ferramenta que ele anunciou.
    if (node.kind === 'mcp.call' && !node.parameters.server) {
      const server = flowMcpServers().find(item => item.enabled !== false);
      node.parameters.server = server?.name || '';
      node.parameters.tool = (server?.tools || [])[0]?.name || '';
    }

    const flow = state.flowEditor.flow;
    // Como no n8n: um no adicionado com outro selecionado ja entra conectado.
    const previous = flowEditorNodeById(state.flowEditor.selectedNodeId);
    flow.nodes.push(node);
    if (previous && position === null && (descriptor.inputs || []).length) {
      const port = (flowDescriptor(previous.kind).outputs || ['main'])[0];
      const free = !flow.edges.some(edge => edge.from === previous.id && edge.from_port === port);
      if (free) {
        node.position = { x: previous.position.x + 260, y: previous.position.y };
        flow.edges.push({ id: flowUid(), from: previous.id, from_port: port, to: node.id, to_port: 'main' });
      }
    }

    state.flowEditor.selectedNodeId = node.id;
    flowEditorCheckpoint();
  }

  /// Copia o no selecionado, deslocado e sem conexoes.
  function flowEditorDuplicateSelected() {
    const source = flowEditorNodeById(state.flowEditor.selectedNodeId);
    if (!source) return;
    const copy = flowClone(source);
    copy.id = flowUid();
    copy.name = flowUniqueNodeName(source.name);
    copy.position = { x: source.position.x + 40, y: source.position.y + 60 };
    state.flowEditor.flow.nodes.push(copy);
    state.flowEditor.selectedNodeId = copy.id;
    flowEditorCheckpoint();
  }

  function flowEditorConnect(sourceId, port, targetId) {
    const flow = state.flowEditor.flow;
    if (!flow || sourceId === targetId) return;
    const source = flowEditorNodeById(sourceId);
    const target = flowEditorNodeById(targetId);
    if (!source || !target) return;
    if (!(flowDescriptor(target.kind).inputs || []).length) return;
    const exists = flow.edges.some(edge =>
      edge.from === sourceId && edge.from_port === port && edge.to === targetId);
    if (!exists) {
      flow.edges.push({ id: flowUid(), from: sourceId, from_port: port, to: targetId, to_port: 'main' });
    }
    state.flowEditor.connectingFrom = null;
    flowEditorCheckpoint();
  }

  function flowEditorRemoveEdge(edgeId) {
    const flow = state.flowEditor.flow;
    if (!flow) return;
    flow.edges = flow.edges.filter(edge => edge.id !== edgeId);
    flowEditorCheckpoint();
  }

  function flowEditorDeleteSelected() {
    const node = flowEditorNodeById(state.flowEditor.selectedNodeId);
    const flow = state.flowEditor.flow;
    if (!node || !flow) return;
    flow.nodes = flow.nodes.filter(item => item.id !== node.id);
    flow.edges = flow.edges.filter(edge => edge.from !== node.id && edge.to !== node.id);
    state.flowEditor.selectedNodeId = null;
    state.flowEditor.connectingFrom = null;
    flowEditorCheckpoint();
  }

  function flowEditorUndo(direction) {
    const editor = state.flowEditor;
    const nextIndex = editor.historyIndex + direction;
    if (nextIndex < 0 || nextIndex >= editor.history.length) return;
    editor.historyIndex = nextIndex;
    editor.flow = normalizeFlowForEditor(JSON.parse(editor.history[nextIndex]));
    if (!flowEditorNodeById(editor.selectedNodeId)) editor.selectedNodeId = null;
    editor.connectingFrom = null;
    renderFlowEditor();
  }

  function flowEditorSetZoom(nextZoom, anchor = null) {
    const editor = state.flowEditor;
    const oldZoom = editor.viewport.zoom;
    const zoom = Math.min(1.65, Math.max(0.35, nextZoom));
    if (anchor) {
      const worldX = (anchor.x - editor.viewport.x) / oldZoom;
      const worldY = (anchor.y - editor.viewport.y) / oldZoom;
      editor.viewport.x = anchor.x - worldX * zoom;
      editor.viewport.y = anchor.y - worldY * zoom;
    }
    editor.viewport.zoom = zoom;
    renderFlowCanvas();
  }

  function flowEditorFitView() {
    const viewport = document.getElementById('flow-canvas-viewport');
    const nodes = state.flowEditor.flow?.nodes || [];
    if (!viewport || nodes.length === 0) {
      state.flowEditor.viewport = { x: 80, y: 80, zoom: 1 };
      renderFlowCanvas();
      return;
    }
    const minX = Math.min(...nodes.map(node => node.position.x));
    const minY = Math.min(...nodes.map(node => node.position.y));
    const maxX = Math.max(...nodes.map(node => node.position.x + FLOW_NODE_WIDTH));
    const maxY = Math.max(...nodes.map(node => node.position.y + FLOW_NODE_HEIGHT));
    const width = Math.max(FLOW_NODE_WIDTH, maxX - minX);
    const height = Math.max(FLOW_NODE_HEIGHT, maxY - minY);
    const zoom = Math.min(1.15, Math.max(0.35, Math.min((viewport.clientWidth - 100) / width, (viewport.clientHeight - 100) / height)));
    state.flowEditor.viewport = {
      zoom,
      x: (viewport.clientWidth - width * zoom) / 2 - minX * zoom,
      y: (viewport.clientHeight - height * zoom) / 2 - minY * zoom,
    };
    renderFlowCanvas();
  }

  // -- Catalogo, lista e persistencia -------------------------

  async function loadFlowCatalog() {
    try {
      const payload = await api('/flows/node-types');
      state.flowCatalog = {
        nodes: Array.isArray(payload?.nodes) ? payload.nodes : [],
        tools: Array.isArray(payload?.tools) ? payload.tools : [],
        mcp_servers: Array.isArray(payload?.mcp_servers) ? payload.mcp_servers : [],
      };
      state.flowDisplayCatalog =
        window.localizeWorkflowCatalog?.(state.flowCatalog, document.documentElement.lang)
        || state.flowCatalog;
      renderFlowPalette(document.getElementById('flow-node-search')?.value || '');
      renderMcpServers();
    } catch (error) {
      pushConsoleEntry('error', 'flows', appText`Node catalog unavailable: ${error.message}`);
    }
  }

  function renderFlowList() {
    const list = document.getElementById('flow-list');
    if (!list) return;
    if (!state.flows.length) {
      list.innerHTML = appText('<div class="flow-empty">No saved workflows yet</div>');
      return;
    }
    list.innerHTML = state.flows.map(flow => appText`
      <div class="flow-list-row ${flow.id === state.flowEditor.flow?.id ? 'current' : ''}">
        <div class="flow-list-summary">
          <strong>${esc(flow.name)}</strong>
          <span>${flow.node_count} node${flow.node_count === 1 ? '' : 's'} - ${esc((flow.trigger_kinds || []).join(', ') || appText('no trigger'))}</span>
        </div>
        <span class="flow-list-state ${flow.active ? 'active' : ''}">${flow.active ? appText('Active') : appText('Inactive')}</span>
        <button class="action-btn" type="button" data-flow-open="${flowAttr(flow.id)}">Open</button>
      </div>
    `).join('');
  }

  async function listFlows() {
    try {
      const payload = await api('/flows');
      state.flows = Array.isArray(payload?.flows) ? payload.flows : [];
      renderFlowList();
    } catch (error) {
      pushConsoleEntry('error', 'flows', error.message);
    }
  }

  async function flowEditorSave() {
    const button = document.getElementById('flow-save-btn');
    const original = button?.textContent || appText('Save');
    if (button) {
      button.disabled = true;
      button.textContent = appText('Saving...');
    }
    try {
      const payload = await api('/flows', {
        method: 'POST',
        body: JSON.stringify(state.flowEditor.flow),
      });
      state.flowEditor.flow = normalizeFlowForEditor(payload.flow);
      state.flowEditor.validation = payload.validation || null;
      state.flowEditor.savedSnapshot = flowEditorSnapshot();
      renderFlowEditor();
      pushConsoleEntry('info', 'flows', appText`Workflow saved: ${state.flowEditor.flow.name}`);
      await listFlows();
    } catch (error) {
      state.flowEditor.validation = error.payload?.validation || null;
      renderFlowEditor();
      pushConsoleEntry('error', 'flows', error.message);
      alert(appText('Could not save the workflow: ') + error.message);
    } finally {
      if (button) {
        button.disabled = false;
        button.textContent = original;
      }
    }
  }

  async function flowEditorValidate() {
    try {
      state.flowEditor.validation = await api('/flows/validate', {
        method: 'POST',
        body: JSON.stringify(state.flowEditor.flow),
      });
      renderFlowEditor();
      const report = state.flowEditor.validation;
      pushConsoleEntry(report?.valid ? 'info' : 'warn', 'flows',
        report?.valid ? appText('Valid workflow') : appText`Invalid workflow: ${report.issues.map(issue => issue.message).join('; ')}`);
    } catch (error) {
      pushConsoleEntry('error', 'flows', error.message);
    }
  }

  async function flowEditorOpen(flowId) {
    try {
      const flow = await api(`/flows/${encodeURIComponent(flowId)}`);
      state.flowRun = null;
      flowEditorLoad(flow, { saved: true });
      renderFlowList();
      await loadFlowRuns();
      pushConsoleEntry('info', 'flows', appText`Workflow opened: ${flow.name}`);
      document.getElementById('flow-builder')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
    } catch (error) {
      pushConsoleEntry('error', 'flows', error.message);
      alert(appText('Could not open the workflow: ') + error.message);
    }
  }

  async function flowEditorDelete() {
    const flow = state.flowEditor.flow;
    if (!flow?.id) return;
    if (!confirm(appText`Delete the workflow "${flow.name}" and its entire history?`)) return;
    try {
      await api(`/flows/${encodeURIComponent(flow.id)}`, { method: 'DELETE' });
      pushConsoleEntry('info', 'flows', appText`Workflow deleted: ${flow.name}`);
      state.flowRun = null;
      state.flowRuns = [];
      flowEditorNew();
      await listFlows();
      renderFlowRunHistory();
    } catch (error) {
      pushConsoleEntry('error', 'flows', error.message);
      alert(appText('Could not delete the workflow: ') + error.message);
    }
  }

  // -- Execucao -----------------------------------------------

  function flowRunPayloadInput() {
    const raw = String(document.getElementById('flow-run-payload')?.value || '').trim();
    if (!raw) return null;
    try {
      return JSON.parse(raw);
    } catch (error) {
      throw new Error(appText`Invalid test payload: ${error.message}`);
    }
  }

  async function flowEditorRun() {
    const flow = state.flowEditor.flow;
    if (!flow?.id) return;
    const button = document.getElementById('flow-run-btn');
    const original = button?.textContent || appText('Run');
    if (button) {
      button.disabled = true;
      button.textContent = appText('Running...');
    }
    try {
      const payload = flowRunPayloadInput();
      state.flowRun = await api(`/flows/${encodeURIComponent(flow.id)}/run`, {
        method: 'POST',
        body: JSON.stringify(payload === null ? {} : { payload }),
      });
      renderFlowRun();
      renderFlowEditor();
      await loadFlowRuns();
      pushConsoleEntry(
        state.flowRun.status === 'success' ? 'info' : 'error',
        'flows',
        appText`Run ${flowStatusLabel(state.flowRun.status)} in ${state.flowRun.duration_ms} ms${state.flowRun.error ? ` - ${state.flowRun.error}` : ''}`,
      );
    } catch (error) {
      pushConsoleEntry('error', 'flows', error.message);
      alert(appText('Run failed: ') + error.message);
    } finally {
      if (button) {
        button.disabled = false;
        button.textContent = original;
      }
    }
  }

  function renderFlowRun() {
    const box = document.getElementById('flow-run-result');
    if (!box) return;
    const run = state.flowRun;
    if (!run) {
      box.hidden = true;
      box.innerHTML = '';
      return;
    }
    box.hidden = false;
    const logs = run.nodes.flatMap(node => (node.logs || []).map(line => ({ node: node.node_name, line })));
    box.innerHTML = appText`
      <div class="flow-run-head ${flowAttr(run.status)}">
        <span class="status-dot ${run.status === 'success' ? 'online' : 'offline'}"></span>
        <strong>${esc(flowStatusLabel(run.status))}</strong>
        <span>${run.duration_ms} ms</span>
        <span>${esc(run.trigger)}</span>
      </div>
      ${run.error ? `<div class="flow-run-error">${esc(run.error)}</div>` : ''}
      <table class="flow-run-table">
        <thead><tr><th>Node</th><th>Status</th><th>Input</th><th>Output</th><th>Time</th></tr></thead>
        <tbody>
          ${run.nodes.map(node => `
            <tr class="${flowAttr(node.status)}">
              <td>${esc(node.node_name)}</td>
              <td>${esc(flowStatusLabel(node.status))}</td>
              <td>${node.input_count}</td>
              <td>${node.output_count}</td>
              <td>${node.duration_ms} ms</td>
            </tr>
            ${node.error ? `<tr class="flow-run-error-row"><td colspan="5">${esc(node.error)}</td></tr>` : ''}
          `).join('')}
        </tbody>
      </table>
      ${logs.length ? `
        <div class="flow-run-logs">
          <strong>Logs</strong>
          ${logs.map(entry => `<div><code>${esc(entry.node)}</code> ${esc(entry.line)}</div>`).join('')}
        </div>
      ` : ''}
      <details class="flow-run-payload-details">
        <summary>Final output (${run.output.length} item${run.output.length === 1 ? '' : 's'})</summary>
        <pre class="flow-run-output">${esc(JSON.stringify(run.output, null, 2))}</pre>
      </details>
    `;
  }

  async function loadFlowRuns() {
    const flowId = state.flowEditor.flow?.id;
    if (!flowId) {
      state.flowRuns = [];
      renderFlowRunHistory();
      return;
    }
    try {
      const payload = await api(`/flows/${encodeURIComponent(flowId)}/runs?limit=20`);
      state.flowRuns = Array.isArray(payload?.runs) ? payload.runs : [];
    } catch (error) {
      state.flowRuns = [];
      pushConsoleEntry('warn', 'flows', appText`Run history unavailable: ${error.message}`);
    }
    renderFlowRunHistory();
  }

  function renderFlowRunHistory() {
    const list = document.getElementById('flow-run-history');
    if (!list) return;
    if (!state.flowRuns.length) {
      list.innerHTML = appText('<div class="flow-empty">No runs recorded</div>');
      return;
    }
    list.innerHTML = state.flowRuns.map(run => `
      <button class="flow-run-row ${flowAttr(run.status)}" type="button" data-run-open="${flowAttr(run.id)}">
        <span class="status-dot ${run.status === 'success' ? 'online' : 'offline'}"></span>
        <span class="flow-run-row-main">
          <strong>${esc(flowStatusLabel(run.status))}</strong>
          <span>${esc(new Date(run.started_at).toLocaleString(document.documentElement.lang || 'en-US'))}</span>
        </span>
        <span>${run.duration_ms} ms</span>
        <span>${esc(run.trigger)}</span>
      </button>
    `).join('');
  }

  async function openFlowRun(runId) {
    try {
      state.flowRun = await api(`/flows/runs/${encodeURIComponent(runId)}`);
      renderFlowRun();
      renderFlowEditor();
    } catch (error) {
      pushConsoleEntry('error', 'flows', error.message);
    }
  }

  // -- Servidores MCP -----------------------------------------
  // O no `mcp.call` so lista ferramentas de servidores que ja foram sondados:
  // e a sondagem que sobe o processo, faz o handshake e le `tools/list`.

  function renderMcpServers() {
    const list = document.getElementById('mcp-server-list');
    if (!list) return;
    const servers = flowMcpServers();
    if (!servers.length) {
      list.innerHTML = appText('<div class="flow-empty">No MCP servers configured</div>');
      return;
    }
    list.innerHTML = servers.map(server => {
      const toolCount = (server.tools || []).length;
      const state_ = server.enabled === false
        ? { cls: '', text: appText('Disabled') }
        : toolCount
          ? { cls: 'active', text: appText`${toolCount} tool${toolCount === 1 ? '' : 's'}` }
          : { cls: '', text: appText('Not checked') };
      return appText`
        <div class="flow-list-row">
          <div class="flow-list-summary">
            <strong>${esc(server.name)}</strong>
            <span>${esc([server.command, ...(server.args || [])].join(' '))}</span>
          </div>
          <span class="flow-list-state ${state_.cls}">${esc(state_.text)}</span>
          <button class="action-btn" type="button" data-mcp-probe="${flowAttr(server.name)}">Test</button>
          <button class="action-btn danger" type="button" data-mcp-delete="${flowAttr(server.name)}">Remove</button>
        </div>
      `;
    }).join('');
  }

  function mcpFormValues() {
    const read = id => String(document.getElementById(id)?.value || '').trim();
    const name = read('mcp-server-name');
    const command = read('mcp-server-command');
    if (!name || !command) {
      throw new Error(appText('Enter at least a name and command for the server.'));
    }

    // Argumentos um por linha: evita ter de lidar com aspas e espacos.
    const args = read('mcp-server-args').split('\n').map(line => line.trim()).filter(Boolean);

    // Ambiente no formato CHAVE=valor, um por linha.
    const env = {};
    read('mcp-server-env').split('\n').forEach(line => {
      const trimmed = line.trim();
      if (!trimmed) return;
      const at = trimmed.indexOf('=');
      if (at <= 0) return;
      env[trimmed.slice(0, at).trim()] = trimmed.slice(at + 1).trim();
    });

    return { name, command, args, env, enabled: true };
  }

  async function saveMcpServer() {
    const button = document.getElementById('mcp-server-save-btn');
    if (button) button.disabled = true;
    try {
      const server = mcpFormValues();
      await api('/flows/mcp/servers', { method: 'POST', body: JSON.stringify(server) });
      ['mcp-server-name', 'mcp-server-command', 'mcp-server-args', 'mcp-server-env']
        .forEach(id => { const el = document.getElementById(id); if (el) el.value = ''; });
      pushConsoleEntry('info', 'mcp', appText`MCP server saved: ${server.name}`);
      await loadFlowCatalog();
      // Sonda logo em seguida: sem as ferramentas o no `mcp.call` fica sem lista.
      await probeMcpServer(server.name);
    } catch (error) {
      pushConsoleEntry('error', 'mcp', error.message);
      alert(appText('Could not save the MCP server: ') + error.message);
    } finally {
      if (button) button.disabled = false;
    }
  }

  async function probeMcpServer(name) {
    const box = document.getElementById('mcp-server-status');
    if (box) {
      box.hidden = false;
      box.className = 'flow-validation';
      box.textContent = appText`Connecting to ${name}...`;
    }
    try {
      const status = await api(`/flows/mcp/servers/${encodeURIComponent(name)}/probe`, { method: 'POST' });
      if (box) {
        box.className = 'flow-validation ok';
        box.innerHTML = appText`<span class="status-dot online"></span><span>${esc(name)}: ${(status.tools || []).length} tool(s) — ${esc((status.tools || []).map(t => t.name).join(', ') || appText('none'))}</span>`;
      }
      pushConsoleEntry('info', 'mcp', `${name}: ${(status.tools || []).length} ferramenta(s)`);
      await loadFlowCatalog();
      renderFlowEditor();
    } catch (error) {
      const detail = error.payload?.error || error.message;
      if (box) {
        box.className = 'flow-validation error';
        box.innerHTML = `<span class="status-dot offline"></span><span>${esc(name)}: ${esc(detail)}</span>`;
      }
      pushConsoleEntry('error', 'mcp', `${name}: ${detail}`);
    }
  }

  async function deleteMcpServer(name) {
    if (!confirm(appText`Remove the MCP server "${name}"?`)) return;
    try {
      await api(`/flows/mcp/servers/${encodeURIComponent(name)}`, { method: 'DELETE' });
      pushConsoleEntry('info', 'mcp', appText`MCP server removed: ${name}`);
      await loadFlowCatalog();
    } catch (error) {
      pushConsoleEntry('error', 'mcp', error.message);
      alert(appText('Could not remove the MCP server: ') + error.message);
    }
  }

  // -- Import / export ----------------------------------------

  function flowEditorExport() {
    const flow = state.flowEditor.flow;
    if (!flow) return;
    const blob = new Blob([JSON.stringify(flow, null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = `${String(flow.name || 'fluxo').replace(/[^a-z0-9_-]+/gi, '-').toLowerCase()}.mlxflow.json`;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);
  }

  /// Um JSON com `connections` e `nodes[].type` veio do n8n; qualquer outro e
  /// tratado como formato nativo.
  function looksLikeN8nWorkflow(value) {
    if (!value || typeof value !== 'object') return false;
    if (value.schema === 'mlxflow.v1') return false;
    if (Array.isArray(value.edges)) return false;
    return Boolean(value.connections) || (Array.isArray(value.nodes) && value.nodes.some(node => typeof node?.type === 'string'));
  }

  async function flowEditorImportFile(file) {
    if (!file) return;
    const text = await file.text();
    let parsed;
    try {
      parsed = JSON.parse(text);
    } catch (error) {
      alert(appText('Invalid JSON: ') + error.message);
      return;
    }

    if (!looksLikeN8nWorkflow(parsed)) {
      state.flowRun = null;
      // Um fluxo importado vira um fluxo novo: o id do arquivo nao vale aqui.
      parsed.id = '';
      flowEditorLoad(parsed, { saved: false });
      pushConsoleEntry('info', 'flows', appText`Workflow imported: ${file.name}`);
      return;
    }

    try {
      const payload = await api('/flows/import/n8n', {
        method: 'POST',
        body: JSON.stringify(parsed),
      });
      state.flowRun = null;
      flowEditorLoad(payload.flow, { saved: false });
      state.flowEditor.validation = payload.validation || null;
      renderFlowEditor();
      const warnings = payload.warnings || [];
      pushConsoleEntry(warnings.length ? 'warn' : 'info', 'flows',
        appText`n8n workflow converted: ${payload.flow.nodes.length} nodes${warnings.length ? appText`, ${warnings.length} warning(s)` : ''}`);
      warnings.forEach(warning => pushConsoleEntry('warn', 'flows', warning));
      if (warnings.length) {
        alert(appText`Workflow converted with ${warnings.length} warning(s):\n\n${warnings.join('\n')}`);
      }
    } catch (error) {
      pushConsoleEntry('error', 'flows', error.message);
      alert(appText('Could not convert the n8n workflow: ') + error.message);
    }
  }

  // -- Eventos ------------------------------------------------

  function flowEditorPointerMove(event) {
    const drag = state.flowEditor.drag;
    if (!drag) return;
    if (drag.type === 'link') {
      // Só marca que houve arrasto; a linha guia sai do proprio destaque da porta.
      if (Math.abs(event.clientX - drag.clientX) > 4 || Math.abs(event.clientY - drag.clientY) > 4) {
        drag.moved = true;
      }
      return;
    }
    if (drag.type === 'node') {
      const node = flowEditorNodeById(drag.nodeId);
      if (!node) return;
      const dx = (event.clientX - drag.clientX) / state.flowEditor.viewport.zoom;
      const dy = (event.clientY - drag.clientY) / state.flowEditor.viewport.zoom;
      node.position = { x: Math.round((drag.x + dx) / 10) * 10, y: Math.round((drag.y + dy) / 10) * 10 };
      drag.moved = Math.abs(dx) > 2 || Math.abs(dy) > 2;
      renderFlowCanvas();
      return;
    }
    if (drag.type === 'pan') {
      state.flowEditor.viewport.x = drag.x + event.clientX - drag.clientX;
      state.flowEditor.viewport.y = drag.y + event.clientY - drag.clientY;
      document.getElementById('flow-canvas-viewport')?.classList.add('panning');
      renderFlowCanvas();
    }
  }

  function flowEditorPointerUp() {
    const drag = state.flowEditor.drag;
    // A ligacao e resolvida pelo `pointerup` da camada de nos, que sabe onde
    // soltou; aqui so limpamos se soltou fora do canvas.
    if (drag?.type === 'link') {
      state.flowEditor.drag = null;
      if (drag.moved) {
        state.flowEditor.connectingFrom = null;
        renderFlowCanvas();
      }
      return;
    }
    state.flowEditor.drag = null;
    document.getElementById('flow-canvas-viewport')?.classList.remove('panning');
    if (drag?.type === 'node' && drag.moved) flowEditorCheckpoint();
  }

  function flowApplyFieldChange(node, target) {
    const key = target.dataset.fieldKey;
    if (!key) return false;
    const kind = target.dataset.fieldKind;
    if (kind === 'boolean') {
      node.parameters[key] = target.checked;
      return true;
    }
    if (kind === 'number') {
      const parsed = Number(target.value);
      node.parameters[key] = Number.isFinite(parsed) ? parsed : 0;
      return true;
    }
    if (kind === 'json') {
      const raw = String(target.value || '').trim();
      const errorBox = [...document.querySelectorAll('[data-field-error]')]
        .find(box => box.dataset.fieldError === key);
      if (!raw) {
        delete node.parameters[key];
        if (errorBox) errorBox.textContent = '';
        return true;
      }
      try {
        node.parameters[key] = JSON.parse(raw);
        if (errorBox) errorBox.textContent = '';
        return true;
      } catch (error) {
        // Nao aplica o valor invalido, mas deixa o texto digitado na tela para
        // o usuario corrigir em vez de perder o que escreveu.
        if (errorBox) errorBox.textContent = error.message;
        return false;
      }
    }
    node.parameters[key] = target.value;
    return true;
  }

  function initFlowEditorEvents() {
    const editor = state.flowEditor;
    if (editor.initialized) return;
    editor.initialized = true;
    const palette = document.getElementById('flow-node-palette');
    const nodes = document.getElementById('flow-nodes');
    const viewport = document.getElementById('flow-canvas-viewport');
    const inspector = document.getElementById('flow-inspector');

    palette?.addEventListener('click', event => {
      const item = event.target.closest('[data-flow-node-kind]');
      if (item) flowEditorAddNode(item.dataset.flowNodeKind);
    });
    palette?.addEventListener('dragstart', event => {
      const item = event.target.closest('[data-flow-node-kind]');
      if (item) event.dataTransfer?.setData('text/x-mlx-flow-node', item.dataset.flowNodeKind);
    });
    viewport?.addEventListener('dragover', event => event.preventDefault());
    viewport?.addEventListener('drop', event => {
      event.preventDefault();
      const kind = event.dataTransfer?.getData('text/x-mlx-flow-node');
      if (!kind) return;
      const rect = viewport.getBoundingClientRect();
      const view = editor.viewport;
      flowEditorAddNode(kind, [
        (event.clientX - rect.left - view.x) / view.zoom - FLOW_NODE_WIDTH / 2,
        (event.clientY - rect.top - view.y) / view.zoom - FLOW_NODE_HEIGHT / 2,
      ]);
    });
    nodes?.addEventListener('click', event => {
      const port = event.target.closest('[data-port]');
      if (port) {
        event.stopPropagation();
        // A saida ja foi tratada no par pointerdown/pointerup, que distingue
        // clique de arrasto; aqui so falta fechar a ligacao na entrada.
        if (port.dataset.port === 'input' && editor.connectingFrom) {
          flowEditorConnect(editor.connectingFrom.nodeId, editor.connectingFrom.port, port.dataset.nodeId);
        }
        return;
      }
      const node = event.target.closest('.workflow-node');
      if (node) {
        editor.selectedNodeId = node.dataset.nodeId;
        renderFlowEditor();
      }
    });
    // Arrastar da porta de saida ate a de entrada, como no n8n. O clique
    // simples continua funcionando: `pointerup` sem arrasto nao conecta nada e
    // o handler de `click` assume.
    nodes?.addEventListener('pointerdown', event => {
      const port = event.target.closest('[data-port="output"]');
      if (event.button !== 0 || !port) return;
      event.preventDefault();
      event.stopPropagation();
      const candidate = { nodeId: port.dataset.nodeId, port: port.dataset.portName || 'main' };
      const wasArmed = editor.connectingFrom?.nodeId === candidate.nodeId
        && editor.connectingFrom?.port === candidate.port;
      editor.connectingFrom = candidate;
      editor.drag = { type: 'link', clientX: event.clientX, clientY: event.clientY, moved: false, wasArmed };
      // Destaca a porta sem re-renderizar: o canvas precisa ficar estavel ate o
      // `pointerup`, senao o elemento sob o cursor e trocado no meio do arrasto.
      nodes.querySelectorAll('.workflow-node-port.output.connecting')
        .forEach(item => item.classList.remove('connecting'));
      port.classList.add('connecting');
    });

    nodes?.addEventListener('pointerup', event => {
      if (editor.drag?.type !== 'link') return;
      const { moved, wasArmed } = editor.drag;
      editor.drag = null;

      if (!moved) {
        // Clique simples: arma a porta, ou desarma se ja estava armada. O
        // segundo clique, na porta de entrada, fecha a ligacao.
        if (wasArmed) editor.connectingFrom = null;
        renderFlowCanvas();
        return;
      }

      const target = event.target.closest('[data-port="input"]') || event.target.closest('.workflow-node');
      const targetId = target?.dataset.nodeId;
      if (targetId && editor.connectingFrom) {
        flowEditorConnect(editor.connectingFrom.nodeId, editor.connectingFrom.port, targetId);
        return;
      }
      editor.connectingFrom = null;
      renderFlowCanvas();
    });

    nodes?.addEventListener('pointerdown', event => {
      if (event.button !== 0 || event.target.closest('[data-port]')) return;
      const element = event.target.closest('.workflow-node');
      const node = flowEditorNodeById(element?.dataset.nodeId);
      if (!node) return;
      event.preventDefault();
      editor.selectedNodeId = node.id;
      editor.drag = { type: 'node', nodeId: node.id, clientX: event.clientX, clientY: event.clientY, x: node.position.x, y: node.position.y, moved: false };
      nodes.querySelectorAll('.workflow-node').forEach(item => item.classList.toggle('selected', item.dataset.nodeId === node.id));
      renderFlowInspector();
      flowEditorSaveState();
    });
    viewport?.addEventListener('pointerdown', event => {
      if (event.button !== 0 || event.target.closest('.workflow-node') || event.target.closest('.workflow-canvas-controls') || event.target.closest('.workflow-connection-group')) return;
      editor.selectedNodeId = null;
      editor.connectingFrom = null;
      editor.drag = { type: 'pan', clientX: event.clientX, clientY: event.clientY, x: editor.viewport.x, y: editor.viewport.y };
      renderFlowEditor();
    });
    viewport?.addEventListener('wheel', event => {
      event.preventDefault();
      const rect = viewport.getBoundingClientRect();
      flowEditorSetZoom(editor.viewport.zoom * (event.deltaY < 0 ? 1.1 : 0.9), { x: event.clientX - rect.left, y: event.clientY - rect.top });
    }, { passive: false });
    document.getElementById('flow-connections')?.addEventListener('click', event => {
      const group = event.target.closest('[data-edge-id]');
      if (group) flowEditorRemoveEdge(group.dataset.edgeId);
    });
    // O inspetor e re-renderizado a cada alteracao; sem isso a secao Avancado
    // fecharia sozinha no meio da edicao.
    inspector?.addEventListener('toggle', event => {
      if (event.target.classList?.contains('workflow-inspector-advanced')) {
        editor.advancedOpen = event.target.open;
      }
    }, true);

    inspector?.addEventListener('change', event => {
      const node = flowEditorNodeById(editor.selectedNodeId);
      if (!node) return;
      const target = event.target;
      if (target.id === 'flow-node-name') {
        node.name = flowUniqueNodeName(String(target.value || '').trim() || node.name, node.id);
        flowEditorCheckpoint();
        return;
      }
      if (target.id === 'flow-node-disabled') {
        node.disabled = target.checked;
        flowEditorCheckpoint();
        return;
      }
      if (target.id === 'flow-node-on-error') {
        node.on_error = target.value === 'continue' ? 'continue' : 'stop';
        flowEditorCheckpoint();
        return;
      }
      if (target.id === 'flow-node-retries') {
        const attempts = Math.min(10, Math.max(1, Number(target.value) || 1));
        node.retry = attempts > 1 ? { max_attempts: attempts, delay_ms: 500 } : undefined;
        flowEditorCheckpoint();
        return;
      }
      if (target.dataset.fieldKey && flowApplyFieldChange(node, target)) {
        flowSyncAgentSelection(node, target.dataset.fieldKey);
        flowEditorCheckpoint();
      }
    });
    inspector?.addEventListener('click', event => {
      if (event.target.closest('#flow-delete-node-btn')) {
        flowEditorDeleteSelected();
        return;
      }
      const remove = event.target.closest('[data-remove-edge]');
      if (remove) {
        flowEditorRemoveEdge(remove.dataset.removeEdge);
        return;
      }
      if (event.target.closest('#flow-apply-parameters-btn')) {
        const node = flowEditorNodeById(editor.selectedNodeId);
        const input = document.getElementById('flow-node-parameters');
        const errorBox = document.getElementById('flow-parameter-error');
        if (!node || !input) return;
        try {
          const parameters = JSON.parse(input.value);
          if (!parameters || typeof parameters !== 'object' || Array.isArray(parameters)) throw new Error(appText('Use a JSON object.'));
          node.parameters = parameters;
          if (errorBox) errorBox.textContent = '';
          flowEditorCheckpoint();
        } catch (error) {
          if (errorBox) errorBox.textContent = error.message;
        }
      }
    });
    document.addEventListener('pointermove', flowEditorPointerMove);
    document.addEventListener('pointerup', flowEditorPointerUp);
    document.addEventListener('keydown', event => {
      if (state.activePanel !== 'workflows' || ['INPUT', 'TEXTAREA', 'SELECT'].includes(document.activeElement?.tagName)) return;
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'z') {
        event.preventDefault();
        flowEditorUndo(event.shiftKey ? 1 : -1);
      } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'y') {
        event.preventDefault();
        flowEditorUndo(1);
      } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'd') {
        event.preventDefault();
        flowEditorDuplicateSelected();
      } else if (event.key === 'Delete' || event.key === 'Backspace') {
        event.preventDefault();
        flowEditorDeleteSelected();
      } else if (event.key === 'Escape') {
        editor.connectingFrom = null;
        renderFlowCanvas();
      }
    });
  }

  async function initFlowsPanel() {
    initFlowEditorEvents();
    if (!state.flowCatalog.nodes.length) await loadFlowCatalog();
    // Os seletores de provedor e modelo do no `agent.run` leem o mesmo estado
    // que a aba Agent, entao ele precisa estar carregado antes de renderizar.
    try {
      if (!state.modelsLoaded) await loadModels();
      if (!state.agentConfig) await loadAgentConfig();
      buildAgentProviderOptions();
    } catch (error) {
      pushConsoleEntry('warn', 'flows', appText`Model list unavailable: ${error.message}`);
    }
    renderFlowPalette(document.getElementById('flow-node-search')?.value || '');
    if (!state.flowEditor.flow) flowEditorNew();
    else renderFlowEditor();
    await listFlows();
    await loadFlowRuns();
    renderFlowRun();
  }

  // -- Tab Navigation -----------------------------------------
  const sectionsDisclosure = document.getElementById('sections-disclosure');
  const sectionsToggle = document.getElementById('sections-toggle');
  const sectionsMenu = document.getElementById('more-sections');
  sectionsToggle.dataset.compactLabel = appText('More');
  const sectionButtons = [...sectionsMenu.querySelectorAll('[data-panel]')];
  const navigationButtons = document.querySelectorAll('.tab-bar [data-panel]');

  function showMoreSections(open) {
    sectionsToggle.setAttribute('aria-expanded', String(open));
    sectionsMenu.hidden = !open;
  }

  sectionsToggle.addEventListener('click', () => showMoreSections(sectionsMenu.hidden));
  sectionsDisclosure.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && !sectionsMenu.hidden) {
      event.preventDefault();
      showMoreSections(false);
      sectionsToggle.focus();
      return;
    }
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    event.preventDefault();
    const direction = event.key === 'ArrowDown' ? 1 : -1;
    const index = sectionButtons.indexOf(document.activeElement);
    showMoreSections(true);
    if (index === -1) {
      sectionButtons.at(direction > 0 ? 0 : -1).focus();
    } else {
      sectionButtons[(index + direction + sectionButtons.length) % sectionButtons.length].focus();
    }
  });
  sectionsDisclosure.addEventListener('focusout', (event) => {
    if (event.relatedTarget && !sectionsDisclosure.contains(event.relatedTarget)) showMoreSections(false);
  });
  document.addEventListener('click', (event) => {
    if (!sectionsMenu.hidden && !sectionsDisclosure.contains(event.target)) showMoreSections(false);
  }, true);

  function switchTab(target) {
    const tab = document.querySelector(`[data-panel="${target}"]`);
    const panel = document.getElementById(`panel-${target}`);
    if (!tab || !panel) return;
    const menuHadFocus = sectionsMenu.contains(document.activeElement);
    const previous = document.querySelector('.tab-bar > .active, #sections-toggle.active');
    const origin = previous?.getBoundingClientRect();
    state.activePanel = target;
    navigationButtons.forEach(button => {
      button.classList.toggle('active', button === tab);
      if (button === tab) button.setAttribute('aria-current', 'page');
      else button.removeAttribute('aria-current');
    });
    document.querySelectorAll('.panel').forEach(item => item.classList.toggle('active', item === panel));
    const secondary = sectionsMenu.contains(tab);
    const label = secondary ? tab.querySelector('.section-label').textContent : appText('More');
    document.getElementById('sections-toggle-label').textContent = label;
    sectionsToggle.classList.toggle('active', secondary);
    sectionsToggle.setAttribute('aria-label', secondary ? appText`${label}, more sections` : appText('More sections'));
    showMoreSections(false);
    showModelMenu(false);
    if (menuHadFocus) (secondary ? sectionsToggle : tab).focus();
    syncShellLayout(target);
    const active = secondary ? sectionsToggle : tab;
    if (previous !== active && origin) {
      const rect = active.getBoundingClientRect();
      const marker = document.getElementById('nav-marker');
      if (marker) active.append(marker);
      if (marker?.animate && rect.width && document.documentElement.dataset.motion === 'on') {
        marker.getAnimations().forEach(animation => animation.cancel());
        marker.animate([
          { transform: `translateX(${origin.x - rect.x}px) scaleX(${origin.width / rect.width})` },
          { transform: 'none' },
        ], { duration: 320, easing: 'cubic-bezier(.18,.86,.26,1)' });
      }
    }
    renderModelPicker();
    updateSelectedRuntimeStatus();

    if (target === 'discover') {
      showLibrarySection();
      void loadDownloads();
    }
    if (target === 'agent') {
      if (state.currentSessionId && renderedAgentSession !== state.currentSessionId) void loadAgentConversation(state.currentSessionId);
      ensureAgentCompatibleModel();
      updateAgentWorkspaceSummary();
    }
    if (target === 'workflows') void initFlowsPanel();
    if (target === 'engines') window.openEngines?.(nativeInvoke);
    else window.closeEngines?.();
    if (target === 'monitor') window.openMonitor?.(api, state.daemonUrl);
    else window.closeMonitor?.();
    if (target === 'notes-tasks') window.openNotesTasks(document.getElementById('notes-tasks-root'), api, state.daemonUrl);
    if (target === 'console') void loadConsoleSnapshot();
    if (target === 'settings') void loadStrataRuntime();
  }

  navigationButtons.forEach(tab => tab.addEventListener('click', () => switchTab(tab.dataset.panel)));

  const historyToggle = document.getElementById('agent-history-toggle');
  const historyRail = document.getElementById('agent-history-rail');
  const compactHistory = window.matchMedia?.('(max-width: 1040px)');
  let historyPreference = readStorage('mlxPilotAgentHistory');
  function updateHistoryVisibility() {
    if (!historyRail || !historyToggle) return;
    const expanded = historyPreference ? historyPreference === 'open' : !compactHistory?.matches;
    historyRail.hidden = !expanded;
    historyToggle.setAttribute('aria-expanded', String(expanded));
    const label = expanded ? appText('Collapse history') : appText('Show history');
    historyToggle.title = label;
    historyToggle.setAttribute('aria-label', label);
  }
  historyToggle?.addEventListener('click', () => {
    historyPreference = historyRail.hidden ? 'open' : 'closed';
    try { localStorage.setItem('mlxPilotAgentHistory', historyPreference); } catch {}
    updateHistoryVisibility();
    if (historyPreference === 'open') historyRail.querySelector('.agent-session-item.active, .agent-session-item')?.focus();
  });
  compactHistory?.addEventListener('change', updateHistoryVisibility);
  updateHistoryVisibility();

  document.getElementById('agent-model-control')?.addEventListener('click', event => {
    event.stopPropagation();
    const trigger = document.getElementById('model-trigger');
    trigger?.click();
    trigger?.focus();
  });
  document.getElementById('agent-policy-control')?.addEventListener('click', () => {
    document.getElementById('agent-tab-config')?.click();
    document.querySelector('.agent-config-tab[data-config-section="runtime"]')?.click();
    (document.querySelector('input[name="exec"]:checked') || document.querySelector('input[name="exec"]:enabled'))?.focus();
  });
  document.querySelector('.agent-desk-tabs')?.addEventListener('keydown', event => {
    if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return;
    event.preventDefault();
    const tabs = Array.from(event.currentTarget.querySelectorAll('[role="tab"]'));
    const selected = tabs.indexOf(event.target);
    const index = event.key === 'Home' ? 0 : event.key === 'End' ? tabs.length - 1
      : (selected + (event.key === 'ArrowLeft' ? -1 : 1) + tabs.length) % tabs.length;
    tabs[index].click();
    tabs[index].focus();
  });
  document.querySelectorAll('.agent-view-tab').forEach(tab => {
    tab.addEventListener('click', () => {
      document.querySelectorAll('.agent-view-tab').forEach(t => {
        t.classList.remove('active');
        t.setAttribute('aria-selected', 'false');
        t.tabIndex = -1;
      });
      tab.tabIndex = 0;
      if (historyToggle) historyToggle.hidden = tab.dataset.agentView === 'config';
      document.querySelectorAll('.agent-view').forEach(view => {
        view.classList.remove('active');
        view.style.display = 'none';
      });
      tab.classList.add('active');
      tab.setAttribute('aria-selected', 'true');
      const view = document.getElementById(`agent-view-${tab.dataset.agentView}`);
      if (view) {
        view.classList.add('active');
        view.style.display = 'block';
      }
      if (tab.dataset.agentView === 'config') loadAudit();
      updateAgentWorkspaceSummary();
    });
  });

  // -- Config Sub-tabs ----------------------------------------
  document.querySelectorAll('.agent-config-tab').forEach(tab => {
    tab.addEventListener('click', () => {
      document.querySelectorAll('.agent-config-tab').forEach(t => {
        t.classList.remove('active');
        t.setAttribute('aria-selected', 'false');
      });
      document.querySelectorAll('.agent-config-pane').forEach(p => p.classList.remove('active'));
      tab.classList.add('active');
      tab.setAttribute('aria-selected', 'true');
      const pane = document.querySelector(`[data-config-pane="${tab.dataset.configSection}"]`);
      if (pane) pane.classList.add('active');
      if (tab.dataset.configSection === 'integrations') void openChannelPanel();
      if (tab.dataset.configSection === 'observability') loadAudit();
    });
  });

  // -- Model Picker -------------------------------------------
  const modelTrigger = document.getElementById('model-trigger');
  const modelMenu = document.getElementById('model-menu');
  const modelPicker = document.getElementById('model-picker');

  function showModelMenu(open) {
    modelMenu.classList.toggle('hidden', !open);
    modelTrigger.setAttribute('aria-expanded', String(open));
    if (open) showMoreSections(false);
  }

  modelTrigger.addEventListener('click', () => showModelMenu(modelMenu.classList.contains('hidden')));
  modelPicker.addEventListener('keydown', event => {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    event.preventDefault();
    showModelMenu(true);
    const items = [...modelMenu.querySelectorAll('button')];
    const index = items.indexOf(document.activeElement);
    const step = event.key === 'ArrowDown' ? 1 : -1;
    const next = index === -1 ? (step > 0 ? 0 : -1) : (index + step) % items.length;
    items.at(next)?.focus();
  });
  modelPicker.addEventListener('focusout', event => {
    if (event.relatedTarget && !modelPicker.contains(event.relatedTarget)) showModelMenu(false);
  });
  document.addEventListener('click', event => {
    if (!modelPicker.contains(event.target)) showModelMenu(false);
  }, true);

  // -- Discover Sub-tabs --------------------------------------
  const catalogSearch = document.getElementById('catalog-search');
  const libraryDensity = document.getElementById('library-density');
  const libraryTabs = [...document.querySelectorAll('.discover-tab')];

  function showLibrarySection() {
    libraryDensity.disabled = state.activeDiscoverTab === 'engines';
    if (state.activeDiscoverTab === 'installed') return showInstalledModels();
    if (state.activeDiscoverTab === 'engines') return void loadEngines();
    const query = catalogSearch.value.trim() || 'llama';
    if (lastQuery.toLowerCase() !== query.toLowerCase()) void searchCatalog(query);
  }

  libraryTabs.forEach((tab, index) => {
    tab.addEventListener('click', () => {
      state.activeDiscoverTab = tab.dataset.dtab;
      for (const item of libraryTabs) {
        const selected = item === tab;
        item.classList.toggle('active', selected);
        item.setAttribute('aria-selected', String(selected));
        item.tabIndex = selected ? 0 : -1;
        document.getElementById(item.getAttribute('aria-controls')).hidden = !selected;
      }
      showLibrarySection();
    });
    tab.addEventListener('keydown', event => {
      const n = libraryTabs.length;
      const target = { Home: 0, End: n - 1, ArrowLeft: (index + n - 1) % n, ArrowRight: (index + 1) % n }[event.key];
      if (target === undefined) return;
      event.preventDefault();
      libraryTabs[target].click();
      libraryTabs[target].focus();
    });
  });

  function setLibraryDensity(compact) {
    libraryDensity.setAttribute('aria-pressed', String(compact));
    document.getElementById('panel-discover').classList.toggle('library-compact', compact);
  }
  setLibraryDensity(readStorage('mlxPilotCompactLibrary') === 'true');
  libraryDensity.addEventListener('click', () => {
    const compact = libraryDensity.getAttribute('aria-pressed') !== 'true';
    setLibraryDensity(compact);
    try { localStorage.setItem('mlxPilotCompactLibrary', String(compact)); } catch {}
  });
  document.getElementById('installed-search').addEventListener('input', renderInstalledModels);
  document.getElementById('installed-filter').addEventListener('change', renderInstalledModels);
  document.getElementById('refresh-installed').addEventListener('click', () => {
    invalidateModels();
    refreshModelsInBackground();
  });

  let searchTimeout;
  document.querySelector('.catalog-retry').addEventListener('click', () => {
    clearTimeout(searchTimeout);
    catalogSearch.focus();
    void searchCatalog(catalogSearch.value.trim() || 'llama');
  });
  document.getElementById('catalog-local').addEventListener('click', () => {
    document.getElementById('tab-installed').click();
    document.getElementById('installed-search').focus();
  });
  document.getElementById('catalog-sort').addEventListener('change', renderCatalog);
  document.querySelectorAll('[data-family]').forEach(button => button.addEventListener('click', () => {
    clearTimeout(searchTimeout);
    catalogSearch.value = button.textContent.trim();
    void searchCatalog(button.dataset.family);
  }));
  catalogSearch.addEventListener('input', () => {
    clearTimeout(searchTimeout);
    searchTimeout = setTimeout(() => searchCatalog(catalogSearch.value.trim() || 'llama'), 500);
  });
  catalogSearch.addEventListener('keydown', event => {
    if (event.key !== 'Enter' || event.isComposing) return;
    clearTimeout(searchTimeout);
    void searchCatalog(catalogSearch.value.trim() || 'llama');
  });

  function enabledNames(items, key = 'name') {
    return (Array.isArray(items) ? items : [])
      .filter(item => item?.enabled !== false && item?.active !== false)
      .map(item => item?.[key] || item?.id || item?.plugin_id || item?.name)
      .filter(Boolean);
  }

  function disabledNames(items, key = 'name') {
    return (Array.isArray(items) ? items : [])
      .filter(item => item?.enabled === false || item?.active === false)
      .map(item => item?.[key] || item?.id || item?.plugin_id || item?.name)
      .filter(Boolean);
  }

  async function loadAgentShortcutSnapshot() {
    const read = async (path, fallback) => {
      try { return await api(path); } catch { return fallback; }
    };
    const [config, tools, channels, audit, plugins, skills] = await Promise.all([
      read('/agent/config', state.agentConfig || {}),
      read('/agent/tools', state.tools || []),
      read('/agent/channels', state.channels || []),
      read('/agent/audit?limit=30', { entries: state.auditEntries || [] }),
      read('/agent/plugins', state.plugins || []),
      read('/agent/skills/check', { skills: state.skills || [] }),
    ]);
    return {
      config: config || {},
      tools: Array.isArray(tools) ? tools : [],
      channels: Array.isArray(channels) ? channels : [],
      auditEntries: Array.isArray(audit?.entries) ? audit.entries : [],
      plugins: Array.isArray(plugins) ? plugins : [],
      skills: Array.isArray(skills?.skills) ? skills.skills : [],
    };
  }

  function channelActionItems(channels) {
    const actions = [];
    (Array.isArray(channels) ? channels : []).forEach(channel => {
      const id = channel.channel_id || channel.id || channel.name || 'channel';
      const accounts = Array.isArray(channel.accounts) ? channel.accounts : [];
      if (!accounts.length) {
        actions.push(appText`${id}: no account configured`);
        return;
      }
      accounts.forEach(account => {
        const accountId = account.account_id || account.id || 'default';
        const connected = account.status === 'connected' || account.enabled === true;
        if (!connected) actions.push(appText`${id}/${accountId}: disconnected`);
      });
    });
    return actions;
  }

  function riskyAuditItems(entries) {
    return (Array.isArray(entries) ? entries : []).filter(entry => {
      const text = `${entry.status || ''} ${entry.event_type || ''} ${entry.summary || ''}`.toLowerCase();
      return /denied|failed|error|panic|block|risco|falha|negad/.test(text);
    });
  }

  function formatBulletList(items, emptyText) {
    return items.length ? items.map(item => `- ${item}`).join('\n') : `- ${emptyText}`;
  }

  function buildAgentShortcutResponse(kind, snapshot) {
    const cfg = snapshot.config || {};
    const agentCfg = cfg.agent || cfg;
    const provider = agentCfg.provider || state.agentConfig?.provider || 'ollama';
    const model = activeAgentModelId() || agentCfg.model_id || agentCfg.model || '-';
    const execution = agentCfg.execution_mode || 'full';
    const approval = agentCfg.approval_mode || 'ask';
    const enabledTools = enabledNames(snapshot.tools);
    const disabledTools = disabledNames(snapshot.tools);
    const activePlugins = enabledNames(snapshot.plugins, 'id');
    const inactivePlugins = disabledNames(snapshot.plugins, 'id');
    const activeSkills = enabledNames(snapshot.skills);
    const inactiveSkills = disabledNames(snapshot.skills);

    if (kind === 'runtime') {
      const suggestions = [];
      if (!enabledTools.includes('exec')) suggestions.push(appText('`exec` is disabled. Enable it only when you need to run commands.'));
      if (!enabledTools.includes('grep')) suggestions.push(appText('Enable `grep` for more precise code audits.'));
      if (approval === 'deny') suggestions.push(appText('The `deny` policy blocks actions. Use `ask` to review actions before they run.'));
      if (!suggestions.length) suggestions.push(appText('The runtime is ready for local work with the main tools enabled and approval prompts turned on.'));
      return [
        appText('## Runtime and policies'),
        `- Provider: ${provider}`,
        appText`- Model: ${model}`,
        appText`- Execution: ${execution}`,
        `- Approval: ${approval}`,
        appText`- Enabled tools: ${enabledTools.join(', ') || appText('none')}`,
        appText`- Disabled tools: ${disabledTools.join(', ') || appText('none')}`,
        '',
        appText('## Suggested changes'),
        formatBulletList(suggestions, appText('No immediate changes needed.')),
      ].join('\n');
    }

    if (kind === 'integrations') {
      const channelActions = channelActionItems(snapshot.channels);
      const pluginActions = inactivePlugins.map(name => appText`${name}: plugin disabled`);
      const skillActions = inactiveSkills.map(name => appText`${name}: skill inactive or ineligible`);
      return [
        appText('## Active integrations'),
        appText`- Channels found: ${snapshot.channels.length}`,
        appText`- Active plugins: ${activePlugins.join(', ') || appText('none')}`,
        appText`- Active skills: ${activeSkills.join(', ') || appText('none')}`,
        '',
        appText('## Immediate action'),
        formatBulletList([...channelActions, ...pluginActions, ...skillActions], appText('No immediate action needed.')),
      ].join('\n');
    }

    const risky = riskyAuditItems(snapshot.auditEntries);
    const recent = snapshot.auditEntries.slice(0, 5).map(entry => {
      const tool = entry.tool_name ? ` tool=${entry.tool_name}` : '';
      return `${entry.event_type || 'event'}${tool}: ${entry.summary || entry.status || appText('no summary')}`;
    });
    return [
      appText('## Recent risks'),
      appText`- Events reviewed: ${snapshot.auditEntries.length}`,
      appText`- Events with potential risk: ${risky.length}`,
      '',
      appText('## Items to review'),
      formatBulletList(risky.slice(0, 6).map(entry => `${entry.event_type || 'event'}: ${entry.summary || entry.status || appText('no summary')}`), appText('No recent events showed a clear operational risk.')),
      '',
      appText('## Latest events'),
      formatBulletList(recent, appText('No recent audit events.')),
    ].join('\n');
  }

  async function runAgentShortcut(kind, assistantEl, signal) {
    pushConsoleEntry('info', 'agent-shortcut', appText`Running shortcut: ${kind}`);
    updateAgentActivity(assistantEl, appText('Collecting daemon status...\nGenerating local diagnostics...'));
    const snapshot = await loadAgentShortcutSnapshot();
    signal.throwIfAborted();
    const answer = buildAgentShortcutResponse(kind, snapshot);
    renderAssistantOutput(assistantEl, { rawAnswer: answer, finalize: true });
    pushConsoleEntry('info', 'agent-shortcut', appText`Shortcut completed: ${kind}`);
    state.tools = snapshot.tools;
    state.channels = snapshot.channels;
    state.auditEntries = snapshot.auditEntries;
    state.plugins = snapshot.plugins;
    state.skills = snapshot.skills;
    updateAgentWorkspaceSummary();
  }

  // -- Agent Chat ---------------------------------------------
  const agentInput = document.getElementById('agent-command-input');
  const agentSendBtn = document.getElementById('agent-send-btn');

  renderAgentChatEmptyState();
  document.getElementById('agent-chat-messages')?.addEventListener('click', event => {
    const card = event.target.closest?.('.agent-prompt-card');
    if (!agentInput || !card) return;
    state.pendingAgentShortcut = card.dataset.agentShortcut || null;
    agentInput.value = card.dataset.agentPrompt || '';
    resizeTextArea(agentInput);
    agentInput.focus();
  });
  agentInput?.addEventListener('input', () => {
    state.pendingAgentShortcut = null;
    resizeTextArea(agentInput);
  });
  agentSendBtn?.addEventListener('click', () => sendAgentMessage());
  async function sendAgentMessage(reviewKey = null) {
    const draft = composers.agent.draft;
    const msg = agentInput.value.trim();
    if ((!msg && !draft.files.length) || agentStreamController) return;
    const startedInSession = state.currentSessionId;
    agentSendBtn.disabled = true;
    try {
      await Promise.all([agentConfigWrite, agentHistoryLoad]);
    } catch (error) {
      setAttachmentNotice('agent', error.message, draft);
      return;
    } finally {
      agentSendBtn.disabled = false;
    }
    if (state.currentSessionId !== startedInSession || composers.agent.draft !== draft) return;
    const modelId = activeAgentModelId();
    const provider = state.agentConfig?.provider || inferModelProvider(modelId, 'ollama') || 'ollama';
    const model = composerModel('agent');
    const reasoning = agentReasoningEffort.value;
    const airllm = Boolean(composerAirllm('agent'));
    const web = !reviewKey && composerToggle('agent', 'web').classList.contains('active');
    const shortcut = draft.files.length ? null : state.pendingAgentShortcut;
    const needsVision = draft.files.length || agentHistoryHasAttachments;
    let visionOnly = false;
    try {
      if (!shortcut) {
        if (!modelId) throw new Error(appText('Select a valid model before running the agent.'));
        validateComposerAttachments('agent');
        ensureRuntimeReadyForModel(modelId, provider);
        if (needsVision && model?.vision_tools === false) {
          visionOnly = window.confirm(appText('This model can read images but cannot use tools with them. Continue with a direct response?'));
          if (!visionOnly) return;
        }
      }
    } catch (error) {
      setAttachmentNotice('agent', error.message, draft);
      return;
    }

    agentStreamController = new AbortController();
    const signal = agentStreamController.signal;
    const stop = document.getElementById('stop-agent');
    agentSendBtn.hidden = true;
    agentSendBtn.disabled = true;
    stop.hidden = false;
    agentReasoningEffort.disabled = true;
    appEl.setAttribute('data-agent-busy', '');
    let agDiv;
    let resultSession;
    try {
      const files = shortcut ? [] : await uploadDraftAttachments(draft, signal);
      signal.throwIfAborted();
      const attachmentFields = files.length ? { attachments: files.map(file => file.id), attachment_scope: draft.scope } : {};
      if (state.currentSessionId === startedInSession) {
        renderedAgentSession = startedInSession;
        agentHistoryRequest++;
        state.pendingAgentShortcut = null;
        if (agentInput.value.trim() === msg) {
          agentInput.value = '';
          resizeTextArea(agentInput);
        }
        const box = ensureAgentChatReady();
        addMessage('user', msg, box, attachmentFields);
        agDiv = addMessage('assistant', '', box);
        agDiv?.classList.add('generating');
        updateStreamStatus(agDiv, 'thinking');
      }
      const sent = new Set(files);
      draft.files = draft.files.filter(item => !sent.has(item));
      setAttachmentNotice('agent', '', draft);
      if (shortcut) {
        await runAgentShortcut(shortcut, agDiv, signal);
        addMetrics(agDiv, {});
        return;
      }

      const payload = {
        session_id: startedInSession,
        message: msg,
        provider,
        model_id: modelId,
        max_iterations: 25,
        ...attachmentFields,
        ...(reviewKey ? { filename_review: reviewKey } : {}),
        ...(reasoning ? { reasoning_effort: reasoning } : {}),
        ...(airllm ? { airllm_enabled: true } : {}),
        ...(visionOnly ? { vision_only: true } : {}),
      };
      if (web && msg) {
        try {
          const { context } = await requestWebContext(msg, signal);
          if (context) payload.web_context = context;
        } catch (error) {
          signal.throwIfAborted();
          if (agDiv) updateAgentActivity(agDiv, appText`Web search could not run: ${error.message}`);
        }
      }
      const workspace = state.agentConfig?.workspace_root;
      const streamed = await sendAgentMessageStreaming(payload, agDiv, signal);
      if (streamed) {
        resultSession = streamed.session_id;
        if (streamed.error) throw streamed.error;
        if (streamed.review && agDiv?.isConnected) {
          const turn = agentHistoryRequest;
          const images = files.filter(f => f.mime?.startsWith('image/'));
          window.mountFilenameReview(agDiv, streamed.review, images, openAttachmentImage, names => {
            if (!agDiv.isConnected || turn !== agentHistoryRequest || state.currentSessionId !== resultSession ||
                state.agentConfig?.workspace_root !== workspace || agentStreamController || agentInput.value.trim() ||
                activeAgentModelId() !== modelId || agentReasoningEffort.value !== reasoning ||
                composers.agent.draft.files.length || agentSendBtn.disabled) return false;
            agentInput.value = appText('Read') + ' ' + names.map(n => '"' + n + '"').join(', ') + ' ' + appText('with read_file.');
            agentInput.dispatchEvent(new Event('input'));
            void sendAgentMessage(streamed.review.key);
            return true;
          }, appText);
        }
      } else {
        const res = await api('/agent/run', { method: 'POST', body: JSON.stringify(payload), signal });
        resultSession = res?.session_id;
        renderAssistantOutput(agDiv, { rawAnswer: res?.final_response || appText('No response.'), finalize: true });
        addMetrics(agDiv, res || {});
      }
      if (state.currentSessionId === startedInSession) agentHistoryHasAttachments ||= Boolean(files.length);
    } catch (error) {
      if (!signal.aborted) pushConsoleEntry('error', 'agent', error.message);
      if (agDiv?.isConnected) {
        const note = document.createElement('p');
        note.className = 'chat-notice';
        note.setAttribute('role', 'status');
        note.textContent = signal.aborted ? appText('Generation interrupted.') : appText`Error: ${error.message}`;
        agDiv.after(note);
      } else if (composers.agent.draft === draft) {
        setAttachmentNotice('agent', signal.aborted ? appText('Generation interrupted.') : error.message);
      }
    } finally {
      agDiv?.classList.remove('generating');
      agDiv?.querySelector('.thinking-indicator')?.remove();
      if (agDiv && !agDiv.querySelector('.msg-content').textContent && !agDiv.querySelector('.agent-activity, .msg-thinking')) agDiv.remove();
      if (resultSession) {
        if (state.currentSessionId === startedInSession) {
          state.currentSessionId = resultSession;
          renderedAgentSession = resultSession;
          changeComposerSession('agent', resultSession, !startedInSession);
        }
        void loadSessions();
      } else {
        updateAgentWorkspaceSummary();
      }
      agentStreamController = null;
      agentReasoningEffort.disabled = false;
      agentSendBtn.disabled = false;
      agentSendBtn.hidden = false;
      stop.hidden = true;
      appEl.removeAttribute('data-agent-busy');
      if (!shortcut) void refreshRuntimeStatus();
    }
  }
  document.getElementById('stop-agent').addEventListener('click', () => {
    agentStreamController?.abort();
    agentInput.focus();
  });

  // -- Audit Refresh ------------------------------------------
  document.getElementById('refresh-audit')?.addEventListener('click', async () => {
    const btn = document.getElementById('refresh-audit');
    btn.textContent = appText('Loading...');
    btn.disabled = true;
    await loadAudit();
    btn.textContent = appText('Refresh');
    btn.disabled = false;
  });

  document.querySelectorAll('.audit-filter-pill').forEach(pill => {
    pill.addEventListener('click', () => {
      document.querySelectorAll('.audit-filter-pill').forEach(p => p.classList.remove('active'));
      pill.classList.add('active');
      state.auditFilter = pill.dataset.auditFilter || 'all';
      renderAuditFeed();
    });
  });

  document.getElementById('refresh-console')?.addEventListener('click', () => loadConsoleSnapshot());
  document.getElementById('clear-console')?.addEventListener('click', () => clearConsole());
  document.getElementById('copy-console')?.addEventListener('click', async () => {
    try {
      await navigator.clipboard.writeText(consoleText());
      pushConsoleEntry('info', 'console', appText('Copied to the clipboard'));
    } catch (error) {
      pushConsoleEntry('error', 'console', appText`Could not copy the console: ${error.message}`);
    }
  });

  // -- Settings Save ------------------------------------------
  document.getElementById('save-settings-btn')?.addEventListener('click', async () => {
    const btn = document.getElementById('save-settings-btn');
    btn.disabled = true;
    const ok = await saveDaemonConfig();
    btn.disabled = false;
    btn.textContent = ok ? appText('Settings saved!') : appText('Could not save');
    setTimeout(() => { btn.textContent = appText('Apply all settings'); }, 2000);
  });

  document.getElementById('save-env-btn')?.addEventListener('click', saveEnvironment);
  document.getElementById('flow-new-btn')?.addEventListener('click', flowEditorNew);
  document.getElementById('flow-import-btn')?.addEventListener('click', () => document.getElementById('flow-import-file')?.click());
  document.getElementById('flow-import-file')?.addEventListener('change', event => {
    void flowEditorImportFile(event.target.files?.[0]);
    event.target.value = '';
  });
  document.getElementById('flow-export-btn')?.addEventListener('click', flowEditorExport);
  document.getElementById('flow-save-btn')?.addEventListener('click', flowEditorSave);
  document.getElementById('flow-validate-btn')?.addEventListener('click', flowEditorValidate);
  document.getElementById('flow-run-btn')?.addEventListener('click', flowEditorRun);
  document.getElementById('flow-delete-btn')?.addEventListener('click', flowEditorDelete);
  document.getElementById('flow-refresh-btn')?.addEventListener('click', () => void listFlows());
  document.getElementById('flow-undo-btn')?.addEventListener('click', () => flowEditorUndo(-1));
  document.getElementById('flow-redo-btn')?.addEventListener('click', () => flowEditorUndo(1));
  document.getElementById('flow-zoom-out-btn')?.addEventListener('click', () => flowEditorSetZoom(state.flowEditor.viewport.zoom - 0.1));
  document.getElementById('flow-zoom-in-btn')?.addEventListener('click', () => flowEditorSetZoom(state.flowEditor.viewport.zoom + 0.1));
  document.getElementById('flow-fit-btn')?.addEventListener('click', flowEditorFitView);
  document.getElementById('flow-node-search')?.addEventListener('input', event => renderFlowPalette(event.target.value));
  document.getElementById('flow-editor-name')?.addEventListener('change', event => {
    if (!state.flowEditor.flow) return;
    state.flowEditor.flow.name = String(event.target.value || '').trim() || appText('New workflow');
    flowEditorCheckpoint();
  });
  document.getElementById('flow-active-toggle')?.addEventListener('change', event => {
    if (!state.flowEditor.flow) return;
    state.flowEditor.flow.active = event.target.checked;
    flowEditorCheckpoint();
  });
  document.getElementById('flow-list')?.addEventListener('click', event => {
    const button = event.target.closest('[data-flow-open]');
    if (button?.dataset.flowOpen) void flowEditorOpen(button.dataset.flowOpen);
  });
  document.getElementById('flow-run-history')?.addEventListener('click', event => {
    const button = event.target.closest('[data-run-open]');
    if (button?.dataset.runOpen) void openFlowRun(button.dataset.runOpen);
  });
  document.getElementById('mcp-server-save-btn')?.addEventListener('click', saveMcpServer);
  document.getElementById('mcp-server-list')?.addEventListener('click', event => {
    const probe = event.target.closest('[data-mcp-probe]');
    if (probe) {
      void probeMcpServer(probe.dataset.mcpProbe);
      return;
    }
    const remove = event.target.closest('[data-mcp-delete]');
    if (remove) void deleteMcpServer(remove.dataset.mcpDelete);
  });

  // Range input live value
  document.getElementById('set-airllm-threshold')?.addEventListener('input', (e) => {
    const tv = document.getElementById('set-airllm-threshold-val');
    if (tv) tv.textContent = e.target.value + '%';
  });

  // -- Sidebar: New Chat --------------------------------------
  const welcome = document.querySelector('.welcome-message');
  document.getElementById('btn-new-chat')?.addEventListener('click', () => {
    state.messages = [];
    chatSessionId = null;
    changeComposerSession('chat', null);
    chatHistoryRequest += 1;
    chatHistoryLoading = false;
    document.getElementById('chat-messages').replaceChildren(welcome);
    switchTab('chat');
    renderSidebarHistory();
    chatInput.focus();
  });

  document.addEventListener('mlx:open-chat-session', event => {
    if (typeof event.detail !== 'string' || !event.detail) return;
    switchTab('chat');
    void loadChatSessionIntoView(event.detail);
    void loadSessions();
    chatInput.focus();
  });

  document.getElementById('topbar-brand')?.addEventListener('click', () => switchTab('chat'));

  // -- Daemon URL ---------------------------------------------
  document.getElementById('save-url')?.addEventListener('click', () => {
    const input = document.getElementById('daemon-url');
    if (input?.value.trim()) {
      state.daemonUrl = input.value.trim().replace(/\/+$/, '');
      try { localStorage.setItem('mlxPilotDaemonUrl', state.daemonUrl); } catch { /* Session only. */ }
      const sidebarUrl = document.getElementById('sidebar-daemon-url');
      if (sidebarUrl) sidebarUrl.textContent = `Daemon ${state.daemonUrl.replace(/^https?:\/\//, '')}`;
      bootSequence();
    }
  });

  // -- Toggle Chips -------------------------------------------
  for (const panel of ['chat', 'agent']) {
    for (const action of ['web', 'airllm']) {
      const chip = composerToggle(panel, action);
      chip.setAttribute('aria-pressed', String(chip.classList.contains('active')));
      chip.addEventListener('click', () => {
        const active = chip.classList.toggle('active');
        chip.setAttribute('aria-pressed', String(active));
        if (panel === 'chat') state[action === 'web' ? 'webSearchEnabled' : 'airllmEnabled'] = active;
        if (action === 'airllm') renderReasoningPicker();
      });
    }

    const input = composers[panel].input;
    const send = document.getElementById(panel === 'chat' ? 'send-btn' : 'agent-send-btn');
    input.closest('.chat-input-wrapper').addEventListener('click', e => {
      if (!e.target.closest('textarea, button, select, label, .preset-menu, .composer-attachments')) input.focus({ preventScroll: true });
    });
    input.addEventListener('input', () => resizeTextArea(input));
    input.addEventListener('keydown', e => {
      if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && e.keyCode !== 229) {
        e.preventDefault();
        send.click();
      }
    });

    const transcript = document.getElementById(panel === 'chat' ? 'chat-messages' : 'agent-chat-messages');
    const jumpLatest = document.getElementById(panel === 'chat' ? 'jump-latest' : 'agent-jump-latest');
    transcript.addEventListener('scroll', () => {
      jumpLatest.hidden = transcript.scrollHeight - transcript.scrollTop - transcript.clientHeight < 72;
    }, { passive: true });
    jumpLatest.addEventListener('click', () => {
      transcript.scrollTop = transcript.scrollHeight;
      input.focus({ preventScroll: true });
    });
  }

  // Prevent a file dropped outside either editor from navigating the webview.
  for (const kind of ['dragover', 'drop']) {
    window.addEventListener(kind, event => {
      if (Array.from(event.dataTransfer?.types || []).includes('Files')) event.preventDefault();
    });
  }

  const chatInput = composers.chat.input;
  document.getElementById('send-btn')?.addEventListener('click', () => sendChatMessage(chatInput.value));
  document.getElementById('stop-chat')?.addEventListener('click', () => {
    state.streamController?.abort();
    chatInput.focus();
  });
  document.getElementById('welcome-runtime')?.addEventListener('click', () => {
    modelTrigger.focus();
    showModelMenu(true);
  });

  // -- Radio Card generic -------------------------------------
  document.querySelectorAll('.radio-card input[type="radio"]').forEach(radio => {
    radio.addEventListener('change', () => {
      document.querySelectorAll(`input[name="${radio.name}"]`).forEach(r => r.closest('.radio-card')?.classList.remove('selected'));
      radio.closest('.radio-card')?.classList.add('selected');
    });
  });

  // -- Code Copy ----------------------------------------------
  document.addEventListener('click', (e) => {
    const btn = e.target.closest('.code-copy');
    if (!btn) return;
    const code = btn.closest('.code-block')?.querySelector('code');
    if (code) {
      Promise.resolve().then(() => navigator.clipboard.writeText(code.textContent))
        .then(() => { btn.textContent = appText('Copied!'); }, () => { btn.textContent = appText('Copy failed'); })
        .finally(() => setTimeout(() => { btn.textContent = appText('Copy'); }, 2000));
    }
  });

  // -- Agent: New Session / Export -----------------------------
  document.getElementById('btn-new-session')?.addEventListener('click', async () => {
    try {
      const session = await api('/agent/sessions', { method: 'POST', body: JSON.stringify({ origin_kind: 'agent' }) });
      if (session?.id) {
        state.currentSessionId = session.id;
        await loadSessions();
        document.getElementById('agent-tab-workspace')?.click();
        renderAgentChatEmptyState();
        updateAgentWorkspaceSummary();
        agentInput?.focus();
      }
    } catch (e) { alert(appText('Error: ') + e.message); }
  });

  document.getElementById('btn-export-session')?.addEventListener('click', () => {
    if (!state.currentSessionId) { alert(appText('No session selected')); return; }
    window.open(state.daemonUrl + '/agent/sessions/' + state.currentSessionId + '/export', '_blank');
  });

  // -- Keyboard -----------------------------------------------
  document.addEventListener('keydown', (e) => {
    if (e.defaultPrevented || e.isComposing || document.querySelector('dialog[open]')) return;
    if ((e.ctrlKey || e.metaKey) && e.key === 'k') {
      e.preventDefault();
      modelTrigger.focus();
      showModelMenu(modelMenu.classList.contains('hidden'));
    }
    if (e.key === 'Escape' && !modelMenu.classList.contains('hidden')) {
      showModelMenu(false);
      modelTrigger.focus();
    }
    if (!e.ctrlKey && !e.metaKey && !e.altKey && /^[0-9]$/.test(e.key)
        && !document.activeElement?.matches('input, textarea, select') && !document.activeElement?.isContentEditable) {
      document.querySelector(`.tab-bar [aria-keyshortcuts="${e.key}"]`)?.click();
    }
    if ((e.ctrlKey || e.metaKey) && e.key === '.') {
      const panel = currentPanelId();
      const controller = panel === 'agent' ? agentStreamController : panel === 'chat' ? state.streamController : null;
      if (controller) {
        e.preventDefault();
        controller.abort();
      }
    }
  });

  // -- Utilities ----------------------------------------------
  function esc(value) {
    const entities = { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' };
    return String(value ?? '').replace(/[&<>"']/g, character => entities[character]);
  }
  function fmtBytes(b) { if (b >= 1e9) return (b / 1e9).toFixed(1) + ' GB'; if (b >= 1e6) return (b / 1e6).toFixed(1) + ' MB'; return (b / 1e3).toFixed(0) + ' KB'; }
  function fmtNum(n) { if (n >= 1e6) return (n / 1e6).toFixed(1) + 'M'; if (n >= 1e3) return (n / 1e3).toFixed(1) + 'K'; return String(n); }
  function fmtDuration(s) { if (s < 60) return s + 's'; if (s < 3600) return `${Math.floor(s / 60)}m ${s % 60}s`; return `${Math.floor(s / 3600)}h ${Math.floor((s % 3600) / 60)}m`; }
  // Decorative family marks, independent of the model's actual architecture.
  function modelIcon(name) {
    const family = /llama|mistral|qwen|deepseek|phi|gemma/i.exec(name)?.[0].toLowerCase() || 'other';
    return `<svg class="model-mark ${family}" viewBox="0 0 48 48" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
      <path d="m5 30 19-10 19 10-19 10Z" fill="currentColor" fill-opacity=".14"/>
      <path d="m5 23 19-10 19 10-19 10Z" fill="currentColor" fill-opacity=".28"/>
      <path d="m5 16 19-10 19 10-19 10Z" fill="currentColor" fill-opacity=".55"/>
      <path d="m14 16 10-5 10 5-10 5Z" stroke="none" fill="currentColor"/>
    </svg>`;
  }

  function stashHtmlToken(tokens, html) {
    const token = `\uE000${tokens.length}\uE001`;
    tokens.push(html);
    return token;
  }

  function restoreHtmlTokens(text, tokens) {
    return String(text || '').replace(/\uE000(\d+)\uE001/g, (_, index) => tokens[Number(index)] || '');
  }

  function sanitizeHref(href) {
    const value = String(href || '').trim();
    try {
      const url = new URL(value);
      if (['http:', 'https:', 'mailto:'].includes(url.protocol)) return esc(url.href);
    } catch { /* Incomplete Markdown destinations stay inert. */ }
    return '#';
  }

  function renderInlineMarkdown(text) {
    if (!text) return '';
    const tokens = [];
    let output = String(text);

    output = output.replace(/`([^`\n]+)`/g, (_, code) => stashHtmlToken(tokens, `<code>${esc(code)}</code>`));
    output = output.replace(/\[([^\]]+)\]\(([^)\s]+)(?:\s+"([^"]*)")?\)/g, (_, label, href, title) => {
      const titleAttr = title ? ` title="${esc(title)}"` : '';
      return stashHtmlToken(tokens, `<a href="${sanitizeHref(href)}" target="_blank" rel="noopener"${titleAttr}>${renderInlineMarkdown(label)}</a>`);
    });

    output = output.replace(/https?:\/\/[^\s<>"'\uE000\uE001]+/gi, href =>
      stashHtmlToken(tokens, `<a href="${sanitizeHref(href)}" target="_blank" rel="noopener">${esc(href)}</a>`));
    output = esc(output);
    output = output.replace(/(^|[\s(])\*\*([^*]+)\*\*(?=$|[\s).,!?:;])/g, '$1<strong>$2</strong>');
    output = output.replace(/(^|[\s(])__([^_]+)__(?=$|[\s).,!?:;])/g, '$1<strong>$2</strong>');
    output = output.replace(/(^|[\s(])\*([^*]+)\*(?=$|[\s).,!?:;])/g, '$1<em>$2</em>');
    output = output.replace(/(^|[\s(])_([^_]+)_(?=$|[\s).,!?:;])/g, '$1<em>$2</em>');
    output = output.replace(/~~([^~]+)~~/g, '<del>$1</del>');
    return restoreHtmlTokens(output, tokens);
  }

  function splitTableRow(line) {
    return String(line || '')
      .trim()
      .replace(/^\|/, '')
      .replace(/\|$/, '')
      .split('|')
      .map(cell => cell.trim());
  }

  function isTableSeparator(line) {
    return /^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)+\|?\s*$/.test(line || '');
  }

  function isMarkdownBlockBoundary(line, nextLine) {
    const trimmed = String(line || '').trim();
    if (!trimmed) return true;
    if (/^\uE000\d+\uE001$/.test(trimmed)) return true;
    if (/^#{1,6}\s+/.test(trimmed)) return true;
    if (/^>\s?/.test(trimmed)) return true;
    if (/^([-+*]|\d+\.)\s+/.test(trimmed)) return true;
    if (/^(-{3,}|\*{3,}|_{3,})$/.test(trimmed)) return true;
    if (trimmed.includes('|') && isTableSeparator(nextLine || '')) return true;
    return false;
  }

  function renderMarkdown(text) {
    const source = String(text || '').replace(/\r\n?/g, '\n').trim();
    if (!source) return '';

    const blockTokens = [];
    const normalized = source.replace(/```([\w.+-]*)\n?([\s\S]*?)```/g, (_, lang, code) => {
      const language = (lang || 'code').trim();
      const body = esc((code || '').replace(/\n$/, ''));
      return stashHtmlToken(blockTokens, appText`<div class="code-block"><div class="code-header"><span class="code-lang">${esc(language)}</span><button class="code-copy">Copy</button></div><pre><code>${body}</code></pre></div>`);
    });

    const lines = normalized.split('\n');
    const blocks = [];

    for (let index = 0; index < lines.length;) {
      const line = lines[index];
      const trimmed = line.trim();

      if (!trimmed) {
        index += 1;
        continue;
      }

      if (/^\uE000\d+\uE001$/.test(trimmed)) {
        blocks.push(trimmed);
        index += 1;
        continue;
      }

      const heading = trimmed.match(/^(#{1,6})\s+(.+)$/);
      if (heading) {
        const level = heading[1].length;
        blocks.push(`<h${level}>${renderInlineMarkdown(heading[2].trim())}</h${level}>`);
        index += 1;
        continue;
      }

      if (/^(-{3,}|\*{3,}|_{3,})$/.test(trimmed)) {
        blocks.push('<hr>');
        index += 1;
        continue;
      }

      if (/^>\s?/.test(trimmed)) {
        const quoteLines = [];
        while (index < lines.length && /^>\s?/.test(lines[index].trim())) {
          quoteLines.push(lines[index].trim().replace(/^>\s?/, ''));
          index += 1;
        }
        blocks.push(`<blockquote>${renderMarkdown(quoteLines.join('\n'))}</blockquote>`);
        continue;
      }

      const listItem = trimmed.match(/^([-+*]|\d+\.)\s+(.+)$/);
      if (listItem) {
        const ordered = /\d+\./.test(listItem[1]);
        const tag = ordered ? 'ol' : 'ul';
        const items = [];
        while (index < lines.length) {
          const current = lines[index].trim().match(/^([-+*]|\d+\.)\s+(.+)$/);
          if (!current) break;
          items.push(`<li>${renderInlineMarkdown(current[2])}</li>`);
          index += 1;
        }
        blocks.push(`<${tag}>${items.join('')}</${tag}>`);
        continue;
      }

      if (trimmed.includes('|') && isTableSeparator(lines[index + 1] || '')) {
        const header = splitTableRow(lines[index]);
        index += 2;
        const rows = [];
        while (index < lines.length && lines[index].includes('|') && lines[index].trim()) {
          rows.push(splitTableRow(lines[index]));
          index += 1;
        }
        const headHtml = `<thead><tr>${header.map(cell => `<th>${renderInlineMarkdown(cell)}</th>`).join('')}</tr></thead>`;
        const bodyHtml = rows.length
          ? `<tbody>${rows.map(row => `<tr>${row.map(cell => `<td>${renderInlineMarkdown(cell)}</td>`).join('')}</tr>`).join('')}</tbody>`
          : '';
        blocks.push(`<div class="markdown-table-wrap"><table>${headHtml}${bodyHtml}</table></div>`);
        continue;
      }

      const paragraph = [];
      while (index < lines.length) {
        const current = lines[index];
        const next = lines[index + 1];
        if (!current.trim()) break;
        if (paragraph.length > 0 && isMarkdownBlockBoundary(current, next)) break;
        paragraph.push(current.trim());
        index += 1;
      }
      blocks.push(`<p>${renderInlineMarkdown(paragraph.join('\n')).replace(/\n/g, '<br>')}</p>`);
    }

    return restoreHtmlTokens(blocks.join(''), blockTokens);
  }

})();

