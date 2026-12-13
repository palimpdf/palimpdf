// @vitest-environment jsdom
import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// Fake pdf.js: every getDocument() returns a loading task with its own document.
const pdfjs = vi.hoisted(() => {
  const tasks: { promise: Promise<{ id: number }>; destroy: ReturnType<typeof vi.fn> }[] = [];
  return {
    tasks,
    GlobalWorkerOptions: { workerPort: null as unknown },
    getDocument: vi.fn(() => {
      const task = { promise: Promise.resolve({ id: tasks.length + 1 }), destroy: vi.fn(async () => {}) };
      tasks.push(task);
      return task;
    }),
  };
});
vi.mock("pdfjs-dist", () => pdfjs);

class FakeWorker {
  static count = 0;
  constructor() {
    FakeWorker.count++;
  }
}

describe("pdf.js wrapper", () => {
  beforeEach(() => {
    vi.resetModules(); // pdfjs.ts keeps the library and document in module variables
    pdfjs.tasks.length = 0;
    pdfjs.getDocument.mockClear();
    FakeWorker.count = 0;
    vi.stubGlobal("Worker", FakeWorker);
  });
  afterEach(() => cleanup());

  it("starts nothing until a document is opened", async () => {
    const { pdfJsDocument } = await import("./pdfjs");
    expect(pdfJsDocument()).toBeNull();
    expect(FakeWorker.count).toBe(0);
  });

  it("loads pdf.js and its worker once, then opens documents", async () => {
    const { openPdfJs, pdfJsDocument } = await import("./pdfjs");
    await openPdfJs(new Uint8Array([1]));
    await openPdfJs(new Uint8Array([2]));

    expect(FakeWorker.count).toBe(1);
    expect(pdfjs.GlobalWorkerOptions.workerPort).toBeInstanceOf(FakeWorker);
    expect(pdfjs.getDocument).toHaveBeenNthCalledWith(2, { data: new Uint8Array([2]) });
    expect(pdfJsDocument()).toEqual({ id: 2 });
  });

  it("destroys the previous document after the new one is ready", async () => {
    const { openPdfJs } = await import("./pdfjs");
    await openPdfJs(new Uint8Array([1]));
    expect(pdfjs.tasks[0]?.destroy).not.toHaveBeenCalled();
    await openPdfJs(new Uint8Array([2]));
    expect(pdfjs.tasks[0]?.destroy).toHaveBeenCalledOnce();
    expect(pdfjs.tasks[1]?.destroy).not.toHaveBeenCalled();
  });

  it("closes the document", async () => {
    const { closePdfJs, openPdfJs, pdfJsDocument } = await import("./pdfjs");
    await openPdfJs(new Uint8Array([1]));
    await closePdfJs();
    expect(pdfJsDocument()).toBeNull();
    expect(pdfjs.tasks[0]?.destroy).toHaveBeenCalledOnce();
  });

  it("re-renders components when the document changes", async () => {
    const { closePdfJs, openPdfJs, usePdfJsDocument } = await import("./pdfjs");
    const { result } = renderHook(() => usePdfJsDocument());
    expect(result.current).toBeNull();

    await act(() => openPdfJs(new Uint8Array([1])));
    expect(result.current).toEqual({ id: 1 });

    await act(() => closePdfJs());
    expect(result.current).toBeNull();
  });
});
