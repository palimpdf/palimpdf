"use client";

import type { PageInfo } from "@/lib/core";
import { viewportFor } from "@/lib/coords";
import { useEditor } from "@/store";
import { useEditedElements } from "../hooks/useEditedElements";
import { ElementBox } from "./ElementBox";
import { TextEditor } from "./TextEditor";
import { originalSpans, sameSpans } from "../lib/spans";

// Boxes over the page for every element the core found, at their *edited* positions.
// Positions come from PDF space via lib/coords.ts — never compute them here.
// The text being edited is an editor instead of a box.
export function ElementOverlay({ page, scale }: { page: PageInfo; scale: number }) {
  const elements = useEditedElements();
  const selectedId = useEditor((s) => s.selectedId);
  const editing = useEditor((s) => s.editing);
  const select = useEditor((s) => s.select);
  const addEdit = useEditor((s) => s.addEdit);
  const startEditing = useEditor((s) => s.startEditing);
  const stopEditing = useEditor((s) => s.stopEditing);
  const markDirty = useEditor((s) => s.markDirty);
  const viewport = viewportFor(page, scale);

  return (
    <div className="absolute inset-0">
      {elements.map((el) =>
        el.type === "text" && el.id === editing?.id ? (
          <TextEditor
            key={el.id}
            element={el}
            viewport={viewport}
            caret={editing.caret}
            phase={editing.phase}
            onChange={() => markDirty(el.id)}
            onCommit={(spans) => {
              if (!sameSpans(spans, originalSpans(el))) addEdit({ type: "editText", elementId: el.id, spans });
              stopEditing();
            }}
            onCancel={stopEditing}
          />
        ) : (
          <ElementBox
            key={el.id}
            element={el}
            viewport={viewport}
            selected={el.id === selectedId}
            onSelect={() => select(el.id)}
            onChange={(bbox) => addEdit({ type: "transformImage", elementId: el.id, bbox })}
            onEdit={el.type === "text" ? (caret) => startEditing(el.id, caret) : undefined}
          />
        ),
      )}
    </div>
  );
}
