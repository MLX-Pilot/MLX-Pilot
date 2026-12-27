# Reproduzir a campanha do Qwen4 no Mac mini M4

Para um novo ensaio sem downloads, use o [guia de comparação pareada](../../../integration/m4-paired-benchmarks.md) da integração. A preparação completa abaixo descreve o laboratório histórico.

Para conferir os resultados publicados, basta o primeiro bloco. Para medir novamente, use um Mac físico e prossiga com a preparação do laboratório. Faça a auditoria em uma cópia isolada do repositório. Os geradores escrevem nesta pasta de documentação.

## Auditoria pública sem modelos

Parta da raiz do projeto com Rust estável e Python 3.11 ou superior. Em 20/12, os **24 testes Rust** passaram, 22 no cliente e dois no monitor. Cobrem os dois blocos JSON, limites, correção, eventos SSE, autenticação local, contadores, sanitização e validação do replay. A compilação usa as dependências fixadas pelo Cargo. Com as dependências já disponíveis, pode-se acrescentar `--offline` aos dois comandos Cargo.

```sh
set -eu
umask 077
export PYTHONDONTWRITEBYTECODE=1
unset MLX_ENGINE_KIT CARGO_TARGET_DIR
REPO="$PWD"
MAC="$REPO/scripts/muse-rtx5070/mac"
RUNNER="$MAC/../runner"
Q53="$MAC/q53"
APPLE="$MAC/apple-qwen"
OUT="$REPO/docs/benchmarks/muse-qwen-m4/2026-12-20-qwen4"
cargo test --locked --manifest-path "$RUNNER/Cargo.toml"
cargo build --locked --manifest-path "$RUNNER/Cargo.toml" --bins
(cd "$APPLE" && python3 -m unittest test_lab)
"$RUNNER/target/debug/compare-muse" --validate-replay "$OUT/resultados.jsonl"
"$RUNNER/target/debug/compare-muse" --validate-replay "$OUT/sondas.jsonl"
python3 "$MAC/q53/results.py"
python3 "$MAC/q53/control.py" > "$OUT/controles.json"
python3 "$MAC/q53/tables.py"
python3 "$MAC/q53/test_q53.py"
```

O conjunto publicado tem **30 séries completas de 53 pedidos** em [resultados.jsonl](resultados.jsonl) e **18 sondas de quatro pedidos** em [sondas.jsonl](sondas.jsonl). São 1.590 e 72 linhas, respectivamente, incluindo os aquecimentos. O [validador Rust](../../../../scripts/muse-rtx5070/runner/README.md#validar-o-replay-público) exige ordem, limites, hashes dos prompts e coerência das métricas. Sem as respostas originais, a auditoria reproduz os cálculos a partir das decisões registradas.

O [agregador](../../../../scripts/muse-rtx5070/mac/q53/results.py) recompõe [resumo.json](resumo.json). A [comparação histórica](controles.md) produz [controles.json](controles.json). O último comando gera [tabelas.md](tabelas.md), [metricas.json](metricas.json) e [finalistas.json](finalistas.json). Compare os arquivos gerados com os do commit analisado antes de substituir qualquer dado por medições novas.

## Preparação da medição física

Continue no mesmo shell com um diretório privado vazio fora do checkout. O [manifesto](manifest.json) fixa chip, sistema, revisões e dependências. Somados, os cinco grupos de arquivos de entrada ocupam 128,72 GiB. Reserve espaço adicional para os dois troncos Strata, pacotes, ambientes, temporários e swap. É possível instalar somente os grupos necessários a cada etapa. Preserve os originais e mantenha os arquivos derivados separados dos perfis do Pilot.

```sh
LAB="$(mktemp -d)"
cp "$MAC/PROMPT-QWEN4-MAC-M4.md" "$LAB/roteiro.md"
cd "$LAB"
echo 'ba4b0bfb076f5926aad94b2b5ee7b7987b5ab59fc675df786ba996080f3c6904  roteiro.md' | shasum -a 256 -c -
python3 -B "$Q53/paired.py" plan hc3 m4 > plano.json
```

Na branch de integração, o [validador](../../../../scripts/muse-rtx5070/mac/q53/paired.py) verifica o roteiro inteiro e os dois blocos usados na compilação do cliente. O servidor recebe exclusivamente o texto de cada [prompt](prompts.json) em uma conversa nova, sem o [gabarito](gabarito.json), com temperatura zero, raciocínio desligado e uma requisição por vez. Não execute código produzido pelo modelo.

### Motores e dependências

Com as ferramentas de desenvolvimento da Apple, Metal e `uv` instalados, use estes trechos das receitas anteriores dentro de `$LAB`. Mantenha as variáveis do primeiro bloco, em especial `OUT`. Termine a preparação antes de iniciar os testes de inferência.

1. Para llama.cpp, use o laço de download e conferência de SHA-256 da [preparação de 19/12](../2026-12-19-replay/reproducao.md#preparar-o-laboratório) trocando `for end in 14 19` por `for end in 19`. O executável esperado é `ll19/llama-server` do b13519 arm64. O ramo Qwen do orquestrador seleciona essa versão.
2. Para oMLX, use o trecho `uv venv --python 3.12 oenv` da mesma seção, com a revisão `70b48f6a02321430db2276d0fd7d0454724db2a0`. Confira MLX e MLX-Metal 0.32.5, MLX-VLM 0.8.1 e a revisão `0d4d3d04f` do MLX-LM.
3. Para o MLX-LM direto, siga o primeiro bloco de [Apple Qwen](../2026-12-19-replay/apple-qwen/README.md#reprodução) para criar `qenv` com MLX 0.33.0 e MLX-LM `27402086c`. Mantenha os dois ambientes separados.
4. Para o Strata 0.2.32, siga [Reprodução isolada](strata.md#reprodução-isolada) até o fim do bloco que extrai e verifica o Control, o motor Metal `q4-lite` e o auxiliar MTP. Reserve o preparo dos troncos para depois da verificação dos pesos.

### Pesos, PLE e auxiliares

Os grupos são `ista` para Q3_K, Q3_K_XXS e PLE compartilhada, `q2` para Q2_K com auxiliar Q4_0, `mlx3` e `mlx4` para os dois alvos de texto completos, e `draft` para DFlash2. O comando abaixo valida arquivos existentes e busca os que faltam. Remova `--download` para conferir somente arquivos locais. A ferramenta cria os links da segunda parte GGUF para a mesma tabela PLE e confere a identidade de ambos.

```sh
cd "$LAB"
python3 "$Q53/files.py" --download ista q2 mlx3 mlx4 draft
python3 "$Q53/residency.py" qmlx qmlx4 > residencia.json
python3 "$APPLE/serve.py" --weights qmlx --profile base --inspect
python3 "$APPLE/serve.py" --weights qmlx4 --profile experts --inspect
mkdir -p qhead
python3 "$APPLE/mtp.py" fetch qhead/extracted
python3 "$APPLE/mtp.py" link qmlx qhead/extracted qmtp > mtp-link.json
python3 "$APPLE/serve.py" --weights qmtp --profile mtp --inspect
oenv/bin/python "$APPLE/check_hc3.py" > hc3-check.jsonl 2> hc3-check.log
```

Confira [ista-layouts.json](ista-layouts.json), [q2-layout.json](q2-layout.json) e [residencia.json](residencia.json). Este último soma bytes de tensores e estima residência por fração de especialistas. O [derivado MTP](../2026-12-19-replay/apple-qwen/README.md#cabeça-nativa-de-previsão) acrescenta 76 tensores ao alvo de 3 bits. O destino `qmtp` precisa ser novo. Preserve os arquivos referenciados. Antes de usar `hc3`, confira o [teste numérico do kernel](../2026-12-19-replay/apple-qwen/README.md#medição-numérica-no-mac-mini-m4).

Prepare cada tronco com o monitor ligado. Compare os tamanhos e hashes dos troncos com [preparo.json](preparo.json). O Q3_K deve reproduzir o SHA-256 do tronco da RTX. Os tempos de preparo ficam fora da inferência.

```sh
for variant in gsq xxs
do
    python3 "$Q53/strata_m4.py" prepare "$variant" > "preparo-$variant.log" 2>&1 &
    pid=$!
    if ! "$RUNNER/target/debug/watch-mac" "$pid" "preparo-$variant.jsonl"
    then
        kill -TERM "$pid" 2>/dev/null || true
        wait "$pid" || true
        exit 1
    fi
    wait "$pid"
done
```

## Ordem e execução

O [orquestrador](../../../../scripts/muse-rtx5070/mac/replay.py) cria uma pasta inédita por `perfil:plano:rodada`, escolhe uma porta em `127.0.0.1` e encerra o servidor ao final. A rodada é opcional em sondas. Mantenha um modelo ativo por vez e suspenda downloads e compilações. O [monitor](../../../../scripts/muse-rtx5070/runner/README.md#monitor-do-macos) acompanha o servidor ou o processo Metal do Strata. O código 42 sinaliza pressão crítica. Interrompa o lote, verifique a saída dos processos e preserve a tentativa. Evite repetir cargas críticas, elevar limites de memória ou desativar o monitor.

Para ver a ordem real das 56 tentativas, inclusive falhas e sondas, ordene [execucoes.json](execucoes.json) pelo início. O trecho apenas lista as especificações. As chaves do arquivo estão em ordem alfabética.

```sh
python3 - "$OUT/execucoes.json" <<'PY'
import json, sys
runs = json.load(open(sys.argv[1]))
for name, row in sorted(runs.items(), key=lambda pair: pair[1]["start"]):
    profile, plan = row["profile"], row["plan"]
    suffix = name.removeprefix(f"{profile}-{plan}").lstrip("-")
    spec = ":".join(filter(None, (profile, plan, suffix)))
    print(row["start"], row["status"], spec)
PY
```

A primeira passagem começou com os dois GSQ no Strata e depois no llama.cpp. Seguiram-se as variantes Apple, os controles Q2_K, mais dois ensaios de residência e PLE e a repetição dos finalistas em ordem inversa. A lista completa inclui duas falhas de inicialização do Strata e seis interrupções críticas antes do primeiro registro. Houve interrupções nos perfis `mxq-base`, `mxq-hc3`, `mxq-dflash`, `mxq-grouped` e `mxq-chunks-hc3`. A segunda série de `mxq-base` ficou sem resultado. A comparação pareada utiliza apenas séries completas.

Os exemplos abaixo selecionam um subconjunto com quatro finalistas nas ordens A e B, uma sonda inicial e uma passagem de MLX-LM. Execute cada etapa com margem de memória. A seleção omite os perfis que tiveram interrupções críticas. Para investigar outras variantes, confira o comando efetivo em `args` e o respectivo estado no registro de execuções.

```sh
cd "$LAB"
caffeinate -i python3 "$MAC/replay.py" strata-gsq-mtp-c64:probe
caffeinate -i python3 "$MAC/replay.py" strata-gsq-mtp-c64:q53:a qwen-gsq-b1024-kv8-d3-p5:q53:a
caffeinate -i python3 "$MAC/replay.py" mxq-staged:q53:a mxq-bit4-experts:q53:a qwen-wide-d3:q53:a
caffeinate -i python3 "$MAC/replay.py" qwen-wide-d3:q53:b mxq-bit4-experts:q53:b
caffeinate -i python3 "$MAC/replay.py" qwen-gsq-b1024-kv8-d3-p5:q53:b strata-gsq-mtp-c64:q53:b
```

- `gsq` e `xxs` escolhem os dois pesos ISTA. Em Strata, `c64` limita o orçamento inicial de especialistas, `mtp` ativa o auxiliar e `mmap` troca o modo de leitura da PLE. Confira a [origem das propostas](strata.md#como-interpretar-os-logs).
- Em llama.cpp, `b1024-kv8` seleciona lote 1.024, microlote 256 e KV Q8_0. `d3-p5` usa até três propostas com limiar 0,5. O controle `qwen-wide-d3` usa Q2_K, lote 512, KV F16, auxiliar separado e limiar zero.
- Em MLX-LM, `mxq-heads` pagina por cabeça e `mxq-staged` agrupa a PLE e carrega pesos em etapas. No oMLX, `chunks` ativa a [materialização por lotes](../../../../scripts/muse-rtx5070/mac/apple-qwen/staged.py). `experts` pede 192 posições por camada, com variantes `r160`, `r204` e `r232`. A capacidade efetiva pode mudar. Confira [motores.json](motores.json).

## Recolher e revisar uma nova campanha

A extração lê `q-runs` no laboratório privado e grava no checkout os campos públicos das séries completas, os indicadores de cada motor e o histórico de tentativas. Uma campanha parcial deve usar uma cópia própria da documentação, para evitar misturar arquivos de campanhas diferentes.

```sh
cd "$LAB"
python3 "$MAC/q53/results.py" --lab . --collect-only
```

1. O [cliente Rust](../../../../scripts/muse-rtx5070/runner/README.md#seleção-original-de-pesos-do-qwen4) calcula `score` estrito. Cada série descarta um aquecimento. `all` inclui 52 pedidos medidos e `new` exclui as três repetições, restando 49. Só 24 questões de qualidade e 12 de rotina contam para os dois placares. As três abertas ficam fora.
2. Revise localmente as linhas com `score=false` de cada `q-runs/<série>/raw.jsonl` concluído do plano `q53`. Confirme `answer_hash` como SHA-256 do texto visível exato em UTF-8, antes de normalizar espaços ou pontuação. Compare a resposta com o gabarito. Em qualidade, aceite no conteúdo um resultado final explícito e inequívoco, mesmo com explicação. Rejeite contradições, mera menção ou truncamento sem conclusão. Nas questões de rotina, a regra da letra isolada vale para o placar estrito. A revisão de conteúdo desta campanha aceitou também a alternativa inequívoca acompanhada de explicação ou apresentada em outro formato.
3. Monte [revisao.json](revisao.json) como um array de objetos com `id`, `answer_hash`, `content` booleano e `reason` breve, sem transcrever a resposta. Use uma decisão por par distinto de ID e hash reprovado, inclusive quando o mesmo par reaparece em outros perfis. O agregador exige cobertura exata e rejeita duplicatas. Os acertos estritos contam automaticamente para conteúdo. Nesta campanha, 785 reprovações estritas deram 248 pares distintos.
4. Volte à raiz com `cd "$REPO"` e execute novamente o bloco de auditoria pública. Para um subconjunto, gere apenas os relatórios cujas entradas estiverem presentes. O comparador histórico precisa de pelo menos um dos [controles reconhecidos](controles.md). Preserve as respostas, logs, pesos, arquivos de configuração e caminhos privados fora do Git. Publique somente os dados sanitizados após revisar as diferenças.
