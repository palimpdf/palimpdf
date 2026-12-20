"use client";

import type { PageElement } from "@/lib/core";
import { useEditor } from "@/store";
import { useEditedElements } from "../hooks/useEditedElements";

/** Positions to one decimal — enough to read, without float noise like 756.274. */
const num = (v: number) => Number(v.toFixed(1));

function describe(el: PageElement): string {
  const { x, y, width, height } = el.bbox;
  const where = `@ (${num(x)}, ${num(y)}) ${num(width)}×${num(height)}`;
  return el.type === "text" ? `text ${el.id} “${el.text}” ${where}` : `image ${el.id} ${where}`;
}

// Debug view of what the core extracted, next to the interactive overlay on the page.
export function ElementList() {
  const elements = useEditedElements();
  const page = useEditor((s) => s.currentPage);

  return (
    <section>
      <h2 className="text-sm font-semibold">Elements on page {page + 1}</h2>
      {elements.length === 0 ? (
        <p className="mt-1 text-sm text-muted">No text or images found on this page.</p>
      ) : (
        <ul data-testid="element-list" className="mt-2 space-y-1 text-sm">
          {elements.map((el) => (
            <li key={el.id} className="truncate font-mono text-xs" title={describe(el)}>
              {describe(el)}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
