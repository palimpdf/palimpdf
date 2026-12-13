"use client";

import type { ChangeEvent } from "react";
import { useEditor } from "@/store";
import { useOpenDocument } from "../hooks/useOpenDocument";

export function OpenDocument() {
  const open = useOpenDocument();
  const status = useEditor((s) => s.status);
  const errorCode = useEditor((s) => s.errorCode);

  function onChange(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    if (file) void open(file);
    event.target.value = ""; // allow re-opening the same file
  }

  return (
    <div className="space-y-4">
      <label className="block rounded-lg border-2 border-dashed border-muted/40 p-10 text-center hover:border-accent">
        <span className="block text-sm text-muted">Open a PDF — it stays on your device</span>
        <input
          type="file"
          accept="application/pdf"
          onChange={onChange}
          data-testid="file-input"
          className="mt-3 text-sm file:mr-3 file:rounded-md file:border-0 file:bg-accent file:px-3 file:py-1.5 file:text-white"
        />
      </label>

      {status === "loading" && <p className="text-muted">Reading…</p>}

      {status === "error" && (
        <p role="alert" data-testid="error" className="rounded-md bg-danger/10 px-3 py-2 text-sm text-danger">
          Could not open this PDF ({errorCode}).
        </p>
      )}
    </div>
  );
}
