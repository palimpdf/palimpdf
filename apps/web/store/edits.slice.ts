import type { StateCreator } from "zustand";
import type { Edit } from "@/lib/core";
import type { EditorStore } from "./index";

// Edits are commands. Saving = core.apply(original bytes, edits). Undo/redo = moving
// commands between two stacks — nothing is ever mutated in place.
export interface EditsSlice {
  edits: Edit[];
  redoStack: Edit[];

  addEdit: (edit: Edit) => void;
  undo: () => void;
  redo: () => void;
  clearEdits: () => void;
}

export const createEditsSlice: StateCreator<EditorStore, [], [], EditsSlice> = (set) => ({
  edits: [],
  redoStack: [],

  addEdit: (edit) => set((s) => ({ edits: [...s.edits, edit], redoStack: [] })),
  undo: () =>
    set((s) => {
      const last = s.edits.at(-1);
      return last ? { edits: s.edits.slice(0, -1), redoStack: [...s.redoStack, last] } : {};
    }),
  redo: () =>
    set((s) => {
      const next = s.redoStack.at(-1);
      return next ? { edits: [...s.edits, next], redoStack: s.redoStack.slice(0, -1) } : {};
    }),
  clearEdits: () => set({ edits: [], redoStack: [] }),
});
