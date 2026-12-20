import type { Edit, EditSpan, PageElement, Rect } from "@/lib/core";

/**
 * Elements as they look after the edits (for the overlay boxes and the list).
 * For each element only the LAST edit counts — same rule as in Rust (`edit::apply`).
 * Never mutates the inputs.
 *
 * - `transformImage`: the image gets the new bbox.
 * - `editText`: the line gets the new pieces of text (each in the style of the original
 *   span it names); no text removes it. The box keeps its start and height and its width
 *   is scaled by the text length — an estimate, the core only measures real glyphs when
 *   it writes the PDF.
 */
export function applyEdits(elements: PageElement[], edits: Edit[]): PageElement[] {
  const moved = new Map<string, Rect>();
  const texts = new Map<string, EditSpan[]>();
  for (const edit of edits) {
    if (edit.type === "transformImage") moved.set(edit.elementId, edit.bbox);
    else texts.set(edit.elementId, edit.spans);
  }

  return elements.flatMap((el): PageElement[] => {
    if (el.type === "image") {
      const bbox = moved.get(el.id);
      return [bbox ? { ...el, bbox } : el];
    }
    const edited = texts.get(el.id);
    if (edited === undefined) return [el];
    const text = edited.map((span) => span.text).join("");
    if (text.trim() === "") return [];
    const spans = edited.map((piece) => ({ ...(el.spans[piece.style] ?? el.spans[0]!), text: piece.text }));
    const ratio = text.length / Math.max(el.text.length, 1);
    return [{ ...el, text, spans, bbox: { ...el.bbox, width: el.bbox.width * ratio } }];
  });
}
