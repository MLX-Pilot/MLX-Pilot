# RTX 5070 · seis campanhas CUDA independentes

[English](README.md) · [Guia de reprodução](../../integration/rtx5070-synthetic.pt-BR.md)

**As 36 partidas terminaram.** Cada política processou 144 pedidos longos em 12 processos. Os 108 controles de resposta exata passaram. O aquecimento curto levou em média 1,13 s. O adaptativo economizou 8,43 s de preparação em relação à referência. Em todas as campanhas, a diferença entre cada mediana alternativa de prefill e a referência ficou dentro de 5%.

## Medições de 31 de dezembro de 2026

O Strata 0.1.89 executou o Qwen4 35B A3B GSQ-RCO Q3_K no Windows pela interface CUDA direta, driver 621.01 e contexto de 4.096 tokens. A tabela inclui 432 entradas longas. Cada resposta alcançou 128 tokens gerados. A preparação é a média por partida e exclui a carga. As taxas e o tempo até o primeiro token (TTFT) são medianas por pedido. A última coluna mostra a faixa das 12 medianas por processo.

| Política | Aquecimento (s) | Prefill (tok/s) | vs. referência | Geração (tok/s) | TTFT (ms) | Faixa por processo (tok/s) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| short | 1,13 | 5.047,24 | -0,09% | 192,51 | 658,75 | 5.029,00–5.088,16 |
| reference | 16,93 | 5.051,74 | 0,00% | 192,21 | 662,24 | 5.031,02–5.076,46 |
| adaptive | 8,50 | 5.054,92 | +0,06% | 191,19 | 665,14 | 5.019,66–5.091,79 |

O adaptativo atingiu o critério de estabilidade após sete pedidos em todas as 12 partidas. A maior diferença absoluta em uma campanha foi de 1,02%. O preparo curto economizou 15,79 segundos em média em relação à referência, com uma mediana de prefill 0,09% menor.

## Conferir a decisão em cada campanha

Cada ordem abaixo é seguida pela ordem inversa. S indica curto, R indica referência e A indica adaptativo. Cada política ocupou cada posição duas vezes. Calcule a mediana das 24 taxas longas por política na campanha e compare com a referência da mesma campanha. Cada uma das duas variações deve ficar entre −5% e +5%, inclusive, antes do arredondamento.

| Campanha | Ordem | S (tok/s) | R (tok/s) | A (tok/s) | S vs. R | A vs. R |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | S R A | 5.080,46 | 5.059,74 | 5.019,66 | +0,41% | -0,79% |
| 2 | S A R | 5.033,83 | 5.061,48 | 5.054,72 | -0,55% | -0,13% |
| 3 | R S A | 5.045,19 | 5.035,05 | 5.053,00 | +0,20% | +0,36% |
| 4 | R A S | 5.043,74 | 5.052,95 | 5.085,19 | -0,18% | +0,64% |
| 5 | A S R | 5.035,52 | 5.066,90 | 5.082,29 | -0,62% | +0,30% |
| 6 | A R S | 5.054,55 | 5.076,46 | 5.024,47 | -0,43% | -1,02% |

A margem prática foi fixada antes da execução. As seis entradas longas se repetem entre blocos, o sistema operacional pode manter caches e as partidas usam a mesma estação. A comparação orienta uma decisão nesta configuração. Ela não quantifica eventos raros nem estabelece um vencedor universal.

## Hardware e qualidade

Em 3.243 amostras, os picos foram de 74,45 °C e 192,75 W. Os mínimos disponíveis de RAM, compromisso e VRAM foram de 8.154, 5.740 e 1.327 MiB, respectivamente. Todas as partidas carregaram 11,77 GiB de especialistas na RAM e ativaram W8A8, INT8 fundido e MTP. Não houve reuso de prefixos nem leituras de arquivos de especialistas durante a geração.

Depois de cada sequência cronometrada, o motor precisava devolver exatamente 202 na compra, 85 na soma e 852 na consulta, com término normal. A versão 5 demonstra o formato inteiro com dois exemplos independentes antes de cada controle. A correção rejeita rótulos, explicações e Markdown. Os controles não avaliam a qualidade de textos longos.

## Séries anteriores mantidas separadas

O [benchmark da versão publicada](../../integration/rtx5070-prefill.pt-BR.md) usou outras entradas. Na série independente, a v2 passou em 15/18 controles. A [primeira execução v3](../../integration/rtx5070-synthetic-20261231.pt-BR.md) passou em 18/18. A nova campanha v3 passou em 17/18, com resposta divergente na soma da primeira partida. Apenas o hash da resposta estava disponível. A v4 registrou os IDs de resposta e passou em 15/18. Três compras devolveram `**202**`. As duas tentativas de repetição pararam após a primeira campanha. Todas as partidas da v5 são novas. As listas de tokens de aquecimento e medição continuam idênticas. As tabelas excluem taxas anteriores, simuladas ou estimadas.

## Auditoria sem GPU

O [plano](design.json) fixa ordem, modelo, motor, executor e carga. Cruze [partidas](starts.csv), [todos os 1.008 pedidos](requests.csv) e [telemetria](telemetry.csv) por campanha, posição e política. Cada registro DONE nativo traz os tempos de leitura e geração. A telemetria usa tempo relativo por processo. Identificadores da placa e caminhos locais foram omitidos.

```sh
python -B -m unittest discover -s scripts/muse-rtx5070/qwen -p test_prefill_replication.py
```
