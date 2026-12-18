/* Brazilian Portuguese UI copy. The English text and templates are in the desktop source. */
globalThis.MLXPilotLocaleCatalog = {
  "agent-channels": {
    "text": {
      "Connect with QR": "Conectar QR",
      "Authenticate": "Autenticar",
      "Enable": "Ativar",
      "Select a channel for setup instructions": "Selecione um canal para ver o fluxo recomendado",
      "Setup instructions depend on whether the channel uses a local QR code, a bot token, or an external bridge.": "A UI adapta as instrucoes conforme QR local, token de bot ou bridge externa.",
      "Credential (token or JSON)": "Credencial (token ou JSON)",
      "{\"token\":\"...\"} or xoxb-...": "{\"token\":\"...\"} ou xoxb-...",
      "Paste a token or JSON, depending on the channel.": "Cole um token simples ou JSON, dependendo do canal.",
      "{\"endpoint\":\"https://bridge.example\",\"token\":\"...\"}": "{\"endpoint\":\"https://bridge.exemplo\",\"token\":\"...\"}",
      "Select a channel.": "Selecione um canal.",
      "Save an account.": "Salve uma conta.",
      "Follow the sign-in instructions for the channel.": "Siga o fluxo de login indicado pelo canal.",
      "No summary is available for this channel.": "Sem resumo disponivel para este canal.",
      "Webhook URL": "URL do webhook",
      "Bridge credential (JSON)": "Credencial da ponte (JSON)",
      "Paste the incoming webhook URL from the service.": "Cole a URL de entrada fornecida pelo serviço.",
      "Enter the base_url and the bridge token if required.": "Informe base_url e, se necessário, token da ponte.",
      "Operational metadata (JSON)": "Metadata operacional (JSON)",
      "Bridge adapter configuration (JSON)": "Adapter config do bridge (JSON)",
      "Set up the channel's external bridge or webhook.": "Provisione o bridge/webhook externo do canal.",
      "Enter the access information in the credential field.": "Informe os dados de acesso no campo de credencial.",
      "Save the account, then sign in or run a probe.": "Salve a conta e execute Login ou Probe.",
      "Send a test message to verify delivery.": "Envie uma mensagem teste para validar o fluxo real.",
      "Credentials (JSON)": "Credenciais (JSON)",
      "{\"server\":\"irc.example\",\"port\":6667,\"nick\":\"team\"}": "{\"server\":\"irc.exemplo\",\"port\":6667,\"nick\":\"equipe\"}",
      "Enter the homeserver and the Matrix account token.": "Informe homeserver e token da conta Matrix.",
      "Enter the IRC server, port, and nickname.": "Informe servidor, porta e nick da conta IRC.",
      "Metadata": "Metadados",
      "Routing": "Roteamento",
      "Adapter": "Adaptador",
      "Credential (optional for local QR sign-in)": "Credencial (opcional para QR local)",
      "For local QR sign-in, save the account and select Connect with QR.": "Para QR local, normalmente basta salvar a conta e clicar em Conectar QR.",
      "Account metadata (JSON)": "Metadata da conta (JSON)",
      "{\"profile\":\"personal\"}": "{\"profile\":\"pessoal\"}",
      "{\"target\":\"@customer\"}": "{\"target\":\"@cliente\"}",
      "Session adapter configuration (JSON)": "Adapter config da sessao (JSON)",
      "Save the account without a token if you don't have one.": "Salve a conta mesmo sem token.",
      "Select Connect with QR to start a local session.": "Clique em Conectar QR para abrir a sessao local.",
      "Scan the QR code. Select Show QR to open it again.": "Escaneie o QR e use Ver QR se precisar reabrir o codigo.",
      "Run a probe, then select Send test to verify the account.": "Rode Probe e depois Enviar teste para validar a conta.",
      "Bot token or JSON": "Token do bot ou JSON",
      "Access token or JSON": "Access token ou JSON",
      "Paste a token or JSON containing token or access_token, depending on the adapter.": "Voce pode colar o token puro ou um JSON com token/access_token conforme o adapter esperar.",
      "Additional adapter configuration (JSON)": "Adapter config adicional (JSON)",
      "{\"base_url\":\"https://api.example\",\"workspace\":\"ops\"}": "{\"base_url\":\"https://api.exemplo\",\"workspace\":\"ops\"}",
      "Paste the token into the credential field.": "Cole o token no campo de credencial.",
      "Save the account, then sign in to verify the token.": "Salve a conta e rode Login para validar o token.",
      "Run a probe to check the integration.": "Use Probe para checar saude da integracao.",
      "Send a test message to the intended destination.": "Envie uma mensagem teste no target final.",
      "Use JSON if the adapter needs multiple fields.": "Use JSON quando o adapter exigir mais de um campo.",
      "Save the account with the required configuration.": "Salve a conta com a configuracao necessaria.",
      "Sign in or run a probe to check the connection.": "Execute Login ou Probe para validar a conexao.",
      "Send a test message to finish setup.": "Envie uma mensagem teste para fechar o onboarding.",
      "QR image provided by the daemon.": "QR image fornecido pelo backend.",
      "Select a channel and an account": "Selecione um canal e uma conta",
      "Select a channel to configure the connection.": "Selecione um canal para configurar a conexao.",
      "Enter an account ID or select an existing account to sign in.": "Informe um account_id ou escolha uma conta existente para fazer login.",
      "Save the account before signing in or out or showing its QR code.": "Salve a conta antes de usar login, logout ou QRCode.",
      "not set": "nao definida",
      "default account": "conta default",
      "adapter configured": "adapter_config configurado",
      "Saved credential · leave blank to keep it": "Credencial salva · deixe em branco para manter",
      "Enabled": "Ativa",
      "Disabled": "Desativada",
      "Saved credential": "Credencial salva",
      "No credential": "Sem credencial",
      "<div class=\"meta-note\">Adapter configured</div>": "<div class=\"meta-note\">Adaptador configurado</div>",
      "<p class=\"meta-note\">No accounts configured.</p>": "<p class=\"meta-note\">Sem contas configuradas.</p>",
      "No accounts configured.": "Nenhuma conta configurada.",
      "Select a channel and enter the account ID.": "Selecione um canal e informe o account_id.",
      "Account not found.": "Conta nao encontrada.",
      "Rename account": "Renomear conta",
      "Rename": "Renomear",
      "No QR code is available for this account.": "Nenhum QR code disponivel para esta conta.",
      "Scan the QR code to finish connecting.": "Escaneie o QR code para concluir a conexao.",
      "Remove account": "Remover conta",
      "Remove": "Remover",
      "Cancel": "Cancelar",
      "Select a channel and an account.": "Selecione um canal e uma conta.",
      "Save the account before continuing.": "Salve a conta antes de executar esta acao.",
      "Channel, destination, and message are required.": "Canal, target e mensagem sao obrigatorios.",
      "Probe completed.": "Probe concluido.",
      "Select a channel and destination.": "Selecione canal e target."
    },
    "templates": {
      "[\"\",\" • External bridge\"]": [
        null,
        " • Bridge externa"
      ],
      "[\"\",\" This connector requires an external bridge or webhook.\"]": [
        null,
        " Este conector depende de bridge/webhook real para ativacao completa."
      ],
      "[\"\",\" • Local QR session\"]": [
        null,
        " • Sessao local com QR"
      ],
      "[\"\",\" This channel connects through a local session and a QR code.\"]": [
        null,
        " O onboarding principal acontece por sessao local e QRCode."
      ],
      "[\"\",\" • Authentication token\"]": [
        null,
        " • Token de autenticacao"
      ],
      "[\"\",\" This channel usually requires a token or JSON credentials.\"]": [
        null,
        " Este canal costuma ser ativado com token simples ou JSON de credencial."
      ],
      "[\"\",\" • Standard setup\"]": [
        null,
        " • Fluxo generico"
      ],
      "[\"Channel \",\" • protocol \",\"\"]": [
        "Canal ",
        " • protocolo ",
        null
      ],
      "[\"Channel \",\" • protocol \",\" • account not saved\"]": [
        "Canal ",
        " • protocolo ",
        " • conta ainda nao cadastrada"
      ],
      "[\"Session \",\" • health \",\"\"]": [
        "Sessao ",
        null,
        null
      ],
      "[\"Channel \",\"\"]": [
        "Canal ",
        null
      ],
      "[\"protocol \",\"\"]": [
        "protocolo ",
        null
      ],
      "[\"credential \",\"\"]": [
        "credencial ",
        null
      ],
      "[\"session \",\"\"]": [
        "sessao ",
        null
      ],
      "[\"<option value=\\\"\\\">Resolve automatically</option>\",\"\"]": [
        "<option value=\"\">Resolver automaticamente</option>",
        null
      ],
      "[\"<option value=\\\"\\\">All accounts</option>\",\"\"]": [
        "<option value=\"\">Todas contas</option>",
        null
      ],
      "[\"<option value=\\\"\\\">All channels</option>\",\"\"]": [
        "<option value=\"\">Todos canais</option>",
        null
      ],
      "[\"<p class=\\\"meta-note\\\">No channels loaded.</p>\"]": [
        "<p class=\"meta-note\">Nenhum canal carregado.</p>"
      ],
      "[\"<div class=\\\"meta-note\\\">protocol: \",\" \",\"</div>\"]": [
        "<div class=\"meta-note\">protocolo: ",
        null,
        null
      ],
      "[\"<div class=\\\"agent-skill-badges\\\"><span class=\\\"agent-skill-tag\\\">QR code ready</span></div>\"]": [
        "<div class=\"agent-skill-badges\"><span class=\"agent-skill-tag\">qr pronto</span></div>"
      ],
      "[\"<button class=\\\"ghost-btn text-sm\\\" type=\\\"button\\\" data-channel-action=\\\"show-qr\\\" data-channel=\\\"\",\"\\\" data-account=\\\"\",\"\\\">Show QR</button>\"]": [
        null,
        null,
        "\">Ver QR</button>"
      ],
      "[\"\\n          <div class=\\\"agent-channel-account-card\\\">\\n            <div class=\\\"agent-channel-account-head\\\">\\n              <div>\\n                <strong>\",\"</strong>\",\"\\n                <div class=\\\"meta-note\\\">\",\" · \",\" · \",\"</div>\\n                <div class=\\\"meta-note\\\">\",\"</div>\\n                \",\"\\n                \",\"\\n                \",\"\\n                \",\"\\n              </div>\\n              <div class=\\\"agent-channel-account-actions\\\">\\n                <button class=\\\"ghost-btn text-sm\\\" type=\\\"button\\\" data-channel-action=\\\"edit\\\" data-channel=\\\"\",\"\\\" data-account=\\\"\",\"\\\">Edit</button>\\n                <button class=\\\"ghost-btn text-sm\\\" type=\\\"button\\\" data-channel-action=\\\"login\\\" data-channel=\\\"\",\"\\\" data-account=\\\"\",\"\\\">\",\"</button>\\n                \",\"\\n                <button class=\\\"ghost-btn text-sm\\\" type=\\\"button\\\" data-channel-action=\\\"logout\\\" data-channel=\\\"\",\"\\\" data-account=\\\"\",\"\\\">Logout</button>\\n                <button class=\\\"ghost-btn text-sm\\\" type=\\\"button\\\" data-channel-action=\\\"default\\\" data-channel=\\\"\",\"\\\" data-account=\\\"\",\"\\\">Default</button>\\n                <button class=\\\"ghost-btn text-sm\\\" type=\\\"button\\\" data-channel-action=\\\"rename\\\" data-channel=\\\"\",\"\\\" data-account=\\\"\",\"\\\">Rename</button>\\n                <button class=\\\"ghost-btn text-sm danger\\\" type=\\\"button\\\" data-channel-action=\\\"remove\\\" data-channel=\\\"\",\"\\\" data-account=\\\"\",\"\\\">Remove</button>\\n              </div>\\n            </div>\\n          </div>\\n        \"]": [
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        "\">Editar</button>\n                <button class=\"ghost-btn text-sm\" type=\"button\" data-channel-action=\"login\" data-channel=\"",
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        "\">Renomear</button>\n                <button class=\"ghost-btn text-sm danger\" type=\"button\" data-channel-action=\"remove\" data-channel=\"",
        null,
        "\">Remover</button>\n              </div>\n            </div>\n          </div>\n        "
      ],
      "[\"\\n        <section class=\\\"glass agent-channel-card\\\">\\n          <div class=\\\"agent-channel-card-head\\\">\\n            <div class=\\\"agent-channel-card-meta\\\">\\n              <h4>\",\"</h4>\\n              \",\"\\n              \",\"\\n              <div class=\\\"agent-skill-badges\\\" \",\">\",\"</div>\\n            </div>\\n            <span class=\\\"meta-note\\\">\",\" accounts</span>\\n          </div>\\n          \",\"\\n          \",\"\\n        </section>\\n      \"]": [
        null,
        null,
        null,
        null,
        null,
        null,
        " conta(s)</span>\n          </div>\n          ",
        null,
        null
      ],
      "[\"<li class=\\\"meta-note\\\">No channel logs.</li>\"]": [
        "<li class=\"meta-note\">Sem logs de canais.</li>"
      ],
      "[\"Account \",\":\",\" saved.\"]": [
        "Conta ",
        null,
        " salva."
      ],
      "[\"New ID for \",\":\",\"\"]": [
        "Novo identificador para ",
        null,
        null
      ],
      "[\"Account renamed to \",\".\"]": [
        "Conta renomeada para ",
        null
      ],
      "[\"Remove \",\":\",\"?\"]": [
        "Remover ",
        null,
        null
      ],
      "[\"Message sent via \",\":\",\" (\",\")\"]": [
        "Mensagem enviada via ",
        null,
        null,
        null
      ],
      "[\"Destination resolved by \",\": \",\"\"]": [
        "Target resolvido por ",
        null,
        null
      ],
      "[\"Could not save the account: \",\"\"]": [
        "Falha ao salvar conta: ",
        null
      ],
      "[\"Error: \",\"\"]": [
        "Falha: ",
        null
      ],
      "[\"Could not send the message: \",\"\"]": [
        "Falha no envio: ",
        null
      ],
      "[\"Probe failed: \",\"\"]": [
        "Falha no probe: ",
        null
      ],
      "[\"Resolution failed: \",\"\"]": [
        "Falha no resolve: ",
        null
      ]
    }
  },
  "agent-control-plane": {
    "text": {
      "MLX-Pilot Agent": "Agente do MLX-Pilot",
      "en-US": "pt-BR",
      "No plugins detected.": "Nenhum plugin detectado.",
      "No summary.": "Sem resumo.",
      "configured": "configurado",
      "not configured": "sem config",
      "loaded": "carregado",
      "Configure": "Configurar",
      "Select a plugin": "Selecione um plugin",
      "No plugin selected.": "Nenhum plugin selecionado.",
      "No help available.": "Sem ajuda.",
      "enabled": "habilitado",
      "disabled": "desabilitado",
      "The effective policy is unavailable.": "Politica efetiva indisponivel.",
      "Memory settings updated.": "Config de memoria atualizada.",
      "No token budget data is available.": "Nenhuma telemetria de budget disponivel.",
      "yes": "sim",
      "no": "nao",
      "No critical problems detected.": "Nenhuma falha critica detectada no snapshot atual.",
      "No events match the current filter.": "Nenhum evento para o filtro atual.",
      "Plugin form restored.": "Formulario de plugin restaurado.",
      "Restored overrides from the daemon.": "Overrides restaurados do backend."
    },
    "templates": {
      "[\"Enable \",\"\"]": [
        "Habilitar ",
        null
      ],
      "[\"Plugin \",\" saved.\"]": [
        null,
        " salvo."
      ],
      "[\"Plugin \",\" updated.\"]": [
        null,
        " atualizado."
      ],
      "[\"\",\" profiles, \",\" toolsets, \",\" tools in the catalog.\"]": [
        null,
        " perfis, ",
        null,
        " tools catalogados."
      ],
      "[\"Profile \",\" applied.\"]": [
        null,
        " aplicado."
      ],
      "[\"Overrides saved for \",\".\"]": [
        "Overrides ",
        " salvos."
      ],
      "[\"Policy updated for \",\".\"]": [
        "Politica ",
        " atualizada."
      ],
      "[\"Memory \",\" with backend \",\". Runtime \",\" • toolset \",\".\"]": [
        "Memoria ",
        " com backend ",
        null,
        null,
        null
      ],
      "[\"Session: \",\"\"]": [
        "Sessao: ",
        null
      ],
      "[\"Provider/model: \",\"/\",\"\"]": [
        "Provider/modelo: ",
        null,
        null
      ],
      "[\"Profile: \",\" • tools \",\"\"]": [
        "Perfil: ",
        null,
        null
      ],
      "[\"Before compression: \",\"\"]": [
        "Antes da compressao: ",
        null
      ],
      "[\"History used: \",\"/\",\"\"]": [
        "Historico usado: ",
        null,
        null
      ],
      "[\"Summaries: \",\" • messages summarized \",\"\"]": [
        "Resumos: ",
        " • mensagens resumidas ",
        null
      ],
      "[\"Tools in the prompt: \",\"/\",\"\"]": [
        "Tools no prompt: ",
        null,
        null
      ],
      "[\"Critical: \",\"\"]": [
        "Critico: ",
        null
      ],
      "[\"Updated: \",\"\"]": [
        "Atualizado: ",
        null
      ],
      "[\"Daemon reported \",\"\"]": [
        "Daemon reportou ",
        null
      ],
      "[\"Plugin \",\" error: \",\"\"]": [
        null,
        " com erro: ",
        null
      ],
      "[\"Channel \",\":\",\" status: \",\"\"]": [
        "Canal ",
        null,
        " em estado ",
        null
      ],
      "[\"Critical token budget in session \",\"\"]": [
        "Budget critico na sessao ",
        null
      ],
      "[\"daemon \",\" • \",\" • active plugins \",\" • degraded channels \",\"\"]": [
        null,
        null,
        " • plugins ativos ",
        " • canais degradados ",
        null
      ],
      "[\"daemon \",\" • \",\" • runtime \",\" • toolset \",\" • provider profile \",\" • active plugins \",\" • degraded channels \",\"\"]": [
        null,
        null,
        null,
        null,
        null,
        " • plugins ativos ",
        " • canais degradados ",
        null
      ],
      "[\"Could not change the plugin: \",\"\"]": [
        "Falha ao alterar plugin: ",
        null
      ],
      "[\"Could not save the plugin: \",\"\"]": [
        "Falha ao salvar plugin: ",
        null
      ],
      "[\"Could not change the profile: \",\"\"]": [
        "Falha ao trocar profile: ",
        null
      ],
      "[\"Could not save the policy: \",\"\"]": [
        "Falha ao salvar politica: ",
        null
      ],
      "[\"Could not restore the policy: \",\"\"]": [
        "Falha ao restaurar politica: ",
        null
      ],
      "[\"Could not save memory settings: \",\"\"]": [
        "Falha ao salvar memoria: ",
        null
      ]
    }
  },
  "agent-skills": {
    "text": {
      "Skill check pending.": "Check das skills pendente.",
      "Enter the environment variable value, or leave it blank to keep the current value.": "Informe o valor do env. Deixe vazio para manter como esta.",
      "Save variable": "Salvar env",
      "Enter the configuration value.": "Informe o valor da configuracao.",
      "Save configuration": "Salvar config",
      "failed": "falhou",
      "No skills detected.": "Sem skills detectadas.",
      "active": "ativa",
      "enabled": "habilitada",
      "disabled": "desabilitada",
      "eligible": "eligivel",
      "missing requirements": "faltando requisitos",
      "No skills are missing installable dependencies.": "Nenhuma skill com dependencias instalaveis faltando.",
      "No skills need an environment variable or configuration.": "Nenhuma skill aguardando env/config."
    },
    "templates": {
      "[\"\",\"/\",\" eligible, \"]": [
        null,
        null,
        " elegiveis, "
      ],
      "[\"\",\" active, \"]": [
        null,
        " ativas, "
      ],
      "[\"\",\" missing dependencies, \"]": [
        null,
        " com dependencias faltando, "
      ],
      "[\"\",\" need configuration.\"]": [
        null,
        " aguardando config."
      ],
      "[\"\",\": no applicable installer\"]": [
        null,
        ": sem instalador relevante"
      ],
      "[\"Missing: \",\"\"]": [
        "Faltando: ",
        null
      ]
    }
  },
  "app": {
    "text": {
      "Attachments": "Anexos",
      "View text used from this file": "Ver texto usado deste arquivo",
      "Attachment": "Anexo",
      "Add attachments": "Adicionar anexos",
      "Enable vision": "Ativar visão",
      "Enable vision?": "Ativar visão?",
      "There is not enough disk space for the vision component.": "Não há espaço em disco suficiente para o componente de visão.",
      "The runtime will reload the model.": "O motor vai recarregar o modelo.",
      "Preparing vision…": "Preparando visão…",
      "Enable vision to send these attachments.": "Ative a visão para enviar estes anexos.",
      "The selected model cannot receive these attachments yet.": "O modelo selecionado ainda não pode receber estes anexos.",
      "Choose a model that can receive images and files.": "Escolha um modelo que aceite imagens e arquivos.",
      "Supported formats are PNG, JPEG, WebP, PDF, TXT, Markdown and CSV.": "Formatos aceitos: PNG, JPEG, WebP, PDF, TXT, Markdown e CSV.",
      "Image": "Imagem",
      "This file is unavailable. Attach it again to resend it.": "Este arquivo está indisponível. Anexe-o novamente para reenviar.",
      "Copy image": "Copiar imagem",
      "Reopen this image in the current draft after sending finishes.": "Ao concluir o envio, reabra a imagem no rascunho atual.",
      "Crop before sending": "Recorte antes de enviar",
      "Could not open this image.": "Não foi possível abrir esta imagem.",
      "Could not crop this image.": "Não foi possível recortar esta imagem.",
      "Reading text…": "Lendo texto…",
      "Text extraction requires a local daemon. Your image was not sent.": "A extração de texto exige um daemon local. Sua imagem não foi enviada.",
      "No text found.": "Nenhum texto encontrado.",
      "System OCR only.": "Somente OCR do sistema.",
      "Check filenames before reading": "Confira os nomes antes da leitura",
      "Check similar characters": "Verifique letras e números parecidos",
      "The readers disagree": "Leituras diferentes",
      "Small text": "Texto pequeno",
      "OCR unavailable": "OCR local indisponível. Use Extrair texto na imagem para instalar o modelo.",
      "Enter an exact filename": "Informe o nome exato do arquivo",
      "Check this filename": "Verifique este nome",
      "Check the original image": "Confira a imagem original",
      "Check the selection": "Confira a seleção",
      "Add filename": "Adicionar nome",
      "Confirm filenames": "Confirmar nomes",
      "Check unique names and extensions": "Confira os nomes, sem repetição, e as extensões .txt, .md, .log ou .csv",
      "Select at most 24 filenames.": "Selecione no máximo 24 nomes.",
      "Selection expired or draft changed": "Seleção expirada ou rascunho alterado",
      "Read": "Leia",
      "with read_file.": "com read_file.",
      "Zoom": "Ampliar",
      "Attachment unavailable": "Anexo indisponível",
      "Choose a compatible model or enable vision to send this conversation with attachments.": "Escolha um modelo compatível ou ative a visão para enviar esta conversa com anexos.",
      "Agent activity": "Atividade do Agent",
      "Tool approval required": "Ferramenta requer aprovação",
      "Allow once": "Permitir uma vez",
      "Deny": "Negar",
      "Decision sent": "Decisão enviada",
      "Approval resolved": "Aprovação processada",
      "Go to latest message": "Ir para a última mensagem",
      "Close": "Fechar",
      "This model can read images but cannot use tools with them. Continue with a direct response?": "Este modelo consegue ler imagens. Para este envio, o uso de ferramentas está indisponível. Continuar com uma resposta direta?",
      "Reduced motion is enabled by the operating system.": "Movimento reduzido pelo sistema operacional.",
      "Effects pause during generation and on low-power devices.": "Pausa os efeitos durante a geração e em dispositivos com poucos recursos.",
      "Full depth and pointer response while this window is active.": "Profundidade e interação com o cursor enquanto a janela estiver ativa.",
      "Static interface. No decorative animations or 3D effects.": "Interface estática, sem animações decorativas ou efeitos 3D.",
      "Navigate": "Navegar",
      "Reuse prompt": "Reutilizar pergunta",
      "Copy answer": "Copiar resposta",
      "On demand": "Sob demanda",
      "Start": "Iniciar",
      "Connect Ollama": "Conectar Ollama",
      "Install Ollama": "Instalar Ollama",
      "Install Ollama?": "Instalar Ollama?",
      "Download size unavailable": "Tamanho do download indisponível",
      "Time to first answer": "Tempo até a primeira resposta",
      "Copied": "Copiado",
      "Copy failed": "Falha ao copiar",
      "Session": "Conversa",
      "Model": "Modelo",
      "parameter": "parâmetro",
      "Tauri runtime unavailable": "Runtime Tauri indisponivel",
      "Error with no message": "Erro sem mensagem",
      "Promise rejected without a reason": "Promise rejeitada sem motivo",
      "Supports tool calling in the Agent.": "Permite usar ferramentas no Agente.",
      "Suitable for basic chat in this runtime.": "Indicado para chat simples neste runtime.",
      "Tool compatibility has yet to be verified.": "Compatibilidade ainda não validada para uso com tools.",
      "Optional": "Opcional",
      "Classic": "Clássico",
      "MLX-Pilot Agent": "Agente do MLX-Pilot",
      "Step-by-step planning (OODA)": "Planejamento por etapas (OODA)",
      "Secret configured": "Secret pronto",
      "Secret missing": "Secret pendente",
      "<div class=\"agent-empty-copy\">No profiles saved yet</div>": "<div class=\"agent-empty-copy\">Nenhum profile salvo ainda</div>",
      "Active": "Ativo",
      "Saved": "Salvo",
      "Edit the provider, model, endpoint, and secret reference. Activate a profile to use its backend in the Agent.": "Edite provider, modelo, endpoint e referencia de secret. Use o profile desejado para tornar esse backend ativo no Agent.",
      "Local models are grouped under the MLX-Pilot runtime.": "Modelos locais agrupados no runtime MLX-Pilot.",
      "Secret configured in the local environment.": "Secret configurado no ambiente local.",
      "default model": "modelo padrao",
      "Select a provider for the Agent.": "Selecione um provider para o Agent.",
      "Local models appear as MLX-Pilot. Choose the Agent model in the model picker.": "Modelos locais aparecem como MLX-Pilot. O modelo do Agent continua vindo do seletor de modelos.",
      "Check compatibility": "Verificar",
      "No engine information available.": "Não há dados dos motores disponíveis.",
      "View models": "Ver modelos",
      "tokens": "tokens",
      "Could not refresh models.": "Falha ao atualizar a lista de modelos.",
      "No models installed": "Nenhum modelo instalado",
      "No models match these filters.": "Nenhum modelo corresponde aos filtros.",
      "Browse catalog": "Explorar catálogo",
      "Clear filters": "Limpar filtros",
      "Model details": "Detalhes do modelo",
      "Average": "Média",
      "remaining": "restantes",
      "Could not refresh downloads.": "Falha ao atualizar os downloads.",
      "Invalid download response.": "Resposta inválida do serviço de downloads.",
      "Invalid catalog response.": "Resposta inválida do catálogo.",
      "Cancel": "Cancelar",
      "Searching Hugging Face…": "Buscando no Hugging Face…",
      "Could not search Hugging Face.": "Falha na busca do Hugging Face.",
      "Retry": "Tentar novamente",
      "Search results": "Resultados da busca",
      "No results. Try a different model name or family.": "Nenhum resultado. Tente outro nome de modelo ou família.",
      "Repository size": "Tamanho do repositório",
      "Downloads": "Downloads",
      "Likes": "Curtidas",
      "Updated": "Atualizado",
      "Download includes all files in the repository.": "O download inclui todos os arquivos do repositório.",
      "Inference engine": "Motor de inferência",
      "Preferred inference engine": "Motor de inferência preferido",
      "Automatic": "Automático",
      "Checking inference engines…": "Verificando motores de inferência…",
      "Inference engine saved.": "Motor de inferência salvo.",
      "Compatible": "Compatível",
      "Compatible with warnings": "Compatível com avisos",
      "Requires conversion": "Requer conversão",
      "Requires additional files": "Requer arquivos adicionais",
      "Insufficient memory": "Memória insuficiente",
      "Unsupported architecture": "Arquitetura incompatível",
      "Unsupported quantization": "Quantização incompatível",
      "Not installed": "Não instalado",
      "Installing": "Instalando",
      "Stopped": "Parado",
      "Ready": "Pronto",
      "Not ready": "Indisponível",
      "Decode": "Geração",
      "Total tokens": "Total de tokens",
      "End-to-end time": "Tempo total",
      "Iterations": "Iterações",
      "Tools": "Ferramentas",
      "Prompt tokens": "Tokens do prompt",
      "Generated tokens": "Tokens gerados",
      "Reasoning tokens": "Tokens de raciocínio",
      "Default": "Padrão",
      "Off": "Desativado",
      "On": "Ativado",
      "Minimal": "Mínimo",
      "Low": "Baixo",
      "Medium": "Médio",
      "High": "Alto",
      "Extra high": "Muito alto",
      "Max": "Máximo",
      "Model load": "Carga do modelo",
      "Time to first token": "Tempo até o primeiro token",
      "Prefill time": "Tempo de prefill",
      "Decode time": "Tempo de geração",
      "End-to-end speed": "Velocidade ponta a ponta",
      "Performance details": "Detalhes de desempenho",
      "Busy": "Ocupado",
      "Stopping": "Parando",
      "Updating": "Atualizando",
      "Start with Strata": "Iniciar com Strata",
      "Enter a whole-number context size between 4096 and 131072.": "Informe um tamanho de contexto inteiro entre 4096 e 131072.",
      "Answer speed": "Velocidade de geração",
      "Prefill speed": "Velocidade de prefill",
      "Context limit": "Limite de contexto",
      "Active requests": "Requisições ativas",
      "Queued requests": "Requisições na fila",
      "First engine token (last request)": "Primeiro token do motor (última requisição)",
      "utilization": "utilização",
      "Strata telemetry is unavailable.": "A telemetria do Strata está indisponível.",
      "Starting Strata…": "Iniciando Strata…",
      "Strata status updated.": "Status do Strata atualizado.",
      "Strata operation in progress…": "Operação do Strata em andamento…",
      "A Strata operation is already in progress.": "Já existe uma operação do Strata em andamento.",
      "Remove": "Remover",
      "local provider unavailable": "provider local indisponivel",
      "Preparing local providers": "Preparando providers locais",
      "Preparing local runtimes": "Preparando runtimes locais",
      "Chat becomes available for each model when its runtime is ready.": "O chat estará disponível para cada modelo quando seu runtime estiver pronto.",
      "Checking": "Verificando",
      "ready": "pronto",
      "not applicable": "nao aplicavel",
      "Could not retrieve startup status": "Falha ao consultar a inicializacao",
      "Daemon disconnected": "Daemon desconectado",
      "Local daemon unavailable": "Não foi possível conectar ao serviço local.",
      "Tool-ready": "Com ferramentas",
      "Chat-only": "Só chat",
      "No daemon endpoint responded.": "Nenhum endpoint do daemon respondeu.",
      "Degraded": "Degradado",
      "Starting": "Iniciando",
      "No runtime": "Sem runtime",
      "No model selected": "Nenhum modelo selecionado",
      "Loading conversation…": "Carregando conversa…",
      "Could not load conversation: ": "Falha ao carregar conversa: ",
      "Could not create the conversation.": "Não foi possível criar a conversa.",
      "Select a model": "Selecionar modelo",
      "New conversation": "Nova conversa",
      "Permissions": "Permissões",
      "unavailable": "indisponível",
      "Configure this provider's secret before activating the profile in the Agent.": "Configure o secret desse provider antes de ativar o profile no Agent.",
      "Profiles saved!": "Profiles salvos!",
      "Save profiles": "Salvar profiles",
      "Could not save the policy: ": "Não foi possível salvar a política: ",
      "&#9660; Collapse": "&#9660; Colapsar",
      "&#9654; Expand": "&#9654; Expandir",
      "<div class=\"model-menu-item\" style=\"pointer-events:none;color:var(--text-tertiary)\">No models found</div>": "<div class=\"model-menu-item\" style=\"pointer-events:none;color:var(--text-tertiary)\">Nenhum modelo encontrado</div>",
      "Loading models...": "Carregando modelos...",
      " • refreshing...": " • atualizando...",
      "<div style=\"padding:24px;text-align:center;color:var(--text-tertiary)\">Loading models...</div>": "<div style=\"padding:24px;text-align:center;color:var(--text-tertiary)\">Carregando modelos...</div>",
      "<div style=\"padding:24px;text-align:center;color:var(--text-tertiary)\">No models installed</div>": "<div style=\"padding:24px;text-align:center;color:var(--text-tertiary)\">Nenhum modelo instalado</div>",
      "Available": "Disponível",
      "Unavailable": "Indisponível",
      "Error: ": "Erro: ",
      "Untitled result": "Resultado sem titulo",
      "Recent web search context. Use these results in your answer and identify information from the web.": "Contexto de busca web recente. Use estes resultados quando responder e deixe claro quando a informacao veio da web.",
      "The web search returned no relevant results.": "Busca web executada, mas nenhum resultado relevante foi retornado.",
      "Queued": "Na fila",
      "Downloading": "Baixando",
      "Canceling": "Cancelando",
      "Completed": "Concluído",
      "Failed": "Falhou",
      "Canceled": "Cancelado",
      "Waiting": "Aguardando",
      "Could not cancel the download: ": "Erro ao cancelar download: ",
      "Download failed: ": "Erro no download: ",
      "<div style=\"padding:24px;text-align:center;color:var(--text-tertiary)\">No models found.</div>": "<div style=\"padding:24px;text-align:center;color:var(--text-tertiary)\">Nenhum modelo encontrado.</div>",
      "Download": "Baixar",
      "Select a model first.": "Selecione um modelo primeiro.",
      "Unknown error": "Erro desconhecido",
      "Generation interrupted.": "Geração interrompida.",
      "Incomplete response": "Resposta incompleta",
      "The response stream ended early.": "A conexão foi interrompida antes do fim da resposta.",
      "No response.": "Sem resposta.",
      "<div style=\"text-align:center;padding:24px;font-size:12px;color:var(--text-tertiary)\">Loading conversation...</div>": "<div style=\"text-align:center;padding:24px;font-size:12px;color:var(--text-tertiary)\">Carregando conversa...</div>",
      "This conversation contains no visible messages.": "Esta conversa não possui mensagens visíveis.",
      "<div class=\"thinking-indicator\"><span>Generating</span><span class=\"dots\"><span>.</span><span>.</span><span>.</span></span></div>": "<div class=\"thinking-indicator\"><span>Gerando</span><span class=\"dots\"><span>.</span><span>.</span><span>.</span></span></div>",
      "<span class=\"thinking-chevron\">&#9662;</span><span class=\"thinking-label\">Thinking</span>": "<span class=\"thinking-chevron\">&#9662;</span><span class=\"thinking-label\">Pensando</span>",
      "Streaming unavailable: TextDecoder is missing": "Streaming indisponivel: TextDecoder nao encontrado",
      "new": "nova",
      "Agent streaming failed": "Falha no streaming do agent",
      "<p class=\"agent-rail-empty\">No saved conversations.</p>": "<p class=\"agent-rail-empty\">Nenhuma conversa salva.</p>",
      "<div style=\"padding:8px 12px;font-size:12px;color:var(--text-tertiary)\">No sessions yet</div>": "<div style=\"padding:8px 12px;font-size:12px;color:var(--text-tertiary)\">Nenhuma sessão ainda</div>",
      "<div class=\"agent-empty-copy\">No plugins</div>": "<div class=\"agent-empty-copy\">Nenhum plugin</div>",
      "<div class=\"agent-empty-copy\">No skills</div>": "<div class=\"agent-empty-copy\">Nenhuma skill</div>",
      "<span style=\"color:var(--text-tertiary);font-size:12px\">No tools</span>": "<span style=\"color:var(--text-tertiary);font-size:12px\">Nenhum tool</span>",
      "Could not load channels: ": "Falha ao carregar canais: ",
      "<div style=\"padding:16px;text-align:center;color:var(--text-tertiary)\">No events</div>": "<div style=\"padding:16px;text-align:center;color:var(--text-tertiary)\">Nenhum evento</div>",
      "<div style=\"padding:16px;text-align:center;color:var(--text-tertiary)\">No events match this filter</div>": "<div style=\"padding:16px;text-align:center;color:var(--text-tertiary)\">Nenhum evento para este filtro</div>",
      "en-US": "pt-BR",
      "No UI events in this session.": "Sem eventos de UI nesta sessao.",
      "The native log is unavailable or empty.": "Log nativo indisponivel ou vazio.",
      "Browser": "Navegador",
      "External daemon": "Daemon externo",
      "Embedded daemon": "Daemon embutido",
      "Unavailable in the browser": "Indisponivel no navegador",
      "Console cleared": "Console limpo",
      "<div style=\"padding:16px;text-align:center;color:var(--text-tertiary)\">No variables</div>": "<div style=\"padding:16px;text-align:center;color:var(--text-tertiary)\">Nenhuma variável</div>",
      "Reveal": "Revelar",
      "No secret": "Sem valor",
      "Hide": "Ocultar",
      "Show": "Mostrar",
      "No variables were revealed for editing.": "Nenhuma variável foi revelada para edição.",
      "Saved!": "Salvo!",
      "Save variables": "Salvar variáveis",
      "New workflow": "Novo fluxo",
      " (not installed)": " (nao instalado)",
      "Unknown": "Desconhecido",
      "Node type is not registered with the daemon.": "Tipo de no nao registrado no daemon.",
      "Modified": "Alterado",
      "Unsaved": "Nao salvo",
      "New": "Novo",
      "<div class=\"flow-empty\">No nodes found</div>": "<div class=\"flow-empty\">Nenhum no encontrado</div>",
      "<option value=\"\" selected>Select…</option>": "<option value=\"\" selected>Selecione...</option>",
      "<option value=\"\">Nothing available</option>": "<option value=\"\">Nada disponivel</option>",
      "<div class=\"workflow-inspector-empty\"><div class=\"workflow-pane-title\">Properties</div><span>No node selected</span></div>": "<div class=\"workflow-inspector-empty\"><div class=\"workflow-pane-title\">Propriedades</div><span>Nenhum no selecionado</span></div>",
      "<span class=\"workflow-inspector-muted\">No connections</span>": "<span class=\"workflow-inspector-muted\">Nenhuma conexao</span>",
      "Success": "Sucesso",
      "Skipped": "Pulado",
      "Disabled": "Desativado",
      "Not run": "Nao executado",
      "Running": "Executando",
      "Timed out": "Tempo esgotado",
      "<span class=\"status-dot online\"></span><span>Valid workflow</span>": "<span class=\"status-dot online\"></span><span>Fluxo valido</span>",
      "<div class=\"flow-empty\">No saved workflows yet</div>": "<div class=\"flow-empty\">Nenhum fluxo salvo ainda</div>",
      "no trigger": "sem gatilho",
      "Inactive": "Inativo",
      "Save": "Salvar",
      "Saving...": "Salvando...",
      "Could not save the workflow: ": "Erro ao salvar o fluxo: ",
      "Valid workflow": "Fluxo valido",
      "Could not open the workflow: ": "Erro ao abrir o fluxo: ",
      "Could not delete the workflow: ": "Erro ao apagar o fluxo: ",
      "Run": "Executar",
      "Running...": "Executando...",
      "Run failed: ": "Erro ao executar: ",
      "<div class=\"flow-empty\">No runs recorded</div>": "<div class=\"flow-empty\">Nenhuma execucao registrada</div>",
      "<div class=\"flow-empty\">No MCP servers configured</div>": "<div class=\"flow-empty\">Nenhum servidor MCP configurado</div>",
      "Not checked": "Nao sondado",
      "Enter at least a name and command for the server.": "Informe ao menos o nome e o comando do servidor.",
      "Could not save the MCP server: ": "Erro ao salvar o servidor MCP: ",
      "none": "nenhuma",
      "Could not remove the MCP server: ": "Erro ao remover o servidor MCP: ",
      "Invalid JSON: ": "JSON invalido: ",
      "Could not convert the n8n workflow: ": "Erro ao converter o workflow do n8n: ",
      "Use a JSON object.": "Use um objeto JSON.",
      "More": "Mais",
      "More sections": "Mais seções",
      "Notes & Tasks": "Notas e tarefas",
      "Rename conversation": "Renomear conversa",
      "Delete conversation": "Excluir conversa",
      "Wait for the response to finish.": "Aguarde o fim da resposta.",
      "Collapse history": "Recolher histórico",
      "Show history": "Mostrar histórico",
      "`exec` is disabled. Enable it only when you need to run commands.": "`exec` esta desativada; mantenha assim para uso seguro ou habilite apenas quando precisar executar comandos.",
      "Enable `grep` for more precise code audits.": "Habilite `grep` para auditorias de codigo mais precisas.",
      "The `deny` policy blocks actions. Use `ask` to review actions before they run.": "Approval em `deny` bloqueia acoes operacionais; use `ask` para fluxo assistido.",
      "The runtime is ready for local work with the main tools enabled and approval prompts turned on.": "Runtime coerente para operacao local: ferramentas principais ativas e aprovacao assistida.",
      "## Runtime and policies": "## Runtime e politicas",
      "## Suggested changes": "## Ajustes sugeridos",
      "No immediate changes needed.": "Nenhum ajuste imediato.",
      "## Active integrations": "## Integracoes ativas",
      "## Immediate action": "## Acao imediata",
      "No immediate action needed.": "Nenhuma acao imediata detectada.",
      "no summary": "sem resumo",
      "## Recent risks": "## Riscos recentes",
      "## Items to review": "## Itens de atencao",
      "No recent events showed a clear operational risk.": "Nenhum evento recente com risco operacional evidente.",
      "## Latest events": "## Ultimos eventos",
      "No recent audit events.": "Sem eventos de auditoria recentes.",
      "Collecting daemon status...\nGenerating local diagnostics...": "Coletando estado real do daemon...\nGerando diagnostico local deterministico...",
      "Select a valid model before running the agent.": "Selecione um modelo valido antes de executar o agent.",
      "Streaming unavailable. Falling back to /agent/run": "Stream indisponivel; usando /agent/run",
      "Loading...": "Carregando...",
      "Refresh": "Atualizar",
      "Copied to the clipboard": "Conteudo copiado para a area de transferencia",
      "Settings saved!": "Configurações salvas!",
      "Could not save": "Erro ao salvar",
      "Apply all settings": "Aplicar todas as configurações",
      "Sessions unavailable while offline.": "Sessões indisponíveis enquanto estiver offline.",
      "Copied!": "Copiado!",
      "Copy": "Copiar",
      "No session selected": "Nenhuma sessão selecionada"
    },
    "templates": {
      "[\"\\n          <div class=\\\"plugin-info\\\" style=\\\"width:100%\\\">\\n            <div style=\\\"display:flex;align-items:center;justify-content:space-between;gap:12px;flex-wrap:wrap;margin-bottom:10px\\\">\\n              <span class=\\\"plugin-name\\\">\",\"</span>\\n              <div style=\\\"display:flex;align-items:center;gap:8px;flex-wrap:wrap\\\">\\n                <span class=\\\"agent-meta-pill\\\">\",\"</span>\\n                <span class=\\\"agent-meta-pill agent-provider-profile-status\\\">\",\"</span>\\n                <button class=\\\"action-btn\\\" type=\\\"button\\\" data-action=\\\"use\\\"\",\">Use in Agent</button>\\n                <button class=\\\"action-btn danger\\\" type=\\\"button\\\" data-action=\\\"remove\\\">Remove</button>\\n              </div>\\n            </div>\\n            <div class=\\\"config-fields\\\">\\n              <div class=\\\"config-field\\\">\\n                <label>Profile ID</label>\\n                <input type=\\\"text\\\" class=\\\"input\\\" data-field=\\\"id\\\" value=\\\"\",\"\\\" placeholder=\\\"openai-prod\\\" />\\n              </div>\\n              <div class=\\\"config-field\\\">\\n                <label>Provider</label>\\n                <select class=\\\"input\\\" data-field=\\\"provider\\\">\",\"</select>\\n              </div>\\n              <div class=\\\"config-field\\\">\\n                <label>Model ID</label>\\n                <input type=\\\"text\\\" class=\\\"input\\\" data-field=\\\"model_id\\\" value=\\\"\",\"\\\" placeholder=\\\"gpt-4o-mini\\\" />\\n              </div>\\n              <div class=\\\"config-field\\\">\\n                <label>Base URL</label>\\n                <input type=\\\"text\\\" class=\\\"input\\\" data-field=\\\"base_url\\\" value=\\\"\",\"\\\" placeholder=\\\"Optional\\\" />\\n              </div>\\n              <div class=\\\"config-field\\\">\\n                <label>Secret Ref</label>\\n                <input type=\\\"text\\\" class=\\\"input\\\" data-field=\\\"api_key_ref\\\" value=\\\"\",\"\\\" placeholder=\\\"OPENAI_API_KEY\\\" />\\n              </div>\\n              <div class=\\\"config-field\\\">\\n                <label>Runtime</label>\\n                <select class=\\\"input\\\" data-field=\\\"runtime_variant\\\"></select>\\n              </div>\\n              <div class=\\\"config-field\\\" style=\\\"grid-column:1 / -1\\\">\\n                <label>Description</label>\\n                <input type=\\\"text\\\" class=\\\"input\\\" data-field=\\\"description\\\" value=\\\"\",\"\\\" placeholder=\\\"Production cloud profile\\\" />\\n              </div>\\n            </div>\\n          </div>\"]": [
        null,
        null,
        null,
        null,
        ">Usar no Agent</button>\n                <button class=\"action-btn danger\" type=\"button\" data-action=\"remove\">Remover</button>\n              </div>\n            </div>\n            <div class=\"config-fields\">\n              <div class=\"config-field\">\n                <label>Profile ID</label>\n                <input type=\"text\" class=\"input\" data-field=\"id\" value=\"",
        null,
        null,
        null,
        "\" placeholder=\"Opcional\" />\n              </div>\n              <div class=\"config-field\">\n                <label>Secret Ref</label>\n                <input type=\"text\" class=\"input\" data-field=\"api_key_ref\" value=\"",
        null,
        null
      ],
      "[\"Active profile: \",\" (\",\").\"]": [
        "Profile ativo: ",
        null,
        null
      ],
      "[\"Duplicate profile ID: \",\"\"]": [
        "Profile ID duplicado: ",
        null
      ],
      "[\"\",\" appears once its secret is configured. Default model: \",\".\"]": [
        null,
        " so aparece quando ja existe secret configurado. Modelo padrao: ",
        null
      ],
      "[\"Timed out accessing \",\"\"]": [
        "Tempo limite ao acessar ",
        null
      ],
      "[\"\",\" is not ready: \",\"\"]": [
        null,
        " nao esta pronto: ",
        null
      ],
      "[\"\",\"% · \",\" of \",\"\",\"\"]": [
        null,
        null,
        " de ",
        null,
        null
      ],
      "[\"Connected to \",\"\"]": [
        "Conectado em ",
        null
      ],
      "[\"Daemon \",\" unavailable\"]": [
        null,
        " indisponível"
      ],
      "[\"No daemon responded. Tried: \",\"\"]": [
        "Nenhum daemon respondeu. Tentativas: ",
        null
      ],
      "[\"\",\". Approval: \",\". Configure permissions\"]": [
        null,
        ". Aprovação: ",
        ". Configurar permissões"
      ],
      "[\"Select a model · \",\"\"]": [
        "Selecionar modelo · ",
        null
      ],
      "[\"Select a model: \",\"\"]": [
        "Selecionar modelo: ",
        null
      ],
      "[\"Configured value: \",\"\"]": [
        "Valor configurado: ",
        null
      ],
      "[\"\",\" installed model\",\" • \",\" Tool-ready\",\"\"]": [
        null,
        " modelo",
        " no dispositivo • ",
        " com suporte a ferramentas",
        null
      ],
      "[\"Remove model \",\"?\"]": [
        "Remover modelo ",
        null
      ],
      "[\"Summary: \",\"\"]": [
        "Resumo: ",
        null
      ],
      "[\"Query: \",\"\"]": [
        "Consulta: ",
        null
      ],
      "[\"Web search added to the context (\",\" result\",\").\"]": [
        "Busca web anexada ao contexto (",
        " resultado",
        null
      ],
      "[\"Web search could not run: \",\"\"]": [
        "Busca web nao executada: ",
        null
      ],
      "[\"Web search failed: \",\"\"]": [
        "Busca web falhou: ",
        null
      ],
      "[\"\",\" in progress\"]": [
        null,
        " em andamento"
      ],
      "[\"\",\" recent download\",\"\"]": [
        null,
        " recente",
        null
      ],
      "[\"\",\" of \",\"\"]": [
        null,
        " de ",
        null
      ],
      "[\"\",\" of \",\" files\"]": [
        null,
        " de ",
        " arquivos"
      ],
      "[\"Error: \",\"\"]": [
        "Erro: ",
        null
      ],
      "[\"Starting stream: provider=\",\" model=\",\" session=\",\"\"]": [
        "Iniciando stream: provider=",
        null,
        null,
        null
      ],
      "[\"Started: \",\" session=\",\"\"]": [
        "Iniciada: ",
        null,
        null
      ],
      "[\"Tool '\",\"' completed\"]": ["Ferramenta '","' concluída"],
      "[\"Tool '\",\"' denied\"]": ["Ferramenta '","' negada"],
      "[\"Download size \",\"\"]": ["Tamanho do download ",null],
      "[\"Disk space available \",\"\"]": ["Espaço disponível ",null],
      "[\"View \",\"\"]": ["Ver ",null],
      "[\"Remove \",\"\"]": ["Remover ",null],
      "[\"Running tool '\",\"'...\"]": [
        "Executando a ferramenta '",
        null
      ],
      "[\"Completed: \",\"\",\"\"]": [
        "Concluida: ",
        null,
        null
      ],
      "[\"Tool '\",\"' completed\",\"\"]": [
        null,
        "' concluida",
        null
      ],
      "[\"Denied: \",\"\",\"\"]": [
        "Negada: ",
        null,
        null
      ],
      "[\"Tool '\",\" denied\",\"\"]": [
        null,
        "' negada",
        null
      ],
      "[\"Completed: tokens=\",\" latency=\",\"ms session=\",\"\"]": [
        "Concluido: tokens=",
        " tempo=",
        null,
        null
      ],
      "[\"<span class=\\\"metric\\\"><span class=\\\"metric-label\\\">Time</span> <span class=\\\"metric-value\\\">\",\"s</span></span>\"]": [
        "<span class=\"metric\"><span class=\"metric-label\">Tempo</span> <span class=\"metric-value\">",
        null
      ],
      "[\"<span class=\\\"metric\\\"><span class=\\\"metric-label\\\">AIRLLM</span> <span class=\\\"metric-value\\\">Active</span></span>\"]": [
        "<span class=\"metric\"><span class=\"metric-label\">AIRLLM</span> <span class=\"metric-value\">Ativo</span></span>"
      ],
      "[\"<span class=\\\"metric\\\"><span class=\\\"metric-label\\\">Iterations</span> <span class=\\\"metric-value\\\">\",\"</span></span>\"]": [
        "<span class=\"metric\"><span class=\"metric-label\">Iterações</span> <span class=\"metric-value\">",
        null
      ],
      "[\"Session \",\"\"]": [
        "Sessao ",
        null
      ],
      "[\"<span class=\\\"agent-session-name\\\" title=\\\"\",\"\\\">\",\"</span>\\n          <span class=\\\"agent-session-count\\\" aria-label=\\\"\",\" messages\\\">\",\"</span>\"]": [
        null,
        null,
        null,
        " mensagens\">",
        null
      ],
      "[\"\",\" lines\"]": [
        null,
        " linhas"
      ],
      "[\"Updated \",\"\"]": [
        "Atualizado ",
        null
      ],
      "[\"Node \",\"\"]": [
        "No ",
        null
      ],
      "[\"<button class=\\\"workflow-node-port input\\\" type=\\\"button\\\" data-port=\\\"input\\\" data-node-id=\\\"\",\"\\\" aria-label=\\\"Connect input\\\"></button>\"]": [
        null,
        "\" aria-label=\"Conectar entrada\"></button>"
      ],
      "[\"<button class=\\\"workflow-node-port output \",\"\\\" type=\\\"button\\\" data-port=\\\"output\\\" data-node-id=\\\"\",\"\\\" data-port-name=\\\"\",\"\\\" style=\\\"top:\",\"px\\\" aria-label=\\\"Connect output \",\"\\\">\",\"</button>\"]": [
        null,
        null,
        null,
        null,
        "px\" aria-label=\"Conectar saida ",
        null,
        null
      ],
      "[\"<option value=\\\"\",\"\\\" selected>\",\" (outside the list)</option>\"]": [
        null,
        null,
        " (fora da lista)</option>"
      ],
      "[\"\\n      <div class=\\\"workflow-node-selected\\\" style=\\\"--node-color:\",\"\\\">\\n        <div class=\\\"workflow-node-head workflow-inspector-head\\\">\\n          <span class=\\\"workflow-node-glyph\\\">\",\"</span>\\n          <span><strong>\",\"</strong><span>\",\"</span></span>\\n          <button class=\\\"workflow-icon-btn\\\" id=\\\"flow-delete-node-btn\\\" type=\\\"button\\\" title=\\\"Delete node\\\" aria-label=\\\"Delete node\\\">&times;</button>\\n        </div>\\n        <div class=\\\"workflow-inspector-form\\\">\\n          <div class=\\\"settings-field\\\">\\n            <label for=\\\"flow-node-name\\\">Name</label>\\n            <input class=\\\"input\\\" id=\\\"flow-node-name\\\" value=\\\"\",\"\\\" />\\n            <span class=\\\"workflow-inspector-muted\\\">Used in expressions $node[\\\"\",\"\\\"].</span>\\n          </div>\\n          \",\"\\n          <details class=\\\"workflow-inspector-advanced\\\" \",\">\\n            <summary>Advanced</summary>\\n            \",\"\\n            <label class=\\\"workflow-inspector-toggle\\\">\\n              <input id=\\\"flow-node-disabled\\\" type=\\\"checkbox\\\" \",\" />\\n              <span>Node disabled (passes input through)</span>\\n            </label>\\n            <div class=\\\"settings-field\\\">\\n              <label for=\\\"flow-node-on-error\\\">On error</label>\\n              <select class=\\\"input\\\" id=\\\"flow-node-on-error\\\">\\n                <option value=\\\"stop\\\" \",\">Stop the run</option>\\n                <option value=\\\"continue\\\" \",\">Continue with input</option>\\n              </select>\\n            </div>\\n            <div class=\\\"settings-field\\\">\\n              <label for=\\\"flow-node-retries\\\">Attempts</label>\\n              <input class=\\\"input\\\" id=\\\"flow-node-retries\\\" type=\\\"number\\\" min=\\\"1\\\" max=\\\"10\\\" value=\\\"\",\"\\\" />\\n            </div>\\n            <div class=\\\"settings-field\\\">\\n              <label for=\\\"flow-node-parameters\\\">Parameters (raw JSON)</label>\\n              <textarea class=\\\"input workflow-expression-input\\\" id=\\\"flow-node-parameters\\\" rows=\\\"6\\\" spellcheck=\\\"false\\\">\",\"</textarea>\\n              <div class=\\\"workflow-parameter-error\\\" id=\\\"flow-parameter-error\\\"></div>\\n              <button class=\\\"action-btn\\\" id=\\\"flow-apply-parameters-btn\\\" type=\\\"button\\\">Apply JSON</button>\\n            </div>\\n          </details>\\n          <div class=\\\"settings-field\\\">\\n            <label>Outputs</label>\\n            <div class=\\\"workflow-node-connections\\\">\\n              \",\"\\n            </div>\\n          </div>\\n          \",\"\\n        </div>\\n      </div>\\n    \"]": [
        null,
        null,
        null,
        null,
        "</span></span>\n          <button class=\"workflow-icon-btn\" id=\"flow-delete-node-btn\" type=\"button\" title=\"Excluir no\" aria-label=\"Excluir no\">&times;</button>\n        </div>\n        <div class=\"workflow-inspector-form\">\n          <div class=\"settings-field\">\n            <label for=\"flow-node-name\">Nome</label>\n            <input class=\"input\" id=\"flow-node-name\" value=\"",
        "\" />\n            <span class=\"workflow-inspector-muted\">Usado por expressoes $node[\"",
        null,
        null,
        ">\n            <summary>Avancado</summary>\n            ",
        null,
        " />\n              <span>No desativado (repassa a entrada)</span>\n            </label>\n            <div class=\"settings-field\">\n              <label for=\"flow-node-on-error\">Em caso de erro</label>\n              <select class=\"input\" id=\"flow-node-on-error\">\n                <option value=\"stop\" ",
        ">Parar a execucao</option>\n                <option value=\"continue\" ",
        ">Continuar com a entrada</option>\n              </select>\n            </div>\n            <div class=\"settings-field\">\n              <label for=\"flow-node-retries\">Tentativas</label>\n              <input class=\"input\" id=\"flow-node-retries\" type=\"number\" min=\"1\" max=\"10\" value=\"",
        "\" />\n            </div>\n            <div class=\"settings-field\">\n              <label for=\"flow-node-parameters\">Parametros (JSON bruto)</label>\n              <textarea class=\"input workflow-expression-input\" id=\"flow-node-parameters\" rows=\"6\" spellcheck=\"false\">",
        "</textarea>\n              <div class=\"workflow-parameter-error\" id=\"flow-parameter-error\"></div>\n              <button class=\"action-btn\" id=\"flow-apply-parameters-btn\" type=\"button\">Aplicar JSON</button>\n            </div>\n          </details>\n          <div class=\"settings-field\">\n            <label>Saidas</label>\n            <div class=\"workflow-node-connections\">\n              ",
        null,
        null
      ],
      "[\"\\n            <div class=\\\"settings-field\\\">\\n              <label>Last run</label>\\n              <div class=\\\"flow-node-run \",\"\\\">\\n                <strong>\",\"</strong>\\n                <span>\",\" ms - \",\" tentativa\",\"</span>\\n                \",\"\\n              </div>\\n              <pre class=\\\"flow-run-output\\\">\",\"</pre>\\n            </div>\\n          \"]": [
        "\n            <div class=\"settings-field\">\n              <label>Ultima execucao</label>\n              <div class=\"flow-node-run ",
        null,
        null,
        null,
        null,
        null,
        null,
        null
      ],
      "[\"Node catalog unavailable: \",\"\"]": [
        "Catalogo de nos indisponivel: ",
        null
      ],
      "[\"\\n      <div class=\\\"flow-list-row \",\"\\\">\\n        <div class=\\\"flow-list-summary\\\">\\n          <strong>\",\"</strong>\\n          <span>\",\" node\",\" - \",\"</span>\\n        </div>\\n        <span class=\\\"flow-list-state \",\"\\\">\",\"</span>\\n        <button class=\\\"action-btn\\\" type=\\\"button\\\" data-flow-open=\\\"\",\"\\\">Open</button>\\n      </div>\\n    \"]": [
        null,
        null,
        null,
        " no",
        null,
        null,
        null,
        null,
        "\">Abrir</button>\n      </div>\n    "
      ],
      "[\"Workflow saved: \",\"\"]": [
        "Fluxo salvo: ",
        null
      ],
      "[\"Invalid workflow: \",\"\"]": [
        "Fluxo invalido: ",
        null
      ],
      "[\"Workflow opened: \",\"\"]": [
        "Fluxo aberto: ",
        null
      ],
      "[\"Delete the workflow \\\"\",\"\\\" and its entire history?\"]": [
        "Apagar o fluxo \"",
        "\" e todo o seu historico?"
      ],
      "[\"Workflow deleted: \",\"\"]": [
        "Fluxo apagado: ",
        null
      ],
      "[\"Invalid test payload: \",\"\"]": [
        "Payload de teste invalido: ",
        null
      ],
      "[\"Run \",\" in \",\" ms\",\"\"]": [
        "Execucao ",
        " em ",
        null,
        null
      ],
      "[\"\\n      <div class=\\\"flow-run-head \",\"\\\">\\n        <span class=\\\"status-dot \",\"\\\"></span>\\n        <strong>\",\"</strong>\\n        <span>\",\" ms</span>\\n        <span>\",\"</span>\\n      </div>\\n      \",\"\\n      <table class=\\\"flow-run-table\\\">\\n        <thead><tr><th>Node</th><th>Status</th><th>Input</th><th>Output</th><th>Time</th></tr></thead>\\n        <tbody>\\n          \",\"\\n        </tbody>\\n      </table>\\n      \",\"\\n      <details class=\\\"flow-run-payload-details\\\">\\n        <summary>Final output (\",\" item\",\")</summary>\\n        <pre class=\\\"flow-run-output\\\">\",\"</pre>\\n      </details>\\n    \"]": [
        null,
        null,
        null,
        null,
        null,
        null,
        "\n      <table class=\"flow-run-table\">\n        <thead><tr><th>No</th><th>Estado</th><th>Entrada</th><th>Saida</th><th>Tempo</th></tr></thead>\n        <tbody>\n          ",
        null,
        "\n      <details class=\"flow-run-payload-details\">\n        <summary>Saida final (",
        null,
        null,
        null
      ],
      "[\"Run history unavailable: \",\"\"]": [
        "Historico indisponivel: ",
        null
      ],
      "[\"\",\" tool\",\"\"]": [
        null,
        " ferramenta",
        null
      ],
      "[\"\\n        <div class=\\\"flow-list-row\\\">\\n          <div class=\\\"flow-list-summary\\\">\\n            <strong>\",\"</strong>\\n            <span>\",\"</span>\\n          </div>\\n          <span class=\\\"flow-list-state \",\"\\\">\",\"</span>\\n          <button class=\\\"action-btn\\\" type=\\\"button\\\" data-mcp-probe=\\\"\",\"\\\">Test</button>\\n          <button class=\\\"action-btn danger\\\" type=\\\"button\\\" data-mcp-delete=\\\"\",\"\\\">Remove</button>\\n        </div>\\n      \"]": [
        null,
        null,
        null,
        null,
        null,
        "\">Testar</button>\n          <button class=\"action-btn danger\" type=\"button\" data-mcp-delete=\"",
        "\">Remover</button>\n        </div>\n      "
      ],
      "[\"MCP server saved: \",\"\"]": [
        "Servidor MCP salvo: ",
        null
      ],
      "[\"Connecting to \",\"...\"]": [
        "Conectando em ",
        null
      ],
      "[\"<span class=\\\"status-dot online\\\"></span><span>\",\": \",\" tool(s) — \",\"</span>\"]": [
        null,
        null,
        " ferramenta(s) — ",
        null
      ],
      "[\"Remove the MCP server \\\"\",\"\\\"?\"]": [
        "Remover o servidor MCP \"",
        null
      ],
      "[\"MCP server removed: \",\"\"]": [
        "Servidor MCP removido: ",
        null
      ],
      "[\"Workflow imported: \",\"\"]": [
        "Fluxo importado: ",
        null
      ],
      "[\"n8n workflow converted: \",\" nodes\",\"\"]": [
        "Workflow do n8n convertido: ",
        " nos",
        null
      ],
      "[\", \",\" warning(s)\"]": [
        null,
        " aviso(s)"
      ],
      "[\"Workflow converted with \",\" warning(s):\\n\\n\",\"\"]": [
        "Workflow convertido com ",
        " aviso(s):\n\n",
        null
      ],
      "[\"Model list unavailable: \",\"\"]": [
        "Lista de modelos indisponivel: ",
        null
      ],
      "[\"\",\", more sections\"]": [
        null,
        ", mais seções"
      ],
      "[\"\",\": no account configured\"]": [
        null,
        ": sem conta configurada"
      ],
      "[\"\",\"/\",\": disconnected\"]": [
        null,
        null,
        ": desconectado"
      ],
      "[\"- Model: \",\"\"]": [
        "- Modelo: ",
        null
      ],
      "[\"- Execution: \",\"\"]": [
        "- Execucao: ",
        null
      ],
      "[\"- Enabled tools: \",\"\"]": [
        "- Tools ativas: ",
        null
      ],
      "[\"- Disabled tools: \",\"\"]": [
        "- Tools desativadas: ",
        null
      ],
      "[\"\",\": plugin disabled\"]": [
        null,
        ": plugin desativado"
      ],
      "[\"\",\": skill inactive or ineligible\"]": [
        null,
        ": skill inativa ou inelegivel"
      ],
      "[\"- Channels found: \",\"\"]": [
        "- Channels encontrados: ",
        null
      ],
      "[\"- Active plugins: \",\"\"]": [
        "- Plugins ativos: ",
        null
      ],
      "[\"- Active skills: \",\"\"]": [
        "- Skills ativas: ",
        null
      ],
      "[\"- Events reviewed: \",\"\"]": [
        "- Eventos analisados: ",
        null
      ],
      "[\"- Events with potential risk: \",\"\"]": [
        "- Eventos com risco: ",
        null
      ],
      "[\"Running shortcut: \",\"\"]": [
        "Executando atalho: ",
        null
      ],
      "[\"Shortcut completed: \",\"\"]": [
        "Atalho concluido: ",
        null
      ],
      "[\"<div class=\\\"msg-avatar assistant\\\" aria-label=\\\"Agent\\\">›_</div><div class=\\\"msg-body\\\"><div class=\\\"msg-content markdown-body\\\"><div class=\\\"thinking-indicator\\\"><span>Processing</span><span class=\\\"dots\\\"><span>.</span><span>.</span><span>.</span></span></div></div></div>\"]": [
        "<div class=\"msg-avatar assistant\" aria-label=\"Agente\">›_</div><div class=\"msg-body\"><div class=\"msg-content markdown-body\"><div class=\"thinking-indicator\"><span>Processando</span><span class=\"dots\"><span>.</span><span>.</span><span>.</span></span></div></div></div>"
      ],
      "[\"Sending message: provider=\",\" model=\",\" session=\",\"\"]": [
        "Enviando mensagem: provider=",
        null,
        null,
        null
      ],
      "[\"Run completed: tokens=\",\" latency=\",\"ms session=\",\"\"]": [
        "Run concluido: tokens=",
        " tempo=",
        null,
        null
      ],
      "[\"<span style=\\\"color:var(--rose)\\\">Error: \",\"</span>\"]": [
        "<span style=\"color:var(--rose)\">Erro: ",
        null
      ],
      "[\"Could not copy the console: \",\"\"]": [
        "Falha ao copiar console: ",
        null
      ],
      "[\"<div class=\\\"code-block\\\"><div class=\\\"code-header\\\"><span class=\\\"code-lang\\\">\",\"</span><button class=\\\"code-copy\\\">Copy</button></div><pre><code>\",\"</code></pre></div>\"]": [
        null,
        "</span><button class=\"code-copy\">Copiar</button></div><pre><code>",
        null
      ]
    }
  },
  "index": {
    "Jump to settings": "Ir para configuração",
    "Provider Profiles": "Perfis de provedor",
    "Audit Trail": "Trilha de auditoria",
    "Exec full": "Execução completa",
    "Approval ask": "Pedir aprovação",
    "Deep Research": "Pesquisa aprofundada",
    "2 rounds": "2 rodadas",
    "3 rounds": "3 rodadas",
    "5 rounds": "5 rodadas",
    "8 rounds": "8 rodadas",
    "Fact-check": "Verificar fatos",
    "Backend (Override)": "Backend manual",
    "CPU-only": "Somente CPU",
    "Score": "Pontuação",
    "Params": "Parâmetros",
    "Quant": "Quantização",
    "Hardware & Model Fit": "Hardware e compatibilidade",
    "llama.cpp Server": "Servidor llama.cpp",
    "AIRLLM Fallback": "Alternativa com AIRLLM",
    "AIRLLM fallback": "Alternativa com AIRLLM",
    "Search and commands": "Busca e comandos",
    "Web": "Web",
    "Find a section, conversation or model": "Buscar seção, conversa ou modelo",
    "Search results": "Resultados da busca",
    "Close": "Fechar",
    "No matches": "Nenhum resultado",
    "Filter sessions": "Filtrar conversas",
    "Session panel width": "Largura do painel de conversas",
    "Go to latest message": "Ir para a última mensagem",
    "Stop generation": "Interromper geração",
    "Send your query to Brave Search for web results": "Enviar sua pergunta ao Brave Search para buscar na Web",
    "Appearance": "Aparência",
    "Visual quality": "Qualidade visual",
    "Adaptive": "Adaptativa",
    "Cinematic": "Cinematográfica",
    "Performance": "Desempenho",
    "Theme": "Tema",
    "Orbit": "Órbita",
    "Graphite": "Grafite",
    "Disable animations": "Desativar animações",
    "Language": "Idioma",
    "Interface language": "Idioma da interface",
    "Starting MLX Pilot": "Iniciando o MLX Pilot",
    "Startup": "Inicialização",
    "Connecting to the local daemon...": "Conectando ao daemon local...",
    "Cancel": "Cancelar",
    "Retry": "Tentar novamente",
    "Technical details": "Detalhes técnicos",
    "Waiting for diagnostics...": "Aguardando diagnóstico...",
    "EN": "PT",
    "Sessions": "Sessões",
    "Loading sessions...": "Carregando sessões...",
    "Connecting to the daemon...": "Conectando ao daemon...",
    "MLX Pilot, open Chat": "MLX Pilot, abrir Chat",
    "Main navigation": "Navegação principal",
    "Models": "Modelos",
    "Agent": "Agente",
    "More sections": "Mais seções",
    "Notes & Tasks": "Notas e tarefas",
    "More": "Mais",
    "History": "Histórico",
    "Memory": "Memória",
    "Compare": "Comparar",
    "Research": "Pesquisa",
    "Presentations": "Apresentações",
    "Settings": "Configurações",
    "Select a model": "Selecione um modelo",
    "How can I help today?": "Como posso ajudar hoje?",
    "to send": "para enviar",
    "for a new line": "para pular uma linha",
    "Web search": "Busca web",
    "Apply a preset to the next message": "Aplicar preset à próxima mensagem",
    "Reasoning": "Raciocínio",
    "Reasoning level": "Nível de raciocínio",
    "Send a message...": "Envie uma mensagem...",
    "Send": "Enviar",
    "Model library": "Biblioteca de modelos",
    "Engines": "Motores",
    "Downloads": "Downloads",
    "Compact view": "Visualização compacta",
    "Search Hugging Face": "Buscar no Hugging Face",
    "View installed models": "Ver modelos instalados",
    "Sort results": "Ordenar resultados",
    "Most downloads": "Mais baixados",
    "Most likes": "Mais curtidos",
    "Smallest first": "Menor tamanho",
    "Search by family": "Buscar por família",
    "Search installed models": "Buscar modelos instalados",
    "Filter models": "Filtrar modelos",
    "All models": "Todos os modelos",
    "Available": "Disponíveis",
    "Supports tools": "Com ferramentas",
    "Open an installed model to check engine compatibility.": "Abra um modelo instalado para conferir quais motores são compatíveis.",
    "Manage Strata": "Gerenciar Strata",
    "Discover Models": "Explorar modelos",
    "Find, download, and manage models for local inference": "Busque, baixe e gerencie modelos para inferência local",
    "Catalog": "Catálogo",
    "Installed": "Instalados",
    "Search models": "Buscar modelos",
    "Model installation": "Instalacao de modelos",
    "Search by name to find models on Hugging Face": "Busque por nome para encontrar modelos no HuggingFace",
    "Loading...": "Carregando...",
    "Refresh": "Atualizar",
    "Loading models...": "Carregando modelos...",
    "Collapse history": "Recolher histórico",
    "New conversation": "Nova conversa",
    "Export conversation": "Exportar conversa",
    "Conversation": "Conversa",
    "Conversation history": "Histórico de conversas",
    "Conversations": "Conversas",
    "Conversation messages": "Mensagens da conversa",
    "How can I help?": "Como posso ajudar?",
    "Suggestions to get started": "Sugestões para começar",
    "Review runtime": "Revisar ambiente",
    "View integrations": "Ver integrações",
    "Review audit log": "Revisar auditoria",
    "Review the agent's current configuration and suggest runtime changes.": "Revise a configuração atual do agente e sugira mudanças no ambiente de execução.",
    "List the channels and tell me which need immediate attention.": "Liste os canais e indique quais precisam de atenção imediata.",
    "Review the latest audit events and summarize operational risks.": "Revise os últimos eventos de auditoria e resuma os riscos operacionais.",
    "Message to the agent": "Mensagem para o agente",
    "Write a message…": "Escreva uma mensagem…",
    "Model": "Modelo",
    "Configure permissions": "Configurar permissões",
    "Permissions": "Permissões",
    "Send message": "Enviar mensagem",
    "Send message (Enter)": "Enviar mensagem (Enter)",
    "Agent settings": "Configuração do agente",
    "Runtime & Policies": "Runtime & Políticas",
    "Tools & Skills": "Ferramentas & Skills",
    "Channels": "Canais",
    "Observability": "Observabilidade",
    "Set the agent's inference backend, autonomy level, and provider profiles.": "Defina o backend de inferência, o nível de autonomia e os profiles de provider do agente.",
    "Agent provider": "Provedor do agente",
    "Runtime selection": "Escolha do runtime",
    "Local models appear as MLX-Pilot. Cloud providers appear once you configure a secret.": "Modelos locais aparecem como MLX-Pilot. Providers cloud so aparecem quando ja existe secret configurado.",
    "Execution": "Execução",
    "Blocked": "Bloqueado",
    "Read-only": "Somente leitura",
    "Dry run": "Simulação",
    "Full access": "Completo",
    "Approval": "Aprovação",
    "Deny": "Negar",
    "Ask": "Solicitar",
    "Risk-based": "Por risco",
    "Automatic": "Automática",
    "Available tools": "Tools Disponiveis",
    "+ New profile": "+ Novo profile",
    "Save profiles": "Salvar profiles",
    "Show or hide advanced profiles": "Mostrar/ocultar profiles avancados",
    "▼ Collapse": "▼ Colapsar",
    "Loading profiles...": "Carregando profiles...",
    "Edit the provider, model, endpoint, and secret reference. Activate a profile to use its backend in the Agent.": "Edite provider, modelo, endpoint e referência de secret. Use o profile desejado para tornar esse backend ativo no Agent.",
    "Installed skills, active plugins, and agent capabilities.": "Skills instaladas, plugins ativos e recursos de execução do agente.",
    "Agent skills. Click to enable or disable.": "Habilidades ativas do agente. Clique para ativar/desativar.",
    "Loading skills...": "Carregando skills...",
    "Extensions and backends. Use the toggle to enable or disable.": "Extensoes e backends. Use o toggle para ativar/desativar.",
    "Loading plugins...": "Carregando plugins...",
    "Channel accounts": "Contas de canais",
    "Channel": "Canal",
    "Account identifier": "Identificador da conta",
    "team": "equipe",
    "Credential": "Credencial",
    "Advanced options": "Opções avançadas",
    "Metadata (JSON)": "Metadados (JSON)",
    "Routing (JSON)": "Roteamento (JSON)",
    "Adapter (JSON)": "Adaptador (JSON)",
    "Enabled account": "Conta ativa",
    "Channel default": "Padrão do canal",
    "Save account": "Salvar conta",
    "New account": "Nova conta",
    "Confirm": "Confirmar",
    "WhatsApp QR code": "QR do WhatsApp",
    "Test connection and delivery": "Testar conexão e envio",
    "Account": "Conta",
    "Destination": "Destino",
    "Message": "Mensagem",
    "Check connection": "Verificar conexão",
    "Check destination": "Verificar destino",
    "Operation history": "Histórico de operações",
    "Refresh history": "Atualizar histórico",
    "Agent audit events and usage metrics.": "Fluxo de auditoria e metricas de uso do agente.",
    "All": "Todas",
    "Tools": "Ferramentas",
    "Approvals": "Aprovacoes",
    "Errors": "Erros",
    "Loading audit events...": "Carregando auditoria...",
    "No model selected": "Nenhum modelo selecionado",
    "Provider awaiting handshake": "Provider aguardando handshake",
    "MLX Pilot native workflow engine. Runs without an external service or API key.": "Crie e execute fluxos no MLX Pilot sem serviços externos ou chaves de API.",
    "Workflow name": "Nome do fluxo",
    "New": "Novo",
    "Enable webhook and scheduled triggers": "Publica os gatilhos de webhook e agenda",
    "Active": "Ativo",
    "Undo": "Desfazer",
    "Redo": "Refazer",
    "Accepts the native format and n8n workflow exports": "Aceita o formato nativo e workflows exportados do n8n",
    "Import": "Importar",
    "Export": "Exportar",
    "Validate": "Validar",
    "Save": "Salvar",
    "Run": "Executar",
    "Delete": "Excluir",
    "Nodes": "Nós",
    "Search nodes": "Buscar nós",
    "Workflow canvas": "Canvas do fluxo",
    "Empty workflow": "Fluxo vazio",
    "Add a node from the palette.": "Adicione um no pela paleta.",
    "Zoom out": "Diminuir zoom",
    "Zoom in": "Aumentar zoom",
    "Saved copy": "Cópia salva",
    "Sharp pixels": "Sem suavização",
    "Select area": "Selecionar área",
    "Image area": "Área da imagem",
    "Drag to select an area. Use the arrow keys to move it and Shift + arrows to resize it.": "Arraste para selecionar uma área. Use as setas para mover e Shift + setas para redimensionar.",
    "Select a smaller area to stay under 8 million pixels and 8 MiB.": "Selecione uma área menor para respeitar os limites de 8 milhões de pixels e 8 MiB.",
    "Extract text": "Extrair texto",
    "Copy text": "Copiar texto",
    "Restore original": "Restaurar original",
    "Use crop": "Usar recorte",
    "Extracted text": "Texto extraído",
    "On Windows, the first extraction may download a 21.31 MB model. Images are processed locally.": "No Windows, a primeira extração pode baixar um modelo de 21,31 MB. As imagens são processadas localmente.",
    "Fit": "Ajustar",
    "Properties": "Propriedades",
    "No node selected": "Nenhum no selecionado",
    "Test payload (JSON)": "Payload de teste (JSON)",
    "{ \"text\": \"Example content\" }": "{ \"texto\": \"Conteudo de exemplo\" }",
    "The payload supplies input to the first node. A JSON array creates multiple input items. Save the workflow before running it.": "Vira os itens do no inicial. Uma lista JSON gera varios itens. Salve o fluxo antes de executar.",
    "Saved workflows": "Fluxos salvos",
    "No saved workflows yet": "Nenhum fluxo salvo ainda",
    "MCP servers": "Servidores MCP",
    "Servers are available in the": "Ficam disponiveis no no",
    "node. Click Test to load their tools.": ". Clique em Testar para carregar as ferramentas.",
    "No MCP servers configured": "Nenhum servidor MCP configurado",
    "Name": "Nome",
    "files": "arquivos",
    "Command": "Comando",
    "Arguments (one per line)": "Argumentos (um por linha)",
    "Environment (KEY=value, one per line)": "Ambiente (CHAVE=valor, um por linha)",
    "Save server": "Salvar servidor",
    "Run result": "Resultado da execucao",
    "No runs recorded": "Nenhuma execucao registrada",
    "Diagnostics for the app, embedded daemon, and recent events": "Diagnostico interno do app, daemon embutido e eventos recentes",
    "Copy": "Copiar",
    "Clear": "Limpar",
    "Checking...": "Verificando...",
    "Process": "Processo",
    "Native desktop": "Desktop nativo",
    "Log file": "Arquivo de log",
    "Unavailable in the browser": "Indisponivel no navegador",
    "Events": "Eventos",
    "0 lines": "0 linhas",
    "Waiting for events...": "Aguardando eventos...",
    "Iterative research with a visual report": "Pesquisa iterativa multi-etapa com relatório visual",
    "Research question": "Pergunta de pesquisa",
    "Example: What are the main techniques for fine-tuning LLMs?": "Ex: Quais são as principais técnicas de fine-tuning para LLMs em 2025?",
    "Auto (detect)": "Auto (detectar)",
    "Search: Auto": "Busca: Auto",
    "Category: Auto": "Categoria: Auto",
    "Product": "Produto",
    "Comparison": "Comparação",
    "Guide": "Guia",
    "Start research": "Iniciar Pesquisa",
    "Research in progress": "Pesquisas em Andamento",
    "Research library": "Biblioteca de Pesquisas",
    "No completed research yet": "Nenhuma pesquisa concluída",
    "← Library": "← Biblioteca",
    "Export PDF": "Exportar PDF",
    "Export HTML": "Exportar HTML",
    "Open in Chat": "Abrir no Chat",
    "Detect your hardware and see which models run well": "Detecte seu hardware e descubra quais modelos rodam bem",
    "Mode: Detected": "Modo: Detectado",
    "Scan hardware": "Escanear Hardware",
    "Click Scan hardware to detect your system": "Clique em \"Escanear Hardware\" para detectar seu sistema",
    "Manual hardware simulator": "Simulador de Hardware Manual",
    "GPU / Device": "GPU / Aparelho",
    "Use detected hardware": "Hardware detectado / usar atual",
    "Custom": "Personalizada",
    "GPU name": "Nome da GPU",
    "Example: RTX 4070 Ti Super": "Ex: RTX 4070 Ti Super",
    "Unified memory": "Memória unificada",
    "Quantity": "Quantidade",
    "Qty": "Qtd",
    "On Macs, the CPU and GPU share unified memory. The simulator uses the same estimate as hardware detection: about 75% is available to the GPU.": "No Mac, CPU e GPU usam a mesma memória (unificada). Cerca de 75% dela fica disponível para a GPU — a mesma regra usada quando o app detecta um Mac de verdade.",
    "System RAM": "RAM do Sistema",
    "Use detected RAM": "Manter detectada",
    "Auto (preset or system)": "Auto (pelo preset/sistema)",
    "Restore the detected hardware values": "Restaurar valores para o hardware real detectado",
    "Restore detected hardware": "Restaurar hardware real",
    "Apply simulation": "Aplicar simulação",
    "Ranked models": "Modelos Ranqueados",
    "Speed": "Velocidade",
    "Quality": "Qualidade",
    "General": "Geral",
    "Code": "Código",
    "Creative": "Criativo",
    "Analysis": "Análise",
    "Scan your hardware first": "Escaneie o hardware primeiro",
    "Serving profiles": "Perfis de Serve",
    "System preferences and integrations": "Preferências do sistema e integrações",
    "MLX-Pilot Agent": "Agente do MLX-Pilot",
    "The agent is built into MLX-Pilot. Choose a model and manage tools in Agent settings.": "O agente faz parte do MLX-Pilot. Escolha um modelo e gerencie as ferramentas nas configurações do agente.",
    "Local provider": "Provedor local",
    "MLX Command": "Comando do MLX",
    "MLX Prefix Args": "Argumentos iniciais do MLX",
    "Binary Path": "Caminho do executável",
    "Base URL": "URL base",
    "Context Size": "Tamanho do contexto",
    "Auto-start": "Iniciar automaticamente",
    "Auto-install": "Instalar automaticamente",
    "Environment & Secrets": "Variáveis de ambiente e segredos",
    "Threshold RAM (%)": "Limite de RAM (%)",
    "Python Command": "Comando do Python",
    "Bridge Script": "Script de integração",
    "Install or update": "Instalar ou atualizar",
    "Context size (tokens)": "Tamanho de contexto (tokens)",
    "Larger contexts can use more RAM and VRAM. Stop Strata before starting with a different context.": "Contextos maiores podem usar mais RAM e VRAM. Pare o Strata antes de iniciar com outro tamanho de contexto.",
    "Start selected model": "Iniciar modelo selecionado",
    "Stop": "Parar",
    "Telemetry snapshot": "Dados de telemetria",
    "Timeout (seconds)": "Timeout (segundos)",
    "Loading variables...": "Carregando variáveis...",
    "Save variables": "Salvar variáveis",
    "Apply all settings": "Aplicar todas as configurações"
  },
  "wave1": {
    "text": {
      "Setup and history": "Parâmetros e histórico",
      "Time to first token": "Tempo até o primeiro token",
      "Prefill": "Processamento do prompt",
      "Decode": "Geração",
      "Generated tokens": "Tokens gerados",
      "Total time": "Tempo total",
      "User": "Usuário",
      "Assistant": "Assistente",
      "System": "Sistema",
      "Tool": "Ferramenta",
      "Note": "Nota",
      "Long term": "Longo prazo",
      "Semantic match": "Correspondência semântica",
      "Search score": "Relevância",
      "Read more": "Ler mais",
      "Show less": "Mostrar menos",
      "Compare models": "Comparar modelos",
      "Run the same prompt in parallel, compare responses and vote for one.": "Envie o mesmo prompt em paralelo, compare as respostas e vote na sua preferida.",
      "Prompt": "Prompt",
      "What would you like to test?": "O que você quer testar?",
      "System prompt (optional)": "Instruções do sistema (opcional)",
      "Refresh models": "Atualizar modelos",
      "Blind comparison": "Comparação às cegas",
      "Temperature": "Temperatura",
      "Max tokens": "Limite de tokens",
      "Comparison history": "Histórico de comparações",
      "Results": "Resultados",
      "Generation settings were not saved with this run.": "Os parâmetros de geração não foram salvos nesta execução.",
      "Hidden model": "Modelo oculto",
      "Response latency": "Latência de resposta",
      "Export metrics": "Exportar métricas",
      "No completed responses with latency data.": "Nenhuma resposta concluída com dados de latência.",
      "Total time per request, measured in parallel. Output length and runtime conditions may differ. Failed requests are excluded.": "Tempo total de cada solicitação em paralelo. A extensão das respostas e as condições de execução podem variar. Solicitações com erro ficam de fora.",
      "Request failed. Reveal models for details.": "Falha na solicitação. Revele os modelos para ver os detalhes.",
      "Actions": "Ações",
      "<div class=\"preset-item\" style=\"cursor:default;color:var(--text-tertiary,#8a8aa0)\">No presets yet</div>": "<div class=\"preset-item\" style=\"cursor:default;color:var(--text-tertiary,#8a8aa0)\">Nenhum preset ainda</div>",
      "Open Chat to use a preset": "Abra o Chat para usar um preset",
      "\" applied to the message": "\" aplicado à mensagem",
      "Manage presets": "Gerenciar presets",
      "<div class=\"manager-list\"></div><div class=\"mfoot\"><button class=\"wave1-btn\" data-new>+ New preset</button></div>": "<div class=\"manager-list\"></div><div class=\"mfoot\"><button class=\"wave1-btn\" data-new>+ Novo preset</button></div>",
      "<div class=\"wave1-empty\">No presets yet. Create your first one.</div>": "<div class=\"wave1-empty\">Nenhum preset. Crie o primeiro!</div>",
      "Delete this preset?": "Excluir este preset?",
      "Preset deleted": "Preset excluído",
      "Edit preset": "Editar preset",
      "New preset": "Novo preset",
      "<div class=\"mfoot\"><button class=\"wave1-btn ghost\" data-cancel>Cancel</button><button class=\"wave1-btn\" data-save>Save</button></div>": "<div class=\"mfoot\"><button class=\"wave1-btn ghost\" data-cancel>Cancelar</button><button class=\"wave1-btn\" data-save>Salvar</button></div>",
      "Name is required": "Nome é obrigatório",
      "Preset saved": "Preset salvo",
      "★ Pinned": "★ Fixadas",
      "☆ Pinned only": "☆ Só fixadas",
      "<div class=\"wave1-empty\">No memories found.</div>": "<div class=\"wave1-empty\">Nenhuma memória encontrada.</div>",
      "(untitled)": "(sem título)",
      "<div class=\"wave1-empty\">Loading…</div>": "<div class=\"wave1-empty\">Carregando…</div>",
      "<div class=\"wave1-empty\">Error: ": "<div class=\"wave1-empty\">Erro: ",
      "Add memory": "Adicionar memória",
      "Content is required": "Conteúdo é obrigatório",
      "Memory added": "Memória adicionada",
      "Delete this memory?": "Excluir esta memória?",
      "Memory deleted": "Memória excluída",
      "<span class=\"wave1-label\">No models available. Download models from the Models tab.</span>": "<span class=\"wave1-label\">Nenhum modelo disponível. Baixe modelos na aba Modelos.</span>",
      "<span class=\"model\">model hidden</span>": "<span class=\"model\">modelo oculto</span>",
      "(empty)": "(vazio)",
      "✓ Preferred": "✓ Melhor",
      "Vote for this response": "Votar nesta resposta",
      "Hide models": "Ocultar modelos",
      "Reveal models": "Revelar modelos",
      "Models visible": "Modelos visíveis",
      "Vote: ": "Voto: ",
      "<div class=\"wave1-empty\">No comparisons yet.</div>": "<div class=\"wave1-empty\">Nenhuma comparação ainda.</div>",
      "<span class=\"wave1-badge\">blind</span>": "<span class=\"wave1-badge\">cego</span>",
      "Enter a prompt": "Escreva um prompt",
      "Select at least two models": "Escolha pelo menos 2 modelos",
      "Comparing…": "Comparando…",
      "<div class=\"wave1-empty\">Generating responses…</div>": "<div class=\"wave1-empty\">Gerando respostas…</div>",
      "Compare": "Comparar",
      "No model available to synthesize responses": "Nenhum modelo para sintetizar",
      "Synthesizing…": "Sintetizando…",
      "Synthesize (AI judge)": "Sintetizar (juiz IA)",
      "Delete this comparison?": "Excluir esta comparação?",
      "Hide archived conversations": "Ocultar arquivadas",
      "Show archived conversations": "Mostrar arquivadas",
      "<div class=\"wave1-empty\">No conversations.</div>": "<div class=\"wave1-empty\">Nenhuma conversa.</div>",
      "Untitled": "Sem título",
      "<span class=\"wave1-badge\">archived</span>": "<span class=\"wave1-badge\">arquivada</span>",
      "Unpin": "Desafixar",
      "Pin": "Fixar",
      "Unarchive": "Desarquivar",
      "Archive": "Arquivar",
      "<div class=\"wave1-empty\">Loading transcript…</div>": "<div class=\"wave1-empty\">Carregando conversa…</div>",
      "<div class=\"wave1-empty\">This conversation has no messages.</div>": "<div class=\"wave1-empty\">Conversa vazia.</div>",
      "Folder name (leave blank to remove):": "Nome da pasta (vazio = remover):",
      "Conversation fork created": "Fork criado",
      "Format: md, json, txt, or html": "Formato: md, json, txt ou html",
      "Delete this conversation?": "Excluir esta conversa?",
      "<div class=\"wave1-empty\">Select a conversation.</div>": "<div class=\"wave1-empty\">Selecione uma conversa.</div>",
      "Edit message:": "Editar mensagem:",
      "Delete all messages after this one?": "Remover todas as mensagens APÓS esta?",
      "Delete this message?": "Excluir esta mensagem?"
    },
    "templates": {
      "[\"\\n      <div class=\\\"wave1-field\\\"><label>Name *</label><input class=\\\"wave1-input\\\" data-f=\\\"name\\\" value=\\\"\",\"\\\" placeholder=\\\"Example: Code reviewer\\\"></div>\\n      <div class=\\\"wave1-field\\\"><label>Description</label><input class=\\\"wave1-input\\\" data-f=\\\"description\\\" value=\\\"\",\"\\\"></div>\\n      <div class=\\\"wave1-field\\\"><label>System prompt</label><textarea class=\\\"wave1-textarea\\\" data-f=\\\"system_prompt\\\" rows=\\\"3\\\">\",\"</textarea></div>\\n      <div class=\\\"two\\\">\\n        <div class=\\\"wave1-field\\\"><label>Prefix (before the message)</label><input class=\\\"wave1-input\\\" data-f=\\\"prefix\\\" value=\\\"\",\"\\\"></div>\\n        <div class=\\\"wave1-field\\\"><label>Suffix (after the message)</label><input class=\\\"wave1-input\\\" data-f=\\\"suffix\\\" value=\\\"\",\"\\\"></div>\\n      </div>\\n      <div class=\\\"two\\\">\\n        <div class=\\\"wave1-field\\\"><label>Preferred model (optional)</label><input class=\\\"wave1-input\\\" data-f=\\\"model_id\\\" value=\\\"\",\"\\\"></div>\\n        <div class=\\\"wave1-field\\\"><label>Tags (comma-separated)</label><input class=\\\"wave1-input\\\" data-f=\\\"tags\\\" value=\\\"\",\"\\\"></div>\\n      </div>\\n      <div class=\\\"two\\\">\\n        <div class=\\\"wave1-field\\\"><label>Temperature</label><input class=\\\"wave1-input\\\" type=\\\"number\\\" step=\\\"0.05\\\" min=\\\"0\\\" max=\\\"2\\\" data-f=\\\"temperature\\\" value=\\\"\",\"\\\"></div>\\n        <div class=\\\"wave1-field\\\"><label>Max tokens</label><input class=\\\"wave1-input\\\" type=\\\"number\\\" min=\\\"1\\\" data-f=\\\"max_tokens\\\" value=\\\"\",\"\\\"></div>\\n      </div>\\n      <div class=\\\"wave1-field\\\"><label><input type=\\\"checkbox\\\" data-f=\\\"favorite\\\" \",\"> Favorite</label></div>\\n    \"]": [
        "\n      <div class=\"wave1-field\"><label>Nome *</label><input class=\"wave1-input\" data-f=\"name\" value=\"",
        "\" placeholder=\"Ex.: Revisor de código\"></div>\n      <div class=\"wave1-field\"><label>Descrição</label><input class=\"wave1-input\" data-f=\"description\" value=\"",
        null,
        "</textarea></div>\n      <div class=\"two\">\n        <div class=\"wave1-field\"><label>Prefixo (antes da msg)</label><input class=\"wave1-input\" data-f=\"prefix\" value=\"",
        "\"></div>\n        <div class=\"wave1-field\"><label>Sufixo (após a msg)</label><input class=\"wave1-input\" data-f=\"suffix\" value=\"",
        "\"></div>\n      </div>\n      <div class=\"two\">\n        <div class=\"wave1-field\"><label>Modelo preferido (opcional)</label><input class=\"wave1-input\" data-f=\"model_id\" value=\"",
        "\"></div>\n        <div class=\"wave1-field\"><label>Tags (vírgula)</label><input class=\"wave1-input\" data-f=\"tags\" value=\"",
        null,
        null,
        null,
        "> Favorito</label></div>\n    "
      ],
      "[\"<div class=\\\"wave1-card\\\"><div class=\\\"row\\\"><div>\\n            <div class=\\\"title\\\">\",\"\",\"</div>\\n            <div class=\\\"preview\\\">\",\"</div></div>\\n            <div class=\\\"wave1-actions\\\">\\n              <button class=\\\"wave1-btn ghost sm\\\" data-edit=\\\"\",\"\\\">Edit</button>\\n              <button class=\\\"wave1-btn danger sm\\\" data-del=\\\"\",\"\\\">Delete</button>\\n            </div></div></div>\"]": [
        null,
        null,
        null,
        null,
        "\">Editar</button>\n              <button class=\"wave1-btn danger sm\" data-del=\"",
        "\">Excluir</button>\n            </div></div></div>"
      ],
      "[\"\\n      <div class=\\\"wave1-head\\\">\\n        <div><h2>Memory</h2><div class=\\\"sub\\\">Persistent knowledge the agent can retrieve later using hybrid keyword search.</div></div>\\n        <button class=\\\"wave1-btn\\\" id=\\\"mem-add\\\">+ Add memory</button>\\n      </div>\\n      <div class=\\\"wave1-toolbar\\\">\\n        <input class=\\\"wave1-input grow\\\" id=\\\"mem-search\\\" placeholder=\\\"Search memory…\\\" value=\\\"\",\"\\\">\\n        <button class=\\\"wave1-btn ghost \",\"\\\" id=\\\"mem-pinned\\\">\",\"</button>\\n        <button class=\\\"wave1-btn ghost\\\" id=\\\"mem-refresh\\\">Refresh</button>\\n      </div>\\n      <div id=\\\"mem-list\\\"></div>\"]": [
        "\n      <div class=\"wave1-head\">\n        <div><h2>Memória</h2><div class=\"sub\">Consulte e organize as informações que o agente pode recuperar em outras conversas.</div></div>\n        <button class=\"wave1-btn\" id=\"mem-add\">+ Adicionar memória</button>\n      </div>\n      <div class=\"wave1-toolbar\">\n        <input class=\"wave1-input grow\" id=\"mem-search\" placeholder=\"Buscar na memória…\" value=\"",
        null,
        null,
        "</button>\n        <button class=\"wave1-btn ghost\" id=\"mem-refresh\">Atualizar</button>\n      </div>\n      <div id=\"mem-list\"></div>"
      ],
      "[\"<div class=\\\"wave1-card\\\"><div class=\\\"row\\\"><div style=\\\"flex:1\\\">\\n        <div class=\\\"title\\\">\",\"</div>\\n        <div class=\\\"preview\\\">\",\"</div>\\n        <div class=\\\"wave1-badges\\\">\\n          \",\"\\n          \",\"\\n          \",\"\\n          \",\"\\n        </div></div>\\n        <div class=\\\"wave1-actions\\\">\\n          <button class=\\\"wave1-btn ghost sm\\\" data-pin=\\\"\",\"\\\">\",\"</button>\\n          <button class=\\\"wave1-btn danger sm\\\" data-del=\\\"\",\"\\\">Delete</button>\\n        </div></div></div>\"]": [
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        null,
        "\">Excluir</button>\n        </div></div></div>"
      ],
      "[\"\\n      <div class=\\\"wave1-field\\\"><label>Title</label><input class=\\\"wave1-input\\\" data-f=\\\"title\\\" placeholder=\\\"Example: Preferred technology stack\\\"></div>\\n      <div class=\\\"wave1-field\\\"><label>Content *</label><textarea class=\\\"wave1-textarea\\\" data-f=\\\"content\\\" rows=\\\"4\\\"></textarea></div>\\n      <div class=\\\"two\\\">\\n        <div class=\\\"wave1-field\\\"><label>Type</label><input class=\\\"wave1-input\\\" data-f=\\\"kind\\\" value=\\\"note\\\"></div>\\n        <div class=\\\"wave1-field\\\"><label>Tags (comma-separated)</label><input class=\\\"wave1-input\\\" data-f=\\\"tags\\\"></div>\\n      </div>\\n      <div class=\\\"mfoot\\\"><button class=\\\"wave1-btn ghost\\\" data-cancel>Cancel</button><button class=\\\"wave1-btn\\\" data-save>Save</button></div>\\n    \"]": [
        "\n      <div class=\"wave1-field\"><label>Título</label><input class=\"wave1-input\" data-f=\"title\" placeholder=\"Ex.: Preferência de stack\"></div>\n      <div class=\"wave1-field\"><label>Conteúdo *</label><textarea class=\"wave1-textarea\" data-f=\"content\" rows=\"4\"></textarea></div>\n      <div class=\"two\">\n        <div class=\"wave1-field\"><label>Tipo</label><input class=\"wave1-input\" data-f=\"kind\" value=\"note\"></div>\n        <div class=\"wave1-field\"><label>Tags (vírgula)</label><input class=\"wave1-input\" data-f=\"tags\"></div>\n      </div>\n      <div class=\"mfoot\"><button class=\"wave1-btn ghost\" data-cancel>Cancelar</button><button class=\"wave1-btn\" data-save>Salvar</button></div>\n    "
      ],
      "[\"\\n      <div class=\\\"wave1-head\\\">\\n        <div><h2>Compare models</h2><div class=\\\"sub\\\">Send the same prompt to multiple models, compare responses side by side, and vote for your favorite. Hide model names for a blind comparison.</div></div>\\n      </div>\\n      <textarea class=\\\"wave1-textarea\\\" id=\\\"cmp-prompt\\\" rows=\\\"3\\\" placeholder=\\\"Prompt to compare…\\\"></textarea>\\n      <div class=\\\"wave1-field\\\" style=\\\"margin-top:10px\\\"><label>System prompt (optional)</label><textarea class=\\\"wave1-textarea\\\" id=\\\"cmp-system\\\" rows=\\\"2\\\"></textarea></div>\\n      <div class=\\\"wave1-label\\\" style=\\\"margin-top:6px\\\">Models (select at least two)</div>\\n      <div class=\\\"wave1-checkboxes\\\" id=\\\"cmp-models\\\"></div>\\n      <div class=\\\"wave1-row-controls\\\">\\n        <label class=\\\"wave1-chk\\\"><input type=\\\"checkbox\\\" id=\\\"cmp-blind\\\" checked> Blind comparison</label>\\n        <label class=\\\"wave1-label\\\">Temp <input class=\\\"wave1-input\\\" id=\\\"cmp-temp\\\" type=\\\"number\\\" step=\\\"0.05\\\" min=\\\"0\\\" max=\\\"2\\\" value=\\\"0.7\\\" style=\\\"width:70px\\\"></label>\\n        <label class=\\\"wave1-label\\\">Max tokens <input class=\\\"wave1-input\\\" id=\\\"cmp-max\\\" type=\\\"number\\\" min=\\\"1\\\" value=\\\"512\\\" style=\\\"width:90px\\\"></label>\\n        <button class=\\\"wave1-btn\\\" id=\\\"cmp-run\\\">Compare</button>\\n        <button class=\\\"wave1-btn ghost\\\" id=\\\"cmp-refresh-models\\\">↻ Refresh models</button>\\n      </div>\\n      <div id=\\\"cmp-result\\\"></div>\\n      <div class=\\\"wave1-head\\\" style=\\\"margin-top:24px;margin-bottom:8px\\\"><div><h2 style=\\\"font-size:15px\\\">History</h2></div></div>\\n      <div id=\\\"cmp-history\\\"></div>\"]": [
        "\n      <div class=\"wave1-head\">\n        <div><h2>Comparar modelos</h2><div class=\"sub\">Envie o mesmo prompt para vários modelos, compare lado a lado (cego) e vote no melhor.</div></div>\n      </div>\n      <textarea class=\"wave1-textarea\" id=\"cmp-prompt\" rows=\"3\" placeholder=\"Prompt para comparar…\"></textarea>\n      <div class=\"wave1-field\" style=\"margin-top:10px\"><label>System prompt (opcional)</label><textarea class=\"wave1-textarea\" id=\"cmp-system\" rows=\"2\"></textarea></div>\n      <div class=\"wave1-label\" style=\"margin-top:6px\">Modelos (escolha ao menos 2)</div>\n      <div class=\"wave1-checkboxes\" id=\"cmp-models\"></div>\n      <div class=\"wave1-row-controls\">\n        <label class=\"wave1-chk\"><input type=\"checkbox\" id=\"cmp-blind\" checked> Teste cego</label>\n        <label class=\"wave1-label\">Temp <input class=\"wave1-input\" id=\"cmp-temp\" type=\"number\" step=\"0.05\" min=\"0\" max=\"2\" value=\"0.7\" style=\"width:70px\"></label>\n        <label class=\"wave1-label\">Max tokens <input class=\"wave1-input\" id=\"cmp-max\" type=\"number\" min=\"1\" value=\"512\" style=\"width:90px\"></label>\n        <button class=\"wave1-btn\" id=\"cmp-run\">Comparar</button>\n        <button class=\"wave1-btn ghost\" id=\"cmp-refresh-models\">↻ Modelos</button>\n      </div>\n      <div id=\"cmp-result\"></div>\n      <div class=\"wave1-head\" style=\"margin-top:24px;margin-bottom:8px\"><div><h2 style=\"font-size:15px\">Histórico</h2></div></div>\n      <div id=\"cmp-history\"></div>"
      ],
      "[\"<span class=\\\"err\\\">Error: \",\"</span>\"]": [
        "<span class=\"err\">Erro: ",
        null
      ],
      "[\"<div class=\\\"wave1-grid\\\">\",\"</div>\\n      <div class=\\\"wave1-row-controls\\\">\\n        <button class=\\\"wave1-btn ghost sm\\\" id=\\\"cmp-reveal\\\">\",\"</button>\\n        <button class=\\\"wave1-btn ghost sm\\\" id=\\\"cmp-synth\\\">Synthesize (AI judge)</button>\\n        <span class=\\\"wave1-label\\\" style=\\\"margin-left:auto\\\">\",\"</span>\\n      </div>\\n      \",\"\"]": [
        null,
        null,
        "</button>\n        <button class=\"wave1-btn ghost sm\" id=\"cmp-synth\">Sintetizar (juiz IA)</button>\n        <span class=\"wave1-label\" style=\"margin-left:auto\">",
        null,
        null
      ],
      "[\"<div class=\\\"wave1-card\\\" style=\\\"margin-top:12px\\\"><div class=\\\"title\\\">Judge's synthesis</div><div class=\\\"preview\\\">\",\"</div></div>\"]": [
        "<div class=\"wave1-card\" style=\"margin-top:12px\"><div class=\"title\">Síntese do juiz</div><div class=\"preview\">",
        null
      ],
      "[\"<div class=\\\"wave1-card\\\"><div class=\\\"row\\\"><div style=\\\"flex:1\\\">\\n          <div class=\\\"title\\\">\",\"</div>\\n          <div class=\\\"wave1-badges\\\">\\n            <span class=\\\"wave1-badge\\\">\",\" models</span>\\n            \",\"\\n            \",\"\\n            <span class=\\\"wave1-badge\\\">\",\"</span>\\n          </div></div>\\n          <div class=\\\"wave1-actions\\\">\\n            <button class=\\\"wave1-btn ghost sm\\\" data-open=\\\"\",\"\\\">Open</button>\\n            <button class=\\\"wave1-btn danger sm\\\" data-del=\\\"\",\"\\\">Delete</button>\\n          </div></div></div>\"]": [
        null,
        null,
        " modelos</span>\n            ",
        null,
        null,
        null,
        "\">Abrir</button>\n            <button class=\"wave1-btn danger sm\" data-del=\"",
        "\">Excluir</button>\n          </div></div></div>"
      ],
      "[\"<span class=\\\"wave1-badge accent\\\">vote: \",\"</span>\"]": [
        "<span class=\"wave1-badge accent\">voto: ",
        null
      ],
      "[\"\\n      <div class=\\\"wave1-head\\\">\\n        <div><h2>Conversation history</h2><div class=\\\"sub\\\">Organize, search, fork, edit, and export your conversations.</div></div>\\n      </div>\\n      <div class=\\\"wave1-toolbar\\\">\\n        <input class=\\\"wave1-input grow\\\" id=\\\"hist-search\\\" placeholder=\\\"Search by name…\\\" value=\\\"\",\"\\\">\\n        <button class=\\\"wave1-btn ghost \",\"\\\" id=\\\"hist-archived\\\">\",\"</button>\\n        <button class=\\\"wave1-btn ghost\\\" id=\\\"hist-refresh\\\">Refresh</button>\\n      </div>\\n      <div class=\\\"wave1-split\\\">\\n        <div class=\\\"wave1-list-pane\\\" id=\\\"hist-list\\\"></div>\\n        <div class=\\\"wave1-detail-pane\\\" id=\\\"hist-detail\\\"><div class=\\\"wave1-empty\\\">Select a conversation to view its transcript.</div></div>\\n      </div>\"]": [
        "\n      <div class=\"wave1-head\">\n        <div><h2>Histórico de conversas</h2><div class=\"sub\">Encontre conversas, organize pastas e exporte mensagens.</div></div>\n      </div>\n      <div class=\"wave1-toolbar\">\n        <input class=\"wave1-input grow\" id=\"hist-search\" placeholder=\"Buscar por nome…\" value=\"",
        null,
        null,
        "</button>\n        <button class=\"wave1-btn ghost\" id=\"hist-refresh\">Atualizar</button>\n      </div>\n      <div class=\"wave1-split\">\n        <div class=\"wave1-list-pane\" id=\"hist-list\"></div>\n        <div class=\"wave1-detail-pane\" id=\"hist-detail\"><div class=\"wave1-empty\">Selecione uma conversa para ver as mensagens.</div></div>\n      </div>"
      ],
      "[\"<div class=\\\"wave1-card\\\" style=\\\"cursor:pointer\\\" data-open=\\\"\",\"\\\"><div class=\\\"row\\\"><div style=\\\"flex:1\\\">\\n        <div class=\\\"title\\\">\",\"\",\"</div>\\n        <div class=\\\"wave1-badges\\\">\\n          \",\"\\n          <span class=\\\"wave1-badge\\\">\",\" messages</span>\\n          \",\"\\n          \",\"\\n          <span class=\\\"wave1-badge\\\">\",\"</span>\\n        </div></div></div>\\n        <div class=\\\"wave1-actions\\\" style=\\\"margin-top:8px\\\">\\n          <button class=\\\"wave1-btn ghost sm\\\" data-pin=\\\"\",\"\\\">\",\"</button>\\n          <button class=\\\"wave1-btn ghost sm\\\" data-folder=\\\"\",\"\\\">Folder</button>\\n          <button class=\\\"wave1-btn ghost sm\\\" data-fork=\\\"\",\"\\\">Fork</button>\\n          <button class=\\\"wave1-btn ghost sm\\\" data-archive=\\\"\",\"\\\">\",\"</button>\\n          <button class=\\\"wave1-btn ghost sm\\\" data-export=\\\"\",\"\\\">Export ▾</button>\\n          <button class=\\\"wave1-btn danger sm\\\" data-del=\\\"\",\"\\\">Delete</button>\\n        </div></div>\"]": [
        null,
        null,
        null,
        null,
        null,
        " msgs</span>\n          ",
        null,
        null,
        null,
        null,
        null,
        "\">Pasta</button>\n          <button class=\"wave1-btn ghost sm\" data-fork=\"",
        null,
        null,
        null,
        "\">Exportar ▾</button>\n          <button class=\"wave1-btn danger sm\" data-del=\"",
        "\">Excluir</button>\n        </div></div>"
      ],
      "[\"<div class=\\\"wave1-msg\\\" data-eid=\\\"\",\"\\\">\\n          <div class=\\\"mrole\\\"><span>\",\"\",\"</span>\\n          <span class=\\\"wave1-actions\\\">\\n            <button class=\\\"wave1-btn ghost sm\\\" data-edit=\\\"\",\"\\\">Edit</button>\\n            <button class=\\\"wave1-btn ghost sm\\\" data-trunc=\\\"\",\"\\\">Delete following messages</button>\\n            <button class=\\\"wave1-btn danger sm\\\" data-delmsg=\\\"\",\"\\\">×</button>\\n          </span></div>\\n          <div class=\\\"mcontent\\\">\",\"</div></div>\"]": [
        null,
        null,
        null,
        null,
        "\">Editar</button>\n            <button class=\"wave1-btn ghost sm\" data-trunc=\"",
        "\">Excluir as próximas mensagens</button>\n            <button class=\"wave1-btn danger sm\" data-delmsg=\"",
        null,
        null
      ]
    }
  },
  "wave5": {
    "text": {
      "Deep research": "Pesquisa aprofundada",
      "No profiles available for this model.": "Nenhum perfil disponível para este modelo.",
      "Custom GPU": "GPU personalizada",
      "Parameters": "Parâmetros",
      "Quantization": "Quantização",
      "Example: How do local models handle long documents?": "Exemplo: Como os modelos locais processam documentos longos?",
      "Progress stream interrupted. Refresh the library to check for results.": "O acompanhamento foi interrompido. Atualize a biblioteca para conferir os resultados.",
      "Cancel": "Cancelar",
      " rounds": " rodadas",
      "Research report": "Relatório de pesquisa",
      "Simulated availability": "Disponível na simulação",
      "Available": "Disponível",
      "Snapshot": "Leitura",
      "cores": "núcleos",
      "Invalid ranking data": "Dados inválidos na classificação",
      "Vision": "Visão",
      "Excellent": "Excelente",
      "Good": "Boa",
      "Tight": "Limitada",
      "Poor": "Baixa",
      "Insufficient": "Insuficiente",
      "No models match these settings.": "Nenhum modelo corresponde a estes filtros.",
      "Serving profiles": "Perfis de execução",
      "GPU layers": "Camadas na GPU",
      "Est. memory": "Memória estimada",
      "Could not start download.": "Não foi possível iniciar o download.",
      "Filter by fit": "Filtrar por compatibilidade",
      "Estimates for the selected hardware and task. Open a model to inspect serving profiles.": "Estimativas para o hardware e a tarefa escolhidos. Selecione um modelo para ver os perfis de execução.",
      "Model estimates": "Estimativas por modelo",
      "Est. speed": "Velocidade estimada",
      "Fit": "Compatibilidade",
      "Score": "Nota",
      "Hardware & model fit": "Hardware e compatibilidade",
      "Sort models": "Ordenar modelos",
      "Task": "Tarefa",
      "Research model": "Modelo de pesquisa",
      "Search provider": "Provedor de busca",
      "Category": "Categoria",
      "Research rounds": "Rodadas de pesquisa",
      "<option value=\"auto\">Auto (detect)</option>": "<option value=\"auto\">Auto (detectar)</option>",
      " (not configured)": " (não configurado)",
      "Starting...": "Iniciando...",
      "Could not start research": "Erro ao iniciar pesquisa",
      "<svg viewBox=\"0 0 20 20\" width=\"16\" height=\"16\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\"><circle cx=\"10\" cy=\"10\" r=\"7\"/><path d=\"M10 6v8M6 10h8\"/></svg> Start research": "<svg viewBox=\"0 0 20 20\" width=\"16\" height=\"16\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\"><circle cx=\"10\" cy=\"10\" r=\"7\"/><path d=\"M10 6v8M6 10h8\"/></svg> Iniciar Pesquisa",
      "Waiting...": "Aguardando...",
      "Planning": "Planejando",
      "Searching": "Buscando",
      "Extracting": "Extraindo",
      "Synthesizing": "Sintetizando",
      "Deciding": "Decidindo",
      "Finalizing": "Finalizando",
      "Completed": "Concluída",
      "Canceled": "Cancelada",
      "Error": "Erro",
      "')\">Cancel</button>": "')\">Cancelar</button>",
      "<div class=\"wave1-empty\">No completed research yet</div>": "<div class=\"wave1-empty\">Nenhuma pesquisa concluída</div>",
      "en-US": "pt-BR",
      "<span style=\"color:var(--green,#3fb950);font-size:11px\">Completed</span>": "<span style=\"color:var(--green,#3fb950);font-size:11px\">Concluída</span>",
      "<span style=\"color:#ff7a8a;font-size:11px\">Error</span>": "<span style=\"color:#ff7a8a;font-size:11px\">Erro</span>",
      " sources": " fontes",
      "<div class=\"wave1-empty\" style=\"color:#ff7a8a\">Could not load the research library</div>": "<div class=\"wave1-empty\" style=\"color:#ff7a8a\">Erro ao carregar biblioteca</div>",
      "Delete this research session?": "Excluir esta pesquisa?",
      "Use detected hardware": "Hardware detectado / usar atual",
      "Mode: Simulated": "Modo: Simulado",
      "Mode: Detected": "Modo: Detectado",
      "Select unified memory for the ": "Selecione a memória unificada do ",
      "GPU count must be between 0 and 8.": "Quantidade de GPUs deve estar entre 0 e 8.",
      "Enter a VRAM amount greater than zero for each GPU.": "Informe VRAM por GPU maior que zero.",
      "Custom simulated RAM must be at least 4 GB.": "RAM simulada personalizada deve ser de pelo menos 4 GB.",
      "Simulated RAM must be at least 4 GB.": "RAM simulada deve ser de pelo menos 4 GB.",
      "The CPU-only backend requires zero GPUs.": "Backend CPU-only exige 0 GPUs.",
      "Select a backend to simulate a GPU.": "Selecione um backend para simular GPU.",
      "<div class=\"wave1-empty\">Scanning hardware...</div>": "<div class=\"wave1-empty\">Escaneando hardware...</div>",
      "<div class=\"wave1-empty\" style=\"color:#ff7a8a\">Could not scan hardware: ": "<div class=\"wave1-empty\" style=\"color:#ff7a8a\">Erro ao escanear: ",
      "No GPU detected (CPU only)": "Nenhuma GPU detectada (CPU-only)",
      "Integrated GPU · ": "GPU integrada · ",
      " GB available to the GPU": " GB para a GPU",
      "% of unified memory": "% da memória unificada",
      " cores</div></div>": " núcleos</div></div>",
      "Unified memory": "Memória unificada",
      " GB available": " GB disponível",
      " · shared by CPU and GPU": " · compartilhada entre CPU e GPU",
      "CPU-only mode": "Modo CPU-only",
      "GPU acceleration available": "Aceleração GPU disponível",
      "<tr><td colspan=\"8\" class=\"wave1-empty\">Ranking models...</td></tr>": "<tr><td colspan=\"8\" class=\"wave1-empty\">Ranqueando modelos...</td></tr>",
      "')\">Download</button></td>": "')\">Baixar</button></td>",
      "<tr><td colspan=\"8\" class=\"wave1-empty\" style=\"color:#ff7a8a\">Could not load model rankings</td></tr>": "<tr><td colspan=\"8\" class=\"wave1-empty\" style=\"color:#ff7a8a\">Erro ao carregar ranking</td></tr>",
      "<div class=\"wave1-empty\">Loading serving profiles...</div>": "<div class=\"wave1-empty\">Carregando perfis...</div>",
      "All": "Todas",
      "<div>Context: <strong>": "<div>Contexto: <strong>",
      "<div class=\"wave1-empty\" style=\"color:#ff7a8a\">Could not load serving profiles</div>": "<div class=\"wave1-empty\" style=\"color:#ff7a8a\">Erro ao carregar perfis</div>",
      "Could not apply the simulation": "Erro ao aplicar simulação",
      "Download ": "Baixar ",
      "Download started: ": "Download iniciado: "
    },
    "templates": {}
  }
};
