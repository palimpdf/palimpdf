import { describe, expect, it } from "vitest";
import { MIN_SIZE, isDrag, moveBy, resizeKeepingRatio } from "./gestures";

// 200×100 box with its top-left corner at (100, 50) → bottom-right at (300, 150).
const box = { left: 100, top: 50, width: 200, height: 100 };

describe("moveBy", () => {
  it("moves a box", () => {
    expect(moveBy(box, 10, -5)).toEqual({ left: 110, top: 45, width: 200, height: 100 });
  });
});

describe("resizeKeepingRatio", () => {
  it("bottom-right corner: grows right/down, top-left stays", () => {
    expect(resizeKeepingRatio(box, "se", 200, 0)).toEqual({ left: 100, top: 50, width: 400, height: 200 });
    expect(resizeKeepingRatio(box, "se", 0, 100)).toEqual({ left: 100, top: 50, width: 400, height: 200 });
  });

  it("top-left corner: grows left/up, bottom-right stays", () => {
    // Pull left by 200 px → ×2 → 400×200, bottom-right still at (300, 150).
    expect(resizeKeepingRatio(box, "nw", -200, 0)).toEqual({ left: -100, top: -50, width: 400, height: 200 });
  });

  it("top-right corner: grows right/up, bottom-left stays", () => {
    expect(resizeKeepingRatio(box, "ne", 200, 0)).toEqual({ left: 100, top: -50, width: 400, height: 200 });
  });

  it("bottom-left corner: grows left/down, top-right stays", () => {
    expect(resizeKeepingRatio(box, "sw", 0, 100)).toEqual({ left: -100, top: 50, width: 400, height: 200 });
  });

  it("dragging a corner inwards shrinks the box", () => {
    expect(resizeKeepingRatio(box, "se", -100, -50)).toEqual({ left: 100, top: 50, width: 100, height: 50 });
    expect(resizeKeepingRatio(box, "nw", 100, 50)).toEqual({ left: 200, top: 100, width: 100, height: 50 });
  });

  it("uses the bigger proportional change", () => {
    // +50% width vs +100% height → height wins
    expect(resizeKeepingRatio(box, "se", 100, 100)).toEqual({ left: 100, top: 50, width: 400, height: 200 });
  });

  it("never goes below the minimum size and keeps the ratio", () => {
    for (const corner of ["nw", "ne", "sw", "se"] as const) {
      // Pull the corner far inwards in both directions.
      const dx = corner.endsWith("e") ? -1000 : 1000;
      const dy = corner.startsWith("s") ? -1000 : 1000;
      const tiny = resizeKeepingRatio(box, corner, dx, dy);
      expect(Math.min(tiny.width, tiny.height)).toBeCloseTo(MIN_SIZE);
      expect(tiny.width / tiny.height).toBeCloseTo(2);
    }
  });
});

describe("isDrag", () => {
  it("tells a click from a drag", () => {
    expect(isDrag(1, 1)).toBe(false);
    expect(isDrag(3, 0)).toBe(true);
  });
});
