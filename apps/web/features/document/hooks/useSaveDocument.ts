"use client";

import { useCallback, useState } from "react";
import { core, logCoreError } from "@/lib/core";
import { useEditor } from "@/store";
import { downloadPdf } from "../lib/download";

/** Apply the edits in the core and download the result. Failures are logged and shown to the user. */
export function useSaveDocument() {
  const edits = useEditor((s) => s.edits);
  const showError = useEditor((s) => s.showError);
  const dismissNotice = useEditor((s) => s.dismissNotice);
  const [saving, setSaving] = useState(false);

  const save = useCallback(async () => {
    setSaving(true);
    try {
      const bytes = await core().apply(edits);
      downloadPdf(bytes, "edited.pdf");
      dismissNotice("save");
    } catch (err) {
      showError("save", logCoreError(err, { edits: edits.length }));
    } finally {
      setSaving(false);
    }
  }, [edits, showError, dismissNotice]);

  return { save, saving };
}
