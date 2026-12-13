import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { closePdfJs } from "@/features/viewer";
import type { Edit } from "@/lib/core";
import { MAX_ZOOM, MIN_ZOOM, useEditor } from "@/store";
import { openDocument } from "@/test/fixtures";
import { Toolbar } from "./Toolbar";

const fakeCore = { close: vi.fn(async () => {}), apply: vi.fn() };
vi.mock("@/lib/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/lib/core")>()),
  core: () => fakeCore,
}));
vi.mock("@/features/viewer", () => ({ closePdfJs: vi.fn(async () => {}) }));

const move = (x: number): Edit => ({
  type: "transformImage",
  elementId: "p0-img0",
  bbox: { x, y: 0, width: 10, height: 10 },
});

describe("Toolbar", () => {
  beforeEach(() => vi.clearAllMocks());

  it("is a labelled toolbar", () => {
    openDocument();
    render(<Toolbar />);
    expect(screen.getByRole("toolbar", { name: "Editor tools" })).toBeInTheDocument();
  });
  it("has undo/redo disabled without history", () => {
    openDocument();
    render(<Toolbar />);
    expect(screen.getByRole("button", { name: "Undo" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Redo" })).toBeDisabled();
  });

  it("undoes and redoes edits", async () => {
    openDocument();
    useEditor.getState().addEdit(move(1));
    render(<Toolbar />);

    await userEvent.click(screen.getByRole("button", { name: "Undo" }));
    expect(useEditor.getState().edits).toEqual([]);
    expect(screen.getByRole("button", { name: "Undo" })).toBeDisabled();

    await userEvent.click(screen.getByRole("button", { name: "Redo" }));
    expect(useEditor.getState().edits).toEqual([move(1)]);
    expect(screen.getByRole("button", { name: "Redo" })).toBeDisabled();
  });

  it("zooms in and out", async () => {
    openDocument();
    render(<Toolbar />);
    expect(screen.getByText("100%")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Zoom in" }));
    expect(screen.getByText("125%")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Zoom out" }));
    await userEvent.click(screen.getByRole("button", { name: "Zoom out" }));
    expect(screen.getByText("80%")).toBeInTheDocument();
  });

  it("disables zooming beyond the limits", () => {
    openDocument();
    useEditor.getState().setZoom(MAX_ZOOM);
    const { rerender } = render(<Toolbar />);
    expect(screen.getByRole("button", { name: "Zoom in" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Zoom out" })).toBeEnabled();

    useEditor.getState().setZoom(MIN_ZOOM);
    rerender(<Toolbar />);
    expect(screen.getByRole("button", { name: "Zoom out" })).toBeDisabled();
  });

  it("has a Save button", () => {
    openDocument();
    render(<Toolbar />);
    expect(screen.getByRole("button", { name: "Save PDF" })).toBeInTheDocument();
  });

  it("closes the document and frees its memory in both workers", async () => {
    openDocument();
    useEditor.getState().addEdit(move(1));
    render(<Toolbar />);

    await userEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(useEditor.getState()).toMatchObject({ status: "idle", info: null, edits: [] });
    expect(fakeCore.close).toHaveBeenCalledOnce();
    expect(closePdfJs).toHaveBeenCalledOnce();
  });
});
