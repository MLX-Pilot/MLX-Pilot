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

## Imagens e ferramentas no Agent

No Strata com ferramentas, o Agent envia as imagens na ordem dos anexos e depois a instrução de texto. Se faltar uma chamada e a nova tentativa estiver habilitada, o Agent reapresenta o pedido com os anexos e descarta a resposta provisória. A ferramenta continua sujeita à autorização. Para conferir uma transcrição, compare o valor com a imagem e o resultado da ferramenta.

No Strata com raciocínio **Off**, o Agent exige uma chamada real de `read_file` quando reconhece um pedido direto de leitura de um arquivo do workspace, como “Leia o arquivo `notas.txt` e confira os números na imagem”. Aguarda a leitura antes de exibir a resposta. Se o modelo omitir a chamada, pedir outro caminho ou a leitura falhar, o Agent informa o erro. As permissões e a aprovação continuam valendo.

A verificação usa o pedido original em português ou inglês. Anexos e histórico não ativam a exigência. Para nomes com espaços, use aspas ou crases. Pedidos ambíguos, múltiplos arquivos, nomes deduzidos pela imagem e fases internas do planejamento continuam dependendo da seleção de ferramentas pelo modelo. Confira o evento de leitura para cada arquivo.

Para tarefas longas, veja [planejamento por etapas e limites de contexto](ooda-runtime.md#continuidade-entre-etapas).

## Qwen4 Compact com visão no Windows

Se o motor CUDA encerrar durante a carga por falha ao fixar a RAM dos especialistas, o Strata gerenciado tenta iniciar uma única vez com até 3,5 GiB de VRAM e 2 GiB de RAM para os especialistas. Esses limites cobrem apenas essa parte do modelo. O motor pode buscar pesos no disco, o que aumenta a latência. O contexto solicitado e a visão precisam ser confirmados antes de liberar o chat.

A recuperação usa um perfil temporário, respeita configurações manuais e não repete mensagens ou chamadas de ferramentas. O campo `launch_profile.expert_budget` de `GET /runtime/strata` identifica a recuperação. O perfil usa uma chave própria para benchmarks de drafting. Uma nova inicialização começa com a configuração normal.
