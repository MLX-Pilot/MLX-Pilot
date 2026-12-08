import portugueseCopy from "./locale.pt-BR.js";
const exportText = globalThis.MLXPilotLocale?.createTranslator("export", portugueseCopy["export"]) ??
  ((message, ...values) => typeof message === "string" ? message : String.raw({ raw: message }, ...values));

import pptxgen from "pptxgenjs";
import { jsPDF } from "jspdf";
import { toPng } from "html-to-image";
import { previewHtml, WIDTH, HEIGHT } from "./document.js";
import { auditDocument, auditSlide } from "./quality.js";
export { exportHtml } from "./player.js";
const color = (s) => (s || "#000000").slice(1);
function abortError() {
  return new DOMException(exportText("Operation canceled."), "AbortError");
}
function checkAbort(signal) {
  if (signal?.aborted) throw abortError();
}
function abortable(promise, signal) {
  if (!signal) return promise;
  checkAbort(signal);
  return new Promise((resolve, reject) => {
    const abort = () => reject(abortError());
    signal.addEventListener("abort", abort, { once: true });
    promise
      .then(resolve, reject)
      .finally(() => signal.removeEventListener("abort", abort));
  });
}
function requireQuality(diagnostics) {
  const errors = diagnostics.filter((item) => item.severity === "error");
  if (!errors.length) return;
  const error = new Error(
    exportText`Fix ${errors.length} issue(s) before exporting: ${errors
      .slice(0, 3)
      .map((item) => `${item.slide_id}/${item.element_id}: ${item.message}`)
      .join(" ")}`,
  );
  error.name = "PresentationQualityError";
  error.diagnostics = diagnostics;
  throw error;
}
export async function renderFrame(doc, slide, { signal } = {}) {
  checkAbort(signal);
  const frame = document.createElement("iframe");
  frame.setAttribute("sandbox", "allow-same-origin");
  frame.style.cssText =
    `position:fixed;left:-15000px;top:0;width:${WIDTH}px;height:${HEIGHT}px;border:0;`;
  let timeout;
  const ready = new Promise((resolve, reject) => {
    frame.onload = resolve;
    frame.onerror = () =>
      reject(new Error(exportText`Could not render ${slide.id}.`));
    timeout = setTimeout(
      () => reject(new Error(exportText`Rendering timed out for ${slide.id}.`)),
      15000,
    );
  });
  frame.srcdoc = previewHtml(slide, doc).replace(
    "</head>",
    "<style>*,*::before,*::after{animation:none!important;transition:none!important}</style></head>",
  );
  document.body.append(frame);
  try {
    await abortable(ready, signal);
    // Inline declarations also override an author's more specific !important animation rule.
    for (const node of frame.contentDocument.querySelectorAll("*")) {
      node.style?.setProperty("animation", "none", "important");
      node.style?.setProperty("transition", "none", "important");
    }
    await abortable(frame.contentDocument.fonts.ready, signal);
    await abortable(
      Promise.all([...frame.contentDocument.images].map((img) => img.decode())),
      signal,
    );
    checkAbort(signal);
    return frame;
  } catch (e) {
    frame.remove();
    throw e;
  } finally {
    clearTimeout(timeout);
    frame.onload = null;
    frame.onerror = null;
  }
}
export async function inspectPresentation(
  doc,
  { signal, onProgress = () => {} } = {},
) {
  const diagnostics = [];
  for (let index = 0; index < doc.slides.length; index++) {
    checkAbort(signal);
    const slide = doc.slides[index];
    const frame = await renderFrame(doc, slide, { signal });
    try {
      checkAbort(signal);
      diagnostics.push(...auditSlide(doc, slide, frame.contentDocument));
    } finally {
      frame.remove();
    }
    onProgress((index + 1) / doc.slides.length);
  }
  return diagnostics;
}
export async function screenshot(frame) {
  return toPng(frame.contentDocument.querySelector(".slide"), {
    pixelRatio: 2,
    width: WIDTH,
    height: HEIGHT,
    skipFonts: true,
    cacheBust: false,
  });
}
export async function exportPdf(doc, onProgress = () => {}, { signal } = {}) {
  requireQuality(
    await inspectPresentation(doc, {
      signal,
      onProgress: (progress) => onProgress(progress * 0.2),
    }),
  );
  const pdf = new jsPDF({
    orientation: "landscape",
    unit: "px",
    format: [WIDTH, HEIGHT],
    hotfixes: ["px_scaling"],
    compress: true,
  });
  for (let i = 0; i < doc.slides.length; i++) {
    checkAbort(signal);
    const frame = await renderFrame(doc, doc.slides[i], { signal });
    try {
      const png = await screenshot(frame);
      checkAbort(signal);
      if (i) pdf.addPage([WIDTH, HEIGHT], "landscape");
      pdf.addImage(png, "PNG", 0, 0, WIDTH, HEIGHT, undefined, "FAST");
    } finally {
      frame.remove();
    }
    onProgress(0.2 + 0.8 * ((i + 1) / doc.slides.length));
  }
  pdf.setProperties({
    title: doc.title,
    subject: `MLX Pilot revision ${doc.revision}`,
  });
  return pdf.output("blob");
}
export async function buildPptx(
  doc,
  { raster = false, onProgress = () => {}, signal } = {},
) {
  checkAbort(signal);
  // Editable PowerPoint uses structured styles, not the author's HTML stylesheet.
  const nativeDocument = {
    ...doc,
    css: "",
    slides: doc.slides.map((slide) => ({
      ...slide,
      elements: slide.elements.map((element) =>
        element.kind === "shape"
          ? {
              ...element,
              style: {
                ...element.style,
                fill: element.style?.fill || doc.theme.accent,
              },
            }
          : element,
      ),
    })),
  };
  requireQuality(
    raster
      ? await inspectPresentation(doc, { signal })
      : auditDocument(nativeDocument),
  );
  const pptx = new pptxgen();
  pptx.layout = "LAYOUT_WIDE";
  pptx.author = "MLX Pilot";
  pptx.subject = `Presentation Studio · revision ${doc.revision}`;
  pptx.title = doc.title;
  pptx.lang = exportText("en-US");
  pptx.theme = {
    headFontFace: doc.theme.font,
    bodyFontFace: doc.theme.font,
    lang: exportText("en-US"),
  };
  const scale = 13.333333 / WIDTH;
  for (let i = 0; i < doc.slides.length; i++) {
    checkAbort(signal);
    const s = doc.slides[i],
      slide = pptx.addSlide();
    slide.background = { color: color(s.background || doc.theme.background) };
    slide.addNotes(s.notes || "");
    if (raster) {
      const frame = await renderFrame(doc, s, { signal });
      try {
        slide.addImage({
          data: await screenshot(frame),
          x: 0,
          y: 0,
          w: 13.333333,
          h: 7.5,
        });
      } finally {
        frame.remove();
      }
    } else
      for (const e of s.elements) {
        const st = e.style || {},
          box = {
            x: e.x * scale,
            y: e.y * scale,
            w: e.w * scale,
            h: e.h * scale,
          };
        const font = {
          fontFace: doc.theme.font,
          fontSize: (st.fontSize || 32) * 0.75,
          bold: st.bold || false,
          italic: st.italic || false,
          color: color(st.color || doc.theme.foreground),
          align: st.align || "left",
          margin: 0,
          breakLine: false,
          transparency: (1 - (st.opacity ?? 1)) * 100,
        };
        if (e.kind === "text")
          slide.addText(e.text, {
            ...box,
            ...font,
            vertAlign: "top",
            ...(st.fill ? { fill: { color: color(st.fill) } } : {}),
          });
        else if (e.kind === "image") {
          let data = doc.assets.find((a) => a.id === e.asset_id)?.data_url;
          if (data) {
            const img = new Image();
            img.src = data;
            await img.decode();
            if (data.startsWith("data:image/webp")) {
              const canvas = document.createElement("canvas");
              canvas.width = img.naturalWidth;
              canvas.height = img.naturalHeight;
              canvas.getContext("2d").drawImage(img, 0, 0);
              data = canvas.toDataURL("image/png");
            }
            const ratio = Math.min(
                box.w / img.naturalWidth,
                box.h / img.naturalHeight,
              ),
              w = img.naturalWidth * ratio,
              h = img.naturalHeight * ratio;
            slide.addImage({
              data,
              x: box.x + (box.w - w) / 2,
              y: box.y + (box.h - h) / 2,
              w,
              h,
            });
          }
        } else if (e.kind === "shape")
          slide.addShape(st.radius ? "roundRect" : "rect", {
            ...box,
            fill: {
              color: color(st.fill || doc.theme.accent),
              transparency: (1 - (st.opacity ?? 1)) * 100,
            },
            line: { transparency: 100 },
            radius: st.radius || 0,
          });
        else if (e.kind === "chart")
          slide.addChart(
            pptx.ChartType.bar,
            [
              {
                name: e.text || exportText("Series"),
                labels: e.data.labels,
                values: e.data.values,
              },
            ],
            {
              ...box,
              catAxisLabelColor: color(doc.theme.foreground),
              valAxisLabelColor: color(doc.theme.muted),
              chartColors: [color(doc.theme.accent)],
              showLegend: false,
              showValue: true,
              showTitle: false,
              catAxisLabelFontSize: 16,
              valAxisLabelFontSize: 14,
              showCatName: false,
              showBorder: false,
              showSerName: false,
            },
          );
        else if (e.kind === "table")
          slide.addTable(e.data.rows, {
            ...box,
            ...font,
            fontSize: Math.min(font.fontSize, 20),
            border: { type: "solid", pt: 1, color: color(doc.theme.muted) },
            fill: color(doc.theme.background),
            margin: 8,
            autoPage: false,
          });
      }
    onProgress((i + 1) / doc.slides.length);
  }
  checkAbort(signal);
  return pptx;
}
export function download(blob, name) {
  const url = URL.createObjectURL(blob),
    a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
