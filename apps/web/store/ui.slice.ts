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

export interface UiSlice {
  tool: Tool;
  /** CSS pixels per PDF point (see lib/coords.ts). */
  zoom: number;
  selectedId: string | null;
  notice: Notice | null;

  setTool: (tool: Tool) => void;
  setZoom: (zoom: number) => void;
  select: (id: string | null) => void;
  showError: (action: Notice["action"], code: string) => void;
  /** Hide the notice — only if it is about `action` (when given). */
  dismissNotice: (action?: Notice["action"]) => void;
}

export const createUiSlice: StateCreator<EditorStore, [], [], UiSlice> = (set) => ({
  tool: "select",
  zoom: 1,
  selectedId: null,
  notice: null,

  setTool: (tool) => set({ tool }),
  setZoom: (zoom) => set({ zoom: Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom)) }),
  select: (selectedId) => set({ selectedId }),
  showError: (action, code) => set({ notice: { action, code } }),
  dismissNotice: (action) =>
    set((s) => (action === undefined || s.notice?.action === action ? { notice: null } : {})),
});
