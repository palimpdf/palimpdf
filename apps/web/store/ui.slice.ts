import type { StateCreator } from "zustand";
import type { EditorStore } from "./index";

export type Tool = "select" | "text";

export const MIN_ZOOM = 0.25;
export const MAX_ZOOM = 4;

/** Something that failed and that the user must know about (it is also logged). */
export interface Notice {
  action: "save" | "preview";
  /** Stable error code, e.g. INVALID_EDIT (see PdfError::code in Rust). */
  code: string;
}

/**
 * A text line being edited in place. The page and the editor swap without flicker:
 * - "opening": the editor has the caret, but its text is invisible — the page keeps
 *   showing the real line. Nothing moves until the user changes something (`dirty`);
 *   then the preview without the line is built and drawn…
 * - "open": …and the editor's text becomes visible in the same frame;
 * - "closing": saved or cancelled — the editor stays until the page shows the result.
 */
export interface Editing {
  id: string;
  /** Where the user clicked, in CSS px from the top-left corner of the text's box
   * (null: caret at the end). */
  caret: { x: number; y: number } | null;
  phase: "opening" | "open" | "closing";
  /** The user typed something (the page must stop showing the original line). */
  dirty: boolean;
}

export interface UiSlice {
  tool: Tool;
  /** CSS pixels per PDF point (see lib/coords.ts). */
  zoom: number;
  selectedId: string | null;
  editing: Editing | null;
  notice: Notice | null;

  setTool: (tool: Tool) => void;
  setZoom: (zoom: number) => void;
  select: (id: string | null) => void;
  startEditing: (id: string, caret?: Editing["caret"]) => void;
  /** The preview reached `phase` for the line `id` (ignored if another line is edited now). */
  editingPhase: (id: string, phase: Editing["phase"]) => void;
  /** The user changed the text of line `id`. */
  markDirty: (id: string) => void;
  /** Save or cancel: the editor stays until the preview shows the result (`finishEditing`);
   * nothing changed → it goes at once. */
  stopEditing: () => void;
  finishEditing: (id: string) => void;
  showError: (action: Notice["action"], code: string) => void;
  /** Hide the notice — only if it is about `action` (when given). */
  dismissNotice: (action?: Notice["action"]) => void;
}

export const createUiSlice: StateCreator<EditorStore, [], [], UiSlice> = (set) => ({
  tool: "select",
  zoom: 1,
  selectedId: null,
  editing: null,
  notice: null,

  setTool: (tool) => set({ tool }),
  setZoom: (zoom) => set({ zoom: Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom)) }),
  select: (selectedId) => set({ selectedId }),
  startEditing: (id, caret = null) =>
    set({ editing: { id, caret, phase: "opening", dirty: false }, selectedId: id }),
  editingPhase: (id, phase) => set((s) => (s.editing?.id === id ? { editing: { ...s.editing, phase } } : {})),
  markDirty: (id) => set((s) => (s.editing?.id === id && !s.editing.dirty ? { editing: { ...s.editing, dirty: true } } : {})),
  stopEditing: () =>
    set((s) => {
      if (!s.editing) return {};
      return s.editing.dirty ? { editing: { ...s.editing, phase: "closing" } } : { editing: null };
    }),
  finishEditing: (id) => set((s) => (s.editing?.id === id ? { editing: null } : {})),
  showError: (action, code) => set({ notice: { action, code } }),
  dismissNotice: (action) =>
    set((s) => (action === undefined || s.notice?.action === action ? { notice: null } : {})),
});
