import type { Edit, PageElement, Rect } from "@/lib/core";

/**
 * Elements as they look after the edits (for the overlay boxes).
 * For each element only the LAST edit counts — same rule as in Rust (`edit::apply`).
 * Never mutates the inputs.
 *
 * TASK (edit images) — step 1. Tests: `pnpm test:web applyEdits`
 */
export function applyEdits(elements: PageElement[], edits: Edit[]): PageElement[] {
  const moved = new Map<string, Rect>();
  for (const edit of edits) {
    if (edit.type === "transformImage") {
      moved.set(edit.elementId, edit.bbox);
    }
  }
  return elements.map((el) => {
    const bbox = moved.get(el.id);
    return bbox ? {...el, bbox} : el;
  });
}
