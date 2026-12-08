const pluginManagerText = globalThis.MLXPilotLocale?.createTranslator("plugin-manager", {
  "text": {
    "Create and edit presentations. Export PDF, PPTX, and HTML.": "Crie e edite apresentações. Exporte PDF, PPTX e HTML.",
    "Template Gallery": "Galeria de Templates",
    "Browse styles and choose a template for your presentation.": "Explore estilos e escolha um ponto de partida para sua apresentação.",
    "Presentation Studio is disabled.": "Presentation Studio está desativado.",
    "Presentation Studio was removed. Your projects are still available.": "Presentation Studio foi removido. Seus projetos foram preservados.",
    "Manage plugins": "Gerenciar plugins",
    "Disabled": "Desativado",
    "Active": "Ativo",
    "Permissions revoked": "Permissões revogadas",
    "Included with MLX Pilot": "Incluído no MLX-Pilot",
    "Installed locally": "Instalado localmente",
    "Allowed": "Permitido",
    "Revoked": "Revogado",
    "Visual interface available": "Interface visual disponível",
    "Chat tools": "Ferramentas para o chat",
    "Disable": "Desativar",
    "Enable": "Ativar",
    "disabled": "desativado",
    "enabled": "ativado",
    "Document unavailable": "Documento indisponível",
    "Run processing tools": "Executar ferramentas de processamento",
    "Make authorized HTTP requests": "Fazer requisições HTTP autorizadas",
    "Use authorized credentials": "Usar credenciais autorizadas",
    "Read authorized documents": "Ler documentos autorizados",
    "Create or edit authorized documents": "Criar ou editar documentos autorizados",
    "<p class=\"pm-help\">This plugin requests no additional permissions.</p>": "<p class=\"pm-help\">Este plugin não solicita permissões adicionais.</p>",
    "none": "nenhum",
    "Credential stored. The value is hidden.": "Credencial cadastrada. O valor não é exibido.",
    "No credential stored.": "Nenhuma credencial cadastrada.",
    "Replace credential": "Substituir credencial",
    "Store credential": "Cadastrar credencial",
    "Leave blank to keep the saved credential": "Deixe vazio para manter a credencial",
    "Enter a token or API key": "Informe o token ou a chave de API",
    "<p class=\"pm-help\">This service does not request a credential.</p>": "<p class=\"pm-help\">Este serviço não solicita credencial.</p>",
    "<p class=\"pm-help\">This plugin declares no external services.</p>": "<p class=\"pm-help\">Este plugin não declara serviços externos.</p>",
    "<p class=\"pm-help\">No presentations are available in this workspace.</p>": "<p class=\"pm-help\">Nenhuma apresentação disponível neste workspace.</p>",
    "Enter a valid HTTP or HTTPS URL for each service.": "Informe uma URL HTTP ou HTTPS válida para cada serviço.",
    "Use an HTTP or HTTPS URL without credentials, query parameters, or fragments. Enter tokens in the credential field.": "Use uma URL HTTP ou HTTPS sem credenciais, parâmetros ou fragmentos. Informe tokens no campo de credencial.",
    "HTTP URLs require local network permission and a local address. Use HTTPS for external services.": "URLs HTTP exigem a autorização de acesso à rede local e um endereço local. Para serviços externos, use HTTPS.",
    "Saving settings…": "Salvando configuração…",
    "Settings saved. The updated permissions are active.": "Configuração salva. As novas autorizações já estão em vigor.",
    "Settings saved. Reopen Plugins to refresh the list.": "Configuração salva. Reabra a central de plugins para atualizar a lista.",
    "Settings saved. Choose Open to reload the plugin interface.": "Configuração salva. Use Abrir para carregar novamente a interface do plugin.",
    "Could not save settings.": "Não foi possível salvar a configuração.",
    "[protected credential]": "[credencial protegida]",
    "This plugin interface is unavailable.": "A interface deste plugin está indisponível.",
    "The Template Gallery is still loading.": "A Galeria de Templates ainda está carregando.",
    "The plugin navigated away and disconnected. Choose Open to reload it.": "A interface do plugin mudou de página e foi desconectada. Clique em Abrir para carregá-la novamente.",
    "Rebuild and reinstall the plugin with the latest SDK to connect its interface.": "Recompile e reinstale este plugin com o SDK atualizado para conectar a interface.",
    "Plugin operation is not authorized.": "Operação do plugin não autorizada.",
    "Input exceeds the size limit.": "Entrada muito grande.",
    "Plugin packages must be 13 MB or smaller.": "Limite de 13 MB por pacote.",
    "Invalid plugin package.": "Pacote inválido.",
    "The package contains an invalid service declaration.": "O pacote contém uma declaração de serviços inválida.",
    "<dt>Credential</dt><dd>Not requested</dd>": "<dt>Credencial</dt><dd>Não solicitada</dd>",
    "This package includes an isolated HTML, CSS, and JavaScript interface.": "Este pacote inclui uma interface HTML/CSS/JS isolada.",
    "This package provides chat tools.": "Este pacote oferece ferramentas para o chat.",
    "Grant the requested permissions to enable this plugin.": "Conceda as permissões solicitadas para ativar este plugin.",
    "Validating and installing plugin…": "Validando e instalando plugin…",
    "Plugin installed and enabled.": "Plugin instalado e ativado."
  },
  "templates": {
    "[\"<div class=\\\"pm-shell\\\"><header class=\\\"pm-header\\\"><div><span class=\\\"pm-kicker\\\">LOCAL TOOLS</span><h1>Plugins</h1><p>Install AI tools and manage their permissions.</p></div><label class=\\\"pm-primary\\\">＋ Add plugin<input id=\\\"pm-file\\\" type=\\\"file\\\" accept=\\\".mlxplugin.json,.json\\\" hidden></label></header><div id=\\\"pm-status\\\" role=\\\"status\\\" aria-live=\\\"polite\\\"></div><div id=\\\"pm-list\\\" class=\\\"pm-grid\\\"></div><section id=\\\"pm-review\\\" class=\\\"pm-review\\\" hidden></section><section id=\\\"pm-configuration\\\" class=\\\"pm-configuration\\\" aria-labelledby=\\\"pm-configuration-title\\\" hidden></section><section id=\\\"pm-view\\\" class=\\\"pm-view\\\" hidden><header><h2 id=\\\"pm-view-title\\\"></h2><button id=\\\"pm-close\\\">Close plugin interface</button></header><div id=\\\"pm-frame\\\"></div></section><footer>Plugins run in WASM and their HTML, CSS, and JavaScript interfaces are isolated. MLX Pilot checks access to tools, services, and documents.</footer></div>\"]": [
      "<div class=\"pm-shell\"><header class=\"pm-header\"><div><span class=\"pm-kicker\">SUAS FERRAMENTAS, NO SEU COMPUTADOR</span><h1>Plugins</h1><p>Instale ferramentas de IA com interface própria e controle suas permissões.</p></div><label class=\"pm-primary\">＋ Adicionar plugin<input id=\"pm-file\" type=\"file\" accept=\".mlxplugin.json,.json\" hidden></label></header><div id=\"pm-status\" role=\"status\" aria-live=\"polite\"></div><div id=\"pm-list\" class=\"pm-grid\"></div><section id=\"pm-review\" class=\"pm-review\" hidden></section><section id=\"pm-configuration\" class=\"pm-configuration\" aria-labelledby=\"pm-configuration-title\" hidden></section><section id=\"pm-view\" class=\"pm-view\" hidden><header><h2 id=\"pm-view-title\"></h2><button id=\"pm-close\">Fechar interface</button></header><div id=\"pm-frame\"></div></section><footer>Plugins executam em WASM. Interfaces HTML/CSS/JS ficam isoladas. O MLX-Pilot controla o acesso autorizado a ferramentas, serviços e documentos.</footer></div>"
    ],
    "[\"<article class=\\\"pm-card\\\" data-plugin-card=\\\"\",\"\\\"><div class=\\\"pm-card-top\\\"><span class=\\\"pm-icon\\\">\",\"</span><span class=\\\"pm-badge \",\"\\\">\",\"</span></div><h2>\",\"</h2><p>v\",\" · \",\"</p><div class=\\\"pm-permissions\\\">\",\"</div><p class=\\\"pm-capabilities\\\">\",\" tool(s) · \",\"</p><div class=\\\"pm-actions\\\"><button data-open=\\\"\",\"\\\" \",\">Open</button>\",\"<button data-toggle=\\\"\",\"\\\">\",\"</button><button class=\\\"pm-danger\\\" data-remove=\\\"\",\"\\\">Remove</button></div></article>\"]": [
      null,
      null,
      null,
      null,
      null,
      null,
      null,
      null,
      null,
      " ferramenta(s) · ",
      null,
      null,
      ">Abrir</button>",
      null,
      null,
      null,
      "\">Remover</button></div></article>"
    ],
    "[\"<button data-configure=\\\"\",\"\\\" aria-label=\\\"Configure \",\"\\\">Configure</button>\"]": [
      null,
      "\" aria-label=\"Configurar ",
      "\">Configurar</button>"
    ],
    "[\"<article class=\\\"pm-card\\\"><span class=\\\"pm-icon\\\">▧</span><h2>\",\"</h2><p>\",\"</p><button data-restore=\\\"\",\"\\\">Restore \",\"</button></article>\"]": [
      null,
      null,
      null,
      "\">Reinstalar ",
      null
    ],
    "[\"Remove \",\"? Saved documents will be kept.\"]": [
      "Remover ",
      "? Os documentos salvos serão preservados."
    ],
    "[\"Removed \",\".\"]": [
      null,
      " removido."
    ],
    "[\"Restored \",\".\"]": [
      null,
      " disponível novamente."
    ],
    "[\"Loading settings for \",\"…\"]": [
      "Carregando configuração de ",
      null
    ],
    "[\"Loaded settings for \",\".\"]": [
      "Configuração de ",
      " carregada."
    ],
    "[\"<header class=\\\"pm-configuration-header\\\"><div><span class=\\\"pm-kicker\\\">PLUGIN ACCESS</span><h2 id=\\\"pm-configuration-title\\\" tabindex=\\\"-1\\\">Configure \",\"</h2><p>Choose the resources this plugin can use. You can change its permissions while the plugin is disabled.</p></div><button type=\\\"button\\\" id=\\\"pm-close-configuration\\\">Close settings</button></header>\\n      <form id=\\\"pm-configuration-form\\\"><fieldset class=\\\"pm-config-section\\\"><legend>Permissions</legend><p class=\\\"pm-help\\\">Clear a permission to revoke it. The plugin can run again once you restore all required permissions.</p><div class=\\\"pm-check-list\\\">\",\"</div></fieldset>\\n      <fieldset class=\\\"pm-config-section\\\"><legend>Authorized services</legend><p class=\\\"pm-help\\\">Each service uses the URL and methods shown below. MLX Pilot keeps credentials separate from the plugin interface.</p><div class=\\\"pm-services\\\">\",\"</div></fieldset>\\n      <fieldset class=\\\"pm-config-section\\\"><legend>Presentation Studio documents</legend><p class=\\\"pm-help\\\">Choose the projects this plugin can access with the permissions granted above.</p><div class=\\\"pm-document-list\\\">\",\"</div><label class=\\\"pm-check pm-create-documents\\\"><input id=\\\"pm-allow-create\\\" type=\\\"checkbox\\\" \",\"><span>Allow creation of new presentations</span></label></fieldset>\\n      <div class=\\\"pm-actions pm-config-actions\\\"><button type=\\\"submit\\\" class=\\\"pm-primary\\\" id=\\\"pm-save-configuration\\\">Save settings</button><button type=\\\"button\\\" id=\\\"pm-cancel-configuration\\\">Cancel</button></div><p id=\\\"pm-configuration-status\\\" role=\\\"status\\\" aria-live=\\\"polite\\\"></p></form>\"]": [
      "<header class=\"pm-configuration-header\"><div><span class=\"pm-kicker\">ACESSOS DO PLUGIN</span><h2 id=\"pm-configuration-title\" tabindex=\"-1\">Configurar ",
      "</h2><p>Escolha quais recursos este plugin pode usar. Você pode mudar estas autorizações mesmo com o plugin desativado.</p></div><button type=\"button\" id=\"pm-close-configuration\">Fechar configuração</button></header>\n      <form id=\"pm-configuration-form\"><fieldset class=\"pm-config-section\"><legend>Permissões</legend><p class=\"pm-help\">Desmarque para revogar um acesso. Permissões revogadas impedem a execução do plugin até serem concedidas novamente.</p><div class=\"pm-check-list\">",
      "</div></fieldset>\n      <fieldset class=\"pm-config-section\"><legend>Serviços autorizados</legend><p class=\"pm-help\">Cada serviço usa apenas a URL e os métodos declarados abaixo. Credenciais ficam no MLX-Pilot e não são expostas à interface do plugin.</p><div class=\"pm-services\">",
      "</div></fieldset>\n      <fieldset class=\"pm-config-section\"><legend>Documentos do Presentation Studio</legend><p class=\"pm-help\">Escolha os projetos que o plugin pode acessar, conforme as permissões concedidas acima.</p><div class=\"pm-document-list\">",
      null,
      "><span>Permitir criar novas apresentações</span></label></fieldset>\n      <div class=\"pm-actions pm-config-actions\"><button type=\"submit\" class=\"pm-primary\" id=\"pm-save-configuration\">Salvar configuração</button><button type=\"button\" id=\"pm-cancel-configuration\">Cancelar</button></div><p id=\"pm-configuration-status\" role=\"status\" aria-live=\"polite\"></p></form>"
    ],
    "[\"<section class=\\\"pm-service\\\" data-service-id=\\\"\",\"\\\" aria-labelledby=\\\"pm-service-title-\",\"\\\"><div class=\\\"pm-service-header\\\"><h3 id=\\\"pm-service-title-\",\"\\\">\",\"</h3><label class=\\\"pm-check\\\"><input data-service-enabled type=\\\"checkbox\\\" \",\"><span>Authorize service</span></label></div><p class=\\\"pm-help\\\">Allowed methods: \",\".</p><label class=\\\"pm-field\\\" for=\\\"pm-service-url-\",\"\\\">Authorized URL<input id=\\\"pm-service-url-\",\"\\\" data-service-url type=\\\"url\\\" required value=\\\"\",\"\\\" placeholder=\\\"https://api.example.com\\\" autocomplete=\\\"off\\\" spellcheck=\\\"false\\\"></label><label class=\\\"pm-check\\\"><input data-service-private type=\\\"checkbox\\\" \",\"><span>Allow local network access<small>Allows this service to reach localhost and private network addresses.</small></span></label>\",\"</section>\"]": [
      null,
      null,
      null,
      null,
      null,
      "><span>Autorizar serviço</span></label></div><p class=\"pm-help\">Métodos permitidos: ",
      null,
      "\">URL autorizada<input id=\"pm-service-url-",
      null,
      "\" placeholder=\"https://api.exemplo.com\" autocomplete=\"off\" spellcheck=\"false\"></label><label class=\"pm-check\"><input data-service-private type=\"checkbox\" ",
      "><span>Permitir acesso à rede local<small>Autoriza este serviço a acessar localhost e endereços privados da sua rede.</small></span></label>",
      null
    ],
    "[\"<div class=\\\"pm-credential\\\"><p class=\\\"pm-credential-status\\\">\",\"</p><label class=\\\"pm-field\\\" for=\\\"pm-service-secret-\",\"\\\">\",\"<input id=\\\"pm-service-secret-\",\"\\\" data-service-secret type=\\\"password\\\" autocomplete=\\\"new-password\\\" spellcheck=\\\"false\\\" autocapitalize=\\\"off\\\" aria-describedby=\\\"pm-secret-help-\",\"\\\" placeholder=\\\"\",\"\\\"></label><p id=\\\"pm-secret-help-\",\"\\\" class=\\\"pm-help\\\">MLX Pilot uses this credential only for authorized requests to this service.</p><label class=\\\"pm-check\\\"><input data-service-clear type=\\\"checkbox\\\"><span>Remove saved credential</span></label></div>\"]": [
      null,
      null,
      null,
      null,
      null,
      null,
      null,
      "\" class=\"pm-help\">A credencial será usada somente nas chamadas autorizadas deste serviço.</p><label class=\"pm-check\"><input data-service-clear type=\"checkbox\"><span>Remover credencial cadastrada</span></label></div>"
    ],
    "[\"\",\" slide(s) · revision \",\"\"]": [
      null,
      " slide(s) · revisão ",
      null
    ],
    "[\"Saved settings for \",\".\"]": [
      "Configuração de ",
      " salva."
    ],
    "[\"<section class=\\\"pm-install-services\\\" aria-label=\\\"Requested services\\\"><h3>Requested services</h3><p class=\\\"pm-help\\\">After installing, choose Configure to authorize services, select documents, and store credentials. Review these settings after an update changes permissions or services.</p><div class=\\\"pm-services\\\">\",\"</div></section>\"]": [
      "<section class=\"pm-install-services\" aria-label=\"Serviços solicitados\"><h3>Serviços solicitados</h3><p class=\"pm-help\">Depois de instalar, abra Configurar para autorizar cada serviço, escolher documentos e cadastrar credenciais. Atualizações que mudam permissões ou serviços exigem revisar essas autorizações.</p><div class=\"pm-services\">",
      null
    ],
    "[\"<article class=\\\"pm-service\\\"><h3>\",\"</h3><dl class=\\\"pm-service-details\\\"><dt>Declared destination</dt><dd>\",\"</dd><dt>Methods</dt><dd>\",\"</dd>\",\"</dl></article>\"]": [
      null,
      "</h3><dl class=\"pm-service-details\"><dt>Destino declarado</dt><dd>",
      "</dd><dt>Métodos</dt><dd>",
      null,
      null
    ],
    "[\"<dt>Credential destination</dt><dd>\",\"<br>Header <code>\",\"</code>\",\"<br>Credential: \",\"</dd>\"]": [
      "<dt>Destino da credencial</dt><dd>",
      "<br>Cabeçalho <code>",
      null,
      "<br>Credencial: ",
      null
    ],
    "[\" · prefix <code>\",\"</code>\"]": [
      " · prefixo <code>",
      null
    ],
    "[\"<h2>Add \",\"?</h2><p>Review permissions before installing. \",\"</p>\",\"\",\"<div class=\\\"pm-actions\\\"><button id=\\\"pm-install\\\" class=\\\"pm-primary\\\">Install plugin</button><button id=\\\"pm-cancel\\\">Cancel</button></div>\"]": [
      "<h2>Adicionar ",
      "?</h2><p>Revise as permissões antes de instalar. ",
      null,
      null,
      "<div class=\"pm-actions\"><button id=\"pm-install\" class=\"pm-primary\">Instalar plugin</button><button id=\"pm-cancel\">Cancelar</button></div>"
    ]
  }
}) ??
  ((message, ...values) => typeof message === "string" ? message : String.raw({ raw: message }, ...values));

/* Plugin host: opaque frontends use their own tools and the permission-checked host broker. */
(() => {
  const root = document.getElementById("plugin-manager");
  if (!root) return;
  const bundledPlugins = [
    {
      id: "presentation",
      name: "Presentation Studio",
      description: pluginManagerText("Create and edit presentations. Export PDF, PPTX, and HTML."),
    },
    {
      id: "presentation_templates",
      name: pluginManagerText("Template Gallery"),
      description: pluginManagerText("Browse styles and choose a template for your presentation."),
    },
  ];
  const pluginTitle = (plugin) => plugin.manifest.id === "presentation_templates"
    ? pluginManagerText("Template Gallery")
    : plugin.manifest.name;
  const esc = (s) =>
    String(s).replace(
      /[&<>"']/g,
      (c) =>
        ({
          "&": "&amp;",
          "<": "&lt;",
          ">": "&gt;",
          '"': "&quot;",
          "'": "&#39;",
        })[c],
    );
  const base = () =>
    window.__MLX_PILOT_DAEMON_URL__ ||
    localStorage.getItem("mlxPilotDaemonUrl") ||
    "http://127.0.0.1:11435";
  async function api(path, options = {}) {
    const r = await fetch(base() + "/agent/wasm-plugins" + path, {
      ...options,
      headers: { "Content-Type": "application/json" },
    });
    const v = await r.json();
    if (!r.ok) throw new Error(v.error || `HTTP ${r.status}`);
    return v;
  }
  const pluginLocale = () =>
    document.documentElement.lang.toLowerCase().startsWith("pt") ? "pt-BR" : "en";
  new MutationObserver(() => {
    document.getElementById("pm-frame")?.querySelector("iframe")?.contentWindow
      ?.postMessage({ channel: "mlx-plugin-v1", type: "locale", locale: pluginLocale() }, "*");
  }).observe(document.documentElement, { attributes: true, attributeFilter: ["lang"] });
  let packages = [],
    pending = null,
    opened = null,
    openedBridgeToken = null,
    configured = null,
    busy = false;
  root.innerHTML = pluginManagerText`<div class="pm-shell"><header class="pm-header"><div><span class="pm-kicker">LOCAL TOOLS</span><h1>Plugins</h1><p>Install AI tools and manage their permissions.</p></div><label class="pm-primary">＋ Add plugin<input id="pm-file" type="file" accept=".mlxplugin.json,.json" hidden></label></header><div id="pm-status" role="status" aria-live="polite"></div><div id="pm-list" class="pm-grid"></div><section id="pm-review" class="pm-review" hidden></section><section id="pm-configuration" class="pm-configuration" aria-labelledby="pm-configuration-title" hidden></section><section id="pm-view" class="pm-view" hidden><header><h2 id="pm-view-title"></h2><button id="pm-close">Close plugin interface</button></header><div id="pm-frame"></div></section><footer>Plugins run in WASM and their HTML, CSS, and JavaScript interfaces are isolated. MLX Pilot checks access to tools, services, and documents.</footer></div>`;
  const $ = (id) => document.getElementById("pm-" + id);
  const status = (message, error = false) => {
    $("status").textContent = message;
    $("status").classList.toggle("error", error);
  };
  function close() {
    opened = null;
    openedBridgeToken = null;
    $("frame").replaceChildren();
    $("view").hidden = true;
  }
  $("close").onclick = close;
  function closeConfiguration() {
    configured = null;
    $("configuration").replaceChildren();
    $("configuration").hidden = true;
  }
  function syncStudio() {
    const p = packages.find((p) => p.manifest.id === "presentation");
    const enabled =
      !!p?.enabled && p.manifest.permissions.every((x) => p.grants.includes(x));
    const panel = document.getElementById("presentation-studio");
    panel.inert = !enabled;
    let notice = document.getElementById("presentation-unavailable");
    if (!notice) {
      notice = document.createElement("div");
      notice.id = "presentation-unavailable";
      notice.className = "pm-unavailable";
      panel.before(notice);
    }
    notice.hidden = enabled;
    notice.replaceChildren();
    if (!enabled) {
      const text = document.createElement("p");
      text.textContent = p
        ? pluginManagerText("Presentation Studio is disabled.")
        : pluginManagerText("Presentation Studio was removed. Your projects are still available.");
      const button = document.createElement("button");
      button.textContent = pluginManagerText("Manage plugins");
      button.onclick = () =>
        document.querySelector('[data-panel="plugins"]').click();
      notice.append(text, button);
    }
    panel.hidden = !enabled;
    window.dispatchEvent(
      new CustomEvent("mlx:plugins-changed", { detail: { plugins: packages } }),
    );
    if (opened && !packages.some((p) => p.manifest.id === opened && p.enabled))
      close();
  }
  async function refresh() {
    packages = await api("");
    $("list").innerHTML =
      packages
        .map(
          (p) => {
            const authorized = p.manifest.permissions.every((permission) => p.grants.includes(permission));
            return pluginManagerText`<article class="pm-card" data-plugin-card="${esc(p.manifest.id)}"><div class="pm-card-top"><span class="pm-icon">${p.bundled ? "▧" : "◇"}</span><span class="pm-badge ${p.enabled && authorized ? "on" : ""}">${!p.enabled ? pluginManagerText("Disabled") : authorized ? pluginManagerText("Active") : pluginManagerText("Permissions revoked")}</span></div><h2>${esc(pluginTitle(p))}</h2><p>v${esc(p.manifest.version)} · ${p.bundled ? pluginManagerText("Included with MLX Pilot") : pluginManagerText("Installed locally")}</p><div class="pm-permissions">${p.manifest.permissions.map((x) => `<span class="${p.grants.includes(x) ? "" : "revoked"}" title="${p.grants.includes(x) ? pluginManagerText("Allowed") : pluginManagerText("Revoked")}">${esc(x)}</span>`).join("")}</div><p class="pm-capabilities">${p.manifest.tools.length} tool(s) · ${p.has_frontend ? pluginManagerText("Visual interface available") : pluginManagerText("Chat tools")}</p><div class="pm-actions"><button data-open="${esc(p.manifest.id)}" ${!p.enabled || !p.has_frontend || !authorized ? "disabled" : ""}>Open</button>${!p.bundled ? pluginManagerText`<button data-configure="${esc(p.manifest.id)}" aria-label="Configure ${esc(pluginTitle(p))}">Configure</button>` : ""}<button data-toggle="${esc(p.manifest.id)}">${p.enabled ? pluginManagerText("Disable") : pluginManagerText("Enable")}</button><button class="pm-danger" data-remove="${esc(p.manifest.id)}">Remove</button></div></article>`;
          },
        )
        .join("") +
      bundledPlugins
        .filter(({ id }) => !packages.some((p) => p.manifest.id === id))
        .map(({ id, name, description }) =>
          pluginManagerText`<article class="pm-card"><span class="pm-icon">▧</span><h2>${esc(name)}</h2><p>${esc(description)}</p><button data-restore="${esc(id)}">Restore ${esc(name)}</button></article>`,
        )
        .join("");
    root.querySelectorAll("[data-toggle]").forEach(
      (b) =>
        (b.onclick = () =>
          action(async () => {
            const p = packages.find((p) => p.manifest.id === b.dataset.toggle);
            await api("/" + p.manifest.id, {
              method: "PATCH",
              body: JSON.stringify({ enabled: !p.enabled }),
            });
            await refresh();
            status(
              `${pluginTitle(p)} ${p.enabled ? pluginManagerText("disabled") : pluginManagerText("enabled")}.`,
            );
          })),
    );
    root.querySelectorAll("[data-remove]").forEach(
      (b) =>
        (b.onclick = () =>
          action(async () => {
            const p = packages.find((p) => p.manifest.id === b.dataset.remove);
            if (
              !window.confirm(
                pluginManagerText`Remove ${pluginTitle(p)}? Saved documents will be kept.`,
              )
            )
              return;
            await api("/" + p.manifest.id, { method: "DELETE" });
            await refresh();
            status(pluginManagerText`Removed ${pluginTitle(p)}.`);
          })),
    );
    root
      .querySelectorAll("[data-open]")
      .forEach((b) => (b.onclick = () => action(() => open(b.dataset.open))));
    root.querySelectorAll("[data-configure]").forEach(
      (button) =>
        (button.onclick = () =>
          action(() => configure(button.dataset.configure))),
    );
    root.querySelectorAll("[data-restore]").forEach((button) => {
      button.onclick = () => action(async () => {
        const plugin = bundledPlugins.find(({ id }) => id === button.dataset.restore);
        await api(`/bundled/${encodeURIComponent(plugin.id)}`, { method: "POST" });
        await refresh();
        status(pluginManagerText`Restored ${plugin.name}.`);
      });
    });
    syncStudio();
    if (configured && !packages.some((p) => p.manifest.id === configured))
      closeConfiguration();
  }
  async function action(fn) {
    if (busy) return;
    busy = true;
    root.setAttribute("aria-busy", "true");
    const controls = [...root.querySelectorAll("button,input,select,textarea")]
      .map((node) => ({ node, disabled: node.disabled }));
    controls.forEach(({ node }) => { node.disabled = true; });
    try {
      await fn();
    } catch (e) {
      status(e.message, true);
    } finally {
      busy = false;
      root.removeAttribute("aria-busy");
      controls.forEach(({ node, disabled }) => {
        if (node.isConnected) node.disabled = disabled;
      });
    }
  }

  async function configure(id) {
    const plugin = packages.find((p) => p.manifest.id === id);
    if (!plugin || plugin.bundled) return;
    status(pluginManagerText`Loading settings for ${pluginTitle(plugin)}…`);
    const configuration = await api(`/${encodeURIComponent(id)}/configuration`);
    configured = id;
    renderConfiguration(plugin, configuration);
    status(pluginManagerText`Loaded settings for ${pluginTitle(plugin)}.`);
    $("configuration").scrollIntoView({ behavior: "smooth", block: "start" });
    $("configuration-title").focus();
  }

  function renderConfiguration(plugin, configuration) {
    const grants = new Set(configuration.grants || []);
    const services = plugin.manifest.services || [];
    const selectedDocuments = new Set(configuration.documents?.ids || []);
    const documents = [...(configuration.available_documents || [])];
    for (const id of selectedDocuments)
      if (!documents.some((entry) => entry.id === id))
        documents.push({ id, title: pluginManagerText("Document unavailable"), unavailable: true });
    const grantLabels = {
      "compute": pluginManagerText("Run processing tools"),
      "network:request": pluginManagerText("Make authorized HTTP requests"),
      "credentials:use": pluginManagerText("Use authorized credentials"),
      "documents:read": pluginManagerText("Read authorized documents"),
      "documents:write": pluginManagerText("Create or edit authorized documents"),
    };
    $("configuration").innerHTML = pluginManagerText`<header class="pm-configuration-header"><div><span class="pm-kicker">PLUGIN ACCESS</span><h2 id="pm-configuration-title" tabindex="-1">Configure ${esc(pluginTitle(plugin))}</h2><p>Choose the resources this plugin can use. You can change its permissions while the plugin is disabled.</p></div><button type="button" id="pm-close-configuration">Close settings</button></header>
      <form id="pm-configuration-form"><fieldset class="pm-config-section"><legend>Permissions</legend><p class="pm-help">Clear a permission to revoke it. The plugin can run again once you restore all required permissions.</p><div class="pm-check-list">${plugin.manifest.permissions.map((permission) => `<label class="pm-check"><input type="checkbox" name="grant" value="${esc(permission)}" ${grants.has(permission) ? "checked" : ""}><span>${esc(grantLabels[permission] || permission)}<small>${esc(permission)}</small></span></label>`).join("") || pluginManagerText('<p class="pm-help">This plugin requests no additional permissions.</p>')}</div></fieldset>
      <fieldset class="pm-config-section"><legend>Authorized services</legend><p class="pm-help">Each service uses the URL and methods shown below. MLX Pilot keeps credentials separate from the plugin interface.</p><div class="pm-services">${services.map((service, index) => {
        const current = configuration.services?.[service.id] || {};
        return pluginManagerText`<section class="pm-service" data-service-id="${esc(service.id)}" aria-labelledby="pm-service-title-${index}"><div class="pm-service-header"><h3 id="pm-service-title-${index}">${esc(service.name || service.id)}</h3><label class="pm-check"><input data-service-enabled type="checkbox" ${current.enabled ? "checked" : ""}><span>Authorize service</span></label></div><p class="pm-help">Allowed methods: ${esc((service.methods || []).join(", ") || pluginManagerText("none"))}.</p><label class="pm-field" for="pm-service-url-${index}">Authorized URL<input id="pm-service-url-${index}" data-service-url type="url" required value="${esc(current.base_url ?? service.base_url ?? "")}" placeholder="https://api.example.com" autocomplete="off" spellcheck="false"></label><label class="pm-check"><input data-service-private type="checkbox" ${current.allow_private_network ? "checked" : ""}><span>Allow local network access<small>Allows this service to reach localhost and private network addresses.</small></span></label>${service.credential ? pluginManagerText`<div class="pm-credential"><p class="pm-credential-status">${current.credential_set ? pluginManagerText("Credential stored. The value is hidden.") : pluginManagerText("No credential stored.")}</p><label class="pm-field" for="pm-service-secret-${index}">${current.credential_set ? pluginManagerText("Replace credential") : pluginManagerText("Store credential")}<input id="pm-service-secret-${index}" data-service-secret type="password" autocomplete="new-password" spellcheck="false" autocapitalize="off" aria-describedby="pm-secret-help-${index}" placeholder="${current.credential_set ? pluginManagerText("Leave blank to keep the saved credential") : pluginManagerText("Enter a token or API key")}"></label><p id="pm-secret-help-${index}" class="pm-help">MLX Pilot uses this credential only for authorized requests to this service.</p><label class="pm-check"><input data-service-clear type="checkbox"><span>Remove saved credential</span></label></div>` : pluginManagerText('<p class="pm-help">This service does not request a credential.</p>')}</section>`;
      }).join("") || pluginManagerText('<p class="pm-help">This plugin declares no external services.</p>')}</div></fieldset>
      <fieldset class="pm-config-section"><legend>Presentation Studio documents</legend><p class="pm-help">Choose the projects this plugin can access with the permissions granted above.</p><div class="pm-document-list">${documents.map((doc) => `<label class="pm-check"><input type="checkbox" name="document" value="${esc(doc.id)}" ${selectedDocuments.has(doc.id) ? "checked" : ""}><span>${esc(doc.title)}<small>${doc.unavailable ? esc(doc.id) : pluginManagerText`${esc(doc.slides ?? "—")} slide(s) · revision ${esc(doc.revision ?? "—")}`}</small></span></label>`).join("") || pluginManagerText('<p class="pm-help">No presentations are available in this workspace.</p>')}</div><label class="pm-check pm-create-documents"><input id="pm-allow-create" type="checkbox" ${configuration.documents?.allow_create ? "checked" : ""}><span>Allow creation of new presentations</span></label></fieldset>
      <div class="pm-actions pm-config-actions"><button type="submit" class="pm-primary" id="pm-save-configuration">Save settings</button><button type="button" id="pm-cancel-configuration">Cancel</button></div><p id="pm-configuration-status" role="status" aria-live="polite"></p></form>`;
    $("configuration").hidden = false;
    for (const id of ["close-configuration", "cancel-configuration"])
      $(id).onclick = () => { if (!busy) closeConfiguration(); };
    $("configuration").querySelectorAll("[data-service-clear]").forEach((checkbox) => {
      checkbox.onchange = () => {
        const secret = checkbox.closest(".pm-service").querySelector("[data-service-secret]");
        if (checkbox.checked) secret.value = "";
        secret.disabled = checkbox.checked;
      };
    });
    $("configuration-form").onsubmit = (event) => {
      event.preventDefault();
      if (busy) return;
      action(() => saveConfiguration(plugin));
    };
  }

  async function saveConfiguration(plugin) {
    if (configured !== plugin.manifest.id) return;
    const form = $("configuration-form");
    const credentials = [];
    const services = Object.create(null);
    for (const section of form.querySelectorAll("[data-service-id]")) {
      const baseUrl = section.querySelector("[data-service-url]").value.trim();
      let parsed;
      try { parsed = new URL(baseUrl); } catch { throw new Error(pluginManagerText("Enter a valid HTTP or HTTPS URL for each service.")); }
      if (!["http:", "https:"].includes(parsed.protocol) || parsed.username || parsed.password || parsed.search || parsed.hash)
        throw new Error(pluginManagerText("Use an HTTP or HTTPS URL without credentials, query parameters, or fragments. Enter tokens in the credential field."));
      const service = {
        enabled: section.querySelector("[data-service-enabled]").checked,
        base_url: baseUrl,
        allow_private_network: section.querySelector("[data-service-private]").checked,
      };
      if (parsed.protocol === "http:" && !service.allow_private_network)
        throw new Error(pluginManagerText("HTTP URLs require local network permission and a local address. Use HTTPS for external services."));
      const secret = section.querySelector("[data-service-secret]");
      const clear = section.querySelector("[data-service-clear]");
      if (clear?.checked) service.clear_credential = true;
      else if (secret?.value) {
        service.credential = secret.value;
        credentials.push(secret.value);
      }
      services[section.dataset.serviceId] = service;
    }
    const body = {
      grants: [...form.querySelectorAll('input[name="grant"]:checked')].map((node) => node.value),
      services,
      documents: {
        ids: [...form.querySelectorAll('input[name="document"]:checked')].map((node) => node.value),
        allow_create: $("allow-create").checked,
      },
    };
    $("configuration-status").textContent = pluginManagerText("Saving settings…");
    try {
      const result = await api(`/${encodeURIComponent(plugin.manifest.id)}/configuration`, {
        method: "PUT", body: JSON.stringify(body),
      });
      const reopen = opened === plugin.manifest.id;
      if (reopen) close();
      renderConfiguration(plugin, result);
      $("configuration-status").textContent = pluginManagerText("Settings saved. The updated permissions are active.");
      status(pluginManagerText`Saved settings for ${pluginTitle(plugin)}.`);
      const refreshed = await refresh().then(() => true).catch(() => {
        status(pluginManagerText("Settings saved. Reopen Plugins to refresh the list."));
        return false;
      });
      const current = packages.find((entry) => entry.manifest.id === plugin.manifest.id);
      if (reopen && refreshed && current?.enabled && current.has_frontend && current.manifest.permissions.every((permission) => current.grants.includes(permission)))
        await open(plugin.manifest.id).catch(() => {
          status(pluginManagerText("Settings saved. Choose Open to reload the plugin interface."));
        });
    } catch (error) {
      let message = error.message || pluginManagerText("Could not save settings.");
      for (const credential of credentials) message = message.split(credential).join(pluginManagerText("[protected credential]"));
      $("configuration-status").textContent = message;
      throw new Error(message);
    } finally {
      // Drop secret values after a write attempt; a retry requires entering them again.
      form.querySelectorAll("[data-service-secret]").forEach((node) => { node.value = ""; });
    }
  }
  async function open(id) {
    const plugin = packages.find((p) => p.manifest.id === id);
    if (
      !plugin?.enabled ||
      !plugin.has_frontend ||
      !plugin.manifest.permissions.every((permission) => plugin.grants.includes(permission))
    ) {
      throw new Error(pluginManagerText("This plugin interface is unavailable."));
    }
    if (id === "presentation") {
      document.querySelector('[data-panel="presentations"]').click();
      return;
    }
    if (id === "presentation_templates") {
      if (typeof window.PresentationStudio?.openTemplateGallery !== "function") {
        throw new Error(pluginManagerText("The Template Gallery is still loading."));
      }
      await window.PresentationStudio.openTemplateGallery();
      return;
    }
    const ui = await api("/" + id + "/frontend");
    close();
    opened = id;
    const bridgeToken = crypto.randomUUID();
    openedBridgeToken = bridgeToken;
    const frame = document.createElement("iframe");
    frame.title = pluginTitle(plugin);
    frame.setAttribute("sandbox", "allow-scripts");
    frame.referrerPolicy = "no-referrer";
    const payload = JSON.stringify(ui).replace(/</g, "\\u003c");
    // CSP is host-controlled and precedes all package markup. Never add allow-same-origin.
    frame.srcdoc = `<!doctype html><html lang="${pluginLocale()}"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; connect-src 'none'; frame-src 'none'; form-action 'none'; base-uri 'none';"><script>window.__MLX_PLUGIN_BRIDGE_TOKEN__=${JSON.stringify(bridgeToken)};const ui=${payload};document.addEventListener('DOMContentLoaded',()=>{document.body.innerHTML=ui.html;const style=document.createElement('style');style.textContent=ui.css;document.head.append(style);const script=document.createElement('script');script.textContent=ui.javascript;document.body.append(script);});<\/script><body></body>`;
    let loaded = false;
    frame.addEventListener("load", () => {
      if (!loaded) { loaded = true; return; }
      if (opened === id && openedBridgeToken === bridgeToken && frame.isConnected) {
        close();
        status(pluginManagerText("The plugin navigated away and disconnected. Choose Open to reload it."), true);
      }
    });
    $("view-title").textContent = frame.title;
    $("frame").append(frame);
    $("view").hidden = false;
    $("view").scrollIntoView({ behavior: "smooth", block: "start" });
  }
  window.addEventListener("message", async (event) => {
    const frame = $("frame").querySelector("iframe");
    if (
      !opened ||
      event.source !== frame?.contentWindow ||
      event.data?.channel !== "mlx-plugin-v1"
    )
      return;
    const { requestId, tool, operation, input } = event.data;
    if (
      typeof requestId !== "string" ||
      !requestId.length ||
      requestId.length > 100
    )
      return;
    if (event.data.bridgeToken !== openedBridgeToken) {
      if (event.data.bridgeToken === undefined)
        frame.contentWindow.postMessage({
          channel: "mlx-plugin-v1", requestId,
          error: pluginManagerText("Rebuild and reinstall the plugin with the latest SDK to connect its interface."),
        }, "*");
      return;
    }
    const id = opened;
    const bridgeToken = openedBridgeToken;
    const reply = (value) => {
      if (opened === id && openedBridgeToken === bridgeToken && frame.isConnected)
        frame.contentWindow.postMessage(
          { channel: "mlx-plugin-v1", bridgeToken, requestId, ...value },
          "*",
        );
    };
    try {
      const operations = ["http.request", "credentials.status", "documents.list", "documents.get", "documents.create", "documents.edit"];
      const hostRequest = operation !== undefined;
      if (hostRequest ? !operations.includes(operation) || tool !== undefined : typeof tool !== "string" || !/^[a-z0-9_]{1,30}$/.test(tool))
        throw new Error(pluginManagerText("Plugin operation is not authorized."));
      const payload = input ?? {};
      if (JSON.stringify(payload).length > 1024 * 1024)
        throw new Error(pluginManagerText("Input exceeds the size limit."));
      const result = await api(hostRequest ? `/${encodeURIComponent(id)}/host` : `/${encodeURIComponent(id)}/tools/${tool}`, {
        method: "POST",
        body: JSON.stringify(hostRequest ? { operation, input: payload } : payload),
      });
      reply({ result });
    } catch (e) {
      reply({ error: e.message });
    }
  });
  $("file").onchange = () =>
    action(async () => {
      pending = null;
      $("review").hidden = true;
      const file = $("file").files[0];
      $("file").value = "";
      if (!file) return;
      if (file.size > 13 * 1024 * 1024)
        throw new Error(pluginManagerText("Plugin packages must be 13 MB or smaller."));
      const pkg = JSON.parse(await file.text());
      if (
        !pkg.manifest ||
        !Array.isArray(pkg.manifest.permissions) ||
        (pkg.manifest.services != null && !Array.isArray(pkg.manifest.services)) ||
        typeof pkg.wasm_base64 !== "string"
      )
        throw new Error(pluginManagerText("Invalid plugin package."));
      const services = pkg.manifest.services || [];
      if (services.length > 20 || services.some((service) =>
        !service || typeof service.base_url !== "string" || !Array.isArray(service.methods) || !service.methods.every((method) => typeof method === "string")))
        throw new Error(pluginManagerText("The package contains an invalid service declaration."));
      const serviceReview = services.length
        ? pluginManagerText`<section class="pm-install-services" aria-label="Requested services"><h3>Requested services</h3><p class="pm-help">After installing, choose Configure to authorize services, select documents, and store credentials. Review these settings after an update changes permissions or services.</p><div class="pm-services">${services.map((service) => pluginManagerText`<article class="pm-service"><h3>${esc(service.name || service.id)}</h3><dl class="pm-service-details"><dt>Declared destination</dt><dd>${esc(service.base_url)}</dd><dt>Methods</dt><dd>${esc(service.methods.join(", "))}</dd>${service.credential ? pluginManagerText`<dt>Credential destination</dt><dd>${esc(service.base_url)}<br>Header <code>${esc(service.credential.header)}</code>${service.credential.prefix ? pluginManagerText` · prefix <code>${esc(service.credential.prefix)}</code>` : ""}<br>Credential: ${esc(service.credential.id)}</dd>` : pluginManagerText('<dt>Credential</dt><dd>Not requested</dd>')}</dl></article>`).join("")}</div></section>`
        : "";
      pending = pkg;
      $("review").innerHTML =
        pluginManagerText`<h2>Add ${esc(pkg.manifest.name)}?</h2><p>Review permissions before installing. ${pkg.manifest.frontend ? pluginManagerText("This package includes an isolated HTML, CSS, and JavaScript interface.") : pluginManagerText("This package provides chat tools.")}</p>${pkg.manifest.permissions.map((p) => `<label><input type="checkbox" value="${esc(p)}"> ${esc(p)}</label>`).join("")}${serviceReview}<div class="pm-actions"><button id="pm-install" class="pm-primary">Install plugin</button><button id="pm-cancel">Cancel</button></div>`;
      $("review").hidden = false;
      $("review").scrollIntoView({ behavior: "smooth" });
      $("cancel").onclick = () => {
        pending = null;
        $("review").hidden = true;
      };
      $("install").onclick = () =>
        action(async () => {
          if (!pending) return;
          const grants = [...$("review").querySelectorAll("input:checked")].map(
            (x) => x.value,
          );
          if (grants.length !== pending.manifest.permissions.length)
            throw new Error(
              pluginManagerText("Grant the requested permissions to enable this plugin."),
            );
          status(pluginManagerText("Validating and installing plugin…"));
          await api("", {
            method: "POST",
            body: JSON.stringify({ ...pending, grants }),
          });
          pending = null;
          $("review").hidden = true;
          await refresh();
          status(pluginManagerText("Plugin installed and enabled."));
        });
    });
  document
    .querySelector('[data-panel="plugins"]')
    .addEventListener("click", () => action(refresh));
  window.PluginManagerUI = { refresh };
  refresh().catch((e) => status(e.message, true));
})();
