# Muse Glimmer 1.5 em MoE na RTX 5070

[English](muse-moe-rtx5070.md) · Português (Brasil)

Experimento local de 19/12/2026 no Windows x64, RTX 5070 de 12 GB, i5-11400F e 32 GB. O MLX Pilot continua usando seu perfil do Qwen4. Para o Muse, a recomendação continua sendo o IQ2_XXS denso.

## Resultado e limites

O GGUF experimental `scripts/muse-rtx5070/moe/pair-stable.gguf` tem **52 FFNs com roteamento condicional** e 10.743.366.496 bytes. A conversão executa o modelo completo de texto. Os pesos originais IQ2_XXS de 10.740.580.128 bytes permanecem intactos. O incremento de 2.786.368 bytes inclui roteadores, vieses e metadados.

Foram treinados os roteadores e os ganhos por canal das normalizações pós-FFN. A especialização dos especialistas vem do agrupamento de blocos do FFN por ativação e da seleção por token. As matrizes de projeção quantizadas ficaram congeladas. Não houve pré-treino continuado dos 30B nem especialização semântica garantida, por exemplo um especialista de código e outro de português.

## Por que este desenho

O [Sparse Upcycling](https://arxiv.org/abs/2212.05055) parte de um checkpoint denso, replica FFNs e continua o treinamento. O [estudo de upcycling da NVIDIA](https://arxiv.org/abs/2410.07524) investiga também granularidade, escala e inicialização. Duplicar as projeções aumenta os pesos residentes mesmo com poucas rotas ativas. Neste computador já usamos mais de 10 GiB para os pesos do denso. Omitir cálculos economiza operações, mas o próximo token pode precisar de outro especialista. Retirar esses pesos da GPU introduziria tráfego adicional no PCIe.

Segui a linha de [MoEfication](https://arxiv.org/abs/2110.01786) e da análise das ativações GLU do [ExpertWeaver](https://arxiv.org/abs/2602.15521). Fiz uma implementação própria para os blocos quantizados deste Muse. A saída de uma projeção de descida pode ser escrita como a soma das contribuições de subconjuntos de canais. Para cada bloco de 256 canais, movi em conjunto as linhas de gate e up e as colunas de down. Não requantizei os blocos. O roteador escolhe as contribuições e a normalização ocorre depois da soma. Uma média com softmax aqui alteraria a escala e a semântica das parcelas.

Parti do [Muse do llama.cpp b13514](https://github.com/ggml-org/llama.cpp/blob/b13514/src/models/muse-glimmer.cpp). O patch local exige a chave `pilot.muse.additive_partition`, valida o layout, carrega os pesos tridimensionais dos especialistas e usa `ggml_argsort_top_k`, `ggml_mul_mat_id` e SwiGLU. O log de carga e o callback de IDs de rota permitem verificar que o cálculo condicional ocorreu. A DLL compilada em MSVC foi conferida contra os 285 símbolos exportados da distribuição. Os kernels CUDA são os do GGML. Não foi desenvolvido um kernel CUDA fundido.

## Treino e validação

1. Capturei as ativações reais do IQ2_XXS nas 52 camadas de largura 6.656. Cada FFN tem 19.968 canais, ou 78 blocos. Dez documentos do commit `bb6b487f89cffbb354cc9cd4c185004fef74f0e1` forneceram 512 posições cada, com KV zerado entre documentos. Usei 3.584 posições para ajuste, 512 para validação e 1.024 para teste. A lista e os hashes estão em `capture/sources.csv`.
2. Na primeira conversão, aprendi uma permutação equilibrada em 13 grupos de seis blocos. Treinei uma regressão por camada para prever a fração da energia pós-SwiGLU de cada grupo. Selecionar 12/13 em todas as camadas reduziu a energia omitida de 6,476% com a escolha fixa contígua para 5,560% no teste. Duas execuções de treino produziram os mesmos 160 arquivos. A variante flexível aplica 12/13 apenas às camadas 0, 2, 3, 4, 47, 48, 49 e 50, escolhidas na validação. As demais calculam todos os especialistas.
3. Ajustei 52 × 6.656 escalas pós-FFN por regressão regularizada entre as saídas do denso e do aluno. A primeira destilação reduziu em 6,05% o erro quadrático nas ativações congeladas, mas atenuou os resíduos e **piorou a rede recomposta**. A segunda preservou a energia agregada de treino por camada e validou a intensidade da correção. As colunas das tabelas abaixo medem nova inferência.
4. Para manter a escolha ativa nas 52 camadas com menor perda, treinei outra arquitetura. Em cada camada o caminho comum usa 76 blocos, e um roteador escolhe um dos dois restantes. Entre os 13 blocos de menor energia de treino, a validação selecionou o par, a época e o peso da média. A energia omitida caiu de 0,9254% com a melhor decisão fixa de treino para 0,8653% com o roteador. Repeti as duas etapas de destilação para esse aluno. A configuração final usa **77/78 dos canais**. A economia teórica de projeções FFN é só 1,28%, antes de considerar o roteamento.

### Fidelidade das distribuições

Usei `llama-perplexity` com oito blocos de 512, uma sequência e 2.040 previsões comparadas por corpus. O primeiro corpus intercala README em português e Rust de hardware-fit, e foi usado para comparar arquiteturas. A referência pareada vem dos logits armazenados, com arredondamento interno. Por isso sua perplexidade de 5,5603 difere da estimativa direta de 5,5668. A divergência KL é aproximada. O [avaliador](https://github.com/ggml-org/llama.cpp/blob/b13514/tools/perplexity/perplexity.cpp) compara os argmax no campo `Same top p`. Concordância mede imitação do denso, sem assegurar que ele acertou a tarefa.

| Desenvolvimento | Perplexidade ↓ | KL média ↓ | Mesmo top-1 ↑ |
|---|---:|---:|---:|
| IQ2_XXS de referência | 5,5603 | — | — |
| 13/13, controle de reordenação | 5,5723 | 0,000631 | 98,971% |
| 12/13 nas 52 | 6,0378 | 0,103245 | 86,373% |
| 12/13 com destilação simples | 6,0911 | 0,121830 | 86,029% |
| 12/13 com energia preservada | 5,9920 | 0,102797 | 87,059% |
| Flexível, oito camadas condicionais | 5,6169 | 0,015522 | 96,373% |
| Flexível com energia preservada | 5,6118 | 0,015622 | 95,980% |
| Compartilhado + 1/2 | 5,6661 | 0,015003 | 94,902% |
| Compartilhado + 1/2 com energia preservada | 5,6601 | 0,014810 | 94,804% |

O controle soma todas as partes. A diferença residual é compatível com alteração de kernels, blocos e ordem aritmética. Não há equivalência bit a bit demonstrada. Para o teste de geração escolhi a menor KL entre as variantes que roteiam parcialmente nas 52 camadas. A versão flexível foi melhor em top-1 no primeiro corpus com roteamento parcial em oito camadas.

O segundo corpus concatena `docs/workflows.pt-BR.md` e `crates/engine-builder/src/compiler.rs` do mesmo commit, conservando os bytes de Git. Está separado da calibração e do primeiro corpus.

| Segundo corpus | Perplexidade | Variação | KL média | Mesmo top-1 |
|---|---:|---:|---:|---:|
| IQ2_XXS | 3,4809 | — | — | — |
| 12/13 com energia preservada | 3,9229 | +12,70% | 0,117059 | 85,882% |
| Compartilhado + 1/2 | 3,5412 | +1,73% | 0,020458 | 94,020% |
| Compartilhado + 1/2 com energia preservada | 3,5470 | +1,90% | 0,020131 | 94,167% |

O maior ganho de fidelidade veio de preservar mais canais. A segunda destilação fez a KL cair ligeiramente nos dois corpora, com variações pequenas e de sinais diferentes na perplexidade e no top-1. No segundo corpus, a concordância após o ajuste tem erro padrão estimado pelo avaliador de 0,52 ponto percentual. O aumento de 0,15 ponto não comprova recuperação generalizável. Há correlação entre tokens do mesmo texto e pouca diversidade de domínios.

Após aplicar os ganhos, fiz nova captura propagando as alterações nas 52 camadas. O L2 relativo agregado de teste em relação ao denso caiu de 0,157826 para 0,156817, equivalente a 1,27% menos erro quadrático. Compare a coluna `relative_l2_before` em `train/stable-pair/summary.csv` e `train/check-propagated/summary.csv`. O último arquivo também mede uma correção hipotética adicional que não entrou no modelo. As 52 camadas alternaram entre ambos os especialistas no teste real. As contagens individuais ficaram entre 143 e 881 de 1.024 posições. Confira `final-z/routes.csv` e `final-z/capture.err`.

## Comparação de geração

O mesmo `llama-server` local e a mesma DLL executaram o denso e o MoE, um por vez. O binário é de texto em loopback, com `--no-agent`, contexto 4.096, uma sequência, b256/ub128, cache de prompt desligado, KV F16, Flash Attention, seis threads, raciocínio low, temperatura zero e semente 42. Os logs confirmam 53/53 camadas na GPU com o embedding de entrada em CUDA0. O cliente Rust validou streaming, hashes dos prompts, limites, tokens de entrada e ausência de tokens em cache.

Uma tentativa inicial do denso terminou com erro de conexão 10053. Desabilitei o reaproveitamento de conexões ociosas do cliente e repeti a série inteira. A comparação usa somente duas execuções completas, denso seguido de MoE, cada uma com um aquecimento descartado e 24 respostas medidas. A ordem não foi alternada. Houve escrita de artefatos em disco durante parte da referência. Não há várias rodadas térmicas independentes.

| Cenário | N por modelo | Decode denso → MoE, tok/s | Variação | Prefill denso → MoE, tok/s | TTFT denso → MoE, ms |
|---|---:|---:|---:|---:|---:|
| Curto | 5 | 47,86 → 45,44 | −5,06% | 690,56 → 631,37 | 339 → 372 |
| Longo | 5 | 46,36 → 44,33 | −4,38% | 1.226,32 → 1.138,25 | 1.843 → 1.984 |
| Código | 1 | 47,45 → 45,20 | −4,74% | 669,61 → 621,49 | 342 → 370 |
| Inédito | 1 | 47,54 → 45,23 | −4,86% | 656,31 → 632,50 | 345 → 359 |
| JSON, dez produtos | 3 | 47,51 → 45,08 | −5,11% | 755,06 → 686,80 | 340 → 371 |
| Respostas verificáveis | 9 | 47,40 → 45,13 | −4,79% | 819,12 → 744,02 | 350 → 385 |

Medianas por grupo. Os dois acertaram 9/9 respostas verificáveis e passaram nas 3/3 validações de listas JSON. Cada lista pede dez produtos. As respostas abertas não receberam nota automática. Com o limite de 128 tokens na entrada longa, o denso exibiu resposta visível em 2/5 casos e o MoE em 1/5. Nos demais, o raciocínio consumiu o orçamento. TTFT mede o primeiro token recebido, incluindo raciocínio. Consulte `results.csv` para tempo visível, duração, tokens e vazão de ponta a ponta. Não é possível afirmar paridade ampla de qualidade.

| Pico observado | Denso | MoE |
|---|---:|---:|
| VRAM dedicada ao processo | 10.594 MiB | 10.706 MiB |
| VRAM na placa, incluindo desktop | 10.966 MiB | 11.078 MiB |
| RAM residente do servidor | 800 MiB | 1.043 MiB |
| Memória privada comprometida | 11.603 MiB | 11.988 MiB |
| Temperatura da GPU | 81,77 °C | 81,85 °C |

Os picos são amostrais. O tempo até o servidor saudável foi 12,65 s contra 4,08 s, afetado pelo cache do Windows e pela atividade de disco. O buffer de pesos mudou de 10.230,49 para 10.233,14 MiB. A memória dedicada do processo aumentou 112 MiB. Os buffers adicionais e o custo da seleção, multiplicações indexadas e soma são uma hipótese para a regressão. Só um perfil por kernel pode quantificar cada contribuição.

## Uso local e auditoria

A pasta de trabalho é `scripts/muse-rtx5070/moe`. O lançador separado `Abrir-Muse-MoE.ps1` inicia o GGUF ajustado com a DLL local. Ele não registra serviços, não muda o MLX Pilot e termina com Ctrl+C. Use PowerShell 7.4 ou mais recente, com os demais modelos descarregados. Aguarde a carga e abra http://127.0.0.1:18087. Não exponha a porta na rede.

```powershell
Set-Location scripts\muse-rtx5070\moe
.\Abrir-Muse-MoE.ps1
```

O formato exige o patch local. Não importei o GGUF no catálogo do aplicativo. Visão, ferramentas, DFlash, adaptadores e outros backends não foram validados. O resultado é um experimento local de texto. O modelo denso continua disponível pelo lançador anterior `../Abrir-Muse-VRAM.ps1`.

- `hashes.sha256` registra os hashes do IQ2_XXS e do perfil Qwen4, conferidos contra os originais. O SHA-256 de `pair-stable.gguf` é `286ec85f7eb10bdbd591f0bebc0f8052342edd3c6954386b3a3bbf60cfa3dc55`.
- `muse.patch` contém a mudança no grafo do llama.cpp. `build-tools` usa as dependências nativas da release. `build/manifest.json` identifica a DLL e os símbolos. `pack.rs` valida o layout e cria um arquivo novo. Ele só aceita a estrutura dessa variante do GGUF. Confira o hash do arquivo antes de empacotar.
- `capture/README.md`, `train/README.md` e `train/PAIR.md` documentam entradas, treino, correções e controles. Os programas de treino e conversão usam Rust sem crates externos. A inferência usa o runtime C++ e CUDA. Os scripts PowerShell coordenam os ensaios. Não há Node.js.
- `eval`, `holdout`, `dense-main` e `pair-stable-main` guardam medições e argumentos. O controle do primeiro layout e as variantes preliminares foram avaliados antes da adição do segundo layout na DLL. O segundo corpus e as duas séries completas usam a mesma compilação final.
- `verify.ps1` revalida as séries e as rotas offline. `tests.log` registra 20 execuções de testes Rust aprovadas, incluindo três testes de fit repetidos em pair, e as verificações de formatação e Clippy. O patch passou em `git apply --reverse --check` na árvore modificada.

## Reprodução

O [kit de fontes](../scripts/muse-rtx5070/README.pt-BR.md) inclui o patch do runtime, o conversor Rust e os programas de treino. Os [resultados públicos](benchmarks/muse-moe-rtx5070/README.md) incluem métricas por camada e por requisição. Os GGUF, os coeficientes treinados, os binários e as ativações permanecem fora do Git. Para iniciar um novo treino use uma cópia de trabalho limpa, o mesmo GGUF e diretórios de saída inéditos. Não misture pesos de alunos diferentes. A coleta exige dezenas de GiB temporários.

1. Siga o [preparo do Windows](../scripts/muse-rtx5070/README.pt-BR.md). Extraia os [fontes b13514](https://codeload.github.com/ggml-org/llama.cpp/zip/refs/tags/b13514) em `scripts/muse-rtx5070/moe/llama.cpp`. Na árvore limpa do llama.cpp use `git apply --check ../muse.patch` e `git apply ../muse.patch`. Se a árvore for uma extração sem Git dentro do Pilot, aplique o patch com `git apply --directory=scripts/muse-rtx5070/moe/llama.cpp scripts/muse-rtx5070/moe/muse.patch` a partir da raiz do Pilot. Use MSVC x64, CMake, Ninja, Rust 1.100.1 e PowerShell 7.4+.
2. Em `scripts/muse-rtx5070/moe`, confira a origem e execute as etapas abaixo uma a uma, verificando o sucesso de cada comando. O programa de captura usa os textos do commit indicado na seção de treino. A primeira DLL é a oficial, a segunda inclui o patch.

```powershell
$base="$env:MLX_PILOT_DATA_DIR\models\muse-glimmer-1.5-30b-ud-iq2_xxs\Muse-Glimmer-1.5-30B-UD-IQ2_XXS.gguf"
if((Get-FileHash $base).Hash -ne 'e47bd96abd79f277b86a73869b8cdcd29236b8a3a292940aff608cf5ea921339'){throw 'Confira o IQ2_XXS'}
.\build-tools\rebuild.ps1
.\capture\build.ps1
.\capture\corpus.ps1
.\capture\run.ps1
.\capture\run-z.ps1 -Runtime ..\llama -Model $base -Dest .\teacher
rustc --edition 2024 -O pack.rs
foreach($program in 'pair','distill','stable'){
    rustc --edition 2024 -O -C codegen-units=1 -C target-cpu=native "train/$program.rs" -o "train/$program.exe"
    if($LASTEXITCODE){throw $program}
}
.\train\pair.exe capture train/pair-model
.\pack.exe $base train/pair-model pair.gguf pair 52
.\capture\run-z.ps1 -Runtime .\bin -Model .\pair.gguf -Dest .\pair-z
.\train\distill.exe teacher pair-z train/gains-pair
.\train\stable.exe teacher pair-z train/gains-pair train/stable-pair
.\pack.exe $base train/pair-model pair-stable.gguf pair 52 train/stable-pair
```

3. Para as outras conversões, siga os guias de [captura](../scripts/muse-rtx5070/moe/capture/README.pt-BR.md), [treino](../scripts/muse-rtx5070/moe/train/README.pt-BR.md) e [seleção dos pares](../scripts/muse-rtx5070/moe/train/PAIR.pt-BR.md). Use os roteadores de `train/model` e substitua `pair 52` por `13 0`, `12 52` ou `12 8`. Use os ganhos correspondentes a cada aluno. A reexecução pode variar com o compilador, CPU e backend.
4. Os arquivos `corpus.txt` estão nas pastas de avaliação. Para reconstruir os logits e comparar o modelo final na cópia limpa, execute os comandos abaixo, sem outro servidor de inferência na GPU. O destino do Cargo é o diretório `target` da raiz do Pilot.

```powershell
.\evaluate.ps1 -Variants dense,pair-stable
.\evaluate.ps1 -Set holdout -Variants dense,pair-stable
$env:CARGO_TARGET_DIR=(Resolve-Path '../../..').Path + '\target'
cargo build --locked --manifest-path ../runner/Cargo.toml
.\Abrir-Muse-MoE.ps1 -Model dense -Suite main
.\Abrir-Muse-MoE.ps1 -Model pair-stable -Suite main
.\capture\run-z.ps1 -Runtime .\bin -Model .\pair-stable.gguf -Dest .\final-z
.\verify.ps1
```

## Limpeza e próximos passos

Os 111,35 GiB removidos correspondem a sete GGUF intermediários, dois arquivos de logits e 728 vetores binários grandes gerados nesta rodada. Esse valor é o volume de temporários removido, sem descontar os novos arquivos conservados. O GGUF experimental final ocupa aproximadamente 10,01 GiB. Não entrou no catálogo do Pilot. Mantive o Q4_K_XL e seu DFlash2 porque o Q4 ainda é uma referência de maior fidelidade no [teste anterior](muse-glimmer-vram-moe-rtx5070.pt-BR.md). A revisão automática bloqueou a remoção de aproximadamente 143 MiB de caches anteriores e 17 MiB da contraprova do treino.

Para uma próxima rodada, a prioridade é obter ganho mensurável com mais esparsidade. Treinar a previsão do erro após a projeção de descida seria mais direto que usar somente energia SwiGLU. Um ensaio posterior pode congelar a base, ajustar adaptadores de baixo posto por especialista com dados diversos e destilação de logits, testar novamente os 13 grupos em contexto longo e medir kernels e tráfego de memória. Qualquer ganho terá de sobreviver a prompts externos, comparações alternadas e custo de quantizar ou aplicar os adaptadores. A evidência desta rodada não justifica trocar o modelo principal.
