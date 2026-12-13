import { beforeEach, describe, expect, it, vi } from "vitest";
import { createCoreApi, type WasmModule } from "./coreApi";

vi.mock("comlink", () => ({ transfer: vi.fn((value: unknown) => value) }));

// A fake of the generated wasm module: each opened session is recorded.
function fakeWasm() {
  const sessions: { bytes: Uint8Array; free: ReturnType<typeof vi.fn> }[] = [];
  class PdfSession {
    free = vi.fn();
    constructor(readonly bytes: Uint8Array) {
      sessions.push(this);
    }
    static open(bytes: Uint8Array) {
      if (bytes[0] !== 37) throw { code: "PARSE_FAILED", message: "not a pdf" };
      return new PdfSession(bytes);
    }
    info() {
      return { version: "1.7", pageCount: 1, producer: null, sizeBytes: this.bytes.length };
    }
    pages() {
      return [{ index: 0 }];
    }
    pageElements(page: number) {
      return [{ id: `p${page}-img0` }];
    }
    apply() {
      return new Uint8Array([37, 80, 68, 70]);
    }
  }
  const init = vi.fn(async () => ({}));
  const wasm = { default: init, PdfSession, version: () => "0.1.0" } as unknown as WasmModule;
  return { wasm, init, sessions };
}

const pdf = () => new Uint8Array([37, 80, 68, 70, 45]); // "%PDF-"

describe("core worker API", () => {
  let fake: ReturnType<typeof fakeWasm>;
  beforeEach(() => {
    fake = fakeWasm();
  });

  it("loads wasm once and opens a document", async () => {
    const api = createCoreApi(fake.wasm);
    expect(await api.open(pdf())).toMatchObject({ version: "1.7", sizeBytes: 5 });
    await api.open(pdf());
    expect(fake.init).toHaveBeenCalledOnce();
  });

  it("frees the previous document when opening another one", async () => {
    const api = createCoreApi(fake.wasm);
    await api.open(pdf());
    await api.open(pdf());
    expect(fake.sessions[0]?.free).toHaveBeenCalledOnce();
    expect(fake.sessions[1]?.free).not.toHaveBeenCalled();
  });

  it("answers questions about the open document", async () => {
    const api = createCoreApi(fake.wasm);
    await api.open(pdf());
    expect(await api.pages()).toEqual([{ index: 0 }]);
    expect(await api.pageElements(3)).toEqual([{ id: "p3-img0" }]);
    expect(await api.apply([])).toEqual(new Uint8Array([37, 80, 68, 70]));
    expect(await api.coreVersion()).toBe("0.1.0");
  });

  it("throws NO_DOCUMENT before open and after close", async () => {
    const api = createCoreApi(fake.wasm);
    await expect(api.pages()).rejects.toEqual({ code: "NO_DOCUMENT", message: "no document is open" });

    await api.open(pdf());
    await api.close();
    expect(fake.sessions[0]?.free).toHaveBeenCalledOnce();
    await expect(api.apply([])).rejects.toMatchObject({ code: "NO_DOCUMENT" });
  });

  it("passes core errors through unchanged", async () => {
    const api = createCoreApi(fake.wasm);
    await expect(api.open(new Uint8Array([0]))).rejects.toEqual({ code: "PARSE_FAILED", message: "not a pdf" });
  });
});
