import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { openPdfJs } from "@/features/viewer";
import { core } from "@/lib/core";
import { logger } from "@/lib/logger";
import { useEditor } from "@/store";
import { a4, image, info } from "@/test/fixtures";
import { OpenDocument } from "./OpenDocument";

// The Rust core (worker) and pdf.js are replaced by fakes — this tests the UI flow only.
const fakeCore = { open: vi.fn(), pages: vi.fn(), pageElements: vi.fn() };
vi.mock("@/lib/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/lib/core")>()),
  core: () => fakeCore,
}));
vi.mock("@/features/viewer", () => ({ openPdfJs: vi.fn(async () => {}) }));
vi.mock("@/lib/logger", () => ({ logger: { error: vi.fn(), warn: vi.fn(), info: vi.fn() } }));

const pdf = () => new File(["%PDF-1.7 fake"], "contract.pdf", { type: "application/pdf" });

describe("OpenDocument", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    fakeCore.open.mockResolvedValue(info);
    fakeCore.pages.mockResolvedValue([a4]);
    fakeCore.pageElements.mockResolvedValue([image]);
  });

  it("opens the chosen file in the core and in pdf.js", async () => {
    render(<OpenDocument />);
    await userEvent.upload(screen.getByTestId("file-input"), pdf());

    await vi.waitFor(() => expect(useEditor.getState().status).toBe("ready"));
    expect(core().open).toHaveBeenCalledOnce();
    expect(openPdfJs).toHaveBeenCalledOnce();
    expect(useEditor.getState()).toMatchObject({ info, pages: [a4], elements: [image] });
  });

  it("shows a stable error code when the core rejects the file", async () => {
    fakeCore.open.mockRejectedValue({ code: "PARSE_FAILED", message: "bad" });
    render(<OpenDocument />);
    await userEvent.upload(screen.getByTestId("file-input"), pdf());

    expect(await screen.findByRole("alert")).toHaveTextContent("PARSE_FAILED");
  });

  it("logs failures without the file name or content", async () => {
    fakeCore.open.mockRejectedValue({ code: "PARSE_FAILED", message: "bad" });
    render(<OpenDocument />);
    await userEvent.upload(screen.getByTestId("file-input"), pdf());
    await screen.findByRole("alert");

    expect(logger.error).toHaveBeenCalledWith("PARSE_FAILED", { sizeBytes: pdf().size }, undefined);
    expect(JSON.stringify(vi.mocked(logger.error).mock.calls)).not.toContain("contract");
  });

  it("keeps the file chosen last when two are opened quickly", async () => {
    const other = { ...info, pageCount: 9 };
    let finishFirst: (value: typeof info) => void = () => {};
    fakeCore.open
      .mockImplementationOnce(() => new Promise((resolve) => (finishFirst = resolve)))
      .mockResolvedValueOnce(other);
    render(<OpenDocument />);
    const input = screen.getByTestId("file-input");

    await userEvent.upload(input, pdf()); // slow
    await userEvent.upload(input, pdf()); // fast
    await vi.waitFor(() => expect(useEditor.getState().info).toEqual(other));

    finishFirst(info); // the first file finishes last…
    await new Promise((r) => setTimeout(r, 0));
    expect(useEditor.getState().info).toEqual(other); // …and is ignored
  });

  it("shows progress while reading", async () => {
    fakeCore.open.mockReturnValue(new Promise(() => {})); // never resolves
    render(<OpenDocument />);
    await userEvent.upload(screen.getByTestId("file-input"), pdf());

    expect(await screen.findByText("Reading…")).toBeInTheDocument();
  });
});
