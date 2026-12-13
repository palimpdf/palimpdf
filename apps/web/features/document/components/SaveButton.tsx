"use client";

import { Button } from "@/components/ui/Button";
import { useEditor } from "@/store";
import { useSaveDocument } from "../hooks/useSaveDocument";

export function SaveButton() {
  const hasEdits = useEditor((s) => s.edits.length > 0);
  const { save, saving } = useSaveDocument();

  return (
    <Button variant="primary" onClick={save} disabled={!hasEdits || saving} data-testid="save-button">
      {saving ? "Saving…" : "Save PDF"}
    </Button>
  );
}
