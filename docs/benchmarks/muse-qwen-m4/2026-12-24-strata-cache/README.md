# Cache de especialistas do Strata no M4 em 24/12/2026

**O cache adaptativo preservou as respostas nos 53 pedidos em ambas as rodadas.** Com a mesma margem para a arena, o cache inicial caiu de 94 para 60 especialistas. As partidas ficaram em torno de 6,4 s nos dois perfis. Não há evidência de vantagem de partida sobre o manual de 64.

O orçamento inicial do adaptativo foi de 73.220.096 bytes (41 unidades) contra 114.294.784 bytes (64 unidades) no manual, redução de 35,9%. Os logs arredondaram o uso efetivo para 0,07 e 0,11 GiB. As arenas posteriores ocuparam 7,24 e 7,15 GB, respectivamente. A redução inicial de bytes não se traduz em economia permanente desse tamanho.

## Q3_K sem MTP em duas rodadas de 53 pedidos por perfil

| Ordem | Cache inicial | API pronta (s) | Aquecimento interno (s) | Aumento máximo de swap (MiB) | Curtas (tok/s) | Longas (tok/s) | 49 novas (tok/s) | 52 medidas (s) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| A1 | Adaptativo | 6,579 | 2,601 | 0 | 20,9 | 19,4 | 20,9 | 396,22 |
| A2 | Manual 64 | 6,092 | 2,500 | 0 | 20,9 | 19,3 | 20,9 | 396,30 |
| B1 | Manual 64 | 6,583 | 2,515 | 0 | 20,9 | 19,4 | 20,9 | 395,63 |
| B2 | Adaptativo | 6,397 | 2,449 | 1.444,31 | 21,0 | 19,5 | 18,1 | 472,78 |

A mediana dos dois tempos até a API pronta foi de 6,488 s no adaptativo e 6,338 s no manual. O sinal da diferença se inverteu entre A e B. O nível de swap na API pronta foi igual ao inicial nas quatro partidas.

**A última bateria sofreu pressão de memória durante a inferência.** O primeiro alerta do macOS ocorreu 93,8 s após iniciar o monitor. O swap superou o valor inicial após 232,9 s. Começou em 4.116,31 MiB, atingiu 5.560,62 MiB e terminou em 5.264,56 MiB. Houve 388 amostras em alerta e 93 normais. Nas outras três baterias, todas as amostras foram normais e o sistema não escreveu páginas em swap durante o monitoramento. As duas partidas adaptativas pediram exatamente o mesmo orçamento. A telemetria não permite isolar a causa da desaceleração. Uma decisão tomada na partida não acompanha mudanças futuras na carga da máquina.

Verificamos os 212 pedidos por ID, prompt, limite, resposta byte a byte e SHA-256, inclusive os aquecimentos. Os quatro conjuntos coincidiram entre si e com o [controle manual de 20/12](../2026-12-20-qwen4/resultados.jsonl). As respostas brutas permanecem no laboratório. Os [resultados por pedido](comparacao.json) registram apenas os identificadores da bateria, hashes e métricas.

## Sondas curtas e aquecimento

| Ordem | Perfil | Pedido → posições efetivas | API pronta (s) | Aquecimento interno (s) | Curtas (tok/s) | Aumento máximo de swap (MiB) |
|---|---|---:|---:|---:|---:|---:|
| A1 | Manual | 64 → 94 | 19,265 | 14,107 | 21,05 | 0 |
| A2 | Adaptativo | 39 → 57 | 5,930 | 2,408 | 21,10 | 0 |
| B1 | Adaptativo | 40 → 59 | 6,397 | 2,444 | 21,05 | 0 |
| B2 | Manual | 64 → 94 | 5,767 | 2,322 | 21,05 | 0 |

As quatro sondas deram as mesmas respostas nos quatro pedidos. A primeira partida manual incluiu um aquecimento excepcionalmente demorado. As outras três ficaram próximas e o tempo de preenchimento do cache inicial arredondou para 0,0 s em todos os casos. A diferença da primeira sonda não mede isoladamente o custo do cache.

## Política automática sem a margem do experimento

Na [sonda independente](automatico.json), a RAM disponível na leitura do planejador foi de 11,60 GB. O MLX-Pilot pediu 8 unidades, o motor encaixou 13 posições em 0,01 GiB e confirmou a reserva automática de 15 GB para o sistema. A arena ficou em 3,01 GB. A API ficou pronta em 7,593 s, com aumento máximo de swap de 0 MiB e quatro respostas idênticas às de 20/12. A mediana das duas entradas curtas foi de 11,9 tok/s. Uma arena pequena pode reduzir bastante a velocidade. A carga de memória, a margem e o tamanho da arena mudaram juntos nesta sonda, que ficou fora da comparação controlada.

### Partida completa pelo daemon

O [teste de integração](daemon.json) usou um catálogo isolado com os dois GGUF, sem Control instalado inicialmente. O pedido de partida levou 132,792 s ao todo, incluindo instalação e verificação. O preparo do perfil ocupou 78,326 s e o tempo do lançamento até a API autenticada foi de 27,884 s, incluindo 12,692 s de aquecimento interno. O perfil persistente manteve `--expert-cache auto`. A cópia temporária pediu 8 unidades e 17 GB para o sistema, com 9,13 GB disponíveis na leitura do planejador. O log confirmou 13 posições, 0,01 GiB de cache inicial e a margem solicitada. O Control pediu prefill de 4.096 e o motor usou blocos de 1.024.

A janela calculou um orçamento de 1,8 GB para a arena nessa partida. O [piso de 576 posições por classe](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/window.cpp#L2107-L2117) resultou em 2.304 posições e 3,01 GB efetivos. A estimativa do planejador inicial não garante o tamanho efetivo da arena nem elimina pressão futura.

O daemon confirmou MTP desligado e orçamento inicial respeitado. A geração de aquecimento e as cinco repetições tiveram a mesma resposta. A mediana informada foi de 11,1 tok/s nas cinco repetições. A pressão permaneceu normal e o swap ficou abaixo ou no nível inicial de 5.264,56 MiB. Esse ensaio usa uma pergunta repetida e inclui preparo inicial. Ele está separado das comparações com o cliente da PR.

## Como medimos

Usamos o Mac mini M4 com 24 GiB, macOS 26.7.3, Strata v0.2.32 oficial, Control 0.1.82 e motor Metal 0.1.81 `q4_lite`. Os hashes do Q3_K, da PLE Q8_0 e do tronco de 16.127.950.144 bytes coincidiram com os [artefatos de 20/12](../2026-12-20-qwen4/strata.md). O índice real registrou 12.635.340.800 bytes em especialistas. O maior bloco alinhado tem 1.785.856 bytes. O ensaio usa a proteção do MLX-Pilot com o binário oficial. A correção candidata do motor upstream ficou fora das medições.

As partidas usaram uma sequência, contexto de 4.096 tokens, prefill de 1.024, temperatura zero, raciocínio desligado, PLE em `direct`, cache de conversa em zero e reserva nominal de 512 MiB. O comando e o log confirmaram a ausência de MTP. A busca por sufixos do próprio motor continuou habilitada. O cliente Rust, o log do motor e as métricas do Control conferem em cada pedido.

Medimos do início do processo até `/health` informar o modelo carregado. Esse intervalo inclui o aquecimento interno do motor. Os pesos já estavam preparados e verificados. Cada partida usou um processo novo. O cache de arquivos e o de compilação do sistema continuaram ativos. Para velocidade, descartamos a primeira requisição de cada partida. A mediana das 49 entradas novas exclui ainda três repetições. A coluna de duração soma os tempos de ponta a ponta dos 52 pedidos medidos. Os hashes incluem todos os 53. Os testes de resposta comparam a saída completa, inclusive espaços, por identificador. Eles medem equivalência com o controle e não atestam a correção do conteúdo.

O monitor Rust acompanhou o processo Metal com `--serve` aproximadamente uma vez por segundo. O aumento de swap é o maior valor amostrado acima do nível anterior à partida, limitado a zero quando o nível cai. O relatório também guarda os níveis de início, API pronta e fim, as páginas transferidas e a contagem de amostras por pressão do macOS. Swap e leituras do SSD são contadores da máquina inteira.

## Por que a comparação usa a mesma margem para a arena

Antes da comparação, duas tentativas com 64 e a margem original de 7 GB chegaram a pressão crítica durante a criação da arena Metal. O monitor interrompeu as duas com código 42 antes de qualquer resposta. Em ambas, o cache inicial já respeitava o pedido e usou 94 posições em 0,11 GiB. Uma partiu com 2.597,50 MiB de swap e terminou com 3.746,19 MiB. A seguinte começou com 3.746,19 MiB e terminou com 4.124,31 MiB. As tentativas interrompidas ficaram fora das medianas.

Nos dois perfis do ensaio controlado reservamos 10 GB decimais para o sistema com `STRATA_METAL_KEEP_FREE_GB`. Essa opção limita o total que a janela pode ocupar. O Strata dimensiona a arena a partir desse limite, das alocações anteriores e da PLE. A margem igual permite comparar os orçamentos iniciais sem misturar duas políticas de residência. O resultado vale para essa margem e para o estado da máquina durante as partidas. O tamanho da arena e a velocidade podem mudar em relação à [série de 20/12](../2026-12-20-qwen4/strata.md).

O pedido numérico do Strata compra o número indicado de blocos do maior tamanho. Um perfil com blocos menores pode preencher mais posições sem ultrapassar o orçamento. O planejador usa os bytes reais do índice, a memória disponível e a estimativa da janela. A estimativa desconta uma margem de partida e a arena observada é recalculada mais tarde pelo motor. São medidas de fases diferentes.

## Reprodução e conferência

O [roteiro do M4](../../../strata-metal-cache.md) inclui os comandos de instalação, preparo, execução e extração com o mesmo código Rust do daemon. Para reproduzir exatamente a ordem física, execute primeiro as quatro sondas com `keep10`, depois as quatro baterias completas e por último a sonda `guarded:probe:native`. A sonda avulsa foi executada após a inclusão da regra automática de margem. O cálculo do cache inicial foi preservado e tem um teste de regressão que reproduz as cinco leituras de RAM observadas.

Para conferir as duas tabelas de medições e os hashes publicados contra o controle de 20/12 em uma cópia da PR, rode a partir da raiz do repositório. Esse teste dispensa pesos e não executa inferência.

```sh
python3 -B docs/benchmarks/muse-qwen-m4/2026-12-24-strata-cache/verify.py
```

A saída esperada é `OK: 9 runs, 232 requests including warmups`. O verificador usa os hashes publicados. Na máquina de medição também comparamos diretamente os textos completos aos registros privados e passamos as oito execuções pareadas pelo validador Rust `compare-muse --validate-replay`.
