# palimpdf — Idea

## One-liner

A **private PDF editor that runs entirely in the browser**. The file is never uploaded:
parsing and editing happen locally in a Rust core compiled to WebAssembly, with a Next.js UI on top.

## Why

- Most online PDF editors upload your document to a server. Contracts, invoices and IDs shouldn't need that.
- Rust + WASM gives near-native speed in the browser and a core that can later be reused
  on a server or in a desktop app (Tauri) without rewriting.
- It's a long-term learning project for Rust, grown step by step.

## Core principles

1. **The document never leaves the device.** Static site, no backend. Enforced by a
   Content-Security-Policy (`connect-src 'self'`) and an e2e test that fails on any cross-origin request.
2. **Source of truth = original PDF bytes + a list of edits.** The UI never rebuilds a PDF from
   its own model. Saving means: `original bytes + edits → Rust → new PDF`.
3. **Thin layers.** `pdf-core` (pure Rust, no browser code) → `pdf-wasm` (JS boundary only) → web UI.
4. **Ship simple first.** Overlay editing before true in-place text editing.
5. **Errors are logged, content never is.** Stable error codes + technical metadata only.

## Architecture

(Details, module layout and rules: [docs/architecture.md](docs/architecture.md).)

```
Browser
├── Next.js (static export) + Zustand        UI state, list of edits, undo/redo
│   ├── pdf.js (planned)                     renders pages to <canvas>
│   └── overlay layer (planned)              clickable text/image elements on top
└── WebAssembly: pdf-wasm → pdf-core (Rust)  parse PDF, extract elements, apply edits
```

Flow:

1. User picks a file → read locally as `Uint8Array`.
2. Rust parses it → returns JSON: document info + page elements (text blocks, images, with bounding boxes).
3. pdf.js draws the page; the UI draws editable elements on top.
4. User edits → edits are stored as a list (`Edit[]`) in Zustand.
5. Save → Rust applies edits to the original bytes → new PDF downloaded as a Blob.

## Why text editing is hard (and images are easy)

A PDF has no paragraphs or words — only "draw these glyphs, with this font, at this position".
Fonts are usually embedded as subsets (missing characters you might type), text uses custom
encodings, there is no reflow, and every PDF generator structures content differently.

Images are self-contained objects placed with a transformation matrix (`cm`), so moving and
uniformly scaling them means changing a few numbers.

Hence the MVP uses **overlay editing**: cover the old text with a white box and draw new text with
our own full font.

## Roadmap

| Stage | Scope | Difficulty |
|------|-------|-----------|
| 0 | Repo skeleton, CI, e2e, PDF inspect via WASM, worker + session, generated types, image extraction | ✅ done |
| 1 | Render pages with pdf.js (in a Web Worker) | easy |
| 2 | Content-stream interpreter: extract text blocks + images with positions (graphics state, `q`/`Q`/`cm`, text matrices) | medium–hard |
| 3 | Overlay text editing + save as new PDF (embed a full font) | medium |
| 4 | Move / uniformly scale images (edit the `cm` matrix) | medium |
| 5 | Undo/redo polish, multi-page UX, PWA / offline | medium |
| 6 | In-place text editing when glyphs exist in the embedded font | hard |
| later | Annotations, forms, merge/split, Tauri desktop app | — |

## Error logging

- Rust: typed errors (`thiserror`) with stable codes (`PARSE_FAILED`, `ENCRYPTED_UNSUPPORTED`, …);
  `console_error_panic_hook` for readable panics.
- Frontend: one `logger` module with a pluggable sink; React error boundary + global handlers.
- Allowed in logs: error code, app/core version, browser, file size, page count, PDF `/Producer`.
  **Never**: file name, text, bytes.
- Later: a separate **log manager** project (own repo: dashboard + client packages). The editor will
  plug in its client via `setLogSink`, and its URL will be the only addition to `connect-src`.
  Optionally an explicit, opt-in "send this file for diagnostics" button.

## Testing strategy

- **Rust unit/integration tests** against a growing corpus in `fixtures/pdfs/`
  (Word, LaTeX, Chrome "Print to PDF", scans, invoices…). Every bug from a weird file → new fixture.
- **E2E with Playwright** against the production static build (real CSP, real wasm):
  open file, error codes, and the privacy test (no cross-origin requests).
- If a Tauri desktop app happens, add WebdriverIO + `tauri-driver` for desktop e2e.

## Tech choices

- Rust (edition 2024), `lopdf` for parsing/writing, `wasm-bindgen` + `wasm-pack`.
- Next.js (App Router, `output: "export"`), React, Zustand, TypeScript.
- pnpm workspaces + Cargo workspace in one monorepo.
- GitHub Actions CI, Dependabot. Public repository.

## Open questions

- Rendering: pdf.js (mature, JS) vs. hayro (pure Rust) vs. PDFium-WASM.
- ~~Which font to embed for new text~~ → Palim Sans/Serif (Liberation subsets, OFL), cut to the used glyphs per document with `subsetter`. CJK/Arabic/… would need a bigger font, loaded on demand.
- License for the public repo.
