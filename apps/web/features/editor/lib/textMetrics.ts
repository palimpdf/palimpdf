import type { TextSpan } from "@/lib/core";
import { cssFont } from "./cssFont";

/** How a line of styled text measures in the browser's fonts, in CSS px. */
export interface LineMetrics {
  width: number;
  /** Above / below the baseline (of the first piece's font). */
  ascent: number;
  descent: number;
}

let context: CanvasRenderingContext2D | null | undefined;

/**
 * Measure `spans` drawn in their look-alike CSS fonts (see `cssFont`) at `fontSize` px.
 * `null` where the browser can't measure (no canvas).
 */
export function measureLine(spans: TextSpan[], fontSize: number): LineMetrics | null {
  if (context === undefined) {
    context = typeof document === "undefined" ? null : document.createElement("canvas").getContext("2d");
  }
  if (!context || spans.length === 0) return null;

  let width = 0;
  let ascent = 0;
  let descent = 0;
  spans.forEach((span, i) => {
    const font = cssFont(span.fontName);
    context!.font = `${font.fontStyle} ${font.fontWeight} ${fontSize}px ${font.fontFamily}`;
    const m = context!.measureText(span.text);
    width += m.width;
    if (i === 0) {
      ascent = m.fontBoundingBoxAscent ?? fontSize * 0.8;
      descent = m.fontBoundingBoxDescent ?? fontSize * 0.2;
    }
  });
  return { width, ascent, descent };
}
