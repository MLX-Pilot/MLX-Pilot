# Muse com DFlash2 em Rust e MLX C++

O executável `muse-dflash` é uma opção do laboratório. Ele usa o [mesmo código da torre de texto](../../../../../scripts/muse-rtx5070/mac/apple-native/muse.cpp) do `muse-native`. O binário denso continua independente. O modelo auxiliar e a verificação em bloco são selecionados em compilação pela feature Cargo `dflash`. Ambos os caminhos recebem IDs, sem Python ou Node.js no processo de inferência. O template, a tokenização e o adaptador HTTP ficam fora desse processo.

## Paridade no Mac Mini M4 de 24 GB

O Muse Glimmer 1.5 30B em MLX 4 bits com o auxiliar oficial convertido para 4 bits reproduziu **48 de 48 IDs de saída** da [referência MLX-LM](output.jsonl). A [execução nativa](dflash2/parity.jsonl) manteve a fusão, o embedding em disco, o lote de prefill 128, os mesmos prompts `low` e o limite de 16 tokens. A janela especulativa foi de sete candidatos, com probabilidade mínima de 0,4. Cada entrada foi medida uma vez e as duas séries ocorreram em momentos diferentes.

| Caso | Entrada | TTFT (s) | Geração densa (tok/s) | Com DFlash2 (tok/s) | Aceitos / verificados | Passagens de verificação | Pico MLX (GiB) |
|---|---:|---:|---:|---:|---:|---:|---:|
| Aquecimento | 170 | 3,13 | 6,64 | 25,74 | 13 / 14 | 2 | 15,66 |
| Curto | 185 | 3,10 | 6,56 | 24,31 | 12 / 17 | 3 | 15,66 |
| Longo | 2.167 | 35,87 | 6,45 | 9,79 | 11 / 13 | 4 | 15,94 |

O auxiliar produziu 57 candidatos brutos, dos quais 44 passaram pelo limiar e 36 foram aceitos. Incluindo o aquecimento, nove verificações produziram 45 tokens após as três primeiras posições. Os 15 tokens de geração do caso curto saíram 3,70 vezes mais rápido. A taxa ponta a ponta passou de 2,91 para 4,30 tok/s. No longo, o ganho depois do primeiro token foi de 1,52 vez. A taxa ponta a ponta passou de 0,413 para 0,428 tok/s, aumento de 3,7%. O prefill dominou esse pedido. O auxiliar consumiu 552 ms e a verificação 980 ms após o primeiro token no caso longo. O cache K/V do auxiliar terminou com 40,02 MiB e a torre reservou 105,70 MiB.

O [manifesto](dflash2/parity.json) fixa o binário, o arquivo do auxiliar, as entradas de referência e os resultados. A carga dos modelos levou 8,25 s, fora do tempo de geração. O pico MLX aumentou em 1,75 GiB no caso longo frente ao controle de fusão e SSD. Nas 53 amostras do monitor, o pico de memória global da GPU foi de 16,32 GiB, o RSS máximo foi de 6,69 GiB e a pressão chegou ao nível 2. A variação global de swap foi de −88 MiB. O contador de páginas enviadas ao swap permaneceu estável.

Essas taxas medem trechos curtos de respostas. Uma taxa alta de aceitação em 16 tokens iniciais pode variar com a extensão da resposta. O teste cobre a passagem pela janela local e a fidelidade inicial dos IDs. A série principal a seguir mostra o efeito de alongar as saídas e variar os pedidos.

## Verificação em respostas mais longas

Na [série principal](../tabelas.md#totais-da-série-principal), os quatro perfis nativos usaram a fusão, o embedding em disco e o lote de prefill 128. O auxiliar de 4 bits, quando ativo, propôs até sete candidatos com limiar 0,4. A e B invertem a ordem entre controle e candidato. Cada valor de geração é a mediana de cinco pedidos. Os picos do alocador MLX e do AGX global têm escopos diferentes e compartilham memória física.

| Alvo e auxiliar | Curtas A / B em tokens/s | Longas A / B em tokens/s | Texto por rodada | Pico MLX em GiB | Pico AGX em GiB | Pressão máxima |
|---|---:|---:|---:|---:|---:|---:|
| 4 bits | 6,62 / 6,60 | 6,48 / 6,41 | 17/24 | 14,21 | 14,69 | 1 |
| 4 bits + DFlash2 | 18,53 / 18,69 | 14,83 / 14,65 | 17/24 | 15,96 | 16,35 | 2 |
| 3 bits | 8,47 / 8,44 | 8,27 / 8,21 | 23/24 | 11,21 | 11,64 | 1 |
| 3 bits + DFlash2 | 15,16 / 15,43 | 12,19 / 12,59 | 24/24 | 12,94 | 13,31 | 1 |

Com 3 bits, a soma dos tempos dos 24 pedidos caiu de 909,7 para 576,9 s e de 912,5 para 573,9 s. A aceitação foi de 3.624/6.718 em cada rodada. Não houve perda de texto por pedido nem de acertos com gabarito. Em 16 pedidos os textos coincidiram por hash com o controle denso. Consulte [fidelidade e quantizações](../mlx-lab/README.md#fidelidade-das-quantizações) antes de interpretar os acertos.

Com 4 bits, foram 3.719/6.474 propostas aceitas e 11 textos idênticos ao controle por rodada. O perfil especulativo perdeu o texto de `short-3` nas duas ordens. Já na [comparação entre motores](../comparacao.json), com o mesmo alvo de 4 bits, SSD, fusão e DFlash2, os 17 textos visíveis do motor nativo coincidiram com o MLX-LM. O número de tokens de entrada coincidiu nos 24 pedidos. Isso não prova igualdade de todos os IDs de entrada ou das propostas internas.

O [denso](../../../../../scripts/muse-rtx5070/mac/apple-native/muse.cpp) subtrai `logsumexp` antes de obter o argmax. A [verificação em bloco](../../../../../scripts/muse-rtx5070/mac/apple-native/flash.cpp) usou diretamente o argmax dos logits após o limite suave. Em aritmética exata a subtração de uma constante preserva a ordem. Em BF16, o arredondamento pode introduzir empates. A forma da multiplicação no lote também muda. Para isolar a normalização, a [compilação opcional](../../../../../scripts/muse-rtx5070/mac/apple-native/build-normalized.sh) habilita `MUSE_NORMALIZED` em um executável separado. A única tentativa `mx4-native-fused-ssd-normalized-dflash2-main-a` parou durante a carga em pressão 4, com saída 42 do monitor e aumento global de 549,5 MiB de swap. Não houve pedidos medidos. Os dados não permitem atribuir a perda de texto a uma dessas causas ou a pressão crítica à normalização.

## Verificação do auxiliar e do cache

A [miniatura de teste](../../../../../scripts/muse-rtx5070/mac/apple-native/check_dflash.py) tem duas camadas auxiliares e quatro na torre Muse. Os casos aleatórios exercitam as convoluções e o seletor. Um segundo conjunto artificial força aceitação completa. Os quatro perfis cobrem fusão, SSD, combinações de janelas 1, 3 e 7 e cortes de probabilidade 0, 0,4 e 1. A entrada padrão também encerrou corretamente uma chamada em EOS imediato.

Nos [56 casos](dflash2/dflash-fixture.jsonl), o binário nativo e o adaptador MLX-VLM coincidiram nos IDs finais, nos hashes das propostas antes do corte e nas contagens. A [síntese](dflash2/dflash-fixture.json) inclui 548 tokens emitidos, 1.169 propostas brutas, 481 submetidas e 97 aceitas. A taxa de aceitação artificial não estima a do modelo completo.

Também houve uma tentativa de reduzir a memória descartando posições antigas **antes** da projeção inicial do auxiliar. A [versão experimental](early-clip.patch) preservou todas as saídas e contagens, porém alterou o hash de propostas brutas em **7 de 56 casos**. A [evidência diferencial](dflash2/early-clip.json) permite reconstruir e conferir o SHA-256 da primeira execução. A mudança na forma da multiplicação quantizada pode levar a uma acumulação diferente em BF16. A causa numérica específica permanece sem confirmação. A versão medida com o Muse completo projeta as posições antes do corte, na ordem da referência.

Os seis testes da compilação de miniatura passaram. Um [teste Metal específico](../../../../../scripts/muse-rtx5070/mac/apple-native/flash_kv_test.inc) validou os conteúdos cronológicos de K e V de **135 transações**, em dois caches simultâneos de 2.048 e 4.096 posições. As entradas iniciais foram 2.030, 2.042, 2.047, 2.048 e 2.051 tokens, com tentativas de 1, 2, 8 e 16 posições e todos os comprimentos possíveis de confirmação. A verificação se repetiu após inserir mais uma posição para detectar erros de cursor. O Clippy passou com avisos tratados como erros nas variantes de miniatura e produção.

## Algoritmo

A [ponte C](../../../../../scripts/muse-rtx5070/mac/apple-native/flash.h) recebe buffers emprestados por chamada. O [código C++](../../../../../scripts/muse-rtx5070/mac/apple-native/flash.cpp) usa tensores do MLX no Metal e compartilha o embedding e a projeção de vocabulário entre a torre e o auxiliar. A implementação segue [DFlash2](https://github.com/Neywa-Labs/mlx-vlm/blob/36494b42c7676081aa3c14878b3175b90c2fedf4/mlx_vlm/speculative/drafters/dflash2/dflash2.py) e a [atenção da implementação de referência](https://github.com/Neywa-Labs/mlx-vlm/blob/36494b42c7676081aa3c14878b3175b90c2fedf4/mlx_vlm/speculative/drafters/qwen3_dflash/dflash.py). O [controle em Rust](../../../../../scripts/muse-rtx5070/mac/apple-native/src/flash.rs) aplica o limiar, verifica os IDs, decide quantas entradas preservar e só transmite tokens confirmados.

1. Na leitura do prompt, a torre conserva as saídas das camadas 1, 13, 25, 37 e 49, numeradas a partir de zero. O primeiro token vem do próprio Muse. O auxiliar aplica a projeção inicial e a normalização nos estados do prompt. Em seguida, recorta as 2.047 posições finais para a atenção local.
2. O auxiliar combina os cinco estados por posição em uma projeção de 33.280 para 6.656 canais. Seu bloco de entrada contém o último token confirmado e até 15 máscaras. Cada uma das cinco camadas usa atenção não causal entre essas posições, oito cabeças de K/V, RoPE absoluto, MLP e convoluções causais dinâmicas com dois passos em grupos de 16 canais. Só os estados confirmados entram no histórico do auxiliar.
3. Para cada posição, o seletor toma os 16 melhores logits e acrescenta um termo condicionado ao ID anterior, com duas tabelas de 256 componentes por ID. A proposta termina antes da primeira probabilidade abaixo de `--p-min`. Essa probabilidade é a máxima do softmax condicional entre os 16 candidatos. O hash de propostas registra, em cada chamada, a contagem antes do corte seguida dos IDs como `u32` em little endian.
4. O Muse avalia simultaneamente a âncora e o prefixo proposto. A decisão gulosa usa o argmax dos logits após o limite suave, como no [adaptador de referência](../../../../../scripts/muse-rtx5070/mac/mlx-lab/assistant.py). Após o prefixo comum, um token sempre vem do Muse. Se surgir EOS, ele encerra a emissão. A largura da verificação e o arredondamento BF16 podem afetar empates. O teste de IDs compara o resultado observado.
5. O commit de K/V preserva a âncora mais os acertos. Quando a tentativa cabe no espaço disponível, basta recuar cursor e comprimento. Na travessia do anel de 2.048 posições, as camadas que perderiam chaves antigas mantêm referências ao estado anterior até a decisão. Em caso de rejeição, o código reaplica ao histórico anterior só as novas chaves e valores aceitos, sem repetir o cálculo das projeções. A posição absoluta e os cinco estados usados na próxima rodada avançam pela mesma quantidade.

A experiência usa 47 matrizes auxiliares affine de 4 bits com grupos de 64 elementos. A construção do pacote é feita uma vez pelo [conversor de laboratório](../../../../../scripts/muse-rtx5070/mac/mlx-lab/assistant.py). O carregador confere o hash da configuração e a origem declarada, lê o arquivo de pesos para conferir seu SHA-256 com o manifesto local e ativa cada grupo de matrizes no Metal. A leitura para conferência entra no tempo de carga. O campo `projections_per_decode` descreve uma passagem da torre principal. A opção `--fuse` afeta essa torre. Em `--ssd-embed`, a leitura de linhas de embedding inclui as máscaras do auxiliar.

## Contadores

- `draft_n_raw` conta candidatos antes do corte. `draft_n` conta os enviados à verificação. `draft_n_accepted` conta os acertos anteriores ao primeiro erro ou ao EOS.
- `tokens = 1 + n_verifications + draft_n_accepted`. A primeira posição sempre é da torre. A fila em Rust preserva a ordem, inclusive na aceitação do bloco inteiro.
- `draft_kv_bytes` mede o tamanho lógico do último histórico do auxiliar. `kv_bytes` informa a capacidade reservada para o Muse. O pico MLX também inclui pesos, temporários e operações em andamento.
- `draft_ms` e `verify_ms` cronometram as chamadas e o controle no host depois do primeiro token. A avaliação preguiçosa do MLX pode transferir parte do tempo para a chamada seguinte. Esses números são medidas de tempo de parede.

## Reprodução

Use o ambiente de [reprodução do laboratório](../reproducao.md) e as variáveis de [preparação do caminho denso](README.md). O exemplo usa o diretório privado `native/parity` criado pelo teste denso. O binário e a miniatura são distintos. Use diretórios novos para preservar os ensaios anteriores.

```sh
cd "$LAB"
APPLE="$MAC/apple-native"
export MLX_ROOT="$LAB/oenv/lib/python3.12/site-packages/mlx"
export CARGO_TARGET_DIR="$LAB/native-dflash/target"
bash "$APPLE/build-dflash.sh"
oenv/bin/python -B "$APPLE/check_dflash.py" native-dflash/muse-dflash-fixture native-dflash/fixture
if [ ! -d draft4 ]; then
  oenv/bin/python -B "$MAC/mlx-lab/assistant.py" assist draft4
fi
oenv/bin/python -B "$MAC/guarded.py" native-dflash-parity native-dflash/muse-dflash \
  mmlx native/parity/private/jobs.private.jsonl native-dflash/parity.jsonl \
  --batch 128 --draft draft4 --window 7 --p-min 0.4 --fuse --ssd-embed
python3 -B "$APPLE/flash_proof.py" native/proof/dflash2 --pack "$LAB"
```

O modo `--stdio` recebe o JSONL privado descrito no [protocolo do binário denso](README.md). O modo de arquivos só grava IDs diretamente com `--emit-ids`. O [verificador de evidências](../../../../../scripts/muse-rtx5070/mac/apple-native/flash_proof.py) também funciona sem carregar os modelos, usando `python3 -B "$APPLE/flash_proof.py" "$OUT/apple-native/dflash2"` na cópia publicada.
