import { describe, expect, it } from "vitest";
import type { Edit, PageElement } from "@/lib/core";
import { applyEdits } from "./applyEdits";

const image: PageElement = { type: "image", id: "p0-img0", page: 0, bbox: { x: 50, y: 400, width: 200, height: 150 } };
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
});
