import { describe, expect, it } from "vitest";
import type { Edit, PageElement } from "@/lib/core";
import { applyEdits } from "./applyEdits";

const image: PageElement = { type: "image", id: "p0-img0", page: 0, bbox: { x: 50, y: 400, width: 200, height: 150 } };
const line: PageElement = {
  type: "text",
  id: "p0-txt0",
  page: 0,
  bbox: { x: 72, y: 700, width: 100, height: 12 },
  text: "Hello world",
  fontSize: 12,
  spans: [
    { text: "Hello ", fontName: "Helvetica-Bold", color: "#000000" },
    { text: "world", fontName: "Helvetica", color: "#ff0000" },
  ],
  angle: 0,
  lines: [{ baseline: [72, 703], width: 100, text: "Hello world" }],
  align: "left",
  leading: 14.4,
  left: 72,
  width: 100,
  indent: 0,
};
const editText = (elementId: string, text: string, style = 0): Edit => ({
  type: "editText",
  elementId,
  spans: [{ text, style }],
});
const other: PageElement = { type: "image", id: "p0-img1", page: 0, bbox: { x: 0, y: 0, width: 10, height: 10 } };
const moveTo = (elementId: string, x: number, y: number): Edit => ({
  type: "transformImage",
  elementId,
  bbox: { x, y, width: 200, height: 150 },
});

describe("applyEdits", () => {
  it("returns elements unchanged without edits", () => {
    expect(applyEdits([image], [])).toEqual([image]);
  });

  it("moves the edited element only", () => {
    const [a, b] = applyEdits([image, other], [moveTo("p0-img0", 100, 300)]);
    expect(a?.bbox).toEqual({ x: 100, y: 300, width: 200, height: 150 });
    expect(b).toBe(other);
  });

  it("uses the last edit of an element", () => {
    const [a] = applyEdits([image], [moveTo("p0-img0", 1, 1), moveTo("p0-img0", 2, 2)]);
    expect(a?.bbox.x).toBe(2);
  });

  it("does not mutate its inputs", () => {
    const elements = [image];
    applyEdits(elements, [moveTo("p0-img0", 100, 300)]);
    expect(elements[0]?.bbox.x).toBe(50);
  });

  it("replaces the text of an edited line, estimating its new width", () => {
    const [a] = applyEdits([line], [editText("p0-txt0", "Hello")]);
    expect(a).toMatchObject({ text: "Hello", bbox: { x: 72, y: 700, height: 12 } });
    expect(a?.bbox.width).toBeCloseTo((100 * 5) / 11);
  });

  it("keeps the style of every piece", () => {
    const edit: Edit = {
      type: "editText",
      elementId: "p0-txt0",
      spans: [
        { text: "Hi ", style: 0 },
        { text: "there", style: 1 },
      ],
    };
    const [a] = applyEdits([line], [edit]);
    expect(a).toMatchObject({
      text: "Hi there",
      spans: [
        { text: "Hi ", fontName: "Helvetica-Bold", color: "#000000" },
        { text: "there", fontName: "Helvetica", color: "#ff0000" },
      ],
    });
  });

  it("drops a line whose text was deleted", () => {
    expect(applyEdits([line, image], [editText("p0-txt0", "  ")])).toEqual([image]);
  });

  it("uses the last text of a line", () => {
    const [a] = applyEdits([line], [editText("p0-txt0", "a"), editText("p0-txt0", "b")]);
    expect(a).toMatchObject({ text: "b" });
  });
});
