import portugueseCopy from "./locale.pt-BR.js";
const designText = globalThis.MLXPilotLocale?.createTranslator("design", portugueseCopy["design"]) ??
  ((message, ...values) => typeof message === "string" ? message : String.raw({ raw: message }, ...values));

import { palettes, WIDTH } from "./document.js";

export const LAYOUTS = Object.freeze([
  "hero",
  "split",
  "comparison",
  "cards",
  "steps",
  "statement",
  "closing",
  "chart",
]);
export const STYLES = Object.freeze(["editorial", "minimal", "bold"]);
export const MOTIONS = Object.freeze(["none", "subtle", "expressive"]);
export const SLIDE_SPEC_LIMITS = Object.freeze({
  eyebrow: 40,
  title: 90,
  body: 220,
  itemTitle: 48,
  itemBody: 160,
  takeaway: 100,
  notes: 2400,
  chartLabel: 24,
  chartSource: 160,
});

const fail = (message) => {
  throw new Error(message);
};
const record = (value) =>
  value && typeof value === "object" && !Array.isArray(value);
const validId = (value) =>
  typeof value === "string" && /^[a-zA-Z0-9_-]{1,80}$/.test(value);
function text(value, name, max, required = false, paragraphs = false) {
  if (value == null && !required) return "";
  if (typeof value !== "string")
    fail(designText`${name}: Provide a text value.`);
  const result = paragraphs ? value.trim() : value.trim().replace(/\s+/gu, " ");
  if (required && !result) fail(designText`${name}: Enter nonempty text.`);
  if ([...result].length > max)
    fail(
      designText`${name}: Use at most ${max} characters. Condense the text and move details to notes while preserving complete words.`,
    );
  return result;
}

/** Content contracts are deliberately smaller than the document schema.
 * hero/statement/closing/chart: body and takeaway, no items.
 * cards/steps: 2–3 items. comparison: 2 items. split: 0–2 items, or body with an image.
 * Images belong to hero/split/closing; chart values must come from supplied data.
 * Character limits are ceilings, not a promise that every string fits every column.
 * composeSlide reports the field to repair when the actual line budget is exceeded.
 */
export function validateSlideSpec(value, assets = []) {
  if (!record(value)) fail(designText("A slide must be a JSON object."));
  if (!LAYOUTS.includes(value.layout))
    fail(designText`layout: Choose from ${LAYOUTS.join(", ")}.`);
  const spec = {
    layout: value.layout,
    eyebrow: text(value.eyebrow, "eyebrow", SLIDE_SPEC_LIMITS.eyebrow),
    title: text(value.title, "title", SLIDE_SPEC_LIMITS.title, true),
    body: text(value.body, "body", SLIDE_SPEC_LIMITS.body),
    items: [],
    takeaway: text(value.takeaway, "takeaway", SLIDE_SPEC_LIMITS.takeaway),
    notes: text(value.notes, "notes", SLIDE_SPEC_LIMITS.notes, false, true),
    asset_id: value.asset_id ?? null,
  };
  if (value.items != null && !Array.isArray(value.items))
    fail(designText("items must be an array."));
  const items = value.items ?? [];
  const grouped = ["cards", "steps", "comparison"].includes(spec.layout);
  if (spec.layout === "comparison" && items.length !== 2)
    fail(designText("comparison requires exactly two items, one on each side."));
  if (grouped && (items.length < 2 || items.length > 3))
    fail(designText`${spec.layout}: Use two or three items.`);
  if (spec.layout === "split" && items.length > 2)
    fail(designText("split supports up to two items."));
  if (!grouped && spec.layout !== "split" && items.length)
    fail(
      designText`${spec.layout}: Use body or takeaway, or switch to cards or steps to use items.`,
    );
  spec.items = items.map((item, i) => {
    if (!record(item)) fail(designText`items[${i}]: Provide {title, body}.`);
    return {
      title: text(
        item.title,
        `items[${i}].title`,
        SLIDE_SPEC_LIMITS.itemTitle,
        true,
      ),
      body: text(item.body, `items[${i}].body`, SLIDE_SPEC_LIMITS.itemBody),
    };
  });
  if (spec.asset_id !== null) {
    if (
      !validId(spec.asset_id) ||
      !assets.some((asset) => asset.id === spec.asset_id)
    )
      fail(
        designText("asset_id must be an available image ID or null."),
      );
    if (!["hero", "split", "closing"].includes(spec.layout))
      fail(
        designText`${spec.layout}: Use an image with hero, split, or closing, or set asset_id to null.`,
      );
    if (spec.items.length)
      fail(designText("split supports an image with body text or a list of items."));
  }
  if (
    spec.layout === "split" &&
    !spec.body &&
    !spec.items.length &&
    !spec.asset_id
  )
    fail(
      designText("split requires body text, items, or an available image."),
    );
  if (spec.layout === "chart") {
    if (!record(value.chart))
      fail(
        designText("chart requires labels, values, and source using the user's data."),
      );
    const { labels, values, source } = value.chart;
    if (
      !Array.isArray(labels) ||
      !Array.isArray(values) ||
      labels.length < 2 ||
      labels.length > 6 ||
      labels.length !== values.length
    )
      fail(designText("chart requires two to six labels and the same number of values."));
    if (
      !values.every(
        (number) =>
          typeof number === "number" && Number.isFinite(number) && number >= 0,
      )
    )
      fail(
        designText("chart.values must be finite, nonnegative numbers supplied by the user."),
      );
    spec.chart = {
      labels: labels.map((label, i) =>
        text(label, `chart.labels[${i}]`, SLIDE_SPEC_LIMITS.chartLabel, true),
      ),
      values: [...values],
      source: text(source, "chart.source", SLIDE_SPEC_LIMITS.chartSource, true),
    };
  } else if (value.chart != null)
    fail(designText("Chart data requires layout:'chart'."));
  return spec;
}

function hash(value) {
  let result = 2166136261;
  for (const char of value)
    result = Math.imul(result ^ char.codePointAt(0), 16777619);
  return (result >>> 0).toString(36);
}
function mix(first, second, weight) {
  const rgb = (hex) =>
    [1, 3, 5].map((i) => Number.parseInt(hex.slice(i, i + 2), 16));
  const a = rgb(first),
    b = rgb(second);
  return `#${a
    .map((channel, i) =>
      Math.round(channel * (1 - weight) + b[i] * weight)
        .toString(16)
        .padStart(2, "0"),
    )
    .join("")}`;
}
function luminance(hex) {
  return [1, 3, 5]
    .map((i) => Number.parseInt(hex.slice(i, i + 2), 16) / 255)
    .map((n) => (n <= 0.04045 ? n / 12.92 : ((n + 0.055) / 1.055) ** 2.4))
    .reduce((sum, n, i) => sum + n * [0.2126, 0.7152, 0.0722][i], 0);
}
function onColor(background, foreground) {
  const contrast = (color) => {
    const a = luminance(background),
      b = luminance(color);
    return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
  };
  if (contrast(foreground) >= 4.5) return foreground;
  return contrast("#101820") > contrast("#ffffff") ? "#101820" : "#ffffff";
}

// Conservative font metrics keep the same composition in the browser and native PPTX.
// Explicit line breaks are stable across the supported fonts; no text is ellipsized.
function widthOf(value, size, font, bold) {
  let units = 0;
  for (const char of value) {
    if (font === "Courier New")
      units += char.codePointAt(0) > 0x2e7f ? 1.2 : 0.62;
    else if (/\s/u.test(char)) units += 0.29;
    else if (/[ilIjtfr.,:;'!|]/u.test(char)) units += 0.34;
    else if (/[MW@%&—]/u.test(char)) units += 1;
    else if (/[mw]/u.test(char)) units += 0.88;
    else if (/\p{Lu}/u.test(char)) units += 0.78;
    else if (char.codePointAt(0) > 0x2e7f) units += 1.05;
    else units += 0.58;
  }
  return (
    units *
    size *
    (font === "Georgia" ? 1.06 : font === "Verdana" ? 1.06 : 1) *
    (bold ? 1.035 : 1)
  );
}
function linesOf(value, width, size, font, bold) {
  const lines = [];
  let line = "";
  for (const word of value.split(" ")) {
    if (widthOf(word, size, font, bold) > width) return null;
    const next = line ? `${line} ${word}` : word;
    if (line && widthOf(next, size, font, bold) > width) {
      lines.push(line);
      line = word;
    } else line = next;
  }
  if (line) lines.push(line);
  return lines;
}

function balanceTwoLines(value, width, size, font, bold) {
  const words = value.split(" ");
  let result = null,
    difference = Infinity;
  for (let at = 1; at < words.length; at++) {
    const first = words.slice(0, at).join(" "),
      second = words.slice(at).join(" ");
    const firstWidth = widthOf(first, size, font, bold),
      secondWidth = widthOf(second, size, font, bold);
    if (firstWidth > width || secondWidth > width) continue;
    const candidate = Math.abs(firstWidth - secondWidth);
    if (candidate < difference) {
      difference = candidate;
      result = `${first}\n${second}`;
    }
  }
  return result;
}

function stepHeading(value, index) {
  // The separate 01/02/03 marker already conveys this ordinal. Require either
  // whitespace or a following letter so quantities such as "1.5 metros" survive.
  return value.replace(
    new RegExp(`^${index + 1}[.)](?:\\s+(?=\\S)|(?=\\p{L}))`, "u"),
    "",
  );
}

/** Build a complete, editable slide using bounded native text/shapes/charts/images. */
export function composeSlide(
  value,
  {
    theme = palettes.orbital,
    assets = [],
    index = 0,
    total = 1,
    motion = "subtle",
    style = "editorial",
    id = `designed-${index + 1}`,
  } = {},
) {
  const spec = validateSlideSpec(value, assets);
  if (!STYLES.includes(style)) fail(designText`style: Choose from ${STYLES.join(", ")}.`);
  if (!MOTIONS.includes(motion)) fail(designText`motion: Choose from ${MOTIONS.join(", ")}.`);
  if (!validId(id))
    fail(designText("id must contain 1–80 letters, numbers, hyphens, or underscores."));
  if (
    !Number.isInteger(index) ||
    !Number.isInteger(total) ||
    index < 0 ||
    total < 1 ||
    index >= total ||
    total > 60
  )
    fail(
      designText("index is the zero-based slide position. total must be between 1 and 60."),
    );
  const t = { ...palettes.orbital, ...theme };
  if (
    ![t.background, t.foreground, t.accent, t.muted].every(
      (color) => typeof color === "string" && /^#[0-9a-f]{6}$/i.test(color),
    )
  )
    fail(designText("Theme colors must use #RRGGBB."));
  if (
    !["Arial", "Georgia", "Verdana", "Helvetica", "Courier New"].includes(
      t.font,
    )
  )
    fail(designText("theme.font is unsupported."));
  const prefix = id.length <= 54 ? id : `${id.slice(0, 44)}-${hash(id)}`;
  const slide = {
    id,
    notes: spec.notes,
    background: t.background,
    transition:
      motion === "none"
        ? "none"
        : motion === "expressive" &&
            ["split", "comparison", "steps"].includes(spec.layout)
          ? "slide"
          : "fade",
    elements: [],
  };
  let sequence = 0;
  const surface = mix(
    t.background,
    t.foreground,
    style === "minimal" ? 0.035 : 0.065,
  );
  const line = mix(
    t.background,
    t.foreground,
    style === "minimal" ? 0.2 : 0.26,
  );
  function add(kind, name, box, content = {}) {
    const order = sequence++;
    const element = {
      id: `${prefix}-${name}-${order}`,
      kind,
      ...box,
      text: "",
      asset_id: null,
      style: {},
      animation: "none",
      delay_ms: 0,
      data: null,
      ...content,
    };
    if (motion !== "none" && kind !== "shape" && name !== "page") {
      const strong = motion === "expressive";
      const group = /^(?:item|step-number)-(\d+)/.exec(name);
      const step = group ? Number(group[1]) : 0;
      const supportDelay = strong ? 150 : 110;
      if (name === "title") element.animation = "rise";
      else if (name === "eyebrow") element.animation = "fade";
      else if (kind === "image") {
        element.animation = strong ? "zoom" : "fade";
        element.delay_ms = supportDelay;
      } else if (group) {
        element.animation = strong && spec.layout === "steps" ? "slide" : "rise";
        element.delay_ms =
          supportDelay + step * 85 + (name.endsWith("-body") ? 45 : 0);
      } else {
        element.animation = name === "takeaway" ? "rise" : "fade";
        element.delay_ms = name === "takeaway" ? 405 : supportDelay;
      }
    }
    slide.elements.push(element);
    return element;
  }
  function shape(name, x, y, w, h, fill, extra = {}) {
    return add("shape", name, { x, y, w, h }, { style: { fill, ...extra } });
  }
  function copy(
    name,
    content,
    x,
    y,
    w,
    h,
    {
      size = 28,
      min = 24,
      maxLines = 20,
      bold = false,
      color = t.foreground,
      align = "left",
      field = name,
      balance = false,
    } = {},
  ) {
    if (!content) return null;
    for (let fontSize = size; fontSize >= min; fontSize -= 2) {
      const lines = linesOf(content, w, fontSize, t.font, bold);
      if (
        lines &&
        lines.length <= maxLines &&
        lines.length * fontSize * 1.18 + 4 <= h
      )
        return add(
          "text",
          name,
          { x, y, w, h },
          {
            text:
              (balance && lines.length === 2 &&
                balanceTwoLines(content, w, fontSize, t.font, bold)) ||
              lines.join("\n"),
            style: { fontSize, bold, color, align },
          },
        );
    }
    fail(
      designText`${field}: Text exceeds the ${Math.min(maxLines, Math.floor((h - 4) / (min * 1.18)))}-line limit. Shorten this field, move details to notes, or choose another layout.`,
    );
  }
  function title(
    y,
    { x = 64, w = 1152, size = 60, h = 148, align = "left" } = {},
  ) {
    return copy("title", spec.title, x, y, w, h, {
      size,
      min: 48,
      maxLines: 2,
      bold: true,
      align,
      balance: true,
    });
  }
  function image(x, y, w, h) {
    const asset = assets.find((entry) => entry.id === spec.asset_id);
    shape("image-panel", x, y, w, h, surface, {
      radius: style === "minimal" ? 0 : 18,
    });
    add(
      "image",
      "image",
      { x: x + 16, y: y + 16, w: w - 32, h: h - 32 },
      {
        asset_id: asset.id,
        text: asset.description || asset.name || "",
      },
    );
  }
  function takeaway(
    y = 554,
    x = 64,
    w = 1152,
    h = 64,
    size = 26,
    align = "left",
  ) {
    copy("takeaway", spec.takeaway, x, y, w, h, {
      size,
      min: 24,
      maxLines: 2,
      bold: true,
      color: t.accent,
      align,
    });
  }

  // Every treatment retains the user's palette and a clear 64 px safe area.
  if (style === "bold") {
    shape("brand-block", 64, 64, spec.eyebrow ? 24 : 80, 24, t.accent);
  } else
    shape(
      "brand-rule",
      64,
      99,
      style === "minimal" ? 40 : 88,
      style === "minimal" ? 2 : 4,
      t.accent,
    );
  copy("eyebrow", spec.eyebrow, style === "bold" ? 104 : 64, 64, 1040, 28, {
    size: 20,
    min: 18,
    maxLines: 1,
    color: t.muted,
  });

  if (spec.layout === "hero") {
    if (spec.asset_id) {
      title(124, { size: style === "minimal" ? 60 : 68, h: 168 });
      copy("body", spec.body, 64, 320, 568, 192, {
        size: 30,
        min: 24,
        maxLines: 6,
      });
      image(704, 312, 512, 246);
      takeaway(536, 64, 608, 72);
    } else {
      const inset = style === "minimal" ? 64 : 104;
      const width = WIDTH - 2 * inset;
      if (style !== "minimal") {
        shape("cover-panel", 64, 120, 1152, 475, surface, {
          radius: style === "bold" ? 20 : 0,
        });
        shape("cover-edge", 64, 120, style === "bold" ? 12 : 5, 475, t.accent);
      }
      title(158, { x: inset, w: width, size: 68, h: 168 });
      copy("body", spec.body, inset, 366, width, 118, {
        size: 32,
        min: 26,
        maxLines: 3,
        balance: true,
      });
      takeaway(508, inset, width, 72);
    }
  } else if (spec.layout === "split") {
    title(118, { size: 58, h: 140 });
    const hasSupport = Boolean(spec.asset_id || spec.items.length);
    const sideBySide = !spec.body && spec.items.length === 2;
    const singleItem = !spec.body && spec.items.length === 1;
    const columnRule = Boolean(spec.asset_id || (spec.body && hasSupport) || sideBySide);
    if (!hasSupport || singleItem) {
      shape("explanation-panel", 64, 280, 1152, 246, surface);
      shape("explanation-edge", 64, 280, 5, 246, t.accent);
    }
    copy(
      "body",
      spec.body,
      hasSupport ? 64 : 104,
      296,
      hasSupport ? 496 : 1064,
      212,
      {
        size: hasSupport ? 30 : 38,
        min: 24,
        maxLines: hasSupport ? 7 : 4,
      },
    );
    if (columnRule) shape("column-rule", 608, 292, 2, 240, line);
    if (spec.asset_id) image(656, 286, 560, 252);
    else if (spec.items.length) {
      const stacked = Boolean(spec.body && spec.items.length === 2);
      const rowHeight = stacked ? 132 : 232;
      spec.items.forEach((item, i) => {
        const x = singleItem ? 104 : sideBySide && i === 0 ? 64 : 656;
        const w = singleItem ? 1064 : sideBySide && i === 0 ? 496 : 560;
        const y = stacked ? 282 + i * 136 : 304;
        const heading = copy(
          `item-${i}-title`,
          item.title,
          x,
          y,
          w,
          stacked ? 62 : 82,
          {
            size: stacked ? 28 : 34,
            min: 24,
            maxLines: 2,
            bold: true,
            field: `items[${i}].title`,
          },
        );
        heading.h = Math.ceil(
          heading.text.split("\n").length * heading.style.fontSize * 1.18 + 4,
        );
        const bodyTop = y + heading.h + 8;
        copy(
          `item-${i}-body`,
          item.body,
          x,
          bodyTop,
          w,
          y + rowHeight - bodyTop,
          {
            size: 26,
            min: 24,
            maxLines: stacked ? 2 : 5,
            color: t.muted,
            field: `items[${i}].body`,
          },
        );
      });
    }
    takeaway(552, 64, 1152, 64);
  } else if (spec.layout === "comparison") {
    const heading = title(112, { size: 56, h: 140 });
    const titleRows = heading.text.split("\n").length;
    if (!spec.body)
      heading.h = Math.ceil(titleRows * heading.style.fontSize * 1.18 + 4);
    copy("body", spec.body, 64, 256, 1152, 66, {
      size: 26,
      min: 24,
      maxLines: 2,
    });
    const top = spec.body ? 340 : titleRows === 1 ? 230 : 282;
    const bottom = spec.takeaway ? 536 : 598;
    spec.items.forEach((item, i) => {
      const x = 64 + i * 592;
      const panel = i === 0 ? surface : mix(t.background, t.accent, 0.1);
      shape(`comparison-${i}`, x, top, 560, bottom - top, panel, {
        radius: style === "minimal" ? 0 : 16,
      });
      shape(`comparison-rule-${i}`, x + 28, top + 20, 48, 3, t.accent);
      const heading = copy(
        `item-${i}-title`,
        item.title,
        x + 28,
        top + 34,
        504,
        86,
        {
          size: 34,
          min: 28,
          maxLines: 2,
          bold: true,
          color: onColor(panel, t.foreground),
          field: `items[${i}].title`,
        },
      );
      heading.h = Math.ceil(
        heading.text.split("\n").length * heading.style.fontSize * 1.18 + 4,
      );
      const bodyTop = top + 44 + heading.h;
      copy(`item-${i}-body`, item.body, x + 28, bodyTop, 504, bottom - bodyTop - 16, {
        size: 28,
        min: 24,
        maxLines: 5,
        color: onColor(panel, t.muted),
        field: `items[${i}].body`,
      });
    });
    takeaway(554, 64, 1152, 64, 24);
  } else if (spec.layout === "cards" || spec.layout === "steps") {
    title(112, { size: 56, h: 140 });
    copy("body", spec.body, 64, 256, 1152, 66, {
      size: 26,
      min: 24,
      maxLines: 2,
    });
    const top = spec.body ? 344 : 282;
    const bottom = spec.takeaway ? 536 : 588;
    const gap = 24,
      count = spec.items.length,
      width = (1152 - gap * (count - 1)) / count;
    spec.items.forEach((item, i) => {
      const x = 64 + i * (width + gap),
        inset = spec.layout === "cards" ? 24 : 0;
      const contentWidth = width - 2 * inset;
      let textTop = top + 24;
      if (spec.layout === "cards") {
        shape(`card-${i}`, x, top, width, bottom - top, surface, {
          radius: style === "minimal" ? 0 : 14,
        });
        shape(`card-rule-${i}`, x + 24, top + 16, 36, 3, t.accent);
      } else {
        shape(`step-rule-${i}`, x, top + 62, width, 2, line);
        copy(
          `step-number-${i}`,
          String(i + 1).padStart(2, "0"),
          x,
          top,
          width,
          56,
          { size: 42, min: 40, maxLines: 1, color: t.accent },
        );
        textTop = top + 76;
      }
      const heading = copy(
        `item-${i}-title`,
        spec.layout === "steps" ? stepHeading(item.title, i) : item.title,
        x + inset,
        textTop,
        contentWidth,
        70,
        {
          size: 28,
          min: 24,
          maxLines: 2,
          bold: true,
          field: `items[${i}].title`,
        },
      );
      const headingHeight =
        heading.text.split("\n").length * heading.style.fontSize * 1.18 + 4;
      const bodyTop = textTop + headingHeight + 14;
      copy(
        `item-${i}-body`,
        item.body,
        x + inset,
        bodyTop,
        contentWidth,
        bottom - bodyTop - (spec.layout === "cards" ? 22 : 0),
        {
          size: 26,
          min: 24,
          maxLines: 6,
          color: t.muted,
          field: `items[${i}].body`,
        },
      );
      // Tight text boxes make the editor's selection bounds match the visible hierarchy.
      heading.h = Math.ceil(headingHeight);
    });
    takeaway(554, 64, 1152, 64, 24);
  } else if (spec.layout === "statement") {
    shape("statement-panel", 64, 116, 1152, 496, surface, {
      radius: style === "bold" ? 20 : 0,
    });
    shape(
      "statement-rule",
      592,
      136,
      96,
      style === "minimal" ? 2 : 5,
      t.accent,
    );
    title(186, { x: 108, w: 1064, size: 68, h: 172, align: "center" });
    copy("body", spec.body, 164, 390, 952, 116, {
      size: 30,
      min: 24,
      maxLines: 3,
      color: t.muted,
      align: "center",
    });
    takeaway(536, 128, 1024, 74, 28, "center");
  } else if (spec.layout === "closing") {
    if (style === "bold")
      shape("closing-panel", 64, 124, 1152, 456, surface, { radius: 22 });
    const x = style === "bold" ? 92 : 64,
      width = style === "bold" ? 1096 : 1152;
    title(156, { x, w: width, size: 64, h: 160 });
    copy("body", spec.body, x, 342, spec.asset_id ? 620 : 952, 128, {
      size: 30,
      min: 24,
      maxLines: 4,
    });
    if (spec.asset_id) image(900, 340, 288, 192);
    if (spec.takeaway) {
      const takeWidth = spec.asset_id ? 720 : width;
      shape("closing-action", x, 500, takeWidth, 78, t.accent, {
        radius: style === "minimal" ? 0 : 10,
      });
      copy("takeaway", spec.takeaway, x + 20, 510, takeWidth - 40, 64, {
        size: 28,
        min: 24,
        maxLines: 2,
        bold: true,
        color: onColor(t.accent, t.foreground),
      });
    }
  } else if (spec.layout === "chart") {
    title(112, { size: 56, h: 140 });
    copy("body", spec.body, 64, 256, 1152, 66, {
      size: 26,
      min: 24,
      maxLines: 2,
    });
    add(
      "chart",
      "chart",
      { x: 64, y: 340, w: spec.takeaway ? 820 : 1152, h: 208 },
      {
        text: spec.title,
        data: { labels: spec.chart.labels, values: spec.chart.values },
        style: { fontSize: 24, color: t.foreground },
      },
    );
    if (spec.takeaway) {
      shape("chart-divider", 920, 344, 2, 194, line);
      copy("takeaway", spec.takeaway, 954, 350, 262, 182, {
        size: 28,
        min: 24,
        maxLines: 6,
        bold: true,
        color: t.accent,
      });
    }
    copy("source", spec.chart.source, 64, 568, 1152, 48, {
      size: 18,
      min: 18,
      maxLines: 2,
      color: t.muted,
      field: "chart.source",
    });
  }

  shape("footer-rule", 64, 620, 1152, 1, line);
  copy(
    "page",
    `${String(index + 1).padStart(2, "0")} / ${String(total).padStart(2, "0")}`,
    1076,
    630,
    140,
    26,
    { size: 18, min: 18, maxLines: 1, color: t.muted, align: "right" },
  );
  return slide;
}
