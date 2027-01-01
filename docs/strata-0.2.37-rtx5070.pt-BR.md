# Strata 0.2.32 e 0.2.37 na RTX 5070

[English](strata-0.2.37-rtx5070.md) · [Novo protocolo independente](integration/rtx5070-synthetic.pt-BR.md)

**22/12/2026 · Windows 11 Pro 26100 · RTX 5070 de 12 GB, WDDM 621.01 · i5-11400F · 32 GiB de RAM**

**Recomendo manter o 0.2.32 no perfil atual.** O Strata 0.2.37 original falhou no primeiro prompt longo com os pesos do Pilot, tanto com MTP 3 quanto com DFlash 2. Com o prefill por camada desativado, a nova versão reduziu a espera pelo primeiro token em cerca de três segundos, mas gerou texto mais devagar nos prompts longos.

A equipe do Strata [publicou](https://github.com/Niko1221/Strata/releases/tag/v0.2.37) 1.431,2 tokens/s de prefill e 111,5 de geração na CLI com Compact-v3 + PLE-Q8_0. Aqui o modelo instalado é Qwen4-35B-A3B GSQ-RCO Q3_K + PLE-Q8_0, servido em loopback. O teste mede o efeito da versão com os arquivos do Pilot.

## Teste sem ajustes

| Drafting | Strata 0.2.32 | Strata 0.2.37 em `long-0` |
|---|---|---|
| MTP 3 | Completou 10 pedidos | Erro CUDA em `prefill fused experts: group_bounds`. Processo encerrado com código 1 |
| DFlash 2 | Completou 10 pedidos | Erro CUDA em `the PLE rows' upload failed`. Requisição interrompida |

Nas duas tentativas do 0.2.37, o aquecimento e o primeiro prompt curto terminaram. Ao processar os 2.774 tokens de `long-0`, o log registrou a ativação de `layer-major pp-pool prefill` e um endereço nulo de um especialista antes do erro de acesso à memória. O [relato #10701](https://github.com/Niko1221/Strata/issues/10701) descreve uma falha semelhante em outra configuração. Os testes abortaram em B1. Não há razão de velocidade válida para a versão original.

## Diagnóstico com `STRATA_PREFILL_LAYER_MAJOR=0`

Os dois braços receberam o mesmo ajuste em perfis temporários. O perfil principal do Pilot usa MTP 3 e prefere raciocínio `low`. Nas consultas com esse nível, a primeira resposta visível chegou **3,27 segundos antes** com o 0.2.37. As duas versões acertaram as seis consultas. Em texto longo de 128 tokens sem raciocínio, a geração mais lenta consumiu parte da vantagem do prefill. A duração total caiu de 12,38 para 10,19 segundos.

### MTP 3

| Medida · mediana | 0.2.32 | 0.2.37 | Variação |
|---|---:|---:|---:|
| Longo · prefill (tokens/s) | 284,20 | 412,85 | +45,3% |
| Longo · geração (tokens/s) | 54,15 | 37,50 | −30,7% |
| Longo · primeiro token (s) | 9,86 | 6,86 | −30,4% |
| Longo · total (s) | 12,38 | 10,19 | −17,6% |
| Curto · primeiro token (s) | 1,62 | 1,45 | −10,4% |
| Curto · total (s) | 4,27 | 4,30 | +0,8% |
| Consulta `low` · primeiro texto visível (s) | 10,02 | 6,75 | −32,7% |

O tempo mediano até o primeiro token em prompts longos diminuiu nas duas comparações. Passou de 10,41 para 6,11 s no primeiro par e de 9,85 para 6,94 s no segundo. A geração caiu de 48,3 para 38,3 tokens/s e de 58,3 para 35,6 tokens/s, respectivamente.

### DFlash 2

| Medida · mediana | 0.2.32 | 0.2.37 | Variação |
|---|---:|---:|---:|
| Longo · prefill (tokens/s) | 353,90 | 562,45 | +58,9% |
| Longo · geração (tokens/s) | 61,85 | 46,65 | −24,6% |
| Longo · primeiro token (s) | 8,00 | 5,04 | −36,9% |
| Longo · total (s) | 10,26 | 7,77 | −24,3% |
| Curto · primeiro token (s) | 0,93 | 1,15 | +23,9% |
| Curto · total (s) | 3,16 | 3,28 | +3,6% |
| Consulta `low` · primeiro texto visível (s) | 7,79 | 5,57 | −28,5% |

Nos prompts longos, o primeiro token passou de 7,32 para 5,06 s e de 8,30 para 4,78 s nos dois pares. A geração passou de 64,3 para 45,5 tokens/s e de 60,5 para 48,7 tokens/s. As duas versões acertaram as seis consultas. Nos prompts curtos houve aumento de espera.

### Limites da medição

Os [80 pedidos em CSV](benchmarks/strata-rtx5070-2026-12-22/amostras.csv) incluem oito aquecimentos e 72 medições, todas sem reuso de tokens. Os prompts longos de prosa tinham 2.774 a 2.868 tokens. A RAM livre no início variou de 12,9 a 13,6 GiB com MTP e de 14,0 a 15,2 GiB com DFlash 2. Os motores precisaram ler parte dos especialistas do disco. O espaço dedicado a eles na RAM variou de 1.901 a 4.436 MiB. A fração inicial de trabalho via PCIe também variou automaticamente entre 0,30 e 0,50.

Esses dados permitem comparar versões dentro de cada bateria. A mudança de memória disponível limita a comparação entre MTP e DFlash 2. Os resultados não isolam o efeito de um kernel, nem permitem extrapolar o ganho de duração para respostas maiores que 128 tokens. Antes de investir em um kernel próprio, vale repetir o teste em uma versão que complete os prompts longos com as opções padrão e com RAM suficiente para reduzir as leituras do disco.

## Protocolo

Cada bateria usa processos novos na ordem A1 → B1 → B2 → A2, sem sobreposição. A é o Strata 0.2.32 com Control 0.1.82 e motor 0.1.81. B é o 0.2.37 com Control e motor 0.1.89. São os binários CUDA 13, sem recompilação. O [lançador](../scripts/muse-rtx5070/qwen/session.ps1) usa o mesmo perfil preparado, tokenizador, template, tronco, PLE e vocabulário auxiliar. A configuração salva do aplicativo fica intacta.

- Uma sequência, temperatura zero, contexto de 4.096 tokens, KV int8, bloco de prefill de 1.024, reserva de 1.024 MiB de VRAM e cache de conversa desligado. O cache de especialistas é automático. O motor pode ajustar a distribuição entre RAM, VRAM, PCIe e arquivo.
- MTP com janela 3 e probabilidade mínima 0,5. Em uma bateria separada, DFlash 2 Q4_0-selq4 com janela 6, confiança 0,35, `block-input` e fallback desativado. Nenhuma comparação cruza métodos de drafting.
- O [plano](../scripts/muse-rtx5070/qwen/strata_report.py) reutiliza a [suíte de frotas](../scripts/muse-rtx5070/mac/suite.json). Exclui o aquecimento de 48 tokens. Alterna três prompts curtos e três longos de 94 registros, com raciocínio desligado e geração fixa de 128 tokens. Depois pede a quilometragem do veículo 044 nas três frotas com raciocínio `low` e teto de 512 tokens. Confere o número exato e o término normal.
- Prefill e geração vêm das taxas nativas. TTFT vai do envio ao primeiro trecho de texto ou raciocínio. O tempo até a resposta visível termina no primeiro conteúdo não branco. Se alguma resposta não aparecer, a mediana visível do grupo fica nula. A carga do motor fica fora dessas medidas.
- O relatório confere versões, ordem, reinícios, argumentos, arquivos, hashes de prompts, contagens e ausência de tokens em cache. Mostra as medianas de cada rodada e de seis amostras por versão e grupo. A variação percentual usa `100 × (B/A − 1)`. Um valor negativo de latência indica menos espera. As três consultas verificam extração de dados e formato, com cobertura limitada de qualidade.

## Reprodução

Os testes do relatório precisam apenas de Python 3.10 ou posterior. Os testes do cliente Rust conferem o fluxo SSE e o suporte a planos externos `@arquivo.json`.

```powershell
python -m unittest discover -s scripts/muse-rtx5070/qwen -v
cargo test --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml
```

Para medir na máquina, use PowerShell 7.2+, o [cliente Rust do laboratório](../scripts/muse-rtx5070/runner/README.pt-BR.md) com suporte a planos externos, o perfil 4K já preparado e nenhum servidor de inferência ativo. Os comandos abaixo partem da raiz do projeto. Extraia os dois pacotes da release em uma pasta isolada. Confira o SHA-256 antes da extração.

| Arquivo da release 0.2.37 | SHA-256 |
|---|---|
| `strata-control-0.1.89-windows-x86_64.zip` | `602ee382f29b16cde739b5c5712222337a727c2994481b2fdb2a993a894f128a` |
| `strata-q4-lite-0.1.89-windows-x86_64-cuda-cuda13.tar.gz` | `2999584688b54ecb7e81c8f01ee14d7dff57bb29b8242387721cb6ae6c0976cf` |

Dentro de `output/strata-0.2.37`, use `control-v0.2.37/` para o ZIP, `components-v0.2.37/shapes/q4_lite/engine/0.1.89-windows-x86_64-cuda-cuda13/` para o motor e `feed-v0.2.37/` para `strata-feed.json` e sua assinatura. O servidor roda offline. O diretório de cada bateria deve ser novo.

```powershell
$env:MLX_PILOT_DATA_DIR = 'G:\MLX-Pilot-Local\MLX-Pilot-Data'
$env:CARGO_TARGET_DIR = Join-Path $PWD 'target'
cargo build --locked --manifest-path scripts/muse-rtx5070/runner/Cargo.toml
$dir = Join-Path $PWD 'output/strata-0.2.37'
$test = './scripts/muse-rtx5070/qwen/compare-strata.ps1'
& $test -Strata037Root $dir -OutputDir "$dir/mtp"
& $test -Strata037Root $dir -OutputDir "$dir/mtp-no-layer" -DisableLayerMajor
```

Para repetir com DFlash 2, passe também `-DFlashPack` com o caminho do pacote local `qwen4-35b-a3b-dflash2.q4_0-selq4.pack` e escolha outras pastas de saída. O lançador confere o SHA-256. A opção `-DisableLayerMajor` define `STRATA_PREFILL_LAYER_MAJOR=0` somente nos perfis temporários dos dois braços. O teste padrão mantém o comportamento de cada release.

Cada sessão conserva `session.json`, `engine.log` e as respostas locais em JSONL. Apenas uma bateria válida gera `summary.json`. Para recalcular, use `python scripts/muse-rtx5070/qwen/strata_report.py compare PASTA`. Mantenha os dados brutos fora do Git.
