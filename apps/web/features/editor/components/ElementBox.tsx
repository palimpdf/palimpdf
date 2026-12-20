"use client";

import { type KeyboardEvent, type PointerEvent, useRef, useState } from "react";
import type { PageElement, Rect } from "@/lib/core";
import { type ScreenRect, type Viewport, pdfToScreen, screenToPdf } from "@/lib/coords";
import { type Corner, isDrag, moveBy, resizeKeepingRatio } from "../lib/gestures";

/** "move" = drag the whole box; a corner = resize from that corner. */
type Mode = "move" | Corner;

interface Gesture {
  mode: Mode;
  startX: number;
  startY: number;
  startRect: ScreenRect;
}

/** Resize handles, one per corner. `data-handle` on each tells `onPointerDown` which one was hit. */
const HANDLES: { corner: Corner; className: string }[] = [
  { corner: "nw", className: "-left-1.5 -top-1.5 cursor-nwse-resize" },
  { corner: "ne", className: "-right-1.5 -top-1.5 cursor-nesw-resize" },
  { corner: "sw", className: "-left-1.5 -bottom-1.5 cursor-nesw-resize" },
  { corner: "se", className: "-right-1.5 -bottom-1.5 cursor-nwse-resize" },
];

/**
 * One selectable element over the page.
 * Images can be dragged (move) and resized from any corner (keeps the ratio).
 * Text stays out of the way (an outline only on hover); a click starts editing.
 * While dragging only this component changes (`draft`); on release the result is
 * converted back to PDF space and handed to `onChange` — that becomes an Edit.
 */
export function ElementBox({
  element,
  viewport,
  selected,
  onSelect,
  onChange,
  onEdit,
}: {
  element: PageElement;
  viewport: Viewport;
  selected: boolean;
  onSelect: () => void;
  onChange: (bbox: Rect) => void;
  /**
   * Start editing the content (text): a click — `caret` is where, in CSS px from the
   * box's top-left corner — or Enter on the focused box (`caret` null: at the end).
   */
  onEdit?: (caret: { x: number; y: number } | null) => void;
}) {
  const gesture = useRef<Gesture | null>(null);
  const [draft, setDraft] = useState<ScreenRect | null>(null);
  const box = draft ?? pdfToScreen(element.bbox, viewport);
  const editable = element.type === "image";

  const pressed = useRef<{ x: number; y: number } | null>(null); // for click detection on text

  function onPointerDown(e: PointerEvent<HTMLButtonElement>) {
    if (e.button !== 0) return; // main (left) button only
    onSelect();
    pressed.current = { x: e.clientX, y: e.clientY };
    if (!editable) return;

    // All following pointer events go to this box, even if the pointer leaves it.
    e.currentTarget.setPointerCapture(e.pointerId);

    // A corner handle → resize from that corner; anywhere else → move.
    const handle = (e.target as HTMLElement).dataset.handle as Corner | undefined;
    const mode: Mode = handle ?? "move";

    gesture.current = { mode, startX: e.clientX, startY: e.clientY, startRect: box };
  }

  function onPointerMove(e: PointerEvent<HTMLButtonElement>) {
    const g = gesture.current;
    if (!g) return;

    const dx = e.clientX - g.startX;
    const dy = e.clientY - g.startY;
    if (!draft && !isDrag(dx, dy)) return; // still a click

    setDraft(g.mode === "move" ? moveBy(g.startRect, dx, dy) : resizeKeepingRatio(g.startRect, g.mode, dx, dy));
  }

  function onPointerUp(e: PointerEvent<HTMLButtonElement>) {
    if (draft) onChange(screenToPdf(draft, viewport));
    const press = pressed.current;
    if (onEdit && press && !isDrag(e.clientX - press.x, e.clientY - press.y)) {
      const rect = e.currentTarget.getBoundingClientRect();
      onEdit({ x: e.clientX - rect.left, y: e.clientY - rect.top });
    }
    pressed.current = null;
    gesture.current = null;
    setDraft(null);
  }

  function onPointerCancel() {
    pressed.current = null;
    gesture.current = null;
    setDraft(null);
  }

  function onKeyDown(e: KeyboardEvent<HTMLButtonElement>) {
    if (e.key === "Enter" && onEdit) {
      e.preventDefault();
      onEdit(null);
    }
  }

  return (
    <button
      type="button"
      data-testid={`element-box-${element.id}`}
      aria-label={`${element.type} ${element.id}`}
      aria-pressed={selected}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={onPointerCancel}
      onKeyDown={onKeyDown}
      title={onEdit ? "Click to edit" : undefined}
      className={`absolute touch-none rounded-sm outline ${
        element.type === "text"
          ? "cursor-text outline-1 outline-transparent hover:outline-accent/50"
          : selected
            ? "outline-2 bg-accent/10 outline-accent"
            : "outline-2 outline-accent/40 hover:bg-accent/10 hover:outline-accent"
      } ${editable ? (draft ? "cursor-grabbing" : "cursor-grab") : ""}`}
      style={{ left: box.left, top: box.top, width: box.width, height: box.height }}
    >
      {selected &&
        editable &&
        HANDLES.map(({ corner, className }) => (
          <span
            key={corner}
            data-handle={corner}
            data-testid={`resize-handle-${element.id}-${corner}`}
            className={`absolute size-3 rounded-sm border-2 border-accent bg-white ${className}`}
          />
        ))}
    </button>
  );
}
