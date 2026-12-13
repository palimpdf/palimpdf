import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Edit } from "@/lib/core";
import { logger } from "@/lib/logger";
import { useEditor } from "@/store";
import { openDocument } from "@/test/fixtures";
import { downloadPdf } from "../lib/download";
import { SaveButton } from "./SaveButton";

const fakeCore = { apply: vi.fn() };
vi.mock("@/lib/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/lib/core")>()),
  core: () => fakeCore,
}));
vi.mock("../lib/download", () => ({ downloadPdf: vi.fn() }));
vi.mock("@/lib/logger", () => ({ logger: { error: vi.fn(), warn: vi.fn(), info: vi.fn() } }));

const move: Edit = {
  type: "transformImage",
  elementId: "p0-img0",
  bbox: { x: 100, y: 300, width: 200, height: 150 },
};
const savedPdf = new Uint8Array([37, 80, 68, 70]); // "%PDF"

describe("SaveButton", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    fakeCore.apply.mockResolvedValue(savedPdf);
    openDocument();
  });

  it("is disabled while there is nothing to save", () => {
    render(<SaveButton />);
    expect(screen.getByRole("button", { name: "Save PDF" })).toBeDisabled();
  });

  it("is enabled after an edit", () => {
    useEditor.getState().addEdit(move);
    render(<SaveButton />);
    expect(screen.getByRole("button", { name: "Save PDF" })).toBeEnabled();
  });

  // TASK (edit images) — step 4 makes the tests below pass.
  it("applies the edits in the core and downloads the result", async () => {
    useEditor.getState().addEdit(move);
    render(<SaveButton />);
    await userEvent.click(screen.getByRole("button", { name: "Save PDF" }));

    await vi.waitFor(() => expect(downloadPdf).toHaveBeenCalledWith(savedPdf, "edited.pdf"));
    expect(fakeCore.apply).toHaveBeenCalledWith([move]);
  });

  it("shows 'Saving…' while the core works", async () => {
    fakeCore.apply.mockReturnValue(new Promise(() => {})); // never resolves
    useEditor.getState().addEdit(move);
    render(<SaveButton />);
    await userEvent.click(screen.getByRole("button", { name: "Save PDF" }));

    expect(await screen.findByRole("button", { name: "Saving…" })).toBeDisabled();
  });

  it("logs a core error with its code and becomes clickable again", async () => {
    fakeCore.apply.mockRejectedValue({ code: "INVALID_EDIT", message: "nope" });
    useEditor.getState().addEdit(move);
    render(<SaveButton />);
    await userEvent.click(screen.getByRole("button", { name: "Save PDF" }));

    await vi.waitFor(() => expect(logger.error).toHaveBeenCalledWith("INVALID_EDIT", { edits: 1 }, undefined));
    expect(screen.getByRole("button", { name: "Save PDF" })).toBeEnabled();
    expect(downloadPdf).not.toHaveBeenCalled();
  });

  it("tells the user that saving failed, and clears that after a successful save", async () => {
    fakeCore.apply.mockRejectedValueOnce({ code: "INVALID_EDIT", message: "nope" });
    useEditor.getState().addEdit(move);
    render(<SaveButton />);

    await userEvent.click(screen.getByRole("button", { name: "Save PDF" }));
    await vi.waitFor(() => expect(useEditor.getState().notice).toEqual({ action: "save", code: "INVALID_EDIT" }));

    await userEvent.click(screen.getByRole("button", { name: "Save PDF" }));
    await vi.waitFor(() => expect(useEditor.getState().notice).toBeNull());
  });
});
