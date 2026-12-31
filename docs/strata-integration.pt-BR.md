# Inferência gerenciada com Strata

[English](strata-integration.md) · [Benchmark CUDA independente](integration/rtx5070-synthetic.pt-BR.md) · [Histórico de prefill](integration/rtx5070-prefill.pt-BR.md)

## Arquitetura

O daemon Rust do MLX Pilot controla o Strata como processo opcional. A interface Tauri usa a API local existente. O daemon registra o Strata em `ModelProvider`, acessa os arquivos do catálogo, adapta respostas de Chat Completions e SSE aos contratos de chat e encaminha IDs com prefixo `strata::` ao motor. O Agente usa o mesmo provedor para inferência com ferramentas. O Pilot controla contexto, histórico de sessão, execução de ferramentas e alternativas em caso de falha.

[Contrato](../crates/core/src/lib.rs) · [Adaptador e roteamento](../crates/daemon/src/strata.rs) · [Arquitetura do agente](agent_architecture.pt-BR.md)

O Strata compila executáveis C++20 específicos por modelo com CMake, para CUDA, HIP, Metal e SYCL experimental. O Control em Python cuida da detecção de hardware, obtenção de componentes, perfis, HTTP e supervisão. O motor carrega tensores, realiza os cálculos e administra cache e distribuição dos especialistas, KV e drafting. Os [alvos examinados](https://github.com/Niko1221/Strata/blob/v0.2.37/engine/CMakeLists.txt) expõem interfaces internas e executáveis. Não identificamos SDK Rust público versionado nem ABI C para incorporar a inferência.

| Opção | Decisão |
| --- | --- |
| Vincular diretamente o motor | Descartada. Exigiria interfaces privadas, distribuição das ferramentas nativas e compartilhamento do processo em caso de falha na GPU. |
| Controlar um processo do Strata | Adotada. O Control prepara o motor e o daemon controla processo, credenciais e adaptador. Há um processo Python separado e comunicação HTTP. |
| Conectar uma instância externa | Adiada. Permite operação independente, mas deixa a verificação dos pacotes e o ciclo de vida fora do Pilot. |

## Versões e verificações

O Windows x64 usa [v0.2.37](https://github.com/Niko1221/Strata/releases/tag/v0.2.37), Control 0.1.89 e catálogo assinado correspondente. Linux x64 e macOS ARM64 usam [v0.2.32](https://github.com/Niko1221/Strata/releases/tag/v0.2.32) e Control 0.1.82. A estimativa de memória do Metal considera o executor 0.1.81. O pacote para Mac deve informar o commit `99c01cf004ee0a05b36e8a26722b5b5bb1c3888c`.

| Arquivo do Control | Bytes | SHA-256 |
| --- | ---: | --- |
| `strata-control-0.1.89-windows-x86_64.zip` | 64.031.496 | `602ee382f29b16cde739b5c5712222337a727c2994481b2fdb2a993a894f128a` |
| `strata-control-0.1.82-linux-x86_64.tar.gz` | 96.800.748 | `3a10b3950841a2cee7ac68306800225d0998bb2e80418929f0db58f047f2b3fa` |
| `strata-control-0.1.82-macos-arm64.tar.gz` | 43.972.019 | `74275599041b377ea519690dbffa21db7af752bc23e0f4a12238e056403adf71` |

Antes da extração, o daemon [confere tamanho e SHA-256](../crates/daemon/src/strata_runtime/release.rs), caminhos e tipos de arquivo. Preserva links Unix relativos seguros e prepara o Control no sistema de arquivos de destino. Verifica VERSION, interpretador Python e pontos de entrada. No Windows e Linux, confere componente, versão e plataforma em BUNDLE.json. No macOS usa COMMIT.

O daemon também verifica o catálogo e a [assinatura separada](https://github.com/Niko1221/Strata/releases/download/v0.2.37/strata-feed.json.sig). O Control autentica a assinatura antes de resolver URLs. Na RTX 5070 com driver compatível, o catálogo escolhe `strata-q4-lite-0.1.89-windows-x86_64-cuda-cuda13.tar.gz` para o Qwen4, incluindo `strata.exe`. O instalador preserva o PATH global e delega a obtenção do motor e dos modelos ao daemon. [Verificação do Strata](https://github.com/Niko1221/Strata/blob/v0.2.37/docs/SAFETY.md)

**A atualização é manual.** O Pilot instala apenas a versão fixada para a plataforma. No Windows, deixe `control-v0.2.37`, `feed-v0.2.37` e `components-v0.2.37` sob controle do daemon. Versões anteriores permanecem separadas. Dispense `strata update`. Para atualizar, revise a versão, confira pacotes, catálogo, assinatura e motor, atualize constantes e testes juntos e valide o daemon em pasta isolada. Repita a calibração antes de aplicar recomendações. Confira a versão em `GET /runtime/strata`.

O aviso MIT acompanha o Control portátil. Os pacotes preservam o Python, metadados das dependências e avisos dos componentes nativos. Cada modelo tem sua própria licença. [Atribuição](third-party/strata.md) · [Licença MIT](third-party/Strata-LICENSE.txt)

## Contrato do motor e dos modelos

Instale o Strata em Configurações e selecione um modelo compatível na lista de instalados, na pasta local ou nos downloads do Hugging Face. A análise somente leitura `strata models import PATH --plan --output json` examina metadados GGUF, estrutura nativa, partes ausentes e quantizações incompatíveis. A partida confirma versão, hardware e modelo. O catálogo mantém os pesos no local original. O Strata grava dados preparados e perfis em pasta privada. Alguns formatos exigem auxiliares e novos arquivos. [CLI](https://github.com/Niko1221/Strata/blob/v0.2.37/docs/TERMINAL.md)

O Control usa `setup.py --yes --no-start --no-browser`. O daemon executa `strata.py serve` com o Python empacotado, verifica o arquivo de prontidão e consulta o modelo com autenticação. O serviço escuta em porta local transitória. A chave fica na memória do daemon. O modo offline desativa imagens remotas e subprocessos MCP ou de ferramentas. O botão de parada cancela instalação ou preparação, pede o descarregamento e recolhe o processo. Uma falha permite nova tentativa explícita. Cada execução guarda stdout e stderr separadamente. Os logs de preparação acompanham o perfil.

O [lançador](../crates/daemon/src/strata_runtime/control_launcher.py) fica fora do pacote verificado, recusa fontes alternativas do catálogo e resolve URLs relativas da versão correta após a verificação. No Windows suprime as janelas de console dos subprocessos.

| API do Strata | Uso |
| --- | --- |
| GET /health, /v1/models e /v1/models/{id} | Saúde, identidade e capacidades do modelo. |
| POST /v1/chat/completions | Chat, resultados de ferramentas, trechos de resposta e raciocínio, uso e motivo de término. |
| GET /props, /status, /slots, /metrics e /metrics/prometheus | Diagnóstico e slots ativos. O daemon expõe as métricas JSON disponíveis. |
| POST /v1/load e /v1/unload | Controle do modelo. O daemon usa unload ao encerrar. |
| POST /v1/responses e /v1/messages | Alternativas disponíveis no Strata. O adaptador do Pilot usa Chat Completions. |

Em [rotas do daemon](../crates/daemon/src/lib.rs), use GET em `/runtime/strata`, `/runtime/strata/metrics` e `/runtime/strata/capabilities` e POST nos sufixos `/install`, `/start` e `/stop` de `/runtime/strata`. Os formatos de /models, /chat, /chat/stream e /agent permanecem os mesmos.

### Raciocínio no Chat

O [Qwen4](https://huggingface.co/Qwen/Qwen4-35B-A3B) usa `high` por padrão. Selecione `off`, `low`, `high` ou `xhigh` em `options.reasoning_effort` por mensagem. O template também aceita uma opção booleana para respostas diretas. O fluxo separa `thinking_delta` e `answer_delta`. O teste de hardware desliga o raciocínio.

## Qwen4-35B-A3B no Windows x64 com v0.2.37

Compact e Balanced v3 mantêm os nomes de v2. O Control aceita ambas as gerações, portanto atualizar o motor preserva os pesos existentes. Os modelos v3 ocupam 15.262.613.504 e 24.869.666.816 bytes. Compact v3 com PLE-Q4 totaliza 26.782.839.792 bytes antes do tokenizador e da preparação. Mantenha o tokenizador junto ao pacote e confira os [hashes](https://github.com/Niko1221/Strata/blob/v0.2.37/terminal/strata_control/qwen4_family.py#L1532-L1555).

As [estimativas do Strata v0.2.32](https://github.com/Niko1221/Strata/releases/tag/v0.2.32) para as [quantizações ISTA-DASLab](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF/tree/fb2076cf859b596140ca665b2f51b4d5ed91568d) usam GB decimais. O download padrão considera modelo, tabela Q8_0 e leitor de imagens. Q3_K inclui a camada MTP. Reserve espaço extra para preparação e contexto.

| Variante | Modelo | Download padrão | RAM + memória gráfica | VRAM sugerida |
| --- | ---: | ---: | ---: | ---: |
| `GSQ-RCO-Q3_K_XXS` | 14,46 GB | 37,1 GB | 36,2 GB | 16 GB |
| `GSQ-RCO-Q3_K` | 16,61 GB | 39,3 GB | 38,4 GB | 16–24 GB |
| `GSQ-RCO-Q3_K_XL` | 18,77 GB | 41,4 GB | 40,5 GB | 24 GB |
| `GSQ-RCO-Q4_K_S` | 20,92 GB | 43,6 GB | 42,7 GB | 24 GB ou mais |

O Strata também testou placas de 12 GB com parte dos especialistas na RAM. Uso intenso pode exigir cerca de 64 GB de RAM. A [tabela PLE](https://huggingface.co/ISTA-DASLab/Qwen4-35B-A3B-GSQ-RCO-GGUF) ocupa 21,76 GB em Q8_0 ou 40,96 GB em BF16. BF16 acrescenta cerca de 19,2 GB em instalação nova. Se mantiver Q8_0, reserve 40,96 GB para a segunda tabela.

### Seleção local

1. Preserve o nome da primeira parte, como `Qwen4-35B-A3B-GSQ-RCO-Q3_K_XXS-00001-of-00002.gguf`, e mantenha `Qwen4-35B-A3B-ngram-Q8_0.gguf` ao lado. Para BF16, use `Qwen4-35B-A3B-ngram-BF16.gguf` em uma pasta sem a tabela Q8, que tem preferência.
2. Para imagens, inclua `mmproj-Qwen4-35B-A3B-BF16.gguf` ou `mmproj-BF16.gguf`. O pacote Vision nativo atende modelos .strata.
3. Selecione a primeira parte e escolha Strata. A prévia usa `strata scan --verify size` e a partida exige `strata scan --verify sha`. A varredura pode ler outros modelos reconhecidos na pasta. Separe arquivos alheios ao modelo.
4. Confira variante, contexto, PLE e [drafting](strata-drafting.pt-BR.md) em `GET /runtime/strata`.

### Plataformas e calibração

No Apple Silicon, o Pilot converte o cache inicial automático do Metal em orçamento de bytes no perfil temporário para GGUF do Qwen4 com ranking. A janela Metal escolhe a arena. Consulte `launch_profile.metal_expert_cache`, `launch_profile.metal_observed` e os [comandos de validação M4](strata-metal-cache.pt-BR.md).

CUDA, HIP, SYCL e Metal usam o motor principal do pacote strata-q4-lite. Em perfis descartáveis GSQ-RCO-Q3_K no Windows CUDA, o daemon usa `STRATA_PREFILL_LAYER_MAJOR=0` após falha de memória em pedido longo. A medida vale para referências, calibração e uso normal. Preserva perfis salvos e outras variantes.

A [calibração](../crates/daemon/src/engines/tuning.rs) usa o executável oficial em 4.096 tokens e varia prefill, reserva da GPU, participação da CPU, PCIe, fetch de especialistas, W8A8 e profundidade e confiança do MTP. A aplicação é manual. Compilar módulo CUDA é uma opção separada. A variável `STRATA_PCIE_FAST_LINK=1` ativa a heurística de conexão rápida. O parâmetro explícito `--pcie-frac` tem prioridade. Mantenha essa escolha durante a série.

### Medições publicadas pelo Strata

Em [v0.2.37](https://github.com/Niko1221/Strata/releases/tag/v0.2.37) a CLI com Compact v3 e PLE-Q8_0 na RTX 5070 de 12 GB passou de 223,4 para 1.431,2 tok/s no prefill e de 47,2 para 111,5 na geração. Meça Q3_K em separado com entradas, cache e geração idênticos.

Em [v0.2.32](https://github.com/Niko1221/Strata/releases/tag/v0.2.32), a RTX 5090 registrou 756 tok/s de geração em Q3_K_XXS preliminar e 10.759 de prefill em Q4_K_S com entrada de 16K. Com Compact v3 na RTX 5070 em 4K, a troca de motor levou o prefill de 510 para 3.287 e a geração de 31,9 para 159,8 tok/s. Na Radeon AI PRO R9700 com GSQ-RCO IQ3_S e MTP após 16K, a geração passou de 109,6 para 150,5 tok/s. Em 64 conversas, o agregado passou de 183 para 597. Na RX 6700 XT com IQ2_S e 1K, de 68,4 para 89,7. Em 5.760 tokens, a concordância top-1 de Compact com BF16 subiu de 89,3% na v2 para 94,6% na v3.

## Validação de hardware

Use drivers compatíveis com CUDA 13 ou Control ARM64 no Mac mini M4 com espaço para preparação Metal. Comece em 4K. Confira identidade, resposta curta determinística, SSE, cancelamento e encerramento normal. Mantenha entradas, limites, contexto, temperatura e pesos comparáveis. Cronometre o primeiro conteúdo e use tempos nativos de prefill e decode. Registre hash, contexto, driver, RAM, VRAM e estado inicial do cache.

Inicie o Pilot com o modelo visível no catálogo e teste o daemon local.

```sh
node scripts/strata-hardware-smoke.mjs --daemon http://127.0.0.1:11435 --model qwen4-35b-a3b/Qwen4-35B-A3B-Compact.strata --context 4096 --repeats 3 --max-tokens 64
```

Repita com `--context` 8192, 16384 ou 32768 e `--prompt-file` correspondente. Pare o modelo entre sessões. Para `--compare`, indique o ID qualificado do outro motor e configure contexto e geração iguais.

### Resultados históricos na RTX 5070

O Pilot usou 12 GB de VRAM, 32 GB de RAM, CUDA 13 Q4-lite 0.1.77, Compact v2 com PLE-Q4, um slot e 4.096 tokens. O Control 0.1.78 veio da v0.2.29. A instalação levou 32,6 s e a primeira partida com preparação e validação levou 174,2 s. Houve um aquecimento e três medições sob carga concorrente do desktop.

O modelo e a tabela ocuparam 23.009.555.440 bytes antes do tokenizador e metadados. O [snapshot Apache-2.0](https://huggingface.co/strata-engine/Qwen4-35B-A3B-Strata/tree/7075570aadec5c33168c9295521d032bc2b83c48) tinha hashes `57bd0ebba1813cbbc0677803fe63ea35a09bb6131273da765a8a2dde979a4829` e `2d98fe1c307fa80497dfc5e10ac47afddee0154a210f420431fe51831cda2c60` para pesos e PLE. [Outras medições](strata-performance-rtx5070.pt-BR.md)

| Métrica do cliente | P50 | P95 | P99 |
| --- | ---: | ---: | ---: |
| Primeira saída | 413 ms | 445 ms | 445 ms |
| Resposta completa | 5.312 ms | 7.062 ms | 7.062 ms |

A geração aquecida derivada das respostas de 64 tokens variou de 9,52 a 13,08 tok/s. O teste cobriu chat sem streaming, cancelamento da preparação, desconexão seguida de nova solicitação, ferramentas e parada. Os percentis descrevem apenas três amostras. Após a correção do console, outra partida levou 59,7 s, devolveu PING em 2,1 s e encerrou os dois serviços de teste. Em 193 observações não apareceu janela de teste visível.

## Estado da validação

Os testes de inferência e ciclo de vida desta seção referem-se à v0.2.29. A conferência da v0.2.37 abrangeu integridade, estrutura, catálogo assinado, argumentos Windows e tamanhos dos arquivos Q3_K. Valide a inferência de cada máquina separadamente.

O teste nativo reutilizou os pesos verificados, e a interface salvou preferências por modelo. Compartilhar com Ollama depende dos formatos compatíveis. O cliente suporta chamadas de ferramentas e pedidos de objeto JSON. Valide visão, esquemas JSON arbitrários, outros contextos e carga prolongada em testes separados. Instalação e preparação são canceláveis. É possível repetir a partida após falha. Reinício automático com espera exponencial, escolha manual de acelerador e conexão externa permanecem pendentes.

Consulte o [gerenciamento do motor](../crates/daemon/src/strata_runtime.rs), [adaptador](../crates/daemon/src/strata.rs), [interface](../apps/desktop-ui/ui/app.js), [teste de hardware](../scripts/strata-hardware-smoke.mjs) e [teste de contrato](../scripts/tests/strata-daemon.test.mjs).
