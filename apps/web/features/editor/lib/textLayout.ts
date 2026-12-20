import type { PageElement } from "@/lib/core";
import { type Viewport, pdfPointToScreen, pdfToScreen } from "@/lib/coords";
import { type LineMetrics, measureLine } from "./textMetrics";

type TextElement = Extract<PageElement, { type: "text" }>;

/** Where and how to draw the editor for a paragraph (CSS, relative to the page). */
export interface TextLayout {
  left: number;
  top: number;
  /** One-line paragraphs: the editor's height. Paragraphs grow with their text. */
  height?: number;
  lineHeight: string;
  /** Multi-line paragraphs wrap at this width; one line has it as its minimum. */
  width?: number;
  minWidth?: number;
  fontSize: number;
  whiteSpace: "pre" | "pre-wrap";
  textAlign?: "left" | "right" | "center" | "justify";
  textAlignLast?: "left";
  textIndent?: number;
  transform?: string;
  transformOrigin?: string;
}

/** How far the look-alike font may be squeezed/stretched to match the original width. */
const MIN_SCALE = 0.75;
const MAX_SCALE = 1.33;

/**
 * Put the editor's text exactly over the original paragraph: first baseline on the
 * first line's baseline, same size and line distance, same left edge, indent, width and
 * alignment — and squeezed/stretched horizontally so its text is as wide as the original
 * (judged by the reference line, see `referenceLine`). Then swapping the page's text for
 * the editor's (fonts differ!) barely moves.
 *
 * `metrics`: the reference line measured in the editor's fonts (`measureReferenceLine`).
 * Without them, or for rotated text/pages, the editor just fills the paragraph's box.
 */
export function textLayout(element: TextElement, viewport: Viewport, metrics: LineMetrics | null): TextLayout {
  const box = pdfToScreen(element.bbox, viewport);
  const fontSize = element.fontSize * viewport.scale;
  const multi = element.lines.length > 1;
  const first = element.lines[0];
  if (!first || !metrics || metrics.width <= 0 || element.angle !== 0 || viewport.rotation !== 0) {
    return {
      left: box.left,
      top: box.top,
      lineHeight: multi ? `${element.leading * viewport.scale}px` : `${box.height}px`,
      ...(multi ? { width: box.width } : { height: box.height, minWidth: box.width }),
      fontSize,
      whiteSpace: multi ? "pre-wrap" : "pre",
      ...(multi && {
        textAlign: element.align,
        textAlignLast: "left" as const,
        textIndent: element.indent * viewport.scale,
      }),
    };
  }

  const origin = pdfPointToScreen(first.baseline[0], first.baseline[1], viewport);
  const reference = referenceLine(element);
  const scale = Math.min(MAX_SCALE, Math.max(MIN_SCALE, (reference.width * viewport.scale) / metrics.width));
  const fontHeight = metrics.ascent + metrics.descent;
  const stretch = { transform: `scaleX(${scale})`, transformOrigin: "left top" };

  if (!multi) {
    return {
      left: origin.left,
      // A line box exactly as tall as the font puts the baseline `ascent` below the top.
      top: origin.top - metrics.ascent,
      height: fontHeight,
      lineHeight: `${fontHeight}px`,
      minWidth: (first.width * viewport.scale) / scale,
      fontSize,
      whiteSpace: "pre",
      ...stretch,
    };
  }

  // In a line box of height L, CSS puts the baseline at (L − font height) / 2 + ascent.
  const lineHeight = element.leading * viewport.scale;
  const blockLeft = pdfPointToScreen(element.left, first.baseline[1], viewport).left;
  return {
    left: blockLeft,
    top: origin.top - (lineHeight - fontHeight) / 2 - metrics.ascent,
    lineHeight: `${lineHeight}px`,
    width: (element.width * viewport.scale) / scale,
    fontSize,
    whiteSpace: "pre-wrap",
    textAlign: element.align,
    textAlignLast: "left",
    textIndent: (element.indent * viewport.scale) / scale,
    ...stretch,
  };
}

/**
 * The line to compare widths on: the first — except in justified text, whose lines are
 * widened by extra space, so there the last one (it is not widened).
 */
export function referenceLine(element: TextElement): TextElement["lines"][number] {
  const lines = element.lines;
  return (element.align === "justify" ? lines.at(-1) : lines[0]) ?? lines[0]!;
}

/** The reference line (`referenceLine`) measured in the editor's look-alike fonts. */
export function measureReferenceLine(element: TextElement, fontSize: number): LineMetrics | null {
  if (element.lines.length === 0) return null;
  if (element.lines.length === 1) return measureLine(element.spans, fontSize);
  // Find the line in the paragraph's text and take the styles of the spans there.
  const line = referenceLine(element);
  const start = Math.max(0, element.text.indexOf(line.text));
  const end = start + line.text.length;
  const spans = [];
  let at = 0;
  for (const span of element.spans) {
    const from = Math.max(start, at);
    const to = Math.min(end, at + span.text.length);
    if (from < to) spans.push({ ...span, text: span.text.slice(from - at, to - at) });
    at += span.text.length;
  }
  return measureLine(spans, fontSize);
}
