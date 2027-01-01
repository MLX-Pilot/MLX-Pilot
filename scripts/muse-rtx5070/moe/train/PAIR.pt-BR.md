# Muse com 76 blocos compartilhados e dois especialistas

[English](PAIR.md) · Português (Brasil)

Em cada FFN há 78 blocos de 256 canais. O caminho compartilhado processa 76 blocos, o roteador escolhe um dos dois restantes e as duas projeções de descida se somam antes da normalização. Assim, ficam ativos 19.712 dos 19.968 canais. A redução teórica no trabalho das projeções FFN é de apenas 1,28%. Os pesos dos 78 blocos continuam presentes e há trabalho adicional de roteamento.

## Treinamento e escolha dos pares

`pair.rs` inclui `fit.rs` para reutilizar a leitura, a normalização, a regressão linear e a exportação dos coeficientes. Utiliza os mesmos documentos e divisões descritos no [relatório de treinamento](README.pt-BR.md). A rede densa IQ2_XXS fornece as ativações de referência.

1. Para cada camada, as 3.584 posições de treino determinam os 13 blocos com menor fração média da energia após SwiGLU. A regressão aprende a estimar essa fração a partir da entrada normalizada do FFN. As projeções quantizadas permanecem congeladas.
2. Nas 512 posições de validação, o programa compara os 78 pares desses blocos após 1, 3 e 5 épocas. Avalia também cinco multiplicadores da média estimada no treino (0, 0,25, 0,5, 1 e 2). Vence a combinação que minimiza a energia média omitida, exigindo no mínimo 5% das escolhas para cada especialista na validação.
3. Depois de salvar e reler os coeficientes, o programa mede a energia descartada nas 1.024 posições de teste por camada. Há apenas dois documentos de teste. As posições são correlacionadas.

## Resultados em entradas densas fixas

| Método | Energia média descartada |
|---|---:|
| Omitir sempre o bloco com menor média de treino entre todos os 78 | 0,92536% |
| Omitir sempre o bloco com menor média de treino do par escolhido | 0,94093% |
| Roteador aprendido | 0,86532% |
| Oráculo que vê a energia real de ambos os blocos | 0,68721% |

A perda do roteador foi 6,49% menor que a da primeira regra, com melhora em 43 das 52 camadas. Contra a segunda regra, a queda foi de 8,04%, com melhora em 42 camadas. A escolha coincidiu com o oráculo em 59,52% das posições agregadas. Todas as 52 camadas usaram ambos os especialistas no teste. A menor frequência de um especialista foi de 152 posições em 1.024. Essas medidas caracterizam o roteador com entradas do professor. Propagação do erro, fidelidade dos logits, velocidade e memória exigem a avaliação do GGUF completo.

## Reprodução local

Execute em `train`, mantendo os arquivos de captura `x-*.bin` e `y-*.bin` e escolhendo uma pasta de saída inédita. O ajuste local usou três threads de CPU e levou 12,91 segundos.

```powershell
rustfmt --edition 2024 --check pair.rs fit.rs
clippy-driver --edition 2024 -D warnings --emit=metadata pair.rs
rustc --edition 2024 --test pair.rs -o pair-tests.exe
.\pair-tests.exe
rustc --edition 2024 -D warnings -C codegen-units=1 -C target-cpu=native -O pair.rs -o pair.exe
.\pair.exe ..\capture pair-repeat
```

Em `pair-model`, para cada camada i de 0 a 51, `perm-i.bin` traz 78 índices u32 little-endian. Os 76 blocos compartilhados ficam em ordem crescente, seguidos de A e B. `router-i.bin` traz duas linhas FP32 little-endian com 6.656 coeficientes cada e `bias-i.bin` contém os dois vieses FP32. O maior escore seleciona a projeção ativa. `sensitivity.txt` registra a perda na validação. `metrics.csv` registra os índices originais do par, as escolhas de treino, a perda na validação, as contagens no teste e as quatro frações de energia descartada.
