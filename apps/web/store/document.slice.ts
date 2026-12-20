import type { StateCreator } from "zustand";
import type { DocumentInfo, PageElement, PageInfo } from "@/lib/core";
import type { EditorStore } from "./index";

export type DocumentStatus = "idle" | "loading" | "ready" | "error";

// Metadata only. The PDF bytes live in the core worker, never in the store.
export interface DocumentSlice {
  status: DocumentStatus;
  info: DocumentInfo | null;
  errorCode: string | null;
  /** Geometry of every page (index = page number, 0-based). */
  pages: PageInfo[];
  /** 0-based index of the page being shown. */
  currentPage: number;
  /** Selectable elements of the current page. */
  elements: PageElement[];

  startLoading: () => void;
  documentLoaded: (info: DocumentInfo, pages: PageInfo[], elements: PageElement[]) => void;
  documentFailed: (code: string) => void;
  closeDocument: () => void;
}

const empty = {
  status: "idle" as DocumentStatus,
  info: null,
  errorCode: null,
  pages: [],
  currentPage: 0,
  elements: [],
};

// Things from other slices that belong to the *previous* document and must not leak
// into the next one (element ids like "p0-img0" repeat across documents).
const perDocumentUi = { selectedId: null, editing: null, notice: null };

export const createDocumentSlice: StateCreator<EditorStore, [], [], DocumentSlice> = (set, get) => ({
  ...empty,

  startLoading: () => {
    get().clearEdits();
    set({ ...empty, ...perDocumentUi, status: "loading" });
  },
  documentLoaded: (info, pages, elements) => set({ status: "ready", info, pages, elements, errorCode: null }),
  documentFailed: (code) => set({ ...empty, status: "error", errorCode: code }),
  closeDocument: () => {
    get().clearEdits();
    set({ ...empty, ...perDocumentUi });
  },
});
