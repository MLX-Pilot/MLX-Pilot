# Proteção de memória do Qwen4 no Mac mini M4

[English](omlx-adaptive-memory.md)

O modo `mxq-auto` é opcional. O Engine Builder calcula o orçamento e o laboratório aplica a decisão antes de iniciar o oMLX. Para avaliar o Mac sem carregar pesos, compile o runner e execute `memory_replay.py --live 3`. Se o resultado for `defer`, espere a pressão baixar. Não tente iniciar o modelo em sequência.

## Alcance e ponto de partida

No Apple Silicon, abra o Engine Builder e expanda o plano experimental do oMLX. A ação local `omlx_plan` usa o inventário de referência de 20/12 e duas amostras atuais. Ela mostra o orçamento em GiB, pico estimado, pesos residentes, slots por camada, bloco, KV, contexto e motivo da decisão. Em caso de adiamento, a linha de referência descreve as preferências iniciais. Não é uma autorização para carregar.

Quando a estimativa cabe, a interface exibe um comando para o laboratório privado. Defina `MAC` como o caminho absoluto para `scripts/muse-rtx5070/mac` nesta árvore e execute a partir do laboratório já preparado. A opção `--omlx-plan` transfere apenas as seis preferências. O worker confere a quantização, lê os cabeçalhos dos pesos locais e mede a memória de novo. A interface não gerencia o ciclo de vida de um servidor oMLX, e a prévia não inicia processos de inferência nem muda os padrões.

O trabalho da [PR 84](https://github.com/MLX-Pilot/MLX-Pilot/pull/84) está incorporado pela cadeia `2268ce9 → 50465ab → e1e1723`. Veja a [integração para Windows](integration/m4-engine-memory-handoff.pt-BR.md) e o [protocolo pareado](integration/m4-paired-benchmarks.pt-BR.md).

O daemon em `crates/daemon/src/omlx.rs` é cliente de um servidor externo. A decisão precisa acontecer no processo que cria o perfil e materializa os pesos. O caminho coberto é `mac/replay.py → apple-qwen/serve.py → watch-mac --plan → mlx_engine_builder::omlx_memory::plan`. Só se aplica ao Qwen4-35B-A3B de texto com 3 ou 4 bits, PLE mapeada, um modelo e uma requisição por vez. Não modifica servidores externos, perfis permanentes, limites do sistema, CUDA, MTP, DFlash ou o carregador nativo MLX-LM.

## O que ocorreu em 20/12/2026

Na [campanha HC3](benchmarks/muse-qwen-m4/2026-12-20-hc3-high/README.md), uma partida convencional com esforço alto e duas em blocos com raciocínio desligado chegaram à pressão crítica antes da primeira resposta. O monitor encerrou o processo com SIGTERM e saiu com 42. As nove séries completas usaram 62 blocos de até 256 MiB como alvo e produziram 477 registros, incluindo aquecimentos.

As 12 partiram com pressão 1. Os casos críticos passaram para 4 cerca de 11–12 s após o início. No intervalo anterior houve pouco aviso e o contador de páginas enviadas ao swap não cresceu. As séries boas também passaram por 2. A amostragem a cada segundo não demonstra qual alocação causou uma falha. O limite fixo de 18 GiB do oMLX 0.8.7 usa limiares de 90% e 97% e dispensa o ajuste dinâmico pelo estado da VM nesse caminho. O vigia reage à pressão global. Nenhum dos dois, isoladamente, garante margem durante a materialização.

## Como a decisão funciona

1. O inventário lê configuração, índice e cabeçalhos de todos os shards. Verifica cobertura, offsets, comprimento e geometria. Separa PLE, demais tensores e especialistas. Use também `files.py` para verificar a identidade dos pesos. A PLE fica no SSD via `mmap`, mas páginas acessadas ainda consomem RAM.
2. `watch-mac --plan` lê duas amostras locais separadas por pelo menos 250 ms. Usa páginas livres e inativas, compressor, saídas de swap, pressão e AGX. `--simulate` é um caminho separado sem sinalização de processos. Pressão diferente de 1, aumento de swap de pelo menos 64 MiB ou de compressor de pelo menos 256 MiB adiam a partida. Amostras inválidas interrompem o planejamento.
3. O orçamento é o menor entre 97% de 18 GiB, 75% da RAM física, o [conjunto de trabalho recomendado pelo Metal](https://developer.apple.com/documentation/metal/mtldevice/recommendedmaxworkingsetsize) limitado por um `iogpu.wired_limit_mb` positivo menor e descontado o máximo de uso AGX, e o mínimo de livres mais inativas menos 1 GiB. Sem a leitura AGX, desconta 1 GiB nesse limite. São tetos sobre a mesma RAM unificada. Somar RSS e AGX contaria páginas compartilhadas duas vezes.
4. O pico estimado soma pesos fora da PLE e dos especialistas, fração residente dos especialistas, KV, reserva e o maior entre o bloco e o maior tensor indivisível. O [inventário de 3 bits](benchmarks/muse-qwen-m4/2026-12-20-qwen4/residencia.json) dá 14,31 GiB sem PLE com todos os especialistas. Em 4 bits dá 18,39 GiB com todos ou 14,17 GiB com 192. Os maiores tensores fora da PLE medem 190.709.760 e 254.279.680 bytes, respectivamente. Um tensor maior que o alvo ocupa um bloco sozinho.
5. Reserva inicial de 1.408 MiB para prefill, estado linear, alocador e páginas PLE, mais 128 MiB com offload. A partir de 8 MiB de saídas de swap ou 64 MiB de crescimento do compressor, soma 512 MiB e limita o bloco automático a 128 MiB. A partir de 32 ou 128 MiB, respectivamente, usa 64 MiB. As reservas e faixas são heurísticas para validar neste M4. Páginas inativas podem demorar a ser recuperadas.
6. Prefere mais especialistas por camada. Tenta 256, 232, 204, 192 e 160 em 3 bits, ou 256, 192 e 160 em 4 bits. Para cada nível, tenta blocos de 256, 128 e 64 MiB antes de sacrificar residência. O carregador verifica as 40 tabelas de slots fora de `model.parameters()`. Menos slots podem aumentar leituras do SSD e reduzir bastante a velocidade.
7. O KV QSA usa 10 camadas completas, duas cabeças K/V de dimensão 256, índice de 128 valores BF16 e três coordenadas de 64 bits por camada. São 23.280 bytes por token em BF16, cerca de 90,94 MiB em 4.096 tokens. Arredonda a janela para blocos de 256. Em affine8/4, nove camadas usam grupos de 64 com escala e viés, a última permanece BF16. Índice e posições são preservados. A estimativa por token cai para 14.640 ou 10.032 bytes. O [histórico de KV](benchmarks/muse-qwen-m4/2026-12-20-qwen4/README.md) mostra perda de velocidade em 4K. O modo automático mantém BF16 em 4K. Só considera affine8 para janelas maiores com `--allow-kv8` quando preserva mais especialistas ou viabiliza a escolha fixa. Nunca escolhe affine4 sozinho.

O modo manual mantém `--resident` arredondado para slots inteiros, `--profile experts` com padrão 0,75, `--profile kv4` ou `kv8`, `--context` entre 4.096 e 32.768 e `--chunk-mib` de 64, 128 ou 256. `--chunked-load` fixa 256. Um pedido incompatível falha ou é adiado. A política não corta contexto, muda esforço de raciocínio, troca modelo ou reduz o limite de resposta.

O orçamento de KV cobre a sequência completa. No oMLX 0.8.7, `validate_context_window` verifica apenas a entrada. O worker adaptativo valida `tokens após o template + max_tokens ≤ min(janela planejada, janela efetiva do oMLX)`. O raciocínio já consome parte de `max_tokens`. A verificação antecipada do chat ocorre antes dos cabeçalhos de streaming. O agendador confere os IDs definitivos antes de enfileirar qualquer geração, inclusive em chamadas diretas. Um excesso rejeita o pedido sem truncá-lo. Cada verificação aprovada pelo agendador registra em `Q4_CONTEXT` apenas as contagens e a janela. Os 477 pedidos da campanha reservaram no máximo 4.067 tokens no total.

Como `/health` pode responder antes da primeira carga, o carregador revalida o inventário e a admissão com novas amostras antes do primeiro bloco, inclusive quando começa pelos especialistas. Mantém a configuração aprovada e aplica o menor teto entre as duas admissões. Se o novo pico estimado não couber, a carga para. Para blocos automáticos, aceita reduções e nunca aumenta o valor original. O tamanho fixado manualmente permanece fixo. O agendador rejeita divergências entre o KV admitido e a configuração realmente ativada, inclusive retorno silencioso ao KV nativo. O worker confere a versão do oMLX e os nove hashes dos módulos usados na [revisão do laboratório](https://github.com/jundot/omlx/tree/70b48f6a02321430db2276d0fd7d0454724db2a0). `Q4_STAGED` só confirma a carga após a execução das rotinas originais e registra o teto efetivo, o bloco revalidado, o maior grupo observado e o pico MLX. Ao cancelar a aquisição, o worker sinaliza até a carga protegida pelo EnginePool e aguarda a limpeza original. Uma submissão já em curso pode terminar. Nenhum novo bloco é enviado após a detecção do cancelamento.

Entre blocos, o carregador verifica cancelamento, pico MLX e pressão. No nível 2 reduz o bloco automático pela metade, espera 250 ms antes da próxima leitura e recupera o tamanho após três leituras normais. Na terceira advertência seguida suspende novas submissões por até mais dois segundos. Pressão persistente, crítica, desconhecida ou pico excessivo interrompem o carregamento. Não há sondagem adicional por token. O monitor Rust independente e o limite de 18 GiB permanecem ativos.

## Simulação reproduzível sem pesos

Execute na raiz do checkout com Rust estável, Python 3.12 ou mais recente e `MLX_ENGINE_KIT` desativado. O runner usa seu próprio `target/debug`.

```sh
unset MLX_ENGINE_KIT CARGO_TARGET_DIR
REPO="$PWD"
MAC="$REPO/scripts/muse-rtx5070/mac"
RUNNER="$MAC/../runner"
Q53="$MAC/q53"
APPLE="$MAC/apple-qwen"
HC3="$REPO/docs/benchmarks/muse-qwen-m4/2026-12-20-hc3-high"
cargo build --locked --manifest-path "$RUNNER/Cargo.toml" --bins
cargo test --locked -p mlx-engine-builder
cargo test --locked --manifest-path "$RUNNER/Cargo.toml"
cargo clippy --locked -p mlx-engine-builder --all-targets -- -D warnings
cargo clippy --locked --manifest-path "$RUNNER/Cargo.toml" --bin watch-mac -- -D warnings
python3 -B -m unittest discover -s "$APPLE" -p 'test_*.py'
python3 -B "$Q53/test_q53.py"
python3 -B "$Q53/test_high.py"
python3 -B "$Q53/test_paired.py"
python3 -B "$Q53/memory_replay.py"
"$RUNNER/target/debug/compare-muse" --validate-replay "$HC3/resultados.jsonl"
python3 -B docs/benchmarks/muse-qwen-m4/2026-12-24-strata-cache/verify.py
```

`memory_samples.json` contém só contadores e tempos relativos de três amostras por partida. Para conferir a extração com o arquivo privado original, use `python3 -B "$Q53/memory_samples.py" "$HISTORICO/q-runs" | cmp "$Q53/memory_samples.json" -`. A identidade de cada tentativa é conferida com [execucoes.json](benchmarks/muse-qwen-m4/2026-12-20-hc3-high/execucoes.json).

| Resultado observado | Decisão simulada com as duas primeiras amostras | Casos |
|---|---|---:|
| Completa | 256 especialistas, blocos de 256 MiB | 8 |
| Completa | 256 especialistas, blocos de 128 MiB | 1 |
| Crítica em blocos | 232 especialistas, blocos de 256 MiB | 2 |
| Crítica convencional | Adiar por margem insuficiente | 1 |

A simulação usa o mesmo inventário 3-bit, janela 4K e KV BF16, sem fornecer rótulo ou resultado ao planejador. O intervalo histórico é de aproximadamente 1 s após iniciar o servidor. A admissão real precede a importação do oMLX e usa um intervalo menor. Incluindo a terceira leitura, perto de 5 s, as decisões de residência se repetem. Subtraindo 256 MiB das páginas inativas, uma das nove séries completas também passa a 232. Este é o conjunto usado para ajustar a política. Não há taxa de falhas prevista nem evidência de ganho de velocidade em execuções novas.

## Validação física no Mac mini M4 de 24 GiB

No mesmo shell, confira o host e simule os tamanhos históricos usando a memória disponível agora. Esses dois comandos de planejamento não precisam de oMLX.

```sh
sysctl -n hw.memsize kern.memorystatus_vm_pressure_level iogpu.wired_limit_mb
vm_stat
python3 -B "$Q53/memory_replay.py" --live 3
python3 -B "$Q53/memory_replay.py" --live 4
```

Para testar o caminho físico com pouca RAM, use o ambiente oMLX do laboratório mesmo sem os pesos do Qwen4. O primeiro comando envia 96 MiB de tensores sintéticos ao Metal em dois blocos, com o vigia e os carregadores do oMLX. Exercita 256, 232 e 192 slots por camada. Os descritores dos especialistas são simulados. O segundo comando verifica os kernels HC3 com entradas pequenas.

```sh
"${LAB:?Defina LAB para o diretório privado com oenv}/oenv/bin/python" -B "$APPLE/check_memory.py"
"$LAB/oenv/bin/python" -B "$APPLE/check_hc3.py"
```

Em 26/12/2026, no M4 de 24 GiB, os três processos mantiveram os valores verificados, com maior bloco de 64 MiB e saída 0 do vigia. As 128 verificações de códigos e 32 combinações do HC3 passaram. Esses testes medem o caminho de carga e a correção numérica em pequena escala. A taxa de interrupções, a latência e a velocidade do Qwen4 completo precisam de novas partidas com os pesos.

A saída 75 significa adiamento. Prossiga apenas quando houver margem para o perfil desejado. Use um laboratório privado fora do Git, sem outros servidores em paralelo. Para um ambiente novo, siga apenas a seção oMLX da [instalação](benchmarks/muse-qwen-m4/2026-12-19-replay/reproducao.md) e o [manifesto Qwen4](benchmarks/muse-qwen-m4/2026-12-20-qwen4/manifest.json). O alvo é oMLX 0.8.7 em `70b48f6a02321430db2276d0fd7d0454724db2a0`, MLX e MLX-Metal 0.32.5, MLX-VLM 0.8.1 e MLX-LM em `0d4d3d04f`. Os hashes dos módulos de carga são verificados antes dos hooks. Para obter pesos ausentes, o comando separado `python3 -B "$Q53/files.py" --download mlx3` baixa o checkpoint completo. Use `mlx4` somente para o teste de 4 bits.

```sh
cd "${LAB:?Defina LAB para o diretório privado com oenv e qmlx}"
umask 077
python3 -B "$Q53/files.py" mlx3
oenv/bin/python -B "$APPLE/serve.py" --weights qmlx --profile hc3-high --plan-only
oenv/bin/python -B "$APPLE/serve.py" --weights qmlx --profile hc3-high --plan-only --resident 1 --chunk-mib 128
oenv/bin/python -B "$APPLE/serve.py" --weights qmlx --profile base --plan-only --context 16384 --allow-kv8
```

Execute uma série por vez com sufixo inédito. O primeiro comando aciona o vigia e faz o aquecimento imediatamente. A comparação usa as mesmas entradas, esforço e limites do controle histórico e não grava nos relatórios antigos.

```sh
caffeinate -i python3 -B "$MAC/replay.py" mxq-auto-hc3-high:q53-room:m4a
python3 -B "$Q53/memory_compare.py" mxq-chunks-hc3-high-q53-room-a q-runs/mxq-auto-hc3-high-q53-room-m4a
```

Após conferir o resultado e a pressão, valide o caso `off` e, separadamente, o perfil de qualidade de 4 bits.

```sh
caffeinate -i python3 -B "$MAC/replay.py" mxq-auto-hc3:q53-room:m4b
python3 -B "$Q53/memory_compare.py" mxq-chunks-hc3-q53-room-a q-runs/mxq-auto-hc3-q53-room-m4b
```

```sh
python3 -B "$Q53/files.py" mlx4
oenv/bin/python -B "$APPLE/serve.py" --weights qmlx4 --profile experts --resident 0.75 --plan-only
caffeinate -i python3 -B "$MAC/replay.py" mxq-auto-bit4-experts:q53:m4c
oenv/bin/python -B "$APPLE/evidence.py" q-runs/mxq-auto-bit4-experts-q53-m4c
```

A última série fixa 192 slots. Para permitir a escolha automática em 4 bits, use `mxq-auto-bit4:q53:m4d` em outra tentativa. Para conferir o caminho manual de 256 MiB com HC3, use `mxq-auto-chunks-hc3-high:q53-room:m4e`.

### Critérios para decidir se vale ativar

- Inspecione `meta.json`, `mem.jsonl` e as linhas `Q4_MEMORY` e `Q4_STAGED` de `server.log`. Separe adiamentos (`deferred`), erros de carga e interrupções críticas (`critical`, vigia 42). O orquestrador retorna 1 em qualquer tentativa incompleta. Preserve essas tentativas no denominador. Não force pressão para testar o corte.
- Exija 53 registros, vigia ativo até o fim, ausência de nível 4, PLE `mmap`, slots e KV conforme o plano. Verifique pico MLX, variação de swapouts, volume de leitura, aquecimento e tempo até a primeira resposta. Não compartilhe logs brutos.
- Repita em dias e cargas de desktop diferentes com sufixos novos. Para HC3, `memory_compare.py` compara as medianas de cinco entradas curtas e cinco longas. Sinaliza decode abaixo de 97% ou TTFT e tempo total acima de 110% da referência, seguindo os limiares de regressão de `bench.rs`. Também sinaliza respostas diferentes, perda de acertos e truncamentos adicionais. Uma mudança de hash exige revisão de conteúdo. Compare ordens alternadas e o mesmo nível de residência antes de atribuir a diferença ao controle.
- Mantenha o modo opcional até confirmar estabilidade e desempenho. Para voltar ao comportamento anterior, remova `auto` ou `--adaptive-memory`. O perfil temporário é descartado ao encerrar a tentativa.
