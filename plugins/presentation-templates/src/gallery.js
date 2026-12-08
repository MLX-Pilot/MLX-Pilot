import portugueseCopy from "../../presentation-studio/src/locale.pt-BR.js";
const galleryText = globalThis.MLXPilotLocale?.createTranslator("gallery", portugueseCopy["gallery"]) ??
  ((message, ...values) => typeof message === "string" ? message : String.raw({ raw: message }, ...values));

import catalog from "../catalog.json" with { type: "json" };
import { composeSlide } from "../../presentation-studio/src/design.js";
import { WIDTH, previewHtml } from "../../presentation-studio/src/document.js";
import "./gallery.css";

export const presentationTemplates = catalog.map((template) => ({
  ...template,
  name: galleryText(template.name),
  description: galleryText(template.description),
}));

const samples = {
  "revista-campo": [
    {
      layout: "hero",
      eyebrow: galleryText("URBAN RESEARCH"),
      title: galleryText("Where does the city offer shade?"),
      body: galleryText("A guide to observing heat on walking routes."),
    },
    {
      layout: "split",
      eyebrow: galleryText("FIELD OBSERVATION"),
      title: galleryText("The same route changes throughout the day"),
      body: galleryText("Street orientation and building height affect where shade falls. Observe the same route at two different times."),
      items: [
        {
          title: galleryText("Early in the day"),
          body: galleryText("Mark the sidewalks shaded by trees and buildings."),
        },
        {
          title: galleryText("In the afternoon"),
          body: galleryText("Walk the route again and note the most exposed stretches."),
        },
      ],
    },
    {
      layout: "statement",
      eyebrow: galleryText("CONCLUSION"),
      title: galleryText("A shade map also shows how conditions change over time"),
      body: galleryText("Record the time of each observation to compare routes."),
    },
  ],
  "sala-decisao": [
    {
      layout: "hero",
      eyebrow: galleryText("SERVICE PROPOSAL"),
      title: galleryText("How can we shorten intake wait times?"),
      body: galleryText("Compare two ways to improve service during peak hours."),
    },
    {
      layout: "comparison",
      eyebrow: galleryText("TWO OPTIONS"),
      title: galleryText("Add intake staff or start intake earlier?"),
      items: [
        {
          title: galleryText("Add intake staff"),
          body: galleryText("Add one staff member at intake during peak hours."),
        },
        {
          title: galleryText("Start intake earlier"),
          body: galleryText("Collect the essential details before the person reaches the counter."),
        },
      ],
      takeaway: galleryText("Compare wait times and rework across the pilots."),
    },
    {
      layout: "closing",
      eyebrow: galleryText("NEXT DECISION"),
      title: galleryText("Run pilots on shifts with similar demand"),
      body: galleryText("Evaluate both approaches using the same criteria."),
    },
  ],
  "ritmo-oficina": [
    {
      layout: "statement",
      eyebrow: galleryText("PROTOTYPING WORKSHOP"),
      title: galleryText("Test an idea while it is easy to change"),
      body: galleryText("Make a paper prototype and see how someone else interprets it."),
    },
    {
      layout: "steps",
      eyebrow: galleryText("PRACTICAL EXERCISE"),
      title: galleryText("Run a test in three steps"),
      items: [
        { title: galleryText("Sketch"), body: galleryText("Draw the first version on paper.") },
        {
          title: "Observe",
          body: galleryText("Watch someone try a task without instructions."),
        },
        {
          title: galleryText("Revise"),
          body: galleryText("Revise the step where the person got stuck."),
        },
      ],
    },
    {
      layout: "closing",
      eyebrow: galleryText("NEXT ROUND"),
      title: galleryText("Bring one change to the next test"),
      body: galleryText("Record what changed and which problem the change should address."),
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
  dialog.innerHTML = galleryText`
    <header class="ptg-header">
      <h2 id="ptg-title">Presentation Template Gallery</h2>
      <button type="button" class="ptg-icon" id="ptg-close" aria-label="Close gallery">×</button>
    </header>
    <section class="ptg-browse" aria-label="Presentation templates">
      <div class="ptg-preview">
        <div class="ptg-slide" id="ptg-main-preview"></div>
        <div class="ptg-preview-nav">
          <button type="button" class="ptg-icon" id="ptg-prev" aria-label="Previous preview slide">←</button>
          <span id="ptg-preview-label" aria-live="polite"></span>
          <button type="button" class="ptg-icon" id="ptg-next" aria-label="Next preview slide">→</button>
        </div>
      </div>
      <div class="ptg-choices" role="group" aria-label="Choose a presentation template"></div>
      <footer class="ptg-footer">
        <button type="button" class="ptg-primary" id="ptg-continue">Use this template</button>
      </footer>
    </section>
    <form class="ptg-form" hidden>
      <h3 id="ptg-form-title"></h3>
      <fieldset>
        <label for="ptg-topic">Topic or request</label>
        <textarea id="ptg-topic" name="topic" rows="4" required maxlength="4000" placeholder="e.g., Explain how to plan an apartment garden."></textarea>
        <div class="ptg-fields">
          <div>
            <label for="ptg-model">Local AI model</label>
            <select id="ptg-model" name="model" required></select>
          </div>
          <div>
            <label for="ptg-count">Number of slides</label>
            <select id="ptg-count" name="count"></select>
          </div>
        </div>
      </fieldset>
      <div class="ptg-feedback">
        <p role="status" id="ptg-status" aria-live="polite"></p>
        <button type="button" id="ptg-reload" hidden>Refresh models</button>
      </div>
      <footer class="ptg-footer">
        <button type="button" id="ptg-back">Back to gallery</button>
        <button type="button" id="ptg-cancel" hidden>Cancel generation</button>
        <button class="ptg-primary" type="submit" id="ptg-generate">Generate presentation</button>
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
    previewLabel.textContent = galleryText`${slideIndex + 1} of ${deck.slides.length} · ${sample.title}`;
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
    model.replaceChildren(new Option(galleryText("Loading…"), ""));
    setStatus(galleryText("Loading local models…"));
    try {
      const available = await models();
      if (request !== modelLoad) return;
      model.replaceChildren(
        ...available.map(({ id, label }) => new Option(label, id)),
      );
      if (!model.options.length) {
        model.add(new Option(galleryText("No local models"), ""));
        setStatus(galleryText("Install a local model in MLX Pilot and refresh this list."));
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
      model.replaceChildren(new Option(galleryText("Models unavailable"), ""));
      setStatus(error?.message || galleryText("Could not load local models."), true);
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
      galleryText`Generate with ${presentationTemplates[templateIndex].name}`;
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
    setStatus(galleryText("Canceling generation…"));
  };
  form.onsubmit = async (event) => {
    event.preventDefault();
    if (generation || !model.value) return;
    const request = topic.value.trim();
    if (!request) {
      topic.setCustomValidity(galleryText("Enter a topic or request for the presentation."));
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
    setStatus(galleryText("Starting generation…"));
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
        setStatus(error?.message || galleryText("Could not generate the presentation."), true);
    } finally {
      generation = undefined;
      if (dialog.open) {
        if (run.signal.aborted) setStatus(galleryText("Generation canceled."));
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
