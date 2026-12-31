# Calibração local do Qwen4 no MLX Pilot

[English](strata-calibracao-qwen4.md) · [Benchmark independente de aquecimento CUDA](integration/rtx5070-synthetic.pt-BR.md)

## No aplicativo

Abra **Motores de inferência**, selecione o Qwen4 GSQ-RCO Q3_K preparado pelo Strata e confira a compatibilidade. Pare a sessão do Strata e ajuste os limites de tempo e memória. No Windows com CUDA 13 e GPU sm_120, escolha [**Calibrar Strata · 4K**](plano-motores-de-inferencia.pt-BR.md#calibração-do-strata-em-4k) para comparar perfis sem precisar de um compilador. Com o kit CUDA compatível, **Construir e testar** também compara o kernel especializado. As duas opções usam perfis privados e pedem confirmação para aplicar uma recomendação. O desktop dispensa Node.js e npm nesse fluxo. O Strata usa seu próprio Python para o Control.

Consulte o [relatório dos motores](resultado-motores-de-inferencia.pt-BR.md) para ver os critérios e os resultados do aplicativo. A seguir está o procedimento original de medição, preservado para comparar com os testes históricos.

## Calibração histórica por parâmetros

O [calibrador de terminal](../scripts/strata-profile-bench.mjs) compara perfis do Strata pelo mesmo daemon Rust usado no chat. O objetivo é reduzir o tempo de resposta individual sem perder acertos. O programa opera com pesos locais e com os motores já instalados. Ele só muda o tamanho do bloco de leitura da entrada (`--prefill`) e a reserva de VRAM (`--vram-reserve-mib`).

**Resultado local.** No [perfil salvo na RTX 5070](#validação-do-perfil-salvo), três listas JSON de 60 itens atingiram mediana de 193,9 tokens/s na geração e 189,0 de ponta a ponta. Para prosa em português, as medições foram bem menores. A reserva passou de 1.536 para 1.024 MiB. O modelo continua sendo o Q3_K com MTP.

Para medir outros motores com os mesmos prompts e comparar qualidade, latência e memória, use a [suíte de benchmarks de inferência](benchmark-inferencia.pt-BR.md).

### Como reproduzir no repositório

Os utilitários históricos ficam no código-fonte e foram retirados dos novos instaladores e portáteis. Para executar os scripts, use Node.js 22, o daemon do MLX Pilot em loopback e Strata v0.2.37 parado. Feche conversas ativas e aguarde o fim de downloads e compilações. Mantenha os aplicativos que normalmente usa, sem mudar a carga durante a comparação. Reserve o daemon para o teste.

O modelo precisa estar preparado com contexto 4.096, perfil manual existente (`drafting: "mtp"` ou `drafting: "dflash2"`, `mtp: true`, `qwen4_mtp_mode: "on"`) e identificação de hardware disponível. O caminho é relativo à pasta `models` do daemon. A ferramenta reconhece o primeiro arquivo de pesos (`00001-of-00002.gguf`) dos quatro GSQ-RCO K-quant do Qwen4 35B A3B. O calibrador preserva o método de drafting escolhido. Para DFlash2, o pacote oficial já deve estar instalado. Esta versão foi exercitada na RTX 5070 com Q3_K. Para outras famílias e modos, consulte a [seleção de drafting](strata-drafting.pt-BR.md).

No PowerShell, abra a raiz do repositório e ajuste o diretório de dados e a porta. Escolha uma pasta de saída nova e gravável fora do aplicativo. O desktop registra o endereço local em `logs/desktop.log` e pode usar uma porta dinâmica.

```powershell
$data = 'G:\MLX-Pilot-Local\MLX-Pilot-Data'
$model = 'qwen4-35b-a3b-q3_k\Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf'
$daemon = 'http://127.0.0.1:11435'
$out = Join-Path $HOME "qwen4-$(Get-Date -Format yyyyMMdd-HHmmss)"
node scripts/strata-profile-bench.mjs --data $data --model $model --daemon $daemon --output $out
Get-Content -LiteralPath "$out/selection.json"
```

Por padrão, a execução só gera um relatório. Para aplicar o vencedor, adicione `--apply` à chamada do Node com uma pasta de saída nova. A ferramenta repete as medições antes de gravar. Cada JSON contém tempos, contagens, hashes das respostas e resultados de correção. O relatório de seleção inclui a impressão digital do daemon e o SHA-256 do perfil original. Mantenha esses dados locais.

- Durante cada inicialização, o script instala o perfil de teste temporariamente e restaura o original antes das perguntas. Ele confere no log os parâmetros efetivos e verifica geração, modelo, contexto, modo e identidade da máquina. Não abra outro chat durante o teste.
- Uma cópia exclusiva `*.json.calibrating` protege a recuperação. Ctrl+C solicita cancelamento após a operação em curso. Se o processo for encerrado à força, pare o Strata, confirme que o calibrador terminou, compare o perfil com essa cópia e restaure o original se necessário antes de remover a trava.
- Ao aplicar, o arquivo `*.json.<16 primeiros dígitos do SHA-256>.bak` guarda o original na mesma pasta de `strata/profiles`. Para desfazer, com o motor parado, confira o hash com `Get-FileHash` e restaure o conteúdo do backup no JSON correspondente. A próxima inicialização lê a mudança. O script recusa sobrescrever um backup existente.

## Decisão e limites

Cada partida fria do motor gera 20 solicitações sequenciais com temperatura zero e raciocínio desligado. A [sonda](../scripts/strata-profile-probe.mjs) aquece uma vez, repete três vezes um texto em inglês (64 tokens de saída), alterna cinco entradas curtas com três longas em português (128 tokens de saída) e corrige oito questões breves. As entradas longas têm cerca de 2.800 tokens. As repetições ficam fora da decisão. Entradas avaliadas precisam ter zero tokens reutilizados. O teste interrompe a comparação se uma geração de velocidade terminar antes do limite.

O script testa 4.096/1.024, 1.024/1.536, 1.024/1.024, 512/1.024, 256/1.024 e automático/1.024, em tokens por bloco de entrada e MiB reservados. A configuração atual entra primeiro. A regra de [tempo total e geração](plano-motores-de-inferencia.pt-BR.md#calibração-do-strata-em-4k) combina as medianas de entradas curtas e longas. Exige-se também preservar cada acerto da referência. O melhor perfil elegível roda outra vez antes de uma nova referência em ordem inversa. Se não repetir a vitória, o perfil original fica ativo.

A [taxa do Strata](https://github.com/Niko1221/Strata/blob/v0.2.32/terminal/serve/server_parts/core.py#L360-L394) divide tokens de saída pelos segundos de decodificação do motor. A espera pelo primeiro texto visível (TTFT) e a duração total são medidas pelo cliente a partir do envio da solicitação, sem a inicialização do motor. O [guia de métricas da NVIDIA](https://docs.nvidia.com/nim/benchmarking/llm/metrics) distingue essas grandezas. A taxa agregada de várias conversas também é outra medida. Para reproduzir uma marca de terceiros, guarde os hashes dos pesos, versões, prompt exato, tokens de entrada e saída, histórico reaproveitado, paralelismo, amostragem, uso de raciocínio e definição do cronômetro.

## Medições na RTX 5070 de 12 GB

Teste local em Windows com Core i5-11400F, 32 GiB de RAM, driver 621.01 e PCIe 4.0 x16 medido em cerca de 26 GB/s para a GPU. Pesos [ISTA-DASLab GSQ-RCO Q3_K](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF), tabela PLE padrão, cache KV int8, contexto 4.096, uma sequência por vez. O servidor usado foi o daemon Rust local com os dados do portátil. Sem requisições de imagem, raciocínio oculto ou paralelismo. Os testes rodaram com os outros aplicativos do usuário abertos.

### Sete partidas pelo daemon

O Strata v0.2.32 usou o executável CUDA 13 `strata.exe` 0.1.81, com MTP de até três tokens. Cada linha mostra medianas em tokens/s, TTFT e tempo total de uma resposta de 128 tokens com entrada longa. A última coluna é o pico de VRAM da placa inteira, amostrada via NVML a cada 400 ms. A coluna de repetição mede 64 tokens de saída, com 36 de 41 tokens da entrada reutilizados.

| Bloco (tokens) / reserva (MiB) | Curta | Longa | Repetida | Leitura longa | TTFT longa | Total longo | VRAM (GiB) |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1024 / 1536 inicial | 74,5 | 81,5 | 79,0 | 389 | 7,16 s | 8,75 s | 10,49 |
| 1024 / 1024 | 97,3 | 95,9 | 154,8 | 461 | 6,09 s | 7,36 s | 11,22 |
| 512 / 1024 | 104,2 | 93,3 | 115,8 | 287 | 9,70 s | 11,39 s | 11,17 |
| 256 / 1024 | 79,3 | 75,9 | 88,3 | 134 | 20,79 s | 22,47 s | 11,18 |
| auto / 1024 | 90,2 | 82,9 | 158,5 | 807 | 3,58 s | 4,78 s | 11,14 |
| 1024 / 1024 confirmação | 68,8 | 79,3 | 105,2 | 335 | 8,58 s | 10,18 s | 11,11 |
| 1024 / 1536 controle | 70,3 | 60,7 | 95,5 | 330 | 8,72 s | 10,82 s | 10,58 |

O perfil 1024 / 1024 passou nas duas comparações. A média geométrica das razões de velocidade foi 1,240 na triagem e 1,131 na confirmação. Nesta última a geração curta caiu 2,1%, a longa aumentou 30,6% e o tempo total curto caiu de 2,63 s para 2,43 s. Todas as partidas acertaram as mesmas sete entre oito questões. A questão de Python sobre `sum(range(2, 11, 3))` falhou no critério estrito. A sonda preservou sete acertos. A amostra é pequena e não permite inferir a exatidão geral do modelo. A primeira das três entradas longas teve queda de geração nos dois pares, apesar do ganho na mediana.

O pico da soma dos conjuntos de trabalho do daemon e filhos foi 7,44 GiB na confirmação e 6,85 GiB no controle, com mínimos de 7,73 e 8,03 GiB de RAM física disponível. Essa soma pode contar páginas compartilhadas mais de uma vez. A reserva maior deixou menos espaço para especialistas na placa. O motor registrou 25,4 e 48,4 GB lidos de arquivos nesses dois testes, incluindo carga e leitura de entradas. São contadores do motor, sem medição direta do tráfego físico no NVMe. A carga externa variou e a impressão digital do hardware permaneceu igual. A diferença entre as rodadas impede atribuir toda a variação de velocidade à reserva de VRAM.

### Exploração direta do motor

A primeira triagem usou o protocolo nativo `--serve` com o tokenizer do Control, uma partida por perfil e 12 solicitações por partida. Houve um aquecimento, três repetições, cinco entradas curtas e três longas, nessa ordem. As categorias são as mesmas da sonda, com ordem diferente. Estes números servem para selecionar hipóteses a repetir pelo daemon.

| Alteração sobre a referência | Curta | Longa | Repetida |
|---|---:|---:|---:|
| MTP 3, bloco 1024, reserva 1536 | 89,4 | 96,2 | 114,5 |
| PCIe rápido | 84,3 | 77,5 | 150,6 |
| Reserva 1024 | 114,8 | 120,0 | 125,7 |
| Reserva 1024 e PCIe rápido | 114,4 | 82,3 | 156,9 |
| Idem, MTP 2 | 120,2 | 96,3 | 141,4 |
| Idem, MTP 4 | 117,7 | 120,9 | 165,0 |
| Reserva 1024 e bloco 256 | 102,9 | 115,5 | 170,9 |
| Reserva 1024, margem de RAM 7 GiB e bloco 512 | 115,9 | 101,4 | 160,5 |
| Reserva 1024, margem 7 GiB e bloco auto | 114,4 | 141,9 | 130,1 |
| Motor 0.1.84, reserva 1024, margem 7 GiB e bloco 512 | 113,7 | 150,3 | 122,7 |
| Idem, com `STRATA_KQP_CUDA_FAST=1` | 123,8 | 131,3 | 150,0 |

O teste de [PCIe rápido](https://github.com/Niko1221/Strata/pull/8859) usou `STRATA_PCIE_FAST_LINK=1`. O perfil de RAM experimental usou `STRATA_RESIDENT_HEADROOM_GIB=7` com `STRATA_RAM_KEEP_GIB=7`. Em todos os testes nativos a espera por memória na inicialização foi desativada. O [Strata v0.2.34](https://github.com/Niko1221/Strata/releases/tag/v0.2.34) foi testado em diretório isolado com o pacote oficial verificado. Os logs de leitura de entrada ainda mostraram 40 camadas FP16. O sinalizador sozinho não comprova execução do kernel int8 nem explica as diferenças de geração.

### MTP e DFlash2

Outra bateria nativa usou o mesmo motor 0.1.81, bloco automático, reserva de 1.024 MiB, margem de RAM de 7 GiB e 58 solicitações por modo. O [DFlash2 da RadixArk](https://huggingface.co/RadixArk/Qwen4-35B-A3B-Dflash2) usou o pacote Q4_0 com seletor Q4, janela 6, confiança 0,35, entrada de bloco e sem fallback. A comparação utilizou o mesmo subconjunto de vocabulário nos dois modos. O log do motor confirmou a ativação do auxiliar. A pontuação estrita exige a resposta completa no formato solicitado, até quando o cálculo final está correto.

| Modo | Curta (5) | Longa (5) | Repetida (3) | Código, prosa e JSON (5 × 256) | Exatas | Escolha única |
|---|---:|---:|---:|---:|---:|---:|
| MTP | 99,5 | 99,4 | 111,8 | 101,5 | 6/24 | 4/12 |
| DFlash2 | 119,3 | 141,5 | 148,1 | 127,2 | 5/24 | 4/12 |

Houve ainda três respostas abertas e um aquecimento por modo. A disponibilidade de RAM afetou as leituras em arquivo, inclusive entre esses dois processos. Um ensaio por modo não permite isolar o efeito do auxiliar.

- Na pergunta de vazão, o DFlash2 gerou 508 tokens a 215,4 tokens/s e chegou a 270 minutos, mas acrescentou explicações quando o pedido exigia só o número.
- Na pergunta dos horários, o DFlash2 gerou 245 tokens a 224,4 tokens/s e respondeu 11h02. A primeira partida simultânea após as 11h era 11h38. O MTP encontrou o horário correto com explicações adicionais. Nenhum dos dois recebeu o ponto de formato nessa questão.
- Na questão de orçamento, o MTP devolveu os itens B, D e E com 17 pontos. O DFlash2 devolveu B, C e D com 20 pontos, perdendo um acerto. Tanto o conteúdo quanto a obediência às instruções importam antes de promover um perfil.

### O que chegou ao chat do MLX Pilot

A segunda série pelo daemon usou três partidas novas, nesta ordem. O DFlash2 escolheu automaticamente o vocabulário latino de 62.102 tokens do Control. A série direta acima usou o de 106.299. Em cada partida, depois das 20 solicitações habituais, repetimos os três cálculos, um gerador de código Python, uma explicação sobre auroras em português e uma lista de produtos em JSON. A tabela mostra geração em tokens/s. Os três últimos campos são medições individuais com teto de 1.024 tokens, sem cache de entrada.

| Perfil com reserva de 1024 MiB | Curta | Longa | Total longo | Python | Português | JSON |
|---|---:|---:|---:|---:|---:|---:|
| DFlash2, auto, margem 7 GiB | 98,8 | 99,0 | 4,55 s | 164,4 | 131,6 | 199,6 |
| MTP, auto, margem 7 GiB | 97,8 | 101,7 | 4,67 s | 109,2 | 111,0 | 166,7 |
| MTP, bloco 1024, margem padrão | 99,7 | 92,2 | 8,95 s | 82,3 | 107,1 | 159,7 |

Os três perfis acertaram as mesmas sete perguntas da sonda. Os ganhos combinados de geração de 3,2% e 4,0% sobre a última linha ficaram abaixo do critério de 5%. O automático reduziu o tempo de leitura de documentos. Variamos a margem de RAM junto com o bloco nesta série. A triagem de sete partidas também mostrou queda de TTFT com o bloco automático sozinho.

A primeira execução de JSON com DFlash2 produziu 1.024 tokens em 5,506 s de ponta a ponta, ou 186,0 tokens/s incluindo a espera pela primeira palavra. O limite interrompeu o item 26. O código Python também chegou ao limite nas três execuções. Os textos em português terminaram com 968, 950 e 1.008 tokens, respectivamente. O problema de horário variou até entre execuções do mesmo método. Pela API, o DFlash2 respondeu 11h38 a 228,2 tokens/s e o MTP com bloco automático respondeu 11h02 a 112,1 tokens/s. Acerto e taxa de geração precisam ser registrados separadamente.

### Respostas completas e efeito da ordem

Na terceira série, repetimos os perfis automáticos na ordem oposta, MTP seguido de DFlash2. Cada um respondeu à sonda de 20 solicitações, 24 problemas com gabarito estrito, 12 de escolha única e três tarefas longas. Mantivemos os mesmos prompts de Python e português limitados a 1.024 tokens. Para permitir a conclusão da lista de produtos, elevamos apenas o teto do JSON para 3.072. O perfil manteve janela de contexto de 4.096. Nenhuma das seis gerações longas reutilizou tokens da entrada.

| Modo | Curta | Longa | Python | Português | JSON (tokens/s) | JSON com espera inicial | Tempo para 60 itens |
|---|---:|---:|---:|---:|---:|---:|---:|
| MTP | 95,5 | 84,4 | 129,5 | 119,6 | 192,7 | 185,5 | 12,836 s |
| DFlash2 | 85,3 | 89,2 | 119,7 | 111,4 | 198,3 | 190,9 | 13,060 s |

O MTP gerou 2.381 tokens e aceitou 1.412 de 1.651 sugestões. O DFlash2 gerou 2.493 tokens e aceitou 1.689 de 2.587. Os dois produziram listas válidas de 60 itens com identificadores e nomes distintos, quatro campos e tipos esperados, após remover a eventual cerca de Markdown. O MTP entregou a lista em menos tempo porque escreveu menos tokens. Python e prosa chegaram ao limite nessa rodada. A taxa de aceitação depende também do tamanho da janela especulativa, então uma fração maior não garante maior velocidade.

MTP e DFlash2 acertaram respectivamente 5/24 e 5/24 com correção estrita, 4/12 e 5/12 na escolha única, além dos mesmos 7/8 da sonda. Os dois acertaram o horário no conteúdo e erraram a alocação do orçamento. A inversão da ordem também inverteu qual método foi mais rápido em código e prosa. Houve 5,78 e 5,79 GiB de especialistas na RAM, respectivamente. Na série anterior com margem de 7 GiB foram 6,23 e 6,32 GiB. O comportamento observado indica que a meta de 180 tokens/s é atingível em saída estruturada e não sustenta uma promessa para qualquer diálogo.

### Validação do perfil salvo

Na última partida o daemon leu o perfil ativo do portátil sem edição temporária. O log confirmou MTP com janela 3, `--prefill 1024` e `--vram-reserve-mib 1024`. Depois da sonda, rodamos três variantes do prompt de produtos com teto de 3.072 tokens. Para a segunda e a terceira, acrescentamos respectivamente `Papelaria.` e `Ferramentas.` seguidos de um espaço no começo do texto. A única sessão já estava aquecida. As três solicitações registraram zero tokens de entrada em cache e passaram nas verificações de estrutura, tipos e unicidade dos 60 itens.

| Lista | Tokens gerados | Aceitação MTP | TTFT | Duração | Geração (tokens/s) | Ponta a ponta (tokens/s) |
|---|---:|---:|---:|---:|---:|---:|
| Geral | 2.469 | 86,5% | 269 ms | 12,596 s | 200,2 | 196,0 |
| Papelaria | 2.585 | 83,5% | 360 ms | 13,680 s | 193,9 | 189,0 |
| Ferramentas | 2.660 | 84,4% | 397 ms | 14,262 s | 191,7 | 186,5 |

A mesma partida marcou 89,0 tokens/s com entradas curtas, 108,1 com longas e 164,0 com a entrada repetida. O pico de VRAM total foi 11,07 GiB. A soma dos conjuntos de trabalho do daemon e dos filhos chegou a 7,52 GiB e o mínimo de RAM física disponível foi 7,63 GiB. Estes valores descrevem a carga desta sessão. Não medimos as três listas com o perfil original de 1.536 MiB, por isso a taxa absoluta acima de 180 não quantifica o ganho causado pela nova reserva.

Mantivemos o MTP integrado ao Q3_K. Ele concluiu as três listas acima da meta e o DFlash2 não mostrou vantagem estável nas demais tarefas. O pacote auxiliar foi removido após os testes. Ao todo foram 248 solicitações nativas e 359 pelo daemon em 26 partidas. O total inclui aquecimentos, perguntas repetidas e verificações de qualidade.

## Como comparar com outra máquina

O [lançamento do Strata v0.2.32](https://github.com/Niko1221/Strata/releases/tag/v0.2.32) reporta 139,9 tokens/s com contexto inicial e 186,5 com 16K já presentes na RTX 5070 de 12 GB em Windows, usando Compact v2 no motor principal. Um [teste público acima de 200](https://www.youtube.com/watch?v=8xGuF8P0nAk) usou UD-Q4_K_XL e 64 GB de RAM. Outra [bateria na RTX 5070 com Basalt](https://github.com/ixmxvii-hash/qwen4-basalt-12gb-swarm) mediu código com contexto longo e NVFP4, que exige [outros pesos](https://github.com/jesdga95/basalt/blob/main/docs/models/qwen4-35b-a3b.md). São referências úteis para escolher testes, com configurações diferentes do Q3_K instalado. O relato de 180 tokens/s do colega ainda precisa do comando e do prompt originais para uma reprodução exata.

Para comparar as duas máquinas com a mesma entrada, em PowerShell 7 use as variáveis do começo do documento e um arquivo de teste novo. O comando aquece o próprio texto e o repete. Examine `warmup` e `samples` separadamente, incluindo `cached_prompt_tokens`, e confira se `verified_drafting` é o modo esperado. Para medir uma entrada nova após um aquecimento diferente, use a sonda do calibrador.

```powershell
$promptFile = Join-Path $env:TEMP ("qwen4-" + [guid]::NewGuid() + ".txt")
$texto = 'Liste em JSON 60 produtos diferentes com campos id, nome, estoque e preco. Não use abreviações nem reticências.'
Set-Content -LiteralPath $promptFile -Value $texto -NoNewline -Encoding utf8
node scripts/strata-hardware-smoke.mjs --daemon $daemon --model $model --context 4096 --drafting auto --prompt-file $promptFile --max-tokens 3072 --repeats 3
```

Para reproduzir as outras duas entradas longas de saída, use o teto de 1.024 e cada um dos textos abaixo. A duração total inclui o prefill e o transporte até o cliente.

- `Write a Python module with detailed comments that implements a transaction ledger, a CSV importer, and unit tests. Write at least 500 words of code.`
- `Explique em português como se formam auroras polares. Use pelo menos 500 palavras e um exemplo de observação no hemisfério sul.`

## Como reutilizar no MLX Pilot

1. **Identifique o ambiente.** Aproveite a [impressão digital do daemon](../crates/daemon/src/strata_runtime/strata_drafting.rs). Inclua a versão do protocolo de teste e o hash do perfil de origem ao reutilizar uma seleção. O arquivo manual atual continua vinculado ao caminho do modelo e ao contexto. Se mover a instalação para outra máquina, refaça as medições.
2. **Filtre os candidatos antes de carregar.** Consulte os modos compatíveis com o backend, pesos, memória e componentes instalados. Comece com os parâmetros suportados pelo motor existente. O [calibrador do Strata](https://github.com/Niko1221/Strata/blob/v0.2.32/docs/DETAILS.md#tuning-for-your-pc---calibrate) oferece outras variáveis, como a divisão do trabalho entre PCIe e o grupo de threads da CPU.
3. **Meça no hardware alvo.** Use o mesmo conjunto de entradas, aquecimento e ordem de controle invertida. Registre separadamente desempenho de chat curto, documentos, código e extração estruturada. Inclua RAM disponível, número de especialistas residentes e leituras de arquivo para distinguir efeitos de carga do sistema. A [seleção de drafting](strata-drafting.pt-BR.md) já cobre a comparação dos métodos.
4. **Valide antes de publicar.** Uma proposta de otimização, inclusive gerada por IA, deve usar uma lista fechada de parâmetros e passar por medição, testes de resposta e verificação do modo efetivo. Não execute código arbitrário gerado no computador do usuário. Um kernel novo exigiria testes de paridade numérica, consumo de memória e latência com o mesmo modelo, além de empacotamento e reversão por versão. O que foi implementado aqui seleciona perfis de execução e mantém um backup local.

Para testar o seletor sem GPU, rode `node --test scripts/strata-drafting-score.test.mjs scripts/strata-profile-probe.test.mjs scripts/strata-profile-bench.test.mjs`.
