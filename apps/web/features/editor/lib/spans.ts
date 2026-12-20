import type { EditSpan, PageElement } from "@/lib/core";

type TextElement = Extract<PageElement, { type: "text" }>;

/**
 * The pieces of text in an edited line, read from the editor's DOM: every text node,
 * in order, with the style of the nearest `[data-style]` ancestor (text typed outside
 * any span takes the style before it). Neighbours with the same style are merged.
 */
export function readSpans(root: Node): EditSpan[] {
  const spans: EditSpan[] = [];
  let style = 0;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const owner = node.parentElement?.closest<HTMLElement>("[data-style]");
    if (owner && root.contains(owner)) style = Number(owner.dataset.style);
    const text = (node.textContent ?? "").replace(/[\r\n]+/g, " ");
    if (!text) continue;
    const last = spans.at(-1);
    if (last && last.style === style) last.text += text;
    else spans.push({ text, style });
  }
  return spans;
}

/** The line's own pieces, as an edit would describe them (to tell if anything changed). */
export function originalSpans(element: TextElement): EditSpan[] {
  return element.spans.map((span, style) => ({ text: span.text, style }));
}

export function sameSpans(a: EditSpan[], b: EditSpan[]): boolean {
  return a.length === b.length && a.every((span, i) => span.text === b[i]?.text && span.style === b[i]?.style);
}
