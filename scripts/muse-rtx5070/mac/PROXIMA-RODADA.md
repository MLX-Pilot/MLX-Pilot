# Próxima rodada no Mac mini M4

No MLX-Pilot/MLX-Pilot, continue o PR em rascunho [#84](https://github.com/MLX-Pilot/MLX-Pilot/pull/84). O objetivo é comparar o Muse nas mesmas condições do Windows e descobrir se alguma variante melhora a experiência em 24 GB unificados. Trabalhe em português e registre resultados reais, inclusive falhas.

## Sincronizar sem perder trabalho

Siga AGENTS.md. Inspecione remoto, status e worktrees antes de mexer no Git. Faça `git fetch origin --prune`. Se a árvore estiver limpa e a branch ainda corresponder ao PR aberto, use os comandos abaixo. Se houver alterações locais, preserve-as e use uma worktree limpa. Não force reset nem push. Se o PR já tiver sido integrado, use uma nova branch de testes baseada na main atual.

```sh
git switch feat/muse-qwen-m4
git pull --ff-only origin feat/muse-qwen-m4
git merge --no-edit origin/main
```

Leia [o protocolo original](PROMPT-MAC-MINI.md), [a suíte](suite.json), os sete JSONL `windows-*`, os três relatórios `docs/muse-*.md` e a pasta `docs/benchmarks/muse-qwen-m4`. Use este plano como complemento e prioridade para a nova rodada. Atualize a pendência sobre o ZIP no relatório do Mac após conferir os arquivos. Entre o plano antigo do M4 e a série Windows há oito pares com mesmo texto e limite, cinco curtos e três longos. A coincidência não garante template ou raciocínio iguais. Preserve a série anterior e separe medições novas.

## Primeiro, medir com o mesmo protocolo

1. Registre chip, núcleos GPU, RAM, macOS, build do runtime, hash dos GGUF e do template. Não altere perfis, drivers ou padrões do Pilot. Registre memória disponível, pressão, swap e disco antes e depois. Termine downloads antes de medir. Execute um modelo por vez em loopback, sem acesso a ferramentas ou execução de código gerado. Se a pressão entrar em estado crítico, pare a carga e registre o motivo.
2. Priorize o [Muse 1.5 UD-IQ2_XXS](https://huggingface.co/unsloth/Muse-Glimmer-1.5-30B-GGUF/tree/2f2d818a542e31d00203291df69713c8fbbf11bf) com SHA-256 `e47bd96abd79f277b86a73869b8cdcd29236b8a3a292940aff608cf5ea921339`. Teste llama.cpp b13514 arm64 com Metal. Confira no log se há fallback para CPU e quais operações ou camadas o causam. Compare também com b13519 se disponível. Use o template original com raciocínio low, sem forçar resposta direta. Contexto 4096, uma sequência, KV F16, temperatura 0, seed 42, cache de prompt desligado, batch 256, microbatch 128 e Flash Attention quando disponível. Registre divergências. Nunca use os flags CUDA do Windows no Mac.
3. Compile o [cliente Rust](../runner/README.md) antes das medições. Configure o alias local `muse` e uma porta livre. Exemplo com o servidor já ativo em 18087, na raiz do repositório.

```sh
manifest=scripts/muse-rtx5070/runner/Cargo.toml
cargo test --locked --manifest-path "$manifest"
cargo build --locked --manifest-path "$manifest"
cargo run --locked --manifest-path "$manifest" -- 18087 low probe m4-xxs-probe.jsonl
cargo run --locked --manifest-path "$manifest" -- 18087 low main m4-xxs-main-a.jsonl
```

4. Refaça o controle com o mesmo Q4 do Mac sem e com DFlash2 de três propostas. Não misture quantizações ou modos de raciocínio ao atribuir ganhos ao drafting. Separe o teste de resposta direta do protocolo low. Faça duas rodadas independentes invertendo a ordem dos finalistas. Cada `main` inclui um aquecimento descartado, cinco curtas, cinco longas, código, prompt inédito, três listas de dez produtos e nove questões verificáveis. Use destinos novos. Execute `visible` separadamente para medir as cinco longas com saída de 512 tokens quando faltar resposta visível. Identifique eventuais ganhos de kernels, de precisão dos pesos ou de descarte de raciocínio separadamente.
5. Para o Qwen4, repita Q2_K com e sem MTP e oMLX 3 bits, priorizando a comparação de tempo até resposta útil, precisão e consumo. Use o cliente do PR #84 para os 23 casos históricos. Para a suíte nova, adapte o cliente Rust em isolamento se necessário. Os modos qwen do cliente Windows têm ID e autenticação específicos do Strata. Não envie credenciais a endpoints externos. Registre o que não for comparável.

## Depois, investigar MoE no Metal

O modelo do Windows manteve os 78 blocos de pesos e calculou 77 por token. A execução foi mais lenta e não economizou VRAM. Não presuma economia de memória no Mac. Confira em b13514 o suporte Metal para `ggml_mul_mat_id` nos tipos reais dos tensores do GGUF e para a seleção top-k. Faça primeiro um teste numérico pequeno. Se compatível e houver espaço, compile o [patch](../moe/muse.patch) em uma árvore isolada e use o [procedimento completo](../../../docs/muse-moe-rtx5070.md). Adapte apenas a compilação e a coleta para arm64. Não carregue a DLL do Windows. O Git contém fontes e hashes, sem pesos treinados. Um aluno treinado no Mac é uma nova variante, salvo se o SHA final coincidir.

Teste o denso e o controle com todos os especialistas na mesma compilação antes de comparar o aluno. Meça as rotas das 52 camadas e repita perplexidade pareada, KL, concordância top-1 e a suíte de geração. Se o backend cair na CPU, identifique a operação, custo e impacto. Se a meta for menor consumo, priorize a quantização densa e teste separadamente KV quantizado compatível ou carregamento parcial com controle de qualidade. Sem suporte ou recurso suficiente, registre o bloqueio e conclua os testes densos.

## Publicar

Registre os resultados em subpasta nova datada de `docs/benchmarks/muse-qwen-m4`. Publique tabela, comandos, versões, hashes, JSONL sanitizados, limites e falhas. Mostre medianas de prefill e decode, TTFT, primeiro texto visível, duração, tokens, acertos, JSON válido, aceitação de drafts, pressão, pico de memória e variação de swap. Não some RSS e alocação Metal sem descontar memória compartilhada. Diferencie séries curtas de medições repetidas. Preserve os dados originais do PR e não publique pesos, respostas privadas, caches, tokens de acesso ou caminhos pessoais.

Execute os testes relevantes, formatação, Clippy e a validação de hashes. Encerre os processos do laboratório. Faça commit e push apenas da branch de trabalho, atualize o PR em rascunho e verifique o SHA remoto e o CI. Não faça merge do PR na main nem publique release. Retorne os links, a recomendação de uso e se houve ganho com a mesma qualidade.
