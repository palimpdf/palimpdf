// The ONLY place that converts between PDF space and screen space.
//
// PDF space:    points (1/72"), origin bottom-left, y grows up. Used in the store and in Rust.
// Screen space: CSS pixels relative to the top-left corner of the *displayed* page
//               (after /Rotate is applied), y grows down.
//
// The displayed page is the crop box, rotated clockwise by `rotation`.

import type { PageInfo, Rect } from "@pdf-editor/wasm/types";

export type Rotation = PageInfo["rotation"];

export interface Viewport {
  /** Visible page area in PDF space (the page's crop box). */
  box: Rect;
  /** Clockwise display rotation. */
  rotation: Rotation;
  /** CSS pixels per point (zoom). 1 = 100%. */
  scale: number;
}

export interface ScreenPoint {
  left: number;
  top: number;
}

export interface ScreenRect {
  left: number;
  top: number;
  width: number;
  height: number;
}

export function viewportFor(page: PageInfo, scale: number): Viewport {
  return { box: page.cropBox, rotation: page.rotation, scale };
}

/** Size of the displayed page in CSS pixels (width/height swap for 90°/270°). */
export function displaySize(vp: Viewport): { width: number; height: number } {
  const { width, height } = vp.box;
  const sideways = vp.rotation === 90 || vp.rotation === 270;
  return {
    width: (sideways ? height : width) * vp.scale,
    height: (sideways ? width : height) * vp.scale,
  };
}

export function pdfPointToScreen(x: number, y: number, vp: Viewport): ScreenPoint {
  // Position inside the crop box (u → right, v → up).
  const u = x - vp.box.x;
  const v = y - vp.box.y;
  const W = vp.box.width;
  const H = vp.box.height;

  let left: number;
  let top: number;
  switch (vp.rotation) {
    case 0:
      [left, top] = [u, H - v];
      break;
    case 90:
      [left, top] = [v, u];
      break;
    case 180:
      [left, top] = [W - u, v];
      break;
    case 270:
      [left, top] = [H - v, W - u];
      break;
  }
  return { left: left * vp.scale, top: top * vp.scale };
}

export function screenPointToPdf(left: number, top: number, vp: Viewport): { x: number; y: number } {
  const l = left / vp.scale;
  const t = top / vp.scale;
  const W = vp.box.width;
  const H = vp.box.height;

  let u: number;
  let v: number;
  switch (vp.rotation) {
    case 0:
      [u, v] = [l, H - t];
      break;
    case 90:
      [u, v] = [t, l];
      break;
    case 180:
      [u, v] = [W - l, t];
      break;
    case 270:
      [u, v] = [W - t, H - l];
      break;
  }
  return { x: u + vp.box.x, y: v + vp.box.y };
}

export function pdfToScreen(rect: Rect, vp: Viewport): ScreenRect {
  const a = pdfPointToScreen(rect.x, rect.y, vp);
  const b = pdfPointToScreen(rect.x + rect.width, rect.y + rect.height, vp);
  return {
    left: Math.min(a.left, b.left),
    top: Math.min(a.top, b.top),
    width: Math.abs(b.left - a.left),
    height: Math.abs(b.top - a.top),
  };
}

export function screenToPdf(rect: ScreenRect, vp: Viewport): Rect {
  const a = screenPointToPdf(rect.left, rect.top, vp);
  const b = screenPointToPdf(rect.left + rect.width, rect.top + rect.height, vp);
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    width: Math.abs(b.x - a.x),
    height: Math.abs(b.y - a.y),
  };
}
