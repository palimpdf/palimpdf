export { core, transferBytes } from "./client";
export { errorCode, isCoreError, logCoreError } from "./errors";
// Types are generated from Rust (crates/pdf-core/src/model.rs) by ts-rs — never edit by hand.
export type {
  DocumentInfo,
  Edit,
  EditSpan,
  ErrorPayload,
  PageElement,
  PageInfo,
  Rect,
  TextSpan,
} from "@pdf-editor/wasm/types";
