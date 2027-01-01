# Mudança de pasta de um perfil Strata

[English](strata-profile-move.md) · [Benchmark independente de prefill CUDA](rtx5070-synthetic.pt-BR.md)

Antes de mover o modelo, **abra-o uma vez pelo daemon atualizado, no local original, com drafting automático**. Confirme que o perfil manual foi usado e feche a sessão. Guarde a pasta `strata/profiles`, inclusive os arquivos ocultos. Se o modelo já foi movido e só há um JSON antigo sem registro de identidade, o daemon não tenta adivinhar a origem. Volte à cópia original para registrá-lo ou configure o novo perfil manualmente.

## Da v0.2.0 para a v0.2.1

Na base [07fe6ca](https://github.com/MLX-Pilot/MLX-Pilot/commit/07fe6ca24a382b12b101e8fc1cec706a7befc456), as seis branches remotas de trabalho já são ancestrais da entrega. Isso inclui `integration/rtx5070-local-next` em [3f090fc](https://github.com/MLX-Pilot/MLX-Pilot/commit/3f090fc1a02b6dd17d844fbc66e2b86f8df4bb8c), `integration/m4-engine-memory-next` em `daaa582`, `fix/strata-metal-cache` em `50465ab`, `fix/adaptive-engine-memory` em `e1e1723`, `feat/muse-qwen-m4` em `2268ce9` e `docs/prompt-qwen4-mac-m4` em `562b554`. O teste do instalador verifica os bytes dos perfis MTP 4K e DFlash2 8K após atualização e reabertura no mesmo caminho.

O daemon e o Engine Builder mantêm o endereço original `strata/profiles/<SHA-256 do caminho canônico>-<contexto>`. No Windows a chave inclui o prefixo de caminho estendido. Mudar a pasta altera esse endereço. O [registro de portabilidade](../../crates/daemon/src/strata_runtime/portable.rs) acrescenta uma segunda verificação para uma partida de texto em `auto` do Qwen4 35B A3B GSQ-RCO K-quant com os dois arquivos verificados pelo Control.

1. Uma partida manual bem-sucedida em `auto` com contexto e drafting efetivo confirmados grava `.mlx-pilot-profile-v1.json` ao lado do JSON. O registro contém a versão e hashes. O original permanece byte a byte. Uma edição elegível exige nova partida bem-sucedida antes de mudar de pasta. Uma calibração com trava `.calibrating` não registra o perfil de teste.
2. O registro considera a variante, o contexto, o feed, a versão do Strata, a opção PCIe e o hardware. No Windows usa a identidade do Builder, que inclui a GPU CUDA única, UUID, driver, CPU e RAM. No Apple Silicon usa o chip identificado, GPU Metal, arquitetura, build do macOS, CPU e memória unificada. Uma máquina CUDA e um M4 são controles independentes.
3. O cadastro e cada mudança leem integralmente os pesos e a tabela PLE com SHA-256, em ordem e com tamanho. Para o Q3_K e o Q8_0 são cerca de 38,4 GB lidos por passagem. No retorno ao mesmo caminho, o daemon reaproveita o vínculo se caminhos, tamanhos e datas de modificação continuam iguais. Se os arquivos forem substituídos preservando também esses metadados, faça uma nova verificação em pasta limpa. O registro é local e não autentica arquivos fornecidos por terceiros.
4. Só uma pasta de destino vazia recebe a migração. Sem vínculo válido, com fontes divergentes, perfil editado sem confirmação ou identidade desconhecida, nenhuma preferência anterior é importada. Um vínculo local incompatível leva a uma preparação temporária isolada. Consulte o aviso no log. O conteúdo existente fica no disco.
5. O Control gera os caminhos locais e valida os componentes. A preferência transferida só é publicada depois de `ready`, com modo e contexto conferidos. Cada arquivo é escrito por temporário no mesmo diretório, sem substituir o JSON destino. Uma interrupção entre os dois arquivos pode deixar apenas o registro. Nesse caso, guarde essa pasta incompleta fora de `profiles` e reinicie com o destino vazio.

O conjunto aceito inclui MTP e desligamento explícito. No Windows também inclui DFlash2 com o pacote compatível local e os pares validados de `--prefill`, `--vram-reserve-mib` e `--spec`. O [controle de drafting](../strata-drafting.pt-BR.md) continua verificando o modo real. No Mac, argumentos manuais e DFlash2 ficam fora da migração para preservar a [proteção de memória Metal](../strata-metal-cache.pt-BR.md). Caminhos, executáveis, variáveis de ambiente, caches, rankings, medições, overrides por fingerprint e motores compilados não são transferidos. Visão e modos explícitos mantêm pastas próprias. Os demais modelos usam a leitura local legada.

## Validação física dos arquivos

Use uma cópia de laboratório gravável do Q3_K com `Qwen4-35B-A3B-ngram-Q8_0.gguf` ao lado. O teste cria duas pastas temporárias no mesmo volume, usa hard links somente para ler os pesos, consulta o hardware real e testa a publicação com perfis de teste. Não inicia a inferência. Execute na raiz do checkout atualizado.

**Windows x64, PowerShell 7**

```powershell
$qa = $env:MLX_ENGINE_TEST_MODELS
if (!$qa) { throw 'Defina MLX_ENGINE_TEST_MODELS para a pasta models da cópia de laboratório.' }
$env:MLX_ENGINE_TEST_MODEL = (Resolve-Path -LiteralPath (Join-Path $qa 'qwen4-35b-a3b-q3_k/Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf')).Path
cargo test --locked -p mlx-ollama-daemon --lib strata_runtime::portable
cargo test --locked -p mlx-ollama-daemon --lib physical_profile_move -- --ignored --nocapture
cargo test --locked -p mlx-ollama-daemon --lib local_hardware_fingerprint -- --ignored
python -B -m unittest discover -s scripts/release-gate -p test_windows_upgrade.py
```

**Mac M4, terminal arm64**

Para validar também a admissão de memória, a migração completa e a reabertura, siga o [roteiro do M4 de 24 GiB](strata-m4-retomada.pt-BR.md).

```sh
test "$(uname -m)" = arm64 || exit 1
export MLX_ENGINE_TEST_MODEL="$HOME/QA/models/qwen4-35b-a3b-q3_k/Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf"
cargo test --locked -p mlx-ollama-daemon --lib strata_runtime::portable
cargo test --locked -p mlx-ollama-daemon --lib physical_profile_move -- --ignored --nocapture
cargo test --locked -p mlx-ollama-daemon --lib local_hardware_fingerprint -- --ignored
```

## Confirmação com inferência

Use o daemon compilado deste checkout, em loopback, com uma cópia isolada do catálogo já preparada. Reserve o daemon para a sessão. Troque os dois IDs relativos e a porta pelos do laboratório. Use um perfil manual de texto de 4K na origem e outra pasta com o mesmo par de arquivos para o destino. A pasta de perfil do segundo caminho deve estar vazia. Execute também em 8K para o DFlash2 no Windows, se o pacote estiver instalado e já validado.

```sh
node scripts/strata-hardware-smoke.mjs --daemon http://127.0.0.1:11435 --model A/Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf --context 4096 --drafting auto --repeats 1 --max-tokens 48
node scripts/strata-hardware-smoke.mjs --daemon http://127.0.0.1:11435 --model B/Qwen4-35B-A3B-GSQ-RCO-Q3_K-00001-of-00002.gguf --context 4096 --drafting auto --repeats 1 --max-tokens 48
```

Confira `verified_drafting.source = profile`, o mesmo `effective`, o contexto e o hash inalterado do JSON original. O fingerprint de execução pode mudar. Repita o segundo comando para conferir a reabertura. No Mac, use `mtp: false` como controle sem MTP e confira `metal_expert_cache` e a pressão de memória. Um ensaio negativo com outro contexto ou variante e sem perfil próprio não deve aparecer como `source = profile`.

Para desfazer com o daemon parado, arquive a nova pasta de perfil, retorne o modelo ao caminho original e restaure a pasta de origem guardada antes da migração. As versões anteriores ignoram o arquivo oculto. Não remova a cópia original durante a validação.
