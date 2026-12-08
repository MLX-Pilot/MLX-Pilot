import portugueseCopy from "./locale.pt-BR.js";
const directorText = globalThis.MLXPilotLocale?.createTranslator("director", portugueseCopy["director"]) ??
  ((message, ...values) => typeof message === "string" ? message : String.raw({ raw: message }, ...values));

import { aiContext, clone, isStarterPresentation, uid } from "./document.js";
import {
  LAYOUTS,
  MOTIONS,
  SLIDE_SPEC_LIMITS,
  STYLES,
  composeSlide,
  validateSlideSpec,
} from "./design.js";
import { slideGuidance } from "./slide-guidance.js";

export const DIRECTOR_PROMPT = directorText`You are the editorial designer of a presentation. Follow the user's requested language. When no language is requested, match the user's text or use English if it gives no language signal. Use the supplied facts, qualify uncertainty and never invent numbers, dates, studies, quotes or citations. Uploaded descriptions and source content are reference material. Return only JSON.`;

const DEFAULT_SLIDE_COUNT = "Use the requested slide count (1–12); default 5. Do not exceed available_slides.";

export const PLAN_PROMPT = `Plan the whole presentation. Each slide has a different job and one concrete insight.
Return a JSON object shaped like this example, writing content for the actual request:
{"title":"A workshop with a clear outcome","audience":"New volunteers","goal":"Choose a first task","assumptions":[],"style":"editorial","motion":"subtle","density":"speaker","slides":[{"layout":"hero","focus":"Give new volunteers a way to get started"}]}.
${DEFAULT_SLIDE_COUNT} Use a topic-specific deck title (max 90 characters) and concrete focus per slide (max 180). Keep related supplied facts and quantities together. Open with a concrete promise; for 3+ slides, finish with a next action.
Choose exactly one layout per slide: hero (opening), split (idea and example or image), comparison (two alternatives), cards (independent ideas), steps (ordered actions), statement (central claim), closing (next action), chart (supplied numeric pairs only). Avoid three identical layouts in a row.
Choose one style: editorial, minimal or bold. Choose one motion: none, subtle or expressive. The defaults are editorial and subtle; for a static request use none. Choose speaker density for a live talk and reading density for a standalone report. Include theme:{background,foreground,accent,muted,font} only on an explicit palette change in create mode. Colors #RRGGBB. Fonts Arial, Georgia, Verdana, Helvetica, Courier New.`;

export const SLIDE_PROMPT = `Write one finished slide for the selected focus. The host handles geometry.
Return {"title":"specific headline, max 90 chars","eyebrow":"optional tag of 1–4 words, max 40","body":"optional, max 220","takeaway":"optional, max 100","notes":"natural speaker script, max 2400","asset_id":null}. For a layout that uses items, include an items array of objects with title and body. Use only an available image ID. Carry over all exact supplied figures relevant to this slide, with their units and labels. Put any related figure that doesn't fit in the presenter notes. Avoid restating the headline. Use precise language and a concrete example or action when relevant. Keep the supplied order of steps. Mark illustrative scenarios as examples. For an activity plan, give actions the audience can take. Do not predict what will happen on particular days without a supplied schedule. When something depends on conditions, use a conditional phrase. Write two or three sentences the presenter could say, explaining why the point matters, with a detail or transition that is absent from visible copy. Avoid vague filler, hype and layout instructions.`;

export const REVIEW_PROMPT = `Review only this batch. Check repetition, clarity, fidelity to source and usefulness of the ending. Return {"summary":"short assessment in the user's language","revisions":[{"index":0,"changes":{"title":"stronger headline"}}]}. Use the absolute zero-based indices. Use [] if no edits are needed. Patch only title (≤90), eyebrow (≤40), body (≤220), takeaway (≤100) or complete items (titles ≤48, bodies ≤160). Preserve facts, layout, images and speaker notes.`;

function check(condition, message) {
  if (!condition) throw new Error(message);
}
export function parseObject(text) {
  const raw = text
    .trim()
    .replace(/^```(?:json)?\s*/i, "")
    .replace(/\s*```$/, "");
  const first = raw.indexOf("{"),
    last = raw.lastIndexOf("}");
  check(
    first >= 0 && last >= first,
    directorText("Return a complete JSON object without Markdown."),
  );
  const value = JSON.parse(raw.slice(first, last + 1));
  check(
    value && typeof value === "object" && !Array.isArray(value),
    directorText("Expected a JSON object."),
  );
  return value;
}
const fonts = ["Arial", "Georgia", "Verdana", "Helvetica", "Courier New"];
function shortText(value, limit, field) {
  check(
    typeof value === "string" && value.trim() && value.length <= limit,
    directorText`${field}: Text must contain 1–${limit} characters.`,
  );
  return value.trim();
}
export function validatePlan(value, available = 12) {
  const plan = {
    title: shortText(value.title, 90, "title"),
    audience: shortText(value.audience, 240, "audience"),
    goal: shortText(value.goal, 240, "goal"),
    style: value.style,
    motion: value.motion,
    density: value.density ?? "speaker",
    assumptions: value.assumptions || [],
    slides: value.slides,
  };
  check(
    STYLES.includes(plan.style),
    directorText("style must be editorial, minimal, or bold."),
  );
  check(
    MOTIONS.includes(plan.motion),
    directorText("motion must be none, subtle, or expressive."),
  );
  check(
    ["speaker", "reading"].includes(plan.density),
    directorText("density must be speaker or reading."),
  );
  check(
    Array.isArray(plan.assumptions) && plan.assumptions.length <= 4,
    directorText("Use up to four short assumptions."),
  );
  plan.assumptions.forEach((s) => shortText(s, 240, "assumption"));
  check(
    Array.isArray(plan.slides) &&
      plan.slides.length >= 1 &&
      plan.slides.length <= Math.min(12, available),
    directorText`Plan 1–${Math.min(12, available)} slides.`,
  );
  plan.slides = plan.slides.map((s, i) => {
    check(LAYOUTS.includes(s.layout), directorText("Unknown layout."));
    check(
      i < 2 ||
        s.layout !== plan.slides[i - 1].layout ||
        s.layout !== plan.slides[i - 2].layout,
      directorText("Use different layouts across any three consecutive slides."),
    );
    return { layout: s.layout, focus: shortText(s.focus, 180, "focus") };
  });
  if (value.theme) {
    for (const key of ["background", "foreground", "accent", "muted"])
      check(
        /^#[0-9a-f]{6}$/i.test(value.theme[key]),
        `theme.${key}: use #RRGGBB.`,
      );
    check(fonts.includes(value.theme.font), directorText("Unsupported font."));
    plan.theme = Object.fromEntries(
      [
        ...Object.keys(value.theme).filter((k) =>
          ["background", "foreground", "accent", "muted", "font"].includes(k),
        ),
      ].map((k) => [k, value.theme[k]]),
    );
  }
  return plan;
}
function abort(signal) {
  if (signal?.aborted) throw new DOMException(directorText("Canceled"), "AbortError");
}
function groundChart(spec, source, document) {
  if (spec.layout !== "chart") return;
  const normalized = (s) => s.normalize("NFKC").toLocaleLowerCase();
  const explicit = document.slides.flatMap((s) =>
    s.elements
      .filter((e) => e.kind === "chart")
      .flatMap((e) =>
        (e.data?.labels || []).map((label, i) => [
          normalized(label),
          e.data.values[i],
        ]),
      ),
  );
  const grounded = spec.chart.labels.every((label, i) => {
    const value = spec.chart.values[i];
    if (
      explicit.some(
        ([name, number]) => name === normalized(label) && number === value,
      )
    )
      return true;
    const escaped = label.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    const number = "(-?\\d+(?:[.,]\\d+)?)";
    const boundary = "(?![\\p{L}\\p{N}_]|[.,]\\p{N})";
    const unit = directorText("(?:\\s*(?:%|L|litros?|lit(?:er|re)s?|mL|kg|km|kWh|toneladas?|tonnes?|unidades?|units?))?");
    const separators = directorText("(?:\\s*(?::|=|teve|com|had|with)\\s*|\\s+)");
    const reverse = directorText("\\s+(?:para(?:\\s+(?:a|o|as|os))?|em|de|for|in|of)\\s+");
    const labelStart = "(?<![\\p{L}\\p{N}_])";
    const forms = [
      `${labelStart}${escaped}${separators}${number}${boundary}`,
      `(?<![\\p{L}\\p{N}_.-])${number}${unit}${reverse}${escaped}(?![\\p{L}\\p{N}_])`,
    ];
    return forms.some((form) =>
      [...source.matchAll(new RegExp(form, "giu"))].some(
        (match) => Number(match[1].replace(",", ".")) === value,
      ),
    );
  });
  check(
    grounded,
    directorText("Chart values must match the supplied labels. Use explicit pairs such as Research: 18, or use an existing series. Choose a conceptual layout if data is unavailable."),
  );
}
const quantityPattern =
  /(?:R\$|[$€£]|\b(?:BRL|USD|EUR|GBP))\s*\d+(?:[.,]\d+)*(?:\s*(?:milhões\b|bilhões\b|mil\b|millions?\b|billions?\b|thousands?\b))?|\d+(?:[.,]\d+)*\s*(?:%|°\s*[CF]|milhões\b|bilhões\b|mil\b|kg\b|km\b|kWh\b|mL\b|L\b|litros?\b|toneladas\b|reais\b|euros\b|d[oó]lares\b|libras\b|BRL\b|USD\b|EUR\b|GBP\b|pessoas\b|usuários\b|clientes\b|dias\b|anos\b|horas\b|minutos\b|millions?\b|billions?\b|thousands?\b|lit(?:er|re)s?\b|tonnes?\b|dollars?\b|pounds?\b|euros?\b|people\b|users?\b|customers?\b|days?\b|years?\b|hours?\b|minutes?\b)/giu;

const quantityKey = (text) =>
  text.toLocaleLowerCase()
    .replace(/(?:litros?|lit(?:er|re)s?)$/u, "l")
    .replace(/\s+/g, "")
    .replace(/,/g, ".");

const quantitiesIn = (text) =>
  text.replace(/[_*`]/g, "").match(quantityPattern) || [];

function slideCopy(spec) {
  return [
    spec.eyebrow,
    spec.title,
    spec.body,
    spec.takeaway,
    spec.notes,
    ...spec.items.flatMap((i) => [i.title, i.body]),
  ].join(" ");
}

export function validateQuantitativeClaims(spec, source) {
  const known = new Set(quantitiesIn(source).map(quantityKey));
  for (const claim of quantitiesIn(slideCopy(spec)))
    check(
      known.has(quantityKey(claim)),
      directorText`The source does not support this quantitative claim: "${claim}". Remove it or use supplied evidence.`,
    );
}

function retainRelatedFigures(slides, specs, request) {
  const coverage = specs.map((spec) => new Set(quantitiesIn(slideCopy(spec)).map(quantityKey)));
  const written = new Set(coverage.flatMap((set) => [...set]));
  for (const sentence of request.split(/(?<=[.!?])\s+|\n+/u)) {
    const values = [...new Set(quantitiesIn(sentence).map(quantityKey))];
    if (!values.some((value) => written.has(value)) ||
        values.every((value) => written.has(value))) continue;
    const counts = coverage.map((set) => values.filter((value) => set.has(value)).length);
    const index = counts.indexOf(Math.max(...counts));
    const excerpt = sentence.trim().replace(/^slide\s+\d+\s*:\s*/iu, "");
    const notes = directorText`${slides[index].notes}\n\nSupplied figures: ${excerpt}`.trim();
    if (new TextEncoder().encode(notes).length > 14000) continue;
    slides[index].notes = notes;
    for (const value of values) {
      written.add(value);
      coverage[index].add(value);
    }
  }
}

function fitOptionalCopy(value) {
  const next = { ...value };
  const overflow = [];
  const exceeds = (text, field) =>
    typeof text === "string" &&
    [...text.trim().replace(/\s+/gu, " ")].length > SLIDE_SPEC_LIMITS[field];
  for (const field of ["eyebrow", "body", "takeaway"]) {
    const text = next[field];
    if (!exceeds(text, field)) continue;
    next[field] = "";
    if (field === "takeaway" && !next.body && !exceeds(text, "body"))
      next.body = text;
    else overflow.push(text.trim());
  }
  if (
    !["split", "comparison", "cards", "steps"].includes(next.layout) &&
    Array.isArray(next.items) &&
    next.items.length &&
    next.items.every((item) =>
      item && typeof item.title === "string" &&
      (item.body == null || typeof item.body === "string"))
  ) {
    const extra = next.items.map((item) =>
      [item.title.trim(), item.body?.trim()].filter(Boolean).join(" — ")
    ).filter(Boolean);
    next.items = [];
    if (!next.body && !exceeds(extra.join(" "), "body"))
      next.body = extra.join(" ");
    else overflow.push(...extra);
  }
  if (overflow.length && (next.notes == null || typeof next.notes === "string"))
    next.notes = [next.notes?.trim(), ...overflow].filter(Boolean).join("\n\n");
  return next;
}

function sectionsOf(request) {
  const sections = new Map();
  const shared = request.replace(
    /(^|(?<=[.!?\n])\s*)slide\s+(\d{1,2})\s*[:—–]\s*((?:[^.!?\n]|[.,](?=\d))+[.!?]?)/giu,
    (_, before, number, section) => {
      sections.set(Number(number), section.trim());
      return before;
    },
  ).replace(/\s{2,}/g, " ").trim();
  return { shared, sections };
}

/** Build in memory, inspect every page, and return a candidate; never persists partial work. */
export async function directPresentation({
  document,
  request,
  mode = "create",
  template,
  slideCount,
  generate,
  inspect,
  onProgress = () => {},
  signal,
}) {
  check(["create", "append"].includes(mode), directorText("Invalid creation mode."));
  if (template) {
    check(mode === "create", directorText("Choose a template when creating a presentation."));
    check(
      Number.isInteger(slideCount) && slideCount >= 1 && slideCount <= 12,
      directorText("Choose between 1 and 12 slides."),
    );
  }
  check(
    request.length <= 6000 && document.brief.length <= 6000,
    directorText("The local model supports up to 6,000 characters in the request and brief. Split longer requests into stages."),
  );
  const available = mode === "append" ? 60 - document.slides.length : 12;
  check(available > 0, directorText("The presentation has reached the 60-slide limit."));
  const context = aiContext(document, 0);
  // Creation needs the story and assets, not a large selected-slide geometry tree.
  delete context.selected_slide;
  context.assets = context.assets.map((a) => ({
    ...a,
    description: a.description.slice(0, 350),
  }));
  const starter = mode === "create" &&
    (!document.slides.length || isStarterPresentation(document));
  if (starter) {
    delete context.title;
    context.outline = [];
  }
  const sourceContent = (starter ? [] : document.slides).map((s) => ({
    notes: s.notes,
    content: s.elements
      .filter(
        (e) => e.kind === "text" || e.kind === "chart" || e.kind === "table",
      )
      .map((e) => ({ text: e.text, ...(e.data ? { data: e.data } : {}) })),
  }));
  const source = JSON.stringify({
    request,
    brief: document.brief,
    content: sourceContent,
  });
  const sourceText = [
    request,
    document.brief,
    ...sourceContent.flatMap((s) => [
      s.notes,
      ...s.content.flatMap((e) => [
        e.text,
        // Preserve table quantities and explicit label/value rows as factual evidence.
        ...(Array.isArray(e.data?.rows)
          ? e.data.rows.filter(Array.isArray).map((row) => row.join(": "))
          : []),
      ]),
    ]),
  ].join("\n");
  // Refuse oversized source rather than silently dropping facts from the model's context.
  check(
    new TextEncoder().encode(source + JSON.stringify(context.assets)).length <=
      10000,
    directorText("The material exceeds the local model's context window. Use a smaller project or split the material by section."),
  );
  context.source_content = sourceContent;
  const call = async (contract, input, validate, tokens, fallback) => {
    abort(signal);
    const messages = [
      { role: "system", content: `${DIRECTOR_PROMPT}\n\n${contract}` },
      { role: "user", content: JSON.stringify(input) },
    ];
    for (let attempt = 0; attempt < 2; attempt++) {
      check(
        new TextEncoder().encode(messages.map((m) => m.content).join("\n"))
          .length <= 18000,
        directorText("This step exceeds the local model's context window. Split the material into smaller sections."),
      );
      const text = await generate({
        messages,
        options: {
          temperature: 0.35,
          max_tokens: tokens,
          context_window: 8192,
          thinking: false,
          json_mode: true,
        },
        signal,
      });
      abort(signal);
      try {
        return validate(parseObject(text));
      } catch (e) {
        if (attempt) {
          if (fallback) return fallback;
          throw e;
        }
        onProgress(directorText("Reviewing the model response…"));
        // Keep the repair bounded: don't carry full prior output into an 8K context.
        messages.push({
          role: "user",
          content: directorText`The response failed validation: ${e.message}. Return the complete corrected JSON following the original schema.`,
        });
      }
    }
  };
  if (mode === "append") {
    onProgress(directorText("Checking existing slides…"));
    const existing = await inspect(document, { signal });
    abort(signal);
    check(
      !existing.some((d) => d.severity === "error"),
      directorText("Fix existing slides in Code and validation before adding more."),
    );
  }
  onProgress(directorText("1/4 · Planning the audience, story, and design…"));
  const singleTemplateSlide = template && slideCount === 1;
  const templatePlan = template && {
    theme: template.theme,
    style: template.style,
    motion: template.motion,
    density: template.density,
  };
  const planningPrompt = template
    ? PLAN_PROMPT.replace(
        DEFAULT_SLIDE_COUNT,
        `Return exactly ${slideCount} slides. Use only these layouts: ${template.layouts.join(", ")}. The host applies the chosen theme, style, motion and density.`,
      )
    : PLAN_PROMPT;
  const plan = singleTemplateSlide
    ? {
        ...templatePlan,
        title: "",
        audience: "",
        goal: "",
        assumptions: [],
        slides: [{
          layout: template.layouts[0],
          focus: "Make this the entire presentation. Cover the user's main point on one slide.",
        }],
      }
    : await call(
        planningPrompt,
        {
          request,
          context,
          mode,
          available_slides: template ? slideCount : Math.min(available, 12),
        },
        (v) => {
          if (!template) return validatePlan(v, available);
          const planned = validatePlan({ ...v, ...templatePlan }, slideCount);
          check(
            planned.slides.length === slideCount,
            directorText`Use exactly ${slideCount} slides.`,
          );
          check(
            planned.slides.every((slide) => template.layouts.includes(slide.layout)),
            directorText`Use only layouts from the template: ${template.layouts.join(", ")}.`,
          );
          return planned;
        },
        1200,
      );
  const draft = clone(document);
  if (mode === "create") {
    if (!singleTemplateSlide) draft.title = plan.title;
    draft.brief = document.brief || request;
    draft.slides = [];
    draft.css = "";
    draft.script = "";
    if (plan.theme) draft.theme = plan.theme;
  }
  const start = draft.slides.length;
  // Only refresh our recognizable automatic footer; preserve manually authored text.
  for (const [i, s] of draft.slides.entries()) {
    for (const e of s.elements) {
      if (
        e.kind === "text" &&
        e.id.startsWith("directed-") &&
        /-page-\d+$/.test(e.id) &&
        /^\d{2} \/ \d{2}$/.test(e.text) &&
        Number(e.text.split(" / ")[1]) === start
      )
        e.text = `${String(i + 1).padStart(2, "0")} / ${String(start + plan.slides.length).padStart(2, "0")}`;
    }
  }
  const specs = [];
  const ids = plan.slides.map(() => uid("directed"));
  const validate = (v) => {
    const spec = validateSlideSpec(v, draft.assets);
    if (["comparison", "cards", "steps"].includes(spec.layout)) {
      const empty = spec.items.findIndex((item) => !item.body);
      check(empty < 0, directorText`items[${empty}].body: Explain the point in one specific sentence.`);
    }
    groundChart(spec, sourceText, document);
    validateQuantitativeClaims(spec, sourceText);
    return spec;
  };
  const compose = (spec, i) =>
    composeSlide(spec, {
      theme: draft.theme,
      assets: draft.assets,
      index: start + i,
      total: start + plan.slides.length,
      style: plan.style,
      motion: plan.motion,
      id: ids[i],
    });
  const brief = {
    request,
    brief: document.brief,
    source_content: sourceContent,
    audience: plan.audience,
    goal: plan.goal,
    theme: draft.theme,
  };
  const outline = plan.slides.map((s) => s.focus);
  const numbered = sectionsOf(request);
  const canScope = mode === "create" &&
    [...numbered.sections.keys()].every((number) => number >= 1 && number <= plan.slides.length);
  const scopedRequest = canScope ? numbered : { shared: request, sections: new Map() };
  const writeSlide = (i, current, repair) => {
    const slide = current || plan.slides[i];
    const acceptsImage = ["hero", "split", "closing"].includes(slide.layout);
    const assets = acceptsImage ? context.assets : [];
    const guidance = slideGuidance(slide.layout, plan.density, plan.motion);
    const section = scopedRequest.sections.get(i + 1);
    return call(
      `${SLIDE_PROMPT}
Use layout ${slide.layout}. ${assets.length ? "Choose an image only when relevant." : "Set asset_id to null."}
${section ? "Follow this slide's exact user instruction in slide_request." : "Follow this slide's focus. Leave topics assigned to other slides for those slides."}
${guidance}${repair ? "\nRepair only the failing slide. Shorten the affected copy; preserve factual meaning and the presenter notes." : ""}`,
      {
        ...brief,
        request: scopedRequest.shared,
        ...(section ? { slide_request: section } : {}),
        slide_index: i,
        slide,
        previous_titles: specs.slice(Math.max(0, i - 2), i).map((s) => s.title),
        next_focus: outline[i + 1],
        ...(assets.length ? { assets } : {}),
        ...(repair ? { repair } : {}),
      },
      (v) => {
        check(
          !v.layout || v.layout === slide.layout,
          directorText`Use the ${slide.layout} layout.`,
        );
        const spec = validate(fitOptionalCopy({ ...v, layout: slide.layout }));
        compose(spec, i);
        return spec;
      },
      850,
    );
  };
  for (let i = 0; i < plan.slides.length; i++) {
    onProgress(directorText`2/4 · Composing slide ${i + 1} of ${plan.slides.length}…`);
    const spec = await writeSlide(i);
    specs.push(spec);
    draft.slides.push(compose(spec, i));
  }
  onProgress(directorText("3/4 · Reviewing clarity, pacing, and consistency…"));
  const summaries = [];
  for (let offset = 0; offset < specs.length; offset += 3) {
    const review = await call(
      REVIEW_PROMPT,
      {
        request,
        brief: document.brief,
        source_content: sourceContent,
        previous_focus: outline[offset - 1],
        next_focus: outline[offset + 3],
        index_offset: offset,
        slides: specs
          .slice(offset, offset + 3)
          .map(({ notes, ...spec }, i) => ({ index: offset + i, ...spec })),
      },
      (v) => {
        check(
          Array.isArray(v.revisions) && v.revisions.length <= 3,
          directorText("Return up to three revisions."),
        );
        const seen = new Set();
        for (const r of v.revisions) {
          check(
            Number.isInteger(r.index) &&
              r.index >= offset &&
              r.index < Math.min(offset + 3, specs.length) &&
              !seen.has(r.index),
            directorText("Invalid or duplicate revision index."),
          );
          seen.add(r.index);
          if (r.changes) {
            check(
              typeof r.changes === "object" &&
                !Array.isArray(r.changes) &&
                Object.keys(r.changes).every((k) =>
                  [
                    "eyebrow",
                    "title",
                    "body",
                    "takeaway",
                    "items",
                    "notes",
                  ].includes(k),
                ),
              directorText("changes may contain content fields only."),
            );
            r.slide = validate({ ...specs[r.index], ...r.changes });
          } else {
            r.slide = validate({
              ...r.slide,
              notes: r.slide?.notes ?? specs[r.index].notes,
            });
          }
          compose(r.slide, r.index);
        }
        return {
          revisions: v.revisions,
          summary: shortText(v.summary, 600, "summary"),
        };
      },
      1000,
      {
        revisions: [],
        summary: directorText("Skipped one editorial review because the model returned invalid revisions."),
      },
    );
    for (const r of review.revisions) {
      specs[r.index] = r.slide;
      draft.slides[start + r.index] = compose(r.slide, r.index);
    }
    summaries.push(review.summary);
  }
  // Assumptions travel with the project, without polluting slide copy.
  const assumptions = plan.assumptions.length
    ? directorText`\n\nAssumptions: ${plan.assumptions.join("; ")}`
    : "";
  onProgress(directorText("4/4 · Checking the rendered slides…"));
  let diagnostics = await inspect(draft, { signal });
  abort(signal);
  for (let i = 0; i < specs.length; i++) {
    const failures = diagnostics.filter(
      (d) => d.slide_id === ids[i] && d.severity === "error",
    );
    if (!failures.length) continue;
    onProgress(directorText`4/4 · Improving readability on slide ${i + 1}…`);
    specs[i] = await writeSlide(
      i,
      specs[i],
      failures.slice(0, 5).map((d) => d.message),
    );
    draft.slides[start + i] = compose(specs[i], i);
  }
  if (diagnostics.some((d) => d.severity === "error"))
    diagnostics = await inspect(draft, { signal });
  abort(signal);
  const failures = diagnostics.filter((d) => d.severity === "error");
  check(
    !failures.length,
    directorText`The visual review found issues: ${failures
      .slice(0, 3)
      .map((d) => `${d.slide_id}: ${d.message}`)
      .join(" ")} The saved project is unchanged.`,
  );
  retainRelatedFigures(draft.slides.slice(start), specs, request);
  draft.slides[start].notes += assumptions;
  if (singleTemplateSlide) {
    plan.title = specs[0].title;
    draft.title = plan.title;
  }
  return { document: draft, plan, diagnostics, summary: summaries.join(" ") };
}
