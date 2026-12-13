// The only entry point from the UI to the Rust core. Components and hooks use
// `core()`; nobody else creates workers or touches wasm.
import * as Comlink from "comlink";
import type { CoreApi } from "@/workers/coreApi";
import { logger } from "@/lib/logger";

let remote: Comlink.Remote<CoreApi> | null = null;

/** Lazily start the core worker (browser only). */
export function core(): Comlink.Remote<CoreApi> {
  if (!remote) {
    const worker = new Worker(new URL("../../workers/core.worker.ts", import.meta.url), {
      type: "module",
      name: "pdf-core",
    });
    worker.addEventListener("error", (e) => logger.error("WORKER_CRASHED", {}, e.message));
    remote = Comlink.wrap<CoreApi>(worker);
  }
  return remote;
}

/** Send bytes to the worker without copying (the caller's buffer becomes unusable). */
export function transferBytes(bytes: Uint8Array): Uint8Array {
  return Comlink.transfer(bytes, [bytes.buffer as ArrayBuffer]);
}
