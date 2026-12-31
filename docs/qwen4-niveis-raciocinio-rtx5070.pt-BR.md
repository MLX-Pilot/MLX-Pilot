# Qual nível de raciocínio usar no Qwen4 do MLX Pilot?

[English](qwen4-niveis-raciocinio-rtx5070.md) · Português (Brasil)

Medição local de 20 de dezembro de 2026 na RTX 5070 de 12 GB, com o Qwen4-35B-A3B GSQ-RCO Q3_K original.

**Low é o melhor padrão para uso diário nesta bateria.** Custou 2,49 segundos e 328 tokens por acerto. **High é a melhor escolha quando errar uma decisão custa caro.** Ele resolveu mais 17 questões que o Low, com 0,54 s a mais na resposta mediana. O Extra High acertou uma questão a mais que o High. A diferença foi pequena demais para distinguir uma vantagem consistente.

## Prova principal

As 240 perguntas em português formam 120 pares. Cada par altera uma regra, como a ordem de desempate, a versão máxima ou o prazo de compra. Cada família tem 80 questões. A última coluna exige acertar as duas variantes de um mesmo problema.

| Perfil | Saldos e desempates | Revisões | Compras | Acertos | Precisão | Pares completos |
|---|---:|---:|---:|---:|---:|---:|
| Off | 0 | 8 | 3 | 11/240 | 4,6% | 0/120 |
| Low | 62 | 77 | 72 | 211/240 | 87,9% | 94/120 |
| High | 74 | 77 | 77 | 228/240 | 95,0% | 109/120 |
| Extra High | 73 | 78 | 78 | 229/240 | 95,4% | 110/120 |

Dos 17 acertos líquidos a mais do High sobre o Low, **12 vieram de saldos e desempates**. Nessa família a resposta mediana passou de 2,50 s para 3,66 s. Em revisões ambos acertaram 77, com medianas de 1,65 s e 2,00 s.

O corretor de conteúdo exige o resultado correto sem valores concorrentes. Em uma lista, tanto a ordem dos IDs quanto a soma precisam estar certas. Uma resposta com mais de um candidato pode ser rejeitada mesmo quando termina no correto. O corretor encontrou 20 conflitos no Off, dois no Low, nenhum no High e um no Extra High.

### O que acontece quando o modelo pensa mais

| Mudança | Erros corrigidos | Acertos perdidos | Saldo | Variação em pontos percentuais | Intervalo de 95% |
|---|---:|---:|---:|---:|---:|
| Low → High | 25 | 8 | +17 | +7,08 | +2,92 a +11,25 |
| Low → Extra High | 28 | 10 | +18 | +7,50 | +2,50 a +12,50 |
| High → Extra High | 7 | 6 | +1 | +0,42 | −2,92 a +3,75 |

O Extra High usou mais tokens internos que o High em **142 das 240** questões. Nessas 142, corrigiu seis respostas e perdeu duas. Das seis perdas no conjunto inteiro, quatro ocorreram com menos tokens internos. Portanto, aumentar o nível às vezes piorou a resposta, mas os dados não permitem atribuir a piora ao tempo pensando.

Em `low-final-decisoes-22-0`, era preciso comprar 11 itens de um fornecedor com entrega em até oito dias. Com 434 tokens de raciocínio, High escolheu F52, com 11 em estoque e custo de 11 × 34 + 2 = 376. Com 497 tokens, Extra High escolheu F89, que só tinha dez unidades.

Os intervalos usam 10 mil reamostragens dos pares completos dentro de cada família. Medem a variação entre casos desta prova. Uma execução por nível não estima a variação entre repetições do próprio modelo, que pode mudar respostas com MTP mesmo à temperatura zero.

### Respostas aproveitáveis por uma automação

O critério estrito também exige o formato solicitado, por exemplo um ID sozinho ou JSON puro. A coluna final simula remover somente um par de marcadores Markdown que envolve toda a resposta. É uma análise separada, sem alterar a nota ou o aplicativo.

| Perfil | Corretas no formato exigido | Só bloco de código extra | Só negrito extra | Após remover esses marcadores |
|---|---:|---:|---:|---:|
| Off | 9 | 0 | 2 | 11 |
| Low | 129 | 61 | 21 | 211 |
| High | 52 | 64 | 102 | 218 |
| Extra High | 17 | 60 | 139 | 216 |

Para quem precisa consumir diretamente a saída, o Low seguiu melhor o formato. No High, o conteúdo estava certo em 228 questões, mas 166 dessas respostas só precisavam perder os marcadores para passar pelo critério estrito.

## Tempo e custo da prova principal

| Perfil | Até o texto visível¹ | Até terminar¹ | P95 até terminar | Tokens/s de geração¹ | Tempo das 240 | Segundos/acerto |
|---|---:|---:|---:|---:|---:|---:|
| Off | 0,83 s | 0,88 s | 2,09 s | 175,8 | 249,4 s | 22,67 |
| Low | 2,16 s | 2,23 s | 2,83 s | 220,2 | 525,0 s | 2,49 |
| High | 2,72 s | 2,77 s | 4,37 s | 214,1 | 689,8 s | 3,03 |
| Extra High | 2,80 s | 2,83 s | 4,64 s | 218,1 | 710,7 s | 3,10 |

¹ Mediana por pedido. A primeira coluna considera apenas respostas com texto visível, 239 no Low. O P95 é o tempo dentro do qual terminaram 95% dos pedidos. A geração inclui tokens internos. O tempo total inclui processamento da entrada e espera pelo fim da resposta, com o modelo já carregado.

| Perfil | Tokens gerados | Desses, raciocínio | Média por resposta | Tokens/acerto | Tokens/s incluindo a entrada no tempo |
|---|---:|---:|---:|---:|---:|
| Off | 10.064 | 0 | 41,9 | 914,9 | 40,4 |
| Low | 69.214 | 64.955 | 288,4 | 328,0 | 131,8 |
| High | 103.024 | 94.980 | 429,3 | 451,9 | 149,3 |
| Extra High | 108.907 | 99.374 | 453,8 | 475,6 | 153,2 |

O custo por acerto divide o tempo ou os tokens de **todas** as respostas pelo número de acertos. Assim, os erros também custam. A taxa de geração caiu menos de 3% do Low para o High. A principal diferença foi o volume gerado, 49% maior no High. Os 17 acertos líquidos adicionais do High custaram 164,8 s no total, cerca de 9,7 s por erro evitado. O Extra High consumiu mais 5.883 tokens e 20,9 s que o High para obter um acerto líquido a mais.

### Energia da GPU

O contador acumulado de energia da NVIDIA começou durante a série Off. A comparação usa o mesmo trecho nas três séries novas, da questão 61 à 240, com leituras de fronteira após as respostas 60 e 240. O Low anterior não teve essa medição.

| Perfil | Energia em 180 questões | Acertos nesse trecho | Wh/acerto |
|---|---:|---:|---:|
| Off | 4,15 Wh | 9 | 0,461 |
| High | 20,08 Wh | 170 | 0,118 |
| Extra High | 21,24 Wh | 172 | 0,123 |

As leituras NVML incluem toda a atividade da placa, com pequena imprecisão nas fronteiras de amostragem. Não medimos o computador na tomada. Para obter um valor em reais seria preciso conhecer o consumo total e a tarifa de energia.

## Outras baterias

| Bateria | Off | Low | High | Extra High |
|---|---:|---:|---:|---:|
| Diagnóstico, de 60 | 17 | 56 | 60 | 58 |
| Mesmo diagnóstico com dicas, de 60 | 21 | 54 | 57 | 60 |
| Validação com mudança na ordem das colunas, de 60 | 4 | 48 | 56 | 55 |
| Mesma prova principal com dicas, de 240 | 31 | 212 | 232 | 228 |
| Regressão automática, de 30 | 14 | 22 | 21 | 22 |
| Regressão com revisão de conteúdo, de 30 | 22 | 30 | 30 | 30 |
| Prova histórica, de 9 | 6 | 9 | 9 | 9 |
| Prova histórica no formato exato, de 9 | 1 | 5 | 4 | 4 |
| Listas JSON de dez produtos, de 3 | 3 | 3 | 3 | 3 |

As dicas lembravam a ordem das operações, como conferir estoque e prazo antes de calcular o desconto. Com elas, **High acertou 232/240**, incluindo as 80 compras, com 97.102 tokens e mediana de 2,73 s. Corrigiu dez erros e perdeu seis acertos. O intervalo de 95% para essa mudança vai de −1,67 a +5,00 pontos percentuais. O ganho observado precisa de confirmação em perguntas inéditas. Já o Extra High corrigiu oito erros e perdeu nove acertos, caindo de 229 para 228. As dicas ficaram só no teste.

Na regressão, os oito problemas matemáticos tinham conclusão certa nos quatro níveis. O corretor penalizou as contas intermediárias. Também rejeitou uma resposta correta do High em português por ela citar a outra alternativa. A revisão preservou como erros cinco listas de programação incorretas e três respostas contraditórias do Off. As notas automáticas permanecem registradas.

### Velocidade com respostas abertas

Cada série teve duas passagens de cinco entradas curtas, cinco longas, um pedido de código e um de manual. A tabela usa medianas por pedido. Só medimos o desempenho nessa etapa.

| Perfil | Curta, tokens/s | Curta, duração | Longa, tokens/s | Longa, duração | Código, duração | Manual, duração |
|---|---:|---:|---:|---:|---:|---:|
| Off | 131,3 | 7,86 s | 142,6 | 9,92 s | 45,67 s | 14,88 s |
| High | 148,3 | 10,14 s | 167,5 | 22,77 s | 68,54 s | 28,94 s |
| Extra High | 158,6 | 6,83 s | 173,5 | 24,19 s | 69,90 s | 26,65 s |

Nas entradas longas, o Extra High gerou em média 3.665 tokens contra 3.336 do High. A taxa maior não compensou todo o texto adicional. Nas curtas, o Extra High gerou menos tokens e terminou antes. A referência antiga do Low media somente os primeiros 128 tokens em entradas curtas e longas, com 141,5 e 166,6 tokens/s. Os pedidos de código e manual do Low paravam em 512. As durações antigas não são comparáveis às respostas completas.

## Como foi medido

- A [rodada anterior](qwen4-wsp-low-rtx5070.pt-BR.md) forneceu o Low original. O Off anterior usou outra bateria. Por isso, o teste novo executou Off, High e Extra High, os três perfis restantes do modelo. O Strata agrupa `medium` com `high` e `max` com `xhigh`.
- Cada nível novo teve 726 medições, somando 2.178. Há perguntas repetidas com instruções adicionais e duas passagens de velocidade. O placar principal usa exclusivamente as 240 perguntas sem dicas. Aquecimentos e tentativas substituídas ficam fora dos totais.
- Windows, Strata 0.2.32, motor CUDA 0.1.81, MTP 3, KV INT8, temperatura zero, pedidos em série, sem cache de conversa. Os testes de qualidade usaram janela de 4.096 tokens. A verificação compara IDs, hashes das perguntas, o modelo e os parâmetros do protocolo.
- O cliente novo deixou o motor gerar até encerrar, sem teto de resposta, orçamento de raciocínio ou reserva forçada para a resposta final. Três pedidos de código esgotaram a janela inicial de 8.192 tokens. Foram repetidos integralmente com 16.384 e terminaram, um em High e dois em Extra High. O maior gerou 14.295 tokens. A tabela de duração considera a tentativa completa.
- No Low anterior, uma questão principal esgotou o limite de 512 tokens. Excluindo-a de todos os perfis, os resultados em 239 são 11, 211, 227 e 228. A ordem permanece a mesma. O limite antigo também afetou uma resposta do diagnóstico, duas da validação e uma da prova com dicas, além das medições de velocidade. Na prova principal, 71 respostas do High passaram de 512 tokens e no Extra High foram 88. O ensaio compara os perfis como executados e não isola totalmente o efeito do limite anterior.
- Todas as 2.178 medições novas terminaram com `finish=stop` após as três repetições de código. Os 12 arquivos do inventário instalado mantiveram os mesmos hashes SHA-256 da campanha original. O laboratório ficou sem arquivos GGUF e o perfil padrão do Pilot continua em Low com MTP 3.

Veja as [instruções de reprodução](../scripts/qwen4-wsp/README.pt-BR.md#comparar-os-níveis-do-qwen4-original). Os resultados locais ficam em `output/qwen4-wsp/effort01`. O painel `comparacao.html` filtra a prova principal por família e permite retirar a questão incompleta do Low. O arquivo `comparison.json` contém as métricas automáticas de todas as séries.
