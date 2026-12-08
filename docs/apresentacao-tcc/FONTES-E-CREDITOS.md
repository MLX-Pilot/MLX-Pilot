# Fontes e créditos · MLX Pilot

A apresentação usa a `main` atualizada para `0ad984a`, as duas versões públicas do projeto e evidências dos recursos posteriores ainda em desenvolvimento. Os clipes são gravações da interface ou de testes do aplicativo. Os arquivos utilizados no HTML acompanham esta pasta.

## Gravações

| Arquivo | Origem e contexto |
| --- | --- |
| [03-studio-exportar.mp4](assets/03-studio-exportar.mp4) | Apresentação de outubro, projeto editorial preparado separadamente do caderno do Reading Notes. Edição e exportação reais no Studio. |
| [workflow-demo.mp4](assets/workflow-demo.mp4) | `docs/media/workflow-demo.mp4`. Execução real de triagem e classificação de um chamado com Qwen 2.5 7B via Ollama no motor local. |
| [simulador-mac.mp4](assets/simulador-mac.mp4) | Captura de 6/12/2026 com a interface da `main` em Chromium e um daemon isolado a partir de `2e35efd`. Perfil simulado Mac Studio M4 Max, 64 GB. O indicador Degradado se refere à inferência desativada nesse ambiente. O cálculo de compatibilidade foi servido pelo daemon. |
| [navegacao-960.mp4](assets/navegacao-960.mp4) | Evidência de 22/11, teste de navegação e foco em 960 × 600 com dados de demonstração. |
| [agente-1280.mp4](assets/agente-1280.mp4) | Evidência de 22/11, janela 1280 × 900, Qwen 3 0.6B via Ollama e sessão reaberta. |
| [contas-de-canais.mp4](assets/contas-de-canais.mp4) | Evidência de 22/11, gerenciamento de uma conta e entrega a um receptor Mattermost local. O gate também exercitou os adaptadores de Telegram, Discord e Slack com respostas HTTP de teste. |
| [plugins-trecho.mp4](assets/plugins-trecho.mp4) | Evidência de 22/11, extração de 95,25 a 106,49 s do vídeo `plugins.mp4`. O teste usa daemon e plugin WASM reais com catálogo controlado. Mostra caderno, conflito, recuperação e exportação. |
| [galeria-templates.mp4](assets/galeria-templates.mp4) | Captura da Galeria de Modelos da versão de desenvolvimento local em ambiente de QA. Mostra seleção e prévias. A captura do projeto no Studio veio de uma execução separada com Qwen 2.5 7B via Ollama. |
| [sol-alto-modelo.mp4](assets/sol-alto-modelo.mp4) · [Captura da interface](assets/sol-alto-modelo.png) | Build local de desenvolvimento em 6/12/2026. Clipe de 9,68 s com dois trechos. Mostra o provedor **ChatGPT (assinatura)** e a escolha de **GPT‑6.2 Sol · Alto** no Agente. |
| [sol-alto-ferramenta.mp4](assets/sol-alto-ferramenta.mp4) · [Captura da sessão](assets/sol-alto-ferramenta.png) | Mesma build local. Clipe de 13,44 s com recorte da conversa e trecho de auditoria. Mostra o pedido, a resposta com os nomes dos arquivos e o registro de `list_dir`. |
| [macos-arm64.mp4](assets/macos-arm64.mp4) | Evidência de 22/11, janela nativa em Mac Mini e resposta local. |
| [linux-arm64-trecho.mp4](assets/linux-arm64-trecho.mp4) | Evidência de 22/11, extração de 85,4 a 93,53 s de `linux-arm64.mp4`. Ubuntu ARM64 em VM, aplicativo instalado e Ollama local. |
| [windows-011.mp4](assets/windows-011.mp4) | Pacote oficial `MLX-Pilot-0.1.1-testes.zip`, arquivo `ci/windows/_temp/runtime-reopen.mp4`. Trechos de 10,60 a 15,20 s, 159,80 a 162,40 s e 170,80 a 178,40 s, com cortes de espera, sem aceleração. Tempos de prontidão e respostas do chat vêm de `ci/windows/_temp/runtime-reopen/report.json`. |

A captura da capa e as capturas da retrospectiva vieram do material de outubro. A cena de jardim dentro do Studio é uma ilustração do projeto editorial. As capturas de agente, navegação, canais, workflows, simulador e plataformas vieram das respectivas gravações, do mesmo ambiente de teste ou da gravação de Ubuntu x86_64 da evidência de novembro. A captura de Windows e os relatórios da 0.1.1 vieram do pacote público de testes. As legendas descrevem as ações visuais dos clipes, que não têm áudio.

## Teste com GPT‑6.2 Sol

O teste de 6/12/2026 usou uma build local em desenvolvimento com uma conta ChatGPT autorizada. O Agente chamou `gpt-6.2-sol` com esforço de raciocínio `high`. O teste limitou as ferramentas a `list_dir` e conferiu no registro que houve uma chamada em modo somente leitura para consultar `docs/apresentacao-tcc`. Os vídeos foram capturados com Playwright, usando a interface real do aplicativo e o daemon local. Os trechos preservam a velocidade da captura. [Documentação oficial de Entrar com ChatGPT](https://developers.openai.com/siwc/token-sharing-open-source)

## Documentos e testes

- [Apresentação anterior e roteiro de outubro](https://github.com/MLX-Pilot/MLX-Pilot/tree/0ad984a/docs/apresentacao-plugins)
- [Motor de workflows e demonstração](https://github.com/MLX-Pilot/MLX-Pilot/blob/0ad984a/docs/workflows.md) · [PR #67](https://github.com/MLX-Pilot/MLX-Pilot/pull/67)
- [Simulador de Macs Apple Silicon](https://github.com/MLX-Pilot/MLX-Pilot/pull/69)
- [Relatório e gravações de 22/11](https://github.com/MLX-Pilot/MLX-Pilot/tree/0ad984a/docs/release-gate/evidence/2026-11-22) · [PR #72](https://github.com/MLX-Pilot/MLX-Pilot/pull/72)
- [Publicação v0.1.0](https://github.com/MLX-Pilot/MLX-Pilot/releases/tag/v0.1.0) · [CI do instalador Windows](https://github.com/MLX-Pilot/MLX-Pilot/actions/runs/45022527391)
- [Publicação v0.1.1 com o pacote de testes](https://github.com/MLX-Pilot/MLX-Pilot/releases/tag/v0.1.1) · [PR #73](https://github.com/MLX-Pilot/MLX-Pilot/pull/73)
- [RFC de provedores de inferência WASM](https://github.com/MLX-Pilot/MLX-Pilot/blob/0ad984a/docs/provider-plugin-abi.md)
- Galeria de Modelos, composição e caderno editorial. Capturas e relatório do checkout local `semester-release`, em `output/playwright/slide-model-qa/templates-editorial/qwen2.5-7b-instruct/`, `output/playwright/viewport-check/`, `output/playwright/viewport-editorial-review/` e `output/playwright/reading-notes-layout/`. A pasta do Reading Notes contém o export `caderno-open-library.html`, gerado com os metadados de cinco obras retornadas para “urban gardening”.
- Caderno exportado no teste de 22/11. As cópias [HTML](assets/docs/caderno.html), [PDF](assets/docs/caderno.pdf) e [PPTX](assets/docs/caderno.pptx) são os arquivos produzidos no teste do navegador, preservados como evidência.
- Fontes e identidade. A fonte [Outfit](assets/fonts/outfit-variable-OFL.txt) e a marca vieram do pacote da apresentação original e acompanham o HTML.

## Equipe

[Kaike-Vitorino](https://github.com/Kaike-Vitorino), [GabrielSalustiano](https://github.com/GabrielSalustiano), [gabriellima-4](https://github.com/gabriellima-4), [PETROMYZONMONSTER](https://github.com/PETROMYZONMONSTER), [MarcellinhoHM](https://github.com/MarcellinhoHM) e [RamLi06](https://github.com/RamLi06).
