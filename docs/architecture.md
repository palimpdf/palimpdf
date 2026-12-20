# Architecture

How the code is organized and why. Product vision and roadmap: [idea.md](../idea.md).

## Big picture

```
Browser (static site, no backend)
│
├── Main thread — Next.js + React + Zustand
│   ├── features/document   open (and later save) files
│   ├── features/viewer     page rendering (pdf.js)
│   ├── features/editor     layout, toolbar, overlay, tools
│   └── lib/core/client.ts  ── Comlink RPC ──┐
│                                            │
└── Web Worker — workers/core.worker.ts  ◄───┘
    └── WebAssembly: pdf-wasm → pdf-core (Rust)
```

**Source of truth = original PDF bytes + `Edit[]`.** The bytes live in the worker (inside a
`PdfSession` in wasm memory). The UI only holds metadata, extracted elements and the edit list.
Saving = `session.apply(edits)` → new bytes → download.

## Rust: `crates/pdf-core`

A pipeline of modules, each testable on its own:

```
parse ──► interpret ──► extract ──► edit ──► write
document    content      extract     edit     write
            (+ fonts)
```

| Module | Responsibility | Status |
|--------|---------------|--------|
| `document` | Open bytes, keep originals, page ids, page content, resources | ✅ |
| `content::ops` | Raw lopdf operations → typed `Op` (unknown → `Op::Other`, never fail) | `q Q cm Do`, `g rg k` fill color, text operators |
| `content::state` | `Matrix` (multiply, inverse), graphics + text state stack, text object (`Tm`/`Tlm`), text rendering matrix | ✅ CTM, text (task 03) |
| `content` | `interpret(ops, fonts) → Event`s with positions resolved (+ op index) | images; text with per-glyph baseline positions (task 04/05) |
| `fonts` | Code → text (`/ToUnicode`, WinAnsi/MacRoman/Standard + `/Differences`), widths (`/Widths`, `/W`, standard 14 metrics); never fails (fallback font). `EmbeddedFont`: Palim Sans/Serif, regular/bold (Liberation subsets: Latin, Greek, Cyrillic) for new text, `Face::like` picks the closest | simple + Type0 Identity-H/V ✅; embedding ✅ (task 06); CJK CMaps, vertical writing TODO |
| `extract` | Events → `PageElement`s: text lines (glyphs grouped by baseline, gaps → spaces, ligatures spelled out, styled spans) grouped into paragraphs (leading, indent, left/right/center/justify, hyphenated words joined) and images with bbox; `page_text_runs` for inspection | images ✅, paragraphs ✅ (task 07); columns/reading order, lists, Form XObjects TODO |
| `edit` | Apply `Edit`s on top of the original; every edited page is rewritten once | `TransformImage` ✅; `EditText` ✅: old glyphs → pen moves; new text measured with the real fonts, wrapped at the paragraph's width and laid out with its indent, leading and alignment (justify = wider spaces via `TJ`); each character in its span's original font if the page has it, else the closest embedded face. Text below a grown paragraph does not move (TODO) |
| `write` | Serialize (later: incremental save) | full rewrite |
| `model` / `error` | Types shared with JS; `PdfError` with stable codes | ✅ |

Rules:
- No browser code in `pdf-core`. Anything wasm-specific goes in `pdf-wasm`.
- Be lenient with input: malformed operators degrade (`Op::Other`, ignored unbalanced `Q`)
  instead of failing the whole page. Real-world PDFs are messy.
- Pages are **0-based** indices. Coordinates are **PDF user space** (points, origin bottom-left).
- Errors carry stable codes and never contain document content.

### `crates/pdf-wasm`

Thin boundary. Exposes `PdfSession` (`open`, `info`, `pageElements`, `apply`, `free`) and
`version()`. Converts with `serde-wasm-bindgen`; errors are thrown as `{ code, message }`.

### Generated TypeScript types

`model.rs` / `error.rs` derive `ts_rs::TS` in test builds. `cargo test` writes
`packages/pdf-wasm/types/core.ts`, which is **committed**. CI fails if it's out of date.
The frontend imports these types via `@pdf-editor/wasm/types` (re-exported from `lib/core`).

## Web: `apps/web`

```
app/                    routing only (layout, page, error boundary)
features/
  document/             components/ (OpenDocument, DocumentSummary, SaveButton),
                        hooks/ (useOpenDocument, useSaveDocument, useCloseDocument), lib/ (download)
  viewer/               components/ (PageView, PageCanvas), lib/ (pdfjs.ts)
  editor/               components/ (EditorShell, Toolbar, Notice, ElementOverlay, ElementBox, ElementList),
                        hooks/ (useLivePreview, useEditedElements, useShortcuts), lib/ (applyEdits, gestures)
lib/
  core/                 client.ts (worker + Comlink), errors.ts, types re-export
  coords.ts             PDF ⇄ screen conversion — the only place with this math
  logger.ts             pluggable logger (no document content!)
store/                  Zustand: document / edits / ui slices composed in index.ts
components/ui/          generic Tailwind components (Button, …)
components/             app-wide pieces (GlobalErrorHandlers)
workers/                coreApi.ts = worker API as a factory over the wasm module (tested with a fake);
                        core.worker.ts only wires it to the real module
```

Rules:
- `app/` composes features; no logic.
- Inside a feature: `components/`, `hooks/`, `lib/`, `utils/`, `types.ts` — only the ones needed.
- `index.ts` is the feature's public API: only what other features use, exported by name.
- A feature may import from `lib/`, `store/`, `components/` and other features' `index.ts` —
  never from another feature's internal files. Direction: `editor → document → viewer`.
- Only `lib/core` talks to the worker. Only the worker talks to wasm.
- The store contains no binary data. PDF positions are stored in PDF space; convert to
  pixels only when rendering, via `lib/coords.ts`.
- Edits are commands: undo/redo moves them between two stacks.
- Styling: Tailwind v4 with tokens from `@theme` in `app/globals.css`.
- Side effects in hooks; derived state computed in hooks/selectors, never stored.
- Errors the user must know about: `logCoreError` + `showError(action, code)` → `Notice` under the
  toolbar. Logged errors contain codes and counts only.
- Lifecycle: open is race-safe (last chosen file wins), close frees both workers, per-document UI
  state (selection, notice, edits) resets on open/close.
- Error boundaries: `app/error.tsx` (route) and `app/global-error.tsx` (root layout, inline styles).

### Editing flow

```
pointer drag (ElementBox, screen px) ──screenToPdf──► addEdit(TransformImage)   [store]
        ▲                                                   │
        │ useEditedElements (elements + edits)              ▼
   overlay boxes                                  useLivePreview: core().apply(edits)
                                                            │  (Rust → new PDF bytes)
   PageCanvas ◄── usePdfJsDocument ◄── openPdfJs(bytes) ◄───┘
   Save PDF: core().apply(edits) → downloadPdf()
```

Paragraphs are edited in place (`TextEditor`, contenteditable, one `<span>` per styled
span so typed text keeps its style; wraps at the paragraph's width with its alignment,
indent and leading — `textLayout`). No flicker, thanks to `editing.phase` in the store:

```
click line ─► startEditing: "opening"  only the caret; the page still shows the real line
first change ─► markDirty: preview = edits + line removed
             preview drawn (whenDrawn) ─► "open"  editor text visible, page without the line
Enter/blur ─► addEdit(EditText) + stopEditing: "closing"  editor read-only, preview = edits
             preview drawn ─► finishEditing: editor gone, page shows the new text
```
PageCanvas draws off-screen and copies in one step, so a new preview never flashes empty.
The editor's text sits on the original baselines and is scaled to the original width
(`textLayout`), so the swap from the page's glyphs to the browser's look-alike font barely moves.

## Linting

`oxlint` (`.oxlintrc.json`, `pnpm lint`) runs in CI and enforces the architecture:

| Rule | Enforces |
|------|----------|
| `no-restricted-imports` pattern `@/features/*/**` | features are imported only via `index.ts` |
| per-folder overrides | direction `editor → document → viewer` |
| `no-restricted-imports` path `@pdf-editor/wasm` | only `workers/core.worker.ts` talks to wasm |
| `no-restricted-imports` path `pdfjs-dist` | pdf.js only in `features/viewer/lib/pdfjs.ts` |
| `import/no-cycle` | no circular imports |

Type-only imports (`import type`) are always allowed.

## Testing

| Level | Tool | Where |
|-------|------|-------|
| Rust unit | `cargo test` | `#[cfg(test)]` modules next to the code |
| Rust fixtures + snapshots | `cargo test` + `insta` | `crates/pdf-core/tests/`, corpus in `fixtures/pdfs/` |
| Web logic | Vitest (Node) | `*.test.ts` next to the code (coords, store, gestures, utils) |
| Web components | Vitest + React Testing Library (jsdom) | `*.test.tsx` next to every component; core, pdf.js and logger mocked |
| End-to-end | Playwright | `e2e/tests/` against the production static build |

A new PDF quirk = new fixture in `fixtures/pdfs/` → its snapshot is created automatically
(review with `cargo insta review`).

## Privacy guarantees

- Static export, no server code.
- CSP in production: `connect-src 'self'`, workers only from self/blob.
- E2E test fails on any cross-origin request.
- Logger rules: codes and technical metadata only.
