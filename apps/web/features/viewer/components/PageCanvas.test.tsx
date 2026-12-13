import { render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { logger } from "@/lib/logger";
import { usePdfJsDocument } from "../lib/pdfjs";
import { PageCanvas } from "./PageCanvas";

// pdf.js is replaced by a fake document; we test *how* PageCanvas drives it.
vi.mock("../lib/pdfjs", () => ({ usePdfJsDocument: vi.fn() }));
vi.mock("@/lib/logger", () => ({ logger: { error: vi.fn(), warn: vi.fn(), info: vi.fn() } }));

function fakeDocument(renderResult: Promise<void> = Promise.resolve()) {
  const task = { promise: renderResult, cancel: vi.fn() };
  const page = {
    getViewport: vi.fn(({ scale }: { scale: number }) => ({ width: 595 * scale, height: 842 * scale })),
    render: vi.fn(() => task),
  };
  const doc = { getPage: vi.fn(async () => page) };
  return { doc, page, task };
}

describe("PageCanvas", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    Object.defineProperty(window, "devicePixelRatio", { value: 2, configurable: true });
  });

  it("does nothing until pdf.js has a document", () => {
    vi.mocked(usePdfJsDocument).mockReturnValue(null);
    render(<PageCanvas pageIndex={0} scale={1} />);
    expect(screen.getByTestId("page-canvas")).toHaveAttribute("data-rendered", "false");
  });

  it("renders the right page (pdf.js counts from 1) sharp on HiDPI screens", async () => {
    const { doc, page } = fakeDocument();
    vi.mocked(usePdfJsDocument).mockReturnValue(doc as never);
    render(<PageCanvas pageIndex={2} scale={1.5} />);

    const canvas = screen.getByTestId("page-canvas") as HTMLCanvasElement;
    await waitFor(() => expect(canvas).toHaveAttribute("data-rendered", "true"));
    expect(doc.getPage).toHaveBeenCalledWith(3);
    expect(page.getViewport).toHaveBeenCalledWith({ scale: 1.5 });
    // 595 × 1.5 × devicePixelRatio 2
    expect(canvas.width).toBe(1785);
    expect(page.render).toHaveBeenCalledWith(expect.objectContaining({ canvas, transform: [2, 0, 0, 2, 0, 0] }));
  });

  it("cancels the running render when the zoom changes", async () => {
    const { doc, page, task } = fakeDocument(new Promise(() => {})); // never finishes
    vi.mocked(usePdfJsDocument).mockReturnValue(doc as never);
    const { rerender } = render(<PageCanvas pageIndex={0} scale={1} />);
    await waitFor(() => expect(page.render).toHaveBeenCalledOnce());

    rerender(<PageCanvas pageIndex={0} scale={2} />);
    expect(task.cancel).toHaveBeenCalled();
    await waitFor(() => expect(page.getViewport).toHaveBeenLastCalledWith({ scale: 2 }));
  });

  it("ignores pdf.js' cancellation error", async () => {
    const cancelled = Object.assign(new Error("cancelled"), { name: "RenderingCancelledException" });
    const { doc } = fakeDocument(Promise.reject(cancelled));
    vi.mocked(usePdfJsDocument).mockReturnValue(doc as never);
    render(<PageCanvas pageIndex={0} scale={1} />);
    await new Promise((r) => setTimeout(r, 10));
    expect(logger.error).not.toHaveBeenCalled();
  });

  it("logs real render errors", async () => {
    const broken = new Error("broken page");
    const { doc } = fakeDocument(Promise.reject(broken));
    vi.mocked(usePdfJsDocument).mockReturnValue(doc as never);
    render(<PageCanvas pageIndex={4} scale={1} />);
    await waitFor(() => expect(logger.error).toHaveBeenCalledWith("PAGE_RENDER_FAILED", { page: 4 }, broken));
  });
});
