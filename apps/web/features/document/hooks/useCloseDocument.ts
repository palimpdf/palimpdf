"use client";

import { useCallback } from "react";
import { closePdfJs } from "@/features/viewer";
import { core, logCoreError } from "@/lib/core";
import { useEditor } from "@/store";

/** Close the document: reset the editor and free its memory in the core and pdf.js workers. */
export function useCloseDocument() {
  const closeDocument = useEditor((s) => s.closeDocument);

  return useCallback(() => {
    closeDocument();
    // Cleanup failures don't matter to the user — just log them.
    core()
      .close()
      .catch((err) => logCoreError(err, { action: "close" }));
    closePdfJs().catch((err) => logCoreError(err, { action: "close" }));
  }, [closeDocument]);
}
