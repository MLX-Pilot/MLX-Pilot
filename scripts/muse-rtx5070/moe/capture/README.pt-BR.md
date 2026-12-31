# Ativações para calibrar o Muse 1.5

[English](README.md) · Português (Brasil)

Os experimentos usam o GGUF IQ2_XXS de SHA-256 `e47bd96abd79f277b86a73869b8cdcd29236b8a3a292940aff608cf5ea921339` e o llama.cpp b13514. As duas coletas do professor denso ocorreram com as DLLs originais no Windows x64, RTX 5070, 53 de 53 camadas na CUDA e o embedding de entrada no host. Consulte `capture.err` e `../teacher/capture.err` para as configurações e alocação efetivas. O servidor interativo e a geração de texto não participam desta coleta.

## Dados

O script `corpus.ps1` lê documentos de `bb6b487f89cffbb354cc9cd4c185004fef74f0e1` do Pilot via Git e registra caminhos e hashes em `sources.csv`. Use PowerShell 7.4 ou posterior para preservar os bytes. Cada sessão usa os primeiros 512 tokens do documento, com os tokens especiais de início definidos pelo vocabulário e sem interpretar marcações de controle no texto. O programa limpa todo o cache KV antes de cada sessão e rejeita duplicatas de sequências inteiras.

Treino, 4.096 tokens em oito sessões

1. `docs/local-runtime-doctor.pt-BR.md`
2. `docs/plugin-platform.pt-BR.md`
3. `docs/channel-bridge-protocol-v1.pt-BR.md`
4. `docs/agent_architecture.md`
5. `docs/ooda-runtime.md`
6. `crates/core/src/lib.rs`
7. `crates/providers/llamacpp/src/lib.rs`
8. `crates/daemon/src/runtime_doctor.rs`

Reserva, 1.024 tokens em duas sessões

1. `docs/brand-identity.pt-BR.md`
2. `crates/daemon/src/lib.rs`

A reserva contém documentos diferentes do mesmo repositório. Não é uma avaliação de generalização para outros domínios. Se for usada para escolher hiperparâmetros, reporte-a como validação.

## Formato

Cada arquivo binário tem uma linha por token, em ordem de documento e posição. FP32 little endian, sem cabeçalho. Para cada uma das 52 camadas L de 0 a 51, os callbacks de avaliação capturam os seguintes dados.

- `x-L.bin` com 6.656 elementos por linha da entrada `ffn_norm-L`, após a normalização do FFN.
- `y-L.bin` com 78 elementos por linha. Cada elemento é a soma dos quadrados de 256 canais contíguos de `ffn_swiglu-L`, acumulada em FP64 e gravada em FP32. É uma aproximação da importância dos grupos antes da projeção de saída, sem incluir a interação entre as contribuições projetadas.
- O modo `run-z.ps1` realiza uma nova passagem nos mesmos tokens e grava `z-L.bin` com 6.656 elementos por linha de `ffn_post_norm-L`, antes do residual. A série densa de referência está em `../teacher/{train,test}`. O estudante precisa usar o mesmo vocabulário e política de início do professor.

O lote e microlote têm 128 posições. Todas solicitam saída para que a camada final mantenha as 128 linhas. As verificações incluem nomes, tipos, dimensões, contiguidade, contagem por lote, valores finitos, buffers não vazios e tamanhos finais. Os diretórios são promovidos de `.pending` somente ao término da coleta.

O modo Z também aceita `pilot_route-L` inteiro contíguo de dimensão k × 128 e conta a seleção de cada especialista em `routes.csv` por sessão agregada (train ou test) e camada. Para uma camada com roteamento, verifica k entre 1 e 13, IDs distintos no intervalo 0..12 em cada token, número esperado de tokens e total de seleções igual a k vezes esse número. Camadas sem o callback aparecem com k zero. A coleta original do professor precedeu essa instrumentação de roteamento e não tem CSV. Nenhum número de velocidade obtido durante callbacks deve ser usado como benchmark.

## Reprodução

Use PowerShell 7.4+, Git, MSVC x64 e a disposição local de arquivos do experimento, sob `scripts/muse-rtx5070/moe`. Em uma cópia de trabalho nova, com o modelo original, a árvore de fontes e as bibliotecas de importação já preparadas.

```powershell
Set-Location scripts\muse-rtx5070\moe\capture
.\build.ps1
.\corpus.ps1
.\run.ps1
$gguf = "$env:MLX_PILOT_DATA_DIR\models\muse-glimmer-1.5-30b-ud-iq2_xxs\Muse-Glimmer-1.5-30B-UD-IQ2_XXS.gguf"
.\run-z.ps1 -Runtime ..\..\llama -Model $gguf -Dest ..\teacher
.\run-z.ps1 -Runtime ..\bin -Model $modeloConvertido -Dest ..\student
```

Antes da última chamada, defina `$modeloConvertido` com o caminho absoluto do GGUF do estudante. Use destinos novos e apenas DLLs locais confiáveis. Os scripts não instalam nada globalmente. Dados brutos de treino e teste são regeneráveis e volumosos.
