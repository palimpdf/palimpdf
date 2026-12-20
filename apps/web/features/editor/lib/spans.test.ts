// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { readSpans, sameSpans } from "./spans";

function dom(html: string): HTMLElement {
  const div = document.createElement("div");
  div.innerHTML = html;
  return div;
}

describe("readSpans", () => {
  it("reads every piece with its style", () => {
    const root = dom('<span data-style="0">Bold </span><span data-style="1">and plain</span>');
    expect(readSpans(root)).toEqual([
      { text: "Bold ", style: 0 },
      { text: "and plain", style: 1 },
    ]);
  });

  it("text typed between spans takes the style before it; same styles merge", () => {
    const root = dom('<span data-style="1">a</span>b<span data-style="1">c</span><span data-style="2">d</span>');
    expect(readSpans(root)).toEqual([
      { text: "abc", style: 1 },
      { text: "d", style: 2 },
    ]);
  });

  it("text before any span is in the first style; line breaks become spaces; empty pieces go", () => {
    const root = dom('x<span data-style="0"></span><span data-style="3">y\nz</span>');
    expect(readSpans(root)).toEqual([
      { text: "x", style: 0 },
      { text: "y z", style: 3 },
    ]);
  });

  it("compares", () => {
    expect(sameSpans([{ text: "a", style: 0 }], [{ text: "a", style: 0 }])).toBe(true);
    expect(sameSpans([{ text: "a", style: 0 }], [{ text: "a", style: 1 }])).toBe(false);
    expect(sameSpans([{ text: "a", style: 0 }], [])).toBe(false);
  });
});
