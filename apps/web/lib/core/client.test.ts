import { beforeEach, describe, expect, it, vi } from "vitest";
import { logger } from "@/lib/logger";

vi.mock("comlink", () => ({
  wrap: vi.fn(() => ({ remote: true })),
  transfer: vi.fn((value: unknown) => value),
}));
vi.mock("@/lib/logger", () => ({ logger: { error: vi.fn(), warn: vi.fn(), info: vi.fn() } }));

class FakeWorker extends EventTarget {
  static created: { url: URL; options: WorkerOptions }[] = [];
  constructor(url: URL, options: WorkerOptions) {
    super();
    FakeWorker.created.push({ url, options });
  }
}

describe("core client", () => {
  beforeEach(() => {
    vi.resetModules(); // client.ts keeps the worker in a module variable
    FakeWorker.created = [];
    vi.stubGlobal("Worker", FakeWorker);
  });

  it("starts one module worker, lazily, and reuses it", async () => {
    const { core } = await import("./client");
    expect(FakeWorker.created).toHaveLength(0);

    const first = core();
    const second = core();
    expect(first).toBe(second);
    expect(FakeWorker.created).toHaveLength(1);
    expect(FakeWorker.created[0]?.options).toMatchObject({ type: "module", name: "pdf-core" });
    expect(FakeWorker.created[0]?.url.pathname).toMatch(/core\.worker\.ts$/);
  });

  it("logs when the worker crashes", async () => {
    const { core } = await import("./client");
    core();
    const worker = vi.mocked((await import("comlink")).wrap).mock.calls[0]![0] as unknown as EventTarget;
    worker.dispatchEvent(Object.assign(new Event("error"), { message: "wasm trap" }));
    expect(logger.error).toHaveBeenCalledWith("WORKER_CRASHED", {}, "wasm trap");
  });

  it("transfers bytes instead of copying them", async () => {
    const { transferBytes } = await import("./client");
    const comlink = await import("comlink");
    const bytes = new Uint8Array([1, 2, 3]);
    expect(transferBytes(bytes)).toBe(bytes);
    expect(comlink.transfer).toHaveBeenCalledWith(bytes, [bytes.buffer]);
  });
});
