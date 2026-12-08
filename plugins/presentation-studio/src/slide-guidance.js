// Load the composition and motion guidance for the current slide only.
// The native renderer owns the stage, spacing, animation and fitting rules.
const layouts = {
  hero: "Open with a concrete promise. Add a one-sentence subtitle about what the audience will learn or do, ≤130 chars. Use 0 items. Use a relevant image if supplied.",
  split: "Pair an explanation with one example or image. Use one or two items with short bodies (≤65 chars each), or body + image, never both.",
  comparison: "Compare exactly two alternatives. Give each a short title and a one-sentence body (≤90 chars) about the same decision criterion. Leave main body empty unless it adds distinct context, such as a supplied total. Don't repeat the item titles in the headline. Put one trade-off or decision in takeaway.",
  cards: "Explain 2–3 distinct ideas. Each item: title ≤26 chars, body ≤75 chars. Leave body empty; use takeaway only for a new insight.",
  steps: "Use 2–3 ordered actions with verbs. Each item must have a title ≤26 chars and a body ≤65 chars telling how that action happens. Leave main body empty. The renderer adds numbering.",
  statement: "Give the audience one memorable claim. Body ≤130 chars, 0 items. Use it to substantiate the title with an explanation or example.",
  closing: "Make the next action specific. Body ≤130 chars, 0 items. Use takeaway for the final invitation.",
  chart: "Use only supplied label/value pairs. Use exact labels from the source. Return chart:{labels:[2–6 labels ≤24 chars],values:[matching nonnegative numbers],source:\"supplied source\"}. Prioritize the pattern in the headline. 0 items.",
};

const densities = {
  speaker: "Keep one visible idea. Put examples, caveats and transitions into conversational presenter notes.",
  reading: "Make the slide understandable without a presenter. Use the allowed body or items for the essential explanation and notes for supporting detail.",
};

const motion = {
  none: "Static reading order.",
  subtle: "The title appears first, supporting blocks follow, and the takeaway appears last. Write to that reading order.",
  expressive: {
    steps: "Actions reveal in sequence. Write each action so it leads to the next.",
    comparison: "The two sides reveal in order after the title. Make each item understandable on its own.",
    default: "Use the title as a self-contained opening beat. Follow with one clear sequence of evidence and takeaway.",
  },
};

export function slideGuidance(layout, density, motionMode) {
  const reveal = motionMode === "expressive"
    ? motion.expressive[layout] ?? motion.expressive.default
    : motion[motionMode];
  return [layouts[layout], densities[density], reveal].join("\n");
}
