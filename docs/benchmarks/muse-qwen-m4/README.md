# Muse Glimmer 1.5 30B e Qwen4-35B-A3B no Mac mini M4

[**Cache do Strata no M4 em 24/12/2026**](2026-12-24-strata-cache/README.md) compara o orçamento adaptativo ao manual de 64 no Q3_K sem MTP. A comparação inclui quatro partidas de 53 pedidos, as tentativas interrompidas e a medição separada sob pressão de memória.

[**Qwen4 de 3 bits com HC3 e raciocínio alto**](2026-12-20-hc3-high/README.md) compara nove séries físicas. Em 1.024 tokens, o primeiro texto curto passou de 0,37 s em `off` a 4,10 s em `high`. O controle acertou 14/36 por conteúdo e o modo alto acertou 11/36.

**Atualização de 20/12/2026.** A [bateria original de 53 pedidos do Qwen4](2026-12-20-qwen4/README.md) passou a orientar a escolha diária. O oMLX de 4 bits com 75% dos especialistas residentes empatou com o Strata Q3_K em conteúdo (21/36) e teve a menor latência mediana entre os dois. O [relatório do Muse](2026-12-19-replay/README.md) permanece separado. Abaixo está a referência histórica anterior à nova bateria.

**19 de dezembro de 2026 · macOS 26.7.3 · M4 com 24 GiB · inferência de texto local**

## O que usar

**Qwen4.** Para tarefas com correção automática, o primeiro candidato é **llama.cpp Metal Q2_K com MTP Q4_0 de até três propostas**. Acertou 7/8 questões e 2/3 listas, com 28,30 tok/s na geração curta e 30,27 na longa. Sem auxiliar, a entrada longa terminou em 14,04 s contra 14,51 s com MTP. Para geração de prosa, o oMLX 3 bits sem auxiliar atingiu 44,89 e 43,32 tok/s, mas acertou 4/8 e 0/3 listas. DFlash2 levou as listas do oMLX a 52,61 tok/s sem recuperar acertos.

No MLX-LM, agrupar as leituras da PLE preservou as 40 respostas comparadas nas duas duplas de rodadas. Os ganhos médios geométricos foram 11,93% e 3,07%. A segunda medição ficou abaixo do critério de 5% para mudar o padrão.

**Muse Glimmer 1.5.** Para texto no M4, o **llama.cpp Metal com INT4 Q4_K e DFlash2 de até três propostas** manteve os 12 hashes do controle e acertou 7/8. As taxas foram 8,01 e 7,67 tok/s. A resposta curta terminou em 19,41 s e a longa em 55,30 s. Para a curta, o menor tempo observado foi o do ExecuTorch da Meta com DFlash2, 17,11 s, mas a longa levou 61,04 s e os hashes de velocidade divergiram do controle desse motor. Para carregar menos pesos, o UD-Q2_K_XL economizou 3,25 GB de arquivo em relação ao Q4 e também acertou 7/8.

**Conversão do Muse em MoE.** Não recomendo descartar grupos de neurônios diretamente. Mesmo selecionando os melhores dois grupos contíguos entre oito com acesso à saída densa, o erro relativo mediano por entrada e camada foi de 68,54% a 77,18%. Os [nove ensaios numéricos](groups.jsonl) medem a saída local de três camadas, sem treinar um roteador.

As configurações são candidatas para reprodução. O experimento manteve os perfis do desktop e os modelos existentes. O caminho de produção do MLX Pilot continua usando o mesmo corretor. O agrupamento de leituras da PLE precisa ser solicitado explicitamente.

## Qual foi o teste

**Atualização da segunda rodada.** O commit [c1f3f70](https://github.com/MLX-Pilot/MLX-Pilot/commit/c1f3f70) trouxe o [protocolo original](../../../scripts/muse-rtx5070/mac/PROMPT-MAC-MINI.md), a suíte e os sete JSONL de referência. A [repetição no M4](2026-12-19-replay/README.md) resolve a pendência do protocolo sem precisar do ZIP e mantém separadas as duas séries. Apenas cinco curtas e três longas coincidem em texto e limite entre as baterias principais. Os templates e modos de raciocínio também afetam o resultado.

O pacote solicitado `Muse-Qwen4-Mac-mini.zip` e seu `PROMPT-MAC-MINI.md` não estavam disponíveis na primeira execução. A referência reproduzível foi o [plano histórico do projeto em Rust](../../../crates/engine-builder/src/bench.rs), conferido com o pacote anterior `MLX-Pilot-benchmark-v1.zip` e a captura local `inference-v1`. Os 20 arquivos JavaScript do pacote anterior coincidem byte a byte com os do repositório. O teste novo dispensa Node.js. Os hashes das mensagens e os limites coincidem nos 23 primeiros pedidos da bateria de 37. Os 14 casos adicionais de código, raciocínio, conversa, documentos, Python e prosa ficaram fora desta campanha.

Foram **350 pedidos em 24 rodadas**, com 24 aquecimentos incluídos. Duas rodadas do oMLX executaram os 23 casos. Outras sete executaram os primeiros 20, treze fizeram triagens de 12 pedidos e duas mediram as listas após um aquecimento. As medianas excluem o aquecimento. As oito perguntas de resposta curta servem como verificação limitada de acertos. Não há avaliação humana da prosa.

Uma sequência por vez, temperatura zero e orçamento de 4.096 tokens. As entradas curtas e longas pedem 128 tokens de saída. As questões objetivas permitem 32, e as listas de 60 produtos, 3.072. O teste de Muse força o canal de resposta direta em cópia privada do template. Não cobre conversa com raciocínio livre, visão ou múltiplos usuários. Não foi executado código gerado pelos modelos.

O M4 mostrou um conjunto de trabalho recomendado de aproximadamente 17,76 GiB. A paginação da tabela de n-gramas do Qwen4 permitiu usar pesos maiores que a RAM. Na comparação MLX-LM, foram 8,34 GiB mapeados e pico de 15,22 GiB no alocador. Somar esses números ao RSS superestimaria o uso. Houve swap de sistema e alguns ensaios coincidiram com downloads. O [manifesto](manifest.json) identifica cada caso em `lab_downloads`. Não houve duas inferências simultâneas do laboratório. As triagens de Muse têm uma única observação por entrada de velocidade. Pequenas diferenças pedem repetição.

## Validação local

Passaram os 24 testes Rust de `mlx-engine-builder` com todos os alvos, sete testes dos adaptadores e do agrupamento e três do validador. A formatação do workspace e o Clippy do pacote com avisos tratados como erros passaram. O plano exportado e o resumo reconstruído coincidiram byte a byte com os arquivos publicados. A verificação dos 13 arquivos locais do Qwen4 MLX de 3 bits confirmou os tamanhos e hashes do manifesto.

## Comparação com o Windows

A [medição anterior da RTX 5070](../../strata-calibracao-qwen4.md#validação-do-perfil-salvo) usou o i5-11400F, 32 GiB de RAM e 12 GB de VRAM. Com Strata v0.2.32, GSQ-RCO Q3_K, MTP de até três tokens e KV int8, a máquina registrou **89,0 tok/s** na geração curta, **108,1** na longa e **193,9** de mediana nas três listas válidas. Os dados são históricos. Mudaram pesos, motor, tratamento do cache e ambiente. Uma razão entre esses números e os do Mac confundiria as diferenças do software com o efeito do hardware.

Para um par Metal e CUDA comparável no próximo ensaio do Windows, use a mesma revisão do llama.cpp e os mesmos hashes de GGUF, templates, mensagens e limites. Comece com Qwen4 Q2_K com PLE sob demanda e depois acrescente MTP Q4_0 ou DFlash2 Q4_K_M em sessões separadas. Para Muse, comece pelo Q2 e meça quanto do Q4 oficial cabe na GPU com e sem auxiliar. Registre o número de camadas na GPU, pico de VRAM total, tráfego PCIe e RAM do processo. Aumentar a fração do modelo na CPU altera a comparação. O Q4 oficial de Muse ocupa 15,69 GB antes do cache e do auxiliar.

Repita cada candidato na ordem controle, candidato, candidato, controle, sem transferências de pesos. Use o [cliente Rust](../../../crates/engine-builder/examples/portable_http.rs) ou exporte os mesmos prompts para o motor a testar e passe as respostas em memória ao [corretor Rust](../../../crates/engine-builder/examples/portable_cases.rs). Separe as taxas nativas da duração até a resposta final e conte listas válidas. A repetição de 64 tokens favorece a especulação e pode confundir ganhos de cache com ganhos do motor.

## Arquivos

- [Comparações e medições](comparacoes.md) e [pesquisa com fontes e alternativas para a RTX](pesquisa.md).
- [Reprodução e validação](reproducao.md) com os comandos, critérios e versões.
- [Manifesto](manifest.json), [plano compartilhado](plan.json) e [resumo reproduzível](summary.json).
- [Amostras JSONL](runs) com hashes das respostas e [contadores do DFlash2 do oMLX](omlx-drafting.json).
