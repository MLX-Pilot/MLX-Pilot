# Local Runtime Doctor

[English](local-runtime-doctor.md) · Português (Brasil)

As rotas `GET /runtime/doctor` e `POST /runtime/doctor` executam um diagnóstico explícito. Elas podem chamar programas, acessar serviços e executar inferência. Para uma consulta passiva na abertura, use `GET /health` e `GET /runtime/startup`. Os motores começam em `idle`. Veja como preparar e cancelar cada [provedor sob demanda](../README_DEV.pt-BR.md#provedores-sob-demanda).

## Objetivo

O endpoint detecta e consolida:

- sistema operacional, arquitetura e GPU
- saúde e versão de `ollama`, `mlx`, `llama.cpp` e Python
- modelos locais disponíveis
- backend ativo recomendado
- fallback chain
- teste de inferência quando o motor recomendado é Ollama e há um modelo elegível. Confira `validation.attempted` e `validation.success`. Para o llama.cpp, envie uma solicitação de chat com um GGUF separadamente.

Além da resposta JSON, um snapshot do relatório é salvo em:

- `%TEMP%/mlx-pilot-runtime-doctor-report.json` no Windows
- `${TMPDIR:-/tmp}/mlx-pilot-runtime-doctor-report.json` em macOS/Linux

## Recomendação do diagnóstico

O diagnóstico sugere um motor conforme os modelos e provedores disponíveis. Um provedor escolhido explicitamente para o chat permanece selecionado mesmo se o pedido falhar. As listas abaixo indicam as preferências usuais do diagnóstico.

### macOS Apple Silicon

Prioridade:

1. `mlx`
2. `llama.cpp`
3. `ollama`
4. `cpu`

### Windows e Linux não-Apple

Prioridade:

1. `llama.cpp`
2. `ollama`
3. `cpu`

`MLX` não deve ser escolhido implicitamente em Windows.

## Request opcional

`POST /runtime/doctor` aceita:

```json
{
  "apply_fixes": true,
  "allow_updates": false,
  "run_validation": true,
  "validation_model": "qwen3.5:9b"
}
```

O padrão de `run_validation` é `true`. Use `false` para pular o teste de inferência. As demais verificações continuam ativas.

## Ações do diagnóstico

Com `apply_fixes: true`, o diagnóstico pode tentar iniciar um Ollama instalado se o servidor configurado estiver indisponível e o perfil permitir a inicialização. A aprovação de uma instalação usa as rotas de preparo do provedor. O diagnóstico também informa problemas com o alias do Python no Windows e verifica o executável do llama.cpp.

## Compatibilidade ao usar Ollama

O Ollama é opcional. O instalador gerenciado usa **0.30.7**. O provedor aceita servidores estáveis no
intervalo **>= 0.30.0 e < 0.31.0**. A versão mais recente publicada não é
necessariamente compatível. A política fica em
`crates/providers/ollama/src/runtime.rs`: ao atualizar a versão aprovada,
revise também os limites de compatibilidade e os testes do provedor.

O provedor consulta `GET /api/version` no acesso ao serviço, inclusive na geração de respostas e no streaming. Na abertura, a lista de modelos do desktop usa o cache do Ollama sem conectar ao servidor. Versões incompatíveis, pré-lançamentos
e respostas de versão inválidas são recusados antes da operação. Servidores
configurados manualmente devem ser atualizados pelo responsável pelo endpoint.

Use **Modelos → Motores → Conectar Ollama** ou envie `{"provider":"ollama"}` a `POST /runtime/startup/retry`. Se o provedor gerenciado entrar em `install_required`, confira os detalhes do pacote antes de confirmar **Instalar Ollama**. Pela API, envie `{"provider":"ollama","install":true}` à mesma rota somente após aprovação. O padrão `APP_OLLAMA_AUTO_INSTALL=true` permite essa operação. Com `APP_OLLAMA_AUTO_START=false`, o provedor usa o servidor configurado como externo.

Os formatos do pacote são TGZ no macOS,
TAR.ZST no Linux e ZIP no Windows, com binários para ARM64 e x86-64.
Bibliotecas e permissões de execução são preservadas. O pacote extraído só
é ativado depois de confirmar a versão exata 0.30.7; uma instalação
interrompida preserva o manifesto ativo anterior.

O runtime fica em `APP_OLLAMA_RUNTIME_ROOT` ou na pasta padrão de dados do
MLX-Pilot (`~/.local/share/mlx-pilot/runtime/ollama` no macOS/Linux).
`OLLAMA_MODELS` continua controlando a pasta dos modelos. A instalação
gerenciada não altera automaticamente o executável global no PATH nem
encerra servidores externos para liberar portas.

O endpoint `/runtime/startup` informa a versão detectada, a prontidão do
provedor e o motivo de uma falha. O arquivo `runtime-state.json`, dentro da
pasta do runtime, registra também `required_version` e `installed_version`.
Desativar a instalação automática não desativa a exigência de compatibilidade.

## Comandos manuais úteis

### Ollama

Se o cliente de linha de comando estiver instalado, ajuste `OLLAMA_HOST` no terminal atual conforme o perfil. Este exemplo usa o endereço gerenciado.

```powershell
$env:OLLAMA_HOST = "http://127.0.0.1:11438"
ollama --version
ollama list
ollama run qwen3.5:9b "Reply with exactly OK."
```

### llama.cpp no Windows

O desktop pode usar seu `llama-server` privado. Para compilar o aplicativo, veja o [motor do Windows](../README_DEV.pt-BR.md#motor-do-windows). Os pacotes de CPU e Vulkan usam DLLs diferentes. Confira o dispositivo e as camadas efetivamente alocadas na GPU nos logs do servidor.

### Python alias do Windows

Use `py` em vez de `python` enquanto o alias da Microsoft Store estiver interceptando o comando.

### MLX dylib issue no macOS

Se o doctor reportar sinais de `dyld` ou `dlopen`, valide o Python ativo e reinstale:

```bash
python3 -m pip install --upgrade --force-reinstall mlx mlx-lm
```
