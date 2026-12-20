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

/** The text line from fixtures/pdfs/image.pdf (Helvetica 18 at baseline y = 760), as the core reports it. */
export const text: PageElement = {
  type: "text",
  id: "p0-txt0",
  page: 0,
  bbox: { x: 72, y: 756.274, width: 104.04, height: 16.65 },
  text: "Image fixture",
  fontSize: 18,
  spans: [{ text: "Image fixture", fontName: "Helvetica", color: "#000000" }],
  angle: 0,
  lines: [{ baseline: [72, 760], width: 104.04, text: "Image fixture" }],
  align: "left",
  leading: 21.6,
  left: 72,
  width: 104.04,
  indent: 0,
};

/** A line in three styles, like "**Pogrubienie** i *kursywa*" in fixtures/pdfs/chrome-polish.pdf. */
export const styledText: PageElement = {
  type: "text",
  id: "p0-txt1",
  page: 0,
  bbox: { x: 72, y: 700, width: 150, height: 14 },
  text: "Bold and italic",
  fontSize: 12,
  spans: [
    { text: "Bold ", fontName: "DejaVuSerif-Bold", color: "#000000" },
    { text: "and ", fontName: "DejaVuSerif", color: "#000000" },
    { text: "italic", fontName: "DejaVuSerif-Italic", color: "#cc0000" },
  ],
  angle: 0,
  lines: [{ baseline: [72, 703], width: 150, text: "Bold and italic" }],
  align: "left",
  leading: 14.4,
  left: 72,
  width: 150,
  indent: 0,
};

/** A justified paragraph with an indented first line, like the second block of fixtures/pdfs/chrome-paragraphs.pdf. */
export const paragraph: PageElement = {
  type: "text",
  id: "p0-txt1",
  page: 0,
  bbox: { x: 56.7, y: 670, width: 340, height: 72 },
  text: "Wynajmujący oddaje Najemcy do używania lokal mieszkalny położony w Gdańsku.",
  fontSize: 11,
  spans: [
    { text: "Wynajmujący oddaje Najemcy do używania lokal mieszkalny położony w Gdańsku.", fontName: "DejaVuSerif", color: "#000000" },
  ],
  angle: 0,
  lines: [
    { baseline: [85, 737.9], width: 311.7, text: "Wynajmujący oddaje Najemcy do używania lokal" },
    { baseline: [56.7, 722.1], width: 150, text: "mieszkalny położony w Gdańsku." },
  ],
  align: "justify",
  leading: 15.75,
  left: 56.7,
  width: 340,
  indent: 28.3,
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
