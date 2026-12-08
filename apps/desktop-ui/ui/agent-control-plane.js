const agentControlPlaneText = globalThis.MLXPilotLocale?.createTranslator("agent-control-plane") ??
  ((message, ...values) => typeof message === "string" ? message : String.raw({ raw: message }, ...values));

function text(value, fallback = "-") {
  const normalized = String(value ?? "").trim();
  return normalized || fallback;
}

function formatJson(value) {
  try {
    return JSON.stringify(value, null, 2);
  } catch {
    return "{}";
  }
}

function parseJsonInput(rawValue, fallback = null) {
  const textValue = String(rawValue || "").trim();
  if (!textValue) {
    return fallback;
  }
  return JSON.parse(textValue);
}

function splitPatterns(rawValue) {
  return String(rawValue || "")
    .split(/[,\n]/)
    .map((entry) => entry.trim())
    .filter(Boolean);
}

function setNodeText(node, message) {
  if (node) {
    node.textContent = message;
  }
}

function formatRelativeDate(value) {
  if (!value) {
    return "-";
  }
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return text(value);
  }
  return new Intl.DateTimeFormat(globalThis.MLXPilotLocale?.language || agentControlPlaneText("en-US"), {
    day: "2-digit",
    month: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  }).format(date);
}

function formatEpoch(value) {
  if (!value) {
    return "-";
  }
  const date = new Date(Number(value));
  if (Number.isNaN(date.getTime())) {
    return "-";
  }
  return new Intl.DateTimeFormat(globalThis.MLXPilotLocale?.language || agentControlPlaneText("en-US"), {
    day: "2-digit",
    month: "2-digit",
    hour: "2-digit",
    minute: "2-digit",
  }).format(date);
}

function normalizeMemoryConfig(plugin) {
  const current = plugin?.config && typeof plugin.config === "object" ? plugin.config : {};
  return {
    backend: text(current.backend, "local"),
    compression_strategy: text(current.compression_strategy, "adaptive"),
    local_enabled: current.local_enabled !== false,
  };
}

function schemaProperties(schema) {
  if (!schema || typeof schema !== "object") {
    return {};
  }
  if (!schema.properties || typeof schema.properties !== "object") {
    return {};
  }
  return schema.properties;
}

function coerceFormValue(rawValue, schema = {}) {
  const type = Array.isArray(schema.type) ? schema.type[0] : schema.type;
  if (type === "boolean") {
    return Boolean(rawValue);
  }
  if (type === "integer") {
    return Number.parseInt(rawValue, 10);
  }
  if (type === "number") {
    return Number(rawValue);
  }
  if (type === "object" || type === "array") {
    return parseJsonInput(rawValue, type === "array" ? [] : {});
  }
  return String(rawValue ?? "");
}

function renderSchemaField(document, key, schema, value) {
  const wrapper = document.createElement("label");
  wrapper.className = "field-group";
  wrapper.dataset.schemaKey = key;

  const label = document.createElement("span");
  label.textContent = schema.title || key;
  wrapper.appendChild(label);

  const type = Array.isArray(schema.type) ? schema.type[0] : schema.type;
  const description = schema.description ? String(schema.description).trim() : "";

  let input;
  if (Array.isArray(schema.enum) && schema.enum.length) {
    input = document.createElement("select");
    input.className = "input";
    schema.enum.forEach((optionValue) => {
      const option = document.createElement("option");
      option.value = String(optionValue);
      option.textContent = String(optionValue);
      input.appendChild(option);
    });
    input.value = value != null ? String(value) : String(schema.enum[0]);
  } else if (type === "boolean") {
    const row = document.createElement("label");
    row.className = "agent-toggle-row";
    input = document.createElement("input");
    input.type = "checkbox";
    input.checked = Boolean(value);
    const textNode = document.createElement("span");
    textNode.textContent = description || agentControlPlaneText`Enable ${key}`;
    row.appendChild(input);
    row.appendChild(textNode);
    wrapper.appendChild(row);
    input.dataset.schemaType = type || "boolean";
    input.dataset.schemaKey = key;
    return wrapper;
  } else if (type === "object" || type === "array") {
    input = document.createElement("textarea");
    input.className = "input";
    input.rows = 4;
    input.value = formatJson(value ?? (type === "array" ? [] : {}));
  } else {
    input = document.createElement("input");
    input.className = "input";
    input.type = type === "integer" || type === "number" ? "number" : "text";
    input.value = value == null ? "" : String(value);
    if (type === "integer") {
      input.step = "1";
    }
  }

  input.dataset.schemaKey = key;
  input.dataset.schemaType = type || "string";
  wrapper.appendChild(input);

  if (description) {
    const meta = document.createElement("p");
    meta.className = "meta-note";
    meta.textContent = description;
    wrapper.appendChild(meta);
  }

  return wrapper;
}

export function createAgentControlPlaneController({
  elements,
  fetchJson,
  onStatus,
  onToolPolicyChanged,
  loadAgentConfig,
}) {
  let pluginsCache = [];
  let selectedPluginId = null;
  let toolCatalogCache = null;
  let effectivePolicyCache = null;
  let runtimeChannelsCache = [];
  let providerProfilesCache = [];
  let toolsetsCache = [];

  function status(message) {
    if (typeof onStatus === "function") {
      onStatus(message);
    }
  }

  function findPlugin(pluginId) {
    return pluginsCache.find((plugin) => plugin.id === pluginId) || null;
  }

  function selectedPlugin() {
    return findPlugin(selectedPluginId) || pluginsCache[0] || null;
  }

  function setSelectedPlugin(pluginId) {
    selectedPluginId = pluginId;
    renderPlugins();
    renderSelectedPluginDetail();
  }

  function syncMemorySection() {
    const plugin = findPlugin("memory");
    const config = normalizeMemoryConfig(plugin);
    if (elements.agentMemoryLocalToggle) {
      elements.agentMemoryLocalToggle.checked = Boolean(plugin?.enabled && config.local_enabled);
    }
    if (elements.agentMemoryBackendSelect) {
      elements.agentMemoryBackendSelect.value = config.backend;
    }
    if (elements.agentMemoryCompressionSelect) {
      elements.agentMemoryCompressionSelect.value = config.compression_strategy;
    }
  }

  function syncRuntimeConfigEditors(config = {}) {
    toolsetsCache = Array.isArray(toolCatalogCache?.toolsets) ? toolCatalogCache.toolsets : toolsetsCache;

    if (elements.agentRuntimeVariantSelect) {
      elements.agentRuntimeVariantSelect.value = text(config.runtime_variant, "classic");
    }
    if (elements.agentMemoryProfileSelect) {
      elements.agentMemoryProfileSelect.value = text(config.memory_profile, "balanced");
    }
    if (elements.agentMemorySnapshotModeSelect) {
      elements.agentMemorySnapshotModeSelect.value = text(config.memory_snapshot_mode, "session");
    }
    if (elements.agentSessionSearchToggle) {
      elements.agentSessionSearchToggle.checked = Boolean(config.session_search_enabled);
    }
    if (elements.agentPersistToolEventsToggle) {
      elements.agentPersistToolEventsToggle.checked = Boolean(config.persist_tool_events);
    }
    if (elements.agentGatewayModeSelect) {
      elements.agentGatewayModeSelect.value = text(config.gateway_mode, "local_only");
    }
    if (elements.agentToolsetSelect) {
      const current = elements.agentToolsetSelect.value;
      elements.agentToolsetSelect.innerHTML = "";
      toolsetsCache.forEach((toolset) => {
        const option = document.createElement("option");
        option.value = toolset.id;
        option.textContent = `${toolset.id} (${Array.isArray(toolset.enabled_tools) ? toolset.enabled_tools.length : 0} tools)`;
        elements.agentToolsetSelect.appendChild(option);
      });
      elements.agentToolsetSelect.value = text(config.default_toolset_id, current || "general");
    }
    if (elements.agentProviderProfileSelect) {
      const current = elements.agentProviderProfileSelect.value;
      elements.agentProviderProfileSelect.innerHTML = "";
      providerProfilesCache.forEach((profile) => {
        const option = document.createElement("option");
        option.value = profile.id;
        option.textContent = `${profile.id} • ${text(profile.provider)} / ${text(profile.model_id)}`;
        elements.agentProviderProfileSelect.appendChild(option);
      });
      elements.agentProviderProfileSelect.value = text(config.provider_profile_id, current || "ollama-local");
    }
    if (elements.agentRuntimeStorageMeta) {
      elements.agentRuntimeStorageMeta.textContent =
        `runtime ${text(config.runtime_variant, "classic")} • memory ${text(config.memory_profile, "balanced")} • snapshot ${text(config.memory_snapshot_mode, "session")} • toolset ${text(config.default_toolset_id, "general")} • provider profile ${text(config.provider_profile_id, "ollama-local")}`;
    }
  }

  function renderPlugins() {
    if (!elements.agentPluginsList) {
      return;
    }
    elements.agentPluginsList.innerHTML = "";

    if (!pluginsCache.length) {
      const empty = document.createElement("div");
      empty.className = "meta-note";
      empty.textContent = agentControlPlaneText("No plugins detected.");
      elements.agentPluginsList.appendChild(empty);
      return;
    }

    pluginsCache.forEach((plugin) => {
      const card = document.createElement("article");
      card.className = "agent-plugin-card";
      if (plugin.id === selectedPluginId) {
        card.classList.add("active");
      }

      const titleRow = document.createElement("div");
      titleRow.className = "agent-plugin-row";

      const head = document.createElement("div");
      const title = document.createElement("h4");
      title.textContent = plugin.name;
      title.style.margin = "0";
      const meta = document.createElement("p");
      meta.className = "meta-note";
      meta.textContent = `${text(plugin.class)} • health ${text(plugin.health)}`;
      head.appendChild(title);
      head.appendChild(meta);

      const toggle = document.createElement("input");
      toggle.type = "checkbox";
      toggle.checked = Boolean(plugin.enabled);
      toggle.dataset.pluginToggle = plugin.id;
      titleRow.appendChild(head);
      titleRow.appendChild(toggle);
      card.appendChild(titleRow);

      const desc = document.createElement("p");
      desc.className = "agent-toggle-desc";
      desc.textContent = plugin.docs?.summary || plugin.docs?.help || agentControlPlaneText("No summary.");
      card.appendChild(desc);

      const badges = document.createElement("div");
      badges.className = "agent-skill-badges";
      [
        plugin.configured ? agentControlPlaneText("configured") : agentControlPlaneText("not configured"),
        plugin.loaded ? agentControlPlaneText("loaded") : "lazy",
        ...(Array.isArray(plugin.capabilities) ? plugin.capabilities.slice(0, 4) : []),
      ].forEach((label) => {
        const badge = document.createElement("span");
        badge.className = "agent-skill-tag";
        badge.textContent = label;
        badges.appendChild(badge);
      });
      card.appendChild(badges);

      if (Array.isArray(plugin.errors) && plugin.errors.length) {
        const errors = document.createElement("p");
        errors.className = "meta-note";
        errors.style.color = "var(--danger)";
        errors.textContent = plugin.errors.join(" | ");
        card.appendChild(errors);
      }

      const actions = document.createElement("div");
      actions.className = "agent-plugin-actions";
      const button = document.createElement("button");
      button.type = "button";
      button.className = "ghost-btn";
      button.dataset.pluginSelect = plugin.id;
      button.textContent = agentControlPlaneText("Configure");
      actions.appendChild(button);
      card.appendChild(actions);

      elements.agentPluginsList.appendChild(card);
    });
  }

  function renderSelectedPluginDetail() {
    const plugin = selectedPlugin();
    setNodeText(elements.agentPluginDetailTitle, plugin ? plugin.name : agentControlPlaneText("Select a plugin"));

    if (!plugin) {
      setNodeText(elements.agentPluginDetailMeta, agentControlPlaneText("No plugin selected."));
      if (elements.agentPluginConfigEnabled) {
        elements.agentPluginConfigEnabled.checked = false;
      }
      if (elements.agentPluginConfigForm) {
        elements.agentPluginConfigForm.innerHTML = "";
      }
      return;
    }

    setNodeText(
      elements.agentPluginDetailMeta,
      `${text(plugin.class)} • aliases: ${(plugin.aliases || []).join(", ") || "-"} • ${plugin.docs?.help || plugin.docs?.summary || agentControlPlaneText("No help available.")}`,
    );

    if (elements.agentPluginConfigEnabled) {
      elements.agentPluginConfigEnabled.checked = Boolean(plugin.enabled);
    }

    if (!elements.agentPluginConfigForm) {
      return;
    }

    elements.agentPluginConfigForm.innerHTML = "";
    const props = schemaProperties(plugin.config_schema);
    const propKeys = Object.keys(props);
    const usedKeys = new Set(propKeys);

    if (!propKeys.length) {
      const rawWrapper = document.createElement("label");
      rawWrapper.className = "field-group";
      const label = document.createElement("span");
      label.textContent = "Config JSON";
      const textarea = document.createElement("textarea");
      textarea.className = "input";
      textarea.rows = 8;
      textarea.dataset.pluginRawConfig = "true";
      textarea.value = formatJson(plugin.config || {});
      rawWrapper.appendChild(label);
      rawWrapper.appendChild(textarea);
      elements.agentPluginConfigForm.appendChild(rawWrapper);
      return;
    }

    propKeys.forEach((key) => {
      const field = renderSchemaField(document, key, props[key] || {}, plugin.config?.[key]);
      elements.agentPluginConfigForm.appendChild(field);
    });

    const extraConfig = Object.fromEntries(
      Object.entries(plugin.config || {}).filter(([key]) => !usedKeys.has(key)),
    );
    if (Object.keys(extraConfig).length) {
      const extraWrapper = document.createElement("label");
      extraWrapper.className = "field-group";
      const label = document.createElement("span");
      label.textContent = "Extra config (JSON)";
      const textarea = document.createElement("textarea");
      textarea.className = "input";
      textarea.rows = 4;
      textarea.dataset.pluginExtraConfig = "true";
      textarea.value = formatJson(extraConfig);
      extraWrapper.appendChild(label);
      extraWrapper.appendChild(textarea);
      elements.agentPluginConfigForm.appendChild(extraWrapper);
    }
  }

  function collectSelectedPluginConfig() {
    const plugin = selectedPlugin();
    if (!plugin) {
      throw new Error(agentControlPlaneText("No plugin selected."));
    }

    if (!elements.agentPluginConfigForm) {
      return plugin.config || {};
    }

    const raw = elements.agentPluginConfigForm.querySelector("textarea[data-plugin-raw-config='true']");
    if (raw) {
      return parseJsonInput(raw.value, {});
    }

    const output = {};
    const props = schemaProperties(plugin.config_schema);

    elements.agentPluginConfigForm.querySelectorAll("[data-schema-key]").forEach((input) => {
      const key = input.dataset.schemaKey || "";
      if (!key || !props[key]) {
        return;
      }
      if (input instanceof HTMLInputElement && input.type === "checkbox") {
        output[key] = coerceFormValue(input.checked, props[key]);
        return;
      }
      output[key] = coerceFormValue(input.value, props[key]);
    });

    const extra = elements.agentPluginConfigForm.querySelector("textarea[data-plugin-extra-config='true']");
    if (extra) {
      Object.assign(output, parseJsonInput(extra.value, {}));
    }

    return output;
  }

  async function saveSelectedPlugin() {
    const plugin = selectedPlugin();
    if (!plugin) {
      throw new Error(agentControlPlaneText("No plugin selected."));
    }

    const response = await fetchJson("/agent/plugins/config", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        plugin_id: plugin.id,
        enabled: Boolean(elements.agentPluginConfigEnabled?.checked),
        config: collectSelectedPluginConfig(),
      }),
    });

    setNodeText(elements.agentPluginFeedback, agentControlPlaneText`Plugin ${response.name} saved.`);
    await loadPlugins();
    setSelectedPlugin(plugin.id);
    status(agentControlPlaneText`Plugin ${response.id} updated.`);
    return response;
  }

  async function togglePlugin(pluginId, enabled) {
    const endpoint = enabled ? "/agent/plugins/enable" : "/agent/plugins/disable";
    const response = await fetchJson(endpoint, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ plugin_id: pluginId }),
    });
    await loadPlugins();
    setSelectedPlugin(pluginId);
    status(`Plugin ${response.id} ${enabled ? agentControlPlaneText("enabled") : agentControlPlaneText("disabled")}.`);
    return response;
  }

  async function loadPlugins() {
    const plugins = await fetchJson("/agent/plugins", { method: "GET" });
    pluginsCache = Array.isArray(plugins) ? plugins : [];
    if (!selectedPluginId || !findPlugin(selectedPluginId)) {
      selectedPluginId = pluginsCache[0]?.id || null;
    }
    renderPlugins();
    renderSelectedPluginDetail();
    syncMemorySection();
    syncRuntimeSources();
    return pluginsCache;
  }

  function syncPolicyEditors(config) {
    const agentRules = config?.tool_policy?.agent_overrides?.default || { allow: [], deny: [] };
    if (elements.agentToolProfileSelect && config?.tool_policy?.profile) {
      elements.agentToolProfileSelect.value = config.tool_policy.profile;
    }
    if (elements.agentPolicyAllowInput) {
      elements.agentPolicyAllowInput.value = Array.isArray(agentRules.allow) ? agentRules.allow.join("\n") : "";
    }
    if (elements.agentPolicyDenyInput) {
      elements.agentPolicyDenyInput.value = Array.isArray(agentRules.deny) ? agentRules.deny.join("\n") : "";
    }
  }

  function renderEffectivePolicy() {
    if (!elements.agentEffectivePolicyList) {
      return;
    }
    elements.agentEffectivePolicyList.innerHTML = "";
    const entries = Array.isArray(effectivePolicyCache?.entries) ? effectivePolicyCache.entries : [];
    if (!entries.length) {
      const empty = document.createElement("li");
      empty.className = "meta-note";
      empty.textContent = agentControlPlaneText("The effective policy is unavailable.");
      elements.agentEffectivePolicyList.appendChild(empty);
      return;
    }

    entries.forEach((entry) => {
      const item = document.createElement("li");
      item.className = "agent-policy-item";
      item.innerHTML = `
        <div>
          <strong>${entry.name}</strong>
          <p class="meta-note">${entry.description}</p>
        </div>
        <div class="agent-policy-badges">
          <span class="agent-skill-tag">${entry.allowed ? "allow" : "deny"}</span>
          <span class="agent-skill-tag">${text(entry.section)}</span>
          <span class="agent-skill-tag">${text(entry.risk)}</span>
          <span class="agent-skill-tag">${text(entry.final_rule)}</span>
        </div>
      `;
      elements.agentEffectivePolicyList.appendChild(item);
    });
  }

  async function loadToolPolicies(config = null) {
    const [catalog, effective, providerProfiles] = await Promise.all([
      fetchJson("/agent/tools/catalog", { method: "GET" }),
      fetchJson("/agent/tools/effective-policy", { method: "GET" }),
      fetchJson("/agent/provider-profiles", { method: "GET" }).catch(() => []),
    ]);
    toolCatalogCache = catalog;
    effectivePolicyCache = effective;
    providerProfilesCache = Array.isArray(providerProfiles) ? providerProfiles : [];
    toolsetsCache = Array.isArray(toolCatalogCache?.toolsets) ? toolCatalogCache.toolsets : [];

    if (elements.agentToolProfileSelect) {
      const profiles = Array.isArray(toolCatalogCache?.profiles) ? toolCatalogCache.profiles : [];
      const current = elements.agentToolProfileSelect.value;
      elements.agentToolProfileSelect.innerHTML = "";
      profiles.forEach((profile) => {
        const option = document.createElement("option");
        option.value = profile.id;
        option.textContent = `${profile.id} (${Array.isArray(profile.tools) ? profile.tools.length : 0} tools)`;
        elements.agentToolProfileSelect.appendChild(option);
      });
      elements.agentToolProfileSelect.value = effective.profile || config?.tool_policy?.profile || current || "coding";
    }

    if (elements.agentToolCatalogSummary) {
      const profiles = Array.isArray(toolCatalogCache?.profiles) ? toolCatalogCache.profiles.length : 0;
      const entries = Array.isArray(toolCatalogCache?.entries) ? toolCatalogCache.entries.length : 0;
      const toolsets = Array.isArray(toolCatalogCache?.toolsets) ? toolCatalogCache.toolsets.length : 0;
      elements.agentToolCatalogSummary.textContent = agentControlPlaneText`${profiles} profiles, ${toolsets} toolsets, ${entries} tools in the catalog.`;
    }

    if (config) {
      syncPolicyEditors(config);
      syncRuntimeConfigEditors(config);
    }

    renderEffectivePolicy();
    return effectivePolicyCache;
  }

  async function applyToolProfile() {
    const profile = text(elements.agentToolProfileSelect?.value, "coding");
    const response = await fetchJson("/agent/tools/profile", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ profile }),
    });
    effectivePolicyCache = response;
    setNodeText(elements.agentPolicyFeedback, agentControlPlaneText`Profile ${profile} applied.`);
    renderEffectivePolicy();
    await onToolPolicyChanged?.();
    status(agentControlPlaneText`Profile ${profile} applied.`);
    return response;
  }

  async function savePolicyOverrides() {
    const scope = text(elements.agentPolicyScopeSelect?.value, "agent");
    const response = await fetchJson("/agent/tools/allow-deny", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        scope,
        agent_id: scope === "agent" ? "default" : null,
        allow: splitPatterns(elements.agentPolicyAllowInput?.value),
        deny: splitPatterns(elements.agentPolicyDenyInput?.value),
        replace: true,
      }),
    });
    effectivePolicyCache = response;
    setNodeText(elements.agentPolicyFeedback, agentControlPlaneText`Overrides saved for ${scope}.`);
    renderEffectivePolicy();
    await onToolPolicyChanged?.();
    status(agentControlPlaneText`Policy updated for ${scope}.`);
    return response;
  }

  async function saveMemorySettings() {
    const memoryPlugin = findPlugin("memory");
    const nextConfig = {
      ...(memoryPlugin?.config && typeof memoryPlugin.config === "object" ? memoryPlugin.config : {}),
      backend: text(elements.agentMemoryBackendSelect?.value, "local"),
      compression_strategy: text(elements.agentMemoryCompressionSelect?.value, "adaptive"),
      local_enabled: Boolean(elements.agentMemoryLocalToggle?.checked),
    };

    const currentAgentConfig = await loadAgentConfig?.();
    if (currentAgentConfig && typeof currentAgentConfig === "object") {
      const nextAgentConfig = {
        ...currentAgentConfig,
        runtime_variant: text(elements.agentRuntimeVariantSelect?.value, currentAgentConfig.runtime_variant || "classic"),
        memory_profile: text(elements.agentMemoryProfileSelect?.value, currentAgentConfig.memory_profile || "balanced"),
        memory_snapshot_mode: text(elements.agentMemorySnapshotModeSelect?.value, currentAgentConfig.memory_snapshot_mode || "session"),
        session_search_enabled: elements.agentSessionSearchToggle
          ? Boolean(elements.agentSessionSearchToggle.checked)
          : Boolean(currentAgentConfig.session_search_enabled),
        persist_tool_events: elements.agentPersistToolEventsToggle
          ? Boolean(elements.agentPersistToolEventsToggle.checked)
          : Boolean(currentAgentConfig.persist_tool_events),
        default_toolset_id: text(elements.agentToolsetSelect?.value, currentAgentConfig.default_toolset_id || "general"),
        provider_profile_id: text(elements.agentProviderProfileSelect?.value, currentAgentConfig.provider_profile_id || "ollama-local"),
        gateway_mode: text(elements.agentGatewayModeSelect?.value, currentAgentConfig.gateway_mode || "local_only"),
      };

      await fetchJson("/agent/config", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(nextAgentConfig),
      });
      syncRuntimeConfigEditors(nextAgentConfig);
    }

    const response = await fetchJson("/agent/plugins/config", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        plugin_id: "memory",
        enabled: Boolean(elements.agentMemoryLocalToggle?.checked),
        config: nextConfig,
      }),
    });
    setNodeText(
      elements.agentMemoryFeedback,
      agentControlPlaneText`Memory ${response.enabled ? agentControlPlaneText("enabled") : agentControlPlaneText("disabled")} with backend ${text(nextConfig.backend)}. Runtime ${text(elements.agentRuntimeVariantSelect?.value, "classic")} • toolset ${text(elements.agentToolsetSelect?.value, "general")}.`,
    );
    await loadPlugins();
    status(agentControlPlaneText("Memory settings updated."));
    return response;
  }

  function renderBudgetTelemetry(payload) {
    if (!elements.agentBudgetTelemetry) {
      return;
    }
    if (!payload || typeof payload !== "object") {
      elements.agentBudgetTelemetry.textContent = agentControlPlaneText("No token budget data is available.");
      return;
    }

    const lines = [
      agentControlPlaneText`Session: ${text(payload.session_id)}`,
      agentControlPlaneText`Provider/model: ${text(payload.provider_id)}/${text(payload.model_id)}`,
      agentControlPlaneText`Profile: ${text(payload.model_profile)} • tools ${text(payload.tool_profile)}`,
      `Prompt: ${payload.prompt_tokens_estimate || 0}/${payload.max_prompt_tokens || 0} tokens`,
      agentControlPlaneText`Before compression: ${payload.prompt_tokens_before_compression || 0}`,
      agentControlPlaneText`History used: ${payload.history_messages_used || 0}/${payload.history_messages_total || 0}`,
      agentControlPlaneText`Summaries: ${payload.summary_entries || 0} • messages summarized ${payload.summarized_messages || 0}`,
      agentControlPlaneText`Tools in the prompt: ${payload.tools_in_prompt || 0}/${payload.tools_considered || 0}`,
      agentControlPlaneText`Critical: ${payload.critical ? agentControlPlaneText("yes") : agentControlPlaneText("no")}`,
      agentControlPlaneText`Updated: ${formatRelativeDate(payload.last_updated)}`,
    ];
    elements.agentBudgetTelemetry.textContent = lines.join("\n");
  }

  async function loadBudgetTelemetry() {
    try {
      const payload = await fetchJson("/agent/context/budget", { method: "GET" });
      renderBudgetTelemetry(payload);
      return payload;
    } catch (error) {
      renderBudgetTelemetry(null);
      return null;
    }
  }

  function buildRuntimeDiagnostics({ health, framework, runtime, plugins, channels, budget }) {
    const issues = [];
    if (health?.status !== "ok") {
      issues.push(agentControlPlaneText`Daemon reported ${text(health?.status)}`);
    }

    if (runtime && runtime.status && runtime.status !== "ok") {
      issues.push(agentControlPlaneText`Hermes runtime status: ${text(runtime.status)}`);
    }

    (plugins || [])
      .filter((plugin) => plugin.enabled && ((plugin.errors || []).length || String(plugin.health).includes("error")))
      .forEach((plugin) => {
        issues.push(agentControlPlaneText`Plugin ${plugin.id} error: ${(plugin.errors || [plugin.health]).join(" | ")}`);
      });

    (channels || []).forEach((channel) => {
      (channel.accounts || []).forEach((account) => {
        const state = account.health_state?.status || "unknown";
        if (!["healthy", "idle", "not_logged_in"].includes(state)) {
          issues.push(agentControlPlaneText`Channel ${channel.id}:${account.account_id} status: ${state}`);
        }
      });
    });

    if (budget?.critical) {
      issues.push(agentControlPlaneText`Critical token budget in session ${text(budget.session_id)}`);
    }

    return issues.length ? issues : [agentControlPlaneText("No critical problems detected.")];
  }

  function renderRuntimeDiagnostics(issues) {
    if (!elements.agentRuntimeDiagnosticsList) {
      return;
    }
    elements.agentRuntimeDiagnosticsList.innerHTML = "";
    issues.forEach((issue) => {
      const item = document.createElement("li");
      item.className = "agent-audit-item";
      item.textContent = issue;
      elements.agentRuntimeDiagnosticsList.appendChild(item);
    });
  }

  function renderRuntimeSummary({ health, framework, runtime, plugins, channels, budget }) {
    if (elements.agentRuntimeSummary) {
      const enabledPlugins = (plugins || []).filter((plugin) => plugin.enabled).length;
      const unhealthyChannels = (channels || []).reduce((count, channel) => count + (channel.accounts || []).filter((account) => {
        const state = account.health_state?.status || "unknown";
        return !["healthy", "idle", "not_logged_in"].includes(state);
      }).length, 0);
      elements.agentRuntimeSummary.textContent = agentControlPlaneText`daemon ${text(health?.status)} • framework ${framework} • active plugins ${enabledPlugins} • degraded channels ${unhealthyChannels}`;
    }

    if (elements.agentRuntimeFrameworkMeta) {
      elements.agentRuntimeFrameworkMeta.textContent = `Hermes • status ${text(runtime?.status || "ok")} • pid ${text(runtime?.pid)}`;
    }

    renderRuntimeDiagnostics(buildRuntimeDiagnostics({ health, framework, runtime, plugins, channels, budget }));
  }

  function syncRuntimeSources() {
    if (!elements.agentRuntimeLogSource) {
      return;
    }

    const mode = elements.agentRuntimeLogMode?.value || "channel";
    const previous = elements.agentRuntimeLogSource.value;
    elements.agentRuntimeLogSource.innerHTML = "";

    if (mode === "plugin") {
      pluginsCache.forEach((plugin) => {
        const option = document.createElement("option");
        option.value = plugin.id;
        option.textContent = plugin.name;
        elements.agentRuntimeLogSource.appendChild(option);
      });
      if (elements.agentRuntimeLogAccount) {
        elements.agentRuntimeLogAccount.disabled = true;
        elements.agentRuntimeLogAccount.innerHTML = '<option value="">n/a</option>';
      }
    } else {
      runtimeChannelsCache.forEach((channel) => {
        const option = document.createElement("option");
        option.value = channel.id;
        option.textContent = channel.name;
        elements.agentRuntimeLogSource.appendChild(option);
      });
      syncRuntimeAccounts();
    }

    if (previous) {
      elements.agentRuntimeLogSource.value = previous;
    }
  }

  function syncRuntimeAccounts() {
    if (!elements.agentRuntimeLogAccount) {
      return;
    }
    const mode = elements.agentRuntimeLogMode?.value || "channel";
    if (mode === "plugin") {
      elements.agentRuntimeLogAccount.disabled = true;
      elements.agentRuntimeLogAccount.innerHTML = '<option value="">n/a</option>';
      return;
    }

    const channelId = elements.agentRuntimeLogSource?.value;
    const channel = runtimeChannelsCache.find((entry) => entry.id === channelId);
    elements.agentRuntimeLogAccount.disabled = false;
    elements.agentRuntimeLogAccount.innerHTML = '<option value="">Todas contas</option>';
    (channel?.accounts || []).forEach((account) => {
      const option = document.createElement("option");
      option.value = account.account_id;
      option.textContent = account.account_id;
      elements.agentRuntimeLogAccount.appendChild(option);
    });
  }

  function renderRuntimeLogEntries(entries) {
    if (!elements.agentRuntimeLogList) {
      return;
    }
    elements.agentRuntimeLogList.innerHTML = "";
    if (!entries.length) {
      const empty = document.createElement("li");
      empty.className = "meta-note";
      empty.textContent = agentControlPlaneText("No events match the current filter.");
      elements.agentRuntimeLogList.appendChild(empty);
      return;
    }

    entries.forEach((entry) => {
      const item = document.createElement("li");
      item.className = "agent-audit-item";
      item.textContent = entry;
      elements.agentRuntimeLogList.appendChild(item);
    });
  }

  async function loadRuntimeLogs() {
    const mode = elements.agentRuntimeLogMode?.value || "channel";
    if (mode === "plugin") {
      const plugin = findPlugin(elements.agentRuntimeLogSource?.value);
      const entries = (plugin?.errors || []).map((error) => `${plugin.id} • ${error}`);
      renderRuntimeLogEntries(entries);
      return entries;
    }

    const params = new URLSearchParams();
    if (elements.agentRuntimeLogSource?.value) {
      params.set("channel", elements.agentRuntimeLogSource.value);
    }
    if (elements.agentRuntimeLogAccount?.value) {
      params.set("account_id", elements.agentRuntimeLogAccount.value);
    }
    params.set("limit", "20");
    const logs = await fetchJson(`/agent/channels/logs?${params.toString()}`, { method: "GET", headers: { "x-channel-protocol-version": "v1" } });
    const entries = (Array.isArray(logs) ? logs : []).map((entry) => {
      const when = formatRelativeDate(entry.timestamp);
      return `${when} • ${entry.channel}:${entry.account_id} • ${text(entry.action || entry.operation)} • ${text(entry.result || entry.status)}${entry.error ? ` • ${entry.error}` : ""}`;
    });
    renderRuntimeLogEntries(entries);
    return entries;
  }

  async function loadRuntimeHealth() {
    const [health, plugins, channels, budget, agentConfig] = await Promise.all([
      fetchJson("/health", { method: "GET" }),
      fetchJson("/agent/plugins", { method: "GET" }),
      fetchJson("/agent/channels/status", { method: "GET", headers: { "x-channel-protocol-version": "v1" } }),
      loadBudgetTelemetry(),
      loadAgentConfig ? loadAgentConfig().catch(() => null) : Promise.resolve(null),
    ]);
    const framework = "hermes";
    const runtime = { status: "ok" };
    runtimeChannelsCache = Array.isArray(channels) ? channels : [];
    pluginsCache = Array.isArray(plugins) ? plugins : pluginsCache;
    renderPlugins();
    renderSelectedPluginDetail();
    syncMemorySection();
    syncRuntimeSources();
    renderRuntimeSummary({
      health,
      framework,
      runtime,
      plugins: pluginsCache,
      channels: runtimeChannelsCache,
      budget,
    });
    if (agentConfig) {
      syncRuntimeConfigEditors(agentConfig);
      if (elements.agentRuntimeSummary) {
        const enabledPlugins = pluginsCache.filter((plugin) => plugin.enabled).length;
        const unhealthyChannels = runtimeChannelsCache.reduce(
          (count, channel) =>
            count +
            (channel.accounts || []).filter((account) => {
              const state = account.health_state?.status || "unknown";
              return !["healthy", "idle", "not_logged_in"].includes(state);
            }).length,
          0,
        );
        elements.agentRuntimeSummary.textContent =
          agentControlPlaneText`daemon ${text(health?.status)} • framework ${framework} • runtime ${text(agentConfig.runtime_variant, "classic")} • toolset ${text(agentConfig.default_toolset_id, "general")} • provider profile ${text(agentConfig.provider_profile_id, "ollama-local")} • active plugins ${enabledPlugins} • degraded channels ${unhealthyChannels}`;
      }
    }
    await loadRuntimeLogs();
    return { health, framework, runtime, plugins: pluginsCache, channels: runtimeChannelsCache, budget };
  }

  function updateRangeLabel(input, output, suffix = "") {
    if (!input || !output) {
      return;
    }
    output.textContent = `${input.value}${suffix}`;
  }

  function bindEvents() {
    elements.agentPluginsList?.addEventListener("click", async (event) => {
      const target = event.target instanceof HTMLElement ? event.target : null;
      const selectButton = target?.closest("[data-plugin-select]");
      if (selectButton) {
        setSelectedPlugin(selectButton.dataset.pluginSelect || "");
      }
    });

    elements.agentPluginsList?.addEventListener("change", async (event) => {
      const target = event.target instanceof HTMLInputElement ? event.target : null;
      if (!target?.dataset.pluginToggle) {
        return;
      }
      try {
        await togglePlugin(target.dataset.pluginToggle, target.checked);
      } catch (error) {
        target.checked = !target.checked;
        setNodeText(elements.agentPluginFeedback, agentControlPlaneText`Could not change the plugin: ${error.message}`);
      }
    });

    elements.agentPluginsRefreshBtn?.addEventListener("click", () => {
      void loadPlugins();
    });

    elements.agentPluginSaveBtn?.addEventListener("click", async () => {
      try {
        await saveSelectedPlugin();
      } catch (error) {
        setNodeText(elements.agentPluginFeedback, agentControlPlaneText`Could not save the plugin: ${error.message}`);
      }
    });

    elements.agentPluginResetBtn?.addEventListener("click", () => {
      renderSelectedPluginDetail();
      setNodeText(elements.agentPluginFeedback, agentControlPlaneText("Plugin form restored."));
    });

    elements.agentToolProfileApplyBtn?.addEventListener("click", async () => {
      try {
        await applyToolProfile();
      } catch (error) {
        setNodeText(elements.agentPolicyFeedback, agentControlPlaneText`Could not change the profile: ${error.message}`);
      }
    });

    elements.agentPolicySaveBtn?.addEventListener("click", async () => {
      try {
        await savePolicyOverrides();
      } catch (error) {
        setNodeText(elements.agentPolicyFeedback, agentControlPlaneText`Could not save the policy: ${error.message}`);
      }
    });

    elements.agentPolicyResetBtn?.addEventListener("click", async () => {
      try {
        const config = await loadAgentConfig?.();
        syncPolicyEditors(config);
        setNodeText(elements.agentPolicyFeedback, agentControlPlaneText("Restored overrides from the daemon."));
      } catch (error) {
        setNodeText(elements.agentPolicyFeedback, agentControlPlaneText`Could not restore the policy: ${error.message}`);
      }
    });

    elements.agentMemorySaveBtn?.addEventListener("click", async () => {
      try {
        await saveMemorySettings();
      } catch (error) {
        setNodeText(elements.agentMemoryFeedback, agentControlPlaneText`Could not save memory settings: ${error.message}`);
      }
    });

    elements.agentBudgetRefreshBtn?.addEventListener("click", () => {
      void loadBudgetTelemetry();
    });

    elements.agentRuntimeRefreshBtn?.addEventListener("click", () => {
      void loadRuntimeHealth();
    });

    elements.agentRuntimeLogMode?.addEventListener("change", () => {
      syncRuntimeSources();
      void loadRuntimeLogs();
    });

    elements.agentRuntimeLogSource?.addEventListener("change", () => {
      syncRuntimeAccounts();
      void loadRuntimeLogs();
    });

    elements.agentRuntimeLogAccount?.addEventListener("change", () => {
      void loadRuntimeLogs();
    });

    updateRangeLabel(elements.agentMaxPromptInput, elements.agentMaxPromptValue, " tokens");
    updateRangeLabel(elements.agentMaxHistoryInput, elements.agentMaxHistoryValue, " msgs");
    updateRangeLabel(elements.agentMaxToolsInput, elements.agentMaxToolsValue, " tools");

    elements.agentMaxPromptInput?.addEventListener("input", () => {
      updateRangeLabel(elements.agentMaxPromptInput, elements.agentMaxPromptValue, " tokens");
    });
    elements.agentMaxHistoryInput?.addEventListener("input", () => {
      updateRangeLabel(elements.agentMaxHistoryInput, elements.agentMaxHistoryValue, " msgs");
    });
    elements.agentMaxToolsInput?.addEventListener("input", () => {
      updateRangeLabel(elements.agentMaxToolsInput, elements.agentMaxToolsValue, " tools");
    });
  }

  bindEvents();

  return {
    loadPlugins,
    loadToolPolicies,
    loadRuntimeHealth,
    loadBudgetTelemetry,
    syncPolicyEditors,
    syncMemorySection,
  };
}
