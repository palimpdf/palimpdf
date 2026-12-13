// Shared test data for component tests. Shapes are the generated core types.
import type { DocumentInfo, PageElement, PageInfo } from "@/lib/core";
import { useEditor } from "@/store";

export const a4: PageInfo = {
  index: 0,
  mediaBox: { x: 0, y: 0, width: 595, height: 842 },
  cropBox: { x: 0, y: 0, width: 595, height: 842 },
  rotation: 0,
};

export const sideways: PageInfo = { ...a4, rotation: 90 };

/** The image from fixtures/pdfs/image.pdf: 200×150 at (50, 400). On an A4 page at 100% its screen top is 292. */
export const image: PageElement = {
  type: "image",
  id: "p0-img0",
  page: 0,
  bbox: { x: 50, y: 400, width: 200, height: 150 },
};

export const text: PageElement = {
  type: "text",
  id: "p0-txt0",
  page: 0,
  bbox: { x: 72, y: 760, width: 150, height: 18 },
  text: "Image fixture",
  fontSize: 18,
};

export const info: DocumentInfo = {
  version: "1.7",
  pageCount: 1,
  producer: "pdf-editor test fixture",
  sizeBytes: 934,
};

/** Put the store in the "document is open" state. */
export function openDocument(elements: PageElement[] = [image], pages: PageInfo[] = [a4]) {
  useEditor.getState().documentLoaded(info, pages, elements);
}
