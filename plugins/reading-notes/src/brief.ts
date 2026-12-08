/** Deterministic bibliography, not a book-summary generator. Every catalog field
 * remains in the briefing and notes; display line breaks only affect layout. */
export type Book = {
  title: string;
  author: string;
  year: number | null;
  source: string;
};

export type ReadingLanguage = "en" | "pt-BR";

function firstPublished(book: Book, language: ReadingLanguage) {
  return language === "pt-BR"
    ? `Primeira publicação: ${book.year ?? "não informada"}`
    : `First published: ${book.year ?? "unknown"}`;
}

type Element = {
  id: string;
  kind: string;
  x: number;
  y: number;
  w: number;
  h: number;
  text?: string;
  style: Record<string, unknown>;
  animation?: string;
  delay_ms?: number;
};
type Slide = {
  id: string;
  background: string;
  transition: string;
  notes: string;
  elements: Element[];
};

export const readingTheme = {
  background: "#132a25",
  foreground: "#f8f4e8",
  accent: "#b5dd9b",
  muted: "#c2d0bb",
  font: "Georgia",
};
const pageInk = {
  background: "#f8f4e8",
  foreground: "#1c2921",
  accent: "#456444",
  muted: "#546258",
  rule: "#cdd3c5",
};
const coverInk = { ...readingTheme, rule: "#526557" };
const stage = { width: 1280, height: 720 };

/** Keep document titles below the host's 300-byte limit without broken UTF-8. */
export function projectTitle(query: string, language: ReadingLanguage = "en") {
  let result = language === "pt-BR" ? "Leituras: " : "Reading: ";
  let bytes = result.length;
  for (const char of query.trim()) {
    const point = char.codePointAt(0)!;
    const length = point < 128 ? 1 : point < 2048 ? 2 : point < 65536 ? 3 : 4;
    if (bytes + length > 290) return `${result}…`;
    result += char;
    bytes += length;
  }
  return result;
}

export function sourceNotes(
  books: Book[],
  offset = 0,
  language: ReadingLanguage = "en",
) {
  const author = language === "pt-BR" ? "Autoria" : "Author";
  const source = language === "pt-BR" ? "Fonte" : "Source";
  return books
    .map(
      (book, index) =>
        `${offset + index + 1}. ${book.title}\n${author}: ${book.author}\n${firstPublished(book, language)}\n${source}: ${book.source}`,
    )
    .join("\n\n");
}

type WordBreak = { offset: number; units: number };
type Word = { value: string; units: number; breaks?: WordBreak[] };
const glyphCache = new Map<string, number>();
const wordCache = new Map<string, Word[]>();

function glyphWidth(char: string): number {
  const cached = glyphCache.get(char);
  if (cached !== undefined) return cached;
  const point = char.codePointAt(0)!;
  let width = 0.67;
  // QuickJS executes inside the WASM fuel budget. Avoid Unicode-property regexes
  // in this hot path; classify each distinct glyph once, with ASCII first.
  if (point < 128) {
    if (point <= 32) width = 0.32;
    else if ("ilj.,:;'!|".includes(char)) width = 0.38;
    else if ("Ift".includes(char)) width = 0.46;
    else if (char === "W") width = 1.15;
    else if ("Mm@".includes(char)) width = 1.06;
    else if ("Hw%&".includes(char)) width = 0.94;
    else if (point >= 65 && point <= 90) width = 0.87;
    else if ("bdhknopqu0".includes(char)) width = 0.72;
  } else if (
    point === 0x200d ||
    point === 0xfe0f ||
    (point >= 0x0300 && point <= 0x036f) ||
    (point >= 0x1ab0 && point <= 0x1aff) ||
    (point >= 0x1dc0 && point <= 0x1dff) ||
    (point >= 0x20d0 && point <= 0x20ff) ||
    (point >= 0xfe20 && point <= 0xfe2f)
  )
    width = 0;
  else if (point > 0x2e7f) width = 1.08;
  else if ("ŒÆœæ—…".includes(char)) width = 1.14;
  else if (char.toUpperCase() === char && char.toLowerCase() !== char)
    width = 0.93;
  glyphCache.set(char, width);
  return width;
}

function wordsOf(value: string) {
  let words = wordCache.get(value);
  if (!words) {
    words = value
      .trim()
      .split(/\s+/u)
      .map((value) => {
        let units = 0;
        for (const char of value) units += glyphWidth(char);
        return { value, units };
      });
    wordCache.set(value, words);
  }
  return words;
}

function wordBreaks(word: Word) {
  if (word.breaks) return word.breaks;
  const points = [{ offset: 0, units: 0 }];
  let offset = 0;
  let units = 0;
  for (const char of word.value) {
    offset += char.length;
    units += glyphWidth(char);
    points.push({ offset, units });
  }
  word.breaks = points;
  return points;
}

// Conservative metrics plus explicit breaks keep HTML and editable PPTX aligned.
// Long unspaced titles (including CJK) wrap without dropping any code points.
function wrap(value: string, width: number, size: number, bold: boolean) {
  const limit = width / (size * (bold ? 1.04 : 1));
  const lines: string[] = [];
  let line = "";
  let lineUnits = 0;
  for (const word of wordsOf(value)) {
    const nextUnits = lineUnits + (line ? 0.32 : 0) + word.units;
    if (nextUnits <= limit) {
      line = line ? `${line} ${word.value}` : word.value;
      lineUnits = nextUnits;
      continue;
    }
    if (line) {
      lines.push(line);
      line = "";
      lineUnits = 0;
    }
    if (word.units <= limit) {
      line = word.value;
      lineUnits = word.units;
      continue;
    }
    const points = wordBreaks(word);
    const last = points.length - 1;
    let start = 0;
    while (start < last) {
      const base = points[start].units;
      let end = start + 1;
      let high = last;
      while (end < high) {
        const mid = Math.ceil((end + high) / 2);
        if (points[mid].units - base <= limit) end = mid;
        else high = mid - 1;
      }
      const chunk = word.value.slice(points[start].offset, points[end].offset);
      if (end === last) {
        line = chunk;
        lineUnits = points[end].units - base;
      } else lines.push(chunk);
      start = end;
    }
  }
  if (line) lines.push(line);
  return lines;
}

type Box = [x: number, y: number, width: number, height: number];
type TextStyle = {
  size: number;
  color: string;
  bold?: boolean;
  minSize?: number;
  delay?: number;
  align?: "left" | "right";
};

function nativeBox([x, y, w, h]: Box) {
  if (
    x < 0 ||
    y < 0 ||
    w <= 0 ||
    h <= 0 ||
    x + w > stage.width ||
    y + h > stage.height
  )
    throw new Error("A notebook element extends beyond the 16:9 page.");
  return { x, y, w, h };
}

function fittedLines(
  value: string,
  width: number,
  height: number,
  size: number,
  bold: boolean,
) {
  const lines = wrap(value, width - 6, size, bold);
  return lines.length * size * 1.18 + 3 <= height ? lines : null;
}

function text(
  id: string,
  value: string,
  box: Box,
  {
    size,
    color,
    bold = false,
    minSize = size,
    delay = 0,
    align = "left",
  }: TextStyle,
): Element {
  const bounds = nativeBox(box);
  const fit = (fontSize: number) =>
    fittedLines(value, bounds.w, bounds.h, fontSize, bold);
  let fontSize = size;
  let lines = fit(fontSize);
  if (!lines) {
    // Bound fitting passes on long Unicode records in the WASM guest.
    let low = 0;
    let high = Math.ceil((size - minSize) / 2) - 1;
    while (low <= high) {
      const step = Math.floor((low + high) / 2);
      const candidate = minSize + 2 * step;
      const fitted = fit(candidate);
      if (fitted) {
        lines = fitted;
        fontSize = candidate;
        low = step + 1;
      } else high = step - 1;
    }
  }
  if (!lines)
    throw new Error(
      `Text for ${id} exceeds the available space. Shorten the research topic.`,
    );
  const style: Element["style"] = { fontSize, color };
  if (bold) style.bold = true;
  if (align === "right") style.align = align;
  const element: Element = {
    id,
    kind: "text",
    ...bounds,
    text: lines.join("\n"),
    style,
  };
  if (delay) {
    element.animation = "rise";
    element.delay_ms = delay;
  }
  return element;
}

function rule(id: string, box: Box, fill: string): Element {
  return {
    id,
    kind: "shape",
    ...nativeBox(box),
    style: { fill },
  };
}

function frame(
  id: string,
  page: number,
  total: number,
  label: string,
  notes: string,
  ink: typeof pageInk,
): Slide {
  return {
    id,
    background: ink.background,
    transition: "fade",
    notes,
    elements: [
      rule(`${id}-rule`, [80, 55, 34, 3], ink.accent),
      text(`${id}-eyebrow`, label, [128, 45, 950, 28], {
        size: 18,
        color: ink.accent,
        bold: true,
      }),
      rule(`${id}-footer-rule`, [80, 644, 1120, 1], ink.rule),
      text(`${id}-footer`, "READING NOTES", [80, 660, 900, 28], {
        size: 18,
        color: ink.muted,
      }),
      text(
        `${id}-page`,
        `${folio(page)} / ${folio(total)}`,
        [1088, 660, 112, 28],
        {
          size: 18,
          color: ink.muted,
          align: "right",
        },
      ),
    ],
  };
}

const folio = (value: number) => String(value).padStart(2, "0");
const titleStyle = {
  size: 40,
  minSize: 34,
  color: pageInk.foreground,
  bold: true,
};
const authorStyle = { size: 24, minSize: 20, color: pageInk.muted };
const compactWidth = 700;
const compactTitleHeight = 94;
const compactAuthorHeight = 58;

function compactBook(book: Book) {
  return (
    fittedLines(
      book.title,
      compactWidth,
      compactTitleHeight,
      titleStyle.minSize,
      true,
    ) &&
    fittedLines(
      book.author,
      compactWidth,
      compactAuthorHeight,
      authorStyle.minSize,
      false,
    )
  );
}

function catalogLabel(source: string) {
  const id = source.match(/^https:\/\/openlibrary\.org\/works\/(OL\d+W)$/)?.[1];
  return id ? `Open Library · ${id}` : "Open Library";
}

function bibliographyRow(
  book: Book,
  rank: number,
  y: number,
  id: string,
  language: ReadingLanguage,
) {
  return [
    rule(`${id}-rule`, [80, y, 1120, 1], pageInk.rule),
    text(`${id}-number`, folio(rank), [80, y + 16, 90, 70], {
      size: 50,
      bold: true,
      color: pageInk.accent,
    }),
    text(
      `${id}-title`,
      book.title,
      [180, y + 16, compactWidth, compactTitleHeight],
      {
        ...titleStyle,
        delay: 90,
      },
    ),
    text(
      `${id}-author`,
      book.author,
      [180, y + 112, compactWidth, compactAuthorHeight],
      {
        ...authorStyle,
        delay: 150,
      },
    ),
    rule(`${id}-divider`, [910, y + 18, 1, 110], pageInk.rule),
    text(
      `${id}-year`,
      firstPublished(book, language),
      [936, y + 22, 264, 52],
      {
        size: 18,
        color: pageInk.muted,
      },
    ),
    text(`${id}-source`, catalogLabel(book.source), [936, y + 82, 264, 46], {
      size: 18,
      color: pageInk.accent,
    }),
  ];
}

function fullReference(
  book: Book,
  rank: number,
  id: string,
  language: ReadingLanguage,
) {
  return [
    rule(`${id}-rule`, [80, 193, 1120, 1], pageInk.rule),
    text(`${id}-number`, `${language === "pt-BR" ? "OBRA" : "BOOK"} ${folio(rank)}`, [80, 215, 1120, 30], {
      size: 18,
      bold: true,
      color: pageInk.accent,
    }),
    text(`${id}-title`, book.title, [80, 255, 1120, 188], {
      ...titleStyle,
      size: 58,
      minSize: 28,
      delay: 90,
    }),
    text(`${id}-author`, book.author, [80, 453, 1120, 104], {
      ...authorStyle,
      size: 28,
      minSize: 18,
      delay: 150,
    }),
    rule(`${id}-meta-rule`, [80, 575, 1120, 1], pageInk.rule),
    text(
      `${id}-year`,
      firstPublished(book, language),
      [80, 595, 650, 32],
      {
        size: 20,
        color: pageInk.muted,
      },
    ),
    text(`${id}-source`, catalogLabel(book.source), [750, 595, 450, 32], {
      size: 20,
      color: pageInk.accent,
      align: "right",
    }),
  ];
}

export function createReadingBrief(
  query: string,
  books: Book[],
  language: ReadingLanguage = "en",
) {
  const portuguese = language === "pt-BR";
  // Scope caches to one synchronous composition, including long-lived runtimes.
  glyphCache.clear();
  wordCache.clear();
  query = query.trim();
  if (!query || !books.length || books.length > 5)
    throw new Error(portuguese
      ? "Use um tema e de uma a cinco referências."
      : "Enter a topic and include one to five references.");
  const briefIntro = portuguese
    ? `Caderno de leitura sobre ${query}.\n\nAo editar, conserve a ordem do catálogo e as fontes completas nas notas. Mantenha o ano identificado como primeira publicação registrada, distinto da edição consultada. Use as referências apenas como metadados; resumos, conclusões e citações exigem a leitura das obras.`
    : `Reading notebook on ${query}.\n\nWhen editing, preserve the catalog order and keep full sources in the notes. Label the year as the first recorded publication and record the edition you read separately. Use the references as metadata. Read the works before adding summaries, conclusions, or quotations.`;
  const brief = `${briefIntro}\n\n${sourceNotes(books, 0, language)}`;
  const groups: Book[][] = [];
  let pending: Book | undefined;
  for (const book of books) {
    if (compactBook(book)) {
      if (pending) {
        groups.push([pending, book]);
        pending = undefined;
      } else pending = book;
    } else {
      if (pending) groups.push([pending]);
      groups.push([book]);
      pending = undefined;
    }
  }
  if (pending) groups.push([pending]);

  const total = groups.length + 2;
  const cover = frame(
    "reading-cover",
    1,
    total,
    portuguese ? "CADERNO DE LEITURA" : "READING NOTEBOOK",
    portuguese
      ? `Comece pelo tema da pesquisa: ${query}. Use o repertório para escolher uma obra e verificar a edição antes de começar a leitura.\n\nConsulta: Open Library · ${books.length} ${books.length === 1 ? "registro" : "registros"}. As referências completas estão nas páginas seguintes.`
      : `Start with the research topic: ${query}. Use the references to choose a book and verify the edition before reading.\n\nCatalog: Open Library · ${books.length} ${books.length === 1 ? "record" : "records"}. Full references appear on the following pages.`,
    coverInk,
  );
  cover.elements.push(
    rule("cover-rail", [920, 154, 280, 416], "#243e33"),
    text("cover-query", query, [80, 166, 790, 304], {
      size: 82,
      minSize: 30,
      color: coverInk.foreground,
      bold: true,
      delay: 90,
    }),
    text(
      "cover-purpose",
      portuguese
        ? "Escolha o que ler e registre as evidências que encontrar."
        : "Choose what to read and record the evidence you find.",
      [80, 499, 790, 92],
      {
        size: 30,
        color: coverInk.muted,
        delay: 200,
      },
    ),
    text("cover-count", folio(books.length), [952, 208, 216, 158], {
      size: 116,
      color: coverInk.accent,
      bold: true,
      delay: 140,
    }),
    text(
      "cover-count-label",
      portuguese
        ? (books.length === 1 ? "obra localizada" : "obras localizadas")
        : (books.length === 1 ? "book found" : "books found"),
      [956, 384, 212, 68],
      {
        size: 25,
        color: coverInk.foreground,
        delay: 200,
      },
    ),
    rule("cover-rail-rule", [956, 472, 212, 1], coverInk.rule),
    text("cover-source", "Open Library", [956, 502, 212, 40], {
      size: 22,
      color: coverInk.muted,
    }),
  );

  const slides = [cover];
  let offset = 0;
  for (const [groupIndex, group] of groups.entries()) {
    const id = `reading-sources-${groupIndex + 1}`;
    const from = offset + 1;
    const range = portuguese
      ? (group.length === 1
          ? `Obra ${from} de ${books.length}`
          : `Obras ${from} e ${from + 1} de ${books.length}`)
      : (group.length === 1
          ? `Book ${from} of ${books.length}`
          : `Books ${from} and ${from + 1} of ${books.length}`);
    const referenceIntro = portuguese
      ? "Use estes registros para localizar as obras e conferir a edição. A numeração acompanha a ordem retornada pela Open Library."
      : "Use these records to locate the books and verify the edition. The numbering follows the order returned by Open Library.";
    const slide = frame(
      id,
      slides.length + 1,
      total,
      portuguese ? "REFERÊNCIAS BIBLIOGRÁFICAS" : "REFERENCES",
      `${referenceIntro}\n\n${sourceNotes(group, offset, language)}`,
      pageInk,
    );
    slide.elements.push(
      text(`${id}-title`, range, [80, 97, 1120, 75], {
        size: 50,
        color: pageInk.foreground,
        bold: true,
      }),
    );
    if (group.length === 1)
      slide.elements.push(...fullReference(group[0], from, "ref-book-1", language));
    else {
      for (const [index, book] of group.entries())
        slide.elements.push(
          ...bibliographyRow(
            book,
            from + index,
            193 + index * 210,
            `ref-book-${index + 1}`,
            language,
          ),
        );
    }
    offset += group.length;
    slides.push(slide);
  }

  const closing = frame(
    "reading-next",
    total,
    total,
    portuguese ? "ROTEIRO DE LEITURA" : "READING GUIDE",
    portuguese
      ? "Abra o catálogo e registre a edição realmente consultada. Durante a leitura, anote página e contexto junto de cada passagem. Na síntese, distinga as ideias do autor de suas interpretações. As referências completas estão nas notas das páginas anteriores."
      : "Open the catalog and record the edition you read. Note the page number and context for each passage. Distinguish the author’s ideas from your own interpretation in your synthesis. Full references are in the notes on earlier pages.",
    coverInk,
  );
  closing.elements.push(
    text("next-title", portuguese ? "Da referência à leitura crítica" : "Read critically", [80, 124, 1120, 94], {
      size: 62,
      minSize: 54,
      color: coverInk.foreground,
      bold: true,
      delay: 80,
    }),
    rule("next-track", [80, 306, 1120, 1], coverInk.rule),
  );
  const steps = portuguese ? [
    ["Escolha uma obra", "Confira o registro e escolha a edição que você vai ler."],
    ["Registre evidências", "Anote passagens, páginas e o contexto de cada ideia."],
    ["Escreva sua síntese", "Compare as ideias e formule suas próprias conclusões."],
  ] : [
    [
      "Choose a book",
      "Check the record and choose the edition you will read.",
    ],
    [
      "Record evidence",
      "Note passages, page numbers, and the context of each idea.",
    ],
    [
      "Write your synthesis",
      "Compare ideas and draw your own conclusions.",
    ],
  ];
  for (const [index, [title, body]] of steps.entries()) {
    const x = 80 + index * 382;
    const delay = 130 + index * 90;
    closing.elements.push(
      rule(`next-${index}-marker`, [x, 300, 12, 12], coverInk.accent),
      text(`next-${index}-number`, folio(index + 1), [x, 333, 332, 58], {
        size: 42,
        color: coverInk.accent,
        delay,
      }),
      text(`next-${index}-title`, title, [x, 413, 332, 57], {
        size: 28,
        minSize: 24,
        color: coverInk.foreground,
        bold: true,
        delay,
      }),
      text(`next-${index}-body`, body, [x, 489, 332, 112], {
        size: 24,
        color: coverInk.muted,
        delay: delay + 60,
      }),
    );
  }
  slides.push(closing);
  return {
    title: projectTitle(query, language),
    brief,
    theme: { ...readingTheme },
    slides,
  };
}
