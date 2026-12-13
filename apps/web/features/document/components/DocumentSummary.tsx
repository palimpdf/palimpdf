"use client";

import { useEditor } from "@/store";

export function DocumentSummary() {
  const info = useEditor((s) => s.info);
  if (!info) return null;

  return (
    <dl data-testid="doc-info" className="grid grid-cols-[max-content_1fr] gap-x-6 gap-y-1 text-sm">
      <dt className="text-muted">PDF version</dt>
      <dd data-testid="pdf-version">{info.version}</dd>
      <dt className="text-muted">Pages</dt>
      <dd data-testid="page-count">{info.pageCount}</dd>
      <dt className="text-muted">Producer</dt>
      <dd data-testid="producer">{info.producer ?? "unknown"}</dd>
    </dl>
  );
}
