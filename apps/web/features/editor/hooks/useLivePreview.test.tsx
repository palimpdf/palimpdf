import { renderHook, waitFor } from "@testing-library/react";
import { act } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { openPdfJs } from "@/features/viewer";
import type { Edit } from "@/lib/core";
import { useEditor } from "@/store";
import { openDocument } from "@/test/fixtures";
import { useLivePreview } from "./useLivePreview";

const fakeCore = { apply: vi.fn() };
vi.mock("@/lib/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/lib/core")>()),
  core: () => fakeCore,
}));
vi.mock("@/features/viewer", () => ({ openPdfJs: vi.fn(async () => ({})), whenDrawn: vi.fn(async () => {}) }));
vi.mock("@/lib/logger", () => ({ logger: { error: vi.fn(), warn: vi.fn(), info: vi.fn() } }));

const move = (x: number): Edit => ({
  type: "transformImage",
  elementId: "p0-img0",
  bbox: { x, y: 0, width: 10, height: 10 },
});
const pdf = (n: number) => new Uint8Array([37, 80, 68, 70, n]);

describe("useLivePreview", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    fakeCore.apply.mockImplementation(async (edits: Edit[]) => pdf(edits.length));
    openDocument();
  });

  it("does nothing for a freshly opened document", async () => {
    renderHook(() => useLivePreview());
    await act(async () => {});
    expect(fakeCore.apply).not.toHaveBeenCalled();
  });

  it("shows the PDF built by the core after every edit", async () => {
    renderHook(() => useLivePreview());
    act(() => useEditor.getState().addEdit(move(1)));

    await waitFor(() => expect(openPdfJs).toHaveBeenCalledWith(pdf(1)));
    expect(fakeCore.apply).toHaveBeenCalledWith([move(1)]);
  });

  it("goes back to the original after undoing everything", async () => {
    renderHook(() => useLivePreview());
    act(() => useEditor.getState().addEdit(move(1)));
    await waitFor(() => expect(openPdfJs).toHaveBeenCalledTimes(1));

    act(() => useEditor.getState().undo());
    await waitFor(() => expect(openPdfJs).toHaveBeenLastCalledWith(pdf(0)));
  });

  it("never shows an outdated result", async () => {
    let finishFirst: (bytes: Uint8Array) => void = () => {};
    fakeCore.apply
      .mockImplementationOnce(() => new Promise((resolve) => (finishFirst = resolve)))
      .mockImplementationOnce(async () => pdf(2));
    renderHook(() => useLivePreview());

    act(() => useEditor.getState().addEdit(move(1))); // slow
    act(() => useEditor.getState().addEdit(move(2))); // fast
    await waitFor(() => expect(openPdfJs).toHaveBeenCalledWith(pdf(2)));

    await act(async () => finishFirst(pdf(1))); // the first one finishes last
    expect(openPdfJs).toHaveBeenCalledTimes(1);
  });

  it("tells the user when the preview could not be built", async () => {
    fakeCore.apply.mockRejectedValue({ code: "WRITE_FAILED", message: "x" });
    renderHook(() => useLivePreview());
    act(() => useEditor.getState().addEdit(move(1)));

    await waitFor(() => expect(useEditor.getState().notice).toEqual({ action: "preview", code: "WRITE_FAILED" }));
  });

  it("clears its own error notice once a preview works again", async () => {
    useEditor.getState().showError("preview", "WRITE_FAILED");
    renderHook(() => useLivePreview());
    act(() => useEditor.getState().addEdit(move(1)));
    await waitFor(() => expect(useEditor.getState().notice).toBeNull());
  });

  it("editing: nothing happens until the text changes", async () => {
    renderHook(() => useLivePreview());
    act(() => useEditor.getState().startEditing("p0-txt0", { x: 10, y: 5 }));
    await act(async () => {});
    expect(fakeCore.apply).not.toHaveBeenCalled();
    expect(useEditor.getState().editing?.phase).toBe("opening");
  });

  it("editing: hides the changed line, then shows the saved text — the editor follows the page", async () => {
    renderHook(() => useLivePreview());
    act(() => useEditor.getState().startEditing("p0-txt0", { x: 10, y: 5 }));
    act(() => useEditor.getState().markDirty("p0-txt0"));
    const hidden: Edit = { type: "editText", elementId: "p0-txt0", spans: [{ text: "", style: 0 }] };
    await waitFor(() => expect(fakeCore.apply).toHaveBeenLastCalledWith([hidden]));
    await waitFor(() => expect(useEditor.getState().editing?.phase).toBe("open"));

    const saved: Edit = { type: "editText", elementId: "p0-txt0", spans: [{ text: "New", style: 0 }] };
    act(() => {
      useEditor.getState().addEdit(saved);
      useEditor.getState().stopEditing();
    });
    expect(useEditor.getState().editing?.phase).toBe("closing"); // until the page shows "New"
    await waitFor(() => expect(fakeCore.apply).toHaveBeenLastCalledWith([saved]));
    await waitFor(() => expect(useEditor.getState().editing).toBeNull());
  });

  it("editing never gets stuck when the preview fails", async () => {
    fakeCore.apply.mockRejectedValue({ code: "WRITE_FAILED", message: "x" });
    renderHook(() => useLivePreview());
    act(() => useEditor.getState().startEditing("p0-txt0"));
    act(() => useEditor.getState().markDirty("p0-txt0"));
    await waitFor(() => expect(useEditor.getState().editing?.phase).toBe("open"));
    act(() => useEditor.getState().stopEditing());
    await waitFor(() => expect(useEditor.getState().editing).toBeNull());
  });
});
