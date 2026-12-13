// The core worker's API, as a factory over the wasm module — so it can be unit-tested
// with a fake module (see coreApi.test.ts). `core.worker.ts` wires it to the real one.
//
// Errors from Rust are thrown as plain `{ code, message }` objects and survive
// the trip through Comlink unchanged.
import { transfer } from "comlink";
import type * as Wasm from "@pdf-editor/wasm";
import type { DocumentInfo, Edit, PageElement, PageInfo } from "@pdf-editor/wasm/types";

/** The parts of the generated wasm module the worker uses. */
export type WasmModule = Pick<typeof Wasm, "default" | "PdfSession" | "version">;

export function createCoreApi(wasm: WasmModule) {
  let ready: Promise<unknown> | null = null;
  let session: Wasm.PdfSession | null = null;

  const loadWasm = () => (ready ??= wasm.default());

  const current = (): Wasm.PdfSession => {
    if (!session) throw { code: "NO_DOCUMENT", message: "no document is open" };
    return session;
  };

  const close = () => {
    session?.free(); // wasm memory is not garbage-collected — free it explicitly
    session = null;
  };

  return {
    /** Parse a PDF and keep it open in wasm memory (closes the previous one). */
    async open(bytes: Uint8Array): Promise<DocumentInfo> {
      await loadWasm();
      close();
      session = wasm.PdfSession.open(bytes);
      return session.info() as DocumentInfo;
    },

    /** Geometry (boxes + rotation) of all pages. */
    async pages(): Promise<PageInfo[]> {
      return current().pages() as PageInfo[];
    },

    /** Selectable elements of a 0-based page. */
    async pageElements(page: number): Promise<PageElement[]> {
      return current().pageElements(page) as PageElement[];
    },

    /** Apply edits to the original bytes; returns the new PDF (transferred, not copied). */
    async apply(edits: Edit[]): Promise<Uint8Array> {
      const out = current().apply(edits);
      return transfer(out, [out.buffer as ArrayBuffer]);
    },

    /** Free the open document. */
    async close(): Promise<void> {
      close();
    },

    async coreVersion(): Promise<string> {
      await loadWasm();
      return wasm.version();
    },
  };
}

export type CoreApi = ReturnType<typeof createCoreApi>;
