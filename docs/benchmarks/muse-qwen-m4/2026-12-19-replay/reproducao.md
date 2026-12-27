# Repetição no Apple Silicon

A [suíte](../../../../scripts/muse-rtx5070/mac/suite.json) e os sete arquivos `windows-*` vieram de [c1f3f70](https://github.com/MLX-Pilot/MLX-Pilot/commit/c1f3f70). [protocol.json](protocol.json) registra também os dois controles do Windows em `muse-moe-rtx5070`. Os nove arquivos passaram na verificação de ordem, texto UTF-8 por SHA-256 e teto de saída. O plano histórico tem 23 casos e só oito pares de texto e limite em comum com a série principal. As baterias usam tokenizadores e templates próprios. Não se pode atribuir diferenças entre famílias exclusivamente ao hardware.

## Preparar o laboratório

A partir da raiz do repositório, com histórico Git disponível, Rust, Clang, SDK Metal, CMake, Python 3.11+ e uv instalados, use uma pasta vazia fora do checkout. As medições exigem um Mac físico. Os binários do launcher do Pilot e o banco de dados do usuário ficam fora do ensaio.

```sh
set -eu
umask 077
export PYTHONDONTWRITEBYTECODE=1
REPO="$PWD"
MAC="$REPO/scripts/muse-rtx5070/mac"
OUT="$REPO/docs/benchmarks/muse-qwen-m4/2026-12-19-replay"
LAB="$(mktemp -d)"
RUNNER="$MAC/../runner"
cargo test --locked --manifest-path "$RUNNER/Cargo.toml"
cargo build --locked --manifest-path "$RUNNER/Cargo.toml"
cargo build --locked -p mlx-engine-builder --example portable_http
cd "$LAB"
for end in 14 19; do
    tag="b135$end"
    curl -fLsS -o "$end.tgz" "https://github.com/ggml-org/llama.cpp/releases/download/$tag/llama-$tag-bin-macos-arm64.tar.gz"
    expected=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["llama_cpp"][sys.argv[2]]["archive_sha256"])' "$OUT/manifest.json" "$tag")
    echo "$expected  $end.tgz" | shasum -a 256 -c -
    mkdir "ll$end"
    tar -xzf "$end.tgz" -C "ll$end" --strip-components=1
done
```

O [manifesto](manifest.json) fixa os repositórios, revisões, arquivos, tamanhos e hashes. O exemplo seleciona apenas o conjunto GGUF do Muse, aproximadamente 56 GiB, incluindo auxiliares. Os pesos MLX, as conversões e os temporários exigem espaço adicional. Siga separadamente as instruções de [MLX-LM](mlx-lab/README.md), [motor nativo](apple-native/README.md), [DFlash2 nativo](apple-native/dflash2.md), [Metal](metal/README.md) e [MoE](moe/README.md) para as séries correspondentes. Aguarde o fim das transferências antes de medir. As medições novas do Qwen4 pertencem a [outra campanha](../2026-12-20-qwen4/).

```sh
python3 - "$OUT/manifest.json" Muse <<'PY'
import json, pathlib, subprocess, sys
for repo, model in json.load(open(sys.argv[1]))["models"].items():
    if sys.argv[2] not in repo or model["folder"] != ".":
        continue
    for filename in model["files"]:
        path = pathlib.Path(model["folder"]) / filename
        path.parent.mkdir(exist_ok=True)
        if not path.exists():
            partial = path.with_suffix(path.suffix + ".part")
            url = f"https://huggingface.co/{repo}/resolve/{model['revision']}/{filename}"
            subprocess.run(["curl", "-fLsS", "--retry", "4", "-o", partial, url], check=True)
            partial.rename(path)
PY
python3 "$MAC/report.py" . --verify Muse
```

Para oMLX, use o ambiente à parte. O lançamento do [adaptador do Muse](../../../../scripts/muse-rtx5070/mac/omlx_muse.py) usa os pesos locais e ajustes temporários. As [versões por ambiente](mlx-lab/README.md#ambiente-e-arquivos) identificam as dependências usadas na época. O tempo até `/health` pode anteceder a carga sob demanda. O aquecimento reflete esse custo.

```sh
uv venv --python 3.12 oenv
mkdir omlx-src
curl -fLsS https://codeload.github.com/jundot/omlx/tar.gz/70b48f6a02321430db2276d0fd7d0454724db2a0 |
    tar -xz --strip-components 1 -C omlx-src
uv pip install --python oenv/bin/python ./omlx-src
```

## Repetir as sondagens e as séries principais

O [orquestrador](../../../../scripts/muse-rtx5070/mac/replay.py) serializa no diretório de teste, usa portas efêmeras em 127.0.0.1 e destinos exclusivos. Não execute outros motores em paralelo. Cada especificação tem a forma `perfil:plano:rodada`, com rodada opcional. Cada item descarrega o servidor anterior. O campo `args` do [resumo](resumo.json) representa o comando do servidor, com porta e checkout substituídos. Para os perfis `patch`, `rows` e `student` prepare os binários e pesos conforme [Metal](metal/README.md) e [MoE](moe/README.md).

```sh
cd "$LAB"
caffeinate -i python3 "$MAC/replay.py" iq:trace iq-copy-emb:trace iq-partial:trace
caffeinate -i python3 "$MAC/replay.py" iq:probe iq-19:probe iq-copy:probe iq-copy-emb:probe
caffeinate -i python3 "$MAC/replay.py" iq-partial:probe iq-kv8:probe iq-kv8:quality
caffeinate -i python3 "$MAC/replay.py" iq-t4:probe iq-wide:probe iq-nofa:probe iq-serial:probe iq-noopt:probe
caffeinate -i python3 "$MAC/replay.py" iq-d3:probe iq-d4-p4:probe iq-d7-p4:probe iq-d15-p4:probe
caffeinate -i python3 "$MAC/replay.py" q3:probe q3:quality q4:probe q4-d4-p4:probe q4-d7-p4:probe q4-d15-p4:probe
caffeinate -i python3 "$MAC/replay.py" meta-19-wide:probe meta-19-wide-d3:probe
caffeinate -i python3 "$MAC/fidelity.py"
```

Para cada par da série principal, o controle abre a rodada A e encerra a B. Os três pares GGUF usam os pesos acima. O par MLX-LM aparece no [roteiro de MLX-LM](mlx-lab/README.md#verificação-e-ensaios-em-4-bits). Rode esse par uma única vez. Para os dois pares nativos, prepare os dois executáveis, o auxiliar `draft4`, o controle `mmlx` e o modelo `m3` gerado diretamente do BF16.

```sh
cd "$LAB"
rodadas_pareadas_muse() {
    caffeinate -i python3 "$MAC/replay.py" "$1:main:a" "$2:main:a" "$2:main:b" "$1:main:b"
}
rodadas_pareadas_muse iq iq-d7-p4
rodadas_pareadas_muse q4 q4-d7-p4
rodadas_pareadas_muse meta-19-wide meta-19-wide-d3
rodadas_pareadas_muse mx4-baseline mx4-fused-ssd-dflash2
rodadas_pareadas_muse mx4-native-fused-ssd mx4-native-fused-ssd-dflash2
rodadas_pareadas_muse mx3-native-fused-ssd mx3-native-fused-ssd-dflash2
```

As sondagens de MLX-LM estão no guia próprio. Os comandos abaixo completam as medições de inferência nativa, dos kernels alternativos e da conversão MoE. `mx4-native-ssd:probe` usou um binário anterior à mudança na ordem de carga. Com o binário publicado, use a versão `staged`. A comparação do MoE tem uma execução de cada perfil.

```sh
cd "$LAB"
caffeinate -i python3 "$MAC/replay.py" mx4-native:probe mx4-native-fused:probe mx4-native-ssd:probe:staged
caffeinate -i python3 "$MAC/replay.py" mx4-native-fused-ssd:probe mx4-native-fused-ssd-dflash2:probe
caffeinate -i python3 "$MAC/replay.py" mx3-native-fused-ssd-dflash2:probe mx3-native-fused-ssd-dflash2:quality
caffeinate -i python3 "$MAC/replay.py" iq-patch:probe:a iq-rows:probe:a iq-rows:probe:b iq-patch:probe:b
caffeinate -i python3 "$MAC/replay.py" iq-rows:quality student-patch-copy:trace
caffeinate -i python3 "$MAC/replay.py" iq-patch-copy:main student-patch-copy:main
```

## Tentativas sem série válida

- Em [resumo.json](resumo.json), `mx4-dflash2-probe`, `mx4-fused-dflash2-main-a` e `mx4-native-fused-ssd-normalized-dflash2-main-a` chegaram à pressão 4. O monitor encerrou os processos. A repetição `staged` carregou o auxiliar primeiro e o par principal de MLX-LM adotou a leitura de linhas do embedding em disco. A [ablação de normalização](apple-native/dflash2.md#verificação-em-respostas-mais-longas) ficou sem repetição.
- `mx4-latest-probe` falhou na importação e a repetição `fix` concluiu após a correção. `mx2-baseline-probe` e `mxmix-native-fused-ssd-dflash2-probe` falharam no aquecimento. Veja as [falhas de protocolo e qualidade](mlx-lab/README.md#falhas-de-protocolo-e-qualidade).
- Em [processos.json](processos.json), `meta-19-wide-main-b-interrupted` tinha cinco registros quando a execução foi interrompida. Todos ficaram fora do JSONL de resultados. O maior nível de pressão observado até então foi 1. O controle B recomeçou do zero e terminou em pressão máxima 2, com aumento global de 2.531,5 MiB de swap. Esse arquivo também registra os ensaios de preparação, incluindo as duas [tentativas iniciais de paridade](apple-native/README.md#falhas-durante-a-carga).
- Quando a prioridade mudou para o Qwen4, as extensões `visible` e `visible-short` ficaram pendentes. Elas repetiriam, separadamente, as cinco longas e as cinco curtas com teto de 512 tokens. O `main` manteve o teto de 128 nesses grupos e trouxe outros pedidos com 512, como código e manual. Não há medição de quanto texto das curtas e longas seria recuperado ao ampliar esse teto. A bateria histórica de 23 casos e o teste de listas de 60 produtos tampouco foram repetidos aqui.

## Auditar o conjunto publicado

Os pedidos são produzidos pelo [cliente Rust](../../../../scripts/muse-rtx5070/runner/README.md). Quando há recontagem do texto visível, a solicitação adicional de tokenização ocorre após o fim cronometrado, com tokens especiais desabilitados. Recontar a resposta visível pode mudar fronteiras do tokenizador. Não use a diferença para reconstruir o raciocínio. Os arquivos privados de execução contêm respostas visíveis, logs e métricas por segundo. Nunca os adicione ao Git. Os testes não executam código produzido nem disponibilizam ferramentas ao modelo. Os rastreios ativam depuração do escalonador em dois pedidos curtos, fora das medições de velocidade. As descrições podem conter grafos de reserva ou repetidos. Contamos nós de cálculo com `c=1`, sem interpretar cada descrição como um token gerado.

Em uma cópia de trabalho isolada, valide e recalcule as comparações a partir dos dados públicos. Os scripts de Python escrevem no checkout. Eles leem a suíte e os arquivos de referência diretamente do repositório. Para reconstruir primeiro o JSONL e os resumos usando as pastas privadas completas, execute `python3 "$MAC/report.py" "$LAB"`. Esse passo exige os registros originais e substitui a série publicada pelos ensaios presentes em `$LAB/runs`. Os perfis Qwen4 usam `$LAB/q-runs` separadamente.

```sh
"$RUNNER/target/debug/compare-muse" --validate-replay "$OUT/resultados.jsonl"
python3 "$MAC/protocol.py"
python3 "$MAC/tables.py"
python3 "$MAC/cross.py"
python3 "$MAC/respostas.py"
```

O [JSONL principal](resultados.jsonl) inclui os aquecimentos. São 26 séries `main` de 25 pedidos, seis `quality` de dez e 52 `probe` de quatro. Remova a primeira linha **de cada execução** antes das estatísticas. Os [registros da primeira campanha](../runs/) mantêm suas unidades originais. O resumo liga cada pedido à configuração por `run`. Os tempos do cliente novo são milissegundos. As taxas vêm dos contadores do motor, exceto ponta a ponta, calculada com os tokens de saída e o tempo total medido. O primeiro trecho inclui raciocínio e a primeira resposta visível exige conteúdo não vazio. Ausência de contador ou de resposta fica nula. A mediana do primeiro texto exclui ausências e deve ser lida com a contagem de visíveis. Dispersão em MAD, desvio absoluto mediano sem fator de escala, mínimo e máximo. A aceitação pondera pelo número de propostas. O placar estrito exige término natural e obediência ao formato. As listas de dez itens são pontuadas à parte.

O monitor Rust amostra aproximadamente a cada segundo. O pico RSS observado pode perder transientes. GPU e páginas do sistema são globais. A ocupação de CPU vem de `ps` e pode exceder 100% com múltiplos núcleos. O campo `available_pct` vem de `memory_pressure -Q`. Pressão 1 é normal, 2 é alerta e 4 interrompe a carga. O delta de swap compara o sistema antes da partida e após a saída. Páginas transferidas ajudam a interpretar um delta pequeno. Não some os buffers Metal e o RSS no M4. As regiões mapeadas podem se sobrepor.
