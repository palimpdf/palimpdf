import { create } from "zustand";
import { createDocumentSlice, type DocumentSlice } from "./document.slice";
import { createEditsSlice, type EditsSlice } from "./edits.slice";
import { createUiSlice, type UiSlice } from "./ui.slice";

export type { DocumentStatus } from "./document.slice";
export { type Editing, MAX_ZOOM, MIN_ZOOM, type Notice, type Tool } from "./ui.slice";

// One store composed of slices. Read with selectors: `useEditor((s) => s.zoom)`.
export type EditorStore = DocumentSlice & EditsSlice & UiSlice;

export const createEditorStore = () =>
  create<EditorStore>()((...a) => ({
    ...createDocumentSlice(...a),
    ...createEditsSlice(...a),
    ...createUiSlice(...a),
  }));

export const useEditor = createEditorStore();
