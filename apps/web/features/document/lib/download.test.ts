// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { downloadPdf } from "./download";

describe("downloadPdf", () => {
  let clicked: HTMLAnchorElement[];
  beforeEach(() => {
    vi.useFakeTimers();
    clicked = [];
    URL.createObjectURL = vi.fn(() => "blob:http://localhost/123");
    URL.revokeObjectURL = vi.fn();
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (this: HTMLAnchorElement) {
      clicked.push(this);
    });
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it("downloads the bytes as a PDF under the given name", () => {
    downloadPdf(new Uint8Array([37, 80, 68, 70]), "edited.pdf");

    const blob = vi.mocked(URL.createObjectURL).mock.calls[0]![0] as Blob;
    expect(blob.type).toBe("application/pdf");
    expect(blob.size).toBe(4);
    expect(clicked).toHaveLength(1);
    expect(clicked[0]?.href).toBe("blob:http://localhost/123");
    expect(clicked[0]?.download).toBe("edited.pdf");
  });

  it("frees the memory after the download started", () => {
    downloadPdf(new Uint8Array([1]), "a.pdf");
    expect(URL.revokeObjectURL).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1000);
    expect(URL.revokeObjectURL).toHaveBeenCalledWith("blob:http://localhost/123");
  });
});
