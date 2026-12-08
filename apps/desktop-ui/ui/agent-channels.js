const agentChannelsText = globalThis.MLXPilotLocale?.createTranslator("agent-channels") ??
  ((message, ...values) => typeof message === "string" ? message : String.raw({ raw: message }, ...values));

function escapeHtml(value) {
  return String(value ?? "").replace(/[&<>"']/g, c => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  })[c]);
}

const CHANNEL_PROTOCOL_VERSION = "v1";
const CHANNEL_PROTOCOL_HEADER = "x-channel-protocol-version";

function parseOptionalJsonInput(rawValue, fallback = {}) {
  const text = String(rawValue || "").trim();
  if (!text) {
    return fallback;
  }
  return JSON.parse(text);
}

function parseCredentialsInput(rawValue, family) {
  const text = String(rawValue || "").trim();
  if (!text) {
    return null;
  }
  if (text.startsWith("{")) {
    return JSON.parse(text);
  }
  return family === "webhook_http_v1" ? { webhook_url: text } : { token: text };
}

export function createAgentChannelsController({
  elements,
  fetchJson,
  promptText,
  confirmAction,
  showChannelLoginDialog,
  renderQrCode,
}) {
  let channelsCache = [];

  function protocolHeaders(extra = {}) {
    return {
      ...extra,
      [CHANNEL_PROTOCOL_HEADER]: CHANNEL_PROTOCOL_VERSION,
    };
  }

  function findChannelView(channelId) {
    return channelsCache.find((channel) => channel.id === channelId) || null;
  }

  function findAccountView(channelId, accountId) {
    const channel = findChannelView(channelId);
    return channel?.accounts?.find((entry) => entry.account_id === accountId) || null;
  }

  function channelCapabilitySet(channel, account = null) {
    return new Set([
      ...(Array.isArray(channel?.capabilities) ? channel.capabilities : []),
      ...(Array.isArray(account?.capabilities) ? account.capabilities : []),
    ]);
  }

  function supportsQrLogin(channel, account) {
    return channelCapabilitySet(channel, account).has("qr-login");
  }

  function loginActionLabel(channel, account) {
    const capabilities = channelCapabilitySet(channel, account);
    const protocolFamily = String(channel?.protocol_family || "").toLowerCase();
    if (capabilities.has("qr-login") || channel?.id === "whatsapp") {
      return agentChannelsText("Connect with QR");
    }
    if (
      capabilities.has("bot-token")
      || capabilities.has("access-token")
      || protocolFamily.includes("token_bot")
      || protocolFamily.includes("oauth")
    ) {
      return agentChannelsText("Authenticate");
    }
    if (protocolFamily.includes("bridge")) {
      return agentChannelsText("Enable");
    }
    return "Login";
  }

  function nonEmptyDetails(details) {
    return Boolean(
      details
      && typeof details === "object"
      && !Array.isArray(details)
      && Object.keys(details).length,
    );
  }

  function extractAccountQrPayload(account = null) {
    const qrCode = typeof account?.session?.qr_code === "string" && account.session.qr_code.trim()
      ? account.session.qr_code.trim()
      : "";
    const qrDataUrl = typeof account?.session?.qr_image_data_url === "string"
      && account.session.qr_image_data_url.trim()
      ? account.session.qr_image_data_url.trim()
      : "";
    return { qrCode, qrDataUrl };
  }

  async function presentChannelLoginDialog(channelId, accountId, response) {
    if (typeof showChannelLoginDialog !== "function") {
      return;
    }
    const channel = findChannelView(channelId);
    const account = channel?.accounts?.find((entry) => entry.account_id === accountId) || null;
    const details = nonEmptyDetails(response?.details) ? response.details : null;
    const { qrCode: sessionQrCode, qrDataUrl: sessionQrDataUrl } = extractAccountQrPayload(account);
    const qrCode = typeof details?.qr_code === "string" && details.qr_code.trim()
      ? details.qr_code.trim()
      : sessionQrCode;
    const qrDataUrl = typeof details?.qr_image_data_url === "string" && details.qr_image_data_url.trim()
      ? details.qr_image_data_url.trim()
      : sessionQrDataUrl;

    if (!qrCode && !qrDataUrl && !details) {
      return;
    }

    await showChannelLoginDialog({
      title: `${channel?.name || channelId} • ${accountId}`,
      channelName: channel?.name || channelId,
      channelId,
      accountId,
      status: response?.status || account?.session?.status || "connected",
      message: response?.message || "",
      qrCode: qrCode || null,
      qrDataUrl: qrDataUrl || null,
      details,
      sessionState: account?.session || null,
    });
  }

  function nonEmptyObject(value) {
    return Boolean(
      value
      && typeof value === "object"
      && !Array.isArray(value)
      && Object.keys(value).length,
    );
  }

  function onboardingBlueprint(channel, account = null) {
    if (!channel) {
      return {
        title: agentChannelsText("Select a channel for setup instructions"),
        summary: agentChannelsText("Setup instructions depend on whether the channel uses a local QR code, a bot token, or an external bridge."),
        credentialLabel: agentChannelsText("Credential (token or JSON)"),
        credentialPlaceholder: agentChannelsText('{"token":"..."} or xoxb-...'),
        credentialHint: agentChannelsText("Paste a token or JSON, depending on the channel."),
        metadataLabel: "Metadata (JSON)",
        metadataPlaceholder: '{"workspace":"ops"}',
        routingLabel: "Routing defaults (JSON)",
        routingPlaceholder: '{"target":"#alerts"}',
        adapterLabel: "Adapter config (JSON)",
        adapterPlaceholder: agentChannelsText('{"endpoint":"https://bridge.example","token":"..."}'),
        steps: [
          agentChannelsText("Select a channel."),
          agentChannelsText("Save an account."),
          agentChannelsText("Follow the sign-in instructions for the channel."),
        ],
      };
    }

    const capabilities = channelCapabilitySet(channel, account);
    const protocolFamily = String(channel.protocol_family || "").toLowerCase();
    const docsSummary = channel.docs?.summary || channel.docs?.help || agentChannelsText("No summary is available for this channel.");
    const bridgeMode = protocolFamily.includes("bridge") || protocolFamily.includes("webhook") || capabilities.has("bridge-http");
    const qrMode = capabilities.has("qr-login") || channel.id === "whatsapp";
    const botTokenMode = capabilities.has("bot-token") || protocolFamily.includes("token_bot");
    const accessTokenMode = capabilities.has("access-token") || protocolFamily.includes("oauth");

    if (bridgeMode) {
      return {
        title: agentChannelsText`${channel.name} • External bridge`,
        summary: agentChannelsText`${docsSummary} This connector requires an external bridge or webhook.`,
        credentialLabel: protocolFamily.includes("webhook") ? agentChannelsText("Webhook URL") : agentChannelsText("Bridge credential (JSON)"),
        credentialPlaceholder: protocolFamily.includes("webhook") ? "https://…" : '{"base_url":"https://…","token":"…"}',
        credentialHint: protocolFamily.includes("webhook") ? agentChannelsText("Paste the incoming webhook URL from the service.") : agentChannelsText("Enter the base_url and the bridge token if required."),
        metadataLabel: agentChannelsText("Operational metadata (JSON)"),
        metadataPlaceholder: '{"workspace":"ops","owner":"team-messaging"}',
        routingLabel: "Routing defaults (JSON)",
        routingPlaceholder: '{"target":"#alerts"}',
        adapterLabel: agentChannelsText("Bridge adapter configuration (JSON)"),
        adapterPlaceholder: "{}",
        steps: [
          agentChannelsText("Set up the channel's external bridge or webhook."),
          agentChannelsText("Enter the access information in the credential field."),
          agentChannelsText("Save the account, then sign in or run a probe."),
          agentChannelsText("Send a test message to verify delivery."),
        ],
      };
    }

    if (protocolFamily === "matrix_http_v1" || protocolFamily === "irc_tcp_v1") {
      const matrix = protocolFamily === "matrix_http_v1";
      return {
        title: channel.name, summary: docsSummary, steps: [],
        credentialLabel: agentChannelsText("Credentials (JSON)"),
        credentialPlaceholder: matrix ? '{"homeserver":"https://…","token":"…"}' : agentChannelsText('{"server":"irc.example","port":6667,"nick":"team"}'),
        credentialHint: matrix ? agentChannelsText("Enter the homeserver and the Matrix account token.") : agentChannelsText("Enter the IRC server, port, and nickname."),
        metadataLabel: agentChannelsText("Metadata"), routingLabel: agentChannelsText("Routing"), adapterLabel: agentChannelsText("Adapter"),
        metadataPlaceholder: "{}", routingPlaceholder: "{}", adapterPlaceholder: "{}",
      };
    }
    if (qrMode) {
      return {
        title: agentChannelsText`${channel.name} • Local QR session`,
        summary: agentChannelsText`${docsSummary} This channel connects through a local session and a QR code.`,
        credentialLabel: agentChannelsText("Credential (optional for local QR sign-in)"),
        credentialPlaceholder: "",
        credentialHint: agentChannelsText("For local QR sign-in, save the account and select Connect with QR."),
        metadataLabel: agentChannelsText("Account metadata (JSON)"),
        metadataPlaceholder: agentChannelsText('{"profile":"personal"}'),
        routingLabel: "Routing defaults (JSON)",
        routingPlaceholder: agentChannelsText('{"target":"@customer"}'),
        adapterLabel: agentChannelsText("Session adapter configuration (JSON)"),
        adapterPlaceholder: '{"backend":"embedded"}',
        steps: [
          agentChannelsText("Save the account without a token if you don't have one."),
          agentChannelsText("Select Connect with QR to start a local session."),
          agentChannelsText("Scan the QR code. Select Show QR to open it again."),
          agentChannelsText("Run a probe, then select Send test to verify the account."),
        ],
      };
    }

    if (botTokenMode || accessTokenMode) {
      return {
        title: agentChannelsText`${channel.name} • Authentication token`,
        summary: agentChannelsText`${docsSummary} This channel usually requires a token or JSON credentials.`,
        credentialLabel: botTokenMode ? agentChannelsText("Bot token or JSON") : agentChannelsText("Access token or JSON"),
        credentialPlaceholder: botTokenMode ? "123456:ABC-DEF..." : '{"access_token":"..."}',
        credentialHint: agentChannelsText("Paste a token or JSON containing token or access_token, depending on the adapter."),
        metadataLabel: "Metadata (JSON)",
        metadataPlaceholder: '{"workspace":"ops"}',
        routingLabel: "Routing defaults (JSON)",
        routingPlaceholder: '{"target":"#alerts"}',
        adapterLabel: agentChannelsText("Additional adapter configuration (JSON)"),
        adapterPlaceholder: agentChannelsText('{"base_url":"https://api.example","workspace":"ops"}'),
        steps: [
          agentChannelsText("Paste the token into the credential field."),
          agentChannelsText("Save the account, then sign in to verify the token."),
          agentChannelsText("Run a probe to check the integration."),
          agentChannelsText("Send a test message to the intended destination."),
        ],
      };
    }

    return {
      title: agentChannelsText`${channel.name} • Standard setup`,
      summary: docsSummary,
      credentialLabel: agentChannelsText("Credential (token or JSON)"),
      credentialPlaceholder: '{"token":"..."}',
      credentialHint: agentChannelsText("Use JSON if the adapter needs multiple fields."),
      metadataLabel: "Metadata (JSON)",
      metadataPlaceholder: '{"workspace":"ops"}',
      routingLabel: "Routing defaults (JSON)",
      routingPlaceholder: '{"target":"#alerts"}',
      adapterLabel: "Adapter config (JSON)",
      adapterPlaceholder: '{"endpoint":"https://..."}',
      steps: [
        agentChannelsText("Save the account with the required configuration."),
        agentChannelsText("Sign in or run a probe to check the connection."),
        agentChannelsText("Send a test message to finish setup."),
      ],
    };
  }

  function renderSelectedChannelOnboarding(channel, account = null) {
    const blueprint = onboardingBlueprint(channel, account);

    if (elements.agentChannelOnboardingTitle) {
      elements.agentChannelOnboardingTitle.textContent = blueprint.title;
    }
    if (elements.agentChannelOnboardingSummary) {
      elements.agentChannelOnboardingSummary.textContent = blueprint.summary;
    }
    if (elements.agentChannelOnboardingSteps) {
      elements.agentChannelOnboardingSteps.innerHTML = (blueprint.steps || [])
        .map((step) => `<li>${escapeHtml(step)}</li>`)
        .join("");
    }
    if (elements.agentChannelCredentialsLabel) {
      elements.agentChannelCredentialsLabel.textContent = blueprint.credentialLabel;
    }
    if (elements.agentChannelCredentialHint) {
      elements.agentChannelCredentialHint.textContent = blueprint.credentialHint;
    }
    if (elements.agentChannelCredentialsInput && !elements.agentChannelCredentialsInput.value) {
      elements.agentChannelCredentialsInput.placeholder = blueprint.credentialPlaceholder;
    }
    if (elements.agentChannelMetadataLabel) {
      elements.agentChannelMetadataLabel.textContent = blueprint.metadataLabel;
    }
    if (elements.agentChannelMetadataInput && !elements.agentChannelMetadataInput.value) {
      elements.agentChannelMetadataInput.placeholder = blueprint.metadataPlaceholder;
    }
    if (elements.agentChannelRoutingDefaultsLabel) {
      elements.agentChannelRoutingDefaultsLabel.textContent = blueprint.routingLabel;
    }
    if (elements.agentChannelRoutingDefaultsInput && !elements.agentChannelRoutingDefaultsInput.value) {
      elements.agentChannelRoutingDefaultsInput.placeholder = blueprint.routingPlaceholder;
    }
    if (elements.agentChannelAdapterConfigLabel) {
      elements.agentChannelAdapterConfigLabel.textContent = blueprint.adapterLabel;
    }
    if (elements.agentChannelAdapterConfigInput && !elements.agentChannelAdapterConfigInput.value) {
      elements.agentChannelAdapterConfigInput.placeholder = blueprint.adapterPlaceholder;
    }
  }

  function setSessionActionButton(button, {
    label = null,
    hidden = false,
    disabled = false,
  } = {}) {
    if (!button) {
      return;
    }
    if (label) {
      button.textContent = label;
    }
    button.hidden = Boolean(hidden);
    button.disabled = Boolean(disabled);
  }

  function renderSessionCapabilityBadges(capabilities) {
    if (!elements.agentChannelSessionCapabilities) {
      return;
    }
    const values = Array.from(capabilities || []).sort();
    elements.agentChannelSessionCapabilities.innerHTML = values.map(
      (capability) => `<span class="agent-skill-tag">${escapeHtml(capability)}</span>`,
    ).join("");
  }

  function clearSelectedAccountQr() {
    if (elements.agentChannelQrPanel) {
      elements.agentChannelQrPanel.hidden = true;
    }
    if (elements.agentChannelQrText) {
      elements.agentChannelQrText.textContent = "-";
    }
    const qrFrame = elements.agentChannelQrCanvas?.parentElement;
    if (qrFrame) {
      qrFrame.classList.remove("qr-fallback");
    }
    if (elements.agentChannelQrCanvas) {
      elements.agentChannelQrCanvas.hidden = false;
      const context = elements.agentChannelQrCanvas.getContext?.("2d");
      if (context) {
        context.clearRect(
          0,
          0,
          elements.agentChannelQrCanvas.width,
          elements.agentChannelQrCanvas.height,
        );
      }
    }
    if (elements.agentChannelQrImage) {
      elements.agentChannelQrImage.hidden = true;
      elements.agentChannelQrImage.removeAttribute("src");
    }
  }

  function renderSelectedAccountQr(qrCode, qrDataUrl = "") {
    if (!qrCode && !qrDataUrl) {
      clearSelectedAccountQr();
      return;
    }

    if (elements.agentChannelQrPanel) {
      elements.agentChannelQrPanel.hidden = false;
    }
    if (elements.agentChannelQrText) {
      elements.agentChannelQrText.textContent = qrDataUrl
        ? agentChannelsText("QR image provided by the daemon.")
        : qrCode;
    }
    const qrFrame = elements.agentChannelQrCanvas?.parentElement;
    qrFrame?.classList.remove("qr-fallback");

    if (qrDataUrl && elements.agentChannelQrImage) {
      if (elements.agentChannelQrCanvas) {
        elements.agentChannelQrCanvas.hidden = true;
      }
      elements.agentChannelQrImage.src = qrDataUrl;
      elements.agentChannelQrImage.hidden = false;
      return;
    }

    if (elements.agentChannelQrImage) {
      elements.agentChannelQrImage.hidden = true;
      elements.agentChannelQrImage.removeAttribute("src");
    }

    if (typeof renderQrCode === "function" && elements.agentChannelQrCanvas) {
      elements.agentChannelQrCanvas.hidden = false;
      renderQrCode(elements.agentChannelQrCanvas, qrCode, { width: 220 })
        .catch(() => {
          qrFrame?.classList.add("qr-fallback");
          if (elements.agentChannelQrCanvas) {
            elements.agentChannelQrCanvas.hidden = true;
          }
        });
      return;
    }

    if (qrFrame) {
      qrFrame.classList.add("qr-fallback");
    }
    if (elements.agentChannelQrCanvas) {
      elements.agentChannelQrCanvas.hidden = true;
    }
  }

  function selectedChannelId() {
    return elements.agentChannelSelect?.value || "";
  }

  function selectedAccountId() {
    return String(elements.agentChannelAccountIdInput?.value || "").trim();
  }

  function updateSelectedAccountUi() {
    const channelId = selectedChannelId();
    const accountId = selectedAccountId();
    const channel = findChannelView(channelId);
    const account = findAccountView(channelId, accountId);
    const capabilities = channelCapabilitySet(channel, account);
    const { qrCode, qrDataUrl } = extractAccountQrPayload(account);

    renderSessionCapabilityBadges(capabilities);
    renderSelectedChannelOnboarding(channel, account);

    if (elements.agentChannelSessionTitle) {
      elements.agentChannelSessionTitle.textContent = channel
        ? `${channel.name}${accountId ? ` • ${accountId}` : ""}`
        : agentChannelsText("Select a channel and an account");
    }

    if (!channel) {
      if (elements.agentChannelSessionStatus) {
        elements.agentChannelSessionStatus.textContent = agentChannelsText("Select a channel to configure the connection.");
      }
      if (elements.agentChannelSessionMeta) {
        elements.agentChannelSessionMeta.textContent = "-";
      }
      setSessionActionButton(elements.agentChannelLoginBtn, { hidden: false, disabled: true, label: "Login" });
      setSessionActionButton(elements.agentChannelLogoutBtn, { hidden: false, disabled: true });
      setSessionActionButton(elements.agentChannelShowQrBtn, { hidden: true, disabled: true });
      clearSelectedAccountQr();
      return;
    }

    if (!accountId) {
      if (elements.agentChannelSessionStatus) {
        elements.agentChannelSessionStatus.textContent = agentChannelsText("Enter an account ID or select an existing account to sign in.");
      }
      if (elements.agentChannelSessionMeta) {
        elements.agentChannelSessionMeta.textContent = agentChannelsText`Channel ${channel.name} • protocol ${channel.protocol_family}`;
      }
      setSessionActionButton(elements.agentChannelLoginBtn, {
        hidden: false,
        disabled: true,
        label: loginActionLabel(channel, null),
      });
      setSessionActionButton(elements.agentChannelLogoutBtn, { hidden: false, disabled: true });
      setSessionActionButton(elements.agentChannelShowQrBtn, { hidden: true, disabled: true });
      clearSelectedAccountQr();
      return;
    }

    if (!account) {
      if (elements.agentChannelSessionStatus) {
        elements.agentChannelSessionStatus.textContent = agentChannelsText("Save the account before signing in or out or showing its QR code.");
      }
      if (elements.agentChannelSessionMeta) {
        elements.agentChannelSessionMeta.textContent = agentChannelsText`Channel ${channel.name} • protocol ${channel.protocol_family} • account not saved`;
      }
      setSessionActionButton(elements.agentChannelLoginBtn, {
        hidden: false,
        disabled: true,
        label: loginActionLabel(channel, null),
      });
      setSessionActionButton(elements.agentChannelLogoutBtn, { hidden: false, disabled: true });
      setSessionActionButton(elements.agentChannelShowQrBtn, { hidden: true, disabled: true });
      clearSelectedAccountQr();
      return;
    }

    if (elements.agentChannelSessionStatus) {
      elements.agentChannelSessionStatus.textContent = agentChannelsText`Session ${account.session?.status || "idle"} • health ${account.health_state?.status || "-"}`;
    }
    if (elements.agentChannelSessionMeta) {
      const parts = [
        agentChannelsText`Channel ${channel.name}`,
        agentChannelsText`protocol ${channel.protocol_family}`,
        agentChannelsText`credential ${account.credentials_ref || agentChannelsText("not set")}`,
      ];
      if (account.is_default) {
        parts.push(agentChannelsText("default account"));
      }
      if (account.session?.session_dir) {
        parts.push(agentChannelsText`session ${account.session.session_dir}`);
      }
      if (nonEmptyObject(account.adapter_config)) {
        parts.push(agentChannelsText("adapter configured"));
      }
      elements.agentChannelSessionMeta.textContent = parts.join(" • ");
    }
    if (elements.agentChannelCredentialsInput && account.credentials_ref) {
      elements.agentChannelCredentialsInput.placeholder = agentChannelsText("Saved credential · leave blank to keep it");
    }

    setSessionActionButton(elements.agentChannelLoginBtn, {
      hidden: false,
      disabled: !account.enabled,
      label: loginActionLabel(channel, account),
    });
    setSessionActionButton(elements.agentChannelLogoutBtn, {
      hidden: false,
      disabled: !account.session?.status || account.session.status === "idle" || account.session.status === "logged_out",
    });
    setSessionActionButton(elements.agentChannelShowQrBtn, {
      hidden: !supportsQrLogin(channel, account) || (!qrCode && !qrDataUrl),
      disabled: !qrCode && !qrDataUrl,
    });

    renderSelectedAccountQr(qrCode, qrDataUrl);
  }

  function syncSelectedChannelAccount(channelId) {
    const currentAccountId = selectedAccountId();
    if (!channelId) {
      updateSelectedAccountUi();
      return;
    }

    if (currentAccountId) {
      const existingAccount = findAccountView(channelId, currentAccountId);
      if (existingAccount) {
        populateChannelForm(channelId, currentAccountId);
        return;
      }
      updateSelectedAccountUi();
      return;
    }

    const channel = findChannelView(channelId);
    const preferredAccountId = channel?.accounts?.find((entry) => entry.is_default)?.account_id
      || channel?.accounts?.[0]?.account_id
      || "";
    if (preferredAccountId) {
      populateChannelForm(channelId, preferredAccountId);
      return;
    }
    updateSelectedAccountUi();
  }

  function syncAgentAccountOptions(channelId) {
    const channel = findChannelView(channelId);
    const accountOptions = (channel?.accounts || []).map((account) => {
      const suffix = account.is_default ? " (default)" : "";
      return `<option value="${escapeHtml(account.account_id)}">${escapeHtml(account.account_id)}${suffix}</option>`;
    }).join("");

    if (elements.agentSendAccountSelect) {
      const selected = elements.agentSendAccountSelect.value;
      elements.agentSendAccountSelect.innerHTML = agentChannelsText`<option value="">Resolve automatically</option>${accountOptions}`;
      if (selected) {
        elements.agentSendAccountSelect.value = selected;
      }
    }
    if (elements.agentChannelLogsAccountSelect) {
      const selected = elements.agentChannelLogsAccountSelect.value;
      elements.agentChannelLogsAccountSelect.innerHTML = agentChannelsText`<option value="">All accounts</option>${accountOptions}`;
      if (selected) {
        elements.agentChannelLogsAccountSelect.value = selected;
      }
    }
  }

  function syncAgentLogsAccountOptions(channelId) {
    const channel = findChannelView(channelId);
    const accountOptions = (channel?.accounts || []).map((account) => {
      const suffix = account.is_default ? " (default)" : "";
      return `<option value="${escapeHtml(account.account_id)}">${escapeHtml(account.account_id)}${suffix}</option>`;
    }).join("");

    if (elements.agentChannelLogsAccountSelect) {
      const selected = elements.agentChannelLogsAccountSelect.value;
      elements.agentChannelLogsAccountSelect.innerHTML = agentChannelsText`<option value="">All accounts</option>${accountOptions}`;
      if (selected) {
        elements.agentChannelLogsAccountSelect.value = selected;
      }
    }
  }

  function syncAgentChannelSelectors() {
    const currentChannel = elements.agentChannelSelect?.value || elements.agentSendChannelSelect?.value || "";
    const options = channelsCache.map(
      (channel) => `<option value="${escapeHtml(channel.id)}">${escapeHtml(channel.name)}</option>`
    ).join("");

    if (elements.agentChannelSelect) {
      elements.agentChannelSelect.innerHTML = options;
      if (currentChannel) {
        elements.agentChannelSelect.value = currentChannel;
      }
    }
    if (elements.agentSendChannelSelect) {
      elements.agentSendChannelSelect.innerHTML = options;
      if (currentChannel) {
        elements.agentSendChannelSelect.value = currentChannel;
      }
    }
    if (elements.agentChannelLogsChannelSelect) {
      const selected = elements.agentChannelLogsChannelSelect.value;
      elements.agentChannelLogsChannelSelect.innerHTML = agentChannelsText`<option value="">All channels</option>${options}`;
      if (selected) {
        elements.agentChannelLogsChannelSelect.value = selected;
      }
    }

    syncAgentAccountOptions(elements.agentSendChannelSelect?.value || elements.agentChannelSelect?.value || "");
    syncAgentLogsAccountOptions(elements.agentChannelLogsChannelSelect?.value || "");
    syncSelectedChannelAccount(elements.agentChannelSelect?.value || "");
  }

  function populateChannelForm(channelId, accountId) {
    const channel = findChannelView(channelId);
    const account = channel?.accounts?.find((entry) => entry.account_id === accountId);
    if (!channel || !account) {
      updateSelectedAccountUi();
      return;
    }
    if (elements.agentChannelSelect) elements.agentChannelSelect.value = channel.id;
    if (elements.agentChannelAccountIdInput) elements.agentChannelAccountIdInput.value = account.account_id;
    if (elements.agentChannelMetadataInput) {
      elements.agentChannelMetadataInput.value = JSON.stringify(account.metadata || {}, null, 2);
    }
    if (elements.agentChannelRoutingDefaultsInput) {
      elements.agentChannelRoutingDefaultsInput.value = JSON.stringify(account.routing_defaults || {}, null, 2);
    }
    if (elements.agentChannelAdapterConfigInput) {
      elements.agentChannelAdapterConfigInput.value = JSON.stringify(account.adapter_config || {}, null, 2);
    }
    if (elements.agentChannelEnabledToggle) {
      elements.agentChannelEnabledToggle.checked = Boolean(account.enabled);
    }
    if (elements.agentChannelSetDefaultToggle) {
      elements.agentChannelSetDefaultToggle.checked = Boolean(account.is_default);
    }
    if (elements.agentChannelCredentialsInput) {
      elements.agentChannelCredentialsInput.value = "";
      elements.agentChannelCredentialsInput.placeholder = account.credentials_ref
        ? agentChannelsText("Saved credential · leave blank to keep it")
        : '{"token":"..."}';
    }
    updateSelectedAccountUi();
  }

  function clearChannelForm() {
    if (elements.agentChannelAccountIdInput) elements.agentChannelAccountIdInput.value = "";
    if (elements.agentChannelCredentialsInput) {
      elements.agentChannelCredentialsInput.value = "";
      elements.agentChannelCredentialsInput.placeholder = agentChannelsText('{"token":"..."} or xoxb-...');
    }
    if (elements.agentChannelMetadataInput) elements.agentChannelMetadataInput.value = "";
    if (elements.agentChannelRoutingDefaultsInput) elements.agentChannelRoutingDefaultsInput.value = "";
    if (elements.agentChannelAdapterConfigInput) elements.agentChannelAdapterConfigInput.value = "";
    if (elements.agentChannelEnabledToggle) elements.agentChannelEnabledToggle.checked = true;
    if (elements.agentChannelSetDefaultToggle) elements.agentChannelSetDefaultToggle.checked = false;
    updateSelectedAccountUi();
  }

  function renderAgentChannels() {
    if (!elements.agentChannelList) {
      return;
    }

    if (!channelsCache.length) {
      elements.agentChannelList.innerHTML = agentChannelsText`<p class="meta-note">No channels loaded.</p>`;
      syncAgentChannelSelectors();
      return;
    }

    const configuredOnly = elements.agentChannelList.hasAttribute("data-configured-only");
    const displayed = configuredOnly ? channelsCache.filter(channel => channel.accounts?.length) : channelsCache;
    elements.agentChannelList.innerHTML = displayed.map((channel) => {
      const warning = channel.ambiguity_warning
        ? `<p class="meta-note agent-inline-note-danger">${escapeHtml(channel.ambiguity_warning)}</p>`
        : "";
      const protocol = channel.protocol_family
        ? agentChannelsText`<div class="meta-note">protocol: ${escapeHtml(channel.protocol_family)} ${escapeHtml(channel.protocol_version || "")}</div>`
        : "";
      const accounts = (channel.accounts || []).map((account) => {
        const health = account.health_state?.status || "-";
        const session = account.session?.status || "-";
        const loginLabel = loginActionLabel(channel, account);
        const { qrCode, qrDataUrl } = extractAccountQrPayload(account);
        const qrCodeReady = Boolean(qrCode || qrDataUrl);
        const adapterConfigured = nonEmptyObject(account.adapter_config);
        const accountCapabilities = Array.isArray(account.capabilities) && account.capabilities.length
          ? `<div class="agent-skill-badges">${account.capabilities
              .map((capability) => `<span class="agent-skill-tag">${escapeHtml(capability)}</span>`)
              .join("")}</div>`
          : "";
        const qrStatusTag = qrCodeReady
          ? agentChannelsText`<div class="agent-skill-badges"><span class="agent-skill-tag">QR code ready</span></div>`
          : "";
        const qrAction = qrCodeReady
          ? agentChannelsText`<button class="ghost-btn text-sm" type="button" data-channel-action="show-qr" data-channel="${escapeHtml(channel.id)}" data-account="${escapeHtml(account.account_id)}">Show QR</button>`
          : "";
        return agentChannelsText`
          <div class="agent-channel-account-card">
            <div class="agent-channel-account-head">
              <div>
                <strong>${escapeHtml(account.account_id)}</strong>${account.is_default ? ' <span class="meta-note">(default)</span>' : ""}
                <div class="meta-note">${account.enabled ? agentChannelsText("Enabled") : agentChannelsText("Disabled")} · ${escapeHtml(health)} · ${escapeHtml(session)}</div>
                <div class="meta-note">${account.credentials_ref ? agentChannelsText("Saved credential") : agentChannelsText("No credential")}</div>
                ${adapterConfigured ? agentChannelsText('<div class="meta-note">Adapter configured</div>') : ""}
                ${protocol}
                ${qrStatusTag}
                ${accountCapabilities}
              </div>
              <div class="agent-channel-account-actions">
                <button class="ghost-btn text-sm" type="button" data-channel-action="edit" data-channel="${escapeHtml(channel.id)}" data-account="${escapeHtml(account.account_id)}">Edit</button>
                <button class="ghost-btn text-sm" type="button" data-channel-action="login" data-channel="${escapeHtml(channel.id)}" data-account="${escapeHtml(account.account_id)}">${escapeHtml(loginLabel)}</button>
                ${qrAction}
                <button class="ghost-btn text-sm" type="button" data-channel-action="logout" data-channel="${escapeHtml(channel.id)}" data-account="${escapeHtml(account.account_id)}">Logout</button>
                <button class="ghost-btn text-sm" type="button" data-channel-action="default" data-channel="${escapeHtml(channel.id)}" data-account="${escapeHtml(account.account_id)}">Default</button>
                <button class="ghost-btn text-sm" type="button" data-channel-action="rename" data-channel="${escapeHtml(channel.id)}" data-account="${escapeHtml(account.account_id)}">Rename</button>
                <button class="ghost-btn text-sm danger" type="button" data-channel-action="remove" data-channel="${escapeHtml(channel.id)}" data-account="${escapeHtml(account.account_id)}">Remove</button>
              </div>
            </div>
          </div>
        `;
      }).join("");

      return agentChannelsText`
        <section class="glass agent-channel-card">
          <div class="agent-channel-card-head">
            <div class="agent-channel-card-meta">
              <h4>${escapeHtml(channel.name)}</h4>
              ${configuredOnly ? "" : `<p class="meta-note">aliases: ${escapeHtml((channel.aliases || []).join(", ") || "-")}</p>`}
              ${configuredOnly ? "" : `<p class="meta-note">family: ${escapeHtml(channel.protocol_family)} • version: ${escapeHtml(channel.protocol_version)}</p>`}
              <div class="agent-skill-badges" ${configuredOnly ? "hidden" : ""}>${(channel.capabilities || [])
                .map((capability) => `<span class="agent-skill-tag">${escapeHtml(capability)}</span>`)
                .join("")}</div>
            </div>
            <span class="meta-note">${(channel.accounts || []).length} accounts</span>
          </div>
          ${warning}
          ${accounts || agentChannelsText('<p class="meta-note">No accounts configured.</p>')}
        </section>
      `;
    }).join("");

    if (configuredOnly && !displayed.length) elements.agentChannelList.textContent = agentChannelsText("No accounts configured.");
    syncAgentChannelSelectors();
  }

  async function loadAgentChannelLogs() {
    if (!elements.agentChannelLogsList) {
      return;
    }
    const params = new URLSearchParams();
    if (elements.agentChannelLogsChannelSelect?.value) params.set("channel", elements.agentChannelLogsChannelSelect.value);
    if (elements.agentChannelLogsAccountSelect?.value) params.set("account_id", elements.agentChannelLogsAccountSelect.value);
    params.set("limit", "20");
    const entries = await fetchJson(`/agent/channels/logs?${params.toString()}`, {
      method: "GET",
      headers: protocolHeaders(),
    });
    const list = Array.isArray(entries) ? entries : [];
    if (!list.length) {
      elements.agentChannelLogsList.innerHTML = agentChannelsText`<li class="meta-note">No channel logs.</li>`;
      return;
    }
    elements.agentChannelLogsList.innerHTML = list.map((entry) => {
      const ts = entry.timestamp ? new Date(entry.timestamp).toLocaleString() : "-";
      const action = entry.action || entry.operation || "-";
      const result = entry.result || entry.status || "-";
      const errorCode = entry.error_code ? ` • ${entry.error_code}` : "";
      return `<li class="agent-audit-item">${escapeHtml(ts)} • ${escapeHtml(entry.channel)}:${escapeHtml(entry.account_id)} • ${escapeHtml(action)} • ${escapeHtml(result)}${escapeHtml(errorCode)}${entry.error ? ` • ${escapeHtml(entry.error)}` : ""}</li>`;
    }).join("");
  }

  async function loadAgentChannels() {
    const channels = await fetchJson("/agent/channels", {
      method: "GET",
      headers: protocolHeaders(),
    });
    channelsCache = Array.isArray(channels) ? channels : [];
    renderAgentChannels();
    await loadAgentChannelLogs();
  }

  async function executeChannelOperation(path, payload) {
    const response = await fetchJson(path, {
      method: "POST",
      headers: protocolHeaders({ "Content-Type": "application/json" }),
      body: JSON.stringify(payload),
    });
    await loadAgentChannels();
    return response;
  }

  async function saveAgentChannelAccount() {
    const channel = elements.agentChannelSelect?.value;
    const accountId = String(elements.agentChannelAccountIdInput?.value || "").trim();
    if (!channel || !accountId) {
      throw new Error(agentChannelsText("Select a channel and enter the account ID."));
    }

    const adapterConfig = parseOptionalJsonInput(elements.agentChannelAdapterConfigInput?.value, {});
    const effectiveAdapterConfig = channel === "whatsapp"
      && adapterConfig
      && typeof adapterConfig === "object"
      && !Array.isArray(adapterConfig)
      && !Object.keys(adapterConfig).length
      ? { backend: "embedded" }
      : adapterConfig;

    const payload = {
      channel,
      account_id: accountId,
      enabled: Boolean(elements.agentChannelEnabledToggle?.checked),
      credentials: parseCredentialsInput(elements.agentChannelCredentialsInput?.value, findChannelView(channel)?.protocol_family),
      metadata: parseOptionalJsonInput(elements.agentChannelMetadataInput?.value, {}),
      routing_defaults: parseOptionalJsonInput(elements.agentChannelRoutingDefaultsInput?.value, {}),
      adapter_config: effectiveAdapterConfig,
      set_as_default: Boolean(elements.agentChannelSetDefaultToggle?.checked),
    };

    await fetchJson("/agent/channels/upsert-account", {
      method: "POST",
      headers: protocolHeaders({ "Content-Type": "application/json" }),
      body: JSON.stringify(payload),
    });
    if (elements.agentChannelCredentialsInput) elements.agentChannelCredentialsInput.value = "";
    if (elements.agentChannelFormFeedback) {
      elements.agentChannelFormFeedback.textContent = agentChannelsText`Account ${channel}:${accountId} saved.`;
    }
    await loadAgentChannels();
  }

  async function renameAgentChannelAccount(channelId, accountId) {
    const channel = findChannelView(channelId);
    const account = channel?.accounts?.find((entry) => entry.account_id === accountId);
    if (!channel || !account) {
      throw new Error(agentChannelsText("Account not found."));
    }
    const nextAccountId = await promptText({
      title: agentChannelsText("Rename account"),
      message: agentChannelsText`New ID for ${channelId}:${accountId}`,
      defaultValue: accountId,
      confirmLabel: agentChannelsText("Rename"),
    });
    if (!nextAccountId || nextAccountId === accountId) {
      return;
    }

    await executeChannelOperation("/agent/channels/rename-account", {
      channel: channelId,
      account_id: accountId,
      new_account_id: nextAccountId,
    });
    populateChannelForm(channelId, nextAccountId);
    if (elements.agentChannelFormFeedback) elements.agentChannelFormFeedback.textContent = agentChannelsText`Account renamed to ${nextAccountId}.`;
  }

  async function handleAgentChannelListAction(action, channelId, accountId) {
    if (action === "edit") {
      populateChannelForm(channelId, accountId);
      return;
    }
    if (action === "login") {
      const response = await executeChannelOperation("/agent/channels/login", {
        channel: channelId,
        account_id: accountId,
      });
      if (elements.agentChannelActionFeedback) {
        elements.agentChannelActionFeedback.textContent = `${response.channel}:${response.account_id} • ${response.status}${response.message ? ` • ${response.message}` : ""}`;
      }
      await presentChannelLoginDialog(channelId, accountId, response);
      return;
    }
    if (action === "show-qr") {
      populateChannelForm(channelId, accountId);
      elements.agentChannelQrPanel?.scrollIntoView?.({ block: "nearest" });
      const channel = findChannelView(channelId);
      const account = channel?.accounts?.find((entry) => entry.account_id === accountId);
      const { qrCode, qrDataUrl } = extractAccountQrPayload(account);
      if (!qrCode && !qrDataUrl) {
        throw new Error(agentChannelsText("No QR code is available for this account."));
      }
      await presentChannelLoginDialog(channelId, accountId, {
        status: account.session.status,
        message: agentChannelsText("Scan the QR code to finish connecting."),
        details: {
          ...(qrCode ? { qr_code: qrCode } : {}),
          ...(qrDataUrl ? { qr_image_data_url: qrDataUrl } : {}),
        },
      });
      return;
    }
    if (action === "logout") {
      const response = await executeChannelOperation("/agent/channels/logout", {
        channel: channelId,
        account_id: accountId,
      });
      if (elements.agentChannelActionFeedback) {
        elements.agentChannelActionFeedback.textContent = `${response.channel}:${response.account_id} • ${response.status}${response.message ? ` • ${response.message}` : ""}`;
      }
      return;
    }
    if (action === "default") {
      const channel = findChannelView(channelId);
      const account = channel?.accounts?.find((entry) => entry.account_id === accountId);
      if (!account) {
        throw new Error(agentChannelsText("Account not found."));
      }
      await executeChannelOperation("/agent/channels/upsert-account", {
        channel: channelId,
        account_id: accountId,
        enabled: account.enabled,
        metadata: account.metadata || {},
        routing_defaults: account.routing_defaults || {},
        set_as_default: true,
        adapter_config: account.adapter_config || null,
      });
      return;
    }
    if (action === "rename") {
      await renameAgentChannelAccount(channelId, accountId);
      return;
    }
    if (action === "remove") {
      const confirmed = await confirmAction({
        title: agentChannelsText("Remove account"),
        message: agentChannelsText`Remove ${channelId}:${accountId}?`,
        confirmLabel: agentChannelsText("Remove"),
        cancelLabel: agentChannelsText("Cancel"),
        danger: true,
      });
      if (!confirmed) {
        return;
      }
      await executeChannelOperation("/agent/channels/remove-account", {
        channel: channelId,
        account_id: accountId,
      });
    }
  }

  async function handleSelectedAccountAction(action) {
    const channelId = selectedChannelId();
    const accountId = selectedAccountId();
    if (!channelId || !accountId) {
      throw new Error(agentChannelsText("Select a channel and an account."));
    }
    if (!findAccountView(channelId, accountId)) {
      throw new Error(agentChannelsText("Save the account before continuing."));
    }
    await handleAgentChannelListAction(action, channelId, accountId);
  }

  async function sendAgentChannelTestMessage() {
    const channel = elements.agentSendChannelSelect?.value;
    const target = String(elements.agentSendTargetInput?.value || "").trim();
    const message = String(elements.agentSendMessageInput?.value || "").trim();
    if (!channel || !target || !message) {
      throw new Error(agentChannelsText("Channel, destination, and message are required."));
    }
    const payload = await executeChannelOperation("/agent/message/send", {
      channel,
      account_id: elements.agentSendAccountSelect?.value || null,
      target,
      message,
    });
    if (elements.agentChannelActionFeedback) {
      elements.agentChannelActionFeedback.textContent = agentChannelsText`Message sent via ${payload.channel}:${payload.account_id} (${payload.message_id})`;
    }
  }

  async function probeAgentChannel() {
    const channel = elements.agentSendChannelSelect?.value;
    if (!channel) {
      throw new Error(agentChannelsText("Select a channel."));
    }
    const payload = await executeChannelOperation("/agent/channels/probe", {
      channel,
      account_id: elements.agentSendAccountSelect?.value || null,
      all_accounts: !elements.agentSendAccountSelect?.value,
    });
    const summaries = (Array.isArray(payload) ? payload : []).map((entry) => `${entry.account_id}:${entry.status}`);
    if (elements.agentChannelActionFeedback) {
      elements.agentChannelActionFeedback.textContent = summaries.join(" • ") || agentChannelsText("Probe completed.");
    }
  }

  async function resolveAgentChannelTarget() {
    const channel = elements.agentSendChannelSelect?.value;
    const target = String(elements.agentSendTargetInput?.value || "").trim();
    if (!channel || !target) {
      throw new Error(agentChannelsText("Select a channel and destination."));
    }
    const payload = await executeChannelOperation("/agent/channels/resolve", {
      channel,
      account_id: elements.agentSendAccountSelect?.value || null,
      target,
    });
    if (elements.agentChannelActionFeedback) {
      elements.agentChannelActionFeedback.textContent = agentChannelsText`Destination resolved by ${payload.account_id}: ${payload.resolved_target}`;
    }
  }

  function bindEvents() {
    if (elements.agentChannelsRefreshBtn) {
      elements.agentChannelsRefreshBtn.addEventListener("click", () => {
        void loadAgentChannels();
      });
    }

    if (elements.agentChannelSaveBtn) {
      elements.agentChannelSaveBtn.addEventListener("click", async () => {
        try {
          await saveAgentChannelAccount();
        } catch (error) {
          if (elements.agentChannelFormFeedback) {
            elements.agentChannelFormFeedback.textContent = agentChannelsText`Could not save the account: ${error.message}`;
          }
        }
      });
    }

    if (elements.agentChannelClearBtn) {
      elements.agentChannelClearBtn.addEventListener("click", () => {
        clearChannelForm();
      });
    }

    if (elements.agentChannelSelect) {
      elements.agentChannelSelect.addEventListener("change", () => {
        clearChannelForm();
        if (elements.agentSendChannelSelect) elements.agentSendChannelSelect.value = elements.agentChannelSelect.value;
        syncAgentAccountOptions(elements.agentChannelSelect.value);
        syncSelectedChannelAccount(elements.agentChannelSelect.value);
      });
    }

    if (elements.agentChannelAccountIdInput) {
      elements.agentChannelAccountIdInput.addEventListener("input", () => {
        updateSelectedAccountUi();
      });
      elements.agentChannelAccountIdInput.addEventListener("change", () => {
        const channelId = selectedChannelId();
        const accountId = selectedAccountId();
        if (findAccountView(channelId, accountId)) {
          populateChannelForm(channelId, accountId);
          return;
        }
        updateSelectedAccountUi();
      });
    }

    if (elements.agentSendChannelSelect) {
      elements.agentSendChannelSelect.addEventListener("change", () => {
        syncAgentAccountOptions(elements.agentSendChannelSelect.value);
      });
    }

    if (elements.agentChannelLogsChannelSelect) {
      elements.agentChannelLogsChannelSelect.addEventListener("change", () => {
        syncAgentLogsAccountOptions(elements.agentChannelLogsChannelSelect.value);
        void loadAgentChannelLogs();
      });
    }

    if (elements.agentChannelLogsAccountSelect) {
      elements.agentChannelLogsAccountSelect.addEventListener("change", () => {
        void loadAgentChannelLogs();
      });
    }

    if (elements.agentChannelList) {
      elements.agentChannelList.addEventListener("click", async (event) => {
        const target = event.target instanceof HTMLElement ? event.target.closest("[data-channel-action]") : null;
        if (!target) {
          return;
        }
        try {
          await handleAgentChannelListAction(
            target.dataset.channelAction,
            target.dataset.channel,
            target.dataset.account,
          );
        } catch (error) {
          if (elements.agentChannelActionFeedback) {
            elements.agentChannelActionFeedback.textContent = agentChannelsText`Error: ${error.message}`;
          }
        }
      });
    }

    if (elements.agentChannelLoginBtn) {
      elements.agentChannelLoginBtn.addEventListener("click", async () => {
        try {
          await handleSelectedAccountAction("login");
        } catch (error) {
          if (elements.agentChannelActionFeedback) {
            elements.agentChannelActionFeedback.textContent = agentChannelsText`Error: ${error.message}`;
          }
        }
      });
    }

    if (elements.agentChannelLogoutBtn) {
      elements.agentChannelLogoutBtn.addEventListener("click", async () => {
        try {
          await handleSelectedAccountAction("logout");
        } catch (error) {
          if (elements.agentChannelActionFeedback) {
            elements.agentChannelActionFeedback.textContent = agentChannelsText`Error: ${error.message}`;
          }
        }
      });
    }

    if (elements.agentChannelShowQrBtn) {
      elements.agentChannelShowQrBtn.addEventListener("click", async () => {
        try {
          await handleSelectedAccountAction("show-qr");
        } catch (error) {
          if (elements.agentChannelActionFeedback) {
            elements.agentChannelActionFeedback.textContent = agentChannelsText`Error: ${error.message}`;
          }
        }
      });
    }

    if (elements.agentSendTestBtn) {
      elements.agentSendTestBtn.addEventListener("click", async () => {
        try {
          await sendAgentChannelTestMessage();
        } catch (error) {
          if (elements.agentChannelActionFeedback) {
            elements.agentChannelActionFeedback.textContent = agentChannelsText`Could not send the message: ${error.message}`;
          }
        }
      });
    }

    if (elements.agentProbeChannelBtn) {
      elements.agentProbeChannelBtn.addEventListener("click", async () => {
        try {
          await probeAgentChannel();
        } catch (error) {
          if (elements.agentChannelActionFeedback) {
            elements.agentChannelActionFeedback.textContent = agentChannelsText`Probe failed: ${error.message}`;
          }
        }
      });
    }

    if (elements.agentResolveTargetBtn) {
      elements.agentResolveTargetBtn.addEventListener("click", async () => {
        try {
          await resolveAgentChannelTarget();
        } catch (error) {
          if (elements.agentChannelActionFeedback) {
            elements.agentChannelActionFeedback.textContent = agentChannelsText`Resolution failed: ${error.message}`;
          }
        }
      });
    }

    if (elements.agentChannelLogsRefreshBtn) {
      elements.agentChannelLogsRefreshBtn.addEventListener("click", () => {
        void loadAgentChannelLogs();
      });
    }
  }

  bindEvents();

  return {
    clearChannelForm,
    loadChannels: loadAgentChannels,
    loadLogs: loadAgentChannelLogs,
  };
}

export function mountChannelPanel(fetchJson) {
  const byId = id => document.getElementById(id);
  const elements = {
    agentChannelsRefreshBtn: byId("agent-channels-refresh-btn"),
    agentChannelSelect: byId("agent-channel-select"),
    agentChannelAccountIdInput: byId("agent-channel-account-id"),
    agentChannelCredentialsLabel: byId("agent-channel-credentials-label"),
    agentChannelCredentialsInput: byId("agent-channel-credentials"),
    agentChannelCredentialHint: byId("agent-channel-credential-hint"),
    agentChannelMetadataInput: byId("agent-channel-metadata"),
    agentChannelRoutingDefaultsInput: byId("agent-channel-routing-defaults"),
    agentChannelAdapterConfigInput: byId("agent-channel-adapter-config"),
    agentChannelEnabledToggle: byId("agent-channel-enabled"),
    agentChannelSetDefaultToggle: byId("agent-channel-set-default"),
    agentChannelSaveBtn: byId("agent-channel-save-btn"),
    agentChannelClearBtn: byId("agent-channel-clear-btn"),
    agentChannelFormFeedback: byId("agent-channel-form-feedback"),
    agentChannelQrPanel: byId("agent-channel-qr-panel"),
    agentChannelQrCanvas: byId("agent-channel-qr-canvas"),
    agentChannelQrImage: byId("agent-channel-qr-image"),
    agentChannelQrText: byId("agent-channel-qr-text"),
    agentSendChannelSelect: byId("agent-send-channel"),
    agentSendAccountSelect: byId("agent-send-account"),
    agentSendTargetInput: byId("agent-send-target"),
    agentSendMessageInput: byId("agent-send-message"),
    agentSendTestBtn: byId("agent-send-test-btn"),
    agentProbeChannelBtn: byId("agent-probe-channel-btn"),
    agentResolveTargetBtn: byId("agent-resolve-target-btn"),
    agentChannelActionFeedback: byId("agent-channel-action-feedback"),
    agentChannelList: byId("agent-channel-list"),
    agentChannelLogsRefreshBtn: byId("agent-channel-logs-refresh-btn"),
    agentChannelLogsList: byId("agent-channel-logs-list"),
  };
  const dialog = byId("agent-channel-dialog");
  function ask(options, withInput) {
    const input = byId("agent-channel-dialog-value");
    byId("agent-channel-dialog-title").textContent = options.title;
    byId("agent-channel-dialog-message").textContent = options.message;
    byId("agent-channel-dialog-confirm").textContent = options.confirmLabel;
    input.hidden = !withInput;
    input.required = withInput;
    input.value = options.defaultValue || "";
    dialog.returnValue = "";
    return new Promise(resolve => {
      dialog.addEventListener("close", () => {
        const confirmed = dialog.returnValue === "confirm";
        resolve(withInput ? (confirmed ? input.value.trim() : null) : confirmed);
      }, { once: true });
      dialog.showModal();
      if (withInput) input.select();
    });
  }
  return createAgentChannelsController({
    elements, fetchJson,
    promptText: options => ask(options, true),
    confirmAction: options => ask(options, false),
    renderQrCode: (canvas, text) => window.QRCode.toCanvas(canvas, text, { width: 220 }),
  });
}
