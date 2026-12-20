"use client";

import { useEffect, useMemo, useRef } from "react";
import { openPdfJs, whenDrawn } from "@/features/viewer";
import { type Edit, core, logCoreError } from "@/lib/core";
import { type Editing, useEditor } from "@/store";

/** While a line is being edited, the page shows it removed — the input takes its place. */
export function previewEdits(edits: Edit[], hiddenId: Editing["id"] | null): Edit[] {
  return hiddenId ? [...edits, { type: "editText", elementId: hiddenId, spans: [{ text: "", style: 0 }] }] : edits;
}

/**
 * After every change of the edit list (incl. undo/redo), let the Rust core build the
 * edited PDF and show THAT in pdf.js. What you see is exactly what "Save" will produce.
 *
 * Text editing: once the user changes a line, it is left out of the preview (the editor
 * shows it). Once a preview is on screen, the editing phase moves on (see `Editing`), so
 * the editor and the page swap in the same frame.
 */
export function useLivePreview() {
  const allEdits = useEditor((s) => s.edits);
  const editing = useEditor((s) => s.editing);
  const hiddenId = editing && editing.dirty && editing.phase !== "closing" ? editing.id : null;
  const edits = useMemo(() => previewEdits(allEdits, hiddenId), [allEdits, hiddenId]);
  const editingId = editing?.id ?? null;
  const closing = editing?.phase === "closing";
  const status = useEditor((s) => s.status);
  const showError = useEditor((s) => s.showError);
  const dismissNotice = useEditor((s) => s.dismissNotice);
  const editingPhase = useEditor((s) => s.editingPhase);
  const finishEditing = useEditor((s) => s.finishEditing);
  const shownEdits = useRef(0); // how many edits the current preview contains

  useEffect(() => {
    // The preview for this run is on screen (or can't be shown): move the editing on.
    const settle = () => {
      if (!editingId) return;
      if (hiddenId) editingPhase(editingId, "open");
      else if (closing) finishEditing(editingId);
    };

    if (status !== "ready") {
      shownEdits.current = 0;
      return;
    }
    // Freshly opened document: pdf.js already shows the original.
    // (After undoing everything we still reload, to go back to the original.)
    if (edits.length === 0 && shownEdits.current === 0) {
      settle();
      return;
    }

    let cancelled = false;
    const update = async () => {
      const bytes = await core().apply(edits);
      if (cancelled) return; // a newer edit came in meanwhile — this result is outdated
      const doc = await openPdfJs(bytes);
      await whenDrawn(doc);
      if (cancelled) return;
      shownEdits.current = edits.length;
      dismissNotice("preview");
      settle();
    };
    update().catch((err) => {
      if (cancelled) return;
      showError("preview", logCoreError(err, { edits: edits.length }));
      settle(); // never leave the editor stuck half-way
    });

    // The edits changed again (or the editor closed): mark this run as outdated.
    return () => {
      cancelled = true;
    };
  }, [edits, editingId, hiddenId, closing, status, showError, dismissNotice, editingPhase, finishEditing]);
}
