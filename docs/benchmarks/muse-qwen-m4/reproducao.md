# Como reproduzir os ensaios de texto

A partir da raiz da branch, reserve uma pasta vazia fora do repositório para resultados e pesos. Não aponte o servidor para o catálogo padrão. Execute só um motor por vez. O cliente não fecha servidores do usuário. Encerre a instância privada que você abriu ao concluir cada rodada.

## Corpus e critérios

O corpus é [cases_historical](../../../crates/engine-builder/src/bench.rs), usado na [calibração Windows](../../strata-calibracao-qwen4.md). O plano e o corretor Rust independem do desktop. O benchmark mantém uma mensagem de usuário, temperatura zero, uma sequência e orçamento de 4.096 tokens. Aplique o template do modelo. O modo direto de Muse é explicado abaixo. O horário das linhas usa UTC.

| Seleção | Pedidos na ordem do plano |
|---|---|
| `historical` | Aquecimento, 3 repetições, 5 curtas intercaladas com 3 longas, 8 questões objetivas e 3 listas de 60 produtos |
| `probe` | Os 20 primeiros, até a última questão objetiva |
| `screen` | Aquecimento, primeira repetição, primeira curta, primeira longa e todas as questões objetivas |
| `lists` | Aquecimento e as três listas |

Os tetos são 64 para aquecimento e repetições, 128 para manutenção de frota, 32 para questões e 3.072 para listas. Os pedidos de 400 palavras com teto de 128 medem velocidade. O resumo exige o teto no aquecimento, repetições e entradas curtas e longas. Uma saída curta incompleta ou com texto extra pode reprovar no gabarito. Uma lista válida exige 60 objetos, quatro campos por item, IDs e nomes únicos e tipos e valores válidos. Este é o corretor histórico Rust. O JavaScript anterior trata de forma diferente chaves repetidas, normalização de nomes e limites de inteiros. Para comparar acertos, use o mesmo corretor nas duas máquinas. O resumo só conta acertos com término natural. As respostas são corrigidas em memória. O JSONL contém hashes, tempos, contadores e decisões. Não há execução de código gerado.

`prompt_sha256` cobre o texto UTF-8 puro. Para comparar com o formato `inference-v1`, use **messages_sha256** que cobre o array JSON compacto em UTF-8, na ordem de chaves `role`, `content`. Os IDs Rust começam em zero. As listas `json-0`, `loja-0` e `tools-0` correspondem a `json-1`, `json-2` e `json-3` na suíte histórica em JavaScript. O texto do template e os tokens adicionados por cada motor ficam fora desses hashes. A igualdade dos hashes de resposta inclui espaços e pontuação, sendo mais estrita que a correção.

```sh
out=$(mktemp -d)
cargo build --locked -p mlx-engine-builder --examples
bin=target/debug/examples
"$bin/portable_cases" plan > "$out/plan.json"
```

No Windows, use o mesmo checkout e os executáveis com extensão `.exe`. Exporte o plano em UTF-8, por exemplo com o redirecionamento de executáveis no PowerShell 7.4 ou posterior. Para um servidor local com API compatível, o exemplo Rust lê SSE de `127.0.0.1`, sem proxy ou redirecionamento. O PID é o do servidor, para amostrar sua memória. O operador deve verificar qual processo escuta na porta, qual modelo foi carregado e se houve fallback. Use um nome novo por execução. O segundo argumento aponta para um arquivo que ainda não existe.

```sh
"$bin/portable_http" controle "$out/controle.jsonl" --port 18487 --pid "$pid" \
    --model test --suite probe
```

No PowerShell, use um nome como `$serverPid` para o PID do servidor. A variável automática `$PID` identifica o próprio shell. A leitura de memória do cliente usa `sysinfo`. No Windows, trata-se do conjunto de trabalho do processo e uma estimativa baseada na memória comprometida do sistema. Compare a pressão dentro de cada sistema e registre a VRAM com o NVML à parte.

Exemplo para PowerShell 7.4 ou posterior com uma instância dedicada de llama.cpp na porta 18487, alias `test` e opções da seção Metal adaptadas a CUDA. A compilação e o cliente desta campanha foram executados fisicamente em macOS. Os comandos Windows servem de roteiro para o segundo ensaio.

```powershell
cargo build --locked -p mlx-engine-builder --examples
$bin = Join-Path $PWD 'target/debug/examples'
$out = New-Item -ItemType Directory -Path (Join-Path $env:TEMP ([guid]::NewGuid().ToString()))
& "$bin/portable_cases.exe" plan > "$out/plan.json"
$serverPid = (Get-NetTCPConnection -LocalAddress 127.0.0.1 -LocalPort 18487 -State Listen).OwningProcess
Get-Process -Id $serverPid
& "$bin/portable_http.exe" cuda-probe "$out/cuda-probe.jsonl" --port 18487 --pid $serverPid --model test --suite probe
```

## MLX-LM com o Qwen4 de 3 bits

Use o [ambiente MLX-LM da comparação anterior](../../mlx-thinking.md) e os pesos de texto do manifesto. O script Python usa as APIs nativas MLX, solicita plano e correção ao Rust e não requer Node. No macOS, `ps` e `sysctl` dão as amostras de memória. `--weights` é a pasta dos arquivos locais do modelo. Variáveis de shell entre aspas devem apontar para os caminhos locais. O limite de cache do alocador é de 256 MiB. O tamanho do bloco de prefill é 512. A e B usam os mesmos pesos e o mesmo algoritmo nativo de n-gramas.

```sh
uv venv --python 3.12 "$out/mlx"
python_mlx="$out/mlx/bin/python"
uv pip install --python "$python_mlx" 'mlx==0.33.0' 'numpy==2.5.5' 'transformers==5.27.1' \
    'git+https://github.com/ml-explore/mlx-lm.git@27402086c3bb87b3cdcf0a1a88ea14c33b017854'
export HF_HUB_OFFLINE=1 TOKENIZERS_PARALLELISM=false
for run in mlx-a1 mlx-b1 mlx-b2 mlx-a2; do
    case "$run" in mlx-b*) set -- --grouped ;; *) set -- ;; esac
    "$python_mlx" scripts/mlx-comparison/portable.py "$bin/portable_cases" \
        "$run" "$out/$run.jsonl" --weights "$qwen_mlx" --suite probe "$@" || break
done
```

No controle A, a paginação copia e desquantiza as linhas de cada cabeça separadamente. B pede ao objeto original os índices de todas as cabeças, preservando histórico e tratamento de fim de sequência. Uma leitura sincronizada dos índices e uma desquantização afim por camada substituem as operações por cabeça. Os pesos mapeados continuam em modo somente leitura. O código recusa layouts heterogêneos dentro da camada. Não há mudança no modo padrão.

## llama.cpp em Metal

Use o [binário macOS arm64 b13519](https://github.com/ggml-org/llama.cpp/releases/tag/b13519) do manifesto em um diretório local. Execute o comando do servidor numa sessão dedicada, verificando no log o offload Metal e o cache. O bloco abaixo assume um shell POSIX, `server` com o caminho do executável e `weights` com o caminho do GGUF principal, primeira parte se dividido. Abra uma sessão nova para cada configuração.

```sh
"$server" --alias test --host 127.0.0.1 --port 18487 -np 1 -c 4096 \
    -b 512 -ub 256 --fit off -ngl 99 -fa on --cache-ram 0 --no-cache-prompt \
    --reasoning off --load-mode mmap --lazy-mode on -m "$weights" "$@" \
    > "$out/$run.log" 2>&1 &
pid=$!
```

Para Muse, o [template da Meta](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B-GGUF) aceita níveis de raciocínio de `low` a `xhigh`. Para comparar respostas diretas, crie uma cópia temporária do template do Q4 oficial. O script substitui somente o prefixo final por `<|start|>assistant to=user<|message|>`, selecionando o destinatário da resposta antes da geração. Isso muda o protocolo de geração em relação ao chat padrão. Não modifique o GGUF. Use essa mesma cópia para todas as quantizações Muse. O template também inclui a data do servidor. Para repetir em outro dia, fixe `--chat-template-kwargs '{"current_date":"2026-12-19"}'` e confira a renderização em `/apply-template`. Passe os argumentos extras no lugar de `"$@"` acima.

```sh
python3 scripts/mlx-comparison/muse_direct.py "$muse_q4" "$out/direct.jinja"
set -- --chat-template-file "$out/direct.jinja" --skip-chat-parsing --reasoning-effort low
```

## oMLX

O lançador do laboratório exige um ambiente Python 3.12 separado para [oMLX 0.8.7](https://github.com/jundot/omlx/tree/70b48f6a02321430db2276d0fd7d0454724db2a0). Ele cria um diretório temporário privado por rodada, copia os arquivos pequenos e referencia os pesos locais por links simbólicos. A leitura das tabelas PLE usa `mmap`. O limite pedido é 18 GiB, sujeito ao teto efetivo do Metal. O servidor usa uma requisição por vez e cache de prompts desligado. Para o braço DFlash2, acrescente `--draft "$incoai"` na linha do lançador. A quantização do auxiliar acontece em memória, a 4 bits. Aguarde a inicialização completa no log antes do cliente.

```sh
uv venv "$out/omlx" --python 3.12
uv pip install --python "$out/omlx/bin/python" \
    https://github.com/jundot/omlx/archive/70b48f6a02321430db2276d0fd7d0454724db2a0.tar.gz
"$out/omlx/bin/python" scripts/mlx-comparison/omlx_text.py "$qwen_mlx" \
    > "$out/$run.log" 2>&1 &
pid=$!
# Depois de conferir /v1/models
"$bin/portable_http" "$run" "$out/$run.jsonl" --port 18487 --pid "$pid" \
    --omlx --model Qwen4-35B-A3B-3bit-text --suite historical
```

Confira no log `PLE mode` com `mmap`, `DFlash drafter attached to engine` com `kind=dflash2` no braço com auxiliar e as linhas com `accept=`. O nome interno do contador `MTP[...]` também aparece quando o oMLX usa o DFlash2. O checkpoint MLX de texto não possui a cabeça MTP. A linha que confirma o carregamento do auxiliar é essencial.

## Muse Glimmer 1.5 com MLX-LM, ExecuTorch e oMLX

Prepare `direct.jinja` conforme a seção do llama.cpp. Em MLX-LM, o carregador de texto seleciona os tensores de linguagem do checkpoint completo da MLX Community. O adaptador local desliga o agrupamento PLE e passa diretamente o template com nível baixo e data fixa.

```sh
"$python_mlx" scripts/mlx-comparison/portable.py "$bin/portable_cases" \
    muse-mlx "$out/muse-mlx.jsonl" --weights "$muse_mlx" \
    --muse-template "$out/direct.jinja" --suite screen
```

Para o [motor da Meta](https://github.com/meta-models/muse-inference), o pacote traz um tokenizer próprio. A cópia abaixo só altera o template privado. Use o arquivo `metal-int4-text/model.pte` do manifesto como `$pte`. Inicie uma vez com `--dflash`, depois reinicie com `--no-dflash` e um nome de execução novo. Confira o campo `dflash` no log e a inicialização de `MLXBackend` no M4. O campo de configuração `native_dflash` por si só não indica que o auxiliar está ativo.

```sh
uv venv "$out/meta" --python 3.12
uv pip install --python "$out/meta/bin/python" 'muse-inference==0.1.0rc7'
mkdir "$out/meta-home"
cp -R "$out/meta/lib/python3.12/site-packages/muse_inference/tokenizers/glimmer_1_5" "$out/tokenizer"
sed "s/reasoning_effort | default('xhigh', true)/reasoning_effort | default('low', true)/" \
    "$out/direct.jinja" > "$out/tokenizer/chat_template.jinja"
run=helion-draft
HOME="$out/meta-home" HF_HUB_OFFLINE=1 TOKENIZERS_PARALLELISM=false \
    "$out/meta/bin/muse-inference" serve --host 127.0.0.1 --port 18487 \
    --model "$pte" --context 4096 --concurrency 1 --prefix-cache-entries 0 \
    --tokenizer "$out/tokenizer" --dflash > "$out/$run.log" 2>&1 &
pid=$!
# Aguarde a inicialização e confira o PID que escuta na porta.
"$bin/portable_http" "$run" "$out/$run.jsonl" --port 18487 --pid "$pid" \
    --model glimmer_1_5 --suite screen
```

O template do servidor usa a data local. Em outro dia, para repetir a data do ensaio, atribua o valor literal `'2026-12-19'` a `current_date` no template temporário antes de iniciar o servidor. O hash desse template editado diferirá do original. O modelo da Meta usa o backend MLX do ExecuTorch. O rótulo `helion` identifica os parâmetros de configuração habilitados. Ele não comprova o uso de um kernel específico em cada operador.

### Muse no oMLX

No ambiente do oMLX descrito anteriormente, o lançador fornece `model_type_override="llm"` e usa a cópia privada do template no checkpoint MLX de 4 bits. O log deve indicar carregamento como `BatchedEngine` e cache desabilitado. No cliente desta rodada, omita `--omlx` porque essa opção envia o nível de raciocínio `off` específico do Qwen4. Para o Muse, o perfil isolado define `low`, o template direciona a resposta ao usuário e o servidor recebe `--no-cache`.

```sh
"$out/omlx/bin/python" scripts/mlx-comparison/omlx_text.py "$muse_mlx" \
    --muse-template "$out/direct.jinja" > "$out/omlx-muse.log" 2>&1 &
pid=$!
# Confira /v1/models antes de iniciar o cliente
"$bin/portable_http" omlx-muse "$out/omlx-muse.jsonl" --port 18487 --pid "$pid" \
    --model Muse-Glimmer-1.5-30B --suite screen
```

### Experimento de grupos no Muse

No mesmo ambiente do MLX-LM, execute o [teste de decomposição](../../../scripts/mlx-comparison/muse_groups.py). Ele requer a estrutura interna da revisão fixada. Os textos são três entradas puras do plano, sem template, BOS adicional ou resposta gerada. As medições de erro são uma análise numérica separada da bateria de chat.

```sh
"$python_mlx" scripts/mlx-comparison/muse_groups.py "$muse_mlx" "$out/plan.json" "$out/groups.jsonl"
```

## Como interpretar as métricas

- `decode_tps` e `prefill_tps` são as taxas do motor. O tratamento do primeiro token, da detokenização e do token final varia por biblioteca. Evite estimar ganho de hardware pela divisão de duas taxas de motores distintos.
- `ttft_s` vai do início da chamada ao primeiro fragmento visível com conteúdo. `total_s` termina ao concluir a geração local ou receber o evento final em SSE. As medições HTTP incluem transporte local. O primeiro pedido de oMLX pode carregar o modelo. `e2e_tps` divide o total de tokens informado pelo motor pelo tempo total. As medianas excluem o aquecimento. Os máximos de memória incluem todos os pedidos da rodada.
- `peak_mlx_bytes` é o pico do alocador MLX reiniciado a cada pedido local. `mapped_bytes` é o tamanho das matrizes PLE mapeadas. `rss_bytes` e `swap_mib` são amostras posteriores a cada pedido, do processo e do sistema respectivamente. O máximo amostrado não mede o pico instantâneo. A memória de buffers Metal pode não aparecer no RSS. Não some essas medidas.
- Campos nulos indicam métricas ausentes. A razão de aceitação usa a soma dos aceitos dividida pela soma das propostas. Os valores de cache em MLX-LM são implícitos, pois cada chamada começa com histórico vazio.
- Medianas por grupo e rodada, sem arredondamento intermediário na comparação. Para a paginação, calcule a raiz quadrada do produto das razões B/A nas medianas curta e longa. Preserve os dois pares. Oito perguntas sintéticas não estimam qualidade geral.

## Validação dos arquivos

```sh
dir=docs/benchmarks/muse-qwen-m4
python3 "$dir/summarize.py" --manifest "$dir/manifest.json" "$out/plan.json" "$dir"/runs/*.jsonl > "$out/summary.json"
diff -u "$dir/summary.json" "$out/summary.json"
(cd "$dir" && python3 -m unittest test_summarize)
cargo test --locked -p mlx-engine-builder --all-targets
cargo clippy --locked -p mlx-engine-builder --all-targets -- -D warnings
cargo fmt -p mlx-engine-builder --check
(cd scripts/mlx-comparison && "$python_mlx" -m unittest test_ngram test_portable)
```

## Parâmetros por execução

O [manifesto](manifest.json) identifica repositórios, revisões e hashes. Nos casos abaixo, o nome da execução é também o nome do arquivo JSONL sem extensão. Todos usaram apenas texto, sem projetor de visão. Confira no log se o auxiliar fez propostas antes de contar a rodada como especulativa.

| Execuções | Comando complementar ou configuração | Seleção |
|---|---|---|
| `mlx-a1`, `mlx-a2` | Qwen4 MLX 3 bits, modo original | probe |
| `mlx-b1`, `mlx-b2` | Mesmos pesos com `--grouped` | probe |
| `mlx-b-lists` | Qwen4 MLX 3 bits com `--grouped` | lists |
| `omlx-base` | Lançador oMLX, sem auxiliar | historical |
| `omlx-draft` | Lançador oMLX com `--draft` apontando para o IncoAI | historical |
| `muse2-base`, `muse3-base` | Template direto e UD-Q2_K_XL ou UD-Q3_K_XL | screen |
| `muse4-base`, `muse4-control` | Template direto e INT4 Q4_K da Meta | screen |
| `muse4-pilot`, `muse4-draft3` | Mesmo Q4 com `--spec-type draft-dflash2 -md "$muse_draft" --spec-draft-n-max N`, N igual a 7 ou 3 | screen |
| `helion-draft`, `helion-base` | Meta ExecuTorch INT4 com e sem DFlash2 | screen |
| `muse-mlx` | MLX-LM com `--muse-template` | screen |
| `omlx-muse` | Lançador oMLX com `--muse-template` e modo de linguagem | screen |

As triagens iniciais `grouped-pilot`, `omlx-pilot` e `omlx-dflash-pilot` são evidências de funcionamento durante downloads. Não entram nas tabelas de decisão. Usaram `screen` com o corretor Rust e uma primeira versão do cliente Python para SSE, depois substituída pelo cliente Rust. A taxa de geração de `omlx-pilot` ficou nula porque a primeira coleta não lia a extensão de uso do oMLX. O cliente final a registra. A triagem `muse4-pilot` já usa o Rust, com log menos detalhado que as execuções seguintes.

- Para `qwen2-base`, use o primeiro dos três GGUF Q2_K do ggml-org com os argumentos comuns de llama.cpp, **sem** template Muse. Para `qwen2-mtp`, acrescente `--spec-type draft-mtp -md "$mtp_q4_0" --spec-draft-n-max 3`. Para `qwen2-draft`, acrescente `--spec-type draft-dflash2 -md "$incoai_q4_k_m" --spec-draft-n-max 3`. Selecione `probe`. As três partes do alvo devem permanecer no mesmo diretório. Os auxiliares de oMLX e llama.cpp têm formatos diferentes.
- Para `qwen2-mtp-lists`, reinicie o servidor com os argumentos de `qwen2-mtp` e use `--suite lists`.
- A validação com `--manifest` exige todas as séries esperadas e o SHA-256 do plano original. Para novas medições com outros nomes, omita esse argumento. Exporte o plano com o executável nativo para preservar o UTF-8 e o fim de linha LF do arquivo.
