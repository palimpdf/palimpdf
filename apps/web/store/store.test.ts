import { beforeEach, describe, expect, it } from "vitest";
import type { Edit } from "@/lib/core";
import { createEditorStore } from "./index";

const edit = (text: string): Edit => ({
  type: "overlayText",
  page: 0,
  cover: { x: 0, y: 0, width: 10, height: 10 },
  text,
  fontSize: 12,
});

describe("editor store", () => {
  let store: ReturnType<typeof createEditorStore>;
  beforeEach(() => {
    store = createEditorStore();
  });

  it("undo / redo moves edits between stacks", () => {
    const s = store.getState();
    s.addEdit(edit("a"));
    s.addEdit(edit("b"));
    store.getState().undo();
    expect(store.getState().edits).toEqual([edit("a")]);
    store.getState().redo();
    expect(store.getState().edits).toEqual([edit("a"), edit("b")]);
  });

  it("a new edit clears the redo stack", () => {
    const s = store.getState();
    s.addEdit(edit("a"));
    store.getState().undo();
    store.getState().addEdit(edit("b"));
    expect(store.getState().redoStack).toEqual([]);
  });

  it("opening a new document drops previous edits", () => {
    store.getState().addEdit(edit("a"));
    store.getState().startLoading();
    expect(store.getState().edits).toEqual([]);
    expect(store.getState().status).toBe("loading");
  });

  it("clamps zoom", () => {
    store.getState().setZoom(100);
    expect(store.getState().zoom).toBe(4);
  });

  it("forgets selection and notices of the previous document", () => {
    const s = store.getState();
    s.select("p0-img0");
    s.showError("save", "X");
    store.getState().startLoading();
    expect(store.getState()).toMatchObject({ selectedId: null, notice: null });

    store.getState().select("p0-img0");
    store.getState().closeDocument();
    expect(store.getState().selectedId).toBeNull();
  });

  it("dismisses a notice only for its own action", () => {
    store.getState().showError("save", "X");
    store.getState().dismissNotice("preview");
    expect(store.getState().notice).toEqual({ action: "save", code: "X" });
    store.getState().dismissNotice("save");
    expect(store.getState().notice).toBeNull();
  });
});
