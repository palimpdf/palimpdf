import type { ScreenRect } from "@/lib/coords";

// Pure functions on screen rectangles (CSS px). Tests: `pnpm test:web gestures`

/** Smallest size (CSS px) a box can be resized to. */
export const MIN_SIZE = 8;
/** How far (CSS px) the pointer must move before a click becomes a drag. */
const MIN_DRAG = 3;

/** A corner of a box, named like CSS resize cursors: north-west = top-left, etc. */
export type Corner = "nw" | "ne" | "sw" | "se";

/** Box moved by a pointer delta (CSS px). */
export function moveBy(rect: ScreenRect, dx: number, dy: number): ScreenRect {
  return { ...rect, left: rect.left + dx, top: rect.top + dy };
}

/**
 * Box resized by dragging one of its corners, keeping the aspect ratio.
 * The OPPOSITE corner stays put. The bigger of the two proportional changes wins,
 * so the box follows the pointer in both directions. Never smaller than MIN_SIZE.
 */
export function resizeKeepingRatio(rect: ScreenRect, corner: Corner, dx: number, dy: number): ScreenRect {
  const east = corner.endsWith("e"); // right-hand corner?
  const south = corner.startsWith("s"); // bottom corner?

  // Pulling a left/top corner "outwards" means moving left/up (negative dx/dy).
  const growX = east ? dx : -dx;
  const growY = south ? dy : -dy;

  const scale = Math.max((rect.width + growX) / rect.width, (rect.height + growY) / rect.height);
  const minScale = MIN_SIZE / Math.min(rect.width, rect.height);
  const s = Math.max(scale, minScale);
  const width = rect.width * s;
  const height = rect.height * s;

  // The opposite corner stays where it was.
  const left = east ? rect.left : rect.left + rect.width - width;
  const top = south ? rect.top : rect.top + rect.height - height;
  return { left, top, width, height };
}

/** Pointer moved far enough to count as a drag (not a click). */
export function isDrag(dx: number, dy: number): boolean {
  return Math.hypot(dx, dy) >= MIN_DRAG;
}
