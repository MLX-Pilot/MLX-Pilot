# Anexos e raciocínio no Chat e no Agent

O seletor de raciocínio mostra os níveis aceitos pela combinação de modelo e motor. A opção **Padrão** usa a configuração do modelo. O Qwen4-35B-A3B no Strata oferece Desligado, Baixo, Alto e Extra alto. A preferência acompanha o modelo entre o Chat e o Agent.

Em modelos com visão, use **+**, Ctrl+V no Windows, Cmd+V no macOS ou arraste os arquivos para o editor. Confira as prévias e remova os itens que quiser antes de enviar. É possível enviar uma imagem sem texto. Ao trocar de modelo, o editor conserva os anexos e explica a incompatibilidade quando a conversa precisa de outro destino.

- **Imagens** — PNG, JPEG e WebP. Cada arquivo tem limite de 8 MiB e 8 milhões de pixels.
- **Documentos** — TXT UTF-8, Markdown, CSV e PDF com texto selecionável. O PDF tem limite de 30 páginas. O daemon extrai até 24.000 bytes de texto por requisição. Para PDF escaneado, anexe uma captura da página.
- **Histórico** — Os arquivos ficam no perfil local, associados à conversa. A exportação textual indica a existência dos anexos. A limpeza remove arquivos sem referência após sete dias.
- **Agent** — Quando o modelo tem visão e aceita ferramentas junto com imagens, o Agent pode usar as duas capacidades no mesmo turno. As aprovações seguem a política da sessão. Modelos com visão e sem ferramentas podem responder diretamente quando essa opção é escolhida.
- **Strata** — Use **Ativar visão** para preparar o componente do Qwen4. A primeira ativação pode baixar o arquivo ou recarregar o modelo. O uso de VRAM aumenta com o componente visual, a resolução das imagens e o contexto.
- **llama.cpp e Ollama** — O llama.cpp precisa do GGUF e do projetor visual correspondente. O Ollama fornece a capacidade de visão pelo catálogo do próprio servidor.
- **Destinos remotos** — O transporte de anexos desta versão é local. Ao mudar de destino, mantenha os arquivos em uma conversa com um motor compatível.