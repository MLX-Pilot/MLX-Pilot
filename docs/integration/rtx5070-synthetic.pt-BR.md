# Benchmark independente de prefill CUDA do Strata

[English](rtx5070-synthetic.md) · [Histórico](rtx5070-prefill.pt-BR.md) · [Executor](../../scripts/muse-rtx5070/qwen/prefill_synthetic.py)

[A campanha de 31 de dezembro](rtx5070-synthetic-20261231.pt-BR.md) concluiu 72 pedidos longos sintéticos e passou nos 18 controles. Os 72 pedidos longos de [04b0ad8](https://github.com/MLX-Pilot/MLX-Pilot/blob/04b0ad8c8508ba996a6ae66baeee15a0da262eb0/docs/integration/rtx5070-prefill.md) usaram entradas diferentes. Preserve essas medições históricas. O plano em CPU e o motor simulado não estimam desempenho. Separe as séries do daemon HTTP, do GEN arquivado e do GEN sintético.

## Validar com o Codex no Windows

Na raiz da v0.2.1 com os patches aplicados, use PowerShell 7, Python de 64 bits 3.11+ e Node 22 para os testes JS existentes. O Python usa apenas a biblioteca padrão. Se o Windows apontar para o atalho da Store, substitua a primeira atribuição de `$py` pelo caminho completo do `python.exe` incluído no Strata Control. O primeiro bloco dispensa modelo, rede, CUDA e scripts privados.

```powershell
$py = (Get-Command python -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
$q = 'scripts/muse-rtx5070/qwen'
$script = "$q/prefill_synthetic.py"
& $py -X utf8 -B -m unittest discover -s $q
if ($LASTEXITCODE) { throw 'Python tests failed' }
node --test scripts/strata*.test.mjs scripts/inference*.test.mjs
if ($LASTEXITCODE) { throw 'Node tests failed' }
& $py -X utf8 -B $script --plan
if ($LASTEXITCODE) { throw 'Invalid workload' }
```

Para a rodada física, feche compilações e servidores de inferência. Use o motor oficial [Strata v0.2.37](https://github.com/Niko1221/Strata/releases/tag/v0.2.37) q4_lite 0.1.89 CUDA 13 para Windows x64 com suas DLLs, uma RTX 5070 e `nvidia-smi`. Prepare no Strata o Qwen4 35B A3B GSQ-RCO Q3_K com PLE Q8_0 e MTP no bloco 40. Defina as variáveis de ambiente na mesma sessão.

- `STRATA_CUDA_EXE` aponta para o `strata.exe` confiável.
- `STRATA_BENCH_WEIGHTS` aponta para uma pasta separada. Copie os 15 arquivos do [manifesto SHA-256](../../scripts/muse-rtx5070/qwen/prefill_assets.json) nos caminhos exatos em `models/` e `strata/`. Só o executável fica fora dela. Use arquivos comuns, sem links ou dados ativos do aplicativo. Se os hashes divergirem, pare e confira a versão da preparação. O programa gera o ranking uniforme STRP em cada pasta de saída privada.

```powershell
$engine = (Resolve-Path -LiteralPath $env:STRATA_CUDA_EXE -ErrorAction Stop).Path
$weights = (Resolve-Path -LiteralPath $env:STRATA_BENCH_WEIGHTS -ErrorAction Stop).Path
& $py -X utf8 -B $script --check --engine $engine --weights $weights
if ($LASTEXITCODE) { throw 'Asset verification failed' }
& $py -X utf8 -B $script --probe
if ($LASTEXITCODE) { throw 'Admission refused' }
$out = Join-Path $HOME "strata-synthetic-$(Get-Date -Format yyyyMMdd-HHmmss)"
& $py -X utf8 -B $script --engine $engine --weights $weights --output $out
if ($LASTEXITCODE) { throw "Invalid or diagnostic run. Inspect $out" }
$r = Get-Content -Raw -LiteralPath "$out/summary.json" | ConvertFrom-Json
if ($r.evidence -ne 'measured-direct-cuda' -or !$r.quality_passed -or
    @($r.runs.PSObject.Properties).Count -ne 6) { throw 'Invalid evidence' }
foreach ($p in 'short','reference','adaptive') {
    if ($r.groups.$p.n -ne 24) { throw "Incomplete group $p" }
}
$r.groups | ConvertTo-Json -Depth 5
```

A auditoria calcula todos os hashes. A sondagem lê sensores e verifica concorrência. Somente `--output` inicia a inferência. Guarde a pasta nova fora do Git ou em um diretório ignorado por todos os repositórios que o contêm. Os logs podem conter caminhos locais. O programa não baixa arquivos, não executa código gerado e não altera nem aplica perfis.

### Completar uma cópia local

Verifique primeiro a pasta de dados instalada. Ela pode conter todos os arquivos do manifesto. Para completar uma **cópia isolada existente** na máquina, aponte `MLX_PILOT_DATA_DIR` para a instalação e `STRATA_BENCH_WEIGHTS` para a cópia privada. Aguarde o fim de qualquer preparação. Só os quatro arquivos grandes ocupam 40.210.137.088 bytes. Este bloco preserva arquivos existentes. Se houver interrupção, examine a cópia parcial antes de tentar de novo e repita a verificação completa.

```powershell
$source = (Resolve-Path -LiteralPath $env:MLX_PILOT_DATA_DIR -ErrorAction Stop).Path
$dest = (Resolve-Path -LiteralPath $env:STRATA_BENCH_WEIGHTS -ErrorAction Stop).Path
if ($source -eq $dest) { throw 'Use a separate copy' }
$pins = Get-Content -Raw -LiteralPath "$q/prefill_assets.json" | ConvertFrom-Json
foreach ($name in $pins.PSObject.Properties.Name) {
    if ($name -eq 'strata.exe') { continue }
    $file = Join-Path $dest $name
    if (Test-Path -LiteralPath $file) { continue }
    $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file))
    [IO.File]::Copy((Join-Path $source $name), $file, $false)
}
& $py -X utf8 -B $script --check --engine $env:STRATA_CUDA_EXE --weights $dest
if ($LASTEXITCODE) { throw 'Isolated copy is incomplete or incompatible' }
```

## Protocolo v3

A sondagem de compra inicialmente obteve `**Box 202**`. A versão 2 pediu três dígitos e ainda recebeu `**202**` em algumas partidas. A versão 3 acrescenta `Use plain text. Do not use Markdown or bold.` aos três controles de qualidade. As respostas esperadas, a correção exata e todas as entradas de aquecimento e medição continuam iguais. O SHA-256 das listas de aquecimento e medição em conjunto é `2a599d1081b0c250c2d3839a35eae3a379cb92404b56bf8958e97c1f13ffaca2`. O motor pode emitir `RESUME 0` e `REUSED 0`. Qualquer reutilização invalida a execução.

SHA-256 do plano `f9f030b64e6250d9f7d9b47dafd2b53c2b4a0616137ff9ade3c07c8561dc661c`. O gerador monta IDs do Qwen4 com fragmentos fixos em inglês, dígitos ASCII, quebras de linha e delimitadores de chat com raciocínio encerrado. Uma sequência determinística varia os registros. O contexto de 4.096 tokens inclui a resposta. O perfil C usa prefill 4.096, KV INT8, W8A8, MTP 4 a 0,65, PCIe 0,55, fetch 2, amostragem gulosa, seed 42, cache de conversa desligado e slots automáticos.

São seis processos novos em ordem **short → reference → adaptive → adaptive → reference → short**. Cada política tem duas partidas em posições simétricas. O sistema operacional pode manter caches.

| Política | Preparação antes dos blocos comuns |
| --- | --- |
| short | Um pedido de 41 tokens e 48 tokens gerados. |
| reference | Pedido inicial, três ciclos de curto, prosa e registros e três curtos finais. Total de 13. |
| adaptive | Verifique após 7 e 10. Tanto na prosa como nos registros, a maior das duas últimas taxas precisa ser no máximo 1,05 vez a menor. Caso contrário, complete 13 e registre `cap`. |

Cada um dos dois blocos contém três curtos, três textos de 2.774, 2.774 e 2.868 tokens e três registros de 3.760. O segundo bloco alterna a ordem. Cada resposta precisa atingir 128 tokens. Compare todos os 12 longos por processo, 24 por política, 72 no total. Mantenha os lentos. Exclua da comparação o aquecimento, os curtos e os três controles finais de **cada** processo. O total de pedidos varia conforme a parada adaptativa.

Os controles exigem término normal e o número exato, aceitando espaços ou quebras de linha nas bordas. A compra precisa escolher 202, pois 303 tem apenas 11 das 12 peças. A soma deve devolver 85 e a consulta do código azul, 852. Um erro torna toda a comparação diagnóstica e o comando retorna código diferente de zero. Os controles não demonstram qualidade geral.

## Admissão e auditoria

Cada partida exige pelo menos 21.600 MiB de RAM, 27.000 MiB de compromisso e 10.500 MiB de VRAM disponíveis, temperatura abaixo de 75 °C e ausência de compilação ou motor concorrente detectado. A supervisão aguarda 0,5 s entre leituras durante carga e geração. Encerra apenas o processo iniciado se a RAM ou o compromisso cair abaixo de 3.072 MiB, a temperatura alcançar 85 °C, faltar telemetria, mudar GPU ou driver ou expirar o prazo (180 s até READY e 90 s por pedido). Esses limites não garantem a segurança do equipamento. Supervisione a sessão.

- `plan.json` registra IDs, SHA-256, opções, variáveis e arquivos. Por processo, examine `results.jsonl`, `engine.log` e `telemetry.jsonl`. Compare slots, empréstimos, contadores PCIe, temperatura, potência e folga de memória. O número de slots depende da VRAM livre.
- `summary.json` só aparece após seis sessões completas. Confira `quality_passed`, motivo de parada, carga, custo do aquecimento, primeiro longo do processo e primeiro longo medido, medianas dos blocos e mínimos das políticas. A parada no teto não comprova estabilidade. Duas partidas não estimam a frequência de eventos raros.
- Prefill nativo em tok/s equivale a `1000 × (entrada − reutilizados) / pp_ms`. Decode usa `1000 × gerados / tg_ms`. TTFT do cliente termina na primeira linha T, ignorando progresso PP. O total termina em DONE. Calcule medianas antes de arredondar e variação em `100 × (mediana / mediana_referência − 1)`. O aquecimento é a média dos totais por processo.
- Rejeite registros incompletos, ausência de MTP ou kernels fundidos, residência parcial (exigem-se 11,77 GiB), leituras de especialistas em arquivo, reuso de prefixo ou divergência de contadores. Uma falha pode deixar diagnósticos. Nunca combine pastas incompletas nem use valores simulados como medições.
