// Runs the Rust/wasm core off the main thread, so big PDFs never freeze the UI.
// The UI talks to it only through `lib/core/client.ts` (Comlink RPC).
// The API itself lives in coreApi.ts (unit-tested); this file only wires it up.
import * as Comlink from "comlink";
import * as wasm from "@pdf-editor/wasm";
import { createCoreApi } from "./coreApi";

Comlink.expose(createCoreApi(wasm));
