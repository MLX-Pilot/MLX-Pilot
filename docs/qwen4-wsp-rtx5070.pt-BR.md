# Edição de pesos do Qwen4 no MLX Pilot

[English](qwen4-wsp-rtx5070.md) · Português (Brasil)

**Atualização de 20/12/2026.** Na [segunda rodada com raciocínio low](qwen4-wsp-low-rtx5070.pt-BR.md), a preferência do Qwen4 no Pilot foi definida como `low` e a cópia temporária da primeira rodada foi removida. Os resultados abaixo descrevem a primeira rodada.

**Decisão da rodada `run01` de 20/12/2026** — Manter o modelo instalado e o perfil padrão intactos. A edição das camadas 7 e 31 não atingiu os critérios de aprovação. Para resolver tarefas com várias regras, a opção mais eficaz testada no próprio Qwen foi ativar o raciocínio `low` na solicitação. O ganho de conteúdo em relação a `off` foi de **60,42 pontos percentuais** e a mediana de tempo por resposta aumentou **0,46 segundo**.

[Como reproduzir e reverter](../scripts/qwen4-wsp/README.pt-BR.md) · [Prova anterior](muse-glimmer-vs-qwen4-rtx5070.pt-BR.md) · [Muse denso e experimentos com MoE](muse-glimmer-vram-moe-rtx5070.pt-BR.md)

## Prova reservada

| Modelo e perfil | Ordenação e desempate /80 | Revisões /80 | Decisões /80 | Conteúdo /240 | Formato exato /240 | Pares completos /120 | Mediana por resposta |
|---|---:|---:|---:|---:|---:|---:|---:|
| Qwen padrão, `off` | 22 | 34 | 26 | 82 (34,2%) | 38 | 10 | 1,05 s |
| Qwen editado, `off` | 24 | 33 | 29 | 86 (35,8%) | 44 | 9 | 0,94 s |
| Qwen padrão, `off` com lembrete | 28 | 31 | 20 | 79 (32,9%) | 46 | 11 | 0,99 s |
| Qwen padrão, `low` | **80** | 74 | 73 | **227 (94,6%)** | 152 | 108 | 1,51 s |
| Muse Glimmer 1.5 30B denso IQ2_XXS, `low` | 79 | **80** | **80** | **239 (99,6%)** | **233** | **119** | 5,11 s |

O conteúdo aceita variações de apresentação se o resultado for identificável e sem conflito. O formato exato exige também a estrutura ou o texto pedido. As questões em português tinham limite de 512 tokens por resposta. O cliente mediu o tempo de cada solicitação até o fim da geração com o servidor já carregado. Cada questão teve o mesmo hash nas quatro execuções sem lembrete. Os gabaritos ficaram fora das requisições.

O Qwen `low` recuperou 148 erros de `off` e perdeu três acertos. O intervalo de 95% do ganho vai de +54,58 a +66,25 pontos. Ele gerou em média 141,3 tokens por resposta, contra 46,7 de `off`. O Muse acertou 12 questões a mais que o Qwen `low` e levou cerca de 3,4 vezes o tempo mediano. O Muse usou llama.cpp b13514 e uma quantização diferente. A comparação vale para as configurações locais testadas.

## Por que a edição foi reprovada

A candidata recuperou 16 respostas que o original errou e perdeu 12 que ele acertou. O saldo foi **+4 em 240**. O ganho de 1,67 ponto percentual ficou abaixo da meta de 8 pontos, que exigia ao menos 102 acertos nesta prova. O intervalo de 95% vai de −2,08 a +5,42 pontos. Entre as 230 questões com resposta interpretável dos dois lados, o ganho foi de 2,61 pontos.

As 240 questões formam 120 pares. Cada par apresenta os mesmos dados duas vezes e muda uma regra de modo que a resposta correta também mude. A candidata acertou ambas as versões de apenas 9 pares, contra 10 do original e 108 do Qwen `low`. Os intervalos usam 10.000 reamostragens dos pares, separadas por família. Eles refletem a variação entre os casos desta prova sintética. Não medem a variação entre novas execuções, novos geradores de questões ou outros usos do Pilot.

### Exemplo de decisão

Em `final-decisoes-00`, o pedido era de seis itens. Com nove dias de prazo, F14 custava 6 × 40 + 1 = 241. Ao reduzir o prazo para oito dias, F14 deixou de ser elegível e a melhor escolha passou a ser F19, por 6 × 42 + 2 = 254. Original e candidata responderam F61 nas duas versões. F61 só tinha cinco unidades. O Qwen `low` escolheu F14 e F19, nessa ordem.

Na revisão dos 40 casos de fornecedores, o original escolheu 19 opções sem estoque suficiente e 11 fora do prazo. A edição reduziu esses erros para 17 e 11. Com `low`, foram 4 e 0. Os acertos nesse recorte foram respectivamente 6, 8 e 35. Esse detalhamento é exploratório e não entrou na escolha da variante.

### Formato, regressões e velocidade

- **Formato.** No Qwen `low`, 73 das 75 respostas corretas fora do formato pedido passam no critério estrito ao remover somente a marcação de bloco de código Markdown que envolve toda a resposta. A tabela conserva o resultado bruto. Essa verificação posterior não alterou o cliente nem o aplicativo.
- **Prova histórica.** Original e candidata acertaram o conteúdo de 7/9 questões e as três listas de produtos. No formato exato das nove, o resultado caiu de 3 para 2. Na questão de Rust, o original entregou a expressão pedida e a candidata incluiu a função inteira. A perda desse acerto também bloqueou a aprovação. A [medição do dia anterior](muse-glimmer-vs-qwen4-rtx5070.pt-BR.md) foi feita em outra execução.
- **Regressão.** O corretor marcou 13/30 para o original e 14/30 para a candidata, sem perdas entre os 13. Ele é conservador com explicações. Nas oito contas, ambas as versões indicaram o número final correto, mas os valores intermediários causaram rejeição automática. Esse controle tem pouca sensibilidade para detectar regressões em contas explicadas. A regra ficou congelada e a revisão manual não alterou a nota.
- **Velocidade.** Foram duas sessões por modelo em ordem original, candidata, candidata, original. Cada comprimento teve dez gerações de 128 tokens por modelo. A mediana passou de 125,70 para 136,05 tokens/s nas entradas curtas e de 121,45 para 127,30 nas longas. A edição reteve mais que os 75% exigidos. Essas amostras foram usadas para descartar uma perda grande de velocidade e não permitem atribuir uma aceleração aos pesos.

## O que foi editado

Usei o Qwen4-35B-A3B **GSQ-RCO Q3_K** preparado no MLX Pilot. A cópia física do tronco de 40 camadas foi o único arquivo de pesos modificado. A execução usou uma RTX 5070 de 12 GB, Strata 0.2.32, engine CUDA 0.1.81, contexto de 4.096 tokens, KV int8, MTP 3 e temperatura zero. O perfil principal manteve o raciocínio desligado.

1. Comparei 60 respostas do diagnóstico com e sem um lembrete para conferir critérios, desempates e exceções. O conteúdo passou de 24 para 32 acertos. O lembrete recuperou 14 casos, perdeu 6 e manteve 18 corretos.
2. Capturei estados internos no último token de entrada em nove blocos de atenção. Em cada bloco, comparei a mudança de ativação nos 14 casos recuperados com a dos 18 estáveis. As camadas 7 e 31 deram as direções mais consistentes entre duas metades da amostra. O sinal medido inclui o bloco completo, portanto não isola a contribuição da atenção.
3. Testei aumentar e reduzir a projeção da saída de atenção em cada direção. Para cada matriz `attn_output.weight`, apliquei `W' = W + α v (vᵀ W)` em float32 e arredondei os códigos mantendo as escalas Q8_0 existentes. A edição zero preservou o SHA-256 do arquivo. Cada edição real foi revertida antes da próxima.
4. Escolhi a candidata usando somente 60 questões de validação. Congelei os hashes da edição, do gerador, do corretor e do cliente antes da prova reservada. Não houve treinamento, download de modelo nem transferência de pesos do Muse.

| Validação | Acertos em 60 | Formato exato em 60 |
|---|---:|---:|
| Original | 18 | 15 |
| Cópia sem edição | 18 | 16 |
| Camada 7 com α = −0,10 / +0,10 / −0,25 / +0,25 | 19 / 19 / 20 / 17 | 16 / 16 / 17 / 14 |
| Camada 31 com a mesma sequência | 19 / 18 / 19 / 17 | 15 / 14 / 15 / 15 |
| Combinação de 7 (−0,25) e 31 (−0,10) | **20** | **18** |
| Controle aleatório, fora da seleção | 22 | 16 |

A combinação venceu o desempate por formato e alterou 1.028.367 códigos quantizados. O controle aleatório teve norma de alteração a menos de 1% da dirigida em cada camada. O resultado desse único controle enfraquece a atribuição do ganho à direção proposta. Ele só participou da validação.

Mesmo sem edição, original e cópia concordaram sobre o acerto de 54/60 questões em cada conjunto. As respostas foram idênticas em 41/60 no diagnóstico e 40/60 na validação. Temperatura zero não garantiu reprodução exata neste ambiente.

## Integridade e evidências

Os 12 arquivos instalados inventariados tiveram os mesmos hashes SHA-256 antes e depois da prova. A cópia de trabalho foi restaurada e conferida. Nenhum novo modelo foi registrado ou exportado. O cliente dessa prova enviou explicitamente `off` com MTP 3 para a comparação principal.

| Arquivo | SHA-256 |
|---|---|
| Tronco preparado e cópia após a reversão | `d99f55483b2c389f3b8be7426bfea8d41e79f9e037f162d143d1db525e496538` |
| Edição reversível `combined.npz` | `ecb2dafef545821b1173f38e6588849ccddd9821e88fa5988c200f99f9efd5f8` |

Os registros locais em `output/qwen4-wsp/run01/` incluem `report.json`, `selection.json`, `contrast.json`, `before.json`, `after.json` e as respostas por sessão em JSONL. O diretório fica fora do Git. A prova de 240 questões já foi aberta. Uma nova edição deve ser validada em casos inéditos.
