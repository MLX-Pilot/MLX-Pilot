# Apresentação final do TCC · MLX Pilot

[English](README.md) · Português (Brasil)

Abra [index.html](index.html) no navegador. Para levar a apresentação para outro computador, copie ou extraia a pasta inteira e abra o HTML a partir dela. Os 18 slides, as fontes, as capturas, os 13 vídeos e os exemplos do caderno funcionam offline. Os links externos exigem conexão.

## Downloads

- [PDF](MLX-Pilot-TCC-final.pdf) com os 18 slides em formato estático.
- [PowerPoint](MLX-Pilot-TCC-final.pptx) com texto editável, notas do apresentador e 13 vídeos incorporados. Abra no PowerPoint para reproduzir no modo de apresentação.

## Modo de apresentação

| Tecla | Ação |
| --- | --- |
| ← / →, Page Up / Page Down | Voltar ou avançar |
| Espaço | Avançar quando o foco está na apresentação |
| Home / End | Primeiro ou último slide |
| G | Visão geral dos slides |
| N | Notas do apresentador |
| F | Tela cheia |
| ? | Ajuda |
| Esc | Fechar uma janela ou as notas |

Abra um vídeo pelo botão circular na captura. Os clipes têm legendas em português e uma descrição visual abaixo do player. Feche o vídeo para seguir. Em telas pequenas, role a página se necessário. Para uma cópia estática, use a impressão do navegador com gráficos de fundo.

Os slides 2 e 3 recapitulam a apresentação de outubro. Os slides 4 a 9 mostram as entregas de novembro. Os slides 10 a 12 mostram a versão de desenvolvimento do Studio e do Reading Notes. Os slides 13 e 14 mostram a conexão do GPT‑6.2 Sol ao Agente e uma consulta com ferramenta de leitura. Os slides 15 a 17 apresentam as versões distribuídas e os resultados de validação. No slide 9, a banca pode abrir os arquivos exportados pelo Studio. As notas indicam o contexto de cada gravação.

A demonstração reúne capturas de tela e gravações do projeto. Consulte [Fontes e créditos](FONTES-E-CREDITOS.md) para a origem dos materiais e o ambiente de cada teste.

## Demonstração com GPT‑6.2 Sol

Em 6 de dezembro, o teste com **GPT‑6.2 Sol · Alto** executou uma chamada a `list_dir` em modo somente leitura e identificou os arquivos PDF e PowerPoint da apresentação. Os vídeos mostram a seleção do modelo, o pedido, a resposta e o registro da chamada. [Seleção do modelo](index.html#slide-sol-alto-modelo) · [Consulta somente leitura](index.html#slide-sol-alto-ferramenta)

Para repetir ao vivo, use uma build de desenvolvimento que inclua a integração. Conecte a conta em **Agente → Configurações → Runtime & Políticas → Configurar plano ChatGPT**. Selecione **ChatGPT (assinatura)** como provedor e **GPT‑6.2 Sol · Alto** como modelo. Em uma sessão nova, peça que o Agente use `list_dir` para listar `docs/apresentacao-tcc` e identificar os formatos da apresentação.
