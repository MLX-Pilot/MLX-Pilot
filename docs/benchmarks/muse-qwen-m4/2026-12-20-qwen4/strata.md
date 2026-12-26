# Qwen4 GSQ-RCO no Strata Metal

**O M4 precisa ler parte dos pesos sob demanda.** Os dois arquivos de entrada do Q3_K somam 35,74 GiB e os do Q3_K_XXS somam 33,73 GiB. A RAM física de 24 GiB é compartilhada entre o macOS, os processos e a GPU. O Strata consegue ler a tabela de n-gramas no SSD e trazer especialistas conforme o roteamento. Esses dois mecanismos são independentes. Uma carga bem-sucedida ainda precisa passar pelo teste de latência e pressão de memória.

## O que se compara com a RTX 5070

Os arquivos correspondem à [revisão pública da ISTA-DASLab](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF/tree/fb2076cf859b596140ca665b2f51b4d5ed91568d) e aos [identificadores do Control 0.1.82](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/strata_control/qwen4_family.py#L1522-L1535). O [manifesto da rodada](manifest.json) registra os nomes e SHA-256 completos. A [nota da versão 0.2.32](https://github.com/Niko1221/Strata/releases/tag/v0.2.32) traz 38,4 e 36,2 GB decimais. Os números publicados ali são de outro hardware, incluindo um M5 Max. A própria nota identifica um arquivo preliminar do XXS em parte das medições.

| Variante | Primeiro GGUF em bytes | PLE Q8_0 em bytes | Total em GiB |
|---|---:|---:|---:|
| GSQ-RCO Q3_K | 16.614.736.160 | 21.760.487.616 | 35,74 |
| GSQ-RCO Q3_K_XXS | 14.460.526.880 | 21.760.487.616 | 33,73 |

O [preparador oficial](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/setup.py#L12188-L12211) separa o tronco de 40 blocos, deixa de fora o bloco 40 do MTP, desdobra projeções fundidas e indexa os especialistas. [`iq_pack.py --compat-bf16`](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/tools/iq_pack.py#L650-L662) pode arredondar pequenas projeções para BF16. Os especialistas mantêm a quantização de origem. Para Q3_K também se confere a referência enviada pela RTX para o tronco de 16.127.950.144 bytes, SHA-256 `d99f55483b2c389f3b8be7426bfea8d41e79f9e037f162d143d1db525e496538`. Essa é uma segunda verificação, posterior à dos pesos de origem.

O [Control para Mac](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/strata_control/qwen4_family.py#L2375-L2389) exige o auxiliar separado de 375.226.368 bytes. A [conversão para Metal](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/tools/qwen4_mtp_strata_to_gguf.py#L1-L9) guarda os especialistas do auxiliar no arquivo original, referenciado pelo GGUF derivado. Mover o arquivo depois de converter quebra a referência. A [RTX](../../../strata-calibracao-qwen4.md) usou o MTP extraído do próprio GGUF. Os pesos principais podem ser iguais nos dois computadores e a sequência proposta pelo auxiliar ainda diferir.

## Preparação observada no M4

O Q3_K gerou **o mesmo tronco da RTX**, com o tamanho e o SHA-256 acima. O Q3_K_XXS gerou `trunk40-GSQ-RCO-Q3_K_XXS.gguf` de 13.973.740.864 bytes, SHA-256 `21a9f89d10930567a39b283eac61d224514705f933d719bdda5a80d36de9ad4b`. Os dois preparos terminaram com código zero e produziram o mesmo GGUF auxiliar neste laboratório. O [registro de preparo](preparo.json) contém as duas identificações e os tempos. O auxiliar incorpora o caminho do arquivo original, portanto seu hash pode mudar em outra pasta.

Nos dois casos, o log mostra 1.021 tensores no tronco, 320 separações e 31 tensores no GGUF do auxiliar. Das 321 conversões por pacote, 80 foram exatas e 241 envolveram arredondamento, com erro absoluto máximo informado de 0,0156. O preparo do Q3_K levou 106,952 s, incluindo validação dos pesos e da PLE, com uma transferência concorrente. O swap do sistema subiu 495,12 MiB. O XXS reaproveitou a validação da PLE, levou 24,168 s e manteve o swap em 4.252,12 MiB. As condições de partida impedem comparar esses tempos como medida da velocidade de conversão.

O índice `native_experts.txt` contabiliza 12.635.340.800 bytes de especialistas para o Q3_K e 10.548.674.560 para o XXS. A [seleção de oito dentre 256 por camada](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/include/strata/core/geometries/q4_lite.hpp#L18-L19) representa 394.854.400 e 329.646.080 bytes lógicos por token, respectivamente, numa passagem individual pelas 40 camadas. Isso reduz em 16,5% o volume lógico do XXS. Para estimar o tráfego físico, é preciso considerar os especialistas residentes, a reutilização entre tokens, as leituras antecipadas e o número de tokens verificados por janela. O [relatório de streaming](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/stream.cpp#L1014-L1036) separa esperas, acertos por byte e volume lido na decodificação quando esses contadores estão disponíveis.

Para reproduzir a conta, somar a coluna de bytes de cada especialista no índice produzido pelo Control.

```sh
for variante in gsq xxs
do
  awk '!/^#/ {layers++; bytes += $5} END {printf "%d %.0f %.0f\n", layers, bytes * 256, bytes * 8}' "strata-q/$variante/pack/native_experts.txt"
done
```

## Leitura de pesos e uso da memória

- **Tabela PLE.** A [geometria q4_lite](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/include/strata/core/geometries/q4_lite.hpp#L9-L24) tem largura 2.048. A [definição do formato](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/include/strata/kernels/ngram.hpp#L36-L55) dá 16 consultas de 128 valores por token. Em Q8_0 são 4 blocos de 34 bytes por linha, 2.176 bytes úteis por token. A leitura física depende de páginas, sobreposição e acertos do cache. O [padrão de 1.048.576 linhas](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/src/program/generate.cpp#L975-L980) representa 136 MiB de valores antes de índices e buffers.
- **Acesso ao SSD.** O modo `direct` usa [`F_NOCACHE` no macOS](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/src/platform/direct_file.cpp#L345-L352) e um [cache limitado por linhas](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/src/ngram/ple_reader.cpp#L36-L55). O modo `mmap` deixa as páginas sob gestão do sistema. O motor [evita promover automaticamente a tabela inteira à RAM no Mac](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/src/program/generate.cpp#L7155-L7175). O roteiro exclui `ram`, que tentaria trazer 20,27 GiB só de PLE.
- **Especialistas.** O [planejador do Control](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/strata_control/qwen4_fit.py#L380-L390) prevê uso do disco quando o conjunto excede a memória disponível. Separadamente, o [motor Metal](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/stream.cpp#L37-L51) compara pesos sem PLE mais 12 GiB de margem ao [limite de residência](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/arena_budget.h#L80-L98). Quando necessário, a [janela Metal](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/window.cpp#L869-L887) carrega a parte densa e transfere especialistas sob demanda. Para distinguir custos, registrar o modo de residência, leituras do SSD, tempo de PLE no prefill, pressão e swap. Uma baixa taxa de acertos nos especialistas pode dominar a latência mesmo com a PLE em cache.

### Por que o cache automático cresceu na partida

Na sonda `strata-gsq-probe-b` do Q3_K sem MTP, o log anunciou um limite automático de 1.500 posições para o Mac. Logo depois, o mesmo processo reservou **10.240 posições, 11,77 GiB**, e gastou 32,4 s preenchendo o cache. A janela Metal devolveu 14,07 GB de cópias de pesos acumuladas na inicialização, incluindo esse cache. O log distinguiu a carga de 899 tensores densos, 3,47 GB, da transferência de especialistas a partir do SSD. A arena efetiva da janela ocupou 11,31 GB em 8.890 posições, com 8.145 especialistas carregados de início. O limite anunciado pelo dispositivo foi de 19,1 GB.

Isso é reproduzível no código. A [seleção automática](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/src/program/generate.cpp#L10710-L10724) aplica o teto de 1.500 posições no Metal. Ao ajustar cada posição ao tamanho de seu especialista, o [cálculo seguinte](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/src/program/generate.cpp#L10984-L11018) volta a usar toda a memória livre em modo automático. Um valor explícito preserva o orçamento em bytes correspondente ao número pedido multiplicado pelo maior bloco. Quando os tamanhos variam, o número efetivo de posições pode superar o solicitado.

O script permite testar `--expert-cache 64` e `--expert-cache 1500` mantendo a arena Metal sob a política original. O parâmetro opcional `--prefill auto` constitui uma mudança separada.

## Sondas físicas do Q3_K

Estas são sondas curtas, separadas das rodadas de 53 pedidos. Cada partida teve um aquecimento descartado, duas entradas curtas com teto de 96 tokens e um pedido de JSON com teto de 160. Todas as saídas medidas atingiram o teto. As medianas de texto visível e geração usam apenas as duas entradas curtas. O prefill efetivo foi de 1.024, a PLE ficou ativa e a janela Metal registrou leitura de especialistas do SSD nas três partidas. Os hashes das três respostas medidas coincidiram entre os perfis. Nenhum pedido reutilizou tokens de entrada.

| Cache inicial solicitado | MTP | Partida até a API pronta | Cache efetivo | Arena Metal | Primeiro texto | Curtas em tok/s | JSON em tok/s |
|---|---|---:|---:|---:|---:|---:|---:|
| auto | desligado | 67,029 s | 10.240 posições | 11,31 GB | 1,282 s | 22,85 | 24,7 |
| 64 | desligado | 8,510 s | 94 posições | 9,95 GB | 1,369 s | 22,50 | 24,2 |
| 64 | ligado | 7,596 s | 94 posições | 9,54 GB | 1,349 s | 23,60 | 30,4 |

**A redução do cache inicial valeu principalmente pela memória.** No automático, o uso de swap do sistema passou de 3.628,69 para um pico de 8.907,25 MiB, com pressão de alerta. Nas duas sondas com orçamento explícito de 64, a pressão permaneceu normal e o pico não superou a leitura inicial. O cache de partida dessas duas sondas ocupou 0,11 GiB. Os valores absolutos de swap já eram diferentes na partida. A primeira carga também teve 17,763 s de aquecimento interno do motor, contra 3,548 s nas duas seguintes. Essas diferenças impedem atribuir ao cache todo o ganho de partida.

Com o mesmo orçamento de 64, MTP ganhou 4,9% nas curtas e 25,6% no único JSON. A comparação usa uma partida por perfil e serve apenas para selecionar candidatos. O motor confirmou um auxiliar com vocabulário de 106.299 tokens. Após o aquecimento, aceitou 172 de 282 propostas, das quais 19 de 27 vieram da busca de sufixos. A estimativa atribuível ao MTP é de **153/255, ou 60,0%**. As duas sondas sem MTP tiveram 36 de 57 propostas aceitas, todas de sufixos.

O [extrator](../../../../scripts/muse-rtx5070/mac/q53/strata_log.py) compara os contadores por pedido do cliente, do Control e do log. O [motor soma as propostas de sufixo ao total](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/src/program/generate.cpp#L27177-L27219). Para estimar o MTP, o extrator subtrai os contadores de sufixos e de continuações de busca quando há registro de que o auxiliar foi carregado. Sem propostas atribuíveis à camada, a taxa fica nula. Em [motores.json](motores.json), `requests` mantém o aquecimento, `measured` o exclui e `new` exclui também as repetições. As medidas de geração estão em [sondas.jsonl](sondas.jsonl) e a memória em [execucoes.json](execucoes.json).

As tentativas `strata-gsq-probe` e `strata-gsq-mtp-probe` foram interrompidas durante a partida e não geraram medições de inferência. Ficaram fora da tabela. O Control pode lançar [uma consulta curta de capacidades](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5bb1c3888c/terminal/serve/qwen4_kind.py#L134-L159) com o mesmo executável do servidor. É preciso acompanhar o processo de inferência com `--serve`.

## Seis baterias de 53 pedidos

**Cada quantização preservou a resposta em 53 de 53 pedidos.** O campo `answer_hash` nos [resultados individuais](resultados.jsonl) coincidiu por identificador nas quatro partidas do Q3_K e nas duas do XXS. Isso inclui aquecimento e repetições. Nos 36 itens com gabarito, o Q3_K teve dois acertos a mais pelo critério de conteúdo e um a menos pelo critério estrito em relação ao XXS. O [resumo](resumo.json) separa cada grupo.

A tabela usa medianas de geração em tok/s. A coluna de entradas novas reúne os 49 pedidos após excluir o aquecimento e três repetições. O tempo até o primeiro texto visível é a mediana das entradas longas. O total soma os tempos de ponta a ponta dos 52 pedidos após o aquecimento, sem a partida do servidor. A e B identificam partidas independentes. As linhas sem indicação de `mmap` usam `direct`.

| Configuração | Conteúdo /36 | Estrito /36 | Curtas | Longas | Novas | Primeiro texto nas longas | Total |
|---|---:|---:|---:|---:|---:|---:|---:|
| Q3_K com MTP A | 21 | 10 | 23,6 | 23,3 | 25,6 | 10,18 s | 323,89 s |
| Q3_K sem MTP | 21 | 10 | 22,5 | 21,5 | 22,4 | 9,21 s | 349,56 s |
| XXS com MTP | 19 | 11 | 24,2 | 23,7 | 25,3 | 9,32 s | 253,79 s |
| XXS sem MTP | 19 | 11 | 23,4 | 22,3 | 22,4 | 8,57 s | 282,21 s |
| Q3_K com MTP e `mmap` | 21 | 10 | 12,8 | 12,1 | 13,0 | 13,10 s | 646,66 s |
| Q3_K com MTP B | 21 | 10 | 19,7 | 19,4 | 22,2 | 11,23 s | 369,43 s |

No Q3_K, o MTP em `direct` reduziu o total em 7,3% na partida A e aumentou em 5,7% na B em relação à única partida sem MTP. A variação entre partidas supera o ganho observado na A. No XXS, o único par indicou redução de 10,1% com MTP, com espera adicional de 0,75 s até o primeiro texto nas entradas longas. Comparar os tempos totais entre quantizações exige considerar o comprimento das respostas. Foram 6.179 tokens no Q3_K e 4.817 no XXS por bateria medida.

### Origem das propostas e reutilização de entradas

O motor confirmou o auxiliar de 106.299 tokens nas quatro partidas com MTP. A tabela usa o grupo `measured` de [motores.json](motores.json) e mostra propostas aceitas sobre oferecidas. A [contagem do motor](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/src/program/generate.cpp#L28686-L28758) permite separar os sufixos. As continuações de busca tiveram contadores zerados nas seis partidas.

| Configuração | Todas | Sufixos | Atribuídas ao MTP | Aceitação MTP |
|---|---:|---:|---:|---:|
| Q3_K com MTP A | 3.335/4.654 | 116/158 | 3.219/4.496 | 71,60% |
| Q3_K sem MTP | 710/1.205 | 710/1.205 | — | — |
| XXS com MTP | 2.547/3.618 | 38/58 | 2.509/3.560 | 70,48% |
| XXS sem MTP | 527/877 | 527/877 | — | — |
| Q3_K com MTP e `mmap` | 3.331/4.666 | 144/198 | 3.187/4.468 | 71,33% |
| Q3_K com MTP B | 3.341/4.647 | 71/103 | 3.270/4.544 | 71,96% |

A busca de sufixos explica todas as propostas aceitas com MTP desligado. A comparação mede, portanto, o efeito de habilitar o auxiliar sobre um perfil que já aproveita sufixos. A taxa de aceitação do MTP ficou próxima de 71% até no ensaio mais lento.

Mesmo com `--conversation-cache-mib 0`, os três pedidos `repeat-0`, `repeat-1` e `repeat-2` reaproveitaram 36 dos 41 tokens de entrada cada, totalizando 108 por bateria. Os 49 pedidos novos tiveram zero tokens reaproveitados em todas as partidas. Essa separação evita atribuir o ganho das repetições ao MTP.

### Custo da paginação da PLE

As seis partidas usaram `--expert-cache 64`. O cache inicial efetivo teve 94 posições no Q3_K (0,11 GiB) e 84 no XXS (0,08 GiB). O motor registrou nove trabalhadores de CPU, seis threads de E/S e 20 projeções BF16 servidas em Q8_0. A arena da janela Metal é separada. Abaixo estão o tamanho em GB decimais, os especialistas pré-carregados sobre o total de posições, o pico de RSS do processo Metal e as leituras de blocos **do sistema inteiro** entre a API pronta e o fim dos pedidos, incluindo o aquecimento. A última coluna conta amostras de pressão de memória em alerta sobre o total monitorado em [execucoes.json](execucoes.json). Nenhuma amostra registrou nível crítico.

| Configuração | Arena | Pré-carregados / posições | RSS pico | Leituras | Alerta |
|---|---:|---:|---:|---:|---:|
| Q3_K com MTP A | 9,54 GB | 6.669/7.488 | 14,49 GiB | 280,04 GiB | 195/334 |
| Q3_K sem MTP | 9,95 GB | 7.012/7.813 | 14,75 GiB | 195,90 GiB | 334/362 |
| XXS com MTP | 9,76 GB | 8.666/8.809 | 12,56 GiB | 143,91 GiB | 240/264 |
| XXS sem MTP | 8,34 GB | 7.296/7.507 | 13,94 GiB | 177,35 GiB | 153/295 |
| Q3_K com MTP e `mmap` | 3,01 GB | 0/2.304 | 8,83 GiB | 1.640,64 GiB | 0/660 |
| Q3_K com MTP B | 9,54 GB | 6.669/7.488 | 11,73 GiB | 293,91 GiB | 375/384 |

**Mudar apenas a PLE para `--ple-io mmap` teve um custo alto.** O total ficou entre 1,75 e 2,00 vezes o das duas partidas `direct` equivalentes, e as leituras do sistema entre 5,58 e 5,86 vezes maiores. O RSS caiu e a pressão permaneceu normal. O parâmetro atua sobre a PLE e o resultado se restringe a esta versão do Strata Metal. O teste manteve a política de leitura dos especialistas.

A provável explicação está no [cálculo da janela Metal](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/window.cpp#L2071-L2074). Para `mmap`, ele usa o maior valor entre o tamanho da tabela e 192 bytes por linha. As 160.003.584 linhas da [PLE Q8_0](ista-layouts.json) ocupam 136 bytes cada, 21.760.487.424 bytes de dados. O planejador estima 30.720.688.128 bytes. O [orçamento da arena](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/metal/src/engine/arena_budget.h#L110-L123) reserva apenas 0,5 GB para a PLE em `direct`. No log, a projeção total passou de 18,6 para 40,1 GB com `mmap`, acima do teto de 18,8 GB. Essa projeção é uma estimativa do planejador. A arena efetiva encolheu para 3,01 GB e começou vazia, o que pode ter aumentado a releitura de especialistas. O campo `arena.byte_hit_rate` ficou nulo nas seis partidas. Sem esse contador e sem leituras por arquivo, não se pode separar o tráfego da tabela, dos especialistas e dos demais processos.

## Reprodução isolada

Partir de uma pasta de trabalho temporária com os dois GGUF principais e a pasta `ngram` do [manifesto](manifest.json). Definir `Q53` como o caminho absoluto de [scripts/muse-rtx5070/mac/q53](../../../../scripts/muse-rtx5070/mac/q53). Usar os componentes publicados na [versão 0.2.32](https://github.com/Niko1221/Strata/releases/tag/v0.2.32). O executável se chama `strata` em mais de um pacote. O componente correto contém `geometry=q4_lite` em `BUILD.json`. O genérico `strata-engine` é compilado para `flash_next`.

```sh
set -eu
umask 077
mkdir strata-q
(
  cd strata-q
  release=https://github.com/Niko1221/Strata/releases/download/v0.2.32
  control=strata-control-0.1.82-macos-arm64.tar.gz
  motor=strata-q4-lite-0.1.81-macos-arm64-metal.tar.gz
  curl -fLSs "$release/$control" -o "$control"
  curl -fLSs "$release/$motor" -o "$motor"
  echo "74275599041b377ea519690dbffa21db7af752bc23e0f4a12238e056403adf71  $control" | shasum -a 256 -c -
  echo "56a940f1b6f7fa2f6f315f9dd2c885125c2fdfa795be9da3a1c5bc25524f3eff  $motor" | shasum -a 256 -c -
  mkdir control q4-lite
  tar -xzf "$control" -C control
  tar -xzf "$motor" -C q4-lite
  aux=https://huggingface.co/strata-engine/Qwen4-35B-A3B-Strata/resolve/7075570aadec5c33168c9295521d032bc2b83c48
  curl -fLSs "$aux/Qwen4-35B-A3B-MTP-ptq-e45bb9529f2e.strata" -o Qwen4-35B-A3B-MTP.strata
  echo "33251c4b0d37c7f1daae070c85d27636310a097a7353f5595f6e9114a4632248  Qwen4-35B-A3B-MTP.strata" | shasum -a 256 -c -
)
cargo build --locked --manifest-path "$Q53/../../runner/Cargo.toml" --bins
python3 -B "$Q53/strata_m4.py" prepare gsq
python3 -B "$Q53/strata_m4.py" prepare xxs
python3 -B "$Q53/../replay.py" strata-gsq-c64:probe strata-gsq-mtp-c64:probe
python3 -B "$Q53/../replay.py" \
  strata-gsq-mtp-c64:q53:a strata-gsq-c64:q53:a \
  strata-xxs-mtp-c64:q53:a strata-xxs-c64:q53:a \
  strata-gsq-mtp-c64:q53:b
```

O [script](../../../../scripts/muse-rtx5070/mac/q53/strata_m4.py) usa o Python privado do Control, isola o diretório pessoal e os temporários, confere hashes e chama diretamente as ferramentas da distribuição. Armazena no laboratório a identificação dos arquivos já verificados para evitar reler dezenas de GiB antes de cada partida. Não compartilhar os arquivos de configuração, pois contêm caminhos locais.

O [orquestrador](../../../../scripts/muse-rtx5070/mac/replay.py) executa os ensaios em série com o monitor Rust, verifica o modelo e encerra cada partida. A segunda sonda equivale a `serve gsq --port PORTA --mtp --expert-cache 64`. Para reproduzir também o ensaio de alto volume de leituras, executar separadamente `python3 -B "$Q53/../replay.py" strata-gsq-mtp-c64-mmap:q53:a`. Esse perfil acrescenta `--ple-io mmap`.

## Como interpretar os logs

- O servidor escuta em `127.0.0.1`. Consultar `GET /health` e exigir `loaded=true`. Os IDs são `qwen4-35b-a3b-gsq-rco-q3_k` e `qwen4-35b-a3b-gsq-rco-q3_k_xxs`. Enviar os pedidos a `POST /v1/chat/completions`.
- As seis baterias pedem contexto 4.096, uma sequência, temperatura zero, raciocínio desligado, prefill 1.024, cache de conversas de 0 MiB e `--expert-cache 64`. O [Metal usa KV int8](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/strata_control/qwen4_family.py#L2015-L2027). A reserva nominal do pacote é de 512 MiB. Os 1.536 ou 1.024 MiB de VRAM da RTX pertencem à calibração CUDA. Conferir o tamanho efetivo dos blocos no log do motor.
- Com MTP, o [Control monta a janela de três](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/strata_control/qwen4_family.py#L2791-L2802) e omite `--spec-min-p` na linha de comando Metal. O script solicita o limiar de 0,5 por `sampling.strata_tune.spec_min_p`. O [servidor serializa esse valor](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/serve/server.py#L1631-L1638) e o [motor lê a opção por pedido](https://github.com/Niko1221/Strata/blob/fb649f5f43bb875fe5338ba02a811da500c2b552/engine/src/program/generate.cpp#L22921). O cabeçalho inicial do motor pode mostrar o valor padrão.
- Sem MTP permanece `--spec 2`, conforme o [perfil GGUF oficial](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/strata_control/qwen4_family.py#L1725-L1739). A busca de sequências no prompt ainda pode gerar propostas. Verificar `MTP draft layer from` e a origem das propostas antes de calcular aceitação. Em [`GET /metrics?requests=all`](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/serve/server.py#L8059-L8072), o array `requests` vem em ordem cronológica inversa. Após descartar o aquecimento, a razão entre as somas de `drafts_accepted` e `drafts_offered` mede a aceitação global. Para o MTP, subtrair sufixos e continuações de busca dos dois termos antes da divisão. Deixar a taxa nula quando não houver propostas. O campo `reused` mede reaproveitamento de prompt, distinto dos caches de linhas e especialistas.
- **DFlash2.** O [Control 0.1.82](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/strata_control/drafting.py#L990-L1007) limita a rota oficial de DFlash2 desta família a CUDA e SYCL com verificações adicionais. A presença de kernels para outros modelos no binário Metal não comprova o suporte a Qwen4.

## Controle com llama.cpp

O [README da ISTA](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF/blob/fb2076cf859b596140ca665b2f51b4d5ed91568d/README.md) orienta expor a mesma PLE com o nome da segunda parte de cada variante. [`files.py ista`](../../../../scripts/muse-rtx5070/mac/q53/files.py) verifica os pesos e cria links locais. O Strata recebe o caminho da PLE diretamente em `--ple-gguf`.

Comparei os três arquivos abaixo da árvore local b13514 com o [b13519](https://github.com/ggml-org/llama.cpp/commit/cf23f7b4b8bb418e511f0dcc42e0da59b12cae50). Os SHA-256 coincidiram nos três casos. Isso verifica a implementação desses caminhos, sem presumir desempenho idêntico entre versões.

1. [`qwen4exp.cpp`](https://github.com/ggml-org/llama.cpp/blob/cf23f7b4b8bb418e511f0dcc42e0da59b12cae50/src/models/qwen4exp.cpp#L235-L236) marca a PLE para leitura sob demanda. O [grafo MTP](https://github.com/ggml-org/llama.cpp/blob/cf23f7b4b8bb418e511f0dcc42e0da59b12cae50/src/models/qwen4exp.cpp#L641-L653) usa o bloco embutido quando habilitado.
2. [`llama-model-loader.cpp`](https://github.com/ggml-org/llama.cpp/blob/cf23f7b4b8bb418e511f0dcc42e0da59b12cae50/src/llama-model-loader.cpp#L1595-L1618) permite mapear os tensores de leitura sob demanda independentemente do modo de carga do resto. Conferir `lazy read enabled` para `per_layer_token_embd.weight`.
3. [`mul_mv.metal`](https://github.com/ggml-org/llama.cpp/blob/cf23f7b4b8bb418e511f0dcc42e0da59b12cae50/ggml/src/ggml-metal/kernels/mul_mv.metal#L3669-L3682) contém kernels Metal indexados para Q2_0, Q2_K e Q3_K. A existência do kernel não prova que o motor selecionou a GPU para todas as operações.
