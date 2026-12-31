# Muse Glimmer 1.5 e Qwen4 na RTX 5070

[English](muse-glimmer-vs-qwen4-rtx5070.md) · Português (Brasil)

[Dados públicos e metodologia](benchmarks/muse-rtx5070-2026-12-19/README.md) · [Kit para reprodução](../scripts/muse-rtx5070/README.pt-BR.md) · [Conversão completa em MoE](muse-moe-rtx5070.pt-BR.md)

**Conclusão.** Manteria o Qwen4 Q3_K com MTP 3 e raciocínio desligado para conversa interativa. Ele gerou 119,8 tokens/s nas entradas curtas e 121,9 nas longas, contra 8,05 e 6,36 do Muse otimizado. Quando é importante devolver apenas uma expressão, um código ou um objeto JSON para uma ferramenta, o Muse mostrou melhor cumprimento das instruções nas nove questões verificáveis. Com raciocínio baixo em ambos, foram 9/9 contra 4/9 no critério estrito e 9/9 contra 8/9 ao avaliar só o conteúdo sem contradições. Nas três listas JSON de dez produtos todos passaram.

O [guia da Unsloth](https://unsloth.ai/docs/models/muse-glimmer) recomenda pelo menos 17 GB combinando RAM e VRAM para este GGUF e menciona 170 tokens/s na RTX 5090. A postagem cita 270 tokens/s. Não confirmei esse valor. Só o arquivo principal supera a VRAM da RTX 5070. Uma parte dos blocos do Muse denso precisa passar pela CPU a cada token. O Qwen4 MoE ativa uma fração dos especialistas. O custo dessas duas rotas de inferência é diferente.

**Escopo.** Usei a quantização solicitada sem trocar os pesos para ganhar velocidade. A otimização combina distribuição de camadas, carregamento dos pesos e decodificação especulativa do llama.cpp. Não houve treinamento, compilação de novos kernels ou modificação do aplicativo. Testei texto em 4K. Não medi 1M de contexto, imagens, vídeo, Terminal-Bench, DeepSWE, OSWorld ou o benchmark histórico de 60 produtos. As taxas de JSON aqui não são diretamente comparáveis com as de 60 produtos.

## Comparação dos três perfis

As taxas são medianas em tokens/s. A última coluna mostra propostas aceitas sobre o total de propostas, somadas dentro do grupo. As taxas incluem raciocínio, por isso o número de respostas com texto e o tempo até o primeiro conteúdo visível são importantes. As medições de código e do manual são recortes de vazão com uma amostra por perfil. Não avaliam a qualidade de um programa ou manual completo.

| Teste | Perfil | N | Decode | Prefill | Ponta a ponta | TTFT s | Visível s | Com texto | Total s | Aceitos |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Curta | Muse low | 5 | 8,05 | 167,41 | 7,58 | 1,72 | 7,28 | 5/5 | 16,89 | 482/997 |
| Curta | Qwen4 off | 5 | 119,80 | 248,70 | 98,90 | 0,24 | 0,24 | 5/5 | 1,29 | 237/518 |
| Curta | Qwen4 low | 5 | 130,60 | 231,20 | 104,11 | 0,26 | 0,98 | 5/5 | 1,23 | 329/508 |
| Longa | Muse low | 5 | 6,36 | 521,56 | 5,29 | 4,74 | 21,45 | 3/5 | 24,18 | 455/1095 |
| Longa | Qwen4 off | 5 | 121,90 | 760,70 | 26,82 | 3,76 | 3,76 | 5/5 | 4,77 | 288/512 |
| Longa | Qwen4 low | 5 | 152,80 | 756,40 | 28,23 | 3,68 | — | 0/5 | 4,53 | 373/453 |
| Código | Muse low | 1 | 6,34 | 160,61 | 6,26 | 1,77 | 15,83 | 1/1 | 81,79 | 335/1034 |
| Código | Qwen4 off | 1 | 114,50 | 145,60 | 105,53 | 0,39 | 0,39 | 1/1 | 4,85 | 302/408 |
| Código | Qwen4 low | 1 | 130,00 | 163,60 | 119,85 | 0,35 | — | 0/1 | 4,27 | 287/387 |
| Manual | Muse low | 1 | 5,83 | 107,01 | 5,73 | 2,36 | 5,16 | 1/1 | 89,32 | 261/683 |
| Manual | Qwen4 off | 1 | 97,80 | 115,00 | 90,15 | 0,46 | 0,46 | 1/1 | 5,68 | 205/433 |
| Manual | Qwen4 low | 1 | 111,30 | 142,90 | 103,41 | 0,37 | 1,37 | 1/1 | 4,95 | 241/392 |
| JSON | Muse low | 3 | 11,06 | 195,09 | 10,80 | 1,60 | 7,75 | 3/3 | 39,27 | 1046/2093 |
| JSON | Qwen4 off | 3 | 184,20 | 115,70 | 139,67 | 0,68 | 0,68 | 3/3 | 2,77 | 672/819 |
| JSON | Qwen4 low | 3 | 164,00 | 116,20 | 124,20 | 0,67 | 0,94 | 3/3 | 2,74 | 583/740 |
| Verificáveis | Muse low | 9 | 14,49 | 209,67 | 12,68 | 1,63 | 11,97 | 9/9 | 12,20 | 1185/2088 |
| Verificáveis | Qwen4 off | 9 | 122,10 | 117,40 | 31,74 | 0,88 | 0,88 | 9/9 | 1,25 | 364/460 |
| Verificáveis | Qwen4 low | 9 | 129,10 | 112,20 | 70,29 | 0,86 | 1,73 | 8/9 | 2,02 | 860/1135 |

Os três perfis receberam os mesmos 24 prompts, mais o aquecimento, com hashes e limites iguais. O servidor reportou zero tokens de entrada em cache em todas essas medições. Cada prompt longo consumiu de 2,1 a 2,9 mil tokens conforme o tokenizador. A geração curta e longa usou os limites do calibrador. O Muse demorou 16,89 s e 24,18 s respectivamente para completar esses recortes, contra 1,29 s e 4,77 s do Qwen4 off.

## Qualidade e cumprimento do pedido

As nove tarefas têm gabarito fixo em `runner/src/quality.rs`. O critério estrito exige conclusão normal e a resposta no formato solicitado. Nas chamadas simuladas, por exemplo, texto em volta do objeto JSON impede o uso direto pelo consumidor. A revisão de conteúdo abaixo distingue essas falhas dos erros de conteúdo. Não executei código gerado nem ferramentas propostas pelos modelos.

| Tarefa | Muse low | Qwen4 off | Qwen4 low |
|---|---|---|---|
| Expressão Rust `xs.get(i).copied()` | Correto | Incluiu a função inteira e Markdown | Correto |
| Saída de Python com captura de variável | Correto | Correto | Sem resposta visível em 512 tokens |
| Consultar pedido sem cancelar | Correto | JSON correto em Markdown | JSON correto em Markdown |
| Reservar o lote suficiente mais barato | Correto | JSON correto em Markdown | JSON correto em Markdown |
| Contar kits completos | Correto | 43 correto com explicação | Correto |
| Ordenação lógica de cinco tarefas | Correto | Começou com DABEC e terminou com DBEAC | DBEAC correto com explicação |
| Filtrar e ordenar registros | Correto | Trocou P02 e P06 no desempate | JSON correto em Markdown |
| Recuperar o lacre da revisão mais nova | Correto | Retornou M9742 da revisão anterior | Correto |
| Concordância em português | Correto | Correto | Correto |
| **Critério estrito** | **9/9** | **2/9** | **4/9** |
| **Conteúdo correto sem contradições, tolerando texto extra** | **9/9** | **6/9** | **8/9** |
| **Listas JSON adicionais** | **3/3** | **3/3** | **3/3** |

A segunda contagem é revisão manual. Na tarefa de ordenação, a resposta do Qwen4 off termina correta, mas traz duas respostas incompatíveis. As listas adicionais pedem dez produtos distintos em três categorias, sem Markdown, com IDs inteiros de 1 a 10, nomes distintos, preço positivo e estoque inteiro não negativo. O validador conferiu a estrutura e os valores básicos. O conjunto é pequeno, em português, com uma tentativa por questão e perfil. Não mede sucesso em tarefas completas de agente, programação em repositórios reais ou uso de um computador.

Com 128 tokens de saída em contexto longo, o Muse só mostrou texto em 3 de 5 casos (23 a 48 caracteres). O Qwen4 low consumiu todo o limite no raciocínio nos cinco e também na geração de código de 512 tokens. O perfil off mostrou texto em todos. Para tarefas complexas, reservar mais saída para raciocínio é importante. O teste diagnóstico com `--reasoning-budget 0` no Muse ainda produziu 329 caracteres de raciocínio em `short-0`, tantos quanto na execução sem esse parâmetro. Por isso o lançador conserva `low`.

## Calibração do Muse

Taxas em tokens/s. Cada linha usa os mesmos três recortes após o aquecimento. Com seis threads de CPU, exceto onde indicado. A coluna de aceitação soma as propostas aceitas e o total proposto nesses três pedidos.

| Configuração | Decode | Ponta a ponta | Prefill | Aceitação | RSS GiB | VRAM GiB |
|---|---:|---:|---:|---:|---:|---:|
| Ajuste automático, reserva 1.024 MiB | 5,96 | 5,57 | 100,93 | — | 14,58 | 10,65 |
| Ajuste automático, reserva 512 MiB (37 camadas) | 6,79 | 6,30 | 124,74 | — | 14,64 | 10,96 |
| 38 camadas, 6 threads | 7,16 | 6,65 | 124,45 | — | 14,57 | 11,01 |
| 38 camadas, 4 threads de geração | 7,01 | 6,47 | 139,55 | — | 14,57 | 11,00 |
| 30 camadas, DFlash2 até 4 | 7,56 | 6,66 | 99,74 | 254/370 | 16,68 | 11,08 |
| 30 camadas, DFlash2 até 7 | 8,28 | 6,88 | 81,53 | 274/515 | 16,75 | 11,07 |
| 30 camadas, DFlash2 até 7, sem mmap | 10,26 | 9,21 | 158,70 | 274/515 | 7,59 | 10,99 |
| 31 camadas, DFlash2 até 15, p mínimo 0,40, sem mmap | 10,85 | 9,72 | 164,81 | 282/553 | 7,34 | 11,24 |

Na primeira rodada, o perfil selecionado passou de 5,96 para 10,85 tokens/s (**+82,0%**) e de 5,57 para 9,72 de ponta a ponta (**+74,3%**). Repeti em ordem inversa, recarregando os motores. O ajuste automático fez 6,17 e o perfil calibrado fez 10,48 (**+69,9%**). De ponta a ponta foram 5,78 e 9,43 (**+63,2%**). Percentuais calculados antes do arredondamento. O ganho vale para esses três recortes, cujos comprimentos e proporções de raciocínio diferem dos testes de 128 e 512 tokens. A comparação completa entre modelos usa o perfil escolhido. Não extrapolei a melhoria da triagem para as demais tarefas.

O principal ajuste de memória foi `--load-mode none`. Com a mesma janela de 7, o pico residente caiu de 16,75 para 7,59 GiB e o Windows passou de 1,18 para 12,52 GiB livres no ponto de menor disponibilidade. O custo foi maior memória privada comprometida. As duas execuções aceitaram 274 das 515 propostas. O ajuste final usa `-ngl 31 -ngld all --spec-type draft-dflash --spec-draft-n-max 15 --spec-draft-p-min 0.4`. A janela pode terminar antes do máximo quando a probabilidade estimada pelo seletor cai abaixo do limite. A camada adicional na GPU e a mudança de janela foram testadas juntas.

## Recursos e inicialização

| Perfil | Pico RSS GiB | Pico de memória privada comprometida GiB | RAM disponível mínima GiB | Pico VRAM total GiB | Partida s |
|---|---:|---:|---:|---:|---:|
| Muse low | 7,79 | 18,60 | 12,11 | 11,27 | 12,29 |
| Qwen4 off | 8,37 | 22,06 | 9,53 | 9,98 | 55,12 |
| Qwen4 low | 8,39 | 22,07 | 9,38 | 10,00 | 54,23 |

A memória privada comprometida inclui alocações que podem não estar residentes na RAM. Nos dois testes do Strata, o log indicou cerca de 15,8–15,9 GiB disponíveis no momento de reservar a área de especialistas. O alvo era 18,77 GiB incluindo 7 GiB de folga. Após esperar cerca de 20 s, o motor usou os especialistas por arquivo mapeado, com 4.304 slots na GPU no teste de referência. Mantive a reserva do usuário. O resultado representa o estado real desta máquina durante a sessão. Os caches do sistema operacional e os demais aplicativos variam ao longo das cargas.

## Ambiente e método

Teste local de texto em 19/12/2026, Windows x64, Core i5-11400F (6 núcleos, 12 threads), 32 GiB de RAM (2 × 16 GiB a 2.667 MT/s), GeForce RTX 5070 de 12 GB, driver 621.01. Uma sequência de cada vez, com os dois servidores executados separadamente em loopback. Nenhum ajuste de clock ou alteração do perfil padrão.

- **Muse Glimmer 1.5 30B**. [UD-Q4_K_XL da Unsloth](https://huggingface.co/unsloth/Muse-Glimmer-1.5-30B-GGUF/tree/2f2d818a542e31d00203291df69713c8fbbf11bf), 15.686.273.120 bytes (14,61 GiB), e auxiliar Q4_K_M de 1.883.987.232 bytes. Os SHA-256 de ambos conferem com o repositório. O auxiliar ficou separado da pasta dos modelos do Pilot. [llama.cpp b13514](https://github.com/ggml-org/llama.cpp/releases/tag/b13514), CUDA 13.5, atenção Flash, lotes 512/256, KV F16, template do GGUF e esforço `low`. O servidor identificou 52 blocos mais a saída. A contagem de camadas na GPU inclui a saída. Nos testes especulativos, o log confirma o seletor [DFlash2](https://github.com/ggml-org/llama.cpp/blob/b13514/docs/speculative.md#dflash2-draft-dflash2) e as seis camadas do auxiliar na GPU.
- **Qwen4-35B-A3B**. GSQ-RCO Q3_K já instalado, Strata 0.2.32, Control 0.1.82 e engine 0.1.81. MTP com janela 3, prefill 1.024, reserva de 1.024 MiB, KV INT8 e raciocínio desligado no perfil habitual. Na rodada adicional, o pedido enviou `reasoning_effort=low`. Houve raciocínio nos 25 fluxos dessa rodada e em nenhum dos 25 do perfil habitual. O lançador verifica os parâmetros efetivos do processo e o hash do perfil original, usa um diretório de trabalho exclusivo e monitora reinicializações do engine.
- O cliente em Rust usa os prompts de `crates/engine-builder/src/bench.rs`, lê o streaming SSE até `[DONE]`, exige contagem de tokens e mede latência no cliente. Contexto 4.096, temperatura zero, uma conversa nova por solicitação, sem histórico. No Muse, `cache_prompt=false` e cache de RAM zerado. No Strata, cache de conversas zerado, com possibilidade de reutilização do prefixo ativo. Os contadores reais ficam em `timings.cache_n`. A comparação mede as duas configurações disponíveis no PC. Tokenizadores, templates, arquiteturas, quantizações, KV, raciocínio e motores diferem.
- Uma geração de aquecimento de até 48 tokens por carga, excluída das medidas de velocidade. A triagem usa três recortes idênticos de até 96, 160 e 96 tokens (duas perguntas de manutenção e início de uma lista JSON). A amostra é curta e exploratória. A prova comparativa alterna cinco pares de prompts curtos e longos sobre frotas de veículos, até 128 tokens de saída. Os testes de código Python e manual em português medem 512 tokens cada. Esses recortes deliberadamente limitados servem para medir vazão. A correção é avaliada nas tarefas separadas que pedem respostas completas.
- **Decode** e **prefill** são taxas informadas pelo servidor. **Ponta a ponta** divide todos os tokens gerados pelo tempo da requisição, inclusive a leitura da entrada. Os tokens de raciocínio contam na taxa do Muse. **TTFT** mede até o primeiro trecho de texto ou raciocínio no fluxo. **Visível** mede até o primeiro conteúdo não branco da resposta. Ausência de conteúdo visível fica sem valor, com a quantidade de respostas visíveis informada à parte. As medianas são calculadas por métrica, sem dividir medianas de colunas diferentes.
- **Memória**. Picos amostrados durante as requisições, incluindo aquecimento. RSS é o conjunto residente do processo do motor, inclusive páginas mapeadas. RAM livre é a menor memória física disponível no sistema. A VRAM é o total em uso na placa, incluindo a área de trabalho, lido pelo `nvidia-smi` a cada 550 ms. A placa usava cerca de 1.010 MiB antes da bateria. Os picos podem ocorrer em instantes diferentes. Não se deve somá-los para estimar o mínimo de memória. Inicialização inclui a espera pelo servidor e depende do cache de arquivos do Windows.

## Uso e reprodução local

O GGUF está em `$env:MLX_PILOT_DATA_DIR\models\muse-glimmer-1.5-30b-ud-q4_k_xl\`. O auxiliar, o runtime CUDA e os experimentos estão em `scripts\muse-rtx5070`. A pasta de trabalho é necessária para usar o lançador e o experimento. Não substituí o runtime interno do Pilot, não alterei o padrão do Chat ou do Agente e não iniciei serviços permanentes.

Para usar o perfil medido, descarregue os outros modelos e execute o comando no PowerShell.

```powershell
& "scripts\muse-rtx5070\Abrir-Muse.ps1"
```

Aguarde o carregamento e abra [a interface local](http://127.0.0.1:18085). Encerre com Ctrl+C. O servidor só escuta em loopback e as ferramentas de agente estão desativadas. Não há senha. Evite deixá-lo ativo em uma máquina compartilhada. Na bateria, restaram cerca de 400 MiB de VRAM nas amostras mais apertadas. Feche outros programas que usam a GPU se faltar memória.

Para reproduzir na mesma instalação, use PowerShell 7 e o cliente Rust. Os nomes de rodada precisam ser inéditos. O Strata continua usando o Control que acompanha a instalação existente. O teste não depende de Node.

```powershell
$w = (Resolve-Path 'scripts/muse-rtx5070').Path
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'target'
cargo build --locked --manifest-path "$w\runner\Cargo.toml"
& "$w\muse.ps1" -Label ref3 -Suite probe
& "$w\muse.ps1" -Label opt3 -Suite probe -Layers 31 -Dflash 15 -Pmin 0.4 -NoMap
& "$w\qwen.ps1" -Label q3 -Suite main
& "$w\muse.ps1" -Label m3 -Suite main -Layers 31 -Dflash 15 -Pmin 0.4 -NoMap
& "$w\qwen.ps1" -Label qlow3 -Suite main -Low
& "$w\stats.ps1" -Labels q3,m3,qlow3 -ByGroup
```

O cliente usa o crate `mlx-engine-builder` da árvore local. Os testes de streaming, composição da bateria e validadores passaram (4/4), assim como o Clippy com avisos tratados como erros. O arquivo privado da execução original preserva os fontes, versões, verificações dos downloads, comandos do Muse, medições, respostas visíveis, hashes dos prompts, registros do servidor e verificações locais. Não contém pesos, chaves ou cópias do perfil privado. As medições principais estão nas pastas `muse-main`, `qwen-main` e `qwen-low`. A coleta só registra o comprimento do raciocínio separado pelo servidor.

O teste do lançador recebeu HTTP 200 da interface, confirmou força 8 no template (equivalente a `low`) e obteve 42 para 6 × 7. O servidor reportou 53 de 127 propostas aceitas. Os servidores foram encerrados e o SHA-256 do perfil do Qwen4 após a bateria continuou `3244fa6bcc23aa2e4cae071b7edd5389b473326d8d0b032c6b9efffaedc8e004`.
