# Edição experimental do Qwen4 no MLX Pilot

[English](README.md)

[Resultados com raciocínio low](../../docs/qwen4-wsp-low-rtx5070.pt-BR.md) · [Primeira rodada com raciocínio desligado](../../docs/qwen4-wsp-rtx5070.pt-BR.md)

O laboratório testa se uma pequena edição de pesos melhora a seleção e a ordenação de dados no Qwen4-35B-A3B GSQ-RCO Q3_K do Pilot. A medição roda no Windows com a instalação preparada do Strata 0.2.32, engine CUDA 0.1.81, MTP 3, contexto 4.096, KV int8 e temperatura zero. A primeira rodada usou `off`. A segunda usa `low` tanto no original quanto nas variantes.

## Comparar os níveis do Qwen4 original

[Resultados na RTX 5070](../../docs/qwen4-niveis-raciocinio-rtx5070.pt-BR.md). A comparação reaproveita o Low original de `run02` e executa Off, High e Extra High sobre os pesos instalados. Não cria cópia do modelo. Use PowerShell 7.4+, Rust, a instalação do Strata indicada acima e a GPU livre. Preserve o executável em `target/debug` usado pela campanha de referência, pois o verificador confere o hash dele.

```powershell
$env:MLX_PILOT_DATA_DIR = 'G:\MLX-Pilot-Local\MLX-Pilot-Data'
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'target/qwen-effort'
$env:PYTHONUTF8 = '1'
$env:OPENBLAS_NUM_THREADS = '1'
$py = "$env:MLX_PILOT_DATA_DIR\strata\control-v0.2.32\python\python.exe"
$manifest = 'scripts/muse-rtx5070/runner/Cargo.toml'
cargo test --locked --offline --manifest-path $manifest
cargo build --locked --offline --manifest-path $manifest
& $py -B -m unittest discover -s scripts/qwen4-wsp
$dest = 'output/qwen4-wsp/novos-niveis'
& $py -B -u scripts/qwen4-wsp/levels.py $dest all
& $py -B scripts/qwen4-wsp/level_report.py $dest output/qwen4-wsp/run02
```

Use um destino novo. Também é possível executar `core`, `speed` e `extra` separadamente no mesmo destino. O comparador confere o perfil, os identificadores, o texto das perguntas por SHA-256 e os limites de cada protocolo. Se faltar contexto, repete apenas os pedidos com `finish=length`, dobrando a janela até 65.536. Se ainda faltar contexto, interrompe a campanha e sinaliza a pendência. O relatório usa só a tentativa completa, preserva os registros anteriores e gera `comparison.json` e `comparacao.html`. A energia só aparece se houver uma captura independente do contador NVML em `core-4096/energy.csv`, com colunas `level`, `completed` e `millijoules`. Os CSVs de potência instantânea do `nvidia-smi` servem apenas para acompanhamento.

## Reproduzir a edição de pesos

Use a instalação local da [comparação de 19/12](../../docs/muse-glimmer-vs-qwen4-rtx5070.pt-BR.md), Rust, PowerShell 7.4+ e o Python com NumPy do Control. A reprodução da primeira rodada também requer o Muse Glimmer 1.5 IQ2_XXS e o servidor CUDA b13514 em `output/glimmer15/llama`. O lançador verifica os hashes. O laboratório não baixa modelos. Reserve a GPU e cerca de 18 GB livres para `low`, ou 35 GB para a primeira rodada com eventual exportação. Feche sessões de inferência antes de executar.

Na raiz do repositório, confira os testes sem carregar a GPU. A compilação abaixo é para uma campanha nova. Ela substitui o cliente em `target/debug`, o que pode invalidar a verificação de campanhas anteriores. Para comparar níveis, use os comandos da seção anterior.

```powershell
$env:MLX_PILOT_DATA_DIR = 'G:\MLX-Pilot-Local\MLX-Pilot-Data'
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) 'target'
$env:PYTHONUTF8 = '1'
$env:OPENBLAS_NUM_THREADS = '1'
$py = "$env:MLX_PILOT_DATA_DIR\strata\control-v0.2.32\python\python.exe"
$manifest = 'scripts/muse-rtx5070/runner/Cargo.toml'
cargo test --locked --offline --manifest-path $manifest
cargo build --locked --offline --manifest-path $manifest
& $py -B -m unittest discover -s scripts/qwen4-wsp
```

Para reproduzir a segunda campanha, escolha um identificador novo. Uma reprodução usa as mesmas perguntas e não é uma nova prova cega.

```powershell
& $py -B -u scripts/qwen4-wsp/lab.py reproducao-low all-low
```

Para executar por etapas, use `baseline-low`, depois `experiment`, `final` e `report` com o mesmo identificador. O arquivo `low.json` fixa o perfil e o hash do gerador. O cliente envia `reasoning_effort=low` em cada chamada. Para repetir o protocolo antigo, use `all` ou comece por `baseline`. Não execute duas campanhas ao mesmo tempo.

| Etapa | Trabalho | Evidências locais em `output/qwen4-wsp/<rodada>` |
|---|---|---|
| `baseline` | Inventário, cópia física, comparação sem edição e captura do diagnóstico | `before.json`, `base`, `copy`, `capture` |
| `experiment` | Contraste, edição zero, 8 intervenções individuais, combinação e controle aleatório | `contrast.json`, `directions.npz`, diferenças por variante e `selection.json` |
| `final` | Prova reservada, regressão, teste histórico e velocidade em ordem original, candidata, candidata, original | `original`, `candidate`, duas repetições de velocidade e, na primeira rodada, os controles adicionais `low` e `muse` |
| `report` | Intervalos de confiança, decisão e integridade | `report.json`, `after.json` e, apenas na primeira rodada, tronco separado se aprovado |

Em `low`, a prova exige calcular saldos e desempates, filtrar revisões com limite inclusivo e comparar ofertas com descontos condicionais. A captura usa o último token de entrada `248068` em vez do `248069` de `off`. Cada família recebe sua própria dica. O contraste desconta o efeito dessa dica nos acertos estáveis da mesma família. Se houver menos de quatro recuperações, o laboratório compara os estados originais das questões erradas em pelo menos uma das duas medições com os das questões corretas em ambas. O campo `method` de `contrast.json` registra qual método foi usado.

Uma campanha `low` conserva o arquivo de diferenças para reprodução, sem exportar um segundo GGUF. O arquivo de trabalho continua na pasta da rodada após a reversão. É possível liberar esse espaço depois de verificar `integrity` no relatório e a igualdade dos hashes. Preserve os arquivos de evidência e remova somente a cópia de trabalho da rodada.

### Como nasce a edição

1. Usar 60 perguntas de diagnóstico com e sem a instrução adicional de conferência. Comparar as respostas que passaram de incorretas a corretas com as que já eram corretas nas duas formulações.
2. No último token de entrada do perfil desligado, subtrair o estado residual da camada anterior do estado de cada bloco de atenção completa elegível. O arquivo STAP agrega os fluxos residuais depois da rede feed-forward. A associação observada vale para o bloco inteiro. A intervenção na atenção é uma hipótese a ser avaliada.
3. Normalizar as contribuições, medir a mudança média com o lembrete em cada grupo e subtrair as médias. Ordenar as camadas pela semelhança de cosseno entre duas metades independentes dos grupos. Os dois primeiros vetores unitários determinam os testes.
4. Para cada vetor `v`, aplicar `W' = W + α v (vᵀ W)` a `attn_output.weight`, com α de −0,10, +0,10, −0,25 e +0,25. O cálculo usa float32. Preservar as escalas Q8_0, ignorar códigos extremos e mudanças que causariam saturação. Contar os códigos efetivamente alterados e medir a norma da diferença após o arredondamento.
5. Combinar a melhor edição de cada camada. Classificar as nove candidatas por acertos semânticos em 60 questões de validação, depois formato estrito, menores contagens de conflitos e interrupções e menor número de camadas. Em empate completo vale a ordem de execução. Uma direção aleatória por camada, com norma de alteração ajustada à vencedora, serve de controle e fica fora da seleção.

A prova reservada começa depois de gravar os hashes da edição vencedora, dos corretores e do cliente. Cada família tem 40 pares de questões com uma regra alterada e gabaritos diferentes. Os gabaritos são calculados localmente e ficam fora das requisições. A prova é sintética e não representa a inteligência geral do modelo. O corretor tolera Markdown e alguns formatos alternativos, mas rejeita resultados contraditórios, duplicidade de campos, respostas vazias e conclusões interrompidas.

A aprovação exige ganho mínimo de 8 pontos percentuais, limite inferior do intervalo de 95% positivo em 10.000 reamostragens por par e família, melhora no subconjunto interpretável nos dois modelos, avanço em duas famílias, perda máxima de 3 pontos por família, preservação do formato estrito e dos acertos históricos, no máximo uma regressão em 30 controles e retenção de pelo menos 75% da mediana de velocidade em cada comprimento. O diagnóstico sem edição deve ter diferença agregada inferior a 8 pontos entre original e cópia.

### Reversão e segurança

O lançador usa sessões isoladas em loopback. Os pesos instalados e os componentes compartilhados permanecem em modo de leitura. O arquivo de trabalho é uma cópia física do tronco de 40 camadas. A CLI recusa links físicos e caminhos de edição fora do laboratório. As métricas oficiais do Pilot e o registro de modelos não são alterados.

Cada `.npz` de edição contém os passos inteiros e os hashes de origem e destino dos tensores. Depois de uma interrupção, com o motor parado, identifique o último `apply` sem `restore` no registro e reverta somente esse arquivo. Para reproduzir uma edição salva, use `apply` no lugar de `restore` em uma cópia íntegra. Exemplo para uma rodada que tenha o arquivo indicado.

```powershell
$run = (Resolve-Path 'output/qwen4-wsp/rodada02').Path
$file = 'trunk40-GSQ-RCO-Q3_K.gguf'
$src = "$env:MLX_PILOT_DATA_DIR\strata\data\models\qwen4-35b-a3b\prepared\GSQ-RCO-Q3_K\$file"
& $py -B scripts/qwen4-wsp/patch.py restore $src "$run\$file" "$run\combined.npz"
Get-FileHash -LiteralPath $src,"$run\$file"
```

Se a verificação falhar, preserve a rodada para diagnóstico e inicie outra com uma nova cópia. Não registre a cópia de trabalho no catálogo. Os registros privados podem conter caminhos locais, textos e capturas internas. Mantenha-os fora do Git.
