"use client";

import { useEditor } from "@/store";
import { useEditedElements } from "../hooks/useEditedElements";

// Temporary debug view of what the core extracted. Later replaced by the
// interactive overlay drawn on top of the page (positions via lib/coords.ts).
export function ElementList() {
  const elements = useEditedElements();
  const page = useEditor((s) => s.currentPage);

  return (
    <section>
      <h2 className="text-sm font-semibold">Elements on page {page + 1}</h2>
      {elements.length === 0 ? (
        <p className="mt-1 text-sm text-muted">None found yet (text extraction is coming).</p>
      ) : (
        <ul data-testid="element-list" className="mt-2 space-y-1 text-sm">
          {elements.map((el) => (
            <li key={el.id} className="font-mono text-xs">
              {el.type} {el.id} @ ({el.bbox.x}, {el.bbox.y}) {el.bbox.width}×{el.bbox.height}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
