"use client";

import { useCallback } from "react";
import { openPdfJs } from "@/features/viewer";
import { core, logCoreError, transferBytes } from "@/lib/core";
import { useEditor } from "@/store";

// Every open gets a number. If the user picks another file before the first one is
// loaded, the older result is ignored — the last chosen file always wins.
let latestOpen = 0;

/** Read a file locally, open it in the core worker and pdf.js, load page geometry and page 1 elements. */
export function useOpenDocument() {
  const startLoading = useEditor((s) => s.startLoading);
  const documentLoaded = useEditor((s) => s.documentLoaded);
  const documentFailed = useEditor((s) => s.documentFailed);

  return useCallback(
    async (file: File) => {
      const attempt = ++latestOpen;
      startLoading();
      try {
        const bytes = new Uint8Array(await file.arrayBuffer()); // local read — no upload
        const forPdfJs = bytes.slice(); // the core gets the original buffer (transferred), pdf.js a copy
        const [info] = await Promise.all([core().open(transferBytes(bytes)), openPdfJs(forPdfJs)]);
        const pages = await core().pages();
        const elements = pages.length > 0 ? await core().pageElements(0) : [];
        if (attempt !== latestOpen) return; // a newer file was chosen meanwhile
        documentLoaded(info, pages, elements);
      } catch (err) {
        if (attempt !== latestOpen) return;
        // Metadata only — never the file name or content.
        documentFailed(logCoreError(err, { sizeBytes: file.size }));
      }
    },
    [startLoading, documentLoaded, documentFailed],
  );
}
