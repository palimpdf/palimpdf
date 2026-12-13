"use client";

import { useMemo } from "react";
import { useEditor } from "@/store";
import { applyEdits } from "../lib/applyEdits";

/**
 * Elements of the current page as they look after the edits.
 * Derived state: computed from the store, never stored itself.
 */
export function useEditedElements() {
  const elements = useEditor((s) => s.elements);
  const edits = useEditor((s) => s.edits);
  return useMemo(() => applyEdits(elements, edits), [elements, edits]);
}
