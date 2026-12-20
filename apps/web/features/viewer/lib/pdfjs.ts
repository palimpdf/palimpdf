// pdf.js setup + the currently open pdf.js document.
//
// Why a separate copy of the document?
//   The Rust core (our worker) owns the bytes for parsing and editing.
//   pdf.js has its OWN worker and parser, used only to *draw* pages.
//   Both get their own copy of the bytes.
//
// Rules:
//   - Import pdf.js ONLY with a dynamic `await import("pdfjs-dist")` inside a function.
//     A top-level `import ... from "pdfjs-dist"` breaks the static build, because Next
//     pre-renders pages in Node, where pdf.js' browser APIs don't exist.
//     (`import type { ... } from "pdfjs-dist"` at the top is fine — types disappear at build time.)
//   - Load the library and create its worker once, not on every file open.
//   - Opening a new file must destroy the previous pdf.js document (frees memory + worker resources).
//   - Components read the document with `usePdfJsDocument()`, so they re-render when it changes
//     (new file, or a new preview after an edit).

import type { PDFDocumentLoadingTask, PDFDocumentProxy } from "pdfjs-dist";
import { useSyncExternalStore } from "react";

let lib: Promise<typeof import("pdfjs-dist")> | null = null;
let task: PDFDocumentLoadingTask | null = null;
let current: PDFDocumentProxy | null = null;
const listeners = new Set<() => void>();

/** Load pdf.js once and point it at its worker. */
async function loadPdfJs() {
  if (lib === null) {
    lib = import("pdfjs-dist").then((pdfjs) => {
      pdfjs.GlobalWorkerOptions.workerPort = new Worker(
        new URL("pdfjs-dist/build/pdf.worker.min.mjs", import.meta.url),
        { type: "module" },
      );
      return pdfjs;
    });
  }
  return lib;
}

/**
 * Open a document in pdf.js (a new file, or the preview after edits) and return it.
 * The new document is loaded first and only then replaces the old one, so the page
 * never flashes empty; the old one is destroyed afterwards.
 */
export async function openPdfJs(bytes: Uint8Array): Promise<PDFDocumentProxy> {
  const pdfjs = await loadPdfJs();
  const nextTask = pdfjs.getDocument({ data: bytes });
  const next = await nextTask.promise;

  const previousTask = task;
  task = nextTask;
  current = next;
  for (const notify of listeners) notify();

  await previousTask?.destroy();
  return next;
}

// "Is this document on screen yet?" — PageCanvas reports finished drawings, so the
// editor can swap its own overlay (the text being typed) at the same moment.
const drawn = new WeakSet<PDFDocumentProxy>();
const waiting = new WeakMap<PDFDocumentProxy, (() => void)[]>();

/** Called by PageCanvas when it finished drawing a page of `doc`. */
export function markDrawn(doc: PDFDocumentProxy): void {
  drawn.add(doc);
  for (const resolve of waiting.get(doc) ?? []) resolve();
  waiting.delete(doc);
}

/** Resolves once a page of `doc` is on screen — or after `timeoutMs`, whatever comes first. */
export function whenDrawn(doc: PDFDocumentProxy, timeoutMs = 2000): Promise<void> {
  if (drawn.has(doc)) return Promise.resolve();
  return new Promise((resolve) => {
    waiting.set(doc, [...(waiting.get(doc) ?? []), resolve]);
    setTimeout(resolve, timeoutMs);
  });
}

/** Forget the current document and free its memory in the pdf.js worker. */
export async function closePdfJs(): Promise<void> {
  const previousTask = task;
  task = null;
  current = null;
  for (const notify of listeners) notify();
  await previousTask?.destroy();
}

/** The currently open pdf.js document, or null. */
export function pdfJsDocument(): PDFDocumentProxy | null {
  return current;
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** React hook: the current pdf.js document; re-renders the component when it changes. */
export function usePdfJsDocument(): PDFDocumentProxy | null {
  return useSyncExternalStore(subscribe, pdfJsDocument, () => null);
}
