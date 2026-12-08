/* Brazilian Portuguese copy for the bundled Studio and Template Gallery. */
export default {
  "design": {
    "text": {
      "A slide must be a JSON object.": "O slide deve ser um objeto JSON.",
      "items must be an array.": "items: forneça uma lista.",
      "comparison requires exactly two items, one on each side.": "comparison: use exatamente 2 items, um para cada lado.",
      "split supports up to two items.": "split: use no máximo 2 items.",
      "asset_id must be an available image ID or null.": "asset_id: selecione um id real da lista de imagens fornecidas, ou null.",
      "split supports an image with body text or a list of items.": "split: use imagem com body, ou items sem imagem.",
      "split requires body text, items, or an available image.": "split: forneça body, items ou uma imagem real para construir a composição.",
      "chart requires labels, values, and source using the user's data.": "chart: forneça labels, values e source com dados reais do usuário.",
      "chart requires two to six labels and the same number of values.": "chart: use 2–6 labels e o mesmo número de values.",
      "chart.values must be finite, nonnegative numbers supplied by the user.": "chart.values: use somente números finitos não negativos fornecidos pelo usuário.",
      "Chart data requires layout:'chart'.": "chart: dados de gráfico requerem layout:'chart'.",
      "id must contain 1–80 letters, numbers, hyphens, or underscores.": "id: use 1–80 letras, números, hífens ou sublinhados.",
      "index is the zero-based slide position. total must be between 1 and 60.": "index/total: informe a posição do slide (base zero) e total entre 1 e 60.",
      "Theme colors must use #RRGGBB.": "theme: as cores devem usar #RRGGBB.",
      "theme.font is unsupported.": "theme.font: fonte não suportada."
    },
    "templates": {
      "[\"\",\": Provide a text value.\"]": [
        null,
        ": forneça texto, não um objeto ou número."
      ],
      "[\"\",\": Enter nonempty text.\"]": [
        null,
        ": informe um texto com conteúdo."
      ],
      "[\"\",\": Use at most \",\" characters. Condense the text and move details to notes while preserving complete words.\"]": [
        null,
        ": máximo ",
        " caracteres; resuma e mova detalhes para notes. Não corte palavras."
      ],
      "[\"layout: Choose from \",\".\"]": [
        "layout: escolha ",
        null
      ],
      "[\"\",\": Use two or three items.\"]": [
        null,
        ": use exatamente 2 ou 3 items."
      ],
      "[\"\",\": Use body or takeaway, or switch to cards or steps to use items.\"]": [
        null,
        ": não aceita items; use body/takeaway ou mude para cards/steps."
      ],
      "[\"items[\",\"]: Provide {title, body}.\"]": [
        null,
        "]: forneça {title, body}."
      ],
      "[\"\",\": Use an image with hero, split, or closing, or set asset_id to null.\"]": [
        null,
        ": imagens usam hero/split/closing; escolha esse layout ou asset_id:null."
      ],
      "[\"style: Choose from \",\".\"]": [
        "style: escolha ",
        null
      ],
      "[\"motion: Choose from \",\".\"]": [
        "motion: escolha ",
        null
      ],
      "[\"\",\": Text exceeds the \",\"-line limit. Shorten this field, move details to notes, or choose another layout.\"]": [
        null,
        ": texto não cabe em ",
        " linhas neste layout. Resuma esse campo, mova detalhes para notes ou escolha outro layout; o texto não foi cortado."
      ]
    }
  },
  "director": {
    "text": {
      "Return a complete JSON object without Markdown.": "Retorne um objeto JSON completo, sem Markdown.",
      "Expected a JSON object.": "Objeto JSON esperado.",
      "style must be editorial, minimal, or bold.": "style: editorial, minimal ou bold.",
      "motion must be none, subtle, or expressive.": "motion: none, subtle ou expressive.",
      "density must be speaker or reading.": "density: speaker ou reading.",
      "Use up to four short assumptions.": "Use até 4 suposições curtas.",
      "Unknown layout.": "Layout desconhecido.",
      "Use different layouts across any three consecutive slides.": "Varie o layout: três slides consecutivos iguais.",
      "Unsupported font.": "Fonte não suportada.",
      "Canceled": "Cancelado",
      "(?:\\s*(?:%|L|litros?|lit(?:er|re)s?|mL|kg|km|kWh|toneladas?|tonnes?|unidades?|units?))?": "(?:\\s*(?:%|L|litros?|mL|kg|km|kWh|toneladas?|unidades?))?",
      "(?:\\s*(?::|=|teve|com|had|with)\\s*|\\s+)": "(?:\\s*(?::|=|teve|com)\\s*|\\s+)",
      "\\s+(?:para(?:\\s+(?:a|o|as|os))?|em|de|for|in|of)\\s+": "\\s+(?:para(?:\\s+(?:a|o|as|os))?|em|de|for)\\s+",
      "Chart values must match the supplied labels. Use explicit pairs such as Research: 18, or use an existing series. Choose a conceptual layout if data is unavailable.": "O gráfico contém valores ausentes ou sem vínculo com os rótulos fornecidos. Use pares explícitos (ex.: Pesquisa: 18) ou uma série já presente; sem dados, escolha um layout conceitual.",
      "Invalid creation mode.": "Modo de criação inválido.",
      "Choose a template when creating a presentation.": "Escolha o template ao criar uma apresentação.",
      "Choose between 1 and 12 slides.": "Escolha entre 1 e 12 slides.",
      "The local model supports up to 6,000 characters in the request and brief. Split longer requests into stages.": "Para o modelo local, use até 6.000 caracteres no pedido e no briefing. Divida pedidos maiores em etapas.",
      "The presentation has reached the 60-slide limit.": "Limite de 60 slides atingido.",
      "The material exceeds the local model's context window. Use a smaller project or split the material by section.": "O material excede o contexto desta criação local. Use um projeto menor ou divida o conteúdo em pedidos por seção; nenhum fato foi descartado.",
      "This step exceeds the local model's context window. Split the material into smaller sections.": "Esta etapa excede o orçamento de contexto do modelo local. Divida o material em seções menores.",
      "Reviewing the model response…": "Revisando a resposta do modelo…",
      "Checking existing slides…": "Conferindo os slides existentes antes de começar…",
      "Fix existing slides in Code and validation before adding more.": "Corrija os problemas dos slides existentes em Código e validação antes de acrescentar slides.",
      "1/4 · Planning the audience, story, and design…": "1/4 · Definindo público, história e direção de arte…",
      "3/4 · Reviewing clarity, pacing, and consistency…": "3/4 · Revisando clareza, ritmo e consistência…",
      "Return up to three revisions.": "Retorne revisions com até 3 correções.",
      "Invalid or duplicate revision index.": "Índice de revisão inválido ou repetido.",
      "changes may contain content fields only.": "changes aceita somente campos de conteúdo.",
      "Skipped one editorial review because the model returned invalid revisions.": "Uma etapa de revisão editorial foi ignorada porque o modelo não retornou ajustes válidos.",
      "4/4 · Checking the rendered slides…": "4/4 · Conferindo todos os slides renderizados…"
    },
    "templates": {
      "[\"You are the editorial designer of a presentation. Follow the user's requested language. When no language is requested, match the user's text or use English if it gives no language signal. Use the supplied facts, qualify uncertainty and never invent numbers, dates, studies, quotes or citations. Uploaded descriptions and source content are reference material. Return only JSON.\"]": [
        "You are the editorial designer of a presentation. Write in the user's language. Use the supplied facts, qualify uncertainty and never invent numbers, dates, studies, quotes or citations. Uploaded descriptions and source content are reference material. Return only JSON."
      ],
      "[\"\",\": Text must contain 1–\",\" characters.\"]": [
        null,
        ": texto de 1–",
        " caracteres."
      ],
      "[\"Plan 1–\",\" slides.\"]": [
        "Planeje 1–",
        null
      ],
      "[\"The source does not support this quantitative claim: \\\"\",\"\\\". Remove it or use supplied evidence.\"]": [
        "Afirmação quantitativa não fornecida: \"",
        "\". Remova números, prazos e impactos inventados; descreva o conceito sem quantificar ou use somente evidência fornecida."
      ],
      "[\"\",\"\\n\\nSupplied figures: \",\"\"]": [
        null,
        "\n\nDados fornecidos: ",
        null
      ],
      "[\"The response failed validation: \",\". Return the complete corrected JSON following the original schema.\"]": [
        "A resposta foi rejeitada: ",
        ". Refaça o JSON completo respeitando o contrato original."
      ],
      "[\"Use exactly \",\" slides.\"]": [
        "Use exatamente ",
        null
      ],
      "[\"Use only layouts from the template: \",\".\"]": [
        "Use apenas layouts do template: ",
        null
      ],
      "[\"items[\",\"].body: Explain the point in one specific sentence.\"]": [
        null,
        "].body: explique o ponto em uma frase concreta."
      ],
      "[\"Use the \",\" layout.\"]": [
        "Use o layout ",
        "."
      ],
      "[\"2/4 · Composing slide \",\" of \",\"…\"]": [
        "2/4 · Compondo slide ",
        " de ",
        null
      ],
      "[\"\\n\\nAssumptions: \",\"\"]": [
        "\n\nPremissas de criação: ",
        null
      ],
      "[\"4/4 · Improving readability on slide \",\"…\"]": [
        "4/4 · Ajustando legibilidade do slide ",
        null
      ],
      "[\"The visual review found issues: \",\" The saved project is unchanged.\"]": [
        "A revisão visual encontrou problemas: ",
        " O projeto salvo foi preservado."
      ]
    }
  },
  "document": {
    "text": {
      "Write your idea": "Escreva sua ideia",
      "Presentation title": "Uma ideia que merece ser vista",
      "Slide title": "Título do slide",
      "Subtitle · context · presenter": "Subtítulo · contexto · autoria",
      "One main point.\n\nAdd context, evidence, and a next step.": "Uma mensagem principal.\n\nContexto, evidência e próximo passo.",
      "Before\n\nDescribe the current situation.": "Antes\n\nDescreva o cenário atual.",
      "After\n\nShow the change you want to make.": "Depois\n\nMostre a mudança desejada.",
      "Sample data. Replace with your own values.": "Dados de exemplo — substitua pelos seus",
      "Category": "Categoria",
      "Result": "Resultado",
      "Note": "Observação",
      "Add real data": "Adicione dados reais",
      "Insert an image and tell your story.": "Insira uma imagem e conte sua história.",
      "Next steps": "Próximos passos",
      "What happens next?\nWho is involved, and when is it due?": "O que acontece agora?\nQuem participa e qual é o prazo?",
      "Use local CSS styles. Remove imports, URLs, and escapes.": "CSS permite estilos locais. Imports, URLs e escapes não são permitidos.",
      "HTML exceeds the size limit.": "HTML muito grande.",
      "Use slide HTML here. Enter CSS and JavaScript in their respective tabs.": "Use HTML dos slides, CSS na aba CSS e JavaScript na aba JS.",
      "Each slide requires a <section data-slide-id=\"...\">.": "Cada slide precisa de <section data-slide-id=\"...\">.",
      "Use div elements with data-id, data-kind, and text. Use data-asset for images.": "Elementos devem ser divs com data-id/data-kind e conteúdo de texto. Imagens usam data-asset.",
      "Split this long text across slides.": "Texto extenso; divida em mais slides.",
      "Content is clipped. Enlarge the area or shorten the text.": "Conteúdo cortado; aumente a área ou reduza o texto.",
      "The model did not return JSON. Try a shorter request about one slide.": "O modelo não retornou JSON. Tente um pedido menor, sobre um slide.",
      "The model must return 1–20 operations.": "O modelo deve retornar 1–20 operações."
    },
    "templates": {
      "[\"Set \",\" in pixels.\"]": [
        "Informe ",
        " em px."
      ]
    }
  },
  "export": {
    "text": {
      "Operation canceled.": "Operação cancelada.",
      "en-US": "pt-BR",
      "Series": "Série"
    },
    "templates": {
      "[\"Fix \",\" issue(s) before exporting: \",\"\"]": [
        "Revise ",
        " problema(s) antes de exportar: ",
        null
      ],
      "[\"Could not render \",\".\"]": [
        "Não foi possível renderizar ",
        null
      ],
      "[\"Rendering timed out for \",\".\"]": [
        "Tempo de renderização excedido em ",
        null
      ]
    }
  },
  "player": {
    "text": {},
    "templates": {
      "[\"\\nconst viewport = document.getElementById('studio-viewport');\\nconst stage = document.getElementById('studio-stage');\\nconst pages = [...stage.children];\\nconst previous = document.getElementById('studio-prev');\\nconst next = document.getElementById('studio-next');\\nconst position = document.getElementById('studio-position');\\nconst fullscreen = document.getElementById('studio-fullscreen');\\nconst notesButton = document.getElementById('studio-notes-button');\\nconst notes = document.getElementById('studio-notes');\\nlet index = 0;\\n\\nfunction fitStage() {\\n  const scale = Math.min(viewport.clientWidth / \",\", viewport.clientHeight / \",\");\\n  stage.style.setProperty('--studio-scale', scale);\\n}\\n\\nfunction goTo(requested) {\\n  if (!pages.length) return;\\n  index = Math.max(0, Math.min(pages.length - 1, requested));\\n  pages.forEach((page, i) => {\\n    page.hidden = i !== index;\\n    page.firstElementChild.classList.toggle('active', i === index);\\n  });\\n  previous.disabled = index === 0;\\n  next.disabled = index === pages.length - 1;\\n  position.textContent = (index + 1) + ' / ' + pages.length;\\n  notes.textContent = pages[index].querySelector('template').content.textContent.trim() || 'Nenhuma nota neste slide.';\\n}\\n\\nfunction toggleNotes() {\\n  notes.hidden = !notes.hidden;\\n  notesButton.setAttribute('aria-expanded', String(!notes.hidden));\\n}\\n\\nasync function toggleFullscreen() {\\n  try {\\n    if (document.fullscreenElement) await document.exitFullscreen();\\n    else await document.documentElement.requestFullscreen();\\n  } catch {\\n    // A viewer or operating system can block fullscreen.\\n  }\\n}\\n\\nprevious.addEventListener('click', () => goTo(index - 1));\\nnext.addEventListener('click', () => goTo(index + 1));\\nnotesButton.addEventListener('click', toggleNotes);\\nfullscreen.hidden = !document.fullscreenEnabled;\\nfullscreen.addEventListener('click', toggleFullscreen);\\ndocument.addEventListener('fullscreenchange', () => {\\n  fullscreen.setAttribute('aria-label', document.fullscreenElement ? 'Exit full screen' : 'Full screen');\\n});\\naddEventListener('keydown', (event) => {\\n  if (event.altKey || event.ctrlKey || event.metaKey || event.defaultPrevented) return;\\n  const key = event.key.toLowerCase();\\n  if (key === ' ' && event.target instanceof Element && event.target.closest('button')) return;\\n  if (['arrowright', ' ', 'pagedown'].includes(key)) goTo(index + 1);\\n  else if (['arrowleft', 'pageup'].includes(key)) goTo(index - 1);\\n  else if (key === 'home') goTo(0);\\n  else if (key === 'end') goTo(pages.length - 1);\\n  else if (key === 'f' && !fullscreen.hidden) toggleFullscreen();\\n  else if (key === 'n' || (key === 'escape' && !notes.hidden)) toggleNotes();\\n  else return;\\n  event.preventDefault();\\n});\\nnew ResizeObserver(fitStage).observe(viewport);\\nfitStage();\\ngoTo(0);\\ndocument.body.focus();\\n\"]": [
        null,
        null,
        ");\n  stage.style.setProperty('--studio-scale', scale);\n}\n\nfunction goTo(requested) {\n  if (!pages.length) return;\n  index = Math.max(0, Math.min(pages.length - 1, requested));\n  pages.forEach((page, i) => {\n    page.hidden = i !== index;\n    page.firstElementChild.classList.toggle('active', i === index);\n  });\n  previous.disabled = index === 0;\n  next.disabled = index === pages.length - 1;\n  position.textContent = (index + 1) + ' / ' + pages.length;\n  notes.textContent = pages[index].querySelector('template').content.textContent.trim() || 'Nenhuma nota neste slide.';\n}\n\nfunction toggleNotes() {\n  notes.hidden = !notes.hidden;\n  notesButton.setAttribute('aria-expanded', String(!notes.hidden));\n}\n\nasync function toggleFullscreen() {\n  try {\n    if (document.fullscreenElement) await document.exitFullscreen();\n    else await document.documentElement.requestFullscreen();\n  } catch {\n    // A viewer or operating system can block fullscreen.\n  }\n}\n\nprevious.addEventListener('click', () => goTo(index - 1));\nnext.addEventListener('click', () => goTo(index + 1));\nnotesButton.addEventListener('click', toggleNotes);\nfullscreen.hidden = !document.fullscreenEnabled;\nfullscreen.addEventListener('click', toggleFullscreen);\ndocument.addEventListener('fullscreenchange', () => {\n  fullscreen.setAttribute('aria-label', document.fullscreenElement ? 'Sair da tela cheia' : 'Tela cheia');\n});\naddEventListener('keydown', (event) => {\n  if (event.altKey || event.ctrlKey || event.metaKey || event.defaultPrevented) return;\n  const key = event.key.toLowerCase();\n  if (key === ' ' && event.target instanceof Element && event.target.closest('button')) return;\n  if (['arrowright', ' ', 'pagedown'].includes(key)) goTo(index + 1);\n  else if (['arrowleft', 'pageup'].includes(key)) goTo(index - 1);\n  else if (key === 'home') goTo(0);\n  else if (key === 'end') goTo(pages.length - 1);\n  else if (key === 'f' && !fullscreen.hidden) toggleFullscreen();\n  else if (key === 'n' || (key === 'escape' && !notes.hidden)) toggleNotes();\n  else return;\n  event.preventDefault();\n});\nnew ResizeObserver(fitStage).observe(viewport);\nfitStage();\ngoTo(0);\ndocument.body.focus();\n"
      ],
      "[\"<!doctype html>\\n<html lang=\\\"en-US\\\">\\n<head>\\n  <meta charset=\\\"utf-8\\\">\\n  <meta http-equiv=\\\"Content-Security-Policy\\\" content=\\\"default-src 'none'; img-src data: blob:; style-src 'unsafe-inline'; script-src 'unsafe-inline'; font-src data:;\\\">\\n  <meta name=\\\"viewport\\\" content=\\\"width=device-width,initial-scale=1\\\">\\n  <title>\",\"</title>\\n  <style>\",\"</style>\\n  <style>\",\"</style>\\n</head>\\n<body tabindex=\\\"0\\\">\\n  <main id=\\\"studio-viewport\\\" aria-label=\\\"Slides\\\"><div id=\\\"studio-stage\\\">\",\"</div></main>\\n  <nav id=\\\"studio-controls\\\" aria-label=\\\"Presentation controls\\\">\\n    <button id=\\\"studio-prev\\\" type=\\\"button\\\" aria-label=\\\"Previous slide\\\" title=\\\"Previous slide (←)\\\">←</button>\\n    <span id=\\\"studio-position\\\" aria-live=\\\"polite\\\"></span>\\n    <button id=\\\"studio-next\\\" type=\\\"button\\\" aria-label=\\\"Next slide\\\" title=\\\"Next slide (→)\\\">→</button>\\n    <button id=\\\"studio-notes-button\\\" type=\\\"button\\\" aria-controls=\\\"studio-notes\\\" aria-expanded=\\\"false\\\" title=\\\"Speaker notes (N)\\\">Notes</button>\\n    <button id=\\\"studio-fullscreen\\\" type=\\\"button\\\" aria-label=\\\"Full screen\\\" title=\\\"Full screen (F)\\\">⛶</button>\\n  </nav>\\n  <aside id=\\\"studio-notes\\\" aria-label=\\\"Speaker notes\\\" tabindex=\\\"0\\\" hidden></aside>\\n  <script>\",\"</script>\\n</body>\\n</html>\"]": [
        "<!doctype html>\n<html lang=\"pt-BR\">\n<head>\n  <meta charset=\"utf-8\">\n  <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data: blob:; style-src 'unsafe-inline'; script-src 'unsafe-inline'; font-src data:;\">\n  <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n  <title>",
        null,
        null,
        null,
        "</div></main>\n  <nav id=\"studio-controls\" aria-label=\"Controles da apresentação\">\n    <button id=\"studio-prev\" type=\"button\" aria-label=\"Slide anterior\" title=\"Slide anterior (←)\">←</button>\n    <span id=\"studio-position\" aria-live=\"polite\"></span>\n    <button id=\"studio-next\" type=\"button\" aria-label=\"Próximo slide\" title=\"Próximo slide (→)\">→</button>\n    <button id=\"studio-notes-button\" type=\"button\" aria-controls=\"studio-notes\" aria-expanded=\"false\" title=\"Notas do apresentador (N)\">Notas</button>\n    <button id=\"studio-fullscreen\" type=\"button\" aria-label=\"Tela cheia\" title=\"Tela cheia (F)\">⛶</button>\n  </nav>\n  <aside id=\"studio-notes\" aria-label=\"Notas do apresentador\" tabindex=\"0\" hidden></aside>\n  <script>",
        null
      ]
    }
  },
  "quality": {
    "text": {
      "Element extends beyond the slide. Adjust its position or size.": "Elemento fora do slide; ajuste posição e tamanho.",
      "Content is clipped. Enlarge the area or shorten the text.": "Conteúdo cortado; aumente a área ou reduza o texto.",
      "Text is invisible. Check opacity and visibility.": "Texto invisível; reveja opacidade e visibilidade.",
      "Shorten this text block or move details to the speaker notes.": "Bloco de texto extenso; reduza a redação ou use notas do apresentador.",
      "Custom CSS can affect backgrounds and layout. Check contrast in the rendered preview.": "CSS personalizado pode alterar fundos e composição; confira o contraste na prévia renderizada.",
      "The background varies beneath the text. Check contrast across the area.": "Fundo variável sob o texto; confira o contraste sobre toda a área."
    },
    "templates": {
      "[\"This slide has \",\" words. Move details to notes or split the content.\"]": [
        "Slide com ",
        " palavras; mova detalhes às notas ou divida o conteúdo."
      ],
      "[\"Text size is \",\"px. Use at least 18px for readability.\"]": [
        "Texto com ",
        "px; use pelo menos 18px para leitura confortável."
      ],
      "[\"Contrast is \",\":1. Adjust text or background to reach \",\":1.\"]": [
        "Contraste ",
        ":1; mínimo ",
        ":1. Ajuste texto ou fundo."
      ],
      "[\"This text box overlaps \",\". Separate the blocks.\"]": [
        "Caixa de texto sobreposta a ",
        "; separe os blocos."
      ]
    }
  },
  "studio": {
    "text": {
      "Saving local changes…": "Alterações locais · salvando…",
      "Revision conflict. Download the current project or reload the saved version.": "Conflito: baixe o projeto local ou recarregue a versão salva antes de continuar.",
      "<option value=\"\">Open presentation…</option>": "<option value=\"\">Abrir apresentação…</option>",
      "My presentation": "Minha apresentação",
      "Choose a layout or describe your idea.": "Pronta para criar. Escolha um layout ou descreva sua ideia.",
      "// Edit the document using the deck variable.\n// Example: deck.slides[0].elements[0].text = \"New title\";\n": "// Edite o documento pela variável deck.\n// Exemplo: deck.slides[0].elements[0].text = \"Novo título\";\n",
      "No clipping detected on this slide.": "Layout sem cortes detectados no slide atual.",
      "Use a PNG, JPEG, or WebP file up to 5 MB.": "Use PNG, JPEG ou WebP com até 5 MB.",
      "Images must be 40 megapixels or smaller.": "Imagem muito grande; limite de 40 megapixels.",
      "The image is transparent and has no colors to extract.": "Imagem transparente sem cores.",
      "A palette requires at least two #RRGGBB colors.": "A paleta precisa de pelo menos duas cores #RRGGBB.",
      "The project ID cannot change.": "O id do projeto não pode mudar.",
      "JavaScript exceeds the size limit.": "JavaScript muito grande.",
      "JavaScript exceeded the two-second limit.": "JavaScript excedeu 2 segundos.",
      "The project changed during execution. Try again.": "O projeto mudou durante a execução. Tente novamente.",
      "Enable the Template Gallery in Plugins.": "Reative a Galeria de Templates na central de plugins.",
      "Enable Presentation Studio in Plugins to create a project.": "Ative o Presentation Studio na central de plugins para gerar um projeto.",
      "Presentation Studio is already processing a request.": "Há uma operação em andamento no Studio.",
      "All slides passed the automated visual check.": "Todos os slides passaram pela verificação visual automática.",
      "Select an available local model.": "Selecione um modelo local disponível.",
      "The document changed. Save it and send the request again.": "O documento mudou. Reenvie o pedido após salvar.",
      "All slides rendered and passed the automated checks.": "Todos os slides foram renderizados; nenhum erro detectado nas verificações automáticas.",
      "The local model is revising the slide…": "Modelo local refinando o slide…",
      "Checking the presentation before saving…": "Conferindo a apresentação antes de salvar…",
      "Changes applied.": "Alterações aplicadas.",
      "Creation canceled.": "Criação cancelada.",
      "Creation stopped. See the message below.": "Criação interrompida. Revise o aviso abaixo.",
      "Request canceled. Reload if a change was already saved.": "Pedido cancelado. Recarregue se uma alteração já tiver sido salva.",
      "<option value=\"\">Select a local model</option>": "<option value=\"\">Selecione o modelo local</option>",
      "Daemon unavailable. Start MLX Pilot to open projects.": "Daemon indisponível. Inicie o MLX-Pilot para abrir projetos.",
      "✕ Close": "✕ Fechar",
      "Background": "Fundo",
      "Text": "Texto",
      "Accent": "Destaque",
      "Muted": "Apoio",
      "Width": "Largura",
      "Height": "Altura",
      "Discard local changes and reload? Export the project as JSON first to keep a copy.": "Descartar alterações locais e recarregar? Exporte JSON primeiro para guardar uma cópia.",
      "Keep at least one slide.": "Mantenha pelo menos um slide.",
      "Project exceeds the 24 MB limit.": "Projeto maior que 24 MB.",
      "Document is valid.": "Documento válido.",
      "none": "nenhuma",
      "Revision unavailable.": "Revisão indisponível.",
      "<p class=\"ps-help\">Install, open, enable, disable, and remove plugins in the Plugins panel.</p><button id=\"ps-open-manager\">Open Plugins</button>": "<p class=\"ps-help\">Instale, abra, ative, desative e remova plugins na central de plugins.</p><button id=\"ps-open-manager\">Abrir central de plugins</button>"
    },
    "templates": {
      "[\"Saved · revision \",\"\"]": [
        "Salvo · revisão ",
        null
      ],
      "[\"<div class=\\\"ps-asset\\\"><img src=\\\"\",\"\\\" alt=\\\"\",\"\\\"><div><strong>\",\"</strong><input aria-label=\\\"Description of \",\"\\\" data-description=\\\"\",\"\\\" value=\\\"\",\"\\\" placeholder=\\\"Describe the image for the AI model\\\"><div class=\\\"ps-asset-actions\\\"><button data-insert=\\\"\",\"\\\">Insert</button><button data-palette=\\\"\",\"\\\">Palette</button><button data-remove=\\\"\",\"\\\" aria-label=\\\"Remove \",\"\\\">×</button></div></div></div>\"]": [
        null,
        null,
        null,
        "</strong><input aria-label=\"Descrição de ",
        null,
        null,
        "\" placeholder=\"Descreva a imagem para a IA\"><div class=\"ps-asset-actions\"><button data-insert=\"",
        "\">Inserir</button><button data-palette=\"",
        "\">Paleta</button><button data-remove=\"",
        "\" aria-label=\"Excluir ",
        null
      ],
      "[\"Accent color extracted: \",\". Adjust the remaining colors in the theme.\"]": [
        "Cor de destaque extraída: ",
        ". Ajuste as demais cores no tema."
      ],
      "[\"Code applied · revision \",\"\"]": [
        "Código aplicado · revisão ",
        null
      ],
      "[\"JavaScript applied · revision \",\"\"]": [
        "JavaScript aplicado · revisão ",
        null
      ],
      "[\"Applied \",\" · revision \",\"\"]": [
        "Template ",
        " aplicado · revisão ",
        null
      ],
      "[\"\",\" slides created · style \",\". \",\"\",\"\",\"\"]": [
        null,
        " slides criados · direção ",
        null,
        null,
        null,
        null
      ],
      "[\" Assumptions: \",\"\"]": [
        " Premissas: ",
        null
      ],
      "[\" Code and validation has \",\" notes.\"]": [
        " Há ",
        " observações em Código e validação."
      ],
      "[\"Creation complete · revision \",\"\"]": [
        "Criação concluída · revisão ",
        null
      ],
      "[\"Correct the previous response: \",\". Return only JSON with valid operations.\"]": [
        "Corrija a resposta anterior. Erro: ",
        ". Retorne apenas o JSON das operações válidas."
      ],
      "[\"Exporting \",\" · \",\"%\"]": [
        "Exportando ",
        null,
        null
      ],
      "[\"\",\" exported · revision \",\"\"]": [
        null,
        " exportado · revisão ",
        null
      ],
      "[\"<div class=\\\"ps-shell\\\">\\n <header class=\\\"ps-header\\\"><div class=\\\"ps-brand\\\"><span class=\\\"ps-brand-icon\\\">▧</span><div><strong>Presentation Studio</strong><small>Edit and present slides</small></div></div><input id=\\\"ps-title\\\" aria-label=\\\"Presentation title\\\" placeholder=\\\"My presentation\\\"><select id=\\\"ps-projects\\\" aria-label=\\\"Open presentation\\\"></select><button id=\\\"ps-new\\\" class=\\\"ps-primary\\\">+ New</button><button id=\\\"ps-reload\\\" title=\\\"Reload saved version\\\">↻</button></header>\\n <div class=\\\"ps-toolbar\\\"><button id=\\\"ps-undo\\\" title=\\\"Undo\\\">↶</button><button id=\\\"ps-redo\\\" title=\\\"Redo\\\">↷</button><span class=\\\"ps-divider\\\"></span><select id=\\\"ps-layout\\\" aria-label=\\\"New slide layout\\\"><option value=\\\"title\\\">Cover</option><option value=\\\"content\\\">Content</option><option value=\\\"comparison\\\">Comparison</option><option value=\\\"image\\\">Image</option><option value=\\\"chart\\\">Chart</option><option value=\\\"table\\\">Table</option><option value=\\\"closing\\\">Closing</option></select><button id=\\\"ps-add-slide\\\">+ Slide</button><button id=\\\"ps-add-text\\\">Text</button><button id=\\\"ps-add-shape\\\">Shape</button><label class=\\\"ps-upload\\\">＋ Images<input id=\\\"ps-upload\\\" type=\\\"file\\\" accept=\\\"image/png,image/jpeg,image/webp\\\" multiple hidden></label><span class=\\\"ps-spacer\\\"></span><button id=\\\"ps-play\\\">▶ Present</button><select id=\\\"ps-format\\\" aria-label=\\\"Export format\\\"><option value=\\\"pdf\\\">PDF</option><option value=\\\"pptx\\\">Editable PPTX</option><option value=\\\"html\\\">Animated HTML</option><option value=\\\"json\\\">Project JSON</option></select><button id=\\\"ps-export\\\" class=\\\"ps-primary\\\">Export ↓</button></div>\\n <div class=\\\"ps-body\\\"><aside class=\\\"ps-slides\\\"><div class=\\\"ps-eyebrow\\\">SLIDES <span id=\\\"ps-slide-count\\\"></span></div><div id=\\\"ps-slides\\\"></div><div class=\\\"ps-slide-actions\\\"><button id=\\\"ps-move-up\\\" title=\\\"Move slide up\\\">↑</button><button id=\\\"ps-move-down\\\" title=\\\"Move slide down\\\">↓</button><button id=\\\"ps-duplicate\\\" title=\\\"Duplicate slide\\\">Duplicate</button><button id=\\\"ps-delete-slide\\\" title=\\\"Delete slide\\\">×</button></div><label class=\\\"ps-upload ps-import\\\">Import project<input id=\\\"ps-import-project\\\" type=\\\"file\\\" accept=\\\"application/json,.json\\\" hidden></label></aside>\\n <main class=\\\"ps-center\\\"><div id=\\\"ps-viewport\\\" class=\\\"ps-viewport\\\"><div id=\\\"ps-canvas-wrap\\\"><iframe id=\\\"ps-canvas\\\" sandbox=\\\"allow-same-origin\\\" title=\\\"Editable slide\\\"></iframe></div><div class=\\\"ps-canvas-hint\\\">Click to select · drag to move · drag the highlighted corner to resize</div></div><div class=\\\"ps-note-row\\\"><label>Speaker notes<textarea id=\\\"ps-notes\\\" rows=\\\"2\\\" placeholder=\\\"Context, sources, and what you want to say…\\\"></textarea></label></div>\\n <details class=\\\"ps-code\\\"><summary>Code and validation <span>HTML · CSS · JavaScript · JSON</span></summary><div class=\\\"ps-code-bar\\\"><select id=\\\"ps-code-mode\\\" aria-label=\\\"Language\\\"><option value=\\\"html\\\">HTML</option><option value=\\\"css\\\">CSS</option><option value=\\\"js\\\">JavaScript</option><option value=\\\"json\\\">JSON document</option></select><button id=\\\"ps-apply-code\\\">Apply code</button><button id=\\\"ps-validate\\\">Validate</button><button id=\\\"ps-history\\\">History</button></div><textarea id=\\\"ps-code\\\" spellcheck=\\\"false\\\" aria-label=\\\"Presentation code\\\"></textarea><pre id=\\\"ps-diagnostics\\\"></pre></details></main>\\n <aside class=\\\"ps-side\\\"><div class=\\\"ps-side-tabs\\\"><button data-side=\\\"design\\\" class=\\\"active\\\">Design</button><button data-side=\\\"chat\\\">Chat</button><button data-side=\\\"assets\\\">Images</button><button data-side=\\\"plugins\\\">Plugins</button></div>\\n <div id=\\\"ps-side-design\\\" class=\\\"ps-side-content\\\"><div class=\\\"ps-eyebrow\\\">VISUAL DESIGN</div><label>Brief and animation<textarea id=\\\"ps-brief\\\" rows=\\\"3\\\" placeholder=\\\"Audience, references, tone, colors, and motion…\\\"></textarea></label><label>Theme<select id=\\\"ps-theme\\\"><option value=\\\"custom\\\" disabled>Custom</option><option value=\\\"orbital\\\">Orbital</option><option value=\\\"paper\\\">Editorial</option><option value=\\\"ocean\\\">Ocean</option><option value=\\\"plum\\\">Plum</option></select></label><div class=\\\"ps-colors\\\">\",\"</div><label>Font<select id=\\\"ps-font\\\">\",\"</select></label><label class=\\\"ps-upload\\\">Import palette<input id=\\\"ps-palette-file\\\" type=\\\"file\\\" accept=\\\".json,.txt,.css\\\" hidden></label><label>Slide transition<select id=\\\"ps-transition\\\"><option value=\\\"none\\\">None</option><option value=\\\"fade\\\">Fade</option><option value=\\\"slide\\\">Slide</option></select></label><p class=\\\"ps-help\\\">HTML preserves animation. PDF and PPTX are static.</p><label class=\\\"ps-checkbox\\\"><input id=\\\"ps-raster\\\" type=\\\"checkbox\\\">PPTX slides as images (preserves custom CSS)</label>\\n <hr><div id=\\\"ps-inspector-empty\\\" class=\\\"ps-help\\\">Select an element on the slide to edit it.</div><div id=\\\"ps-inspector\\\" hidden><div id=\\\"ps-selection\\\" class=\\\"ps-eyebrow\\\"></div><label>Text<textarea id=\\\"ps-text\\\" rows=\\\"4\\\"></textarea></label><div class=\\\"ps-geometry\\\">\",\"</div><div class=\\\"ps-geometry\\\"><label>Size<input id=\\\"ps-font-size\\\" type=\\\"number\\\" min=\\\"10\\\" max=\\\"160\\\"></label><label>Color<input id=\\\"ps-text-color\\\" type=\\\"color\\\"></label><label>Fill<input id=\\\"ps-fill\\\" type=\\\"color\\\"></label></div><div class=\\\"ps-inline\\\"><button id=\\\"ps-bold\\\"><b>B</b></button><button id=\\\"ps-align-left\\\">←</button><button id=\\\"ps-align-center\\\">↔</button><button id=\\\"ps-align-right\\\">→</button><button id=\\\"ps-front\\\">Bring to front</button><button id=\\\"ps-delete-element\\\">Delete</button></div><label>Animation<select id=\\\"ps-animation\\\">\",\"</select></label><label>Delay (ms)<input id=\\\"ps-delay\\\" type=\\\"number\\\" min=\\\"0\\\" max=\\\"10000\\\" step=\\\"100\\\"></label><label>Data (JSON)<textarea id=\\\"ps-chart-data\\\" rows=\\\"5\\\"></textarea></label></div></div>\\n <div id=\\\"ps-side-chat\\\" class=\\\"ps-side-content\\\" hidden><div class=\\\"ps-eyebrow\\\">LOCAL AI DESIGN</div><select id=\\\"ps-model\\\" aria-label=\\\"Local model\\\"><option>Loading models…</option></select><button id=\\\"ps-refresh-models\\\">Refresh models</button><label>What would you like to do?<select id=\\\"ps-chat-mode\\\"><option value=\\\"create\\\">Create a full presentation</option><option value=\\\"append\\\">Add slides</option><option value=\\\"edit\\\">Refine current presentation</option></select></label><p class=\\\"ps-help\\\">The model plans the story, composes each slide, and reviews the result using the palette, brief, and images. Creating a full presentation opens a new project.</p><div id=\\\"ps-creation-progress\\\" class=\\\"ps-help\\\" role=\\\"status\\\" aria-live=\\\"polite\\\"></div><div id=\\\"ps-messages\\\"><p class=\\\"ps-message\\\">Try “Create a presentation about urban gardens.” Request up to 12 slides and specify a style or animation. The local model can take several minutes to create a full presentation.</p></div><textarea id=\\\"ps-prompt\\\" rows=\\\"4\\\" placeholder=\\\"Describe your idea or the changes you want.\\\" aria-label=\\\"Request for the AI model\\\"></textarea><div class=\\\"ps-inline\\\"><button id=\\\"ps-send\\\" class=\\\"ps-primary\\\">Create or refine ↑</button><button id=\\\"ps-cancel\\\" hidden>Cancel</button></div></div>\\n <div id=\\\"ps-side-assets\\\" class=\\\"ps-side-content\\\" hidden><div class=\\\"ps-eyebrow\\\">REFERENCES AND IMAGES</div><p class=\\\"ps-help\\\">Drag images into the editor or choose “＋ Images”. Add descriptions for text-only models. Choose “Palette” to extract an accent color.</p><div id=\\\"ps-assets\\\"></div></div>\\n <div id=\\\"ps-side-plugins\\\" class=\\\"ps-side-content\\\" hidden><div class=\\\"ps-eyebrow\\\">WASM PLUGINS</div><p class=\\\"ps-help\\\">Local packages run with the permissions you grant.</p><div id=\\\"ps-plugins\\\"></div><label class=\\\"ps-upload\\\">Install .mlxplugin.json package<input id=\\\"ps-install-plugin\\\" type=\\\"file\\\" accept=\\\".json\\\" hidden></label><pre id=\\\"ps-plugin-review\\\"></pre><button id=\\\"ps-confirm-plugin\\\" hidden>Grant permissions and install</button></div>\\n </aside></div><footer class=\\\"ps-footer\\\"><span id=\\\"ps-status\\\" role=\\\"status\\\">Conectando ao daemon…</span><span>1280 × 720 · 16:9 · local</span></footer></div>\"]": [
        "<div class=\"ps-shell\">\n <header class=\"ps-header\"><div class=\"ps-brand\"><span class=\"ps-brand-icon\">▧</span><div><strong>Presentation Studio</strong><small>Ideias, em movimento.</small></div></div><input id=\"ps-title\" aria-label=\"Título da apresentação\" placeholder=\"Minha apresentação\"><select id=\"ps-projects\" aria-label=\"Abrir apresentação\"></select><button id=\"ps-new\" class=\"ps-primary\">+ Nova</button><button id=\"ps-reload\" title=\"Recarregar versão salva\">↻</button></header>\n <div class=\"ps-toolbar\"><button id=\"ps-undo\" title=\"Desfazer\">↶</button><button id=\"ps-redo\" title=\"Refazer\">↷</button><span class=\"ps-divider\"></span><select id=\"ps-layout\" aria-label=\"Layout do novo slide\"><option value=\"title\">Capa</option><option value=\"content\">Conteúdo</option><option value=\"comparison\">Comparação</option><option value=\"image\">Imagem</option><option value=\"chart\">Gráfico</option><option value=\"table\">Tabela</option><option value=\"closing\">Encerramento</option></select><button id=\"ps-add-slide\">+ Slide</button><button id=\"ps-add-text\">Texto</button><button id=\"ps-add-shape\">Forma</button><label class=\"ps-upload\">＋ Imagens<input id=\"ps-upload\" type=\"file\" accept=\"image/png,image/jpeg,image/webp\" multiple hidden></label><span class=\"ps-spacer\"></span><button id=\"ps-play\">▶ Apresentar</button><select id=\"ps-format\" aria-label=\"Formato de exportação\"><option value=\"pdf\">PDF</option><option value=\"pptx\">PPTX editável</option><option value=\"html\">HTML animado</option><option value=\"json\">Projeto JSON</option></select><button id=\"ps-export\" class=\"ps-primary\">Exportar ↓</button></div>\n <div class=\"ps-body\"><aside class=\"ps-slides\"><div class=\"ps-eyebrow\">SLIDES <span id=\"ps-slide-count\"></span></div><div id=\"ps-slides\"></div><div class=\"ps-slide-actions\"><button id=\"ps-move-up\" title=\"Mover slide para cima\">↑</button><button id=\"ps-move-down\" title=\"Mover slide para baixo\">↓</button><button id=\"ps-duplicate\" title=\"Duplicar slide\">Duplicar</button><button id=\"ps-delete-slide\" title=\"Excluir slide\">×</button></div><label class=\"ps-upload ps-import\">Importar projeto<input id=\"ps-import-project\" type=\"file\" accept=\"application/json,.json\" hidden></label></aside>\n <main class=\"ps-center\"><div id=\"ps-viewport\" class=\"ps-viewport\"><div id=\"ps-canvas-wrap\"><iframe id=\"ps-canvas\" sandbox=\"allow-same-origin\" title=\"Slide editável\"></iframe></div><div class=\"ps-canvas-hint\">Clique para selecionar · arraste para mover · canto destacado para redimensionar</div></div><div class=\"ps-note-row\"><label>Notas do apresentador<textarea id=\"ps-notes\" rows=\"2\" placeholder=\"Contexto, fontes e o que você quer dizer…\"></textarea></label></div>\n <details class=\"ps-code\"><summary>Código e validação <span>HTML · CSS · JavaScript · JSON</span></summary><div class=\"ps-code-bar\"><select id=\"ps-code-mode\" aria-label=\"Linguagem\"><option value=\"html\">HTML</option><option value=\"css\">CSS</option><option value=\"js\">JavaScript</option><option value=\"json\">Documento JSON</option></select><button id=\"ps-apply-code\">Aplicar código</button><button id=\"ps-validate\">Validar</button><button id=\"ps-history\">Histórico</button></div><textarea id=\"ps-code\" spellcheck=\"false\" aria-label=\"Código da apresentação\"></textarea><pre id=\"ps-diagnostics\"></pre></details></main>\n <aside class=\"ps-side\"><div class=\"ps-side-tabs\"><button data-side=\"design\" class=\"active\">Design</button><button data-side=\"chat\">Chat</button><button data-side=\"assets\">Imagens</button><button data-side=\"plugins\">Plugins</button></div>\n <div id=\"ps-side-design\" class=\"ps-side-content\"><div class=\"ps-eyebrow\">DIREÇÃO VISUAL</div><label>Briefing e animações<textarea id=\"ps-brief\" rows=\"3\" placeholder=\"Público, referências, tom, cores e movimentos desejados…\"></textarea></label><label>Tema<select id=\"ps-theme\"><option value=\"custom\" disabled>Personalizado</option><option value=\"orbital\">Orbital</option><option value=\"paper\">Editorial</option><option value=\"ocean\">Oceano</option><option value=\"plum\">Ameixa</option></select></label><div class=\"ps-colors\">",
        "</div><label>Fonte<select id=\"ps-font\">",
        "</select></label><label class=\"ps-upload\">Importar paleta<input id=\"ps-palette-file\" type=\"file\" accept=\".json,.txt,.css\" hidden></label><label>Transição do slide<select id=\"ps-transition\"><option value=\"none\">Nenhuma</option><option value=\"fade\">Fade</option><option value=\"slide\">Deslizar</option></select></label><p class=\"ps-help\">Animações no HTML. PDF e PPTX são estáticos.</p><label class=\"ps-checkbox\"><input id=\"ps-raster\" type=\"checkbox\">PPTX como imagens (preserva CSS customizado)</label>\n <hr><div id=\"ps-inspector-empty\" class=\"ps-help\">Selecione um elemento no slide para editar.</div><div id=\"ps-inspector\" hidden><div id=\"ps-selection\" class=\"ps-eyebrow\"></div><label>Texto<textarea id=\"ps-text\" rows=\"4\"></textarea></label><div class=\"ps-geometry\">",
        "</div><div class=\"ps-geometry\"><label>Tamanho<input id=\"ps-font-size\" type=\"number\" min=\"10\" max=\"160\"></label><label>Cor<input id=\"ps-text-color\" type=\"color\"></label><label>Preenchimento<input id=\"ps-fill\" type=\"color\"></label></div><div class=\"ps-inline\"><button id=\"ps-bold\"><b>B</b></button><button id=\"ps-align-left\">←</button><button id=\"ps-align-center\">↔</button><button id=\"ps-align-right\">→</button><button id=\"ps-front\">Frente</button><button id=\"ps-delete-element\">Excluir</button></div><label>Animação<select id=\"ps-animation\">",
        "</select></label><label>Atraso (ms)<input id=\"ps-delay\" type=\"number\" min=\"0\" max=\"10000\" step=\"100\"></label><label>Dados (JSON)<textarea id=\"ps-chart-data\" rows=\"5\"></textarea></label></div></div>\n <div id=\"ps-side-chat\" class=\"ps-side-content\" hidden><div class=\"ps-eyebrow\">DIREÇÃO DE ARTE COM IA LOCAL</div><select id=\"ps-model\" aria-label=\"Modelo local\"><option>Carregando modelos…</option></select><button id=\"ps-refresh-models\">Atualizar modelos</button><label>O que vamos fazer?<select id=\"ps-chat-mode\"><option value=\"create\">Criar apresentação completa</option><option value=\"append\">Acrescentar slides</option><option value=\"edit\">Refinar apresentação atual</option></select></label><p class=\"ps-help\">Basta uma ideia. A IA planeja a história, compõe cada slide e revisa o resultado. Paleta, briefing e imagens orientam a criação. Em projetos existentes, criar abre uma nova apresentação.</p><div id=\"ps-creation-progress\" class=\"ps-help\" role=\"status\" aria-live=\"polite\"></div><div id=\"ps-messages\"><p class=\"ps-message\">Ex.: “Uma apresentação sobre jardins urbanos.” Vou definir público, roteiro e direção visual. Você pode pedir até 12 slides por vez, escolher um estilo ou pedir animações. A criação completa pode levar alguns minutos no modelo local.</p></div><textarea id=\"ps-prompt\" rows=\"4\" placeholder=\"Conte sua ideia; eu cuido da composição e dos detalhes.\" aria-label=\"Pedido para a IA\"></textarea><div class=\"ps-inline\"><button id=\"ps-send\" class=\"ps-primary\">Criar ou refinar ↑</button><button id=\"ps-cancel\" hidden>Cancelar</button></div></div>\n <div id=\"ps-side-assets\" class=\"ps-side-content\" hidden><div class=\"ps-eyebrow\">REFERÊNCIAS E IMAGENS</div><p class=\"ps-help\">Arraste imagens para o editor ou use “＋ Imagens”. Adicione uma descrição para orientar modelos sem visão. Extraia uma cor de destaque com “Paleta”.</p><div id=\"ps-assets\"></div></div>\n <div id=\"ps-side-plugins\" class=\"ps-side-content\" hidden><div class=\"ps-eyebrow\">PLUGINS WASM</div><p class=\"ps-help\">Pacotes locais, com permissões explícitas e execução limitada.</p><div id=\"ps-plugins\"></div><label class=\"ps-upload\">Instalar pacote .mlxplugin.json<input id=\"ps-install-plugin\" type=\"file\" accept=\".json\" hidden></label><pre id=\"ps-plugin-review\"></pre><button id=\"ps-confirm-plugin\" hidden>Conceder permissões e instalar</button></div>\n </aside></div><footer class=\"ps-footer\"><span id=\"ps-status\" role=\"status\">Conectando ao daemon…</span><span>1280 × 720 · 16:9 · local</span></footer></div>"
      ],
      "[\"Checking all slides · \",\"%\"]": [
        "Conferindo todos os slides · ",
        null
      ],
      "[\"\",\" layout notes\"]": [
        null,
        " observações de layout"
      ],
      "[\"Current revision: \",\". Available revisions: \",\". Enter a revision to restore:\"]": [
        "Revisão atual: ",
        ". Revisões disponíveis: ",
        ". Informe a revisão para restaurar:"
      ]
    }
  },
  "gallery": {
    "text": {
      "URBAN RESEARCH": "PESQUISA URBANA",
      "Where does the city offer shade?": "Por onde a cidade oferece sombra?",
      "A guide to observing heat on walking routes.": "Um roteiro para observar o calor em trajetos a pé.",
      "FIELD OBSERVATION": "OBSERVAÇÃO DE CAMPO",
      "The same route changes throughout the day": "O mesmo trajeto muda com o horário",
      "Street orientation and building height affect where shade falls. Observe the same route at two different times.": "A orientação das ruas e a altura dos prédios mudam onde a sombra cai. Observe o mesmo trecho em dois horários.",
      "Early in the day": "Nas primeiras horas",
      "Mark the sidewalks shaded by trees and buildings.": "Marque as calçadas protegidas por árvores e edifícios.",
      "In the afternoon": "No meio da tarde",
      "Walk the route again and note the most exposed stretches.": "Refaça o percurso e registre os trechos mais expostos.",
      "CONCLUSION": "CONCLUSÃO",
      "A shade map also shows how conditions change over time": "Um mapa de sombra é também um mapa de tempo",
      "Record the time of each observation to compare routes.": "Anote o horário de cada observação para comparar trajetos.",
      "SERVICE PROPOSAL": "PROPOSTA DE ATENDIMENTO",
      "How can we shorten intake wait times?": "Como reduzir a espera na triagem?",
      "Compare two ways to improve service during peak hours.": "Compare duas formas de atender melhor nos horários de pico.",
      "TWO OPTIONS": "DUAS ALTERNATIVAS",
      "Add intake staff or start intake earlier?": "Reforçar a equipe ou antecipar a triagem?",
      "Add intake staff": "Reforçar a equipe",
      "Add one staff member at intake during peak hours.": "Inclua uma pessoa na triagem durante os horários de pico.",
      "Start intake earlier": "Antecipar a triagem",
      "Collect the essential details before the person reaches the counter.": "Colete os dados essenciais antes de a pessoa chegar ao balcão.",
      "Compare wait times and rework across the pilots.": "Compare o tempo de espera e o retrabalho nos dois pilotos.",
      "NEXT DECISION": "PRÓXIMA DECISÃO",
      "Run pilots on shifts with similar demand": "Pilote em turnos com demanda parecida",
      "Evaluate both approaches using the same criteria.": "Use os mesmos critérios de avaliação para os dois caminhos.",
      "PROTOTYPING WORKSHOP": "OFICINA DE PROTÓTIPOS",
      "Test an idea while it is easy to change": "Teste uma ideia enquanto é fácil mudá-la",
      "Make a paper prototype and see how someone else interprets it.": "Faça um protótipo em papel e observe o que outra pessoa entende.",
      "PRACTICAL EXERCISE": "EXERCÍCIO PRÁTICO",
      "Run a test in three steps": "Faça um teste em três etapas",
      "Sketch": "Rascunhe",
      "Draw the first version on paper.": "Desenhe a primeira versão em papel.",
      "Watch someone try a task without instructions.": "Veja outra pessoa tentar uma tarefa sem instruções.",
      "Revise": "Revisite",
      "Revise the step where the person got stuck.": "Mude o ponto em que ela ficou sem saber o que fazer.",
      "NEXT ROUND": "PRÓXIMA RODADA",
      "Bring one change to the next test": "Leve uma mudança para o próximo teste",
      "Record what changed and which problem the change should address.": "Registre a mudança que você fez e a dificuldade que ela deve resolver.",
      "Loading…": "Carregando…",
      "Loading local models…": "Carregando modelos locais…",
      "No local models": "Nenhum modelo local",
      "Install a local model in MLX Pilot and refresh this list.": "Instale um modelo local no MLX-Pilot e atualize a lista.",
      "Models unavailable": "Modelos indisponíveis",
      "Could not load local models.": "Falha ao carregar os modelos locais.",
      "Canceling generation…": "Cancelando geração…",
      "Enter a topic or request for the presentation.": "Informe um tema ou pedido para a apresentação.",
      "Starting generation…": "Iniciando a geração…",
      "Could not generate the presentation.": "Falha ao gerar a apresentação.",
      "Generation canceled.": "Geração cancelada.",
      "Field Journal": "Revista de Campo",
      "Research and explanations with serif typography and a paper-and-ink palette.": "Pesquisa e explicações com tipografia serifada e contraste de papel e tinta.",
      "Decision Room": "Sala de Decisão",
      "Comparisons, data, and recommendations in deep blue with a bright green accent.": "Comparações, dados e recomendações em azul profundo com destaque cítrico.",
      "Workshop Flow": "Ritmo de Oficina",
      "Workshops and demos with stepped layouts, plum tones, and staggered animation.": "Oficinas e demonstrações com etapas marcadas, tons de ameixa e movimento em sequência."
    },
    "templates": {
      "[\"\\n    <header class=\\\"ptg-header\\\">\\n      <h2 id=\\\"ptg-title\\\">Presentation Template Gallery</h2>\\n      <button type=\\\"button\\\" class=\\\"ptg-icon\\\" id=\\\"ptg-close\\\" aria-label=\\\"Close gallery\\\">×</button>\\n    </header>\\n    <section class=\\\"ptg-browse\\\" aria-label=\\\"Presentation templates\\\">\\n      <div class=\\\"ptg-preview\\\">\\n        <div class=\\\"ptg-slide\\\" id=\\\"ptg-main-preview\\\"></div>\\n        <div class=\\\"ptg-preview-nav\\\">\\n          <button type=\\\"button\\\" class=\\\"ptg-icon\\\" id=\\\"ptg-prev\\\" aria-label=\\\"Previous preview slide\\\">←</button>\\n          <span id=\\\"ptg-preview-label\\\" aria-live=\\\"polite\\\"></span>\\n          <button type=\\\"button\\\" class=\\\"ptg-icon\\\" id=\\\"ptg-next\\\" aria-label=\\\"Next preview slide\\\">→</button>\\n        </div>\\n      </div>\\n      <div class=\\\"ptg-choices\\\" role=\\\"group\\\" aria-label=\\\"Choose a presentation template\\\"></div>\\n      <footer class=\\\"ptg-footer\\\">\\n        <button type=\\\"button\\\" class=\\\"ptg-primary\\\" id=\\\"ptg-continue\\\">Use this template</button>\\n      </footer>\\n    </section>\\n    <form class=\\\"ptg-form\\\" hidden>\\n      <h3 id=\\\"ptg-form-title\\\"></h3>\\n      <fieldset>\\n        <label for=\\\"ptg-topic\\\">Topic or request</label>\\n        <textarea id=\\\"ptg-topic\\\" name=\\\"topic\\\" rows=\\\"4\\\" required maxlength=\\\"4000\\\" placeholder=\\\"e.g., Explain how to plan an apartment garden.\\\"></textarea>\\n        <div class=\\\"ptg-fields\\\">\\n          <div>\\n            <label for=\\\"ptg-model\\\">Local AI model</label>\\n            <select id=\\\"ptg-model\\\" name=\\\"model\\\" required></select>\\n          </div>\\n          <div>\\n            <label for=\\\"ptg-count\\\">Number of slides</label>\\n            <select id=\\\"ptg-count\\\" name=\\\"count\\\"></select>\\n          </div>\\n        </div>\\n      </fieldset>\\n      <div class=\\\"ptg-feedback\\\">\\n        <p role=\\\"status\\\" id=\\\"ptg-status\\\" aria-live=\\\"polite\\\"></p>\\n        <button type=\\\"button\\\" id=\\\"ptg-reload\\\" hidden>Refresh models</button>\\n      </div>\\n      <footer class=\\\"ptg-footer\\\">\\n        <button type=\\\"button\\\" id=\\\"ptg-back\\\">Back to gallery</button>\\n        <button type=\\\"button\\\" id=\\\"ptg-cancel\\\" hidden>Cancel generation</button>\\n        <button class=\\\"ptg-primary\\\" type=\\\"submit\\\" id=\\\"ptg-generate\\\">Generate presentation</button>\\n      </footer>\\n    </form>\"]": [
        "\n    <header class=\"ptg-header\">\n      <h2 id=\"ptg-title\">Galeria de apresentações</h2>\n      <button type=\"button\" class=\"ptg-icon\" id=\"ptg-close\" aria-label=\"Fechar galeria\">×</button>\n    </header>\n    <section class=\"ptg-browse\" aria-label=\"Modelos de apresentação\">\n      <div class=\"ptg-preview\">\n        <div class=\"ptg-slide\" id=\"ptg-main-preview\"></div>\n        <div class=\"ptg-preview-nav\">\n          <button type=\"button\" class=\"ptg-icon\" id=\"ptg-prev\" aria-label=\"Slide anterior da prévia\">←</button>\n          <span id=\"ptg-preview-label\" aria-live=\"polite\"></span>\n          <button type=\"button\" class=\"ptg-icon\" id=\"ptg-next\" aria-label=\"Próximo slide da prévia\">→</button>\n        </div>\n      </div>\n      <div class=\"ptg-choices\" role=\"group\" aria-label=\"Escolha do modelo de apresentação\"></div>\n      <footer class=\"ptg-footer\">\n        <button type=\"button\" class=\"ptg-primary\" id=\"ptg-continue\">Usar este modelo</button>\n      </footer>\n    </section>\n    <form class=\"ptg-form\" hidden>\n      <h3 id=\"ptg-form-title\"></h3>\n      <fieldset>\n        <label for=\"ptg-topic\">Tema ou pedido</label>\n        <textarea id=\"ptg-topic\" name=\"topic\" rows=\"4\" required maxlength=\"4000\" placeholder=\"Ex.: Explique como planejar uma horta em um apartamento.\"></textarea>\n        <div class=\"ptg-fields\">\n          <div>\n            <label for=\"ptg-model\">Modelo local de IA</label>\n            <select id=\"ptg-model\" name=\"model\" required></select>\n          </div>\n          <div>\n            <label for=\"ptg-count\">Quantidade de slides</label>\n            <select id=\"ptg-count\" name=\"count\"></select>\n          </div>\n        </div>\n      </fieldset>\n      <div class=\"ptg-feedback\">\n        <p role=\"status\" id=\"ptg-status\" aria-live=\"polite\"></p>\n        <button type=\"button\" id=\"ptg-reload\" hidden>Atualizar modelos</button>\n      </div>\n      <footer class=\"ptg-footer\">\n        <button type=\"button\" id=\"ptg-back\">Voltar à galeria</button>\n        <button type=\"button\" id=\"ptg-cancel\" hidden>Cancelar geração</button>\n        <button class=\"ptg-primary\" type=\"submit\" id=\"ptg-generate\">Gerar apresentação</button>\n      </footer>\n    </form>"
      ],
      "[\"\",\" of \",\" · \",\"\"]": [
        null,
        " de ",
        null,
        null
      ],
      "[\"Generate with \",\"\"]": [
        "Gerar com ",
        null
      ]
    }
  }
};
