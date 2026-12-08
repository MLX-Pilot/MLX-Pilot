import presentationTemplates from "../catalog.json" with { type: "json" };
import { composeSlide } from "../../presentation-studio/src/design.js";
import { WIDTH, previewHtml } from "../../presentation-studio/src/document.js";
import "./gallery.css";

export { presentationTemplates };

const samples = {
  "revista-campo": [
    {
      layout: "hero",
      eyebrow: "PESQUISA URBANA",
      title: "Por onde a cidade oferece sombra?",
      body: "Um roteiro para observar o calor em trajetos a pé.",
    },
    {
      layout: "split",
      eyebrow: "OBSERVAÇÃO DE CAMPO",
      title: "O mesmo trajeto muda com o horário",
      body: "A orientação das ruas e a altura dos prédios mudam onde a sombra cai. Observe o mesmo trecho em dois horários.",
      items: [
        {
          title: "Nas primeiras horas",
          body: "Marque as calçadas protegidas por árvores e edifícios.",
        },
        {
          title: "No meio da tarde",
          body: "Refaça o percurso e registre os trechos mais expostos.",
        },
      ],
    },
    {
      layout: "statement",
      eyebrow: "CONCLUSÃO",
      title: "Um mapa de sombra é também um mapa de tempo",
      body: "Anote o horário de cada observação para comparar trajetos.",
    },
  ],
  "sala-decisao": [
    {
      layout: "hero",
      eyebrow: "PROPOSTA DE ATENDIMENTO",
      title: "Como reduzir a espera na triagem?",
      body: "Compare duas formas de atender melhor nos horários de pico.",
    },
    {
      layout: "comparison",
      eyebrow: "DUAS ALTERNATIVAS",
      title: "Reforçar a equipe ou antecipar a triagem?",
      items: [
        {
          title: "Reforçar a equipe",
          body: "Inclua uma pessoa na triagem durante os horários de pico.",
        },
        {
          title: "Antecipar a triagem",
          body: "Colete os dados essenciais antes de a pessoa chegar ao balcão.",
        },
      ],
      takeaway: "Compare o tempo de espera e o retrabalho nos dois pilotos.",
    },
    {
      layout: "closing",
      eyebrow: "PRÓXIMA DECISÃO",
      title: "Pilote em turnos com demanda parecida",
      body: "Use os mesmos critérios de avaliação para os dois caminhos.",
    },
  ],
  "ritmo-oficina": [
    {
      layout: "statement",
      eyebrow: "OFICINA DE PROTÓTIPOS",
      title: "Teste uma ideia enquanto é fácil mudá-la",
      body: "Faça um protótipo em papel e observe o que outra pessoa entende.",
    },
    {
      layout: "steps",
      eyebrow: "EXERCÍCIO PRÁTICO",
      title: "Faça um teste em três etapas",
      items: [
        { title: "Rascunhe", body: "Desenhe a primeira versão em papel." },
        {
          title: "Observe",
          body: "Veja outra pessoa tentar uma tarefa sem instruções.",
        },
        {
          title: "Revisite",
          body: "Mude o ponto em que ela ficou sem saber o que fazer.",
        },
      ],
    },
    {
      layout: "closing",
      eyebrow: "PRÓXIMA RODADA",
      title: "Leve uma mudança para o próximo teste",
      body: "Registre a mudança que você fez e a dificuldade que ela deve resolver.",
    },
  ],
};

let dismissOpenGallery;

export function closeTemplateGallery() {
  dismissOpenGallery?.();
}

export function openTemplateGallery({ models, generate }) {
  if (dismissOpenGallery) return;
  const opener = document.activeElement;
  const dialog = document.createElement("dialog");
  dialog.className = "ptg-dialog";
  dialog.setAttribute("aria-labelledby", "ptg-title");
  dialog.innerHTML = `
    <header class="ptg-header">
      <h2 id="ptg-title">Galeria de apresentações</h2>
      <button type="button" class="ptg-icon" id="ptg-close" aria-label="Fechar galeria">×</button>
    </header>
    <section class="ptg-browse" aria-label="Modelos de apresentação">
      <div class="ptg-preview">
        <div class="ptg-slide" id="ptg-main-preview"></div>
        <div class="ptg-preview-nav">
          <button type="button" class="ptg-icon" id="ptg-prev" aria-label="Slide anterior da prévia">←</button>
          <span id="ptg-preview-label" aria-live="polite"></span>
          <button type="button" class="ptg-icon" id="ptg-next" aria-label="Próximo slide da prévia">→</button>
        </div>
      </div>
      <div class="ptg-choices" role="group" aria-label="Escolha do modelo de apresentação"></div>
      <footer class="ptg-footer">
        <button type="button" class="ptg-primary" id="ptg-continue">Usar este modelo</button>
      </footer>
    </section>
    <form class="ptg-form" hidden>
      <h3 id="ptg-form-title"></h3>
      <fieldset>
        <label for="ptg-topic">Tema ou pedido</label>
        <textarea id="ptg-topic" name="topic" rows="4" required maxlength="4000" placeholder="Ex.: Explique como planejar uma horta em um apartamento."></textarea>
        <div class="ptg-fields">
          <div>
            <label for="ptg-model">Modelo local de IA</label>
            <select id="ptg-model" name="model" required></select>
          </div>
          <div>
            <label for="ptg-count">Quantidade de slides</label>
            <select id="ptg-count" name="count"></select>
          </div>
        </div>
      </fieldset>
      <div class="ptg-feedback">
        <p role="status" id="ptg-status" aria-live="polite"></p>
        <button type="button" id="ptg-reload" hidden>Atualizar modelos</button>
      </div>
      <footer class="ptg-footer">
        <button type="button" id="ptg-back">Voltar à galeria</button>
        <button type="button" id="ptg-cancel" hidden>Cancelar geração</button>
        <button class="ptg-primary" type="submit" id="ptg-generate">Gerar apresentação</button>
      </footer>
    </form>`;

  const find = (id) => dialog.querySelector(`#ptg-${id}`);
  const browse = dialog.querySelector(".ptg-browse");
  const form = dialog.querySelector(".ptg-form");
  const topic = find("topic");
  const model = find("model");
  const count = find("count");
  const status = find("status");
  const retry = find("reload");
  const submit = find("generate");
  const back = find("back");
  const cancel = find("cancel");
  const previous = find("prev");
  const next = find("next");
  const previewLabel = find("preview-label");
  const mainPreview = find("main-preview");
  const choices = dialog.querySelector(".ptg-choices");
  const thumbnailButtons = [];
  const decks = presentationTemplates.map((template) => {
    const specs = samples[template.id];
    const slides = specs.map((spec, index) =>
      composeSlide(spec, { ...template, index, total: specs.length }),
    );
    return { assets: [], css: "", theme: template.theme, slides };
  });
  let templateIndex = 0;
  let slideIndex = 1;
  let modelLoad = 0;
  let modelSelection = "";
  let generation;

  const observer = new ResizeObserver((entries) => {
    for (const { target, contentRect } of entries)
      target.style.setProperty("--ptg-scale", contentRect.width / WIDTH);
  });

  function mountPreview(container, deck, index) {
    const frame = document.createElement("iframe");
    frame.setAttribute("sandbox", "");
    frame.setAttribute("aria-hidden", "true");
    frame.tabIndex = -1;
    frame.srcdoc = previewHtml(deck.slides[index], deck);
    container.replaceChildren(frame);
  }

  function showPreview() {
    const deck = decks[templateIndex];
    const sample = samples[presentationTemplates[templateIndex].id][slideIndex];
    mountPreview(mainPreview, deck, slideIndex);
    previewLabel.textContent = `${slideIndex + 1} de ${deck.slides.length} · ${sample.title}`;
    previous.disabled = slideIndex === 0;
    next.disabled = slideIndex === deck.slides.length - 1;
  }

  for (const [index, template] of presentationTemplates.entries()) {
    const card = document.createElement("article");
    card.className = "ptg-card";
    const viewport = document.createElement("div");
    viewport.className = "ptg-slide";
    mountPreview(viewport, decks[index], 1);
    observer.observe(viewport);
    const copy = document.createElement("div");
    const button = document.createElement("button");
    button.type = "button";
    button.className = "ptg-choice";
    button.textContent = template.name;
    button.setAttribute("aria-pressed", String(index === templateIndex));
    button.setAttribute("aria-controls", "ptg-main-preview");
    const description = document.createElement("p");
    description.textContent = template.description;
    description.id = `ptg-description-${template.id}`;
    button.setAttribute("aria-describedby", description.id);
    button.onclick = () => {
      if (templateIndex === index) return;
      thumbnailButtons[templateIndex].setAttribute("aria-pressed", "false");
      button.setAttribute("aria-pressed", "true");
      templateIndex = index;
      slideIndex = 1;
      showPreview();
    };
    thumbnailButtons.push(button);
    copy.append(button, description);
    card.append(viewport, copy);
    choices.append(card);
  }

  observer.observe(mainPreview);
  showPreview();
  for (let n = 1; n <= 12; n++)
    count.add(new Option(String(n), String(n), n === 5, n === 5));
  previous.onclick = () => {
    slideIndex--;
    showPreview();
  };
  next.onclick = () => {
    slideIndex++;
    showPreview();
  };

  function setStatus(message, error = false) {
    status.textContent = message;
    status.classList.toggle("ptg-error", error);
  }

  async function loadModels() {
    const request = ++modelLoad;
    model.disabled = true;
    submit.disabled = true;
    retry.hidden = true;
    model.replaceChildren(new Option("Carregando…", ""));
    setStatus("Carregando modelos locais…");
    try {
      const available = await models();
      if (request !== modelLoad) return;
      model.replaceChildren(
        ...available.map(({ id, label }) => new Option(label, id)),
      );
      if (!model.options.length) {
        model.add(new Option("Nenhum modelo local", ""));
        setStatus("Instale um modelo local no MLX-Pilot e atualize a lista.");
        retry.hidden = false;
        return;
      }
      if (available.some(({ id }) => id === modelSelection))
        model.value = modelSelection;
      model.disabled = false;
      submit.disabled = false;
      setStatus("");
    } catch (error) {
      if (request !== modelLoad) return;
      model.replaceChildren(new Option("Modelos indisponíveis", ""));
      setStatus(error?.message || "Falha ao carregar os modelos locais.", true);
      retry.hidden = false;
    }
  }

  function dismiss() {
    if (dismissOpenGallery !== dismiss) return;
    dismissOpenGallery = undefined;
    modelLoad++;
    generation?.abort();
    observer.disconnect();
    dialog.close();
    dialog.remove();
    if (opener?.isConnected) opener.focus();
  }

  find("close").onclick = dismiss;
  dialog.addEventListener("cancel", (event) => {
    event.preventDefault();
    dismiss();
  });
  find("continue").onclick = () => {
    find("form-title").textContent =
      `Gerar com ${presentationTemplates[templateIndex].name}`;
    browse.hidden = true;
    form.hidden = false;
    topic.focus();
    void loadModels();
  };
  back.onclick = () => {
    modelLoad++;
    if (model.value) modelSelection = model.value;
    form.hidden = true;
    browse.hidden = false;
    thumbnailButtons[templateIndex].focus();
  };
  retry.onclick = () => void loadModels();
  topic.oninput = () => topic.setCustomValidity("");
  cancel.onclick = () => {
    generation?.abort();
    cancel.disabled = true;
    setStatus("Cancelando geração…");
  };
  form.onsubmit = async (event) => {
    event.preventDefault();
    if (generation || !model.value) return;
    const request = topic.value.trim();
    if (!request) {
      topic.setCustomValidity("Informe um tema ou pedido para a apresentação.");
      topic.reportValidity();
      return;
    }
    const run = new AbortController();
    generation = run;
    const selectedModel = model.value;
    const slides = Number(count.value);
    const fields = form.querySelector("fieldset");
    fields.disabled = true;
    back.disabled = true;
    submit.disabled = true;
    cancel.hidden = false;
    setStatus("Iniciando a geração…");
    cancel.focus();
    try {
      await generate({
        template: presentationTemplates[templateIndex],
        model: selectedModel,
        request,
        count: slides,
        signal: run.signal,
        onProgress(message) {
          if (dialog.open && !run.signal.aborted) setStatus(message);
        },
      });
      if (dialog.open && !run.signal.aborted) {
        generation = undefined;
        dismiss();
      }
    } catch (error) {
      if (dialog.open && !run.signal.aborted)
        setStatus(error?.message || "Falha ao gerar a apresentação.", true);
    } finally {
      generation = undefined;
      if (dialog.open) {
        if (run.signal.aborted) setStatus("Geração cancelada.");
        fields.disabled = false;
        back.disabled = false;
        submit.disabled = false;
        cancel.hidden = true;
        cancel.disabled = false;
        submit.focus();
      }
    }
  };

  document.body.append(dialog);
  dismissOpenGallery = dismiss;
  dialog.showModal();
  thumbnailButtons[templateIndex].focus({ preventScroll: true });
}
