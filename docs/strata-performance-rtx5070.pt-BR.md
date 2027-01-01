# Desempenho do Strata no MLX Pilot

[English](strata-performance-rtx5070.md) · [Benchmark independente de prefill CUDA](integration/rtx5070-synthetic.pt-BR.md)

## Ambiente e diagnóstico

As medições locais usam RTX 5070 de 12 GB, driver NVIDIA 621.01, PCIe 4 ×16, Windows x64, Strata `v0.2.29`, Control `0.1.78` e `strata-q4-lite 0.1.77` para CUDA 13. O MLX Pilot é `0.1.2`, com Tauri `2.10.2` e WebView2 `158.0.4370.61`. O Python incluído no Control é `3.12.15`. O modelo é o Qwen4 35B A3B Compact com PLE Q4, KV `int8`, uma vaga de inferência e visão desativada. O benchmark de referência do fabricante usa o engine `0.1.75.1` e publica 112 tokens/s de decode no Compact e 1.981 tokens/s de prefill para um prompt de 16K. [Referência do fabricante](https://github.com/Niko1221/Strata/releases/tag/v0.2.28)

| Máquina | Configuração | Validação deste relatório |
| --- | --- | --- |
| PC Windows x64 | Core i5-11400F, 32 GB de RAM e RTX 5070 de 12 GB | Perfil e inferência CUDA medidos na RTX 5070. |
| Mac mini M4 ARM64 | 24 GB de memória unificada | Metal documentado pelo upstream. Sem medições locais neste Mac. |

Antes do fechamento do jogo, a GPU tinha cerca de 554 MiB livres com o Strata carregado. O log do engine indicou `VirtualLock` com erro 1455 depois de fixar 7.168 dos 10.986 MiB do PLE. Nesse estado, o engine lia do disco as linhas do PLE que não ficaram fixadas em RAM. Após o fechamento do jogo e antes de iniciar o modelo, havia aproximadamente 10.296 MiB de VRAM livres. Na nova carga do mesmo modelo, o engine fixou o PLE inteiro, cerca de 10,7 GiB, em RAM.

Na execução direta a 4K, o engine registrou 8.346 especialistas em VRAM (6,73 GiB), 1.894 especialistas fixados na memória do host (1,27 GiB), 2,11 GiB para o trunk e aproximadamente 0,08 GiB de KV distribuídos em 40 pools. CUDA ficou ativo. A distribuição híbrida é prevista para essa capacidade. Os logs citados quantificam residência, mas o modo WDDM não forneceu consumo de VRAM por processo e a amostra não atribui uma taxa de acerto de especialistas. O Ollama estava aberto com zero modelos listados e zero carregados. [Configuração PLE e KV do upstream](https://github.com/Niko1221/Strata/blob/v0.2.29/docs/QWEN4_35B.md)

## Configuração aplicada

O MLX Pilot antes forçava `--mtp off` e `--loop off` para o Qwen4. A configuração atual pede `--mtp auto`, deixa o Loop no padrão do Control e conserva a preferência pelo PLE Q4 existente. O Control escolhe o backend e decide se o rascunhador cabe na memória disponível. O runtime mantém visão desativada, esforço de raciocínio desligado para este perfil e uma vaga. O contexto continua selecionável pela interface. O status do MLX Pilot informa o contexto validado e as escolhas de KV, PLE e drafting no perfil gerado, enquanto `draft_tokens` e `accepted_draft_tokens` dependem da telemetria do pedido. DFlash2 é uma opção distinta do upstream para NVIDIA compatível e ficou fora da comparação. [Notas e drafters da versão fixada](https://github.com/Niko1221/Strata/releases/tag/v0.2.29)

O perfil da execução direta A selecionou `component:strata-q4-lite/strata-q4-lite`, PLE Q4, `--max-ctx 4096`, `--kv int8`, esforço desligado e drafting desligado, sem sidecar MTP. O comando efetivo em `A-baseline-4096/engine.log` confirmou o binário Windows CUDA 13 `0.1.77` e acrescentou `--serve --vram-reserve 1536 --ram-reserve-mib 6530`. As reservas vieram do Control, pois o arquivo `run-profile.json` da execução A não as continha. O marcador `ram-budget-0217.done` registra o tratamento da reserva de memória e não demonstra uma calibração de desempenho.

- **Reserva de memória.** O parâmetro explícito de VRAM prevalece sobre o padrão WDDM. Para um pacote `.strata` em uma NVIDIA de vídeo com WDDM, o Control injeta `--vram-reserve 1536` quando o parâmetro não foi definido. Esse padrão não é aplicado a Metal, Linux, AMD ou a uma placa TCC. Na RAM do host, a reserva positiva especificada pelo usuário prevalece. Sem esse valor, o perfil `performance` reserva 2.048 MiB e o perfil `work`, também usado quando não há escolha, reserva 20% da RAM física nos engines compatíveis. [Implementação das reservas](https://github.com/Niko1221/Strata/blob/v0.2.29/terminal/strata_control/qwen4_family.py)
- **Escolha do PLE.** Um `--ple` explícito prevalece. Na decisão automática, o upstream escolhe Q8 numa GPU discreta apenas quando a RAM comporta a tabela, os especialistas que saem da VRAM e as reservas do sistema. Na GPU integrada também entram na conta o pool de memória, contexto e buffers. No caminho Metal de um pacote `.strata`, o upstream seleciona Q4 e lê a tabela do disco. A RTX 5070 desta rodada usou o arquivo Q4 já existente, que coube integralmente em RAM com o jogo fechado. [Regra de dimensionamento do upstream](https://github.com/Niko1221/Strata/blob/v0.2.29/terminal/strata_control/qwen4_fit.py)
- **Ajuste e calibração.** `strata launch --tune` aceita `quick`, `thorough` e `skip`. O Control reutiliza um resultado salvo para as mesmas escolhas no mesmo computador e `--retune` solicita nova medição. O MLX Pilot delega os padrões ao Control. A execução A não registrou a realização de novo ajuste nem a reutilização de um perfil de desempenho medido. O ranking dos especialistas observável no log é o perfil STRP, com efeito distinto da calibração da máquina. [Guia da configuração de tuning](https://github.com/Niko1221/Strata/blob/v0.2.29/docs/TERMINAL_LAUNCH.md)

## Métricas e saúde

- `prompt_tokens`, `completion_tokens`, `total_tokens` e `reasoning_tokens` usam as contagens publicadas pelo Strata. `cached_prompt_tokens` é relatado separadamente quando o backend o fornece.
- `prompt_tps`, `prefill_duration_ms`, `generation_tps` e `decode_duration_ms` preservam o relógio nativo do pedido. O rodapé mostra `generation_tps` como velocidade de decode.
- `time_to_first_token_ms` mede do início do encaminhamento no daemon até o primeiro delta observável de texto ou raciocínio. `latency_ms` cobre o pedido até seu encerramento no daemon. `end_to_end_tps` usa os tokens de saída informados e o tempo integral do pedido.
- `profile_prepare_duration_ms` mede a preparação do perfil. `model_load_duration_ms` mede do lançamento do processo de serving até a prontidão autenticada. Esses tempos são publicados no estado do runtime e ficam fora do decode.
- A janela principal mostra a saúde global. O seletor mostra o estado do backend escolhido e os detalhes conservam os alertas individuais.

## Método comparativo

A consulta o Control oficial diretamente. B usa os valores nativos registrados pelo engine gerenciado para o mesmo pedido recebido por C. C cronometra a API do MLX Pilot, com a mesma temperatura, limite e entrada de A. D percorre a janela Tauri com a mesma entrada e com a busca web desligada. A velocidade nativa de B permite separar o custo de inferência do tempo observado no cliente de C ou D.

O estado quente significa que o engine já está carregado. As amostras locais a 4K usaram entradas de 92, 3.405 ou 1.869 tokens com saídas de 512 ou 2.048 tokens. O prompt, a quantização, a temperatura zero e os limites de geração são reproduzíveis pelas amostras do benchmark. No teste Tauri, o WebView executou o chat normalmente. A automação alterou somente os parâmetros de amostragem do pedido de teste para corresponder a A e C, pois o chat comum usa temperatura 0,2 e não expõe um limite de tokens.

## Resultados locais

Cada célula de decode é a mediana em tokens/s, seguida pelo número de amostras com o limite de saída atingido. As rodadas diretas e a do processo gerenciado começaram com rankings de especialistas diferentes.

| Contexto | Entrada | Saída | A inicial | A repetido | B pelo daemon | D na janela |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 4K | 92 | 512 | 117,3 (3) | 108,5 (3) | 99,7 (3) | 100,9 (3) |
| 4K | 3.405 | 512 | 106,0 (3) | 111,6 (3) | 99,8 (3) | 100,7 (3) |
| 4K | 1.869 | 2.048 | 109,6 (3) | — | 97,6 (3) | 99,2 (3) |
| 8K | 7.501 | 512 | 110,4 (3) | — | 102,9 (3) | 102,1 (3) |
| 8K | 5.965 | 2.048 | 105,3 (3) | — | 102,4 (3) | 101,8 (3) |
| 16K | 15.693 | 512 | 104,3 (3) | — | 100,2 (3) | 103,4 (3) |
| 16K | 14.157 | 2.048 | 106,8 (2) | — | 99,6 (3) | 102,5 (3) |
| 32K | 32.077 | 512 | 113,3 (3) | — | 100,3 (3) | 101,0 (3) |
| 32K | 30.541 | 2.048 | 112,2 (3) | — | 100,7 (3) | 100,7 (3) |

| Contexto | Entrada | Saída | TTFT C (ms) | Prefill B (ms) | Decode B (s) | E2E C (s) | E2E D no DOM (s) | Resíduo C (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 4K | 92 | 512 | 86 | 79,1 | 5,136 | 5,222 | — | 6,7 |
| 4K | 3.405 | 512 | 1.456 | 1.431,3 | 5,131 | 6,567 | — | 12,4 |
| 4K | 1.869 | 2.048 | 841 | 834,9 | 20,993 | 21,835 | 21,364 | 6,7 |
| 8K | 7.501 | 512 | 2.983 | 2.975,1 | 4,975 | 7,958 | 8,044 | 8,4 |
| 8K | 5.965 | 2.048 | 2.442 | 2.435,4 | 19,993 | 22,371 | 22,548 | 7,1 |
| 16K | 15.693 | 512 | 6.297 | 6.271,0 | 5,109 | 11,437 | 11,235 | 26,2 |
| 16K | 14.157 | 2.048 | 5.673 | 5.648,0 | 20,570 | 26,203 | 25,703 | 25,3 |
| 32K | 32.077 | 512 | 12.618 | 12.563,2 | 5,103 | 17,730 | 17,674 | 50,3 |
| 32K | 30.541 | 2.048 | 12.083 | 12.031,8 | 20,343 | 32,426 | 32,412 | 52,3 |

Nas duas amostras de 2.048 tokens que registraram o instante final dentro do DOM, o rodapé ficou pronto em 21,193 s e 21,535 s, entre 9 e 10 ms após a duração reportada pelo daemon. O resíduo de C é o tempo integral do cliente menos prefill e decode nativos e inclui SDK, fila, transporte e encaminhamento. Em 4K, o resíduo observado foi de 7 a 12 ms nas medianas.

A preparação de perfil gerenciado a 4K levou 9,561 s e o processo ficou pronto 28,870 s após o lançamento. A primeira carga de A levou 27,499 s até a prontidão. São observações de carga separadas das repetições com o engine carregado. A e B usaram exatamente o mesmo binário e argumentos de modelo, com CUDA ativo e PLE residente em RAM. O ranking inicial de especialistas tinha 479 tokens em A e 28.865 em B. A repetição direta a 4K reproduziu as mesmas respostas de 512 tokens, segundo o hash da saída, e os mesmos totais de especialistas em VRAM e RAM. O Control ainda carregou o ranking compartilhado de 28.942 tokens. Essa diferença mantém em aberto a comparação sustentada A/B sob condições equivalentes. O custo observado dentro da camada HTTP e do DOM ficou abaixo de 5% nos pedidos concluídos.

A faixa inicialmente observada no MLX Pilot com o jogo aberto foi de 9,5 a 13,4 tokens/s. Com espaço em RAM para manter o PLE, a janela sustentou medianas de 99,2 a 100,9 tokens/s em 4K. Esse ganho observado ocorreu após a mudança da carga da máquina. Os conjuntos do fabricante são referência externa.

## Continuação em 8K, 16K e 32K

Cada combinação teve três repetições finalizadas na API e na janela Tauri. Em 16K, a janela registrou uma falha de conexão durante uma troca de conversa automatizada. A tentativa foi descartada e repetida. Os prompts foram os mesmos em todas as camadas, com temperatura zero e o mesmo limite de saída.

O tempo entre o envio HTTP e a conclusão, descontados prefill e decode nativos, ficou entre 7,1 e 52,3 ms nas medianas. Na janela, o rodapé ficou entre 13,3 e 48,0 ms depois da duração medida pelo daemon. Os contextos maiores aumentaram o prefill e o tempo até o primeiro token, enquanto o decode ficou perto de 100 tokens/s.

| Contexto | Preparação do perfil | Processo até prontidão |
| --- | ---: | ---: |
| 8K | 8,324 s | 40,312 s |
| 16K | 7,957 s | 24,358 s |
| 32K | 7,824 s | 25,147 s |

O CUDA 13 continuou ativo com PLE Q4 em RAM (10,7 GiB). O runtime manteve entre 6,64 e 6,68 GiB de especialistas em VRAM e entre 1,32 e 1,36 GiB fixados na RAM do host. Em 32K, a reserva de KV virtual subiu para 0,35 GiB em 40 pools.

O Control oficial em 32K levou 22,185 s até a prontidão. Sua mediana de decode foi de 113,3 tokens/s com 512 tokens gerados e 112,2 tokens/s com 2.048. O daemon reportou 100,3 e 100,7 tokens/s pelo relógio nativo do engine. A diferença nativa de 10,2% a 11,5% apareceu antes do transporte HTTP. O processo gerenciado e o direto iniciaram com rankings de 28.987 e 28.982 tokens e 8.321 e 8.315 especialistas em VRAM, respectivamente. As duas execuções usaram os mesmos pesos, classe de engine, amostragem e reserva de KV. O custo da integração HTTP e da renderização ficou abaixo de 5% nas amostras, enquanto a diferença de decode nativo A/B em 32K permanece acima da meta.

## MTP em 8K

O Control recebeu o artefato oficial de rascunho em um catálogo de teste separado e ativou `mtp_auto`. O comando real do engine incluiu `--mtp` e `--spec 2`. O engine registrou propostas e aceitações em todas as seis gerações.

| Saída | Sem MTP (tokens/s) | Com MTP (tokens/s) | Variação | Rascunhos aceitos |
| ---: | ---: | ---: | ---: | ---: |
| 512 | 102,9 | 60,3 | -41,4% | 215 / 440 (48,9%) |
| 2.048 | 102,4 | 66,5 | -35,1% | 942 / 1.722 (54,7%) |

A primeira carga com MTP levou 37,619 s para preparar o perfil e 31,203 s até a prontidão do processo. O catálogo de uso normal continuou com os arquivos originais e o modo automático do Strata.

## Validação e pendências

Após as correções, passaram 104 testes do daemon, 63 testes do desktop, a verificação de formatação, Clippy com avisos como erros e o build de release Tauri no Windows. O benchmark de 16K na execução direta com 2.048 tokens tem duas amostras. A calibração dos especialistas variou entre partidas. O MTP foi medido somente em 8K. Sem hardware Metal disponível para esta rodada.

## Verificação com o ranking de especialistas idêntico em 32K

O mesmo arquivo inicial de ranking foi copiado para dois catálogos isolados. O SHA-256 `95b784e228636a86a8af3e07d07ad69db8a78694bfcc3bac9b8981f975c91555` foi verificado em ambas as partidas, antes e depois da prontidão. CUDA 13, engine `0.1.77`, KV `int8`, PLE Q4 em RAM e os argumentos de contexto e reservas foram iguais. O prompt teve 32.077 tokens e todas as amostras incluídas geraram 512. A saída foi idêntica byte a byte. O engine direto e o gerenciado iniciaram com 8.270 e 8.265 especialistas em VRAM, ambos ocupando 6,64 GiB.

| Processo do Strata | Estado da janela | Decode nativo mediano | Amostras |
| --- | --- | ---: | ---: |
| Direto | Janela fechada | 109,5 tokens/s | 3 |
| Direto | MLX Pilot aberto com o fundo animado | 98,6 tokens/s | 2 |
| Direto | MLX Pilot aberto com renderização por software para diagnóstico | 105,2 tokens/s | 2 |
| Gerenciado | Fundo animado | 98,3 tokens/s | 3 |
| Gerenciado | Fundo estático aplicado durante o teste | 100,8 tokens/s | 3 |
| Gerenciado | Janela minimizada | 101,2 tokens/s | 2 |

O ensaio direto alternou os estados da janela mantendo o mesmo processo do Strata e o mesmo caminho HTTP. Abrir a janela reproduziu a queda durante o decode, sem passar pelo proxy do MLX Pilot. No processo gerenciado, a alternância do fundo e a minimização recuperaram parte da diferença. A correção tornou estáticos o fundo e o indicador de conexão ocioso. O canvas do fundo ainda é redesenhado ao redimensionar a janela. O teste automatizado verifica que ele deixou de agendar frames contínuos.

A renderização por software serviu para isolar a disputa entre o WebView2 e a inferência. A aceleração normal do WebView2 permanece habilitada. Permanece uma diferença residual na medição controlada. A intervenção de fundo estático foi validada no mesmo processo pela janela instrumentada e as 64 verificações do desktop passaram. [Orientação de desempenho do WebView2](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/performance)

A partir da versão 0.1.3, as animações de fundo e de conexão voltaram por preferência visual. As medições acima registram o experimento com o fundo estático.
