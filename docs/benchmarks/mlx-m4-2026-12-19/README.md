# MLX 0.33.0 no Mac mini M4 de 24 GiB

Em 19/12/2026, o **Qwen3.5 9B** teve o maior número de acertos estritos, **10/15**. O **Qwen4 35B A3B** teve a maior velocidade de geração, **32,78 tokens/s**, e levou 5,72 s na conversa, com três acertos. O **DeepSeek R1 0528 Qwen3 8B** acertou 6/15 e entregou a lógica correta em todas as tentativas de Python, com texto além do solicitado.

Use o [protocolo e os comandos](../../mlx-thinking.md) para reproduzir o ensaio. Foram cinco perguntas em português repetidas com três sementes por modelo. Os acertos medem exatidão e aderência à instrução. Uma pergunta por categoria limita a generalização. O limite de 4.096 tokens interrompeu **15 das 45 respostas** antes de qualquer texto final, incluindo sete das nove tentativas de raciocínio.

## Como cada modelo respondeu

Cada célula segue a ordem das sementes 101, 202 e 303. **✓** indica acerto estrito, **×** indica uma resposta que não passou no gabarito e **L** indica limite atingido sem resposta.

| Modelo | Python | Raciocínio | Conversa | JSON | Documento | Acertos por rodada |
|---|---|---|---|---|---|---|
| Qwen4 3 bits | L ✓ × | L L L | ✓ ✓ ✓ | × L ✓ | ✓ ✓ L | 2, 3, 2 |
| Qwen3.5 4 bits | L L L | L ✓ L | ✓ ✓ ✓ | ✓ ✓ ✓ | ✓ ✓ ✓ | 3, 4, 3 |
| DeepSeek R1 4 bits | × × × | L ✓ L | ✓ × ✓ | × ✓ ✓ | L L ✓ | 1, 2, 3 |

No primeiro JSON do Qwen4, os valores de unidades e total estavam corretos. O modelo preencheu o campo `pedido` com a descrição das compras em vez do número 4827. Em conversa, os dois Qwen mantiveram a bebida correta nas três repetições. O Qwen3.5 foi o único com três acertos tanto no JSON quanto no documento.

## Velocidade, latência e memória com raciocínio

Geração e ponta a ponta em tokens/s, tempos em segundos e pico MLX em GiB. As taxas incluem o raciocínio. A coluna Visível considera apenas as tentativas com resposta. A coluna Total inclui todas, inclusive as interrompidas. As taxas, tempos e contagens de tokens usam medianas, salvo p95 indicado. O pico cobre o alocador MLX. O Qwen4 também mapeou 8,34 GiB de tabelas no SSD, lidas sob demanda.

| Modelo | Teste | Acertos | Geração | Ponta a ponta | 1º token | Visível | Total | p95 total | Tokens | Pico MLX | Cortes |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Qwen4-35B-A3B-3bit | **Geral** | 7/15 | 32,78 | 30,01 | 0,72 | 7,85 | 26,93 | 136,53 | 870 | 15,22 | 6 |
| Qwen3.5-9B-4bit | **Geral** | 10/15 | 20,34 | 20,15 | 0,51 | 61,65 | 98,94 | 210,01 | 1797 | 5,44 | 5 |
| DeepSeek-R1-0528-Qwen3-8B-4bit | **Geral** | 6/15 | 22,02 | 21,61 | 0,50 | 42,97 | 70,58 | 218,25 | 1543 | 5,40 | 4 |
| Qwen4-35B-A3B-3bit | Python | 1/3 | 32,94 | 30,30 | 0,72 | 6,86 | 8,66 | 123,61 | 260 | 14,57 | 1 |
| Qwen3.5-9B-4bit | Python | 0/3 | 20,34 | 20,31 | 0,38 | — | 201,72 | 205,99 | 4096 | 4,96 | 3 |
| DeepSeek-R1-0528-Qwen3-8B-4bit | Python | 0/3 | 22,65 | 21,61 | 0,37 | 4,12 | 9,52 | 10,87 | 207 | 4,53 | 0 |
| Qwen4-35B-A3B-3bit | Raciocínio | 0/3 | 32,78 | 32,63 | 0,57 | — | 125,51 | 126,14 | 4096 | 14,61 | 3 |
| Qwen3.5-9B-4bit | Raciocínio | 1/3 | 20,36 | 20,31 | 0,51 | 119,98 | 201,69 | 210,01 | 4096 | 4,95 | 2 |
| DeepSeek-R1-0528-Qwen3-8B-4bit | Raciocínio | 1/3 | 21,01 | 20,96 | 0,49 | 83,47 | 195,41 | 198,65 | 4096 | 5,08 | 2 |
| Qwen4-35B-A3B-3bit | Conversa | 3/3 | 32,45 | 28,41 | 0,66 | 5,66 | 5,72 | 6,16 | 154 | 14,60 | 0 |
| Qwen3.5-9B-4bit | Conversa | 3/3 | 20,65 | 20,15 | 0,52 | 21,59 | 21,71 | 21,79 | 438 | 4,94 | 0 |
| DeepSeek-R1-0528-Qwen3-8B-4bit | Conversa | 2/3 | 22,36 | 22,03 | 0,50 | 38,82 | 38,97 | 43,13 | 860 | 4,49 | 0 |
| Qwen4-35B-A3B-3bit | JSON | 1/3 | 32,83 | 32,31 | 0,58 | 17,49 | 26,93 | 125,30 | 870 | 14,59 | 1 |
| Qwen3.5-9B-4bit | JSON | 3/3 | 20,46 | 20,38 | 0,51 | 62,27 | 63,47 | 133,49 | 1275 | 4,93 | 0 |
| DeepSeek-R1-0528-Qwen3-8B-4bit | JSON | 2/3 | 22,02 | 21,86 | 0,50 | 69,21 | 70,58 | 100,10 | 1543 | 4,71 | 0 |
| Qwen4-35B-A3B-3bit | Documento | 2/3 | 31,46 | 28,53 | 8,01 | 49,22 | 86,20 | 136,53 | 2459 | 15,22 | 1 |
| Qwen3.5-9B-4bit | Documento | 3/3 | 20,17 | 17,30 | 9,82 | 75,87 | 76,09 | 98,94 | 1316 | 5,44 | 0 |
| DeepSeek-R1-0528-Qwen3-8B-4bit | Documento | 1/3 | 19,70 | 18,77 | 10,21 | 194,10 | 218,04 | 218,25 | 4096 | 5,40 | 2 |

## Código Python

O pedido exigia somente a linha `return sum(x for x in xs if x % 2 == 0)`. A tabela abaixo separa a conferência manual da lógica e a validação automática do formato. As respostas com código fora do formato foram reproduzidas com a mesma semente e conferidas pelo SHA-256 da resposta original. A conferência não executou código gerado, não alterou o gabarito e não acrescentou amostras às medianas.

| Modelo e modo | Lógica correta | Formato e lógica | Observação |
|---|---:|---:|---|
| Qwen4 xhigh | 2/3 | 1/3 | Um corte, uma linha correta e uma função lambda equivalente |
| Qwen3.5 Thinking | 0/3 | 0/3 | Três cortes antes da resposta |
| DeepSeek R1 nativo | 3/3 | 0/3 | Três respostas com código correto e explicações adicionais |
| Qwen4 direto | 3/3 | 0/3 | Nas três respostas, incluiu a definição completa da função |
| Qwen3.5 direto | 3/3 | 3/3 | Devolveu somente a linha solicitada |

**Controle de Python com Thinking desligado.** As seis tentativas abaixo ficam fora dos 45 testes principais. Para completar a linha de uma função neste Mac, o Qwen3.5 direto atendeu à instrução nas três vezes com mediana de 1,12 s. O R1 testado não expõe esse seletor.

| Modelo | Teste | Acertos | Geração | Ponta a ponta | 1º token | Visível | Total | p95 total | Tokens | Pico MLX | Cortes |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Qwen4-35B-A3B-3bit | Python | 0/3 | 35,67 | 21,86 | 0,47 | 0,47 | 1,24 | 1,82 | 27 | 14,57 | 0 |
| Qwen3.5-9B-4bit | Python | 3/3 | 21,45 | 14,23 | 0,36 | 0,36 | 1,12 | 1,12 | 16 | 4,97 | 0 |

## Ambiente e limites

Mac mini M4, 24 GiB, macOS 26.7.3, Python 3.12.12, Node 22.22.0 e Transformers 5.27.1. O [MLX 0.33.0](https://pypi.org/project/mlx/0.33.0/) foi instalado com MLX Metal 0.33.0 em ambiente separado. O [MLX-LM estável](https://pypi.org/project/mlx-lm/0.32.2/) ainda não trazia a arquitetura. Os três modelos usaram a [mesma revisão experimental](https://github.com/ml-explore/mlx-lm/commit/27402086c3bb87b3cdcf0a1a88ea14c33b017854) da PR 2140. O Qwen4 usou `xhigh`, o Qwen3.5 usou Thinking ligado e o DeepSeek usou o template nativo.

O Transformers informou que o tokenizador ByteLevel do R1 foi carregado com `TokenizersBackend` e que não reconheceu `attn_factor` da configuração YaRN. Essa chave também fica fora dos parâmetros usados pela [implementação de RoPE testada](https://github.com/ml-explore/mlx-lm/blob/27402086c3bb87b3cdcf0a1a88ea14c33b017854/mlx_lm/layers/rope.py#L339-L362). A configuração do checkpoint foi preservada. Os números descrevem o comportamento deste conjunto de versões.

Os modelos rodaram em sequência, primeiro o Qwen3.5, depois o Qwen4 e então o DeepSeek. Parte da primeira rodada do Qwen3.5 coincidiu com downloads e testes locais. O uso de swap do sistema passou de cerca de 2 GiB para 5,8 GiB ao carregar o Qwen4. Há variação possível por carga de fundo e residência das páginas. O p95 aqui é o máximo observado, dado o tamanho da amostra.

Não houve rodada pareada com MLX 0.32.4. Este ensaio compara modelos, sem estimar ganho da atualização ou aprovar um motor. Os [193,9 tokens/s na RTX 5070](../../strata-calibracao-qwen4.md) foram obtidos com outro hardware, formato de pesos, MTP e JSON de 60 produtos. Aqui o Qwen4 de texto usa quantização afim MLX sem MTP e o JSON é um pedido curto.

## Evidências

Arquivos de cada execução com versões, hashes dos pesos, tempos, contagens e decisões por tentativa, sem conteúdo de raciocínio.

- [Qwen4](q4.jsonl) e [controle de código](q4-direct.jsonl)
- [Qwen3.5](q35.jsonl) e [controle de código](q35-direct.jsonl)
- [DeepSeek R1](r1.jsonl)

Para regerar as tabelas a partir da raiz do projeto, bastam Python 3.12 e Node 22.

```sh
dir=docs/benchmarks/mlx-m4-2026-12-19
python3 scripts/mlx-comparison/report.py "$dir/q4.jsonl" "$dir/q35.jsonl" "$dir/r1.jsonl"
python3 scripts/mlx-comparison/report.py --direct-code "$dir/q4-direct.jsonl" "$dir/q35-direct.jsonl"
```
