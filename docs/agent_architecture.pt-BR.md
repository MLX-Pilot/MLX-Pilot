# Arquitetura do agente do MLX-Pilot

[English](agent_architecture.md) · Português (Brasil)

## 1. Objetivo

O agente do MLX-Pilot roda no daemon em Rust. Ele usa o provedor de inferência selecionado para raciocinar e aplica as políticas locais às chamadas de ferramentas.

## 2. Crates e responsabilidades

| Componente | Papel |
|---|---|
| `crates/agent-core` | Loop do agente, prompt builder, policy/approval/audit, orquestracao de tools e provider. |
| `crates/agent-tools` | Ferramentas builtin (`read_file`, `write_file`, `edit_file`, `list_dir`, `exec`) + sandbox. |
| `crates/agent-skills` | Parse e load de skills no formato `SKILL.md`, capacidades e hash de integridade. |
| `crates/providers/*` | Implementacoes de provider (MLX, llama.cpp, Ollama, HTTP LLM). |
| `crates/daemon` | API HTTP, configuracao persistente, roteamento de providers e integracao com UI. |
| `apps/desktop-ui` | Interface do usuario para chat e configuracao do agente. |

## 3. Fluxo de execucao

1. A interface envia a mensagem e a configuração para `POST /agent/stream` para receber eventos em NDJSON ou para `POST /agent/run` para receber uma única resposta.
2. Daemon resolve provider/modelo e constroi `PolicyConfig`.
3. Agent runtime carrega skills do workspace e aplica checks de integridade/pin.
4. `AgentLoop` monta prompt otimizado (identidade, regras, skills compactadas, tools ativas, janela de conversa).
5. Provider retorna resposta:
- resposta final direta, ou
- `tool_calls` estruturados.
6. Cada tool_call passa por:
- policy enforcement
- approval flow (quando aplicavel)
- execucao via `ToolRegistry`
- auditoria JSONL
7. Resultado da tool retorna para o loop ate resposta final ou limite de iteracoes.

### Leitura de arquivos com Strata e reasoning Off

Nos pedidos diretos reconhecidos em português ou inglês, o Agent compara cada lote de chamadas a `read_file` com os caminhos solicitados. Ele só libera a resposta depois de ler com sucesso todos os arquivos distintos. Continuam valendo a política de aprovação, os limites do workspace e o máximo de iterações. Use aspas em caminhos com espaços. Se houver dúvida, responda com o caminho exato ou repita a instrução listando os caminhos.

Quando o usuário pede a leitura dos arquivos nomeados numa imagem, o Windows reconhece o texto localmente nas imagens do turno. Cada linha deve conter um nome simples na raiz do workspace com extensão `.txt`, `.md`, `.csv` ou `.log`. Para distinguir `l` de `1`, ele confere o formato dos caracteres separados na imagem. Se a forma for inconclusiva, os dois nomes existirem, faltar correspondência exata ou o OCR estiver indisponível, pede os caminhos digitados. Pedidos de transcrição podem usar o OCR sem consultar arquivos. Quando o pedido combina uma leitura de arquivo e dígitos na imagem, o modelo recebe uma orientação para manter os dígitos juntos, respeitando o formato pedido pelo usuário. Uma consulta visual separada, sem ferramentas, pode fornecer os dígitos e a cor para montar um nome no formato especificado, como `dígitos_cor.txt`. O reconhecimento visual pode confundir caracteres. Para dados sensíveis, digite os caminhos diretamente.

## 4. Camada de Prompt Engineering

O prompt e dividido em blocos pequenos para modelos locais e remotos:
- identity fixa e curta
- runtime rules curtas
- skill summaries (1 linha por skill)
- tool schema minimo
- historico com sliding window/truncation inteligente

Profiles por modelo controlam:
- max prompt tokens
- max history messages
- max tools no prompt
- temperatura default

## 5. Skill System e Capabilities

Salve a skill em `skills/<nome>/SKILL.md` ou `.mlx-pilot/skills/<nome>/SKILL.md` no workspace. Use `metadata.mlx_pilot` no cabeçalho para os metadados específicos do agente.

Cada skill pode declarar capacidades explicitas:
- `fs_read`
- `fs_write`
- `network`
- `exec`
- `secrets_access`

No load, o `SKILL.md` recebe hash SHA256.

Integridade:
- pin opcional por skill (`skill_sha256_pins`)
- estado conhecido salvo localmente para detectar alteracoes
- mudanca sem pin gera aviso
- mismatch com pin gera bloqueio

## 6. Seguranca

### 6.1 PolicyEngine

Aplicado antes de qualquer execucao de tool:
- allow/deny por glob de nome de tool
- deny de comandos sensiveis
- bloqueio de paths sensiveis
- egress allowlist por dominio
- bloqueio de IP direto
- owner-only mode
- airgapped mode

### 6.2 CapabilityAuthority

Quando `agent.security.require_capabilities = true`, o runtime passa a exigir um manifest explicito
para tools sensiveis, inspirado no modelo de capabilities do Tauri v2.

Capacidades suportadas neste ciclo:
- `fs:read`
- `fs:write`
- `process:spawn`

Escopos suportados:
- `scopes.fs.allow/deny`
- `scopes.process.allow/deny`

Comportamento:
- o daemon pode carregar manifests por `agent.security.capability_manifest_paths`
- se nenhum path for configurado, o backend deriva um manifest default do workspace e dos tools habilitados
- a checagem acontece dentro de `ToolRegistry::dispatch`, antes da tool ser executada
- o binding atual cobre o contexto `agent`; automations/plugins podem reutilizar a mesma autoridade no futuro

### 6.3 ApprovalService

Modos:
- `auto`: aprova automaticamente
- `ask`: exige aprovacao do usuario
- `deny`: nega por padrao

### 6.4 AuditLog

Registro JSONL estruturado por evento:
- tool name
- params hash/sumario
- duracao
- decisao/politica
- erro resumido

### 6.5 Secrets Vault

API keys sao armazenadas localmente de forma criptografada:
- chave local dedicada
- payload cifrado
- configuracao persiste apenas referencia (`api_key_ref`) quando vault ativo
- logs nao devem expor segredo em claro

### 6.6 Execution Queue e Rollback Local

O runtime agora assume que execucao de tool mutavel precisa de controle operacional:
- `exec` roda como invocacao direta de processo, sem pipes, redirects ou encadeamento de shell
- chamadas de `exec` entram em fila local com prioridade (`low` / `normal` / `high`)
- a fila respeita limites por dominio (`inference`, `tools`, `memory`, `system`) e um limite total
- `write_file` e `edit_file` gravam checkpoints locais em `.mlx-pilot/checkpoints/`
- checkpoints podem ser listados e restaurados com `checkpoints_list` e `checkpoint_restore`
- metadados de checkpoint incluem `session_id`, caminho relativo, hash do estado novo e, quando houver, `git HEAD`

## 7. Multi-provider

Providers suportados:
- locais: MLX, llama.cpp, Strata, Ollama
- remotos: OpenAI-compatible (OpenRouter/Groq/custom), Anthropic, DeepSeek

Recursos:
- `base_url` customizado
- headers customizados
- fallback opcional provider primario -> fallback

Tambem existe uma camada TypeScript standalone em `providers/unified_adapter/` para normalizar
requests/responses de chat, tool-calling e roteamento entre:
- Anthropic Messages
- OpenAI Chat Completions
- Ollama
- MLX
- llama.cpp

Ela ainda nao e o caminho padrao do daemon, mas ja possui adapters, testes e exemplo E2E para futura
integracao com frontends ou bridges JS locais.

## 8. Integracao UI

A aba Agent concentra:
- selecao de provider/modelo
- credenciais e endpoint
- execution mode
- toggle de skills/tools
- controles de seguranca
- chat do agente

Configuracao e persistida localmente e aplicada no backend a cada run.

## 9. Observabilidade e Operacao

- endpoint de audit (`GET /agent/audit`)
- metadados de skills (`GET /agent/skills`)
- politica efetiva por tool (`GET /agent/tools`)
- configuracao do agente (`GET/POST /agent/config`)

## 10. Session Management

Para manter um historico rico e local da atividade do agente:
- **SessionStore**: persiste sessoes e eventos estruturados em SQLite local (`settings/agent/state.sqlite`), com import de legado JSONL quando necessario.
- Gerenciamento via UI: endpoints `GET/POST/PATCH/DELETE /agent/sessions` gerenciam as sessoes ativas.
- As mensagens, tool calls, tool results e snapshots relevantes originados de chamadas `/agent/run` podem ser anexados a sessao fornecida (`session_id`).
- Opcao nativa de exportacao via `GET /agent/sessions/:id/export` para revisar as traces completas em JSON normalizado.

## 11. Modos do agente

Defina `agent.runtime_variant` na configuração ou envie `runtime_variant` em uma requisição.

- `classic` executa o ciclo reativo do `AgentLoop`.
- `internal` carrega a memória local antes de cada turno. O agente pode consultar registros com `memory_search` e `memory_get`, salvar um registro com `memory_write` ou buscar sessões anteriores com `session_search`. Ao usar `delegate_session`, aguarda o resultado da sessão filha.
- [`ooda`](ooda-runtime.md) planeja e acompanha as etapas de tarefas longas.

Com o provedor e o modelo já configurados, envie este JSON para `POST /agent/run` ou `POST /agent/stream`.

```json
{
  "message": "Use session_search para resumir nossa última sessão.",
  "runtime_variant": "internal",
  "session_search_enabled": true,
  "persist_tool_events": true,
  "memory_profile": "balanced",
  "memory_snapshot_mode": "session",
  "toolset_id": "safe_readonly"
}
```

Na configuração de `agent`, `memory_profile` controla a quantidade de registros recuperados (`minimal`, `balanced`, `full`). Use `session` em `memory_snapshot_mode` para salvar o contexto por sessão ou `off` para desativar essa gravação. `session_search_enabled` controla a busca de contexto em sessões anteriores. `persist_tool_events` salva os eventos estruturados `tool_call` e `tool_result`.

- `GET /agent/toolsets` lista os conjuntos `general`, `messaging`, `full` e `safe_readonly`. Cada requisição pode usar `toolset_id` para substituir `agent.default_toolset_id`. As políticas e aprovações continuam valendo.
- `GET /agent/provider-profiles` lista os perfis de `agent.provider_profiles`. Envie `provider_profile_id` para substituir `agent.provider_profile_id` em uma requisição.
- Com o gateway local (`agent.gateway_mode`), `gateway_context` pode incluir `source_channel`, `thread_id`, `sender_id` e `correlation_id`.

## 12. Limites atuais (preview)

- coverage de ferramentas e policy deve continuar evoluindo para cenario production-grade.
- ainda nao existe um registry unificado de modelos locais com metadata rica de GGUF/MLX/Ollama.
- a fila de execucao hoje cobre de forma concreta o dominio `system`; os outros dominios estao preparados no scheduler, mas ainda nao foram conectados a todos os fluxos do runtime.
