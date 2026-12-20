# palimpdf

Edit PDFs privately — everything happens in your browser. Your file is never uploaded.

Rust core compiled to WebAssembly + Next.js UI. See [idea.md](idea.md) for the vision and roadmap,
and [docs/architecture.md](docs/architecture.md) for how the code is organized.

> Status: early skeleton. The app can open a PDF and show basic info.

## Requirements

- [Rust](https://rustup.rs) (stable; the toolchain file installs the `wasm32-unknown-unknown` target)
- Node.js 22+ and pnpm (`corepack enable`)

## Getting started

```bash
pnpm install
pnpm dev          # builds the wasm core and starts Next.js on http://localhost:3000
```

## Tests

```bash
pnpm test:rust
pnpm test:web
pnpm build && pnpm --filter @pdf-editor/e2e exec playwright install
pnpm test:e2e
```

## Project structure

| Path | What |
|------|------|
| `crates/pdf-core` | PDF logic in pure Rust |
| `crates/pdf-wasm` | WebAssembly bindings |
| `packages/pdf-wasm` | Generated wasm bindings + TypeScript types |
| `apps/web` | Next.js app |
| `e2e` | Playwright tests |
| `fixtures/pdfs` | Test PDFs |

## Third-party assets

- `crates/pdf-core/assets/fonts/Palim*.ttf` — fonts for new text: subsets of
  [Liberation Sans and Serif](https://github.com/liberationfonts/liberation-fonts) 2.1.5,
  renamed as the SIL Open Font License 1.1 requires. License: `crates/pdf-core/assets/fonts/OFL.txt`.
