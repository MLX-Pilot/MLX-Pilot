import portugueseCopy from "./locale.pt-BR.js";
const playerText = globalThis.MLXPilotLocale?.createTranslator("player", portugueseCopy["player"]) ??
  ((message, ...values) => typeof message === "string" ? message : String.raw({ raw: message }, ...values));

import {
  WIDTH,
  HEIGHT,
  escapeHtml,
  presentationCss,
  slideMarkup,
} from "./document.js";

const playerCss = `
@layer studio-viewport {
  @media screen {
    html, body {
      margin: 0 !important; padding: 0 !important; overflow: hidden !important;
      position: static !important; transform: none !important;
    }
    #studio-viewport { position: fixed !important; inset: 0 0 42px !important; overflow: hidden !important; }
    #studio-stage {
      position: absolute !important; top: 50% !important; left: 50% !important;
      width: ${WIDTH}px !important; height: ${HEIGHT}px !important;
      box-sizing: border-box !important; margin: 0 !important; padding: 0 !important;
      border: 0 !important; overflow: hidden !important;
      transform: translate(-50%, -50%) scale(var(--studio-scale, 1)) !important;
      transform-origin: center !important;
      translate: none !important; rotate: none !important; scale: none !important;
    }
    #studio-stage > [hidden] { display: none !important; }
  }
  #studio-notes[hidden], #studio-controls > [hidden] { display: none !important; }
  @media print {
    html, body { margin: 0 !important; padding: 0 !important; overflow: visible !important; }
    #studio-viewport, #studio-stage { position: static !important; overflow: visible !important; transform: none !important; }
    #studio-stage > .studio-page { display: block !important; break-inside: avoid; break-after: page; }
    #studio-stage > .studio-page:last-child { break-after: auto; }
    #studio-controls, #studio-notes { display: none !important; }
    #studio-stage, #studio-stage * {
      animation: none !important; transition: none !important;
      print-color-adjust: exact;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    #studio-stage > .studio-page { animation: none !important; transition: none !important; }
  }
}
body { background: #101116; }
.studio-page[data-transition=fade] { animation: studio-fade .4s both; }
.studio-page[data-transition=slide] { animation: studio-page .4s both; }
@keyframes studio-page { from { opacity: 0; transform: translateX(35px); } }
#studio-controls {
  position: fixed; inset: auto 0 0; height: 42px;
  display: flex; align-items: center; justify-content: center; gap: 5px;
  color: #e8edf5; background: #101116;
  font: 13px/1.4 system-ui, sans-serif;
}
#studio-controls button {
  height: 32px; padding: 0 9px; color: inherit; font: inherit;
  background: #242631; border: 1px solid #494d5b; border-radius: 5px; cursor: pointer;
}
#studio-controls button:disabled { opacity: .45; cursor: default; }
#studio-controls button:focus-visible { outline: 2px solid #b2ccff; outline-offset: 2px; }
#studio-position { min-width: 45px; text-align: center; font-variant-numeric: tabular-nums; }
#studio-notes {
  position: fixed; right: 8px; bottom: 50px; width: min(420px, calc(100% - 16px));
  max-height: min(55dvh, 480px); overflow: auto; overscroll-behavior: contain;
  padding: 16px; color: #e8edf5; background: #1c1e27; border: 1px solid #494d5b;
  border-radius: 8px; box-shadow: 0 8px 24px #0008; white-space: pre-wrap; overflow-wrap: anywhere;
  font: 15px/1.5 system-ui, sans-serif;
}
@page { size: ${WIDTH}px ${HEIGHT}px; margin: 0; }
`;

const playerScript = playerText`
const viewport = document.getElementById('studio-viewport');
const stage = document.getElementById('studio-stage');
const pages = [...stage.children];
const previous = document.getElementById('studio-prev');
const next = document.getElementById('studio-next');
const position = document.getElementById('studio-position');
const fullscreen = document.getElementById('studio-fullscreen');
const notesButton = document.getElementById('studio-notes-button');
const notes = document.getElementById('studio-notes');
let index = 0;

function fitStage() {
  const scale = Math.min(viewport.clientWidth / ${WIDTH}, viewport.clientHeight / ${HEIGHT});
  stage.style.setProperty('--studio-scale', scale);
}

function goTo(requested) {
  if (!pages.length) return;
  index = Math.max(0, Math.min(pages.length - 1, requested));
  pages.forEach((page, i) => {
    page.hidden = i !== index;
    page.firstElementChild.classList.toggle('active', i === index);
  });
  previous.disabled = index === 0;
  next.disabled = index === pages.length - 1;
  position.textContent = (index + 1) + ' / ' + pages.length;
  notes.textContent = pages[index].querySelector('template').content.textContent.trim() || 'Nenhuma nota neste slide.';
}

function toggleNotes() {
  notes.hidden = !notes.hidden;
  notesButton.setAttribute('aria-expanded', String(!notes.hidden));
}

async function toggleFullscreen() {
  try {
    if (document.fullscreenElement) await document.exitFullscreen();
    else await document.documentElement.requestFullscreen();
  } catch {
    // A viewer or operating system can block fullscreen.
  }
}

previous.addEventListener('click', () => goTo(index - 1));
next.addEventListener('click', () => goTo(index + 1));
notesButton.addEventListener('click', toggleNotes);
fullscreen.hidden = !document.fullscreenEnabled;
fullscreen.addEventListener('click', toggleFullscreen);
document.addEventListener('fullscreenchange', () => {
  fullscreen.setAttribute('aria-label', document.fullscreenElement ? 'Exit full screen' : 'Full screen');
});
addEventListener('keydown', (event) => {
  if (event.altKey || event.ctrlKey || event.metaKey || event.defaultPrevented) return;
  const key = event.key.toLowerCase();
  if (key === ' ' && event.target instanceof Element && event.target.closest('button')) return;
  if (['arrowright', ' ', 'pagedown'].includes(key)) goTo(index + 1);
  else if (['arrowleft', 'pageup'].includes(key)) goTo(index - 1);
  else if (key === 'home') goTo(0);
  else if (key === 'end') goTo(pages.length - 1);
  else if (key === 'f' && !fullscreen.hidden) toggleFullscreen();
  else if (key === 'n' || (key === 'escape' && !notes.hidden)) toggleNotes();
  else return;
  event.preventDefault();
});
new ResizeObserver(fitStage).observe(viewport);
fitStage();
goTo(0);
document.body.focus();
`;

export function exportHtml(doc) {
  const pages = doc.slides
    .map(
      (slide, index) =>
        `<div class="studio-page" data-transition="${escapeHtml(slide.transition || "none")}"${index ? " hidden" : ""}>${slideMarkup(slide, doc, true)}<template>${escapeHtml(slide.notes)}</template></div>`,
    )
    .join("\n");
  return new Blob(
    [playerText`<!doctype html>
<html lang="en-US">
<head>
  <meta charset="utf-8">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data: blob:; style-src 'unsafe-inline'; script-src 'unsafe-inline'; font-src data:;">
  <meta name="viewport" content="width=device-width,initial-scale=1">
  <title>${escapeHtml(doc.title)}</title>
  <style>${presentationCss(doc)}</style>
  <style>${playerCss}</style>
</head>
<body tabindex="0">
  <main id="studio-viewport" aria-label="Slides"><div id="studio-stage">${pages}</div></main>
  <nav id="studio-controls" aria-label="Presentation controls">
    <button id="studio-prev" type="button" aria-label="Previous slide" title="Previous slide (←)">←</button>
    <span id="studio-position" aria-live="polite"></span>
    <button id="studio-next" type="button" aria-label="Next slide" title="Next slide (→)">→</button>
    <button id="studio-notes-button" type="button" aria-controls="studio-notes" aria-expanded="false" title="Speaker notes (N)">Notes</button>
    <button id="studio-fullscreen" type="button" aria-label="Full screen" title="Full screen (F)">⛶</button>
  </nav>
  <aside id="studio-notes" aria-label="Speaker notes" tabindex="0" hidden></aside>
  <script>${playerScript}</script>
</body>
</html>`],
    { type: "text/html" },
  );
}
