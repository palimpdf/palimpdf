import { describe, expect, it } from "vitest";
import {
  displaySize,
  pdfPointToScreen,
  pdfToScreen,
  type Rotation,
  screenPointToPdf,
  screenToPdf,
  type Viewport,
} from "./coords";

const a4 = { x: 0, y: 0, width: 595, height: 842 };
const vp = (rotation: Rotation, scale = 1, box = a4): Viewport => ({ box, rotation, scale });

describe("coords", () => {
  it("flips the y axis and applies zoom", () => {
    // Image fixture: 200x150 at (50, 400) in PDF space.
    expect(pdfToScreen({ x: 50, y: 400, width: 200, height: 150 }, vp(0, 2))).toEqual({
      left: 100,
      top: (842 - 400 - 150) * 2,
      width: 400,
      height: 300,
    });
  });

  it("respects a crop box with a non-zero origin", () => {
    const box = { x: 100, y: 100, width: 300, height: 400 };
    expect(pdfPointToScreen(100, 500, vp(0, 1, box))).toEqual({ left: 0, top: 0 });
    expect(pdfPointToScreen(400, 100, vp(0, 1, box))).toEqual({ left: 300, top: 400 });
  });

  it("swaps display size for sideways pages", () => {
    expect(displaySize(vp(0))).toEqual({ width: 595, height: 842 });
    expect(displaySize(vp(90, 2))).toEqual({ width: 1684, height: 1190 });
  });

  it("maps page corners for each rotation", () => {
    // Bottom-left PDF corner ends up: 0° bottom-left, 90° top-left, 180° top-right, 270° bottom-right.
    expect(pdfPointToScreen(0, 0, vp(0))).toEqual({ left: 0, top: 842 });
    expect(pdfPointToScreen(0, 0, vp(90))).toEqual({ left: 0, top: 0 });
    expect(pdfPointToScreen(0, 0, vp(180))).toEqual({ left: 595, top: 0 });
    expect(pdfPointToScreen(0, 0, vp(270))).toEqual({ left: 842, top: 595 });
  });

  for (const rotation of [0, 90, 180, 270] as const) {
    it(`round-trips points and rects at ${rotation}°`, () => {
      const v = vp(rotation, 1.5, { x: 20, y: 30, width: 500, height: 700 });
      const p = pdfPointToScreen(120, 250, v);
      const back = screenPointToPdf(p.left, p.top, v);
      expect(back.x).toBeCloseTo(120);
      expect(back.y).toBeCloseTo(250);

      const rect = { x: 40, y: 300, width: 80, height: 20 };
      const r = screenToPdf(pdfToScreen(rect, v), v);
      expect(r.x).toBeCloseTo(rect.x);
      expect(r.y).toBeCloseTo(rect.y);
      expect(r.width).toBeCloseTo(rect.width);
      expect(r.height).toBeCloseTo(rect.height);
    });
  }
});
