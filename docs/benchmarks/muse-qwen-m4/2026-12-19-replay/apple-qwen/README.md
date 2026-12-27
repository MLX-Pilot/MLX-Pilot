# Qwen4 no Apple Silicon

Esta pasta contém evidências de compatibilidade e medições sintéticas. Os comandos de inferência abaixo descrevem perfis a avaliar na [campanha do Qwen4](../../2026-12-20-qwen4/).

Este laboratório separa a paginação PLE, a residência dos especialistas, a geração especulativa e a fusão Metal. Todas as variantes usam o mesmo alvo de texto [Qwen4-35B-A3B-3bit-text](https://huggingface.co/mlx-community/Qwen4-35B-A3B-3bit-text/tree/4516e87f30a760cf71d80a71b3f36fbdd866242a) e o mesmo tokenizador. A [ficha do alvo](https://huggingface.co/mlx-community/Qwen4-35B-A3B-3bit-text/blob/4516e87f30a760cf71d80a71b3f36fbdd866242a/README.md) descreve pesos afins de 3 bits em grupos de 64 e roteador BF16. O índice tem 2.271 tensores, dos quais 48 pertencem às 16 cabeças da tabela de n-gramas. O manifesto geral registra a versão e os hashes. O código fica em [apple-qwen](../../../../../scripts/muse-rtx5070/mac/apple-qwen).

## O que muda em cada perfil

| Perfil | Motor | Intervenção |
|---|---|---|
| `heads` e `grouped` | MLX 0.33.0 com MLX-LM `27402086c`, API local do laboratório | PLE via mmap por cabeça ou reunida, prefill em 512, cache de alocações limitado a 256 MiB e sem histórico entre pedidos |
| `base` e `low` | oMLX 0.8.7 | PLE via SSD, especialistas residentes, raciocínio off ou low |
| `experts` | oMLX | Também limita a residência dos especialistas por camada |
| `kv4` e `kv8` | oMLX | K e V com quantização afim de 4 ou 8 bits, grupo 64, preservando a última camada de atenção plena |
| `dflash` | oMLX | [IncoAI DFlash2](https://huggingface.co/incoai/Qwen4-35B-A3B-DFlash2/tree/c5a9152602aa9af9165e518f1df3aa09688217fe) com pedido de quantização em 4 bits e verificação adaptativa |
| `mtp` | oMLX | Cabeça extraída em formato MLX e profundidade 3, alvo original intacto |
| `hc3` e `hc3-dflash` | oMLX | Amplia o kernel de hiperconexões para 3 bits, com ou sem DFlash2 |

O [adaptador do MLX-LM](../../../../../scripts/mlx-comparison/ngram.py) mantém os cálculos de índice, o histórico e as fronteiras de fim de sequência da biblioteca. No modo agrupado, reúne os índices antes de ir à CPU e executa uma desquantização para todas as cabeças. No oMLX, a [implementação da PLE](https://github.com/jundot/omlx/blob/70b48f6a02321430db2276d0fd7d0454724db2a0/omlx/patches/mlx_vlm_qwen4_exp_compat/vendor/mlx_vlm/models/qwen4_exp/language.py) inclui antecipação da leitura de linhas do bloco seguinte. Cache de prompt desativado ainda permite reaproveitar páginas de arquivos pelo macOS.

O [cache de especialistas do oMLX](https://github.com/jundot/omlx/blob/70b48f6a02321430db2276d0fd7d0454724db2a0/omlx/patches/moe_expert_offload.py) preserva os oito especialistas escolhidos pelo roteador entre 256 por camada. A fração de 75% reserva até 192 slots por camada. Uma falta requer buscar os pesos de um especialista no checkpoint. O cache envelhece as contagens de acesso a cada quatro chamadas, protege os especialistas em uso, pode encolher para liberar memória no prefill e crescer de novo. O contador de acertos considera os IDs distintos requeridos pela operação. Os bytes buscados contam dados solicitados ao arquivo, inclusive páginas que o macOS consegue servir da RAM. Não equivalem ao tráfego físico no SSD. A [validação do oMLX](https://github.com/jundot/omlx/blob/70b48f6a02321430db2276d0fd7d0454724db2a0/omlx/model_settings.py#L107-L136) proíbe combinar DFlash e esse cache. Cada perfil isola uma variável.

## Cache KV e limites dos kernels

O [escalonador do oMLX](https://github.com/jundot/omlx/blob/70b48f6a02321430db2276d0fd7d0454724db2a0/omlx/scheduler.py#L4427-L4541) admite cache QSA com `affine4` ou `affine8`. A [configuração de texto](https://huggingface.co/mlx-community/Qwen4-35B-A3B-3bit-text/blob/4516e87f30a760cf71d80a71b3f36fbdd866242a/config.json) intercala dez camadas de atenção plena e 30 de atenção linear. A intervenção visa nove das dez com atenção plena. O extrator guarda as contagens de camadas que o escalonador informa ter convertido. O estado de atenção linear e o índice da QSA continuam separados.

Estimativa para 4.096 posições preenchidas, nove camadas, duas cabeças KV de 256 elementos, duas matrizes por camada e BF16. K e V ocupam 72 MiB nessas camadas. Com escala e viés de dois bytes por grupo de 64, cada grupo consome 36 bytes em Q4 ou 68 em Q8, frente aos 128 originais. A economia teórica é de 51,75 MiB em Q4 ou 33,75 MiB em Q8, antes de arredondamentos de alocação e temporários. Esse limite ajuda a interpretar a variação de RSS em contextos curtos.

Para um futuro ensaio no M5, o [prefill INT8 de oMLX](https://github.com/jundot/omlx/blob/70b48f6a02321430db2276d0fd7d0454724db2a0/omlx/model_settings.py#L456-L472) requer operações tensoriais nativas de inteiros e, no caminho dos especialistas Qwen4, pesos afins de 4 bits em grupos de 64. Os dois critérios excluem a combinação M4 e alvo de 3 bits. Considere medir separadamente o custo de um modelo maior, a cobertura dos kernels e a precisão das ativações no chip pretendido.

## Cabeça nativa de previsão

A configuração do alvo traz `mtp_num_hidden_layers=1`, mas seu índice não contém nenhum tensor da cabeça. O perfil `mtp` recusa esse diretório. Usamos apenas a parte MTP do [doador oQ3e atualizado em 07/12](https://huggingface.co/mlx-community/Qwen4-35B-A3B-oQ3e-mtp/blob/95e250a45e26d247056b33964ccea908bc3ac1cf/README.md). O [extrator](../../../../../scripts/muse-rtx5070/mac/apple-qwen/mtp.py) fixa configurações, índices e cabeçalhos dos fragmentos 3, 4 e 7 por SHA-256. Os intervalos HTTP devem devolver 206, offsets e comprimento exatos. A cabeça tem 76 tensores, 858.624.768 parâmetros lógicos e 485.256.832 bytes sem o cabeçalho. As 22 projeções quantizadas mantêm as respectivas configurações afins de 4 ou 8 bits. O empacotamento copia os bytes, sem reconversão. Não há execução ou importação de código do doador.

A comparação de `text_config` normaliza apenas os nomes `type` e `rope_type`. A extração física produziu a [prova por tensor](mtp-proof.json). Para distinguir as convenções de RMSNorm, comparamos os 40 vetores de 8.192 elementos da hiperconexão de atenção, em ambos os checkpoints, por intervalos de bytes. Nenhum dos 40 hashes coincidiu diretamente. Aplicar `BF16(1 + residual)` ao doador reproduziu exatamente os 40 vetores do alvo, inclusive o arredondamento para o par em caso de empate. Os hashes transformados estão em `anchors_as_gamma`. O comando `link` repete esse teste sobre os fragmentos locais do alvo.

A [conversão de layout do oMLX](https://github.com/jundot/omlx/blob/70b48f6a02321430db2276d0fd7d0454724db2a0/omlx/patches/mlx_vlm_qwen4_exp_compat/vendor/mlx_vlm/models/qwen4_exp/qwen4_exp.py#L127-L193) subtrai uma unidade de todas as normas RMSNorm do tipo Qwen4Exp ao receber o layout do MLX-LM. Aplicar essa regra também à cabeça já residual deslocaria seus pesos. Para este perfil o servidor valida os hashes do código do adaptador, da cabeça, do índice e da configuração. Só então envolve a conversão de layout em memória para preservar os 76 tensores do doador. O diretório derivado contém referências aos cinco fragmentos do alvo e à cabeça, com índice e configuração próprios. O registro `Q4_MTP preserved_residuals 76` confirma a passagem por esse código. O teste de compatibilidade estrutural não estabelece a qualidade da geração.

## Kernel de hiperconexões

Nos registros anteriores, a [fusão do oMLX](https://github.com/jundot/omlx/blob/70b48f6a02321430db2276d0fd7d0454724db2a0/omlx/patches/mlx_vlm_qwen4_exp_compat/vendor/mlx_vlm/models/qwen4_exp/hc_fused.py) recusou os pesos de 3 bits. O alvo possui 80 hiperconexões em 40 camadas e um misturador final. Os kernels existentes combinam norma, projeções, ativações e mistura. O [código Metal adicionado](../../../../../scripts/muse-rtx5070/mac/apple-qwen/hc3.py) lê exatamente três bytes por oito códigos. O produto afim multiplica pelo fator de escala e soma o viés ponderado pela soma das ativações. A mesma geometria de oito códigos é aplicada ao código host de distribuição do trabalho. A extensão atua só no processo de teste e recusa revisões não reconhecidas. Desabilita a variante NAX, distinta do caminho usado pelo M4.

O [teste numérico](../../../../../scripts/muse-rtx5070/mac/apple-qwen/check_hc3.py) verifica 128 vetores de base com escala e viés exatos. Também compara blocos aleatórios com o caminho de referência, largura 2.048, quatro fluxos, posto 256, BF16, grupos de 32 e 64, com e sem escrita residual e com e sem projeção de injeção. Uma, quatro, oito e 17 linhas exercitam a decodificação e o prefill. O limite de erro L2 relativo de 1% vale para esse teste de sanidade. A fusão altera a ordem de operações e o arredondamento e pode mudar os tokens escolhidos. A decisão depende da geração com o peso real e dos acertos e tempos, incluindo a latência até texto visível. Para M1 a M5 e variantes, repita o teste de layout, o numérico e a medição na GPU local. Uma variante não deve ser selecionada pela geração do chip sozinha.

### Medição numérica no Mac mini M4

O [registro JSONL](hc3-check.jsonl) foi produzido no M4 com MLX e MLX-Metal 0.32.5, oMLX 0.8.7 e MLX-VLM 0.8.1. Os 128 produtos de teste deram exatamente os valores esperados. As 32 combinações de bloco passaram no limite de L2 relativo, com 72 tensores de saída comparados. Houve diferenças numéricas em 43 deles. A comparação usa valores sintéticos de semente 42. Não mede taxa de geração ou equivalência de respostas.

| Linhas | Caminho | Maior L2 relativo | Maior diferença absoluta | Tensores com diferença |
|---:|---|---:|---:|---:|
| 1 | Decodificação em duas chamadas | 0,545% | 0,0078125 | 11/18 |
| 4 | Decodificação em duas chamadas | 0,516% | 0,0078125 | 12/18 |
| 8 | Decodificação em três chamadas | 0,489% | 0,0078125 | 12/18 |
| 17 | Prefill | 0,484% | 0,015625 | 8/18 |

### Tempo de uma hiperconexão sintética

Os [tempos no M4](hc3-time.jsonl) cobrem duas execuções, grupos 32 e 64 e dois modos de injeção, com escrita residual. Para cada número de linhas, o [cronômetro](../../../../../scripts/muse-rtx5070/mac/apple-qwen/time_hc3.py) alterna a ordem das variantes em 12 pares após aquecimento. Cada amostra faz 32 chamadas para uma, quatro ou oito linhas e oito chamadas para 128 ou 512. Os valores abaixo resumem as oito medianas da razão entre tempo de referência e tempo com fusão. Uma razão maior que 1 favorece a fusão.

| Linhas | Mediana | Mínimo | Máximo | Casos em que a fusão foi mais rápida |
|---:|---:|---:|---:|---:|
| 1 | 1,155 | 1,108 | 1,190 | 8/8 |
| 4 | 1,015 | 0,945 | 1,075 | 5/8 |
| 8 | 0,956 | 0,866 | 1,023 | 2/8 |
| 128 | 1,385 | 1,333 | 1,427 | 8/8 |
| 512 | 1,695 | 1,608 | 1,781 | 8/8 |

O maior ganho ocorreu nos lotes de prefill. Com oito linhas, o caminho de referência venceu na maioria dos casos, o que importa para a verificação especulativa. Os tempos incluem o envio do trabalho pelo host e a avaliação explícita do MLX. Não medem a velocidade do Qwen4 completo.

## Reprodução

Siga a [preparação comum](../reproducao.md) para criar o laboratório, o ambiente `oenv` e os clientes Rust. O oMLX usa MLX 0.32.5, MLX-VLM 0.8.1 e sua própria revisão de MLX-LM. Só os perfis `heads` e `grouped` precisam do segundo ambiente `qenv` com as [versões da comparação anterior](../../reproducao.md#mlx-lm-com-o-qwen4-de-3-bits). Em um laboratório novo, prepare-o assim.

```sh
cd "$LAB"
D="$MAC/apple-qwen"
uv venv --python 3.12 qenv
uv pip install --python qenv/bin/python 'mlx==0.33.0' 'mlx-metal==0.33.0' \
    'numpy==2.5.5' 'transformers==5.27.1' 'tokenizers==0.23.3' \
    'git+https://github.com/ml-explore/mlx-lm.git@27402086c3bb87b3cdcf0a1a88ea14c33b017854'
```

Para baixar apenas os pesos MLX de Qwen e o auxiliar DFlash2, selecione as pastas `qmlx` e `qdraft` no [manifesto](../manifest.json). São 13 arquivos no alvo (24.348.984.572 bytes) e dois no auxiliar (790.328.400 bytes). A verificação `QMLX` confere tamanhos e hashes dos 15 arquivos. Rode-a também se os pesos já estiverem no disco. Os intervalos para obter a cabeça MTP são uma etapa separada.

```sh
python3 - "$OUT/manifest.json" <<'PYTHON'
import json, pathlib, subprocess, sys
for repo, item in json.load(open(sys.argv[1]))["models"].items():
    if item["folder"] not in ("qmlx", "qdraft"):
        continue
    folder = pathlib.Path(item["folder"])
    folder.mkdir(exist_ok=True)
    for name in item["files"]:
        dest = folder / name
        if not dest.exists():
            url = f"https://huggingface.co/{repo}/resolve/{item['revision']}/{name}"
            subprocess.run(["curl", "-fLsS", "--retry", "4", "-o", dest, url], check=True)
PYTHON
python3 -B "$MAC/report.py" . --verify QMLX
(cd "$D" && python3 -B -m unittest test_lab)
python3 -B "$D/serve.py" --weights qmlx --profile base --inspect
mkdir -p qhead
if [ ! -e qhead/extracted ]; then
    python3 -B "$D/mtp.py" fetch qhead/extracted
fi
python3 -B "$D/mtp.py" link qmlx qhead/extracted qmtp > mtp-link.json
python3 -B "$D/serve.py" --weights qmtp --profile mtp --inspect
oenv/bin/python "$D/check_hc3.py" > hc3-check.jsonl 2> hc3-check.log
for run in a b
do
    oenv/bin/python "$D/time_hc3.py" > "hc3-time-$run.jsonl" 2> "hc3-time-$run.log"
done
```

O arquivo de tempos publicado reúne as duas execuções com o campo `run` igual a `a` ou `b`. O comando `link` exige um destino novo. Guarde os fragmentos referenciados enquanto usar `qmtp`. O modo `--inspect` lê configuração e índice. Espere 2.271 tensores no alvo ou 2.347 no derivado, dos quais respectivamente zero ou 76 pertencem à cabeça. Ambos têm 48 tensores de n-gramas. A confirmação dos cálculos e do auxiliar ativo vem dos registros de inferência.

Depois das verificações, use o [orquestrador](../../../../../scripts/muse-rtx5070/mac/replay.py) para executar as sondagens sequencialmente com monitoramento. Substitua `probe` por `main` para as 25 solicitações do protocolo comum. A linha de MTP requer o diretório derivado `qmtp`. As linhas de DFlash2 usam `qmlx` com `--draft qdraft`. O alvo em todos esses ensaios é de 3 bits. A cabeça MTP mantém projeções de 4 e 8 bits, e o motor solicita 4 bits no auxiliar DFlash2. O plano `trace` nos perfis `mxq` só verifica a inicialização. Para repetir uma sequência, acrescente um sufixo como em `mxq:main:b`.

```sh
caffeinate -i python3 "$MAC/replay.py" mxq:probe mxq-dflash:probe mxq-mtp:probe
caffeinate -i python3 "$MAC/replay.py" mxq-heads:probe mxq-grouped:probe
caffeinate -i python3 "$MAC/replay.py" mxq-kv4:probe mxq-kv8:probe
caffeinate -i python3 "$MAC/replay.py" mxq-experts:probe mxq-low:probe
caffeinate -i python3 "$MAC/replay.py" mxq-hc3:probe mxq-hc3-dflash:probe
python3 "$D/evidence.py" q-runs/mxq*-probe > qwen-evidence.json
```

Exemplos de servidores individuais, em uma porta livre de loopback. Execute apenas uma linha por vez sob o [monitor do laboratório](../../../../../scripts/muse-rtx5070/runner/README.md), com downloads concluídos. Use `qwen-omlx` no cliente Rust para os dois motores. Apenas o perfil `low` requer `qwen-omlx-low`. O serviço direto do MLX-LM aceita só uma mensagem de usuário de texto em modo off e temperatura zero.

```sh
oenv/bin/python "$D/serve.py" --weights qmlx --profile experts --resident 0.75 --port 18487
oenv/bin/python "$D/serve.py" --weights qmlx --profile dflash --draft qdraft --port 18487
oenv/bin/python "$D/serve.py" --weights qmtp --profile mtp --port 18487
oenv/bin/python "$D/serve.py" --weights qmlx --profile hc3 --port 18487
qenv/bin/python "$D/serve.py" --weights qmlx --profile grouped --port 18487
```

Os hashes usados na verificação de `fetch` estão em [mtp.py](../../../../../scripts/muse-rtx5070/mac/apple-qwen/mtp.py). Use Python 3.11+ e curl com suporte a `%header{content-range}`. O comando exige uma pasta de destino que ainda não exista.

O [extrator de evidências](../../../../../scripts/muse-rtx5070/mac/apple-qwen/evidence.py) recebe diretórios de rodadas concluídas contendo `server.log` e `raw.jsonl`. Ele exige sequenciamento, compara as contagens por pedido e preserva só campos permitidos. Passe somente as rodadas concluídas e mantenha registros de falhas à parte. O nome `MTP` no log do gerador também aparece para DFlash2. Verifique `metadata.draft.kind` igual a `dflash2` ou `mtp`, e `metadata.mtp_residuals_preserved` verdadeiro no último caso. Confirme que houve propostas em `requests[].segments` antes de atribuir o desempenho à especulação. O registro de suspensão parcial limita as propostas ao trecho com especulação ativa.
