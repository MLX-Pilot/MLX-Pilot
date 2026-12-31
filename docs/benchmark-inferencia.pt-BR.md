# Benchmark local de inferência

[English](benchmark-inferencia.md) · [Protocolo CUDA independente](integration/rtx5070-synthetic.pt-BR.md)

Para reproduzir os testes de texto de [Muse Glimmer 1.5 e Qwen4 no M4](benchmarks/muse-qwen-m4/README.md), use o plano e o cliente HTTP em Rust. A comparação inclui MLX-LM, oMLX, llama.cpp e o motor da Meta.

Para comparar modelos diferentes com Thinking no Mac, veja [a bateria de três rodadas](mlx-thinking.md).

A suíte [inference-bench.mjs](../scripts/inference-bench.mjs) mede um servidor já preparado. Use **A** para a referência e **B** para uma compilação do futuro construtor. Cada máquina tem seu próprio A. Não há instalação, execução de código produzido pelo modelo, alteração de perfil nem promoção automática de um motor.

## Primeiro teste

Na raiz do repositório ou do pacote de benchmarks, use Node.js 22.22 ou posterior da série 22. Os testes usam servidores de loopback e dados sintéticos. Dispensam GPU, modelo, npm e internet.

```sh
node --test 'scripts/inference-*.test.mjs' 'scripts/strata-*.test.mjs'
node scripts/inference-bench.mjs plan
```

O plano mostra a ordem, o teto de saída e o SHA-256 das mensagens de cada caso. A [sonda original](../scripts/strata-profile-probe.mjs) continua exigindo um ID Strata. A bateria portátil reutiliza os prompts, a normalização, a validação de loopback e o relógio do [smoke](../scripts/strata-hardware-smoke.mjs). O [adaptador](../scripts/inference-transport.mjs) aceita duas interfaces.

| `--protocol` | Origem HTTP local | Contrato |
|---|---|---|
| `daemon` | Porta do MLX Pilot | `POST /chat/stream`, NDJSON, `model_id` do catálogo, `answer_delta` e `done`. Solicita `thinking: false`. |
| `openai` | Porta do servidor de inferência | `POST /v1/chat/completions`, SSE com `stream_options.include_usage`, uma escolha, `finish_reason`, `usage` e `[DONE]`. Aceita um ID local sem prefixo. Desative o raciocínio no servidor. |

`--origin` recebe somente a origem, sem `/v1`, credencial ou caminho. Use servidores locais de confiança com roteamento externo desligado. O cliente recusa redirecionamentos. O adaptador não precisa de uma API de gerenciamento de motores. Para um novo protocolo, implemente a mesma interface `measure` e mantenha o corpus e a correção comuns.

## O que reproduzir

No [commit de 18/12/2026](https://github.com/MLX-Pilot/MLX-Pilot/commit/d1152be68a97d8eb94aca499dd7ff610cc9004fb), o [relatório de calibração](https://github.com/MLX-Pilot/MLX-Pilot/blob/main/docs/strata-calibracao-qwen4.md#valida%C3%A7%C3%A3o-do-perfil-salvo) registrou a RTX 5070 de 12 GB, Windows, Core i5-11400F, 32 GiB de RAM e driver 621.01. Usou Qwen4 35B A3B GSQ-RCO Q3_K, Strata v0.2.32, CUDA 13, MTP 3, KV int8, contexto 4.096, bloco 1.024 e reserva de 1.024 MiB.

| Medida histórica | Resultado |
|---|---:|
| Geração de JSON, mediana das três listas válidas | 193,9 tokens/s |
| JSON de ponta a ponta, mediana | 189,0 tokens/s |
| Geração curta / longa / repetida | 89,0 / 108,1 / 164,0 tokens/s |
| Pico da placa / soma dos conjuntos de trabalho | 11,07 / 7,52 GiB |

São observações de uma sessão aquecida. Os 193,9 tokens/s descrevem listas de produtos. A aprovação usa novas execuções pareadas locais. Não use os valores históricos como piso do M4 nem deduza o ganho da reserva de VRAM a partir deles.

### Procedimento comum

1. Separe um diretório novo por máquina e experimento. Registre em `--machine` o hardware e driver. Informe em `--engine` a versão, compilação ou hash, modo de drafting, configuração de KV e parâmetros do motor. Use um rótulo estável e diferente para cada braço. Omita dados pessoais, caminhos e segredos desses rótulos.
2. Congele pesos, quantização, tokenizador, template, amostragem e orçamento de contexto. Passe cada parte dos pesos com `--weights` na mesma ordem. Inclua os arquivos de configuração e template quando separados. A leitura e o hash ocorrem antes do cronômetro. O programa confere o orçamento declarado em `--context`, sem reconfigurar o servidor. Confira nos logs o modelo efetivo, os parâmetros aplicados, o uso da GPU e a ausência de fallback.
3. Reserve o servidor para uma sequência, sem downloads, compilações ou outros chats. Mantenha a carga externa e a alimentação estáveis. Comece com o motor carregado, uma sessão nova e sem reaproveitamento de prefixos nas solicitações avaliadas. Registre à parte o tempo e o custo de construção ou de carga se forem relevantes.
4. Rode **A1 → B1 → B2 → A2**. Finalize apenas o servidor que iniciou, libere sua memória e reinicie a cada rodada, inclusive entre B1 e B2. Repita as mesmas opções de cada braço e atualize o PID. Nunca rode A e B simultaneamente. Uma medição inicial A1 já serve de referência descritiva. Para uma decisão futura, refaça as quatro medições sob as mesmas condições.

## RTX 5070 em Windows

Use PowerShell 7, o daemon do MLX Pilot 0.1.7 em loopback e o perfil já salvo. Ajuste a raiz e a porta conforme `logs/desktop.log`. Confirme em `nvidia-smi` que a placa é o índice 0 e que as duas partes estão instaladas. As variáveis a seguir valem para as quatro rodadas.

```powershell
$ErrorActionPreference = 'Stop'
$data = 'G:\MLX-Pilot-Local\MLX-Pilot-Data'
$daemon = 'http://127.0.0.1:11435'
$model = 'qwen4-35b-a3b-q3_k\Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf'
$first = Join-Path (Join-Path $data 'models') $model
$second = $first.Replace('00001-of-00002', '00002-of-00002')
$out = Join-Path $HOME ("bench-5070-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $out | Out-Null
$card = nvidia-smi '--id=0' '--query-gpu=name,driver_version' '--format=csv,noheader'
if ($LASTEXITCODE -ne 0 -or $card -notmatch '5070') { throw 'Confira o índice da GPU' }
$common = @('--machine', "$card", '--quant', 'Qwen4-35B-A3B GSQ-RCO Q3_K',
            '--weights', $first, '--weights', $second, '--context', '4096', '--gpu', '0')
function Get-BenchmarkServerPid([string]$Origin) {
    $listeners = @(Get-NetTCPConnection -State Listen -LocalPort ([uri]$Origin).Port |
        Select-Object -ExpandProperty OwningProcess -Unique)
    if ($listeners.Count -ne 1) { throw 'Porta sem PID único' }
    return $listeners[0]
}
```

Para A1, verifique se o Strata está instalado e parado. O bloco abaixo é separado da suíte e só controla a sessão iniciada pelo comando. Repita com `$arm = 'A2'` depois de B2. Confira também a linha `engine started:` do log de preparação para o bloco, a janela MTP e a reserva. Se divergirem, descarte a rodada ou registre o perfil real em um novo experimento.

```powershell
$arm = 'A1'
if ((Invoke-RestMethod "$daemon/runtime/strata").phase -ne 'stopped') { throw 'Requer Strata parado' }
$body = @{model_id=$model; context_size=4096; drafting='auto'} | ConvertTo-Json
$start = Invoke-RestMethod "$daemon/runtime/strata/start" -Method Post -ContentType application/json -Body $body
$verify = "$daemon/runtime/strata?verify_drafting=true"
$before = Invoke-RestMethod $verify
$decision = $before.drafting_decision
if ($before.phase -ne 'ready' -or $before.version -ne 'v0.2.37' -or $before.context -ne 4096 -or
    $before.base_url -ne $start.base_url -or $before.launch_profile.parallel -ne 1 -or
    $before.launch_profile.variant -ne 'gsq-rco-q3_k' -or $decision.effective -ne 'mtp' -or
    !$decision.fingerprint -or !$decision.engine_generation) { throw 'Perfil não confirmado' }
$label = "MLX Pilot 0.1.7 Strata $($before.version) MTP3 KV int8 1024/1024 $($decision.fingerprint)"
node scripts/inference-bench.mjs run @common --protocol daemon --origin $daemon --model "strata::$model" --engine $label --pid (Get-BenchmarkServerPid $daemon) --output "$out/$arm.json"
$code = $LASTEXITCODE
$after = Invoke-RestMethod $verify
if ($after.base_url -ne $before.base_url -or $after.drafting_decision.effective -ne 'mtp' -or
    $after.drafting_decision.fingerprint -ne $decision.fingerprint -or
    $after.drafting_decision.engine_generation -ne $decision.engine_generation) { throw 'Motor mudou, descarte a rodada' }
Invoke-RestMethod "$daemon/runtime/strata/stop" -Method Post | Out-Null
if ($code -ne 0) { throw 'Falha na medição' }
node scripts/inference-bench.mjs summary --input "$out/$arm.json" --markdown
```

Para B1 e B2, execute separadamente o motor candidato com os mesmos arquivos e um servidor SSE local. Defina `BENCH_ENGINE` com a versão e as opções reais e `BENCH_MODEL` com o nome servido. Use um novo processo para B2 e altere `$arm`. Com o candidato atrás do daemon, ajuste `--protocol`, porta, ID e PID.

```powershell
$arm = 'B1'
$origin = 'http://127.0.0.1:18088'
if (!$env:BENCH_ENGINE -or !$env:BENCH_MODEL) { throw 'Informe o motor e o ID servido' }
node scripts/inference-bench.mjs run @common --protocol openai --origin $origin --model $env:BENCH_MODEL --engine $env:BENCH_ENGINE --pid (Get-BenchmarkServerPid $origin) --output "$out/$arm.json"
```

## Mac mini M4

Use um modelo MLX local que caiba na memória unificada. O exemplo abaixo usa `mlx-lm 0.32.2`, `mlx 0.32.4` e Qwen3.5 9B MLX 4-bit em duas partes. Aponte `MLX_BENCH_MODEL` para a pasta e `MLX_BENCH_PYTHON` para o Python do ambiente existente. Confirme os nomes dos arquivos e ajuste os rótulos se mudar de modelo. Uma execução em MLX com esses pesos não serve de controle para um candidato GGUF. Para avaliar um construtor GGUF no Mac, use também um servidor de referência que leia o mesmo GGUF.

Em zsh, prepare as variáveis uma vez.

```sh
modelDir=${MLX_BENCH_MODEL:?defina a pasta do modelo local}
pythonBin=${MLX_BENCH_PYTHON:?defina o Python com mlx-lm}
"$pythonBin" -c 'import importlib.metadata as m; print(m.version("mlx-lm"), m.version("mlx"))'
out=$(mktemp -d "$HOME/bench-m4.XXXXXXXX")
common=(--machine 'Mac mini M4 24 GiB' --quant 'Qwen3.5-9B MLX 4bit affine group64'
        --context 4096
        --weights "$modelDir/model-00001-of-00002.safetensors"
        --weights "$modelDir/model-00002-of-00002.safetensors"
        --weights "$modelDir/config.json" --weights "$modelDir/tokenizer.json"
        --weights "$modelDir/tokenizer_config.json" --weights "$modelDir/chat_template.jinja")
```

Para A1, reserve a porta 18087. Repita com `arm=A2` no final. Encerre somente o processo criado neste bloco após a medição.

```sh
arm=A1
HF_HUB_OFFLINE=1 TRANSFORMERS_OFFLINE=1 "$pythonBin" -m mlx_lm server \
  --model "$modelDir" --host 127.0.0.1 --port 18087 --allowed-origins http://127.0.0.1:18087 \
  --chat-template-args '{"enable_thinking":false}' --prompt-cache-size 0 \
  --decode-concurrency 1 --prompt-concurrency 1 --log-level WARNING &
serverPid=$!
origin=http://127.0.0.1:18087
curl -fsS --retry 30 --retry-delay 1 --retry-connrefused "$origin/v1/models" >/dev/null &&
  kill -0 "$serverPid" &&
  node scripts/inference-bench.mjs run "${common[@]}" --protocol openai --origin "$origin" \
    --model default_model --engine 'mlx-lm 0.32.2 MLX 0.32.4 cache=0 concurrency=1' \
    --pid "$serverPid" --output "$out/$arm.json"
kill -TERM "$serverPid"
wait "$serverPid" || true
node scripts/inference-bench.mjs summary --input "$out/$arm.json" --markdown
```

Para B1 e B2, inicie cada compilação localmente com os mesmos pesos, sem cache e sem raciocínio oculto. Use `BENCH_ENGINE` e `BENCH_MODEL` para o rótulo e o ID do candidato. Repita com `arm=B2` após reiniciar o servidor. O exemplo considera um único processo escutando na porta 18088.

```sh
arm=B1
serverPid=$(lsof -nP -t -iTCP:18088 -sTCP:LISTEN)
node scripts/inference-bench.mjs run "${common[@]}" --protocol openai --origin http://127.0.0.1:18088 \
  --engine "${BENCH_ENGINE:?informe a compilação e as opções}" --model "${BENCH_MODEL:?informe o ID servido}" \
  --pid "$serverPid" --output "$out/$arm.json"
```

O caminho alternativo `--protocol daemon --model 'mlx::ID'` aceita o catálogo do MLX Pilot. No daemon 0.1.7, MLX pode substituir contagens ausentes por palavras e alguns provedores omitem o cache. A suíte descarta contagens MLX sem confirmação pelas métricas nativas. Sem evidência de uso de tokens e cache, a medição fica apenas para diagnóstico.

## Decidir nas duas plataformas

Os comandos abaixo funcionam tanto em PowerShell quanto em zsh, mantendo a variável `out` da máquina. Só execute a segunda linha quando houver quatro arquivos.

```sh
node scripts/inference-bench.mjs compare --baseline "$out/A1.json" --candidate "$out/B1.json" --markdown
node scripts/inference-bench.mjs compare --baseline "$out/A1.json" --candidate "$out/B1.json" --confirm "$out/B2.json" --control "$out/A2.json" --output "$out/decision.json" --markdown
```

`run` reserva um arquivo novo, registra amostras individuais e imprime o resumo em JSON. Se for interrompido, o arquivo reservado pode ficar vazio. Use outro nome. `summary --input ARQUIVO` recalcula o resumo. `compare` recalcula as métricas a partir de cada rodada. Sem `--markdown` a saída é JSON. Os códigos de saída de `compare` são 0 para `approved`, 2 para `rejected` e 3 para `needs-confirmation` ou `inconclusive`. O código 1 indica erro de comando, arquivo, transporte ou protocolo. Um `run` bem-sucedido pode registrar dados insuficientes para uma aprovação.

## Protocolo v1

O [corpus](../scripts/inference-workloads.mjs) segue uma ordem fixa de 37 chamadas sequenciais por rodada. A temperatura é zero. As tarefas de raciocínio avaliam as respostas finais. O mesmo histórico sintético é enviado integralmente em cada caso de conversa.

| Grupo | Chamadas × teto | Uso |
|---|---:|---|
| Aquecimento, repetição | 1 + 3 × 64 | Diagnóstico de aquecimento e reuso de prefixo |
| Curta e longa | 5 + 3 × 128 | Prosa alternada da sonda, com 94 registros nas entradas longas |
| Qualidade | 8 × 32 | Gabaritos da sonda com normalização original |
| JSON | 3 × 3.072 | Geral, Papelaria e Ferramentas. 60 objetos completos por lista |
| Código | 3 × 128 | Completamentos restritos em Python, JavaScript e SQL |
| Raciocínio | 3 × 128 | Vazão, horários e orçamento com resposta exata |
| Conversação | 3 × 64 | Manter e revisar instruções entre turnos |
| Documentos | 3 × 64 | Localizar, corrigir e somar dados em 80 registros sintéticos |
| Python e prosa livres | 2 × 1.024 | Diagnóstico com os prompts abertos do relatório |

A correção do JSON permite uma cerca Markdown externa e exige somente os campos `id` inteiro, `nome` não vazio, `estoque` inteiro não negativo e `preco` numérico finito não negativo. IDs e nomes devem ser únicos. Os casos de código verificam padrões delimitados de sintaxe e operações. Uma solução equivalente em outro formato pode falhar. Os dois casos livres podem terminar no limite e não recebem nota. Os casos de documentos avaliam o conteúdo textual já extraído, sem OCR ou leitura de PDF.

### Métricas e limites

- O **TTFT** vai do envio ao primeiro delta de resposta com texto visível. `first_output_ms` inclui a primeira saída mesmo se for espaço ou raciocínio. `total_ms` vai até o evento terminal. A taxa de **ponta a ponta** divide tokens gerados por `total_ms / 1000`. `generation_tps` e `prompt_tps` vêm do servidor. A suíte não converte palavras nem eventos em tokens. A mediana é calculada sobre taxas individuais, o p95 pelo posto superior. Uma métrica ausente em parte do grupo deixa o respectivo resumo nulo.
- `--pid` monitora o RSS ou conjunto de trabalho do processo informado e seus descendentes, com possível dupla contagem de páginas compartilhadas. `--gpu 0` amostra a VRAM da placa inteira via `nvidia-smi`. Há uma leitura antes, outra depois e meta de intervalo de 400 ms sem sobreposição. Consultas lentas podem perder picos e introduzir carga. A RAM livre vem de `os.freemem()` e difere da memória disponível. No M4, RSS não mede toda a memória unificada usada pelo Metal. Não some RSS e VRAM. `peak_memory_gb` nativo fica separado nos dados brutos.
- A suíte guarda contagens, horários, hash das mensagens e respostas, notas, metadados e SHA-256 dos arquivos. Ela omite mensagens, texto gerado, origem e caminhos dos pesos. Guarde os resultados localmente. Os hashes permitem conferir mudanças, mas não autenticam as declarações do servidor nem provam que ele carregou os arquivos fornecidos.

### Aprovação do candidato

Os [critérios](../scripts/inference-score.mjs) seguem o desenho do calibrador. A mudança principal é usar a taxa de ponta a ponta nas saídas de tamanho fixo para comparar protocolos que não expõem o mesmo relógio de decodificação. As taxas nativas continuam disponíveis para diagnóstico e comparação com o relatório de dezembro.

1. **Validade.** Exija a mesma versão do protocolo e corpus, ambiente, pesos, quantização, contexto, amostragem, escopo de memória e contagens de entrada por caso avaliado. Use pelo menos um sensor de pico válido. Rodadas distintas não podem se sobrepor. Cada braço deve repetir sua identificação e seu protocolo de transporte. Casos avaliados exigem contagens válidas, zero tokens em cache confirmado, ausência de raciocínio detectado e espaço para o teto de saída. As entradas curtas e longas precisam gerar exatamente 128 tokens. Um controle sem nenhum acerto em qualquer família com gabarito torna a comparação inconclusiva.
2. **Velocidade.** Nas entradas curtas e longas, calcule a média geométrica das razões entre medianas de B e A. Exija redução de pelo menos 2% no tempo total ou aumento de pelo menos 2% na geração com acréscimo de até 3% no tempo total. Em cada grupo, a taxa de ponta a ponta e, quando disponível, a de geração devem atingir 97% da referência. Sem taxas nativas de geração nos dois grupos, use apenas a redução de tempo total para comprovar ganho. As repetições, o aquecimento e os dois casos abertos ficam fora da decisão.
3. **Latência e memória.** Em cada grupo avaliado, as medianas de TTFT e duração total podem aumentar no máximo 10%. Cada pico monitorado pode aumentar no máximo 10%. O p95 é descritivo devido ao pequeno número de casos.
4. **Qualidade.** Preserve cada acerto do controle no par. Exija do candidato pelo menos 6/8 na sonda, 3/3 no JSON e 2/3 em cada uma das outras quatro famílias. Qualquer resposta avaliada por gabarito que alcance o teto ou termine por limite perde o ponto e veta o candidato. Contar apenas os acertos totais esconderia trocas de erros.
5. **Confirmação.** B1 tem de vencer A1 e B2 tem de vencer A2. Os dois pares são independentes na decisão. Inspecione `issues` para evidências incompletas, `control_issues` para restrições de uso como controle, `failed_cases` para os erros individuais e `pairs[].reasons` para reprovações. `changed_answers` mostra os IDs avaliados com hashes diferentes.

Esses limites são escolhas de engenharia para triagem local. Uma aprovação não atesta precisão geral, significância estatística ou paridade numérica de kernels. Antes de distribuir um motor gerado, verifique também paridade com o modelo de origem, suporte ao hardware, reprodutibilidade da compilação, isolamento e reversão. Mantenha o motor atual como opção até a validação independente.
