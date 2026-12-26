# Rust, Swift e MLX no mesmo M4

Executei três clientes sobre a mesma biblioteca Metal 0.32.5. O [resultado](results.jsonl) foi idêntico em float32 para a multiplicação de uma matriz 1×3 por uma 3×2 seguida de RMSNorm sem ganho, com épsilon de 0,00001. Os três verificam os dois valores contra o cálculo escalar com tolerância de 0,00001. Este teste mede interoperabilidade e não serve para classificar desempenho.

- Rust chamou [MLX-C](https://github.com/ml-explore/mlx-c/tree/3a6834635226a4c3d72135ade8a5cbc8fd2cfd76) diretamente por FFI em uma fila de GPU. O binário linka `libmlxc` e `libSystem`. Os handles têm dono único. O programa pequeno fixa o enum float32 desta revisão. Para uma API ampla, gere os tipos do header exato e intercepte os erros nativos.
- Swift 6.3.3 importou a mesma ABI de C via header.
- Também compilei o módulo oficial [MLX Swift 0.33.1](https://github.com/ml-explore/mlx-swift/tree/4838dd67987ffb10bfa75005cdf5f8766171d3e8/Source/MLX), com Numerics 1.1.1 e uma descrição local do pacote que usa a biblioteca C acima. O teste usa `MLXArray`, `matmul` e `MLXFast.rmsNorm`. Não testa a distribuição completa do pacote ou o MLX Swift LM.
- No [motor de 52 camadas](../apple-native/README.md), Rust usa uma ABI C menor sobre o [MLX C++](https://github.com/ml-explore/mlx/tree/v0.32.5). Manter o grafo dentro dessa fronteira reduz as chamadas por token e evita acoplar a interface do Pilot a Swift. O laboratório reaproveita a distribuição binária do MLX instalada para MLX-LM. O executável não inicializa Python.

A tag 0.8.0 de MLX-C apontava para MLX 0.32.4 e não compilou contra 0.32.5 por falta de `window_size` no SDPA. Fixei o commit 3a68346, que já recebe esse argumento. Não havia `xcrun metal` neste Mac com Command Line Tools. A montagem usa o `mlx.metallib` pré-compilado no SDK. Na primeira tentativa do pacote Swift mínimo, o arquivo de CUDA duplicou a declaração de GPU. Excluí esse arquivo no destino Metal. As verificações não garantem compatibilidade de todos os símbolos em outras versões. O linker avisou sobre a versão mínima 26.2 da biblioteca no alvo de compilação 26.0. A execução foi em macOS 26.7.3.

## Repetir

Use o diretório de laboratório da [reprodução](../reproducao.md), com CMake disponível. Não reutilize uma árvore contendo outra versão do MLX-C.

```sh
export MLX_ROOT="$PWD/oenv/lib/python3.12/site-packages/mlx"
bash "$MAC/bindings/build.sh" bindings
bash "$MAC/bindings/official.sh" bindings
bindings/rust-smoke
bindings/swift-smoke
bindings/swift-official/.build/debug/Smoke
otool -L bindings/rust-smoke
```

Os [hashes locais](run-hashes.json) identificam os binários ensaiados. Assinatura local, SDK e caminhos de ligação podem mudar os hashes em outra compilação.
