# Seleção local de drafting para Qwen4

[English](strata-drafting.md) · [Benchmark independente](integration/rtx5070-synthetic.pt-BR.md)

Antes de mover um modelo, consulte a [migração dos perfis de texto e a validação no Windows e no Mac M4](integration/strata-profile-move.pt-BR.md).

O desktop agora inclui **Motores de inferência → Comparar drafting · 8K** para o Q3_K preparado. A medição, comparação e preferência são executadas em Rust. Veja [oMLX e comparação nativa](omlx-e-drafting-nativo.pt-BR.md) para o procedimento e os limites. Os comandos Node abaixo são utilitários de desenvolvimento do checkout e não acompanham o portátil.

Para medir blocos de leitura e reserva de VRAM com MTP já habilitado, veja a [calibração de perfis do Qwen4](strata-calibracao-qwen4.pt-BR.md).

Na [medição de 8K com a RTX 5070](strata-performance-rtx5070.pt-BR.md#mtp-em-8k), o Qwen4 35B A3B Compact caiu de 102,9 para 60,3 tokens/s com MTP na saída de 512 tokens. Com 2.048 tokens, caiu de 102,4 para 66,5. Esses números alimentam um teste de regressão. Cada instalação começa sem vencedor pré-definido.

## Como o daemon escolhe

1. Em `POST /runtime/strata/start`, defina `drafting` como `off`, `mtp` ou `dflash2` para uma sessão manual do Qwen4 35B A3B. Um experimento usa seu próprio diretório de perfil. Pare o servidor antes de trocar de modo, modelo ou contexto.
2. Em uma partida automática, o daemon respeita controles manuais do perfil gerenciado, como `mtp: false`, o modo MTP forçado e `user_args`. O [setup do Control](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/setup.py) escreve `drafting: off` até em perfis MTP automáticos. Para desligar explicitamente, use a API ou a preferência abaixo.
3. Sem esses controles, o daemon consulta primeiro `drafting-overrides.json`, depois a preferência aplicada no desktop (`desktop_benchmark`) e por último `drafting-benchmarks.json`. Os dois arquivos ficam na pasta `strata` ao lado de `settings.json` e usam o formato `{"schema":1,"entries":{"<fingerprint>":"off"}}`. Substitua a chave pelo hash de 64 caracteres retornado em `drafting_decision.fingerprint`. No arquivo de preferências, `auto` delega ao Control mesmo com uma medição gravada. Um arquivo de preferências inválido gera erro. O daemon ignora um cache de benchmarks inválido.
4. Sem correspondência exata, o Control conserva a decisão automática. Omitir `drafting` reutiliza a sessão em curso. Uma nova partida com `drafting: auto` consulta a política. Outras famílias continuam com o comportamento original.

**Intel Arc (SYCL).** O Control 0.1.89 escolhe o modo automático conforme a variante e a memória da GPU. Para testar DFlash2 com as [quatro K-quants GSQ-RCO](https://github.com/Niko1221/Strata/releases/tag/v0.2.37), instale o pacote local descrito abaixo e envie `"drafting": "dflash2"` no início da sessão. Use uma GPU, uma requisição por vez e mantenha Loop desligado. O Control verifica se o engine aceita o pacote e se há VRAM suficiente. Se o engine iniciar em outro modo, o daemon interrompe a sessão e informa o erro. O detector do MLX Pilot ainda não identifica o driver do Arc, por isso o daemon não usa o cache de medições nem as preferências por fingerprint nessa plataforma.

O fingerprint considera plataforma, CPU, RAM total, GPUs, driver CUDA ou build do macOS, versão e feed fixados, referência do engine, modelo, variante, arquivos GGUF e Strata vizinhos, pacotes DFlash2 reconhecidos, contexto solicitado, KV, PLE, Loop, paralelismo e a opção `STRATA_PCIE_FAST_LINK=1` quando ativa. O [Metal do Qwen4](https://github.com/Niko1221/Strata/blob/99c01cf004ee0a05b36e8a26722b5b5bb1c3888c/terminal/strata_control/qwen4_family.py) usa KV int8 mesmo sem `--kv`. A identidade dos arquivos usa caminho, tamanho e data de modificação. Recalibre após substituir componentes no mesmo caminho, alterar arquivos externos ou mudar a carga habitual da máquina. Se faltar a identidade da GPU, driver ou KV, o daemon dispensa o cache.

A identidade atual inclui os arquivos preparados do Q3_K e reconhece as tabelas n-gram Q8 e BF16. Apenas as preferências manuais em `drafting-overrides.json` aceitam a chave anterior. A chave atual tem prioridade quando ambas existem. Medições gravadas com uma chave antiga precisam ser refeitas.

## Validação local

Execute na raiz do checkout com Rust e Node.js 22. O teste de hardware usa um arquivo fictício em pasta temporária e requer CUDA com `nvidia-smi` ou Metal.

```powershell
cargo fmt --all --check
cargo clippy --locked -p mlx-ollama-daemon --all-targets -- -D warnings
cargo test --locked -p mlx-ollama-daemon
cargo test --locked -p mlx-ollama-daemon local_hardware_fingerprint -- --ignored
cargo build --locked -p mlx-ollama-daemon
node --check scripts/strata-hardware-smoke.mjs
node --test scripts/strata-drafting-score.test.mjs scripts/tests/strata-daemon.test.mjs
git diff --check
```

## Medir na RTX 5070

Inicie o daemon compilado com o catálogo local configurado, por exemplo com `cargo run --locked -p mlx-ollama-daemon`. Use a porta real. A configuração padrão do daemon é 11435. Pare qualquer sessão Strata ativa antes da calibração.

Prepare o modelo, PLE, tokenizer e o sidecar MTP correspondente no catálogo. Para incluir DFlash2, use o pacote Qwen4 oficial do [Control 0.1.89](https://github.com/Niko1221/Strata/blob/v0.2.37/terminal/strata_control/drafting.py). O teste procura os nomes oficiais `qwen4-35b-a3b-dflash2.q4_0.pack` e `qwen4-35b-a3b-dflash2.q4_0-selq4.pack` na subpasta `dflash2` do diretório de dados resolvido pelo Control. Por exemplo, para `--model <dados>/models/...` ele usa `<dados>/dflash2`. Sem uma raiz inferida dos argumentos, procura em `strata/data/dflash2`. A calibração automática de DFlash2 exige uma única GPU CUDA com capacidade de computação 7.5 ou superior e o tamanho esperado do pacote. O Control valida compatibilidade e decide quais arquivos carregar. A execução DFlash2 mantém a camada de drafting habilitada porque [desligar MTP também bloqueia DFlash2](https://github.com/Niko1221/Strata/blob/v0.2.37/terminal/serve/qwen4_kind.py).

Escolha dois prompts fixos que produzam pelo menos 512 e 2.048 tokens. Para aproximar o relatório, mire em 7.501 e 5.965 tokens de entrada em 8K, respectivamente, contando o template. Feche cargas concorrentes e mantenha o ranking de especialistas comparável. Use um diretório de saída novo e o ID relativo do catálogo.

```powershell
$base = 'http://127.0.0.1:11435'
$model = 'qwen4-35b-a3b/Qwen4-35B-A3B-Compact.strata'
$out = 'bench-5070-8192'
node scripts/strata-drafting-bench.mjs --daemon $base --model $model --context 8192 --repeats 5 --prompt-512 prompt512.txt --prompt-2048 prompt2048.txt --output $out
Get-Content "$out/score.json"
```

O comando executa o mesmo [hardware smoke](../scripts/strata-hardware-smoke.mjs) com temperatura zero, um aquecimento e pelo menos três medições por combinação. O status registra o modo pedido, a origem, o modo efetivo e a geração do processo. A consulta `GET /runtime/strata?verify_drafting=true` repete a leitura autenticada de [engine.drafting e engine.gen](https://github.com/Niko1221/Strata/blob/v0.2.37/terminal/serve/server.py) ao final. Uma falha, reinício, fallback, saída curta, mudança de contexto, divergência de hash ou ausência de contadores necessários invalida a comparação. Se faltar GPU ou pacote para DFlash2, ficam apenas off e MTP. Se o teste de DFlash2 começar e falhar, a rodada inteira fica sem publicação.

O teste calcula a média geométrica das razões entre medianas nos cenários de 512 e 2.048 tokens. É preciso reduzir o tempo total em pelo menos 2% ou acelerar a geração em pelo menos 2% com aumento de até 3% no tempo total. Em cada cenário, a geração pode cair no máximo 3% e as medianas de tempo até o primeiro token e tempo total podem subir no máximo 10%. Entre os elegíveis vence quem mais reduz o tempo total, com desempate pela geração. Se nenhum passar, vence off. O aquecimento é validado e excluído das medianas. A taxa de aceitação fica nos dados brutos.

## Ativar após revisão

A medição padrão grava relatórios e `score.json` apenas na pasta de saída. Para ativar a escolha, o comando abaixo reavalia os relatórios brutos e atualiza uma entrada do cache por substituição atômica. Use apenas relatórios locais de confiança. Se definiu `APP_SETTINGS_PATH`, aponte a pasta para o diretório do daemon em uso.

```powershell
$root = "$HOME/.config/mlx-ollama-pilot/strata"
if ($env:APP_SETTINGS_PATH) { $root = Join-Path (Split-Path $env:APP_SETTINGS_PATH) 'strata' }
node scripts/strata-drafting-bench.mjs --from $out --cache "$root/drafting-benchmarks.json"
$body = @{model_id=$model; context_size=8192} | ConvertTo-Json
(Invoke-RestMethod -Method Post -Uri "$base/runtime/strata/start" -ContentType 'application/json' -Body $body).drafting_decision
```

A origem esperada é `benchmark` se o perfil continuar igual e não houver preferência manual. Para desfazer, remova apenas a entrada correspondente e reinicie o modelo. Repita as medições em uma nova pasta para cada contexto. A calibração é opcional e não roda durante o chat.
