import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { useEditor } from "@/store";
import { image, openDocument } from "@/test/fixtures";
import { EditorShell } from "./EditorShell";

// The page canvas is drawn by pdf.js — not needed to test the layout.
vi.mock("@/features/viewer", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/features/viewer")>()),
  openPdfJs: vi.fn(async () => {}),
}));

describe("EditorShell", () => {
  it("shows the open screen until a document is ready", () => {
    render(<EditorShell />);
    expect(screen.getByRole("heading", { name: "PDF Editor" })).toBeInTheDocument();
    expect(screen.getByTestId("file-input")).toBeInTheDocument();
    expect(screen.queryByRole("toolbar")).not.toBeInTheDocument();
  });

  it("keeps the open screen while loading", () => {
    useEditor.getState().startLoading();
    render(<EditorShell />);
    expect(screen.getByText("Reading…")).toBeInTheDocument();
  });

  it("shows toolbar, page and side panel for an open document", () => {
    openDocument([image]);
    render(<EditorShell />);
    expect(screen.getByRole("toolbar")).toBeInTheDocument();
    expect(screen.getByTestId("page-view")).toBeInTheDocument();
    expect(screen.getByTestId("element-box-p0-img0")).toBeInTheDocument();
    expect(screen.getByTestId("doc-info")).toBeInTheDocument();
    expect(screen.getByTestId("element-list")).toBeInTheDocument();
  });

  it("shows failures under the toolbar", () => {
    openDocument();
    useEditor.getState().showError("save", "INVALID_EDIT");
    render(<EditorShell />);
    expect(screen.getByRole("alert")).toHaveTextContent("INVALID_EDIT");
  });

  it("goes back to the open screen after closing", () => {
    openDocument();
    const { rerender } = render(<EditorShell />);
    useEditor.getState().closeDocument();
    rerender(<EditorShell />);
    expect(screen.getByTestId("file-input")).toBeInTheDocument();
  });
});
