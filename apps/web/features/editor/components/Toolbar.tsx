"use client";

import { Button } from "@/components/ui/Button";
import { SaveButton, useCloseDocument } from "@/features/document";
import { MAX_ZOOM, MIN_ZOOM, useEditor } from "@/store";

const ZOOM_STEP = 1.25;

export function Toolbar() {
  const canUndo = useEditor((s) => s.edits.length > 0);
  const canRedo = useEditor((s) => s.redoStack.length > 0);
  const undo = useEditor((s) => s.undo);
  const redo = useEditor((s) => s.redo);
  const zoom = useEditor((s) => s.zoom);
  const setZoom = useEditor((s) => s.setZoom);
  const close = useCloseDocument();

  return (
    <div role="toolbar" aria-label="Editor tools" className="flex items-center gap-1 border-b border-ink/10 px-4 py-2">
      <Button onClick={undo} disabled={!canUndo} title="Undo (Ctrl+Z)">
        Undo
      </Button>
      <Button onClick={redo} disabled={!canRedo} title="Redo (Ctrl+Shift+Z)">
        Redo
      </Button>
      <span className="mx-2 h-5 w-px bg-ink/10" />
      <Button onClick={() => setZoom(zoom / ZOOM_STEP)} disabled={zoom <= MIN_ZOOM} aria-label="Zoom out">
        −
      </Button>
      <span className="w-12 text-center text-sm tabular-nums" aria-label="Zoom level">
        {Math.round(zoom * 100)}%
      </span>
      <Button onClick={() => setZoom(zoom * ZOOM_STEP)} disabled={zoom >= MAX_ZOOM} aria-label="Zoom in">
        +
      </Button>
      <div className="ml-auto flex items-center gap-2">
        <SaveButton />
        <Button onClick={close}>Close</Button>
      </div>
    </div>
  );
}
