<p align="center">
  <img src="apps/desktop-ui/ui/assets/mlxpilot-banner.svg" alt="MLX Pilot — Orbital Command" width="720" />
</p>

# MLX Pilot (Arquitetura Multi-Provider)

[English](README_DEV.md) · Português (Brasil)

[Documentação do aplicativo](README.pt-BR.md) · [Idioma da interface](README.pt-BR.md#idioma-da-interface)

Projeto em Rust para execucao local de LLMs com roteamento multi-provider:
- MLX (Apple Silicon)
- llama.cpp embutido (cross-platform via `llama-server` gerenciado pelo daemon)
- Ollama (opcional)

Tambem oferece descoberta/download de modelos e interface desktop (Tauri).

Consulte a [identidade visual Orbital Command](docs/brand-identity.pt-BR.md) para usar
as fontes locais e regenerar os SVGs, PNGs e ícones nativos.

---

O [guia de benchmarks de inferência](docs/benchmark-inferencia.pt-BR.md) traz os testes offline e os comandos para comparar dois motores na mesma RTX 5070 ou no mesmo Mac mini M4. Para CUDA direto, consulte a [carga sintética e os comandos de validação com o Codex](docs/integration/rtx5070-synthetic.pt-BR.md).

## Conceitos principais

### O que e um daemon?

Um daemon e um programa que roda em segundo plano (sem janela), esperando requisicoes.
Neste projeto, o daemon e um servidor HTTP local (por padrao `127.0.0.1:11435`) que expoe endpoints como `/health`, `/models`, `/chat` e `/catalog/...`.

### Camadas do projeto

1. Backend (Rust)
- Servidor HTTP com endpoints de saude, modelos, chat e catalogo.
- Roteamento dinamico para providers de inferencia.

2. Catalogo remoto
- Integracao com Hugging Face para busca, detalhes e downloads.

3. Interface desktop (Tauri)
- App nativo com abas de Chat e Modelos.

### Workspace Cargo

O repositorio e um workspace Rust com multiplas crates (core, providers e daemon), alem do app desktop.

---

## O que esta fase entrega

- Daemon HTTP em Rust com endpoints:
- `GET /health`
- `GET /models`
- `POST /chat`
- `POST /chat/stream`
- `GET /catalog/sources`
- `GET /catalog/models`
- `POST /catalog/downloads`
- `GET /catalog/downloads`
- `GET /catalog/downloads/{job_id}`
- Provedor MLX para modelos locais via CLI (`mlx_lm.generate` por padrão).
- Provider llama.cpp embutido com `llama-server` gerenciado pelo daemon.
- Provedor opcional do Ollama, ativado sob demanda.
- UI desktop (Tauri + frontend estatico).

### Provedores sob demanda

`GET /health`, `GET /runtime/startup`, `GET /models`, `GET /models/all` e `GET /agent/providers` consultam o estado sem conectar ao Ollama. O daemon pode informar `daemon_ready: true` com `provider_ready: false`. Na abertura, `app_ready` permite usar a interface com os motores em `idle`. A lista reúne arquivos locais e entradas do cache do Ollama. Um modelo listado ainda pode precisar de carga e aquecimento.

As duas rotas POST exigem um corpo JSON com um único alvo em `provider` (`llamacpp`, `mlx` ou `ollama`). Ambas retornam o estado atual. Consulte a entrada correspondente em `providers` até terminar o preparo. Use a porta real do daemon.

| Operação | Rota | Exemplo de corpo |
|---|---|---|
| Preparar o executável do llama.cpp antes do primeiro pedido | `POST /runtime/startup/retry` | `{"provider":"llamacpp"}` |
| Conectar ao Ollama configurado | `POST /runtime/startup/retry` | `{"provider":"ollama"}` |
| Autorizar uma instalação gerenciada | `POST /runtime/startup/retry` | `{"provider":"ollama","install":true}` |
| Cancelar o preparo desse provedor | `POST /runtime/startup/cancel` | `{"provider":"ollama"}` |

O Ollama é opcional. Se o provedor informar `install_required`, apresente `install_version`, `install_size_bytes` (quando disponível) e `install_path` para aprovação antes de enviar `install:true`. Um servidor externo indisponível permanece selecionado. Pedidos explícitos ao Ollama não mudam de motor em caso de falha.

Use `reasoning_levels` e `reasoning_default` de `GET /models` ou `GET /models/all` para montar o seletor de cada modelo local. Envie o valor escolhido em `options.reasoning_effort` em `/chat` e `/chat/stream`. Omita esse campo para usar o padrão do motor. O campo legado `options.thinking` aceita um booleano e deve ser usado sozinho. O daemon rejeita níveis incompatíveis antes de iniciar a inferência. Veja os [perfis por modelo e motor](crates/daemon/src/reasoning.rs).

Para usar um GGUF local, copie o `id` exato de `GET /models`. No modo automático, os IDs do llama.cpp começam com `llama::`. O primeiro pedido prepara o motor e carrega o modelo. Use `POST /chat` para uma resposta JSON ou envie o mesmo corpo a `POST /chat/stream` para receber NDJSON incremental.

```bash
curl -N http://127.0.0.1:11435/chat/stream \
  -H 'Content-Type: application/json' \
  -d '{"model_id":"llama::exemplo.gguf","messages":[{"role":"user","content":"Diga oi."}]}'
```

O daemon converte o SSE do llama.cpp em eventos separados por linhas. Trate `thinking_delta` e `answer_delta` separadamente. Verifique o status HTTP antes da leitura e exija um evento `done` de sucesso. Considere `error` ou o fim prematuro do fluxo uma interrupção. Fechar o fluxo cancela o pedido individual. O desktop oferece **Interromper geração** e **Ctrl+.**, salva o texto parcial uma única vez com `metadata_json.chat_interrupted=true` e não reenvia a pergunta automaticamente. Sem texto, nenhuma resposta é gravada.

---

## Estrutura do repositorio

```text
mlx-ollama-pilot/
|-- Cargo.toml
|-- crates/
|   |-- core/
|   |-- providers/
|   |   |-- mlx/
|   |   |-- llamacpp/
|   |   '-- ollama/
|   '-- daemon/
|-- apps/
|   '-- desktop-ui/
|       |-- ui/
|       '-- src-tauri/
'-- scripts/
```

| Pasta | Papel |
|---|---|
| `crates/core` | Contratos de dominio (tipos, erros, trait `ModelProvider`). |
| `crates/providers/mlx` | Provider MLX. |
| `crates/providers/llamacpp` | Provider llama.cpp embutido. |
| `crates/providers/ollama` | Provider Ollama. |
| `crates/daemon` | Servidor HTTP principal. |
| `apps/desktop-ui` | App desktop Tauri e frontend. |
| `scripts` | Scripts de conveniencia (`run-desktop.sh`, `stop-daemon.sh`) para macOS/Linux. |

---

## Requisitos

### Requisitos gerais

- Rust 1.100.1 via `rustup` (versão usada na compilação da 0.1.5)
- Python com `mlx-lm` no ambiente usado pelo daemon (quando for usar MLX)
- Modelos locais

### Windows

Instale Rust e Build Tools:

```powershell
winget install -e --id Rustlang.Rustup
winget install -e --id Microsoft.VisualStudio.2022.BuildTools
```

No instalador do Visual Studio Build Tools, selecione:
- `Desktop development with C++`
- `MSVC v143`
- `Windows 10/11 SDK`

Validacao:

```powershell
rustup --version
cargo --version
```

Se `cargo` nao estiver no PATH:

```powershell
$env:Path += ";$env:USERPROFILE\.cargo\bin"
cargo --version
```

Instale a CLI do Tauri:

```powershell
cargo install tauri-cli --locked
```

### macOS/Linux

- Rust 1.100.1 via `rustup` (versão usada na compilação da 0.1.5)
- Ferramentas de build nativas do sistema

---

## Como rodar (desenvolvimento)

### Opcao A: somente daemon (API)

```bash
cargo run -p mlx-ollama-daemon
```

### Desktop com daemon integrado

Na raiz do repositório, execute o Tauri em um único terminal.

```sh
cd apps/desktop-ui/src-tauri
cargo tauri dev
```

O próprio desktop inicia o daemon, normalmente na porta 11435. Para usar um daemon separado, defina `MLX_PILOT_DISABLE_EMBEDDED_DAEMON=1` antes de abrir o Tauri. Para testar a inicialização sob demanda, use o comando acima. O script legado `scripts/run-desktop.sh` pode instalar dependências e reiniciar o daemon.

---

## Build de release

### Daemon

```bash
cargo build -p mlx-ollama-daemon --release
```

### Motor do Windows

O fluxo de release para Windows empacota o llama.cpp **b9601 para CPU**. Para gerar um instalador Vulkan local, execute o comando abaixo no PowerShell, na raiz do repositório, antes do build do Tauri.

```powershell
.\scripts\fetch-llama-engine.ps1 -Variant vulkan
```

Use `.\scripts\fetch-llama-engine.ps1 -Variant vulkan -Force` apenas para substituir deliberadamente uma variante diferente ou incompleta em `apps/desktop-ui/src-tauri/binaries/llamacpp`. Para reproduzir o pacote da CI, escolha `-Variant cpu`. O script verifica o SHA-256 do arquivo de distribuição e da licença e confere a presença das DLLs necessárias. Recompile o instalador depois de trocar a variante. Para confirmar o uso da GPU, execute uma inferência e verifique o dispositivo e as camadas alocadas nos logs do servidor. O pacote de CPU não comprova desempenho da GPU.

### Desktop (Tauri)

```bash
cd apps/desktop-ui/src-tauri
cargo tauri build
```

Artefatos esperados:
- Daemon (Windows): `target\release\mlx-ollama-daemon.exe`
- Daemon (Unix): `target/release/mlx-ollama-daemon`
- Bundle desktop: `apps/desktop-ui/src-tauri/target/release/bundle/...` (ex.: `.msi`, `.exe`, `.dmg`, `.deb`, `.AppImage`)

---

## Distribuição e validação

A [versão mais recente](https://github.com/MLX-Pilot/MLX-Pilot/releases/latest) inclui instaladores e pacotes portáteis para Windows x64, macOS Apple Silicon e Debian/Ubuntu amd64 e arm64, além das somas SHA-256. Os relatórios e as gravações ficam nos artefatos da [execução de publicação](https://github.com/MLX-Pilot/MLX-Pilot/actions/workflows/runtime-release.yml).

Para reproduzir o processo de validação, consulte a [guia do release gate](scripts/release-gate/README.pt-BR.md) e o [relatório do release gate](docs/release-gate-report.md).

---

## Configuracao via variaveis de ambiente (daemon)

| Variavel | Padrao | Descricao |
|---|---|---|
| `APP_BIND_ADDR` | `127.0.0.1:11435` | Endereco e porta do daemon |
| `APP_LOCAL_PROVIDER` | `auto` | `auto`, `mlx`, `llamacpp` ou `ollama` |
| `APP_MODELS_DIR` | `~/mlx-pilot-models` | Diretório local dos modelos |
| `APP_MLX_COMMAND` | `mlx_lm.generate` | Comando do MLX, priorizando o ambiente `~/mlx-env` |
| `APP_MLX_PREFIX_ARGS` | vazio | Argumentos antes do modelo e do prompt |
| `APP_MLX_SUFFIX_ARGS` | vazio | Args apos o prompt |
| `APP_MLX_TIMEOUT_SECS` | `900` | Timeout da inferencia |
| `APP_LLAMACPP_SERVER_BINARY` | `llama-server` | Binario do llama.cpp |
| `APP_LLAMACPP_BASE_URL` | `http://127.0.0.1:11439` | URL do servidor llama.cpp |
| `APP_LLAMACPP_AUTO_START` | `true` | Permite iniciar `llama-server` ao solicitar inferência |
| `APP_LLAMACPP_AUTO_INSTALL` | `true` | Permite obter o motor sob demanda. O desktop desativa essa opção por padrão ao encontrar o binário privado |
| `APP_LLAMACPP_CONTEXT_SIZE` | `16384` | Context window |
| `APP_LLAMACPP_GPU_LAYERS` | `999` | Camadas na GPU |
| `APP_LLAMACPP_EXTRA_ARGS` | vazio | No Windows com uma única GPU NVIDIA via Vulkan, o motor gerenciado usa lotes de 64 e desativa CoopMat2 para agilizar o cancelamento. Isso pode reduzir a velocidade de leitura de prompts. Definir lote ou dispositivo manualmente desativa esse ajuste. Exemplo de lote padrão do b9601 com `-b 2048 -ub 512` |
| `APP_OLLAMA_BASE_URL` | `http://127.0.0.1:11438` | Endpoint gerenciado. Perfis existentes preservam o endereço configurado |
| `APP_OLLAMA_AUTO_START` | `true` | Permite iniciar o Ollama gerenciado sob demanda. Use `false` para um servidor externo |
| `APP_OLLAMA_AUTO_INSTALL` | `true` | Permite oferecer instalação gerenciada mediante confirmação |
| `APP_REMOTE_DOWNLOADS_DIR` | `APP_MODELS_DIR` | Destino dos downloads do catálogo |
| `APP_HF_API_BASE` | `https://huggingface.co` | Base da API Hugging Face |
| `APP_HF_PYTHON` | venv ou `python3` | Python para ferramentas HF |
| `APP_HF_TOKEN` | vazio | Token HF (modelos privados/gated) |
| `APP_CATALOG_SEARCH_LIMIT` | `18` | Limite da busca |
| `APP_CATALOG_DOWNLOAD_TIMEOUT_SECS` | `21600` | Timeout de download |

---

## Testar API rapidamente

Com o daemon rodando:

```bash
curl http://127.0.0.1:11435/health
curl http://127.0.0.1:11435/models
```

Exemplo de chat:

```bash
curl -X POST http://127.0.0.1:11435/chat \
  -H 'Content-Type: application/json' \
  -d '{
    "model_id": "Qwen3-Coder-30B-A3B-Instruct-MLX-4bit",
    "messages": [{"role":"user", "content":"Explique recursao em uma frase."}],
    "options": {"temperature":0.2, "max_tokens":128}
  }'
```

---

## Validar a apresentação offline

O job independente **Offline Presentation** de `.github/workflows/rust.yml`
roda em pushes e pull requests para `main`, usando Node.js 22. Para repetir
localmente, execute na raiz do repositório:

```bash
node docs/apresentacao-plugins/verify.mjs
node --test scripts/tests/presentation-verifier.test.mjs
```

Não é necessário instalar pacotes npm, fazer build ou iniciar o MLX-Pilot.
O verificador confere recursos locais, referências executáveis offline e VTT,
retornando código diferente de zero quando encontra falhas. Os testes usam cópias
temporárias, sem alterar as mídias originais, para verificar o pacote válido,
MP4 ausente, script remoto e tempo inválido de legenda. A revisão visual e a
reprodução no navegador continuam necessárias; veja o
[guia da apresentação](docs/apresentacao-plugins/README.md).

---

## Resumo rapido

Para a auditoria de autorização, rede, documentos, WASM e ponte de plugins,
consulte o [guia do release gate](scripts/release-gate/README.pt-BR.md). O comando
`node scripts/release-gate/plugin-security-smoke.mjs` usa um daemon isolado;
aprovar esse bloco não equivale a aprovar o release completo.

- Backend: `crates/daemon`
- Providers: `crates/providers/*`
- UI desktop: `apps/desktop-ui`
- Execucao dev no Windows: dois terminais (`cargo run` + `cargo tauri dev`)
- Distribuicao final: `cargo tauri build` + publicacao dos instaladores
