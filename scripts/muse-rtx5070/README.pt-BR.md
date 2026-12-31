# Laboratório de inferência da RTX 5070

[English](README.md) · [Protocolo CUDA independente](../../docs/integration/rtx5070-synthetic.pt-BR.md)

Experimentos independentes da distribuição do MLX Pilot. Estes programas não são carregados no Chat ou no Agente. As medições usam texto local, sem execução de códigos produzidos pelos modelos.

- [Próxima rodada no Mac mini](mac/PROXIMA-RODADA.md) e [cliente Rust multiplataforma](runner/README.pt-BR.md).
- [Strata 0.2.32 × 0.2.37 com os mesmos pesos do Qwen4](../../docs/strata-0.2.37-rtx5070.pt-BR.md). Inclui prefill, primeiro token, primeira resposta visível e geração com MTP 3 ou DFlash 2.
- [Qwen4 × Muse Q4](../../docs/muse-glimmer-vs-qwen4-rtx5070.pt-BR.md), [IQ2_XS e IQ2_XXS](../../docs/muse-glimmer-vram-moe-rtx5070.pt-BR.md) e [dados das 21 séries](../../docs/benchmarks/muse-rtx5070-2026-12-19/README.md).
- [MoE em 52 camadas](../../docs/muse-moe-rtx5070.pt-BR.md), [código do grafo](moe/muse.patch) e [resultados pareados](../../docs/benchmarks/muse-moe-rtx5070/README.md).

## Protocolo compartilhado

A pasta `mac` contém os nove arquivos originais de `Muse-Qwen4-Mac-mini.zip` descompactados e o roteiro da próxima rodada. A versão inicial do [PR #84](https://github.com/MLX-Pilot/MLX-Pilot/pull/84) usou a bateria histórica. A [suíte do Windows](mac/suite.json) fixa 25 requisições em `main` e quatro em `probe`, incluindo um aquecimento por série. O SHA-256 de suite.json é `c03ad2e92e06735272ed269edf7da2621e2912b965675ad8aa195f323619e462`. Os textos e gabaritos são sintéticos ou públicos. Mantenha os gabaritos fora das mensagens.

É possível testar a suíte e conferir os dados publicados sem modelos, sem acionar a GPU e sem Node.js. Execute a partir da raiz do Pilot. O segundo comando requer PowerShell 7.4 ou mais recente.

```sh
cargo test --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml
pwsh -NoProfile -File scripts/muse-rtx5070/moe/verify.ps1 -Published
```

## Reprodução no Windows

Use uma cópia de trabalho limpa com o histórico Git, Rust, PowerShell 7.4+, drivers NVIDIA e `nvidia-smi`. Defina `MLX_PILOT_DATA_DIR` na sessão com o caminho absoluto da pasta de dados do Pilot. Os scripts de coleta usam a disposição de arquivos da máquina medida. Confira os caminhos e hashes antes de iniciar.

- Em `scripts/muse-rtx5070/llama/`, extraia as DLLs e executáveis dos dois arquivos CUDA 13.5 da [release b13514](https://github.com/ggml-org/llama.cpp/releases/tag/b13514). Confira [llama.json](llama.json).
- Consulte [weights.json](weights.json), [draft.json](draft.json), [IQ2_XS](small/IQ2_XS.json) e [IQ2_XXS](small/IQ2_XXS.json). Na pasta de dados os GGUF ficam em `models/muse-glimmer-1.5-30b-ud-<quantização em minúsculas>/`. O auxiliar usado no Q4 fica em `scripts/muse-rtx5070/drafter/`.
- Os mecanismos de medição esperam `target/debug/compare-muse.exe` na raiz do repositório. Antes de executar os roteiros dos relatórios, defina `$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'target'` e rode `cargo build --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml`.
- A referência Qwen4 depende da instalação Strata 0.2.32 e do seu Control, que usa o Python já incluído no Strata. O script `qwen/session.ps1 -CheckOnly` exige o mesmo perfil preparado e a mesma versão de engine. Uma falha nessa verificação impede equivalência automática com a configuração histórica. Não substitua o perfil do usuário.
- Use nomes de rodada inéditos. A execução local gera dados de sessão, respostas, arquivos grandes e logs que podem conter caminhos privados. Não adicione a árvore de execução ao Git. Os pesos, parâmetros treinados, caches, binários e chaves não acompanham os fontes.

O ensaio em CPU do [primeiro FFN](small/layer/README.pt-BR.md) antecede o estudo de rede completa. O [patch experimental](moe/muse.patch) usa o código do llama.cpp sob a [licença do projeto original](moe/LICENSE.llama.cpp). Os dois arquivos `corpus.txt` preservam bytes do próprio Pilot, conforme descrito no relatório MoE.
