(() => {
  'use strict';

  const captions = {
    'studio-outubro': [
      [0, 'Seleção de texto e edição pelo inspetor do Studio.'],
      [4.114, 'O projeto editorial tem cinco slides com imagens incorporadas.'],
      [8.123, 'O modo Apresentar abre o player com transições e animações.'],
      [21.186, 'O PDF preserva a composição estática.'],
      [25.721, 'O PPTX mantém elementos editáveis.'],
      [28.166, 'O HTML incorpora o player e as imagens.'],
      [30.458, 'O JSON pode ser reaberto no Studio.'],
    ],
    workflows: [
      [0, 'O editor abre o fluxo de triagem e suas conexões.'],
      [7, 'A etapa de agente usa Qwen 2.5 7B via Ollama.'],
      [13, 'Um incidente de exemplo inicia a execução.'],
      [20, 'A triagem seleciona a fila prioritária e pula o outro ramo.'],
      [28, 'O painel mostra a execução e os registros do fluxo.'],
    ],
    simulador: [
      [0, 'A aba Hardware abre o simulador.'],
      [2, 'O perfil selecionado é o Mac Studio com M4 Max.'],
      [3.2, 'O usuário seleciona 64 GB de memória unificada e aplica.'],
      [5.2, 'O simulador recalcula a classificação dos modelos.'],
    ],
    navegacao: [
      [0, 'A janela abre em 960 × 600.'],
      [1, 'O menu Mais dá acesso a dez seções.'],
      [2, 'O teste percorre as seções do menu.'],
      [7, 'O teste acessa o seletor de modelos.'],
      [8, 'A barra abre as áreas de acesso direto.'],
    ],
    agente: [
      [0, 'O teste abre o Agente e recolhe o histórico.'],
      [5, 'O painel confirma o modo de execução e a política de aprovação.'],
      [8.4, 'O compositor envia a pergunta “Quanto é 7 + 5?” ao modelo local.'],
      [17.2, 'A conversa reaberta mostra a resposta 12.'],
    ],
    canais: [
      [0, 'O painel de canais abre a configuração de contas.'],
      [2, 'O teste cria uma conta padrão para o receptor local Mattermost.'],
      [5, 'A edição preserva a credencial. A conta desativada bloqueia a entrega.'],
      [7.5, 'A conta é reativada e renomeada.'],
      [10, 'O receptor local confirma uma entrega.'],
    ],
    plugins: [
      [0, 'O caderno de Design editorial é criado a partir de um catálogo controlado.'],
      [1.7, 'O teste abre o Studio, verifica um conflito de revisão e retoma a edição.'],
      [4.7, 'O editor exporta PDF, PPTX e HTML.'],
      [7.2, 'O teste volta ao Reading Notes e revoga a autorização.'],
    ],
    galeria: [
      [0, 'A galeria mostra os modelos disponíveis.'],
      [3, 'A seleção de um modelo atualiza a prévia.'],
      [7, 'O usuário percorre as composições da galeria.'],
      [10, 'A prévia mostra a composição do modelo escolhido.'],
    ],
    'sol-alto-modelo': [
      [0, 'Em Runtime & Políticas, o usuário seleciona ChatGPT (assinatura).'],
      [2.48, 'O seletor mostra GPT‑6.2 Sol · Alto como única opção deste teste.'],
      [7.30, 'O Agente mantém o plano e o modelo selecionados.'],
    ],
    'sol-alto-ferramenta': [
      [0, 'O pedido solicita que list_dir consulte a pasta da apresentação.'],
      [2.40, 'O Agente envia o pedido ao GPT‑6.2 Sol · Alto.'],
      [6.20, 'A resposta identifica os arquivos PDF e PowerPoint.'],
      [10.64, 'A trilha de auditoria registra a chamada a list_dir.'],
    ],
    macos: [
      [0, 'O aplicativo nativo abre no macOS Apple Silicon.'],
      [4, 'O Agente mostra a configuração da sessão.'],
      [7, 'A interface envia “Quanto é 2 + 2?” e o modelo devolve 4.'],
    ],
    linux: [
      [0, 'O aplicativo instalado no Ubuntu ARM64 abre o compositor.'],
      [2, 'A pergunta é enviada ao Ollama local.'],
      [4, 'A sessão exibe a resposta do modelo.'],
    ],
    windows: [
      [0, 'A primeira abertura verifica e baixa o Ollama.'],
      [3, 'A interface abre enquanto o runtime continua o preparo.'],
      [4.6, 'O primeiro preparo termina e o aplicativo mostra Online.'],
      [7.2, 'Na reabertura, o aplicativo reutiliza o runtime instalado.'],
      [13.8, 'O aplicativo volta a ficar Online.'],
    ],
  };

  const deck = document.getElementById('deck');
  const slides = [...deck.querySelectorAll('.slide')];
  const byId = (id) => document.getElementById(id);
  const previous = byId('previous');
  const next = byId('next');
  const speaker = byId('speaker');
  const notesToggle = byId('notes-toggle');
  const fullscreen = byId('fullscreen');
  const overview = byId('overview');
  const media = byId('media');
  const mediaBody = byId('media-body');
  const titleOf = (slide) => [...slide.querySelector('h1, h2').childNodes]
    .map((node) => node.textContent.trim()).filter(Boolean).join(' ');
  let current = 0;

  function showSlide(index, updateHash = true) {
    const target = Math.max(0, Math.min(index, slides.length - 1));
    if (slides[current] !== slides[target] && slides[current].contains(document.activeElement)) {
      deck.focus({ preventScroll: true });
    }
    current = target;
    const slide = slides[current];
    slides.forEach((item) => { item.hidden = item !== slide; });
    choices.forEach((button, item) => {
      if (item === current) button.setAttribute('aria-current', 'step');
      else button.removeAttribute('aria-current');
    });
    previous.disabled = current === 0;
    next.disabled = current === slides.length - 1;
    byId('counter').value = `${String(current + 1).padStart(2, '0')} / ${slides.length}`;
    byId('progress').value = current + 1;
    byId('live').textContent = `Slide ${current + 1} de ${slides.length}. ${titleOf(slide)}`;
    const notes = slide.querySelector('template.notes');
    byId('speaker-content').replaceChildren(notes.content.cloneNode(true));
    speaker.scrollTop = 0;

    if (updateHash && location.hash !== '#' + slide.id) {
      try { history.replaceState(null, '', '#' + slide.id); }
      catch { location.hash = slide.id; }
    }
    if (matchMedia('(max-width: 760px) and (orientation: portrait)').matches) scrollTo(0, 0);
  }

  const choices = slides.map((slide, index) => {
    const item = document.createElement('li');
    const button = document.createElement('button');
    const number = document.createElement('span');
    number.textContent = String(index + 1).padStart(2, '0');
    button.type = 'button';
    button.title = slide.dataset.section;
    button.append(number, titleOf(slide));
    button.addEventListener('click', () => {
      overview.close();
      showSlide(index);
      deck.focus({ preventScroll: true });
    });
    item.append(button);
    byId('overview-list').append(item);
    return button;
  });

  function showFromHash() {
    const index = slides.findIndex((slide) => '#' + slide.id === location.hash);
    showSlide(index < 0 ? 0 : index, false);
  }

  function toggleNotes(open = speaker.hidden) {
    speaker.hidden = !open;
    notesToggle.setAttribute('aria-expanded', String(open));
  }

  async function toggleFullscreen() {
    try {
      if (document.fullscreenElement) await document.exitFullscreen();
      else if (document.documentElement.requestFullscreen) await document.documentElement.requestFullscreen();
      else byId('live').textContent = 'Use a opção de tela cheia do navegador.';
    } catch {
      byId('live').textContent = 'Tela cheia indisponível. Use a opção de tela cheia do navegador.';
    }
  }

  function openDialog(dialog) {
    dialog.showModal();
    if (dialog === overview) choices[current].focus();
  }

  function loadCaptions(video, key) {
    const cues = captions[key];
    const transcript = document.createElement('details');
    const summary = document.createElement('summary');
    const text = document.createElement('ol');
    summary.textContent = 'Descrição visual do vídeo';
    for (const [, line] of cues) {
      const item = document.createElement('li');
      item.textContent = line;
      text.append(item);
    }
    transcript.append(summary, text);

    video.addEventListener('loadedmetadata', () => {
      if (typeof VTTCue !== 'function') return;
      const track = video.addTextTrack('captions', 'Português', 'pt-BR');
      cues.forEach(([start, line], index) => {
        const end = Math.min(cues[index + 1]?.[0] ?? video.duration, video.duration);
        if (end > start) track.addCue(new VTTCue(start, end, line));
      });
      track.mode = 'showing';
    }, { once: true });

    return transcript;
  }

  function openVideo(button) {
    const video = document.createElement('video');
    const sourceImage = button.querySelector('img');
    const label = button.dataset.label;
    const message = document.createElement('p');
    const link = document.createElement('a');
    link.href = button.dataset.video;
    link.textContent = 'Abrir o arquivo MP4';
    message.append('O navegador não conseguiu reproduzir o vídeo. ', link);
    message.hidden = true;
    video.controls = true;
    video.playsInline = true;
    video.poster = sourceImage?.getAttribute('src') || button.dataset.poster;
    video.setAttribute('aria-label', label);
    video.addEventListener('error', () => { message.hidden = false; });
    byId('media-title').textContent = label;
    mediaBody.replaceChildren(video, message, loadCaptions(video, button.dataset.captions));
    video.src = button.dataset.video;
    openDialog(media);
    video.play().catch(() => {});
  }

  function openStill(button) {
    const original = button.querySelector('img');
    const image = document.createElement('img');
    const label = button.dataset.label || 'Captura do MLX Pilot';
    image.src = button.dataset.still || original.getAttribute('src');
    image.alt = original?.alt || label;
    byId('media-title').textContent = label;
    mediaBody.replaceChildren(image);
    openDialog(media);
  }

  previous.addEventListener('click', () => showSlide(current - 1));
  next.addEventListener('click', () => showSlide(current + 1));
  notesToggle.addEventListener('click', () => toggleNotes());
  byId('notes-close').addEventListener('click', () => { toggleNotes(false); notesToggle.focus(); });
  fullscreen.addEventListener('click', toggleFullscreen);
  document.querySelectorAll('[data-open]').forEach((button) => {
    button.addEventListener('click', () => openDialog(byId(button.dataset.open)));
  });
  document.querySelectorAll('[data-close]').forEach((button) => {
    button.addEventListener('click', () => button.closest('dialog').close());
  });
  document.querySelectorAll('[data-video]').forEach((button) => button.addEventListener('click', () => openVideo(button)));
  document.querySelectorAll('[data-enlarge], [data-still]').forEach((button) => button.addEventListener('click', () => openStill(button)));
  media.addEventListener('close', () => {
    mediaBody.querySelector('video')?.pause();
    mediaBody.replaceChildren();
  });
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) mediaBody.querySelector('video')?.pause();
  });
  document.addEventListener('fullscreenchange', () => {
    fullscreen.setAttribute('aria-pressed', String(Boolean(document.fullscreenElement)));
  });
  window.addEventListener('hashchange', showFromHash);

  document.addEventListener('keydown', (event) => {
    if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey) return;
    const dialog = document.querySelector('dialog[open]');
    if (dialog) {
      if ((event.key.toLowerCase() === 'g' && dialog === overview) || (event.key === '?' && dialog.id === 'help')) dialog.close();
      return;
    }
    if (event.target instanceof Element && event.target.closest('input, textarea, select, [contenteditable]')) return;
    if (event.key === ' ' && event.target instanceof Element && event.target.closest('a, button, summary')) return;
    const actions = {
      ArrowLeft: () => showSlide(current - 1),
      ArrowRight: () => showSlide(current + 1),
      PageUp: () => showSlide(current - 1),
      PageDown: () => showSlide(current + 1),
      Home: () => showSlide(0),
      End: () => showSlide(slides.length - 1),
      ' ': () => showSlide(current + (event.shiftKey ? -1 : 1)),
      g: () => openDialog(overview),
      n: () => toggleNotes(),
      f: toggleFullscreen,
      '?': () => openDialog(byId('help')),
      Escape: () => toggleNotes(false),
    };
    const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
    const action = actions[key];
    if (action) {
      event.preventDefault();
      action();
    }
  });

  byId('progress').max = slides.length;
  document.documentElement.classList.add('presenting');
  document.querySelector('.toolbar').hidden = false;
  showFromHash();
})();
