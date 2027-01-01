# Muse Glimmer 1.5, ensaio do primeiro bloco em CPU

[English](README.md) · Português (Brasil)

Teste local em Windows x64. O arquivo `measured.txt` guarda as dimensões, o inventário de tensores, a rota de cada amostra e as medianas. O programa Rust lê o GGUF UD-Q4_K_XL em modo somente leitura. O [GGML b13514](https://github.com/ggml-org/llama.cpp/tree/b13514/ggml/include) lê os metadados e desquantiza cada linha Q4_K. Todas as projeções usam FP32, uma thread, sem GPU.

## Pesos e memória

A soma dos 156 tensores de projeção FFN dos 52 blocos é 11.662.589.952 bytes, ou 20.733.493.248 parâmetros. As normas continuam compartilhadas. O arquivo tem 15.686.273.120 bytes e contém 15.673.149.440 bytes de tensores, incluindo os FFNs.

| Especialistas por bloco | Bytes dos tensores, com roteadores |
|---|---:|
| Original denso, sem roteador | 15.673.149.440 |
| 2 cópias | 27.337.123.840 |
| 4 cópias | 50.663.688.192 |
| 8 cópias | 97.316.816.896 |

As linhas com cópias são projeções calculadas sobre o inventário real. Para E especialistas, o cálculo adiciona (E − 1) × 11.662.589.952 bytes e 52 × 6.656 × E × 2 bytes para roteadores FP16 sem viés. Não inclui overhead do arquivo, buffers de execução, KV, gradientes ou estado do otimizador. Em top-1, cada token ainda usa um FFN de largura completa. As cópias idênticas só se especializariam após treinamento. Dividir os canais em grupos mantém os parâmetros originais armazenados, mesmo quando se usa um subconjunto por entrada.

## Experimento numérico

1. Cada exemplo é uma sequência independente de um único ID. São 48 IDs reais, início 157, passo 3.797. Os primeiros 32 servem à calibração e os últimos 16 à avaliação. Essa amostra intencionalmente pequena não representa uma distribuição natural de mensagens.
2. O programa reconstrói o [bloco 0 do Muse](https://github.com/ggml-org/llama.cpp/blob/b13514/src/models/muse-glimmer.cpp#L49-L143). A atenção causal de um token tem softmax unitário por cabeça. Por isso Q, K e RoPE não afetam a saída neste caso. São computados embedding, normalizações, projeção V, GQA, gate, projeção de saída, residual e normalização pré-FFN. Nenhuma ativação aleatória é usada. Pode haver diferenças numéricas em relação ao kernel CUDA ou a ativações de menor precisão.
3. O FFN é SwiGLU. O caminho de referência calcula todas as 19.968 ativações. A partição separa as linhas de gate e up, junto com as colunas de down, em quatro grupos contíguos de 4.992 canais. Quando ativos, os grupos são somados sem reescala. O roteador de quatro saídas ajusta uma regressão linear em 12 passagens, com atualização por exemplo. Para a saída densa y e a contribuição de um grupo g, o alvo é o produto interno entre g e y dividido pelo quadrado da norma de y. A seleção top-k usa exclusivamente a entrada pré-FFN na avaliação.
4. O controle de clonagem materializa quatro matrizes idênticas de cada vez, apenas nesta camada. Para cada token, uma delas é selecionada com peso unitário para as três projeções. A partição usa máscaras de canais no cálculo dos produtos. A verificação exaustiva enumera todas as combinações de k grupos por entrada, escolhendo o menor erro possível com a soma simples desses grupos. Esse oráculo precisa conhecer a resposta densa e não é uma técnica de aceleração.
5. O código checa por asserções que as cópias preservam os valores, que a rota esparsa reproduz a soma das contribuições selecionadas e que os quatro grupos juntos reconstroem a saída densa com erro relativo inferior a 0,0001 por exemplo. O top-1 ativou o quarto grupo em 15 dos 16 exemplos e o primeiro no restante.

| Variante | Erro relativo L2 do FFN | Cosseno do FFN | Erro relativo L2 após norma e residual |
|---|---:|---:|---:|
| Clone top-1 | 0% | 1 | 0% |
| Partição top-1 | 70,83% | 0,7551 | 34,55% |
| Partição top-2 | 46,18% | 0,9102 | 21,44% |
| Partição top-3 | 26,18% | 0,9721 | 12,45% |
| Partição top-4 | 0,000037% | 1,0000 | 0,000022% |
| Oráculo top-1 | 69,65% | 0,7570 | 34,55% |
| Oráculo top-2 | 45,21% | 0,9102 | 21,44% |
| Oráculo top-3 | 24,32% | 0,9726 | 12,45% |

Valores medianos. O erro relativo é a norma L2 da diferença dividida pela norma L2 da referência. O ensaio mede desvio vetorial em um bloco. Não permite inferir perda percentual de qualidade em respostas, desempenho em tokens/s, nem o resultado de outras partições, ponderações ou treinamento continuado. Só houve ajuste do roteador do primeiro bloco.

## Reprodução

Em PowerShell 7.4 ou superior, nesta pasta, com Rust MSVC x64 e a DLL b13514 de Windows originalmente verificada pelo laboratório. Os caminhos são relativos ao laboratório local. Use apenas a DLL indicada e os pesos indicados, pois o teste acessa a ABI dessa revisão.

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$gguf = "$env:MLX_PILOT_DATA_DIR\models\muse-glimmer-1.5-30b-ud-q4_k_xl\Muse-Glimmer-1.5-30B-UD-Q4_K_XL.gguf"
$dll = (Resolve-Path '..\..\llama').Path
if ((Get-FileHash "$dll\ggml-base.dll").Hash -ne '27F1056558F7E08446BB19C24A8D95975564232305EC48DEC21D42F5DEA09963') { throw 'DLL inesperada' }
if ((Get-FileHash $gguf).Hash -ne '638bff03d01a73b9a6efb869f8044e629f42664e947d1fc41956cdc192d584fa') { throw 'GGUF inesperado' }
$env:PATH = "$dll;$env:PATH"
$env:OMP_NUM_THREADS = '1'
rustfmt --edition 2024 --check ffn.rs
clippy-driver --edition 2024 --emit=metadata -C codegen-units=1 -C target-cpu=native -D warnings ffn.rs
rustc --edition 2024 -D warnings -C codegen-units=1 -C target-cpu=native -O ffn.rs
.\ffn.exe $gguf > repeated.txt
Get-FileHash ../../../../docs/benchmarks/muse-rtx5070-2026-12-19/layer/measured.txt,repeated.txt
```

Duas execuções locais com rustc 1.100.1 produziram a mesma saída SHA-256 `47A46124D4889CDE48556EB2C44F7B5FD8F95890C1E3300174245982F9EADF8F`. Outra CPU ou compilador pode alterar os últimos dígitos dos cálculos FP32.
