# CLAUDE.md

Guidance for Claude (and humans) working in this repo.
Product vision: `idea.md`. Code structure and rules in depth: `docs/architecture.md`.

## What this is

Private, in-browser PDF editor. Rust core → WebAssembly running in a Web Worker, Next.js static UI.
**No backend.** The user's PDF must never leave the browser.

## Layout

```
crates/pdf-core/        Pure Rust pipeline: document → content → extract → edit → write (+ fonts).
crates/pdf-wasm/        Thin wasm-bindgen boundary: PdfSession. Convert in/out, nothing else.
packages/pdf-wasm/      JS package: ./pkg (wasm-pack output, gitignored) + ./types (ts-rs, committed).
apps/web/app/           Next.js routes only (+ error.tsx / global-error.tsx boundaries).
apps/web/features/      document / viewer / editor — UI grouped by feature (see "Feature folders").
apps/web/lib/core/      The only client of the core worker (Comlink) + generated types re-export.
apps/web/lib/coords.ts  The only PDF ⇄ screen coordinate conversion.
apps/web/store/         Zustand slices (document, edits, ui) composed in index.ts.
apps/web/workers/       coreApi.ts (worker API as a factory, unit-tested) + core.worker.ts (wires it to wasm).
e2e/                    Playwright tests against the production static build.
fixtures/pdfs/          Shared PDF corpus for Rust tests, snapshots and e2e. Only non-private files!
scripts/                Generators: font tables (`gen_font_tables.py`), hand-built fixtures (`fixtures/*.py`).
```

## Commands (repo root)

```bash
pnpm install              # also downloads the wasm-pack binary
pnpm build:wasm           # crates/pdf-wasm -> packages/pdf-wasm/pkg (needed before web dev/build/typecheck)
pnpm dev                  # build wasm + next dev (http://localhost:3000)
pnpm build                # build wasm + static export to apps/web/out
pnpm test:rust            # cargo test — also regenerates packages/pdf-wasm/types/core.ts
pnpm test:web             # Vitest: logic (*.test.ts, Node) + components (*.test.tsx, jsdom + RTL)
pnpm test:e2e             # Playwright; run `pnpm build` first
pnpm lint                 # oxlint (also enforces architecture rules, see .oxlintrc.json)
pnpm check                # fmt + clippy + lint + wasm build + typecheck + unit tests — run before committing
cargo insta review        # review changed extraction snapshots (cargo install cargo-insta)
```

After changing Rust code used by the UI, re-run `pnpm build:wasm` (dev server does not watch Rust).
After changing `model.rs`/`error.rs`, run `cargo test` and commit the regenerated `core.ts`.

## Architecture rules

- **Source of truth = original PDF bytes + `Edit[]`.** Never rebuild a PDF from the UI model.
- Business logic goes in `pdf-core`, never in `pdf-wasm`, the worker, or React components.
- UI → `lib/core` → worker → wasm. Nothing else creates workers or imports `@pdf-editor/wasm` at runtime.
- Never hand-write types that cross the boundary; they're generated (`@pdf-editor/wasm/types`).
- Store: no binary data; positions in PDF space (points, origin bottom-left); pages 0-based.
  Convert to pixels only when rendering, through `lib/coords.ts`.
- `app/` contains no logic.
- **Side effects live in hooks** (`features/*/hooks`), components only render and call them.
- **Derived state is computed, never stored** (e.g. `useEditedElements()` = elements + edits).
- **Never fail silently:** a user action that can fail → `logCoreError(err, ctx)` (returns the code)
  + `showError(action, code)` in the store → shown by `Notice`. Clear it on the next success.
- **Document lifecycle:** opening is race-safe (the file chosen last wins); closing frees memory in
  the core worker (`core().close()`) and pdf.js (`closePdfJs()`) — use `useCloseDocument()`.
  State tied to one document (selection, notices, edits) is reset on open/close.
- Import the store only via `@/store` (it re-exports public types/constants).
- Next.js here is v16 — its APIs differ from older versions (e.g. `error.tsx` gets
  `{ error: unknown, retry }`). Read `apps/web/node_modules/next/dist/docs/` before using a Next API.

## Feature folders

```
features/<name>/
  components/   React components
  hooks/        React hooks (use…)
  lib/          non-React logic and integrations (e.g. pdf.js)
  utils/        small pure helpers
  types.ts      feature types, if there are several
  index.ts      PUBLIC API of the feature
```
- Create only the subfolders a feature needs — no empty folders. Names are fixed.
- `index.ts` exports only what other features use, by name (`export { X } from "./components/X"`).
  Never `export *`, never logic in `index.ts`. Export something only when another feature needs it.
- Other code imports a feature only via `@/features/<name>`; inside a feature use relative paths.
- Dependencies go one way: `editor → document → viewer`, `editor → viewer`. No cycles.
- These rules are enforced by oxlint (`.oxlintrc.json`): no deep imports into features or the store,
  dependency direction, no import cycles, `@pdf-editor/wasm` only in the core worker, `pdfjs-dist`
  only in `features/viewer/lib/pdfjs.ts` (type imports are allowed everywhere). New feature → add its
  direction rule to `.oxlintrc.json`.
- Tests live next to the file they test (`foo.ts` + `foo.test.ts`).
- Rust input handling is lenient: unknown/malformed operators → `Op::Other`, never fail a page.

## Errors and logging

- Rust errors: add a variant to `PdfError` with a stable `code()` (SCREAMING_SNAKE_CASE). Never
  change an existing code; the logger and UI rely on them.
- The core throws `{ code, message }`; use `isCoreError` / `errorCode` from `lib/core`.
- Frontend: use `logger` from `apps/web/lib/logger.ts`, never raw `console.*` for errors.
- **Never log document content**: no file names, extracted text, or bytes — also not inside error
  messages coming from Rust.

## Privacy / security

- Production builds set a CSP with `connect-src 'self'`. Don't loosen it, don't add analytics,
  CDNs, or third-party scripts/fonts. Self-host everything.
- The e2e test "never sends requests to another origin" must always pass.
- Don't commit real/private PDFs. Use `/local-pdfs/` (gitignored) for manual testing.

## Testing

- New PDF quirk or bug → add a minimal fixture to `fixtures/pdfs/`; `extraction_snapshots`
  snapshots it automatically. Add a focused test if needed.
- Hand-built fixtures are generated by a script in `scripts/fixtures/` (xref offsets by hand are
  error-prone); expected numbers in tests are worked out by hand and commented.
- `crates/pdf-core/assets/fonts/Palim*.ttf` are generated (`python3 scripts/gen_fallback_font.py`);
  keep `OFL.txt` next to them — the font license requires it.
- Try a text edit by hand: `cargo run -p pdf-core --example edit_text -- in.pdf p0-txt0 "New" out.pdf`.
- `crates/pdf-core/src/fonts/tables.rs` is generated (`python3 scripts/gen_font_tables.py`) — never
  edit it by hand.
- Debug text positions of any PDF: `cargo run -p pdf-core --example text_runs -- file.pdf`
  (prints document content — only on your own files).
- Pure TS logic (coords, store, gestures…) → Vitest `*.test.ts` next to the file (runs in Node).
- **Every React component gets a `*.test.tsx` next to it** (React Testing Library, jsdom):
  - query like a user: `getByRole` / `getByText` / `getByLabelText`; `getByTestId` only for things
    without a role (page view, canvas, element boxes), using the same `data-testid` as e2e;
  - interact with `userEvent` (clicks, typing, uploads); `fireEvent.pointer*` for drag gestures;
  - mock the boundaries, not our own components: `@/lib/core` (Rust worker), `@/features/viewer`'s
    `openPdfJs` / `viewer/lib/pdfjs` (pdf.js), `@/lib/logger`, `document/lib/download`;
  - shared data and `openDocument()` are in `apps/web/test/fixtures.ts`; `test/setup-dom.ts`
    resets the Zustand store after every test.
- Hooks with logic of their own get a `*.test.tsx` too (`renderHook`), e.g. `useLivePreview`, `useShortcuts`.
- A `*.test.ts` that needs the DOM starts with `// @vitest-environment jsdom`.
- Module-level state (worker, pdf.js document) → `vi.resetModules()` + dynamic `import()` per test.
- UI flows → Playwright with `data-testid` selectors.
- CI runs fmt, clippy, Rust tests (+ generated-types drift check), wasm build, typecheck,
  unit tests, Next build and e2e (Chromium + Firefox).

## Conventions

- Rust: edition 2024, `unsafe` forbidden, clippy clean with `-D warnings`.
- `lopdf` is used with `default-features = false` (no rayon/threads in wasm); in `pdf-wasm` the
  `wasm_js` feature is enabled for wasm32 so `getrandom` works in the browser.
- TypeScript strict mode with `noUncheckedIndexedAccess`.
- Styling: Tailwind CSS v4 (CSS-first config in `apps/web/app/globals.css`, tokens in `@theme`).
  Use theme tokens (`bg-accent`, `text-muted`…) instead of raw colors. Reuse `components/ui`.
  No CSS-in-JS.
- Code, comments, commits and docs in English.
- Line endings are LF (`.gitattributes`); the main dev machine is Windows (Git Bash/zsh).
