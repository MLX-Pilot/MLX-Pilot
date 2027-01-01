# Muse Glimmer 1.5 na RTX 5070 de 12 GB

[English](muse-glimmer-vram-moe-rtx5070.md) · Português (Brasil)

[Dados públicos e metodologia](benchmarks/muse-rtx5070-2026-12-19/README.md) · [Kit para reprodução](../scripts/muse-rtx5070/README.pt-BR.md) · [Conversão completa em MoE](muse-moe-rtx5070.pt-BR.md)

**Escolha para velocidade e folga de VRAM — UD-IQ2_XXS, contexto 4.096, KV F16 e 53/53 camadas na CUDA.** Mantive o Q4 original para tarefas em que fidelidade tem prioridade e preservei o Qwen4 padrão. Há um novo lançador local, separado do aplicativo. O perfil não muda o comportamento do Chat ou do Agente.

## Uso neste PC

Com os outros modelos descarregados, execute no PowerShell o comando abaixo e abra [a interface local](http://127.0.0.1:18086) depois do carregamento. Encerre com Ctrl+C. O servidor escuta em loopback sem senha e sem ferramentas de agente.

```powershell
& "scripts\muse-rtx5070\Abrir-Muse-VRAM.ps1"
```

O GGUF está em `$env:MLX_PILOT_DATA_DIR\models\muse-glimmer-1.5-30b-ud-iq2_xxs`. O lançador usa o llama.cpp CUDA b13514 de `scripts/muse-rtx5070/llama`. Mantenha a pasta local do experimento. A configuração medida vale para esse lançador. A execução direta pelo provedor genérico do Pilot pode usar outras opções.

## Configuração e evidência de GPU

Windows x64, i5-11400F, 32 GiB de RAM, RTX 5070 com 12.227 MiB, driver 621.01. Os pesos vêm da [mesma revisão da Unsloth](https://huggingface.co/unsloth/Muse-Glimmer-1.5-30B-GGUF/tree/2f2d818a542e31d00203291df69713c8fbbf11bf). O [guia de hardware](https://unsloth.ai/docs/models/muse-glimmer) lista o IQ2_XXS na faixa de 12 GB. O menor IQ3 da revisão tem 13.124.419.872 bytes, maior que a memória física total da placa. O IQ2_M tem 12.251.578.656 bytes, excedendo a memória livre medida já antes de alocar o KV e as áreas de trabalho. O tamanho do arquivo inclui metadados. Os dois IQ2 testados usam tipos mistos por tensor.

| Arquivo | Bytes | SHA-256 conferido |
|---|---:|---|
| UD-IQ2_XS | 11.508.309.792 | `156983ef904295d7f4d729ea319eb59c305b182d9c58dd7659a256675c2b8909` |
| UD-IQ2_XXS | 10.740.580.128 | `e47bd96abd79f277b86a73869b8cdcd29236b8a3a292940aff608cf5ea921339` |

O [carregador do llama.cpp](https://github.com/ggml-org/llama.cpp/blob/b13514/src/llama-model.cpp#L1881-L1883) deixa a entrada na CPU por padrão. Usei o [override de tensor](https://github.com/ggml-org/llama.cpp/blob/b13514/src/llama-model-loader.cpp#L1288-L1311) para incluir também a tabela de entrada. A configuração final usa `--fit off -ngl 53 -ot "^token_embd[.]weight$=CUDA0" --load-mode none -fa on -b 256 -ub 128 -c 4096 -np 1`. Não usei DFlash2 nas variantes IQ2, pois só o auxiliar do Q4 já ocupava cerca de 1.784 MiB de VRAM.

- Atribuição no log do XXS e do lançador — 53/53 camadas, buffer de modelo de 10.230,49 MiB exclusivamente na CUDA0, KV de 52 e 87,75 MiB na CUDA0 e buffer de cálculo de 43,82 MiB na CUDA0. Os 0,77 MiB de saída e 8,07 MiB de cálculo em CUDA_Host não são pesos.
- Nas amostras do Windows, o processo do XXS usou 10.587,6 a 10.593,6 MiB de memória dedicada e 88 MiB de memória compartilhada. O [WDDM](https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/) também contabiliza memória de suporte. Não há evidência de transferência contínua de camadas no XXS. Isso não garante residência física de cada página em cada instante sob nova carga do Windows.
- Com o XS em F16 houve forte tráfego PCIe mesmo com 53/53 camadas. Na janela de 48 amostras durante a geração, a mediana de recepção da GPU foi 11.068,5 MB/s. No XXS foi 3 MB/s em 108 amostras, máximo 113 MB/s, segundo o [nvidia-smi dmon](https://docs.nvidia.com/deploy/nvidia-smi/index.html). As amostras cobrem a placa inteira e janelas diferentes. Isso é compatível com pressão de memória no XS, sem identificar por si só qual alocação passou pelo PCIe.
- Para o XS, mudar para KV Q8_0 em K e V e lotes 128/64 reduziu a pressão sobre a placa. A mediana de recepção caiu para 3 MB/s, com picos de 4.961 MB/s. Alterei os dois ajustes em conjunto. Havia um download para a outra variante durante parte da sessão XS F16. Os testes finais do XXS foram repetidos sem downloads.

## Resultados de inferência

Medições de 19/12/2026, uma sequência, mesmo texto e limites, temperatura zero, `low` para o Muse e sem cache de prompt. O cliente Rust exige streaming concluído, contagem de tokens e motivo de término. Cada série completa tem um aquecimento descartado e 24 respostas medidas. Os modelos compactos foram executados isoladamente e o XXS foi recarregado no lançador local, com a interface HTTP disponível. O Q4 otimizado com DFlash2 e o Qwen4 Q3_K Strata MTP 3 sem raciocínio são [medições anteriores neste computador](muse-glimmer-vs-qwen4-rtx5070.pt-BR.md). A comparação com o Qwen4 usa outra arquitetura, tokenizador e modo de raciocínio.

Taxas de geração em tokens/s, medianas por cenário. O fator final compara XXS na primeira bateria com Q4. O XS com KV Q8 também usa lotes menores.

| Teste | N | Muse Q4 | XS F16 | XS Q8 | XXS F16 | XXS lançador | Qwen4 | XXS/Q4 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Entrada curta | 5 | 8,05 | 27,62 | 44,86 | 47,63 | 47,69 | 119,80 | 5,92× |
| Entrada longa | 5 | 6,36 | 12,99 | 43,44 | 46,30 | 46,33 | 121,90 | 7,28× |
| Código | 1 | 6,34 | 24,61 | 44,70 | 47,38 | 47,40 | 114,50 | 7,47× |
| Manual em português | 1 | 5,83 | 24,53 | 44,69 | 47,41 | 47,36 | 97,80 | 8,13× |
| Lista JSON | 3 | 11,06 | 24,64 | 44,60 | 47,36 | 47,26 | 184,20 | 4,28× |
| Gabarito | 9 | 14,49 | 25,86 | 44,55 | 47,23 | 47,27 | 122,10 | 3,26× |

Os hashes de prompts e limites de saída conferem com a bateria do Q4. As quatro rodadas compactas acertaram as nove questões de resposta exata, além de três listas JSON de dez produtos. A taxa conta todos os tokens gerados, incluindo raciocínio. O corte em 128 tokens é um recorte de desempenho. Nos prompts longos houve texto visível em 1/5 com XS F16, 0/5 com XS Q8 e 2/5 com XXS nas duas rodadas. As gerações de código e de manual em português têm limite de 512 tokens e não foram pontuadas como soluções completas.

Com o XXS, o tempo mediano até texto visível em entrada curta caiu de 7,28 s para 2,01 s. A mediana de duração da lista JSON caiu de 39,27 s para 8,29 s. Nas entradas longas, o prefill passou de 521,56 para 1.225,58 tokens/s. A duração total por pedido de 128 tokens foi de 4,52 s no XXS. O tempo de geração isolado não inclui toda a leitura do prompt.

Ao repetir as cinco entradas longas no lançador com limite de 512 tokens, todas exibiram texto. A mediana de geração foi 45,83 tokens/s, com 39,61 tokens/s de ponta a ponta, 4,76 s até texto visível e 12,93 s por requisição. As cinco atingiram o limite de 512. Isso confirma que exibiram texto, sem provar que terminaram o plano solicitado.

### Recursos

| Perfil | RSS máximo do motor MiB | VRAM total em uso MiB | VRAM livre mínima MiB | Pico W | Pico °C |
|---|---:|---:|---:|---:|---:|
| Q4 com DFlash2, medição anterior | 7.979 | 11.544 | 399 | 128,72 | 63,73 |
| XS com KV F16 | 999 | 11.554 | 390 | 183,30 | 70,56 |
| XS com KV Q8 | 862 | 11.536 | 408 | 256,43 | 81,93 |
| XXS com KV F16 | 799 | 10.950 | 994 | 256,68 | 81,91 |
| XXS pelo lançador | 1.022 | 10.948 | 996 | 257,14 | 82,79 |
| XXS pelo lançador, saídas de 512 | 1.025 | 10.948 | 996 | 256,60 | 84,27 |

O RSS é memória física do processo. O uso da VRAM, a potência e a temperatura são amostras da placa inteira via nvidia-smi durante os pedidos, incluindo o aquecimento. Memória reservada pelo driver faz com que uso e espaço livre não somem toda a capacidade nominal. Os picos de potência não representam energia total por resposta. O teste com saídas de 512 foi realizado logo após o teste principal, com a placa já quente. Não alterei limites de potência, clocks, refrigeração nem políticas do Windows.

## Fidelidade em relação ao Q4

Executei [llama-perplexity da b13514](https://github.com/ggml-org/llama.cpp/blob/b13514/tools/perplexity/README.md) com o Q4 como referência de logits. O corpus alterna blocos de 25 linhas do README em português e do Rust em `crates/hardware-fit/src/lib.rs` no commit `bb6b487f89cffbb354cc9cd4c185004fef74f0e1` do Pilot. Comparei oito blocos de 512 tokens. O [cálculo de divergência](https://github.com/ggml-org/llama.cpp/blob/b13514/tools/perplexity/perplexity.cpp#L562-L575) usa 255 previsões por bloco, ou 2.040 posições. Mantive 31 camadas em CUDA nos três modelos, Flash Attention, KV F16 e lotes 512/128, para separar o efeito dos pesos das configurações de chat.

| Variante | Perplexidade pareada | Variação em relação ao Q4 | Divergência KL média | Mesmo token top-1 do Q4 |
|---|---:|---:|---:|---:|
| Q4_K_XL | 5,3628 | Referência | — | — |
| IQ2_XS | 5,4552 | +1,72% | 0,06881 | 88,92% |
| IQ2_XXS | 5,5649 | +3,77% | 0,08159 | 88,68% |

A linha Q4 usa a referência pareada lida do arquivo de logits durante a comparação. A passagem original de gravação reportou 5,3723. Menor perplexidade indica maior probabilidade atribuída ao texto desse corpus. A concordância top-1 mede repetição da escolha do Q4, sem afirmar que ele sempre acerta. A diferença entre 88,92% e 88,68% é pequena para esta amostra. O aumento de perplexidade e a divergência mostram que a compressão afeta as previsões apesar do empate nas perguntas. A referência Q4 também é quantizada. Não validei equivalência ao BF16, tarefas de agente em repositórios, imagens, vídeo ou contexto de 1M.

## O que a transformação em MoE faria

O [Muse Glimmer 1.5 da Meta](https://huggingface.co/meta-models/Muse-Glimmer-1.5-30B) é denso. Na [implementação do llama.cpp usada aqui](https://github.com/ggml-org/llama.cpp/blob/b13514/src/models/muse-glimmer.cpp#L20-L47), o FFN usa três matrizes. O gate do SwiGLU controla ativações e não seleciona especialistas.

O [trabalho original de sparse upcycling](https://arxiv.org/abs/2212.05055) inicializa um MoE a partir de pesos densos e continua o treinamento. Há também [variantes com especialistas de granularidade menor](https://arxiv.org/abs/2410.07524). O [MergeKit](https://github.com/arcee-ai/mergekit/blob/main/docs/moe.md) documenta reunir os FFNs de modelos compatíveis sob atenção compartilhada. Não encontrei um conjunto de especialistas Muse 1.5 ajustados e um roteador validado para esse runtime. Mesmo com especializações úteis, armazenar todos os FFNs exige memória para todos eles. O roteamento reduz o conjunto ativo em relação ao total do MoE.

### Ensaio em Rust com pesos reais

O inventário do GGUF Q4 revelou 156 matrizes de projeção FFN em 52 blocos. Elas somam 20.733.493.248 parâmetros e ocupam 11.662.589.952 bytes. A tabela estima a memória de tensores com FFNs clonados na mesma precisão e roteadores FP16 sem viés. Exclui KV, buffers de trabalho e metadados do arquivo. Não foram criados os arquivos completos de 2 ou 4 especialistas.

| Configuração | Tensores em GiB | Trabalho FFN por token com top-1 |
|---|---:|---|
| Q4 denso | 14,60 | Um FFN |
| Duas cópias por bloco | 25,46 | Um FFN inteiro e roteamento |
| Quatro cópias por bloco | 47,18 | Um FFN inteiro e roteamento |

A prova numérica em `scripts/muse-rtx5070/small/layer/ffn.rs` reconstrói em CPU o primeiro bloco a partir do Q4, com projeções em FP32. Usa 48 sequências independentes de um token, 32 para ajuste do roteador linear e 16 para avaliação. As cópias idênticas preservaram a saída. Para diminuir o trabalho ativo, dividi os 19.968 canais em quatro grupos contíguos de 4.992. O roteador tenta selecionar os grupos que mais contribuem para a saída. O teste compara os vetores resultantes com o bloco denso. As medianas são erros relativos de norma L2.

| Rota | Erro na saída do FFN | Erro após norma e residual |
|---|---:|---:|
| Um de quatro clones idênticos | 0% | 0% |
| Um de quatro grupos menores | 70,83% | 34,55% |
| Dois grupos | 46,18% | 21,44% |
| Três grupos | 26,18% | 12,45% |
| Quatro grupos | 0,000037% | 0,000022% |

Os dois ensaios produziram arquivos idênticos. No top-1, 15 de 16 amostras escolheram o mesmo grupo. Até o melhor par escolhido conhecendo a saída densa teve 45,21% de erro mediano no FFN nessa divisão. Esses números medem um único bloco e não expressam perda de acertos de um chatbot. Outras partições, por exemplo com [agrupamento por ativação](https://arxiv.org/html/2602.15521v1), exigem outra calibração e validação. Manter as quatro partes residentes conserva os pesos originais e acrescenta o roteador. O ensaio não produziu um checkpoint MoE treinado. Não alterei os pesos originais.

## Auditoria e reprodução

O arquivo privado da execução original contém 96 entradas verificadas, incluindo os fontes do cliente Rust e do ensaio do bloco 0, parâmetros, versões, medições, logs filtrados, corpus, respostas visíveis e verificações. Não contém pesos ou credenciais. Os arquivos `small/validated.json` e `small/metrics.json` resumem as séries. O teste do lançador verificou a linha de comando, o endpoint de saúde e HTTP 200 na interface. O cliente Rust passou em quatro testes e no Clippy com avisos tratados como erros. O ensaio do bloco 0 tem instruções próprias em `small/layer/README.md`.

Para repetir a bateria do XXS na instalação local, encerre o lançador, use PowerShell 7 e escolha uma pasta inédita para cada rodada. O script encerra o servidor que ele mesmo iniciou.

```powershell
$w = (Resolve-Path 'scripts/muse-rtx5070').Path
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'target'
cargo build --locked --manifest-path "$w\runner\Cargo.toml"
& "$w\muse.ps1" -Label xxs-reteste -Quant IQ2_XXS -Suite main -Layers 53 -EmbGPU -NoMap -Batch 256 -Micro 128
& "$w\stats.ps1" -Labels 'small/xxs-reteste' -ByGroup
```

O script `small/fidelity.ps1` exige os três GGUF e um diretório de saída `fidelity` novo. Para repetir esse ensaio, recupere o IQ2_XS da revisão e SHA-256 indicados e coloque-o em `small/weights`. As medições e os logs continuam disponíveis. O IQ2_XS e o arquivo temporário de logits foram removidos após os testes. O Q4 e seu auxiliar preexistente foram preservados.
