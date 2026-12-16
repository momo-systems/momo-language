# Momo Language

Momoscript expression language and the `.momo` authoring language, grammar, diagnostics and Monaco support.

- **Status:** Phase 1 migrated — Rust crates moved in from the read-only archive and tested; Monaco/editor integration still planned (no `editor/` code moved yet)
- **Owner:** Momo Systems
- **Contract:** `momo.package.json`
- **License:** MIT — see LICENSE and NOTICE.md

## Crates

Rust workspace at `rust/`:

| Crate | Path | Purpose |
|---|---|---|
| `momo-script` | `rust/momo-script/` | First-class Momoscript expression language: evaluator (`eval.rs`), lalrpop grammar (`grammer.lalrpop`) and parser integration; `parser` feature enables grammar generation. |
| `momo-lang` | `rust/momo-lang/` | Indentation-based `.momo` screenplay and chat-sim language parser, Blueprint mapper, and Scene/YAML compiler. |

`momo-script` builds on `momo-primitive` and `momo-lang` on `momo-scene`, both
path-dependencies into `../momo-foundation/rust/`.

## Testing

```sh
cd rust
cargo test --workspace --all-features
```

`cargo test --workspace --all-features --locked` must also pass once
`rust/Cargo.lock` is committed.

## Editor integration

Monaco language support (`editor/index.ts`, `registerMomoLanguage`) is declared
in `momo.package.json` but not migrated yet — Phase 1 moves the Rust crates
first.
