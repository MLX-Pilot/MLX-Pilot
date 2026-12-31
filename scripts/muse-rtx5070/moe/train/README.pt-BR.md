# Especialização de 52 FFNs e destilação diagonal do Muse

[English](README.md) · Português (Brasil)

Experimento local em Rust 2024, sem crates externos e sem CUDA no ajuste. A origem das ativações é a captura do modelo Muse IQ2_XXS. O inventário está em `../capture/sources.csv`. O ajuste opera em FP32 com acumuladores FP64 nas estatísticas da destilação. Os pesos de projeção do FFN permanecem quantizados e congelados.

## Amostras

Os sete primeiros documentos de treino fornecem 3.584 posições para ajuste. As 512 posições do oitavo documento ficam reservadas para selecionar parâmetros. Dois documentos distintos fornecem 1.024 posições de teste. São trechos de documentação e código, com posições correlacionadas dentro de cada texto. Não há cobertura suficiente para extrapolar a todos os domínios.

Cada diretório de captura contém `train` e `test`. Os arquivos binários têm um vetor por token, FP32 little-endian, sem cabeçalho. A ordem precisa ser idêntica entre capturas emparelhadas. O programa verifica comprimentos e finitude. A procedência dos trechos deve ser conferida antes de comparar capturas.

| Entrada | Dimensão por posição | Significado |
|---|---:|---|
| `x-i.bin` | 6.656 | Entrada normalizada do FFN da camada i |
| `y-i.bin` | 78 | Soma dos quadrados após SwiGLU em cada bloco contíguo de 256 canais |
| `z-i.bin` | 6.656 | Saída após a normalização do FFN e antes da soma residual |

## Especialização e roteador

1. `fit.rs` divide a energia de cada bloco pela energia da posição. Compara os perfis de ativação usando a raiz das frações centralizada dentro de cada token. Maximiza a soma das afinidades internas por trocas entre grupos, com cinco inicializações determinísticas. Cada grupo recebe exatamente seis blocos. O agrupamento preserva os blocos de quantização de 256 canais.
2. Os 13 grupos de 1.536 canais são os especialistas. O alvo de cada especialista é a soma das frações originais dos blocos que o compõem. Os coeficientes são treinados por regressão linear supervisionada com atualizações normalizadas pelo quadrado da norma da entrada mais 0,25. A taxa é 0,43 dividida pela raiz da época. O viés no espaço centrado corresponde ao alvo médio por grupo. O centramento e a escala são incorporados aos coeficientes exportados.
3. A validação escolhe entre épocas 1, 3 e 5 e multiplica a parte aprendida por 0,25, 0,5, 1, 1,5 ou 2. Minimiza duas vezes a fração descartada em top-12 mais a fração descartada em top-11. A ordenação mantém os maiores escores. Os valores de sensibilidade usam apenas as posições da validação.
4. O programa relê os coeficientes exportados antes de avaliar o teste. A métrica é a fração da energia SwiGLU perdida por token, com média aritmética entre posições e camadas. O oráculo conhece as ativações densas da mesma posição e fornece uma referência otimista, sem redução de cálculo. Para seleção uniforme, o valor é a esperança analítica.

| Estratégia no teste | Energia descartada com 12 ativos | Com 11 ativos |
|---|---:|---:|
| Seleção uniforme em média | 7,6923% | 15,3846% |
| Grupos contíguos, seleção fixa pela média de treino | 6,4760% | 13,0884% |
| Grupos aprendidos, seleção fixa pela média de treino | 5,9516% | 12,2032% |
| Grupos e roteadores aprendidos | 5,5597% | 11,3224% |
| Oráculo com grupos aprendidos | 4,3864% | 9,1158% |

Em top-12 o roteador treinado melhorou sobre a referência fixa contígua em 52 das 52 camadas, e sobre a fixa reagrupada em 48. Em cada camada entre 5 e 13 índices diferentes foram omitidos no conjunto de teste. Os ganhos não medem erro da projeção de saída, qualidade das respostas nem tempo de geração.

### Contrato de exportação

Em `model`, os índices das camadas vão de 0 a 51. A permutação e os parâmetros de cada camada são binários little-endian.

- `perm-i.bin` contém 78 inteiros u32. A posição nova j usa o bloco original de índice `perm[j]`. A mesma ordem deve ser aplicada às linhas de subida e de gate e às colunas da projeção de descida.
- `router-i.bin` contém 13 linhas de 6.656 coeficientes FP32. `bias-i.bin` contém 13 vieses FP32. O escore é o produto escalar da entrada normalizada original com a linha correspondente mais o viés. Não há softmax no ajuste. O escore serve à seleção, sem multiplicar a saída pela probabilidade.
- `sensitivity.txt` lista as 52 frações médias de energia descartada em top-12 na validação, na ordem das camadas. Valores menores indicam menor perda nessa métrica.
- `metrics.csv`, `skipped-top12.csv` e `summary.csv` registram resultados por camada, frequências de omissão e médias globais. As duas rodadas de 4 e 3 threads produziram os mesmos 160 arquivos byte a byte, conferidos contra `checksums.sha256`.

## Destilação da saída do FFN

Em `distill.rs`, T é a ativação do modelo denso e S é a ativação do modelo roteado sobre os mesmos tokens. Para cada camada e canal, o programa minimiza o erro quadrático entre T e gS, com penalidade quadrática sobre g − 1. O ajuste regularizado é

```text
E = média entre canais de soma(S²)
d = soma[S(T − S)] / [soma(S²) + λE]
g = 1 + α × clamp(d, −0,20, 0,20)
```

As somas são sobre os tokens de ajuste. λ assume 1, 0,2, 0,05 ou 0,01. O fator α assume 0, 0,25, 0,5, 0,75 ou 1. Cada camada escolhe um par comum aos seus canais pelo menor erro quadrático na validação. Se nenhuma solução superar a identidade, os ganhos ficam em 1. O teste só é lido depois de gravar e reler os ganhos.

Os 52 arquivos `gains12/gain-i.bin` contêm 6.656 multiplicadores FP32 little-endian cada. Aplique os multiplicadores uma única vez à escala pós-FFN original, antes da soma residual. Uma nova captura de um modelo já ajustado produz ganhos relativos àquele modelo.

| Split com entradas fixas | L2 relativo inicial | L2 relativo após ganho | Redução da soma de quadrados dos erros |
|---|---:|---:|---:|
| Ajuste | 0,358360 | 0,346661 | 6,4225% |
| Validação | 0,391713 | 0,378275 | 6,7434% |
| Teste | 0,385251 | 0,373411 | 6,0523% |

O L2 relativo global é a raiz de `soma[(T − gS)²] / soma[T²]` agregando todas as posições, canais e camadas. Todas as 52 camadas reduziram o erro local no teste. O controle do modelo denso contra ele próprio retornou ganhos exatamente 1 para todos os canais e erro zero. A comparação usa ativações gravadas. Alterar um ganho em uma camada muda a distribuição recebida pelas próximas. É indispensável validar a rede recomposta em nova passagem e comparar a fidelidade e a geração contra a referência densa.

## Reprodução em PowerShell

Execute a partir desta pasta. Os diretórios de saída precisam ser inéditos. O experimento usou rustc 1.100.1 em Windows x64. O compilador e a CPU podem alterar o arredondamento.

```powershell
rustfmt --edition 2024 --check fit.rs distill.rs
clippy-driver --edition 2024 -D warnings fit.rs --emit=metadata
clippy-driver --edition 2024 -D warnings distill.rs --emit=metadata
rustc --edition 2024 --test fit.rs -o check.exe
.\check.exe
rustc --edition 2024 --test distill.rs -o distill-tests.exe
.\distill-tests.exe
rustc --edition 2024 -D warnings -C codegen-units=1 -C target-cpu=native -O fit.rs -o fit.exe
.\fit.exe ..\capture model-repeat 4
rustc --edition 2024 -D warnings -C codegen-units=1 -C target-cpu=native -O distill.rs -o distill.exe
.\distill.exe ..\teacher ..\teacher identity-repeat
.\distill.exe ..\teacher ..\student gains12-repeat
```

O treinamento e a exportação foram feitos em CPU. Os dados brutos de captura são necessários para repetir o ajuste. Conserve os fontes de captura e o manifesto dos documentos mesmo quando os vetores intermediários forem removidos.

## Destilação com preservação de energia

O ajuste anterior reduziu o erro nas ativações gravadas, mas prejudicou a rede recomposta. Para evitar uma atenuação cumulativa, `stable.rs` carrega os ganhos de `distill.rs` e, para cada camada, avalia α em {0, 0,25, 0,5, 1}. Primeiro interpola `h = 1 + α(g − 1)`. Depois calcula `g′ = h × √(Σ ss / Σ h²ss)`, onde `ss` é a soma dos quadrados do estudante em cada canal nos primeiros 3.584 tokens de treino. A energia agregada fica preservada em cada camada desse conjunto. A normalização pode ultrapassar os limites originais dos canais individuais. Entre as opções, incluindo identidade, vence o menor erro quadrático nos 512 tokens de validação. Os 1.024 tokens de teste ficam reservados para medir o resultado.

```powershell
rustfmt --edition 2024 --check stable.rs
clippy-driver --edition 2024 -D warnings stable.rs --emit=metadata
rustc --edition 2024 --test stable.rs -o stable-tests.exe
.\stable-tests.exe
rustc --edition 2024 -D warnings -C codegen-units=1 -C target-cpu=native -O stable.rs -o stable.exe
.\stable.exe ..\teacher ..\student gains12 stable12-repeat
```

A ordem dos argumentos é professor, estudante, ganhos desse estudante e novo diretório de saída. Para outra distribuição de especialistas, capture o novo estudante, treine seus próprios ganhos com `distill.exe` e use os dois diretórios correspondentes em `stable.exe`. Use exatamente os mesmos tokens e o mesmo professor.

Em `stable12`, a execução em CPU levou 3,1 s. A validação selecionou α = 1 em 46 camadas e α = 0,5 nas outras seis. O desvio absoluto máximo em `energy_ratio` foi 2,44 × 10⁻⁸. O ganho médio nas camadas 28 a 34 variou de 0,954 a 0,977. No teste com ativações fixas, o L2 relativo passou de 0,385251 para 0,381800, redução de 1,7837% na soma dos erros quadráticos. A fidelidade na rede completa requer nova inferência. Os arquivos `metrics.csv` e `summary.csv` registram as medições por camada e globais.
