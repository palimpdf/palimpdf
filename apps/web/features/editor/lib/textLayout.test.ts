import { describe, expect, it } from "vitest";
import type { PageElement } from "@/lib/core";
import { viewportFor } from "@/lib/coords";
import { a4, paragraph } from "@/test/fixtures";
import { referenceLine, textLayout } from "./textLayout";

type TextElement = Extract<PageElement, { type: "text" }>;

const line: TextElement = {
  type: "text",
  id: "p0-txt0",
  page: 0,
  bbox: { x: 72, y: 696, width: 100, height: 16 },
  text: "Hello",
  fontSize: 12,
  spans: [{ text: "Hello", fontName: "Helvetica", color: "#000000" }],
  angle: 0,
  lines: [{ baseline: [72, 700], width: 100, text: "Hello" }],
  align: "left",
  leading: 14.4,
  left: 72,
  width: 100,
  indent: 0,
};

describe("textLayout", () => {
  it("one line: baseline on the line's baseline, as wide as the original", () => {
    const layout = textLayout(line, viewportFor(a4, 2), { width: 160, ascent: 22, descent: 6 });
    // baseline y 700 → screen (842 − 700) × 2 = 284; top = 284 − ascent 22
    expect(layout).toMatchObject({ left: 144, top: 262, height: 28, lineHeight: "28px", fontSize: 24, whiteSpace: "pre" });
    // original 100 pt × 2 = 200 px wide, the look-alike measures 160 → stretch 1.25
    expect(layout.transform).toBe("scaleX(1.25)");
    expect(layout.minWidth).toBe(160);
  });

  it("never squeezes or stretches too much", () => {
    expect(textLayout(line, viewportFor(a4, 1), { width: 1000, ascent: 10, descent: 3 }).transform).toBe(
      "scaleX(0.75)",
    );
  });

  it("a paragraph wraps at its width, with its leading, indent and alignment", () => {
    const p = paragraph as TextElement;
    // Justified: widths are compared on the last line (the others have widened spaces).
    const layout = textLayout(p, viewportFor(a4, 1), { width: p.lines[1]!.width, ascent: 9, descent: 3 });
    expect(layout).toMatchObject({
      left: 56.7,
      width: 340,
      textIndent: 28.3,
      textAlign: "justify",
      textAlignLast: "left",
      whiteSpace: "pre-wrap",
      lineHeight: "15.75px",
      transform: "scaleX(1)",
    });
    // first baseline 737.9 → screen 104.1; minus half the extra leading (15.75 − 12) / 2 and the ascent 9
    expect(layout.top).toBeCloseTo(842 - 737.9 - 1.875 - 9);
    expect(layout.height).toBeUndefined(); // grows with the text
  });

  it("falls back to the box without metrics, or for rotated text", () => {
    const box = { left: 72, top: 130, height: 16, minWidth: 100 };
    expect(textLayout(line, viewportFor(a4, 1), null)).toMatchObject(box);
    expect(textLayout({ ...line, angle: 90 }, viewportFor(a4, 1), { width: 1, ascent: 1, descent: 1 })).toMatchObject(
      box,
    );
  });

  it("compares widths on the first line — the last one in justified text", () => {
    expect(referenceLine(line).text).toBe("Hello");
    expect(referenceLine(paragraph as TextElement).text).toBe("mieszkalny położony w Gdańsku.");
  });
});
