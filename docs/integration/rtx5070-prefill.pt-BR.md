# Prefill do Strata 0.2.37 na RTX 5070

[English](rtx5070-prefill.md) · [Protocolo independente](rtx5070-synthetic.pt-BR.md)

**Os 973,50 tok/s ocorreram uma vez, no primeiro pedido longo de um processo.** Na [revalidação de 27/12](rtx5070-revalidation.pt-BR.md), o perfil C apresentou mediana de **4.272,63 tok/s** com preparação curta e **4.535,21 tok/s** com preparação longa. A diferença entre as medianas foi de −5,79%. O conjunto de textos também mudou. Restringindo a comparação aos três textos comuns, a mediana aquecida foi de 4.392,47 tok/s em 12 medições. A diferença cai para −2,73%.

As duas campanhas usaram a CLI CUDA direta, executor 0.1.89, Qwen4 GSQ-RCO Q3_K, contexto e prefill 4.096, MTP 4 a 0,65, W8A8, PCIe 0,55 e fetch 2. C1 e C2 identificam processos distintos em cada campanha, na ida e na volta da sequência A B C D D C B A. Os quatro processos C tiveram 11,77 GiB de especialistas em RAM, zero leituras de especialistas em arquivo no decode e zero tokens de prefixo reutilizados nos longos. Cada longo gerou 128 tokens.

| Preparação | Longos | Mediana em tok/s | Mínimo a máximo | ≥ 4.000 tok/s |
| --- | ---: | ---: | ---: | ---: |
| F4 · um pedido de 41 tokens | 6 | 4.272,63 | 973,50 a 4.748,67 | 5/6 |
| H24 · 13 pedidos | 24 | 4.535,21 | 4.289,47 a 4.882,48 | 24/24 |

## O que aconteceu no primeiro longo

O pedido `long-0` de F4/C1 levou **2.849,5 ms de prefill** e 2.859,0 ms até o primeiro token. O atraso já aparece no tempo nativo do motor. O próximo longo desse processo alcançou 4.587,04 tok/s. Em F4/C2, o mesmo `long-0` na mesma posição alcançou 4.170,17 tok/s. Os IDs de entrada coincidem nas quatro sessões, inclusive nas repetições de H24.

| Fase | F4/C1 | F4/C2 | H24/C1 | H24/C2 |
| --- | ---: | ---: | ---: | ---: |
| Carga até o motor ficar pronto, s | 51,36 | 28,70 | 28,73 | 30,22 |
| Carregamento dos especialistas, GiB/s | 0,44 | 3,84 | 3,98 | 4,13 |
| Aquecimento interno das janelas, ms | 289 | 182 | 184 | 164 |
| Geração de 48 tokens em `warmup-0`, ms | 1.703,4 | 353,1 | 338,1 | 342,3 |
| Primeira posição de `long-0`, contando a partir de 1 | 2 | 2 | 3 | 3 |
| Primeiro `long-0`, tok/s | 973,50 | 4.170,17 | 4.115,12 | 4.243,54 |

Em H24, o primeiro `long-0` ainda fazia parte da preparação. O log de cada processo registra o aquecimento das bibliotecas GEMM BF16/FP16 na partida e a primeira indicação de especialistas com kernels INT8 fundidos no primeiro longo. O pedido curto inicial não cobre esse caminho. A lentidão de F4/C1 já era visível na carga e na geração curta. O histórico não isola o custo da primeira execução dos kernels, a carga concorrente nem o estado dos caches do sistema. Duas partidas por campanha são insuficientes para estimar a frequência do atraso.

## Repetição física de 29/12

Na revisão `010fb5f`, seis processos novos alternaram as políticas na ordem abaixo. Foram 150 pedidos, dos quais 72 longos medidos com a mesma sequência, 24 por política. A preparação é a média por processo. Cada taxa é a mediana dos pedidos, calculada antes do arredondamento. A RTX 5070 usou o driver 621.01. Os 11,77 GiB de especialistas ficaram em RAM, sem leituras de especialistas em disco durante a geração ou reaproveitamento de prefixo nos longos. O pico foi de 71 °C.

| Aquecimento | Pedidos por partida | Preparação | Prefill mediano, tok/s | Mínimo, tok/s | TTFT mediano |
| --- | ---: | ---: | ---: | ---: | ---: |
| Curto | 1 | 0,70 s | 4.916,92 | 4.620,25 | 669,36 ms |
| Referência | 13 | 13,98 s | 5.031,97 | 4.698,51 | 663,77 ms |
| Adaptativo | 7 | 8,24 s | 4.933,71 | 4.558,75 | 673,86 ms |

O adaptativo estabilizou na primeira checagem em ambas as partidas. O ganho de 0,34% sobre o curto custou mais 7,55 s de preparação, considerando os tempos sem arredondamento. A variação entre as duas partidas adaptativas foi maior que essa diferença. Mantivemos os padrões do aplicativo.

Para testar a posição original do pedido lento, duas partidas separadas repetiram os nove pedidos de F4/C. O primeiro longo, logo após o aquecimento curto, atingiu **4.559,50 e 4.647,34 tok/s**. A carga levou 30,52 e 27,59 s. A queda para 973,50 tok/s não se repetiu. O estado da memória, os caches do sistema e o custo da inicialização continuam sendo hipóteses. A máquina não foi reiniciada entre as partidas.

**Ressalva de qualidade.** F4/C acertou quatro das seis verificações. Nas duas partidas, `purchase` escolheu 303, com apenas 11 das 12 peças exigidas. A resposta esperada era 202. Uma terceira partida diagnóstica confirmou a saída e ficou fora das medianas. O teste de compras não comparou as três políticas. Esse resultado impede recomendar o perfil apenas pela velocidade.

<details>
<summary>Tempos nativos para reproduzir as medianas</summary>

Cada par abaixo contém os milissegundos de prefill de C1 e C2. Calcular por pedido `1.000 × (entrada − cache) / pp_ms` e tomar a mediana das taxas sem arredondamento intermediário. Em H24, cada texto aparece uma vez por bloco em cada processo. Os números entre parênteses indicam a posição do pedido. Os três primeiros textos são comuns às duas campanhas.

| Texto | Tokens | F4 | H24, bloco 1 | H24, bloco 2 |
| --- | ---: | ---: | ---: | ---: |
| `long-0` | 2.774 | (2) 2.849,5 / 665,2 | (21) 634,5 / 640,9 | (27) 641,3 / 638,0 |
| `records-1` | 3.760 | (3) 819,7 / 791,8 | (22) 790,8 / 776,5 | (28) 779,1 / 789,0 |
| `long-2` | 2.868 | (4) 670,7 / 671,8 | (18) 661,2 / 640,9 | (24) 649,9 / 660,8 |
| `long-1` | 2.774 | — | (15) 635,7 / 646,7 | (30) 626,5 / 644,9 |
| `records-2` | 3.760 | — | (16) 791,3 / 774,3 | (31) 818,2 / 784,1 |
| `records-3` | 3.760 | — | (19) 781,3 / 788,2 | (25) 777,4 / 770,1 |

Os registros locais de `sessions.C1.requests` e `sessions.C2.requests` conferem com os arquivos de cada processo. As taxas de carga e o aquecimento das janelas vêm de `engine.log`. Os hashes SHA-256 permitem identificar os relatórios originais sem publicar dados locais.

| Relatório | SHA-256 |
| --- | --- |
| `stage3-full-direct.json` | `4fd3ea471f263046ab961f6aa94f92ea38fb8db6d1ba781b24bb110e4c692bf6` |
| `stage3-full-hot24.json` | `1cd7f588e91d91e5bffb7e46044ba4cfc7ca9f8cd52b38a0474c7d564fc84670` |

</details>

## Como repetir a medição

Execute os comandos na raiz da v0.2.1. Guarde as saídas fora do Git. Nenhum dos dois protocolos aplica o perfil vencedor. Uma política que estabiliza em baixa velocidade continua sendo uma execução lenta.

### Motor direto no Windows

O [replay](../../scripts/muse-rtx5070/qwen/prefill_direct.py) usa o laboratório local de 27/12. O arquivo de 320 prompts tokenizados, os motores, os pesos e os scripts privados não fazem parte dos patches. A opção `--harness` aponta para a pasta original que contém `hot24.py`, `paired.py`, `trial.py`, `paired-F4` e `paired-H24`. Os scripts arquivados dependem dos caminhos da máquina original. Use apenas a cópia local confiável. A verificação confere os hashes fixados dos scripts antes da importação.

Na disposição local desta investigação, o checkout fica em `output/strata-v020` e o laboratório em `temp/r2/direct` da área de trabalho. Para outra disposição ajuste as três variáveis. Use a cópia separada com as subpastas `models` e `strata`, sem links para os dados do aplicativo. Se necessário, o utilitário local `Restaurar-QA.ps1 -Perfil direto` lista as cópias que faltam. Com `-Restaurar` ele confere os hashes antes de repor somente os arquivos ausentes em `direct/weights`.

```powershell
$py = (Resolve-Path '../strata-0.2.37/control-v0.2.37/python/python.exe').Path
$lab = (Resolve-Path '../../temp/r2/direct').Path
$weights = Join-Path $lab 'weights'
$script = 'scripts/muse-rtx5070/qwen/prefill_direct.py'
& $py -X utf8 -B $script --harness $lab --check
if ($LASTEXITCODE) { throw 'Falha nos dados históricos' }
# No laboratório arquivado, confira o espaço e as cópias antes da restauração.
& ../../temp/r2/limpeza-nvme-20261227/Restaurar-QA.ps1 -Perfil direto
# Se faltarem pesos, use o mesmo comando com -Restaurar antes de prosseguir.
& $py -X utf8 -B $script --harness $lab --weights $weights --check
if ($LASTEXITCODE) { throw 'Falha na auditoria' }
$out = Join-Path $HOME "strata-direct-$(Get-Date -Format yyyyMMdd-HHmmss)"
& $py -X utf8 -B $script --harness $lab --weights $weights --output $out
if ($LASTEXITCODE) { throw 'Rodada incompleta' }
Get-Content -LiteralPath "$out/summary.json"
```

O primeiro comando de auditoria recalcula os 6 longos de F4, os 24 de H24 e os 12 com hashes de entrada em comum. O segundo confere também o inventário do espelho. Só a execução completa exige os hashes integrais dos pesos e lança o motor. Requer 21.600 MiB de RAM livre, 27.000 MiB de compromisso disponível, 10.500 MiB de VRAM livre, temperatura abaixo de 75 °C e ausência de builds ou motores concorrentes. A supervisão interrompe a carga abaixo de 3.072 MiB em RAM ou compromisso ou a partir de 85 °C. Uma recusa não produz resultado de velocidade.

Em 29/12, a auditoria local confirmou os hashes dos 16 arquivos do ensaio em uma cópia separada. A segunda tentativa foi adiada antes da carga, com 17.690 MiB livres de RAM e 26.195 MiB de compromisso. A repetição admitida começou com 21.959 MiB e 30.975 MiB, respectivamente. As proteções permaneceram ativas.

A ordem de seis processos é `short → reference → adaptive → adaptive → reference → short`. Todos usam o perfil C e os dois blocos finais idênticos de H24. Cada política produz 24 longos em dois processos. O primeiro bloco começa com um curto e depois `hot1-long-1`. A primeira requisição longa de F4 era `long-0` logo depois de `warmup-0`. O replay controla a composição dos blocos e não reproduz literalmente essa posição de F4.

- `short` prepara só com a entrada de 41 tokens.
- `reference` usa as 13 preparações originais, incluindo as três consultas finais.
- `adaptive` testa após 7 e 10 pedidos. Compara os dois pares consecutivos de prosa longa e registros, separadamente por categoria. Para quando a maior taxa de cada par não supera a menor em mais de 5%. Se não estabilizar, chega a 13 e registra `cap`. As consultas finais não fazem parte do teste de estabilidade.

Compare `runs` por processo, `warmup_ms`, `first_long_in_process`, primeiro longo medido, blocos, TTFT, decode, tempos totais, temperatura, slots e transferência PCIe. Em `groups`, confira a mediana, mínimo e diferença percentual para a referência. Os arquivos `results.jsonl`, `engine.log` e `telemetry.jsonl` permitem auditar os pedidos. Descarte a comparação se a identidade mudar, houver cache de prefixo, leituras de especialistas em arquivo ou residência parcial. Não remova individualmente pedidos lentos.

### Daemon Windows com o perfil manual atual

Este ensaio HTTP usa a [carga do calibrador](../strata-calibracao-qwen4.pt-BR.md). Requer Node 22, daemon exclusivo, Strata v0.2.37 parado e perfil de texto 4K explícito já preparado com MTP ou DFlash2. Deixe as opções do perfil intactas. Cada comando abre e fecha sua própria sessão. A opção `--warmup` recusa `--apply`.

```powershell
$data = $env:MLX_PILOT_DATA_DIR
$model = 'qwen4-35b-a3b-q3_k/Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf'
$daemon = 'http://127.0.0.1:11435'
$series = Join-Path $HOME "strata-http-$(Get-Date -Format yyyyMMdd-HHmmss)"
New-Item -ItemType Directory -Path $series -ErrorAction Stop | Out-Null
$i = 0
foreach ($policy in 'short','reference','adaptive','adaptive','reference','short') {
    $i++
    node scripts/strata-profile-bench.mjs --data $data --model $model --daemon $daemon --output "$series/$i-$policy" --warmup $policy
    if ($LASTEXITCODE) { throw "Falha em $policy" }
}
```

A preparação começa com uma resposta de 48 tokens. A referência acrescenta quatro ciclos dos mesmos três textos longos. O modo adaptativo usa de dois a quatro ciclos e exige variação de até 5% para **cada texto** em dois ciclos consecutivos. Todos medem depois 12 respostas de 128 tokens. Cada `prefill.json` separa preparação e medições, grava o motivo de parada, os hashes, os tempos nativos, os tempos do cliente e os sinais numéricos do log. Compare somente sessões com a mesma identidade de execução, parâmetros, perfil e sequência de entradas. Verifique `issues`, inclusive falta de estabilização, antes de interpretar a mediana. Não misture taxas HTTP e CLI.

### Regressão sem GPU

```sh
node --test scripts/strata*.test.mjs
python -B -m unittest discover -s scripts/muse-rtx5070/qwen
```
