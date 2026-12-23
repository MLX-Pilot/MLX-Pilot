# Inferência nativa do Muse com Rust e MLX C++

O [protótipo](../../../../../scripts/muse-rtx5070/mac/apple-native) executa a torre textual do Muse Glimmer 1.5. Rust controla o ciclo de geração, valida a arquitetura, conta tokens, cronometra e gerencia leituras opcionais de disco. A [fronteira C](../../../../../scripts/muse-rtx5070/mac/apple-native/muse.h) expõe uma instância opaca. O [núcleo C++](../../../../../scripts/muse-rtx5070/mac/apple-native/muse.cpp) monta e avalia o grafo MLX na GPU. Há uma chamada de dados por lote de entrada ou token, sem cruzar a fronteira para cada camada.

O executável recebe IDs pré-tokenizados. Os testes usam Python para preparar o template, calcular uma referência independente em MLX-LM e oferecer o adaptador HTTP. O caminho de inferência nativa usa o executável arm64, `libmlx.dylib`, `libjaccl.dylib` e `mlx.metallib` com caminho relativo. O laboratório é um pacote Cargo independente. O aplicativo e seus perfis permanecem intactos. O protótipo exige um tokenizador externo para passar de texto a IDs e vice-versa.

A [segunda experiência nativa com DFlash2](dflash2.md) acrescenta o auxiliar, a verificação gulosa em bloco e a reversão do cache K/V. Ela usa outro binário e conserva a série densa abaixo como referência.

## Resultados com 52 camadas no M4

Nos [15 pedidos registrados](output.jsonl) com o Muse 1.5 30B MLX 4 bits, cada configuração recebeu os mesmos três prompts originais em `low`. Nas quatro variantes nativas, **12 de 12 sequências coincidiram integralmente com MLX-LM**, totalizando 192 IDs comparados. O teste inclui uma entrada de 2.167 tokens, além da janela local de 2.048. A referência e as quatro variantes tiveram pressão máxima 1, sem aumento do contador de páginas enviadas ao swap durante as amostras. As [etapas](stages.jsonl) incluem espaço em disco, memória disponível, swap e RSS. A [telemetria](telemetry.json) registra o início da ocupação da GPU e os picos globais.

| Variante | TTFT curta / longa (s) | Geração curta / longa (tok/s) | Pico MLX (GiB) | Pico RSS (GiB) | Pico AGX global (GiB) | Δ swap (MiB) |
|---|---:|---:|---:|---:|---:|---:|
| MLX-LM | 3,24 / 35,97 | 6,69 / 6,47 | 14,85 | 14,74 | 15,27 | −40 |
| Rust + MLX C++ | 3,26 / 36,70 | 6,57 / 6,42 | 14,89 | 14,63 | 15,32 | −144 |
| Fusão | 3,29 / 36,35 | 6,62 / 6,48 | 14,90 | 5,80 | 15,33 | −352 |
| Embedding em disco | 3,26 / 36,40 | 6,59 / 6,46 | 14,18 | 13,92 | 14,64 | −80 |
| Fusão e disco | 3,21 / 36,45 | 6,56 / 6,45 | 14,20 | 5,17 | 14,64 | −8 |

O teste executou uma única vez, em ordem fixa, cada perfil com lote 128. Cada série teve aquecimento de 170 tokens de entrada, uma curta de 185 e uma longa de 2.167. Todas as saídas foram limitadas a **16 tokens** para comparar os IDs iniciais. A tabela exclui o aquecimento das taxas de geração e inclui toda a etapa nos picos de RSS e AGX. Os hashes fixam a igualdade de entrada e de saída. A amostra não avalia a correção final das respostas nem o tempo até texto útil. Os números são observações individuais, sem intervalo de confiança.

**A principal vantagem observada foi a economia de memória.** Retirar o embedding residente poupou **756.467.712 bytes (721,42 MiB)** no pico do MLX no caso longo. O processo solicitou 8.169.408 bytes de linhas nesse pedido. A leitura sequencial de todas as matrizes por token permanece necessária na torre densa. Mesmo com 209 projeções lógicas em vez de 417, a diferença de geração pelo empacotamento ficou abaixo de 1% no par de entradas. A fusão elevou a carga nativa dos pesos de 4,63 para 5,36 s. Nenhuma variante demonstrou ganho suficiente de velocidade para substituir automaticamente um perfil.

O RSS do processo na variante fundida chegou a 5,80 GiB, embora o alocador do MLX tenha registrado 14,90 GiB. O uso de memória global reportado pela GPU atingiu 15,33 GiB, quase igual à base. Esta diferença mostra por que o RSS sozinho pode sugerir uma economia fictícia quando os pesos passam a buffers produzidos no Metal. As variações negativas de swap pertencem ao sistema inteiro.

## Falhas durante a carga

Na primeira tentativa, `mx.eval(model.parameters())` em todos os pesos da referência MLX-LM antecedeu a execução de atenção. O monitor registrou **pressão 4**, enviou SIGTERM e encerrou o ensaio em 6,0 s sem nenhuma resposta. O compressor do sistema passou de 34.420 a 977.944 páginas de 16 KiB enquanto o contador global de memória em uso na GPU permaneceu perto de 329 MB. A variação de swap após a saída foi de +492 MiB. A [evidência inicial](prestage.json) conserva todas as seis amostras sem identificação do processo. A segunda tentativa foi encerrada por uma validação de configuração que esperava somente `muse_glimmer`. A Apple extrai `muse_glimmer_text` da configuração interna.

Na tentativa seguinte, o carregador [materializou os pesos por camada](../../../../../scripts/muse-rtx5070/mac/mlx_residency.py) e programou uma redução na GPU sobre até 128 elementos de cada buffer de matriz. Os 55 grupos da referência somaram 15.670.313.984 bytes de pesos e 1.254 buffers de matrizes. O log registrou 4.956 ms para essa fase. O limite temporário de memória residente usa o valor recomendado pela GPU. O cache do alocador fica limitado a 128 MiB. A mudança aborda o intervalo em que os pesos da torre inteira estão na memória e ainda não foram usados pelo Metal. Como o código também alterou a ordem de inicialização, o efeito de cada intervenção individual permanece incerto.

O [diff da versão nativa](residency.patch) registra a mudança do carregamento por arquivo em CPU para leituras explícitas no Metal por grupo. O binário antigo aparece como `mx4-native-ssd-probe` na tabela principal. A versão atual reduz uma fatia de cada tensor residente no Metal, controla o cache do alocador e preserva a configuração inicial do processo ao encerrar o modelo. A opção de SSD exclui os três buffers de embedding da leitura antecipada. A checagem de pressão continua ativa durante as medições.

## Verificação em modelo pequeno

Uma miniatura gerada localmente usa quatro camadas, atenção 3 local para 1 global, janela 8 e as mesmas operações do executável experimental de 52 camadas. Em cada teste o MLX-LM da Apple gerou uma referência gulosa, repetida depois no motor Rust/C++. Foram **512 de 512 sequências iguais**, ou **6.144 IDs comparados**. A [evidência compacta](fixture.jsonl) registra, para cada conjunto de oito pedidos, o SHA-256 da concatenação binária de seus oito hashes. O [manifesto de build](build.json) fixa os binários usados.

| Variável | Casos |
|---|---|
| Bits por matriz | 2, 3, 4 e mistura dos três |
| Perfis | Base, fusão, embedding em disco, ambos |
| Lotes de prefill | 1, 6, 16 e 128 |
| Comprimentos de entrada | 1, 7, 8, 9, 10, 14, 24 e 42 |
| Saída | 12 tokens por caso |

A entrada padrão também passou em pedidos consecutivos encerrados no primeiro EOS. Um lançamento adicional com `env -i PATH=/usr/bin:/bin` repetiu oito sequências mistas com fusão e acesso em disco, todas idênticas. A miniatura exercita a rotação do cache e a correspondência das operações. Não mede qualidade linguística nem a velocidade do modelo maior.

## Implementação

- O grafo acompanha a [implementação de texto da Apple no MLX-LM](https://github.com/ml-explore/mlx-lm/blob/0d4d3d04f8ab7ce4a51e7209e8615755a48ba94d/mlx_lm/models/muse_glimmer.py). São 52 camadas, 32 cabeças de consulta, duas de chave e valor e dimensão 128 por cabeça. As 39 camadas locais usam RoPE com posição absoluta. As 13 globais dispensam RoPE. A inferência inclui normalizações centradas, escala de Q, porta de atenção, SiLU, projeção de vocabulário e limite suave dos logits. A escolha gulosa segue o argmax das probabilidades em escala logarítmica.
- As [operações quantizadas do MLX](https://github.com/ml-explore/mlx/blob/v0.32.5/mlx/ops.h) consomem os pesos affine nativos de 2, 3 ou 4 bits, inclusive mistos. A largura física vem da forma de cada tensor. O protótipo aceita escalas e deslocamentos BF16 e grupos de 32, 64 ou 128 elementos. A torre visual fica fora dos cálculos.
- O K/V BF16 é novo para cada pedido. O programa reserva até `entrada + teto_de_saída - 1` posições, limitado a 2.048 nas camadas locais. O prefill usa todos os IDs menos o último e conserva até 2.047 chaves anteriores em cada bloco local que atravessa a janela. A última entrada inicia a seleção gulosa. No decode, as camadas locais usam um buffer circular. As globais retêm o histórico completo até o teto de 4.096. As [operações rápidas da Apple](https://github.com/ml-explore/mlx/blob/v0.32.5/mlx/fast.h) calculam RMSNorm, RoPE e atenção com máscara causal. O campo `kv_bytes` é capacidade lógica, sujeita a alocações extras temporárias.
- Em `--fuse`, projeções Q/K/V e a porta da atenção que recebem a mesma ativação compartilham uma matriz de linhas concatenadas. As projeções gate e up da MLP fazem o mesmo. Cada grupo exige a mesma largura de quantização e tamanho de grupo. Pesos e parâmetros affine são apenas rearranjados. Os buffers originais são liberados por camada. No modelo homogêneo, as 417 projeções por token passam a 209. Essa contagem de multiplicações lógicas inclui a cabeça de saída. Não mede quantos kernels Metal foram lançados. A opção também usa [compilação do MLX](https://ml-explore.github.io/mlx/build/html/usage/compile.html) nas portas elementares. O efeito medido combina as duas mudanças.
- Em `--ssd-embed`, o [leitor Rust](../../../../../scripts/muse-rtx5070/mac/apple-native/src/ssd.rs) materializa sob demanda somente as linhas selecionadas do peso, escalas e deslocamentos do embedding. O restante da torre continua residente. Em 4 bits e grupo 64, cada ID pede 3.744 bytes. `requested_bytes` mede bytes solicitados. O cache de arquivos pode atender a leitura sem acessar fisicamente o SSD.
- O [MLX-C da Apple](https://github.com/ml-explore/mlx-c) fornece uma API C geral e sustenta o [MLX Swift](https://github.com/ml-explore/mlx-swift). Uma camada Rust poderia mapear seus tensores, operações e lifetimes. A ponte local restringe a superfície de interoperabilidade ao ciclo do modelo. C++ retém a propriedade dos grafos e trata exceções antes de retornar ao Rust. Esta comparação mede a ponte local. Não atribui vantagem de desempenho à linguagem.

## Reprodução

Siga a [preparação externa](../reproducao.md) com os pesos MLX, o SDK 0.32.5 e o `watch-mac` compilado. O caminho abaixo reutiliza os headers e bibliotecas do ambiente de laboratório. Uma instalação independente com a mesma estrutura de diretórios também serve. Evite compilar variantes simultaneamente com as medições.

```sh
cd "$LAB"
APPLE="$MAC/apple-native"
export MLX_ROOT="$LAB/oenv/lib/python3.12/site-packages/mlx"
export CARGO_TARGET_DIR="$LAB/native/target"
bash "$APPLE/build.sh"
for n in 1 6 16 128; do
    oenv/bin/python "$APPLE/check_fixture.py" native/muse-fixture "native/fixture-b$n" --batch "$n"
done
env -i PATH=/usr/bin:/bin native/muse-fixture native/fixture-b128/mixed \
  native/fixture-b128/mixed/jobs.private.jsonl native/sanitized-standalone.jsonl \
  --batch 128 --fuse --ssd-embed
mkdir native/proof
python3 -B "$APPLE/proof.py" native/proof --pack native
caffeinate -i oenv/bin/python "$APPLE/compare.py" \
  --model mmlx --binary native/muse-native --dest native/parity --plan window --batch 128
cp native/parity/output.jsonl native/parity/stages.jsonl native/parity/parity.json native/proof/
python3 -B "$APPLE/proof.py" native/proof --telemetry native/parity --real
```

O binário da miniatura e o de 52 camadas usam configurações incompatíveis por construção. Para um teste somente com IDs, substitua os caminhos privados abaixo. A entrada tem uma linha JSON por pedido com `id`, `input_ids`, `max_tokens`, `eos` opcional e `expected_ids` opcional. Com `--stdio`, o filho emite um pacote inicial de prontidão, um por token e um final. As mensagens devem permanecer no canal privado. Por padrão, a saída em arquivo contém métricas e hashes. A opção `--emit-ids` produz material privado.

```sh
jobs=native/parity/private
native/muse-native mmlx "$jobs/jobs.private.jsonl" \
  native/new-result.jsonl --batch 128 --fuse --ssd-embed
```

Os hashes são SHA-256 da concatenação dos IDs `u32` em little endian. O primeiro token inclui o prefill e o primeiro argmax. `prefill` é o tamanho da entrada dividido por esse tempo. `decode` usa os tokens depois do primeiro e o intervalo entre primeiro e último. `e2e` inclui todos os tokens. O EOS é contado quando gerado. A tokenização, o HTTP e a leitura de arquivos de entrada ficam fora da cronometragem. A primeira passagem por cada processo também inclui inicializações tardias. A referência usa `mlx_lm.generate.generate_step` com agendamento assíncrono. O executável sincroniza ao retirar cada ID. Esses números não substituem os ensaios via cliente de streaming.

Valide a cópia publicada sem carregar MLX com `python3 -B "$APPLE/proof.py" "$OUT/apple-native" --real`. O [manifesto de paridade](parity.json) inclui os hashes do binário, da configuração, do plano e dos arquivos de saída. A reprodução não exige igualdade dos tempos nem do hash de executáveis compilados em outro ambiente.
