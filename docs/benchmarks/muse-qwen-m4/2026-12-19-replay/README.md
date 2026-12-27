# Muse no Mac mini M4 e comparação com a RTX 5070

**Entre os perfis de Muse, o MLX de 3 bits com DFlash2 foi o único a mostrar texto nos 24 pedidos em ambas as rodadas.** Com o motor Rust e MLX C++, chegou a 15,16 e 15,43 tokens/s nas entradas curtas e a 12,19 e 12,59 nas longas. O pico do alocador MLX foi de 12,94 GiB, com pressão normal e sem novas páginas enviadas ao swap. Nas longas, a espera mediana pelo primeiro texto ainda foi de 45,08 e 44,45 segundos. A [avaliação de fidelidade](mlx-lab/README.md#fidelidade-das-quantizações) encontrou perplexidade 20,8% maior que a do controle MLX de 4 bits. O resultado favorece esse perfil para estudar o Muse com saídas limitadas. A perda de fidelidade e a demora nas entradas longas desaconselham promovê-lo a padrão.

A prioridade mudou para o Qwen4. A [comparação de respostas e latências](respostas.md) separa os dados da RTX dos [oito pedidos em comum com a primeira campanha no Mac](respostas.md#os-oito-pedidos-também-medidos-com-qwen4-no-mac). Nesse recorte histórico, o Qwen4 de 3 bits no oMLX atingiu 44,89 e 43,32 tokens/s, com primeiro texto em 0,37 e 9,38 segundos. A [campanha seguinte do Qwen4](../2026-12-20-qwen4/) usa também uma bateria de 53 pedidos. Os totais e as pontuações dessas baterias têm denominadores diferentes.

## O que comparar entre Windows e Mac

Na RTX 5070, o Qwen4 **GSQ-RCO Q3_K** no Strata com MTP 3 e raciocínio desligado gerou 119,80 e 121,90 tokens/s. A etiqueta **UD-IQ2_XXS** corresponde ao Muse Glimmer 1.5 30B da Unsloth. O [manifesto](manifest.json) e a [verificação dos pesos e pedidos](respostas.json) confirmam o mesmo GGUF do Muse nos dois computadores. As taxas abaixo são as medianas de cinco curtas e cinco longas com teto de 128 tokens, incluindo raciocínio.

| Controle da RTX | Muse em tokens/s, curta / longa | Uso no relatório |
|---|---:|---|
| [xxs-main](../../muse-rtx5070-2026-12-19/runs/xxs-main.jsonl) | 47,63 / 46,30 | IQ2_XXS sem auxiliar, referência direta em [respostas.md](respostas.md) |
| [dense-main](../../muse-moe-rtx5070/dense-main/results.jsonl) | 47,86 / 46,36 | Outra execução do IQ2_XXS para a [conversão MoE](moe/README.md), usada em `vs_windows_dense` de [comparacao.json](comparacao.json) |
| [windows-muse-main](../../../../scripts/muse-rtx5070/mac/windows-muse-main.jsonl) | 8,05 / 6,36 | [UD-Q4_K_XL com DFlash2 e divisão CPU/GPU](../../../muse-glimmer-vs-qwen4-rtx5070.md) |

O Muse IQ2_XXS no M4 sem auxiliar gerou 7,56 e 7,62 tokens/s nas curtas e 7,50 e 7,53 nas longas. As duas rodadas exibiram texto em 21/24 pedidos, tanto quanto a referência direta da RTX. Os dois ambientes usaram llama.cpp b13514, KV F16, uma sequência e esforço `low`. A RTX usou CUDA com cópia dos pesos e embedding na GPU. O M4 usou Metal com arquivo mapeado e consulta de embedding na CPU. O [protocolo conferido](protocol.json) fixa os textos e os limites. Tokenizador, template, motor e raciocínio variam entre famílias.

## Quais mudanças ajudaram o Muse no M4

A [bateria principal](tabelas.md#totais-da-série-principal) teve seis pares de perfis, cada par repetido em ordem inversa, e duas execuções adicionais para o MoE. Em todas as 26 execuções houve nove acertos estritos e três listas JSON válidas. Isso mede apenas as respostas com gabarito. O código e o manual não passaram por uma avaliação funcional. As taxas incluem raciocínio e uma saída com texto ainda pode estar truncada.

| Candidato | Ganho de geração A / B | Texto visível em cada rodada, controle → candidato | [Decisão pelos critérios pareados](criterios.json) |
|---|---:|---:|---|
| IQ2_XXS + DFlash2, janela 7 | +75,03% / +73,80% | 21 → 22 | Perdeu `short-1` nas duas ordens |
| UD-Q4_K_XL + DFlash2, janela 7 | +95,98% / +95,65% | 20 → 20 | Passou, 18 textos idênticos |
| INT4-Q4_K + DFlash2, janela 3 | +57,70% / +59,55% | 20 → 20 | Passou, 20 textos idênticos |
| MLX-LM 4 bits + fusão, SSD e DFlash2 | +138,95% / +144,35% | 16 → 17 | Passou, três mudanças simultâneas |
| Rust e MLX C++ 4 bits + DFlash2 | +153,07% / +154,42% | 17 → 17 | Perdeu `short-3` nas duas ordens |
| Rust e MLX C++ 3 bits + DFlash2 | +62,37% / +67,41% | 23 → 24 | Passou, 16 textos idênticos |

O ganho é a média geométrica das razões de geração curta e longa frente ao respectivo controle. Cada linha usa um controle próprio. Nos dois pares nativos a fusão e o embedding em disco estavam ativos nos dois lados. As [regras de aprovação](tabelas.md#controle-pareado) avaliam perdas por pedido. Elas não exigem conteúdo idêntico, nem garantem memória suficiente ou qualidade em outros contextos.

- O **nativo de 4 bits com DFlash2** teve a maior geração, de 18,53 a 18,69 tokens/s nas curtas e de 14,65 a 14,83 nas longas. Nenhuma das cinco longas exibiu texto em cada rodada. Os 17 textos visíveis coincidiram por hash com o MLX-LM de 4 bits também com DFlash2. Ambos atingiram pressão de memória 2. Os [testes de paridade e de reversão do cache](apple-native/dflash2.md) e a bateria completa cobrem comprimentos diferentes.
- A [análise Metal](metal/README.md) encontrou as 417 multiplicações densas no MTL0. Em uma sondagem, mover o embedding para a GPU alterou a mediana de 7,48 para 7,49 tokens/s. O perfil de offload parcial caiu para 6,33. A redução sequencial atingiu 104,27 GB/s. Com 14,91 GB de matrizes Q4 por passo, uma leitura por token a essa taxa daria 6,99 tokens/s, perto dos 6,70 a 6,80 observados no UD-Q4_K_XL sem auxiliar. A verificação especulativa em bloco pode reutilizar os pesos. No IQ2_XXS, apenas 3,26% dos bytes dessas matrizes usam o formato IQ2_XXS.
- O [protótipo nativo](apple-native/README.md) poupou 721,42 MiB no pico MLX usando o embedding em disco. A fusão sozinha mudou a geração em menos de 1% no ensaio de 16 tokens. A [comparação das interfaces](bindings/README.md) também validou MLX-C e Swift. O núcleo de inferência é nativo. A preparação dos IDs e a ponte HTTP ainda usam Python no laboratório.
- Nos [ensaios MLX](mlx-lab/README.md), o Q8 do KV e o oMLX ficaram próximos do controle de 4 bits na triagem. A solicitação de DFlash2 no oMLX não forneceu contadores de aceitação nessa série. O perfil misto acertou só 5/9 questões e o de 2 bits falhou no aquecimento via HTTP. A perplexidade do MLX afim de 2 bits foi 390,43, frente a 5,56 do GGUF IQ2_XXS no mesmo texto. Os formatos e as distribuições de bits são diferentes.
- A [conversão MoE](moe/README.md) funcionou nas 52 camadas. O aluno reteve todos os pesos e calculou 77 de 78 blocos FFN. A geração e a visibilidade caíram frente ao controle no mesmo binário. O custo de roteamento e a pequena fração poupada limitaram o benefício possível.

## Alcance e auditoria

O [Mac mini M4](manifest.json) tinha 24 GiB, dez núcleos de CPU e dez de GPU, macOS 26.7.3 e Metal 4. As cargas registradas no [resumo](resumo.json) vão de 19/12 às 16h21 até 20/12 às 01h04 no horário de São Paulo. O [JSONL](resultados.jsonl) contém 918 registros de 84 execuções completas, com 84 aquecimentos e 834 medições. Há quatro [rastreios](grafos.json) e seis cargas sem série válida adicionais no resumo. O [registro de processos](processos.json) inclui a tentativa interrompida do controle INT4-Q4_K e as primeiras tentativas da referência nativa. A [reprodução](reproducao.md) detalha os descartes, a preparação e a auditoria.

Com a mudança de prioridade para o Qwen4, os planos adicionais de visibilidade com 512 tokens ficaram sem execução. A única tentativa com o verificador nativo `normalized` parou em pressão 4 durante a carga. A causa das diferenças de visibilidade permanece aberta. O [laboratório do Qwen4](apple-qwen/README.md) registra a verificação de layout da cabeça MTP e testes sintéticos de hiperconexões. Os resultados de inferência desta pasta são do Muse. Nenhum perfil foi promovido.
