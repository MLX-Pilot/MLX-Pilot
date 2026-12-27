# Muse MoE no M4 com Metal

**O M4 completou a conversão de texto do Muse IQ2_XXS, o treino dos roteadores, a destilação e a inferência condicional nas 52 camadas.** Cada camada do aluno final calcula 77 de 78 blocos por token. O GGUF conserva as projeções e cresceu 2.786.368 bytes. No segundo corpus, a perplexidade subiu 2,05% e o token mais provável coincidiu com o do denso em 94,12% das previsões. A economia teórica de 1,28% nas projeções FFN deixa pouca margem para cobrir a seleção dos especialistas.

O ensaio usou llama.cpp b13514 com Metal no Mac mini M4 de 24 GiB. A [correção local](../../../../../scripts/muse-rtx5070/mac/moe/metal-k.patch) habilitou 12 e 13 especialistas ativos. O controle de dois especialistas funcionou também no GGML original. A falha no prefill com 12 ativos afeta uma operação ausente no grafo denso. Para comparar a geração completa veja as linhas `iq-patch-copy-main` e `student-patch-copy-main` nas [tabelas do M4](../tabelas.md).

## Geração do aluno no M4

Os dois perfis usaram a mesma compilação com o patch, cópia dos pesos e KV F16. Houve uma execução completa por modelo. Cada mediana de geração usa cinco pedidos de 128 tokens. A soma dos tempos cobre os 24 pedidos após o aquecimento, com quantidades diferentes de tokens gerados.

| Perfil | Curtas / longas em tokens/s | Com texto | Tokens gerados | Tempo somado | Pico AGX global |
|---|---:|---:|---:|---:|---:|
| `iq-patch-copy-main` | 7,50 / 7,44 | 21/24 | 5.042 | 955,5 s | 9,97 GiB |
| `student-patch-copy-main` | 7,48 / 7,39 | 18/24 | 5.178 | 983,7 s | 10,07 GiB |

Os dois perfis tiveram pressão máxima 1, nove acertos estritos e três listas válidas. A [comparação por execução](../comparacao.json) mostra a mesma direção na RTX, de 47,86 / 46,36 para 45,44 / 44,33 tokens/s, com o aluno treinado no Windows. No M4, as diferenças de velocidade ficaram abaixo de 1% e a amostra não permite distinguir uma pequena regressão de variação entre cargas. O aluno não demonstrou vantagem de velocidade ou memória e exibiu menos respostas.

## Fidelidade da conversão completa

O [inventário de pesos](evidence/hashes.json) identifica seis artefatos. O mesmo IQ2_XXS de 10.740.580.128 bytes serviu de referência nos dois computadores. O aluno final do Mac ocupa 10.743.366.496 bytes e tem SHA-256 `19b13fc5bee6ff30161625d34d252c0b1acc4958e3d068e36c5a3e0ad6034cc3`. O [aluno treinado no Windows](../../../muse-moe-rtx5070/hashes.sha256) tem o mesmo tamanho e hash iniciado por `286ec85f`. A comparação envolve treinos independentes. Diferenças podem vir das ativações do professor, da aritmética, dos parâmetros aprendidos e do backend.

Cada linha compara 2.040 previsões com o denso do próprio computador. As [medições pareadas do M4](evidence/ppl.json) incluem a incerteza informada pelo avaliador. A última coluna usa os [resultados da RTX 5070](../../../../muse-moe-rtx5070.md). O top-1 mede concordância com o denso na escolha mais provável. As questões com gabarito são outro teste.

| Corpus | Variante | PPL no M4 | Δ PPL | KL no M4 | Top-1 M4 | Top-1 RTX |
|---|---|---:|---:|---:|---:|---:|
| Desenvolvimento | Controle 13/13 | 5,56178 | +0,09% | 0,000003 | 99,951% | [98,971%](../../../muse-moe-rtx5070/eval/control13.txt) |
| Desenvolvimento | 12/13 nas 52 camadas | 6,13609 | +10,43% | 0,109516 | 85,931% | [86,373%](../../../muse-moe-rtx5070/eval/pilot12.txt) |
| Desenvolvimento | Controle 76 + 2/2 | 5,56234 | +0,10% | 0,000001 | 100,000% | — |
| Desenvolvimento | 76 + 1/2 | 5,65659 | +1,80% | 0,014424 | 95,049% | [94,902%](../../../muse-moe-rtx5070/eval/pair.txt) |
| Desenvolvimento | 76 + 1/2 com energia preservada | 5,64511 | +1,59% | 0,014421 | 95,098% | [94,804%](../../../muse-moe-rtx5070/eval/pair-stable.txt) |
| Segundo corpus | 76 + 1/2 com energia preservada | 3,54567 | +2,05% | 0,019850 | 94,118% | [94,167%](../../../muse-moe-rtx5070/holdout/pair-stable.txt) |

A PPL de referência dos logits armazenados foi 5,556509 no desenvolvimento e 3,474290 no segundo corpus. A estimativa direta foi 5,5626 e 3,4743. O arredondamento do arquivo de logits afeta a referência. Usei `100 × (ratio − 1)` do comparador do GGML. O controle 76 + 2/2 reproduziu todos os primeiros índices, mas a divergência KL ainda detecta diferença na distribuição.

O corte de um grupo de seis blocos nas 52 camadas teve o maior custo de fidelidade. Preservar mais canais recuperou a maior parte da concordância. No primeiro corpus a destilação com energia preservada recuperou uma única escolha em 2.040 sobre o par sem ajuste. No segundo corpus o erro padrão informado para o top-1 do aluno final foi de 0,521 ponto percentual, bem maior que a diferença entre os computadores. Esses trechos de documentação e código têm posições correlacionadas. Os dados deixam em aberto o desempenho em outras tarefas e contextos longos.

## Roteadores e destilação

As projeções quantizadas permaneceram congeladas. Os programas Rust agruparam blocos contíguos de 256 canais, treinaram seletores a partir das ativações densas e ajustaram escalas pós-FFN.

- Com 13 grupos, a [energia SwiGLU descartada](evidence/model-summary.csv) em 12/13 caiu de 6,474% na regra fixa contígua para 5,581% com agrupamento e roteador aprendidos. A [seleção de teste](evidence/model-skipped-top12.csv) omitiu entre 4 e 13 índices diferentes por camada nas 1.024 posições. O [treino por camada](evidence/model-metrics.csv) também mede 11/13 sobre entradas do professor.
- Com 76 blocos comuns, o [seletor do par](evidence/pair-model-metrics.csv) descartou em média 0,8664% da energia contra 0,9345% da melhor escolha fixa determinada no treino. Melhorou em 42 das 52 camadas. A escolha coincidiu em 59,57% dos casos com a do oráculo que conhece as ativações dos dois blocos.
- A [regressão inicial](evidence/gains-pair-summary.csv) reduziu em 1,03% a soma dos erros quadráticos de teste em ativações congeladas. O [ajuste com energia preservada](evidence/stable-pair-summary.csv) reduziu esse erro em 0,31%, selecionando a intensidade por validação. A [razão de energia de treino por camada](evidence/stable-pair-metrics.csv) ficou a menos de 0,000001 de 1. O empacotamento final usou somente as escalas estabilizadas.
- Na rede recomposta, o L2 relativo agregado de teste caiu de 0,156292 para 0,154082, redução de 2,81% do erro quadrático. Compare `relative_l2_before` em [stable-pair](evidence/stable-pair-summary.csv) e [check-propagated](evidence/check-propagated-summary.csv). A coluna `relative_l2_after` da segunda tabela simula outra correção que ficou fora do GGUF.
- A captura [antes do ajuste](evidence/pair-z-routes.csv) e a [captura final](evidence/final-z-routes.csv) registraram uma escolha por token em todas as 52 camadas. No teste final foram 53.248 escolhas, 24.078 no primeiro especialista de cada par e 29.170 no segundo. Cada especialista recebeu entre 142 e 882 das 1.024 posições da sua camada. Os índices são locais à camada. O agregado não mede preferência por um especialista global.

## Execução e memória

O [registro das 21 etapas](evidence/stages.jsonl) soma 1.111,18 s nos subprocessos, com 1.104 amostras de memória e pressão máxima 1. Todos os códigos de saída dos processos e dos monitores foram zero. A soma exclui intervalos de verificação e preparação. O swap global passou de 2.531,5 para 2.563,5 MiB entre a primeira e a última amostra. O maior RSS observado foi de 10,62 GiB na avaliação densa do segundo corpus. Ali o aluno atingiu 10,54 GiB. Uma execução por processo e o RSS parcial em memória unificada são insuficientes para concluir que houve economia de memória.

A captura processou dez documentos, cada um em quatro lotes de 128 posições. Os [buffers do aluno final](evidence/final-z-buffers.csv) registraram 2.080 nós `ARGSORT` e 6.240 `MUL_MAT_ID` em `MTL0`, compatíveis com uma seleção e três projeções indexadas por camada e lote. O número de `MUL_MAT` no Metal passou de 16.680 no [professor](evidence/teacher-buffers.csv) para 18.760 no aluno. Os buffers CPU mantiveram 40 `DUP`, 80 `GET_ROWS` e 40 `SET_ROWS` em ambos. As contagens de saída dos nós não medem duração de kernels nem o custo das cópias para capturar ativações.

## Diagnóstico do backend

O [teste em C++](../../../../../scripts/muse-rtx5070/mac/moe/check-metal.cpp) inspeciona os 156 tensores das três projeções FFN no GGUF denso de SHA-256 `e47bd96abd79f277b86a73869b8cdcd29236b8a3a292940aff608cf5ea921339`. Os tipos variam conforme a camada e a projeção.

| Projeção | IQ2_XXS | IQ2_S | IQ3_XXS | IQ3_S |
|---|---:|---:|---:|---:|
| Gate | 4 | 20 | 4 | 24 |
| Up | 4 | 20 | 4 | 24 |
| Down | 0 | 4 | 44 | 4 |

Para cada tipo, o teste lê blocos reais do primeiro tensor encontrado, interpreta cada bloco de 256 valores como uma linha e monta matrizes de 64 linhas por especialista. As entradas FP32 e pontuações sem empates são determinísticas. O grafo usa `ggml_cont(ggml_argsort_top_k(...))` e `ggml_mul_mat_id` diretamente em um backend Metal, sem escalonador que possa transferir operações para CPU. Há entradas compartilhadas entre os especialistas e entradas independentes, como na projeção de descida.

A referência desquantiza na CPU para FP32 e acumula cada produto em FP64. A aprovação exige índices exatos, valores finitos e norma L2 do erro dividida pela norma de referência abaixo de 0,005. Esta verificação cobre apenas o cálculo de seleção e produto, com matrizes reduzidas. Ela não mede velocidade nem fidelidade do modelo completo.

| GGML e seleção | Casos aprovados | IDs corretos | Maior L2 relativo | Maior erro absoluto |
|---|---:|---:|---:|---:|
| [Original, 1/2 e 2/2](check-stock.jsonl) | 24/24 | 2.580/2.580 | 0,000298 | 0,0000740 |
| [Com correção, anteriores e 12/13 e 13/13](check-metal.jsonl) | 56/56 | 28.380/28.380 | 0,000298 | 0,0000884 |

O [despacho de MUL_MAT_ID](https://github.com/ggml-org/llama.cpp/blob/b13514/ggml/src/ggml-metal/ggml-metal-common.cpp#L44-L50) usa multiplicação matricial quando há suporte simdgroup, largura interna de pelo menos 64, até 1.024 especialistas e pelo menos 32 tokens. Com 1 token o pior erro relativo foi 1,28 × 10⁻⁷. Com 128 chegou a 2,98 × 10⁻⁴.

Em b13514, o [nome do kernel](https://github.com/ggml-org/llama.cpp/blob/b13514/ggml/src/ggml-metal/ggml-metal-device.cpp#L1322-L1346) depende de quantos especialistas ficam ativos. As [instanciações originais](https://github.com/ggml-org/llama.cpp/blob/b13514/ggml/src/ggml-metal/kernels/mul_mm.metal#L437-L448) saltam de 10 para 16. A execução sem correção, com 128 tokens e 12 ativos, encerrou com [código 139 e kernel ausente](negative.txt), mesmo após a verificação de suporte da operação aceitar o grafo. O teste parou antes de tentar 13 ativos no prefill. A ausência de 13 foi identificada no fonte. Após recompilar com as duas instanciações, o Metal carregou os dois kernels e as duas passagens produziram JSONL idênticos.

## Procedimento

- O [patch do Windows](../../../../../scripts/muse-rtx5070/moe/muse.patch) altera apenas o grafo do modelo no llama.cpp isolado. A extensão Metal acima se aplica ao mesmo diretório de fontes. O aplicativo e os pesos originais permanecem intactos.
- A [adaptação de captura](../../../../../scripts/muse-rtx5070/mac/moe/capture.patch) recupera X, Y e Z do professor na mesma passagem. O callback conta nós por operação e pelo buffer de saída informado pelo GGML. Essa contagem descreve a alocação e pode incluir vistas. A captura sincroniza a GPU e copia ativações. Seus tempos não representam a geração normal.
- O [orquestrador](../../../../../scripts/muse-rtx5070/mac/moe/replay.py) confere a base e os dez [documentos de calibração](../../../../../scripts/muse-rtx5070/moe/capture/sources.csv). A divisão preserva 3.584 posições de ajuste, 512 de validação e 1.024 de teste. Os programas Rust de treino, destilação e empacotamento são os [mesmos do Windows](../../../../muse-moe-rtx5070.md).
- O denso fornece os logits para os conjuntos `eval` e `holdout`. A avaliação usa 8 segmentos de 512 posições, batch 512, microbatch 128, uma sequência, Flash Attention, 53 camadas solicitadas em GPU e 6 threads. O [llama-perplexity](https://github.com/ggml-org/llama.cpp/blob/b13514/tools/perplexity/perplexity.cpp#L1735-L1750) compara 255 previsões por segmento, totalizando 2.040. KL menor e concordância top-1 maior indicam maior fidelidade ao denso. Os números de incerteza vêm do programa e não corrigem a correlação entre tokens.
- O controle `all13` usa os 13 grupos de seis blocos da primeira conversão. O controle `all2` preserva a permutação do próprio par, com 76 blocos compartilhados e os dois roteados ativos. O aluno calcula 76 + 1 blocos. A economia teórica nas projeções FFN é de 1/78, ou 1,28%, antes de considerar roteamento, atenção e outros custos. Os 78 blocos de pesos continuam necessários.
- O monitor Rust `watch-mac` acompanha cada subprocesso e encerra a carga se a pressão atingir nível crítico. O pico de RSS é amostrado. A memória do Metal compartilha RAM com a CPU.

## Reprodução local

Use macOS arm64, ferramentas de linha de comando do Xcode, Python 3.11 ou mais recente, uv, Rust 1.100.1 com Clippy e rustfmt e o histórico Git que contém `bb6b487f89cffbb354cc9cd4c185004fef74f0e1`. O arquivo do [llama.cpp b13514](https://codeload.github.com/ggml-org/llama.cpp/tar.gz/refs/tags/b13514) é validado por SHA-256. Como o tar não contém o histórico do Git, o binário pode indicar build 0. As [versões e os hashes locais](build.json) identificam a compilação desta rodada. Caminhos e assinaturas locais podem mudar o hash dos executáveis em outra máquina.

Na raiz do Pilot, defina `IQ2` com o caminho do GGUF original e `WORK` com um diretório novo fora de qualquer checkout. Reserve pelo menos 35 GiB livres além do denso. Execute sem outro modelo ou download em andamento.

```bash
lab=scripts/muse-rtx5070/mac/moe
runner=scripts/muse-rtx5070/runner
cargo build --locked --manifest-path "$runner/Cargo.toml" --bin watch-mac --target-dir "$runner/target"
python3 -B "$lab/test_replay.py"
bash "$lab/build.sh" "$WORK" "$IQ2"
python3 -u "$lab/replay.py" --work "$WORK" --model "$IQ2" --extended
```

O [build](../../../../../scripts/muse-rtx5070/mac/moe/build.sh) exercita primeiro os pares no GGML original, aplica a extensão Metal e testa os quatro valores de K. A reprodução normal evita provocar a falha original de propósito. O modo `--extended` inclui também a primeira variante 12/13 e o par antes do ajuste na avaliação inicial. Os relatórios ficam em `$WORK/trial/evidence`. Só os arquivos intermediários criados na própria execução, como logits e ativações, são descartados progressivamente. O servidor local para testar o denso e o aluno `$WORK/trial/pair-stable.gguf` é `$WORK/build/bin/llama-server`. Os dados brutos, coeficientes e pesos permanecem fora do Git.

Foram aprovadas 16 execuções dos testes Rust, incluindo três de `fit.rs` repetidas em `pair.rs`. Também passaram rustfmt, Clippy com avisos como erros e três testes de leitura e validação dos registros do Windows.

## Conferência dos resultados

A partir da raiz, confira os hashes dos 18 arquivos numéricos e recompute as contagens por camada com Python padrão. O arquivo de cada captura separa as oito entradas de treino, incluindo validação, das duas de teste. Os seis hashes em [hashes.json](evidence/hashes.json) são dos pesos locais registrados no empacotamento. A verificação abaixo cobre os dados públicos de medição.

```bash
cd docs/benchmarks/muse-qwen-m4/2026-12-19-replay/moe
shasum -a 256 -c evidence.sha256
python3 - <<'PY'
import csv
import json
from pathlib import Path

root = Path("evidence")
stages = [json.loads(line) for line in (root / "stages.jsonl").read_text().splitlines()]
assert len(stages) == 21
assert all(s["watcher"] == s["rc"] == 0 and s["pressure_max"] == 1 for s in stages)
for name in ("pair-z", "final-z"):
    with (root / f"{name}-routes.csv").open() as source:
        rows = list(csv.DictReader(source))
    assert len(rows) == 104
    for split, n in (("train", 4096), ("test", 1024)):
        group = [r for r in rows if r["split"] == split]
        assert sorted(int(r["layer"]) for r in group) == list(range(52))
        counts = []
        for r in group:
            hits = [int(r[f"expert_{i}"]) for i in range(13)]
            assert int(r["k"]) == 1 and sum(hits) == int(r["tokens"]) == n
            assert min(hits[:2]) > 0 and not any(hits[2:])
            counts.extend(hits[:2])
        print(name, split, sum(counts[::2]), sum(counts[1::2]), min(counts), max(counts))
PY
```
