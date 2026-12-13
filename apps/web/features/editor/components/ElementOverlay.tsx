"use client";

import type { PageInfo } from "@/lib/core";
import { viewportFor } from "@/lib/coords";
import { useEditor } from "@/store";
import { useEditedElements } from "../hooks/useEditedElements";
import { ElementBox } from "./ElementBox";

// Boxes over the page for every element the core found, at their *edited* positions.
// Positions come from PDF space via lib/coords.ts — never compute them here.
export function ElementOverlay({ page, scale }: { page: PageInfo; scale: number }) {
  const elements = useEditedElements();
  const selectedId = useEditor((s) => s.selectedId);
  const select = useEditor((s) => s.select);
  const addEdit = useEditor((s) => s.addEdit);
  const viewport = viewportFor(page, scale);

  return (
    <div className="absolute inset-0">
      {elements.map((el) => (
        <ElementBox
          key={el.id}
          element={el}
          viewport={viewport}
          selected={el.id === selectedId}
          onSelect={() => select(el.id)}
          onChange={(bbox) => addEdit({ type: "transformImage", elementId: el.id, bbox })}
        />
      ))}
    </div>
  );
}
