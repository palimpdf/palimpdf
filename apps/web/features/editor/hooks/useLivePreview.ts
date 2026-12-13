"use client";

import { useEffect, useRef } from "react";
import { openPdfJs } from "@/features/viewer";
import { core, logCoreError } from "@/lib/core";
import { useEditor } from "@/store";

/**
 * After every change of the edit list (incl. undo/redo), let the Rust core build the
 * edited PDF and show THAT in pdf.js. What you see is exactly what "Save" will produce.
 */
export function useLivePreview() {
  const edits = useEditor((s) => s.edits);
  const status = useEditor((s) => s.status);
  const showError = useEditor((s) => s.showError);
  const dismissNotice = useEditor((s) => s.dismissNotice);
  const shownEdits = useRef(0); // how many edits the current preview contains

  useEffect(() => {
    if (status !== "ready") {
      shownEdits.current = 0;
      return;
    }
    // Freshly opened document: pdf.js already shows the original.
    // (After undoing everything we still reload, to go back to the original.)
    if (edits.length === 0 && shownEdits.current === 0) return;

    let cancelled = false;
    const update = async () => {
      const bytes = await core().apply(edits);
      if (cancelled) return; // a newer edit came in meanwhile — this result is outdated
      await openPdfJs(bytes);
      shownEdits.current = edits.length;
      dismissNotice("preview");
    };
    update().catch((err) => {
      if (!cancelled) showError("preview", logCoreError(err, { edits: edits.length }));
    });

    // The edits changed again (or the editor closed): mark this run as outdated.
    return () => {
      cancelled = true;
    };
  }, [edits, status, showError, dismissNotice]);
}
