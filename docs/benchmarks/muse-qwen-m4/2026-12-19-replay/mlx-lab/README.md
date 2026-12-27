# Muse Glimmer 1.5 no MLX-LM

O perfil **`mx4-fused-ssd-dflash2`** completou duas vezes a série principal no M4 de 24 GiB. Nos 24 pedidos medidos de cada rodada, a soma dos tempos caiu cerca de **45%** frente ao MLX-LM de 4 bits sem as intervenções. Nas duas rodadas, o perfil acertou as **9 questões** com correção estrita e as **3 listas** de dez produtos. Em cada uma, sete pedidos atingiram o limite de saída antes de apresentar texto ao usuário.

## Série principal em 4 bits

As taxas são medianas de geração em tokens/s para cinco entradas curtas e cinco longas. O tempo acumulado inclui os 24 pedidos e exclui o aquecimento. A ordem dos dois perfis se inverteu na rodada B.

| Rodada e perfil MLX-LM | Curtas | Longas | Tempo acumulado | Com texto visível | Pico MLX na geração |
|---|---:|---:|---:|---:|---:|
| A · `mx4-baseline` | 6,60 | 6,54 | 1.015,8 s | 16/24 | 14,86 GiB |
| A · `mx4-fused-ssd-dflash2` | 18,05 | 13,65 | 551,4 s | 17/24 | 15,95 GiB |
| B · `mx4-fused-ssd-dflash2` | 18,58 | 13,96 | 553,5 s | 17/24 | 15,94 GiB |
| B · `mx4-baseline` | 6,64 | 6,55 | 1.014,3 s | 16/24 | 14,86 GiB |

Em cada rodada, o alvo aceitou 3.716 de 6.455 propostas (57,6%). A saída total passou de 4.913 para 5.116 tokens. Os [registros por pedido](../resultados.jsonl) mostram que o perfil acelerado chegou ao teto de 128 tokens nas cinco entradas longas e nas cinco curtas. Todas as longas ficaram sem texto visível e uma das três curtas com resposta teve apenas um token visível. A mediana até o primeiro trecho nas longas continuou acima de 37 s, com cerca de 59 tokens/s no processamento da entrada. A aceleração da geração ajuda pouco nesse intervalo inicial.

O [controle pareado](../tabelas.md) registra 18 hashes de texto iguais em 24 por rodada, incluindo sete pares de respostas vazias. As duas rodadas repetem os mesmos pedidos. A igualdade dos placares cobre apenas o conjunto corrigido. O ganho de tempo da série combina fusão, leitura seletiva de embeddings e DFlash2.

Na triagem de três pedidos, a mediana de geração foi de 6,59 tokens/s no MLX-LM de 4 bits, 6,61 com fusão e 18,17 com fusão e DFlash2 de até sete propostas. A variante com leitura seletiva de embeddings atingiu 18,16. Só `json-0` produziu texto visível nesses quatro perfis. Esses ensaios indicam que a verificação de propostas em bloco explica a maior parte do ganho de velocidade.

## Protocolo de texto

O [adaptador de laboratório](../../../../../scripts/muse-rtx5070/mac/mlx-lab/server.py) serve uma conversa de texto por vez, em loopback. Ele usa os pesos [MLX de 4 bits](https://huggingface.co/mlx-community/Muse-Glimmer-1.5-30B-MLX-4bit/tree/1ede117ae1ba2dc0b9fa8bc840bf5bd809d6b607) e o [modelo de texto do MLX-LM](https://github.com/ml-explore/mlx-lm/blob/0d4d3d04f8ab7ce4a51e7209e8615755a48ba94d/mlx_lm/models/muse_glimmer.py). O Python fica restrito aos testes. O cliente Rust mede os mesmos eventos SSE dos demais motores. O servidor recusa ferramentas, cache de prompt, temperatura diferente de zero e pedidos que ultrapassem 4.096 posições.

O template Jinja permanece íntegro. O adaptador verifica o SHA-256 `ea996e9c9830d740c1527fbd51a3dd88ef2633bbfce9a6e969b2d617af5f5be3`, fixa a data do protocolo em 19/12/2026 e exige o marcador de intensidade 8 de `low`. A conversa termina em `<|start|>assistant`, deixando a escolha de destinatário com o modelo. O servidor valida as contagens 170 e 185 para o aquecimento e a primeira curta antes de aceitar tráfego. O [leitor](../../../../../scripts/muse-rtx5070/mac/mlx-lab/routing.py) reconhece os delimitadores pelos IDs do tokenizador. Encaminha ao cliente somente a resposta para o usuário e contagens de raciocínio na forma de asteriscos, sem transmitir o texto privado. Tokens de estrutura e fim contam na saída total, fora das duas contagens de conteúdo.

Nas [25 entradas verificadas](prompts.json), o número de tokens coincidiu caso a caso com o controle denso do Windows. O texto retornado por `/apply-template` no llama.cpp não inclui o prefixo de início da sequência (BOS). O renderizador Jinja do MLX inclui esse marcador de 17 caracteres. Sem o prefixo, o hash do aquecimento é idêntico nos dois servidores. A entrada efetivamente usada pelo MLX mantém o BOS.

O [inventário do MLX](weights.json) lê os cabeçalhos dos quatro shards sem materializar os tensores. O modelo de texto usa 15.670.313.984 bytes. As 417 matrizes densas lidas a cada passo de um token, incluindo escalas e deslocamentos, representam 14.911.064.064 bytes. A matriz de embedding tem 756.467.712 bytes, mas é consultada por linha. O mesmo total lógico de matrizes densas aparece no [GGUF Q4_K](../metal/README.md), com quantização e disposição distintas. Uma passagem hipotética a 104,27 GB/s daria cerca de 6,99 tokens/s antes dos demais custos. Na verificação de propostas, uma leitura dos pesos pode servir a várias posições.

## O que cada perfil isola

| Perfil | Intervenção | Controle |
|---|---|---|
| `baseline` | Passos greedy, caches novos e modelo de texto do MLX-LM | Referência em MLX |
| `fused` | Agrupa projeções afins, antecipa as escalas das normas e aplica `mx.compile` a funções locais | `baseline` |
| `kv8` | Quantiza apenas as 13 camadas globais | `baseline` |
| `ring8` | Quantiza também as 39 camadas locais de janela 2.048 | `kv8` |
| `serial` | Verificação síncrona de uma posição, sem propostas | Controle do custo do verificador |
| `lookup` | Procura um sufixo já visto no pedido atual e testa sua continuação | `serial` |
| `dflash2` | Auxiliar especializado da Meta com verificação pelo alvo | `serial` e `baseline` |
| `fused-ssd-dflash2` | Lê do arquivo apenas as linhas de embedding solicitadas | `fused-dflash2` |

Os perfis com prefixo `fused-` aplicam o mesmo agrupamento antes da intervenção. O perfil `native` encaminha IDs ao [processo Rust com MLX C++](../apple-native/README.md). O PID medido é o do processo de inferência. O adaptador de rede e o tokenizador permanecem externos ao binário.

### Fusão e largura de banda

Cada uma das 52 camadas tem quatro projeções de atenção com a mesma entrada, Q, K, V e porta, e duas projeções de entrada da FFN, porta e expansão. O [código](../../../../../scripts/muse-rtx5070/mac/mlx-lab/engine.py) concatena por linhas os inteiros, escalas e deslocamentos, materializando um grupo por vez. A projeção de saída da atenção e a redução da FFN continuam distintas. Assim, o bloco passa de oito multiplicações quantizadas principais para quatro chamadas. O volume dos pesos lidos permanece o mesmo. A redução de chamadas pode ajudar em decodificação com lotes pequenos. O custo das divisões e dos acessos com passos diferentes pode anular o benefício.

A [compilação do MLX](https://ml-explore.github.io/mlx/build/html/usage/compile.html) fica restrita à porta da atenção e à ativação da FFN, evitando um novo grafo completo a cada tamanho do contexto. As 208 normas centradas recebem `1 + peso` uma única vez no carregamento. A concatenação exige o mesmo agrupamento e número de bits em todas as projeções reunidas.

### Embedding opcional no SSD

O perfil com `ssd` troca a tabela de entrada pelo [leitor de linhas](../../../../../scripts/muse-rtx5070/mac/mlx-lab/rows.py) **antes da pré-carga**. O leitor valida o índice e os intervalos do arquivo safetensors. A cada consulta, obtém os IDs na CPU e chama `os.pread` para os pesos inteiros, as escalas e os deslocamentos de cada linha. A função `mx.dequantize` reconstrói os embeddings requisitados. As 52 camadas e a cabeça de saída continuam em memória. O perfil comum mantém também a tabela de entrada na pré-carga.

Em quatro bits, são 3.744 bytes por ID. O campo `offloaded_bytes` corresponde aos 756.467.712 bytes da tabela inteira (721,42 MiB). Em cada rodada principal, `requested_bytes` registrou mediana de 3.272.256 e máximo de 12.280.320 bytes por pedido, incluindo o aquecimento na distribuição. Esses valores contam as solicitações lógicas, inclusive IDs repetidos. O cache de arquivos do macOS pode atender leituras sem acesso físico ao SSD.

Na [triagem com e sem a tabela residente](../resumo.json), o pico do alocador MLX durante a geração caiu de 16,42 para 15,72 GiB. A primeira tentativa de série completa sem leitura seletiva, `mx4-fused-dflash2-main-a`, foi interrompida na partida por pressão 4, antes da confirmação de prontidão. O monitor retornou 42 e o swap do sistema aumentou 424,1 MiB.

**A margem de memória continuou pequena.** Nas duas execuções completas com `ssd`, a pressão ficou em nível 2 em 556 de 565 amostras na rodada A e 559 de 567 na B. Ainda houve 2.484 e 8.036 páginas enviadas ao swap pelo sistema, respectivamente. Outras cargas no Mac podem alterar a margem disponível.

### Cache local

Na versão usada, [RotatingKVCache.to_quantized](https://github.com/ml-explore/mlx-lm/blob/0d4d3d04f8ab7ce4a51e7209e8615755a48ba94d/mlx_lm/models/cache.py) lança `NotImplementedError`. O ensaio `ring8` mantém uma fila circular de valores empacotados, uma de escalas e outra de deslocamentos. As três avançam juntas e preservam máscara, sequência temporal e offset absoluto de RoPE. A atenção quantizada do MLX-LM recebe as três matrizes diretamente.

Para chaves e valores com duas cabeças de 128, BF16 ocupa 1.024 bytes por camada e posição. Q8 afim com grupos de 64 e metadados BF16 usa 544. Aos 4.096 tokens, com 39 janelas de 2.048 e 13 globais, os volumes lógicos são 130 MiB em BF16, 105,625 MiB com Q8 só nas globais e 69,0625 MiB com Q8 em todas. São estimativas de armazenamento dos tensores, sem blocos pré-alocados, buffers temporários ou pesos. O tamanho real é medido por `kv_bytes`. O limite do cache de alocações livres do MLX é independente desse KV.

### Verificação especulativa

O perfil `lookup` testa o sufixo mais longo entre dois e seis IDs e usa a ocorrência anterior mais recente. O perfil `dflash2` usa o [auxiliar BF16 oficial](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B-assistant/tree/f8417c127ef82fd30337acd210ea2a89c9f9f65c). A [conversão isolada](../../../../../scripts/muse-rtx5070/mac/mlx-lab/assistant.py) confere ambos os hashes de origem e quantiza as 47 projeções lineares para quatro bits afins em grupos de 64. As tabelas de candidatos, as normas e as bases de convolução conservam a precisão de origem. O conteúdo resultante é privado e verificável por hash. Nenhuma camada do alvo é alterada pela conversão.

O [DFlash2 do MLX-VLM](https://github.com/Neywa-Labs/mlx-vlm/blob/36494b42c7676081aa3c14878b3175b90c2fedf4/mlx_vlm/speculative/drafters/dflash2/dflash2.py) recebe as saídas dos blocos de índices 1, 13, 25, 37 e 49, contando de zero. Usa o embedding e a cabeça de saída do alvo. O seletor condiciona a escolha entre 16 opções ao predecessor e o limiar de confiança corta o bloco na primeira probabilidade insuficiente. O total de propostas corresponde às posições realmente submetidas à verificação. O alvo controla a sequência com argmax de cada posição, preservando o prefixo aceito e um token próprio. Em caso de rejeição, as posições excedentes são retiradas do KV global e dos anéis locais. O recuo usa a ordem temporal dos lotes de verificação. Mudanças numéricas entre uma chamada unitária e um lote podem mudar o argmax em empates próximos.

## Fidelidade das quantizações

O [ensaio de perplexidade](../fidelidade.json) usa 2.040 alvos de um único corpus. Em cada posição, todos os modelos recebem o mesmo prefixo de texto correto. A referência MLX é o `mmlx` de quatro bits da comunidade. A [conversão dos candidatos](../quantization.json) partiu dos pesos BF16 da Meta, sem uma execução BF16 completa de referência no M4.

| Modelo MLX | Perplexidade | Razão sobre `mmlx` | KL média em nats | Mesma primeira escolha | Pico MLX no ensaio |
|---|---:|---:|---:|---:|---:|
| `mmlx` · 4 bits | 5,548 | referência | — | — | 15,10 GiB |
| `m3` · 3 bits | 6,703 | 1,208 | 0,243 | 80,64% | 11,98 GiB |
| `mmix` · 2/3/4 bits | 9,248 | 1,667 | 0,564 | 69,90% | 11,70 GiB |
| `m2` · 2 bits | 390,434 | 70,369 | 4,390 | 22,35% | 8,74 GiB |

O perfil misto economizou 165,24 MiB de pesos frente a `m3` (1,42%), mas elevou a perplexidade em todas as oito janelas. Mesmo a três bits, a perplexidade ficou 20,8% acima do controle de quatro bits. Os picos da tabela são os do cálculo de distribuições completas. A geração de uma conversa tem outro padrão de alocação.

Os hashes do corpus, dos IDs antes da divisão em janelas e dos IDs efetivamente avaliados coincidiram com o [ensaio GGUF](../../../../../scripts/muse-rtx5070/mac/fidelity_report.py). No mesmo texto, o GGUF IQ2_XXS apresentou perplexidade 5,563. A perda de `m2` diz respeito à quantização afim uniforme do MLX em grupos de 64. Outras codificações de baixa precisão podem ter comportamento muito diferente. As métricas relativas do GGUF usam seu próprio Q4 como controle. A comparação direta entre os dois motores fica restrita à perplexidade no corpus, sujeita às diferenças de cálculo numérico.

### Primeiros IDs no motor nativo

O [teste em Rust e MLX C++](../quant-native.jsonl) recebeu as mesmas três entradas da [referência em quatro bits](../apple-native/output.jsonl). Todas as saídas foram limitadas a 16 tokens, sem DFlash2. Cada célula de prefixo indica quantos IDs consecutivos coincidiram desde o início até a primeira divergência. As taxas de geração excluem o primeiro token. Cada medição corresponde a um pedido.

| Modelo | Prefixo no aquecimento | Prefixo em `short-0` | Prefixo em `long-0` | Geração curta / longa (tokens/s) |
|---|---:|---:|---:|---:|
| `mmlx` com fusão e SSD | 16 | 16 | 16 | 6,56 / 6,45 |
| `m3` | 16 | 3 | 8 | 8,45 / 8,08 |
| `mmix` | 2 | 3 | 3 | 8,75 / 8,44 |
| `m2` | 1 | 0 | 0 | 11,88 / 11,32 |

As [três execuções dos modelos reduzidos](../processos.json) terminaram com pressão 1. A geração livre acumula diferenças após a primeira divergência. A igualdade desses prefixos mede uma propriedade diferente da concordância por posição com texto fixo. A taxa de `m2` mede a produção de IDs e deixa em aberto se esses IDs formam uma resposta utilizável.

### Falhas de protocolo e qualidade

Em **`mx2-baseline-probe`**, o servidor ficou pronto e o aquecimento terminou com `ValueError`. O registro de erro preservou apenas a classe da exceção. A causa exata permanece indeterminada. Em **`mxmix-native-fused-ssd-dflash2-probe`**, o [leitor de destinatário](../../../../../scripts/muse-rtx5070/mac/mlx-lab/routing.py#L59) rejeitou no aquecimento um cabeçalho com mais de 40 caracteres. Ambos os ensaios falhos ficaram em pressão 1 e sem pedidos válidos para calcular velocidade via SSE. O [resumo](../resumo.json) conserva as falhas.

Nas [nove questões isoladas de `quality`](../resultados.jsonl), `mxmix-baseline` produziu texto em 6/9 e acertou 5/9. Falhou em `rust`, `ordem`, `registros` e `portugues`. O `mx3-baseline` acertou 8/9, com saída vazia em `portugues`. O `mx3-native-fused-ssd-dflash2` acertou 9/9. Esse último ensaio muda também o motor, a fusão e a especulação. A [bateria completa do motor nativo](../apple-native/dflash2.md#verificação-em-respostas-mais-longas) mantém fusão e SSD nos dois lados do par de 3 bits. Com DFlash2 houve texto em 24/24 pedidos, frente a 23/24 no controle nativo. Os resultados isolados são insuficientes para escolher um perfil de três bits para uso geral.

## Testes locais

Passaram **17 testes** no ambiente `oenv`, seis de [protocolo](../../../../../scripts/muse-rtx5070/mac/mlx-lab/test_protocol.py) e onze de [MLX no M4](../../../../../scripts/muse-rtx5070/mac/mlx-lab/test_metal.py). A verificação do SSD compara os embeddings lidos por linha com a tabela residente a 2, 3 e 4 bits, incluindo índices repetidos e limites do vocabulário. Confere igualdade exata, contagem de bytes solicitados, ausência de parâmetros residentes no leitor e rejeição de índice inválido.

A cobertura numérica usa uma rede reduzida, com quatro blocos de 128 dimensões e janela de oito posições, para forçar voltas do anel e rejeições dentro de um contexto curto. Foram executados seis perfis sobre pesos quantizados a 2, 3 e 4 bits. As verificações incluem o erro de reconstrução do KV, a redução dos bytes, a equivalência dos IDs no controle serial, os estados capturados e a recarga exata de 175 tensores no auxiliar sintético de cinco camadas. No auxiliar de duas camadas, com limiar zero e com limiar um, todos os 16 IDs coincidiram com o controle serial.

## Como reproduzir

### Ambiente e arquivos

Use a pasta privada `$LAB`, as variáveis `$MAC` e `$OUT`, os binários Rust e a instalação de oMLX em `oenv` da [preparação](../reproducao.md). Para esta seção bastam os modelos MLX indicados abaixo. A máquina tinha macOS 26.7.3 (25G342), GPU M4 de dez núcleos e Metal 4. O [manifesto](../manifest.json) registra as revisões e os hashes dos pesos. Os dois ambientes usaram CPython 3.12.12 e Tokenizers 0.23.3.

| Perfil do orquestrador | MLX e mlx-metal | MLX-LM | Transformers | NumPy |
|---|---|---|---|---|
| `mx4-baseline` e demais perfis em `oenv` | 0.32.5 | `0d4d3d04f` | 5.25.1 | 2.3.5 |
| `mx4-baseline-v33` | 0.33.0 em `v33/` | `0d4d3d04f` | 5.25.1 | 2.3.5 |
| `mx4-latest` em `qenv` | 0.33.0 | `27402086c` | 5.27.1 | 2.5.5 |

O oMLX 0.8.7 fixa a revisão de MLX-LM e o fork de MLX-VLM 0.8.1 com DFlash2. O controle `v33` muda apenas as duas bibliotecas do MLX por meio de `PYTHONPATH` local ao processo. O `qenv` muda várias dependências. A primeira tentativa com esse ambiente falhou ao importar a atenção. O adaptador atual procura primeiro `mlx_lm.layers.attention` e depois `mlx_lm.models.base`. Prepare os ambientes adicionais uma única vez e use a mesma sessão de shell nos próximos blocos.

```sh
set -eu
cd "$LAB"
uv pip install --python oenv/bin/python transformers==5.25.1 numpy==2.3.5 tokenizers==0.23.3
uv pip install --python oenv/bin/python --target v33 --no-deps mlx==0.33.0 mlx-metal==0.33.0
uv venv --python 3.12.12 qenv
uv pip install --python qenv/bin/python mlx==0.33.0 mlx-metal==0.33.0 \
    transformers==5.27.1 numpy==2.5.5 tokenizers==0.23.3 \
    'mlx-lm @ git+https://github.com/ml-explore/mlx-lm.git@27402086c3bb87b3cdcf0a1a88ea14c33b017854'
```

Em um laboratório novo, baixe primeiro as pastas `mmlx` e `assist`. O conversor de 2 e 3 bits usa a pasta adicional `bf16` em uma etapa separada. A função abaixo utiliza as revisões do manifesto e mantém os arquivos parciais separados até o término da transferência.

```sh
baixar_pesos_muse() {
    python3 - "$OUT/manifest.json" "$@" <<'PY'
import json, pathlib, subprocess, sys
for repo, model in json.load(open(sys.argv[1]))["models"].items():
    if model["folder"] not in sys.argv[2:]:
        continue
    for filename in model["files"]:
        dest = pathlib.Path(model["folder"]) / filename
        dest.parent.mkdir(exist_ok=True)
        if dest.exists():
            continue
        partial = dest.with_suffix(dest.suffix + ".part")
        url = f"https://huggingface.co/{repo}/resolve/{model['revision']}/{filename}"
        subprocess.run(["curl", "-fLsS", "--retry", "4", "-o", partial, url], check=True)
        partial.rename(dest)
PY
}
baixar_pesos_muse mmlx assist
python3 "$MAC/report.py" . --verify MLX
```

### Pressão de memória e carregamento

Rode uma carga por vez. O [orquestrador](../../../../../scripts/muse-rtx5070/mac/replay.py) e o [executor de tarefas locais](../../../../../scripts/muse-rtx5070/mac/guarded.py) usam a mesma trava `.replay.lock` em `$LAB`. Ambos recusam a partida em pressão crítica. Antes de começar, o orquestrador exige 8 GiB livres em disco e o executor exige 7 GiB. A conversão exige espaço adicional para seus produtos.

O [monitor Rust](../../../../../scripts/muse-rtx5070/runner/src/bin/watch-mac.rs) amostra o sistema aproximadamente a cada segundo. Os níveis de pressão 1 e 2 indicam normalidade e alerta. No nível 4, ele solicita o encerramento do processo monitorado e retorna 42. Antes de repetir, verifique `meta.json` e `mem.jsonl` na pasta da execução em `runs/` ou `jobs/`, aguarde a volta ao nível 1 e use outro rótulo. As pastas de destino são exclusivas.

O [carregador](../../../../../scripts/muse-rtx5070/mac/mlx_residency.py) avalia os pesos em 55 grupos, do embedding à cabeça de saída. Faz uma leitura na GPU dos primeiros 128 elementos de cada um dos 1.254 buffers matriciais e limita o cache de alocações livres do MLX a 128 MiB. Com `ssd`, a pré-carga cobre 1.251 buffers matriciais. A leitura parcial aciona o uso em Metal sem certificar que todas as páginas continuam residentes. O limite de memória fixada usa a recomendação do dispositivo no próprio processo. O ensaio preserva os ajustes globais do macOS.

A primeira tentativa `mx4-dflash2-probe` chegou à pressão 4 e o monitor a interrompeu. O swap usado pelo sistema aumentou 1.779,9 MiB. Após carregar o auxiliar antes do alvo e manter o limite recomendado durante a vida do processo, `mx4-dflash2-probe-staged` terminou em pressão máxima 1. A ordem mudou junto com o gerenciamento de memória. O ensaio mede o efeito conjunto. O sufixo `staged` identifica a repetição e o código atual já usa essa ordem.

### Verificação e ensaios em 4 bits

Os testes reduzidos, a conferência das entradas e o inventário precedem o ensaio com os pesos completos. A conversão do auxiliar exige uma nova pasta `draft4`. No M4 o arquivo passou de 5.544.328.424 para 1.708.565.715 bytes, com pico de 1.754.489.352 bytes no alocador MLX. Os hashes de origem e de saída ficam em `draft4/pack.json`.

```sh
cd "$LAB"
export HF_HUB_OFFLINE=1 TOKENIZERS_PARALLELISM=false PYTHONDONTWRITEBYTECODE=1
oenv/bin/python -m unittest discover -s "$MAC/mlx-lab" -p 'test_*.py'
oenv/bin/python "$MAC/mlx-lab/check_prompts.py" mmlx
python3 "$MAC/mlx-lab/weights.py" mmlx
caffeinate -i python3 "$MAC/guarded.py" draft4 oenv/bin/python "$MAC/mlx-lab/assistant.py" assist draft4
caffeinate -i python3 "$MAC/replay.py" mx4-baseline:probe mx4-fused:probe mx4-fused-s512:probe
caffeinate -i python3 "$MAC/replay.py" mx4-kv8:probe mx4-ring8:probe
caffeinate -i python3 "$MAC/replay.py" mx4-serial:probe mx4-lookup:probe
caffeinate -i python3 "$MAC/replay.py" mx4-dflash2:probe:staged mx4-fused-dflash2:probe
caffeinate -i python3 "$MAC/replay.py" mx4-fused-dflash2-w3:probe mx4-fused-dflash2-w15:probe
caffeinate -i python3 "$MAC/replay.py" mx4-fused-dflash2-s512:probe mx4-baseline-v33:probe
caffeinate -i python3 "$MAC/replay.py" mx4-omlx:probe mx4-omlx-d8:probe
caffeinate -i python3 "$MAC/replay.py" mx4-latest:probe:fix mx4-fused-ssd-dflash2:probe
caffeinate -i python3 "$MAC/replay.py" mx4-baseline:main:a mx4-fused-ssd-dflash2:main:a
caffeinate -i python3 "$MAC/replay.py" mx4-fused-ssd-dflash2:main:b mx4-baseline:main:b
```

O passo de processamento da entrada é 128 ou 512 com `s512`. O `lookup` usa até três propostas. No MLX-LM, DFlash2 aplica o limiar 0,4 e testa até sete propostas por padrão, três com `w3` ou quinze com `w15`. O [adaptador do oMLX](../../../../../scripts/muse-rtx5070/mac/omlx_muse.py) pede um bloco de oito em `d8` e fornece o auxiliar BF16 para quantização durante a carga. A opção solicitada por si só não demonstra uso efetivo de especulação. Confira os contadores de propostas e aceites. O controle `mx4-latest:probe:fix` concluiu após a correção da importação de atenção, com mediana de 6,57 tokens/s.

### Quantização direta e avaliação de fidelidade

Esta etapa usa os [pesos originais BF16](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B/tree/4bc2b4050e6e7ea0d989131dbe55d7eb5b1a72aa). O [conversor](../../../../../scripts/muse-rtx5070/mac/mlx_quant.py) valida a revisão e lê um arquivo de pesos por vez. Aplica quantização afim com grupos de 64 à torre de texto, diretamente a partir dos tensores BF16. O perfil misto conserva em quatro bits a atenção, o embedding, a cabeça e os quatro blocos de cada extremidade. Nos blocos 4 a 47, a porta e a expansão da FFN usam dois bits e a projeção de redução usa três.

O orçamento estimado, além de `mmlx`, `assist` e `draft4`, é de 87,73 GiB para os 12 arquivos de origem, três conversões e referência de fidelidade. Reserve também espaço para swap, temporários e a margem de 8 GiB do orquestrador. A [conversão](../processos.json) levou 83,65 segundos, com pico de 6,15 GiB no alocador MLX. A tabela indica [bytes lógicos medidos](../quantization.json), incluindo normas, escalas e deslocamentos.

| Pasta | Matrizes de 2 bits | 3 bits | 4 bits | Bytes de texto |
|---|---:|---:|---:|---:|
| `m2` | 418 | 0 | 0 | 8.706.966.528 |
| `m3` | 0 | 418 | 0 | 12.188.640.256 |
| `mmix` | 88 | 44 | 286 | 12.015.371.264 |

```sh
cd "$LAB"
df -h .
baixar_pesos_muse bf16
python3 "$MAC/report.py" . --verify BF16
curl -fLsS --retry 4 -o bf16.json \
    'https://huggingface.co/api/models/meta-models/Muse-Glimmer-1.5-30B/revision/4bc2b4050e6e7ea0d989131dbe55d7eb5b1a72aa?blobs=true'
caffeinate -i python3 "$MAC/guarded.py" quantize oenv/bin/python "$MAC/mlx_quant.py" 2 3 mix
for model in mmlx m2 m3 mmix
do
    python3 "$MAC/mlx-lab/weights.py" "$model"
    caffeinate -i python3 "$MAC/guarded.py" "ppl-$model" oenv/bin/python "$MAC/mlx_ppl.py" "$model"
done
caffeinate -i python3 "$MAC/replay.py" mx3-baseline:probe mxmix-baseline:probe
caffeinate -i python3 "$MAC/replay.py" mx3-baseline:quality mxmix-baseline:quality
```

Na [avaliação de fidelidade](../../../../../scripts/muse-rtx5070/mac/mlx_ppl.py), rode primeiro o controle de quatro bits `mmlx`. A entrada contém o BOS e os primeiros 4.095 IDs do [corpus fixo](../../../../../scripts/muse-rtx5070/moe/eval/corpus.txt). Cada uma das oito janelas de 512 posições recebe BOS na posição zero. As previsões das posições 256 a 510 são pontuadas contra os IDs 257 a 511, totalizando 2.040 alvos. A perplexidade mede a perda média exponenciada sobre o corpus. A razão de perplexidades, a divergência KL do controle para o candidato e a concordância da primeira escolha são relativas ao controle MLX de quatro bits. A referência privada `mlx-ppl/teacher.fp32` contém 1.648.711.680 bytes de log-probabilidades para as 202.048 opções. Publique apenas as métricas agregadas e mantenha pesos, registros brutos e distribuições em `$LAB`.

Para juntar os ensaios de fidelidade, prepare também a referência GGUF em `fidelity/` conforme a [reprodução geral](../reproducao.md). O comando `python3 "$MAC/fidelity_report.py" "$LAB"` valida os hashes de IDs antes e depois da inserção de BOS e atualiza `fidelidade.json` e `quantization.json` no checkout. Use uma cópia de trabalho separada para preservar a série arquivada.

### Comparação de IDs dos três modelos reduzidos

Compile `native/muse-native` pelo [guia do motor nativo](../apple-native/README.md). O [comparador](../../../../../scripts/muse-rtx5070/mac/apple-native/compare.py) cria os pedidos privados com os IDs de entrada e os 16 IDs esperados do controle `mmlx`. O nome `parity3` identifica a terceira tentativa de referência de **quatro bits**. Execute o comparador uma vez em um laboratório novo. Se já tiver gerado a referência do [plano `window`](../apple-native/parity.json) em `native/parity3`, execute apenas o laço sobre os três candidatos.

```sh
cd "$LAB"
caffeinate -i oenv/bin/python "$MAC/apple-native/compare.py" \
    --model mmlx --binary native/muse-native --dest native/parity3 --plan window --batch 128
for m in m2 m3 mmix
do
    caffeinate -i python3 "$MAC/guarded.py" "native-$m" \
        native/muse-native "$m" native/parity3/private/jobs.private.jsonl "native/$m.jsonl" \
        --batch 128 --fuse --ssd-embed
done
```

Os trabalhos aparecem em `jobs/native-m2`, `jobs/native-m3` e `jobs/native-mmix`. A saída padrão em arquivo contém hashes de IDs, extensão do prefixo comum e métricas. O [JSONL publicado](../quant-native.jsonl) reúne os três arquivos com o campo `profile` igual ao nome da pasta do modelo. Mantenha `jobs.private.jsonl` fora do repositório.

O [binário nativo com DFlash2](../apple-native/dflash2.md) é necessário para `mx3-native-fused-ssd-dflash2:probe` e `mx3-native-fused-ssd-dflash2:quality`. As duas falhas de aquecimento podem ser investigadas chamando `replay.py` separadamente com `mx2-baseline:probe` ou `mxmix-native-fused-ssd-dflash2:probe`. O orquestrador interrompe a sequência de ensaios no primeiro erro.

### Leitura das métricas

As taxas do MLX-LM usam o tempo até o primeiro ID para o prefill e os intervalos entre o primeiro e o último ID para a geração. Pedidos de um único token ficam sem taxa de decodificação. A temporização de ponta a ponta inclui a rede local e a sincronização do motor. O pico de memória do alocador do MLX e o RSS devem ser analisados separadamente. Consulte [as rodadas executadas](../resumo.json) para distinguir as medições do catálogo de perfis disponíveis.
