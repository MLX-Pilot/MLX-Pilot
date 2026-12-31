# Comparação de modelos com raciocínio no Mac

[English](mlx-thinking.md)

[Resultados no Mac mini M4 com MLX 0.33.0 e dados por tentativa](benchmarks/mlx-m4-2026-12-19/README.md)

O [executor local](../scripts/mlx-comparison/run.py) usa MLX-LM diretamente. Ele mede três respostas a cada uma de cinco perguntas fixas, com uma sessão por modelo e cache de prefixos novo por pergunta. As 15 medições descrevem a variação por semente. Só há **cinco problemas diferentes**. Para avaliar um motor com pesos idênticos, use o [benchmark portátil](benchmark-inferencia.pt-BR.md), com outra política de raciocínio e aprovação.

## Reprodução no Mac mini M4

Use Node.js 22.22 e Python 3.12 em Apple Silicon. Os comandos partem da raiz do repositório, usam `uv` e criam diretórios novos. Os três checkpoints somam cerca de 33 GiB. Se já tiver os arquivos, aponte os comandos de execução para as pastas locais correspondentes e dispense os downloads. A versão do [MLX](https://pypi.org/project/mlx/0.33.0/) é estável. O suporte ao [Qwen4 de texto](https://huggingface.co/mlx-community/Qwen4-35B-A3B-3bit-text) depende da [revisão experimental do MLX-LM](https://github.com/ml-explore/mlx-lm/pull/2140) fixada a seguir. O app e o Python global permanecem como estão.

```sh
set -eu
base=$(mktemp -d "$HOME/mlx-thinking.XXXXXX")
uv venv --python 3.12 "$base/env"
py="$base/env/bin/python"
uv pip install --python "$py" 'mlx==0.33.0' 'numpy==2.5.5' 'transformers==5.27.1' \
  'git+https://github.com/ml-explore/mlx-lm.git@27402086c3bb87b3cdcf0a1a88ea14c33b017854'
hf="$base/env/bin/hf"
"$hf" download mlx-community/Qwen4-35B-A3B-3bit-text --revision 4516e87f30a760cf71d80a71b3f36fbdd866242a --local-dir "$base/q4"
"$hf" download lmstudio-community/DeepSeek-R1-0528-Qwen3-8B-MLX-4bit --revision 1b6065ad0cd7256f662c9ef6fd0ed2dfd06e286f --local-dir "$base/r1"
"$hf" download mlx-community/Qwen3.5-9B-MLX-4bit --revision 938d8919941c6e7efd3c7150eff7fe9d12afa631 --local-dir "$base/q35"
```

Feche outras cargas pesadas. As chamadas são sequenciais, uma de cada vez. Um arquivo de saída já existente bloqueia uma nova execução. O relatório recusa rodadas parciais, sementes repetidas, mudanças no corpus e ambientes incompatíveis.

```sh
export HF_HUB_OFFLINE=1 TOKENIZERS_PARALLELISM=false
suite=scripts/mlx-comparison
"$py" -m unittest discover -s "$suite" -v
node "$suite/cases.mjs"
caffeinate -i "$py" "$suite/run.py" "$base/q35" Qwen3.5-9B-4bit "$base/q35.jsonl"
caffeinate -i "$py" "$suite/run.py" "$base/q4" Qwen4-35B-A3B-3bit "$base/q4.jsonl" --offload-ngram
caffeinate -i "$py" "$suite/run.py" "$base/r1" DeepSeek-R1-0528-Qwen3-8B-4bit "$base/r1.jsonl"
"$py" "$suite/report.py" "$base/q4.jsonl" "$base/r1.jsonl" "$base/q35.jsonl"
```

## Protocolo

- Um aquecimento descartado de até 16 tokens. Três rodadas com sementes 101, 202 e 303. Temperatura 0,6, top-p 0,95 e top-k 20 em todos. É uma amostragem comum para facilitar a reprodução. A [ficha do Qwen4](https://huggingface.co/Qwen/Qwen4-35B-A3B) recomenda temperatura 1 para Thinking. O limite de 4.096 tokens de saída inclui raciocínio e resposta.
- O Qwen4 recebe `reasoning_effort=xhigh` e o executor confere o template renderizado. O Qwen3.5 recebe `enable_thinking=true`. O [DeepSeek R1 de 8B](https://huggingface.co/deepseek-ai/DeepSeek-R1-0528-Qwen3-8B) usa seu template nativo, sem seletor de intensidade. O modelo pode responder de imediato.
- O Qwen4 usa quantização MLX de texto de 3 bits, sem o módulo de previsão de múltiplos tokens. O [adaptador de memória](../scripts/mlx-comparison/ngram.py) mapeia em leitura as tabelas de n-gramas no SSD, cerca de 8,34 GiB. Apenas as linhas referenciadas seguem para desquantização no MLX. Esse acesso tem custo de sincronização e de leitura. Preserve os arquivos durante toda a execução. O teste sintético confere igualdade bit a bit na leitura do prompt e na geração com cache.
- O pico MLX em GiB inclui pesos residentes no alocador e buffers. As páginas mapeadas pelo sistema operacional, o processo Python e o restante da memória unificada ficam fora da métrica. Os SHA-256 dos pesos, parâmetros, versões e hashes das respostas finais ficam no JSONL. Nenhuma resposta ou texto de raciocínio é gravado.

## Correção

Os [casos](../scripts/mlx-comparison/cases.mjs) reaproveitam quatro perguntas e gabaritos da [suíte portátil](../scripts/inference-workloads.mjs). A pergunta de JSON exige um objeto curto e exato. A lista de 60 produtos do perfil Strata é outro teste. Cada acerto exige término normal e resposta final no formato solicitado. Qualquer corte vale zero, inclusive quando ocorre durante o raciocínio.

| Teste | Critério |
|---|---|
| Python | Gerar a linha `return sum(x for x in xs if x % 2 == 0)` conforme as restrições. Há tolerância a espaços e bloco Markdown. A verificação é estrutural e não executa código gerado. |
| Raciocínio | Encontrar a primeira coincidência de duas linhas depois das 11h, exatamente `11:38`. |
| Conversa | Manter `chá verde` após as mudanças do pedido. |
| JSON | Entregar só o objeto com pedido 4827, quatro unidades e total 40, sem duplicatas ou campos extras. |
| Documento | Aplicar a retificação da remessa 42 no manifesto de 80 registros e responder `B-35`. |

## Leitura da tabela

As taxas em tokens/s contam todos os tokens gerados, inclusive o raciocínio e seus delimitadores, excluindo o token de parada. Cada tokenizador segmenta o texto de forma própria. Geração mede os intervalos entre primeiro e último token, com numerador N − 1. Ponta a ponta divide N pelo tempo desde a preparação do prompt até o encerramento do fluxo. O carregamento do modelo, o aquecimento e a correção ficam de fora.

Os tempos estão em segundos. O primeiro token pode estar no raciocínio. Visível mede a primeira parte não vazia da resposta final e omite tentativas sem texto visível. As colunas mostram medianas, exceto acertos, cortes, pico e p95 pelo posto mais próximo. Com três amostras por teste, o p95 é o máximo observado. A mediana geral usa as 15 tentativas. Compare primeiro os acertos, depois o tempo de entrega e os recursos consumidos. Uma resposta que usa mais tokens pode demorar mais mesmo com uma taxa de geração maior.

## Controle de Python com resposta direta

Para distinguir o custo do raciocínio da capacidade de escrever a linha de código, repita somente Python nos dois Qwen com o seletor desligado. O protocolo exige fechamento do marcador de raciocínio no template, mantém as mesmas três sementes e o mesmo teto e usa um identificador próprio. O DeepSeek R1 deste ensaio não tem essa chave de controle.

```sh
caffeinate -i "$py" "$suite/run.py" "$base/q4" Qwen4-35B-A3B-3bit "$base/q4-direct.jsonl" --offload-ngram --direct-code
caffeinate -i "$py" "$suite/run.py" "$base/q35" Qwen3.5-9B-4bit "$base/q35-direct.jsonl" --direct-code
"$py" "$suite/report.py" --direct-code "$base/q4-direct.jsonl" "$base/q35-direct.jsonl"
```
