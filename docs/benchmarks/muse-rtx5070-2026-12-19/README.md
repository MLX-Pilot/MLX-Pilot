# Muse Glimmer 1.5 e Qwen4 na RTX 5070

Medições locais de 19/12/2026 em Windows x64, i5-11400F, 32 GiB de RAM e RTX 5070 de 12 GB. O [relatório do Q4 e Qwen4](../../muse-glimmer-vs-qwen4-rtx5070.md) descreve a calibração. O [relatório dos IQ2](../../muse-glimmer-vram-moe-rtx5070.md) compara as quantizações e analisa a divisão do primeiro FFN. O [ensaio posterior com roteamento nas 52 camadas](../../muse-moe-rtx5070.md) tem outra bateria.

## Comparação principal

Sete séries com um aquecimento e 24 pedidos cada. As taxas abaixo são medianas de decode em tokens/s sobre cinco entradas curtas e cinco longas, com limite de 128 tokens. O placar estrito usa nove tarefas verificáveis e três listas de dez produtos.

| Série | Perfil | Curta | Longa | Verificáveis | Listas JSON |
|---|---|---:|---:|---:|---:|
| `qwen-main` | Qwen4 Q3_K, MTP 3, raciocínio desligado | 119,80 | 121,90 | 2/9 | 3/3 |
| `qwen-low` | Qwen4 Q3_K, MTP 3, raciocínio baixo | 130,60 | 152,80 | 4/9 | 3/3 |
| `muse-main` | Muse Q4_K_XL com DFlash2 | 8,05 | 6,36 | 9/9 | 3/3 |
| `xs-main` | Muse IQ2_XS, KV F16 | 27,62 | 12,99 | 9/9 | 3/3 |
| `xs8-main` | Muse IQ2_XS, KV Q8 e lotes menores | 44,86 | 43,44 | 9/9 | 3/3 |
| `xxs-main` | Muse IQ2_XXS, KV F16 | 47,63 | 46,30 | 9/9 | 3/3 |
| `xxs-launch-main` | IQ2_XXS recarregado pelo lançador | 47,69 | 46,33 | 9/9 | 3/3 |

As taxas incluem raciocínio. Em `qwen-low` nenhuma das cinco entradas longas apresentou texto visível antes do limite. O teste `xxs-launch-visible` ampliou a saída para 512 tokens nas mesmas cinco entradas, alcançando cinco saídas visíveis. O tempo até o primeiro token pode diferir do tempo até o primeiro conteúdo visível.

## Dados e unidades

- [Plano](plan.json) com os identificadores, hashes SHA-256 dos prompts e limites da bateria principal. [Perfis](profiles.json) com os parâmetros de execução e os trechos de alocação do llama.cpp. [Pesos](weights.json) com revisão, tamanho em bytes e SHA-256 dos arquivos Muse.
- [Resultados por pedido](runs/) exportados dos arquivos locais `results.jsonl`. Cada linha representa uma requisição. Tempos em segundos, taxas em tokens/s. `answer_sha256` é o hash do texto visível em UTF-8. `reason_chars` conta caracteres do raciocínio separado. `ok` indica o resultado do validador estrito, com valor nulo para tarefas sem correção automática. `drafts` e `accepted` contam propostas e aceitações. Os textos de entrada e saída, caminhos locais, identificadores de processo e portas foram omitidos.
- [Grupos](groups.jsonl) e [totais](totals.jsonl) recalculados com `stats.ps1` a partir das séries locais. `N` exclui o aquecimento. `decode`, `prefill` e `e2e` são medianas em tokens/s. `ttft`, `visible`, `total` e `start` estão em milissegundos. `visible` considera somente respostas com texto. `shown` conta essas respostas. `accepted` soma aceitos/propostos. `rss`, `private`, `free` e `gpu` são picos de memória residente, privada comprometida, mínimo de RAM disponível e pico de VRAM da placa em MiB, calculados para a série inteira.
- [Recursos](resources.jsonl) e [amostras](samples/) incluem aquecimento. As séries de RAM e GPU têm relógios próprios. O tempo da GPU começa na primeira leitura e o da RAM no início do monitoramento. Campos vazios indicam ausência de medição. Potência em watts, temperatura em °C e tráfego PCIe em MB/s na placa inteira. A mediana convencional de recepção em `xs-main` é 11.068,5 MB/s, média dos valores centrais 11.008 e 11.129 nas 48 amostras.
- [Fidelidade](fidelity/) contém os resultados filtrados de `llama-perplexity` b13514. O corpus de texto e código tem SHA-256 `de091ec6459e8754e13925d4399df9ab6da107e5f72ff25da4486c3ad6b0db34`. São oito blocos de 512 tokens e 2.040 previsões comparadas. A perplexidade pareada de referência é 5,362820. A passagem inicial de gravação apresentou 5,3723.
- [Primeiro FFN](layer/measured.txt) registra o inventário do Q4, a estimativa de custo de clonagem e os erros por token. Os dois arquivos de saída originais foram idênticos byte a byte. As medianas de erro L2 foram recalculadas para as oito estratégias em 16 posições de teste.

## Verificações offline

Foram conferidos 236 fluxos em 21 séries, incluindo 21 aquecimentos. Cada fluxo tinha motivo de término, contagens de tokens consistentes, cache de entrada zerado e vazão de ponta a ponta compatível com tokens gerados divididos pelo tempo total. As sete séries principais coincidem em todos os 25 pares de hash e limite. As demais incluem triagens, diagnósticos e o teste de saída longa. Não agregue todas as séries em uma média por modelo.

Os resultados recalculados coincidiram com as tabelas originais `medianas.csv`, `grupos.csv` e as 42 linhas de `small/metrics.json`. Os picos de RAM residente e VRAM conferem com as amostras das 21 séries. A exportação não repetiu a inferência.

A comparação com o plano original de 23 pedidos do Mac mini M4, commit `a61be88`, encontrou oito pares de hash e limite comuns, `short-0` a `short-4` e `long-0` a `long-2`. O aquecimento usa o mesmo texto com limites diferentes, 48 tokens no Windows e 64 no Mac. As questões pontuadas, listas JSON e número de entradas longas diferem. Para replicar esta bateria, confira o plano inteiro antes da primeira medição.
