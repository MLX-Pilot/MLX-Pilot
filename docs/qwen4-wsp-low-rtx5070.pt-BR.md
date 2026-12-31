# Qwen4 com raciocínio low no MLX Pilot

[English](qwen4-wsp-low-rtx5070.md) · Português (Brasil)

**Rodada `run02` de 20/12/2026.** O Pilot ficou configurado para usar o Qwen4 Q3_K original com raciocínio `low` e MTP 3. A edição selecionada perdeu dois acertos na prova reservada e foi reprovada. Nenhuma variante experimental foi instalada.

[Reprodução do experimento](../scripts/qwen4-wsp/README.pt-BR.md) · [Primeira rodada com raciocínio desligado](qwen4-wsp-rtx5070.pt-BR.md)

## Prova reservada

| Configuração | Saldos e desempates /80 | Revisões /80 | Compras /80 | Conteúdo /240 | Formato exato /240 | Pares completos /120 | Tempo mediano |
|---|---:|---:|---:|---:|---:|---:|---:|
| Original `low` | 62 | 77 | 72 | **211 (87,9%)** | 129 | 94 | 2,23 s |
| Editado `low` | 63 | 74 | 72 | **209 (87,1%)** | 122 | 91 | 2,27 s |
| Original `low` com dicas de procedimento | 59 | 75 | 78 | 212 (88,3%) | 144 | 98 | 2,23 s |

A edição corrigiu 16 respostas e perdeu 18. O saldo foi de **−0,83 ponto percentual**. O intervalo de confiança de 95% foi de −5,42 a +3,75 pontos. A meta de +8 pontos exigia pelo menos 231 acertos. Entre as 233 perguntas com resposta interpretável em ambas as versões, a diferença foi de −0,86 ponto. O original atingiu o limite de tokens em uma questão e a candidata em quatro.

O resultado não sustenta uma melhora no raciocínio. A pequena diferença também é compatível com variação entre execuções. As 240 questões formam 120 pares que usam os mesmos dados e mudam uma regra. A análise reamostrou 10.000 vezes os pares dentro de cada família. Isso estima a incerteza associada a estes casos sintéticos, sem medir toda a variação de novas execuções ou outros usos do aplicativo.

O lembrete adicional recuperou 17 erros e perdeu 16 acertos. Seu melhor resultado ocorreu nas compras, com 78/80. A diferença agregada de +0,42 ponto ficou dentro de um intervalo de −4,17 a +5,00 pontos. As dicas não foram incorporadas ao Pilot.

## Verificações complementares

- **Histórico.** As duas versões acertaram o conteúdo de 9/9 questões antigas e as três listas de produtos. Ambas cumpriram o formato exato de 5/9 questões e 3/3 listas.
- **Regressão.** O corretor registrou 22/30 nas duas versões. A revisão manual das oito contas confirmou os números finais corretos nas duas, mas os cálculos intermediários foram interpretados como respostas concorrentes. A pontuação automática foi mantida. A limitação afeta esse controle, separado das 240 questões.
- **Velocidade.** Com duas sessões e dez gerações de 128 tokens por comprimento, as medianas de decodificação foram 141,50 e 166,55 tokens/s para o original, em entradas curtas e longas. A candidata obteve 146,65 e 164,45 tokens/s, respectivamente. Ambas as medidas da candidata superaram o limite de retenção de 75%.
- **Perfil.** Os 480 resultados da comparação principal registraram raciocínio. O cliente enviou explicitamente `low` e conferiu que os textos de entrada, identificadores e limites correspondiam. Os gabaritos permaneceram fora das requisições.

## Como foi feita a segunda rodada

O ponto de partida foi o Qwen4-35B-A3B GSQ-RCO Q3_K do MLX Pilot com raciocínio `low`, MTP 3, contexto de 4.096 tokens, KV int8 e temperatura zero. Usei a RTX 5070 de 12 GB e o Strata 0.2.32 com engine 0.1.81. As respostas da prova nova ficaram limitadas a 512 tokens, incluindo o raciocínio.

Os 360 casos inéditos se dividem em 60 de diagnóstico, 60 de validação e 240 de prova reservada. Eles exigem calcular o saldo líquido e aplicar dois desempates, buscar a segunda ou terceira revisão válida sob um teto numérico e escolher uma oferta com frete e desconto condicional. A prova anterior usava regras diferentes. Os 227/240 do `low` naquela rodada não servem como referência direta para esta.

### Diagnóstico sem edição

| Sessão | Diagnóstico /60 | Validação /60 |
|---|---:|---:|
| Original | 56 | 48 |
| Cópia idêntica | 57 | 53 |

Mesmo com temperatura zero, o julgamento de acerto coincidiu em 57/60 questões no diagnóstico e 49/60 na validação. A cópia intacta já variou cinco acertos na validação. Por isso, usei essa etapa apenas para escolher a edição e reservei a decisão para perguntas inéditas.

No diagnóstico, o lembrete especializado recuperou os quatro erros do original, perdeu seis acertos e preservou 50. Para estimar as direções da edição, capturei os estados internos no último token de entrada do perfil `low` (248068). Descontei a mudança média dos controles que continuaram corretos na mesma família, 16 em registros e 16 em decisões. Nenhuma questão de revisões foi recuperada nessa etapa. Com apenas quatro recuperações, a estimativa é incerta.

Entre nove blocos, a semelhança de cosseno dos contrastes entre duas metades foi maior na camada 3 (0,830), seguida pela 15 (0,236). Em cada uma, o laboratório alterou a matriz de saída da atenção segundo `W' = W + α v (vᵀ W)`, mantendo as escalas Q8_0. A captura inclui o bloco completo e não isola a contribuição da atenção.

### Validação das variantes

| Camada | α | Conteúdo /60 | Formato exato /60 |
|---|---:|---:|---:|
| 3 | −0,10 | 52 | 27 |
| 3 | +0,10 | 54 | 34 |
| **3** | **−0,25** | **57** | **25** |
| 3 | +0,25 | 50 | 27 |
| 15 | −0,10 | 49 | 24 |
| 15 | +0,10 | 53 | 27 |
| 15 | −0,25 | 52 | 27 |
| 15 | +0,25 | 52 | 29 |
| 3 e 15 | −0,25 e +0,10 | 52 | 29 |
| Controle aleatório na 3 | −0,26171875 | 53 | 25 |

A edição selecionada alterou 840.254 códigos quantizados. A norma da alteração foi 0,44457, contra 0,44440 do controle aleatório. O controle ficou fora da seleção. Congelei os hashes da edição vencedora, do cliente, do gerador e do corretor antes de abrir a prova reservada. Não houve treinamento ou download de outro modelo.

## Preferência e armazenamento

Selecionei **Low** no aplicativo portátil para o Qwen4-35B-A3B GSQ-RCO Q3_K via Strata. Ao fechar e reabrir o aplicativo, o seletor mostrou **Low** para o mesmo arquivo. O chat e o agente compartilham essa preferência quando usam esse modelo. O painel da versão instalada pode continuar oferecendo a opção antiga `Default (High)` se o usuário limpar a preferência.

Também ajustei o código do serviço do Pilot para que uma nova compilação use `low` nesse modelo quando o pedido omitir tanto `reasoning_effort` quanto `thinking`. Uma escolha explícita continua valendo. A instalação atual usa a preferência salva. O executável portátil não foi substituído.

Os 12 arquivos do inventário instalado mantiveram os hashes SHA-256. O tronco preparado e as cópias restauradas coincidiram com `d99f55483b2c389f3b8be7426bfea8d41e79f9e037f162d143d1db525e496538`. As duas cópias de trabalho foram removidas, uma da rodada anterior e a outra criada temporariamente nesta. Também foram removidos os caches de compilação da GPU gerados nas pastas das duas rodadas. Não restou nenhum GGUF no laboratório.

As métricas e as diferenças reversíveis permanecem em `output/qwen4-wsp/run02/`. O relatório está em `report.json`. O SHA-256 de `l3-minus25.npz` é `44bac15ebeb971ea9b86f839ff605060b3e01f9143921076e94dcc2597eb9c89`. Uma próxima tentativa precisará de outra prova inédita.
