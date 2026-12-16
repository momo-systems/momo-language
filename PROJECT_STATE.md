# PROJECT_STATE — momo-language

**Version:** 0.1.0 (Phase 1 migrated)
**Scope:** Language layer of the `momo-systems` workspace: the Momoscript
expression language and the `.momo` authoring language. Two crates in the
`rust/` workspace, path-depending on `momo-foundation`. Monaco/editor
integration is declared but not migrated.
**Authoritative docs:** `README.md`, `momo.package.json`, `rust/Cargo.toml`,
`../momo-engine/docs/contracts/` (package schema, layer contract).

## What this is

`momo-script` is the first-class Momoscript expression language: an evaluator,
an lalrpop grammar (`grammer.lalrpop`) and parser integration, with the
`parser` feature gating grammar generation. `momo-lang` is the indentation-based
`.momo` screenplay and chat-sim language: parser, Blueprint mapper and
Scene/YAML compiler. Both were migrated unchanged from the read-only archive
(`D:\01_Projects\momo-engine\utils\`).

## Verified

| Check | Evidence |
|---|---|
| `cargo test --workspace --all-features` | exit **0** — 11 passed, 0 failed: `momo-lang` 2, `momo-script` 9; doc-tests 0 |
| `cargo test --workspace --all-features --locked` | exit **0** — same counts; `rust/Cargo.lock` generated (133 packages locked) and committed |
| `cargo test -p momo-script --features parser --locked` | exit **0** — 9 passed, 0 failed (plus 0 doc-tests) |
| `cargo test -p momo-lang --locked` | exit **0** — 2 passed, 0 failed (plus 0 doc-tests) |
| Build environment | `VsDevCmd.bat -arch=amd64` + `CARGO_TARGET_DIR=D:\cargo-target\momo-studios`, from `rust/`; expected `serde_yaml 0.9.34+deprecated` notices plus one `unused dependency: regex` lint on `momo-script` (kept as-is per migration rules) |
| Source fidelity | 8 copied files MD5-identical to the archive except the one prescribed change: `momo-script` description → `"Momoscript expression language for Momo."`; `momo-lang` manifest unchanged; no Rust source logic changed |
| Manifest/README | `momo.package.json` `build.test` = `cargo test --workspace --all-features`, `build.lint` null, all other fields (incl. `ui`) unchanged; `README.md` status Phase 1 with crate table and test instructions |
| Archive | `D:\01_Projects\momo-engine` `git status` clean — read-only, untouched |

## Open

- UI/Monaco not moved: `editor/index.ts` / `registerMomoLanguage` is declared in
  `momo.package.json` but no `editor/` code exists yet.
- Phase 1 continues: next repo is `momo-plugin-sdk`, then `momo-core`.

## Next action

Phase 1 step 3: migrate `momo-plugin-sdk` from the archive, then re-run
`cargo test --workspace --all-features --locked` and `momo doctor` in
`momo-engine`.
