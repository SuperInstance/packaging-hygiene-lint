# packaging-hygiene-lint

A zero-dependency, std-only static lint for crates.io-bound Rust crates. It
reads a local crate directory and reports a deterministic JSON verdict per
check — `{ id, name, severity, status, detail }` — against a fixed packaging
hygiene checklist.

```text
[dependencies]        # nothing. std only. #![forbid(unsafe_code)].
```

## Purpose

Deterministic, zero-dependency packaging-hygiene checks for crates being prepared for
crates.io: README freshness, metadata fields (`documentation`, `repository`, `homepage`),
repository ownership, accidentally shipped `target/` trees, unbacked examples, and dangling
workspace members. Each check emits a stable JSON verdict, so the same input always produces
the same report — suitable for CI gates and regression tests of release process itself.

## What it checks

| id | question | severity |
|---|---|---|
| `readme-stale-claim` | does the README still say the crate is "not on crates.io"? | warn |
| `documentation-field` | is `[package].documentation` set? | error |
| `homepage-field` | is `[package].homepage` set? | warn |
| `repository-field` | is `[package].repository` present and a well-formed URL? | error |
| `repository-owner` | does the repository owner match the owner the README self-identifies with? | warn |
| `shipped-target` | is a `target/` build tree shipped in the crate? | error |
| `exclude-target` | if `target/` is present, does `exclude`/`include` cover it? | warn |
| `readme-image-refs` | do README image references resolve to files in the package? | error |
| `examples-backing` | is a README Rust usage example backed by `examples/` or `[[example]]`? | warn |
| `dangling-workspace` | is there an empty `[workspace]` section in a manifest? | warn |
| `cargo-package-list` | what does `cargo package --list` say? (opt-in) | info |

Checks that only matter for *published* crates (`documentation`, `homepage`,
`repository`, `repository-owner`, `shipped-target`, `exclude-target`,
`readme-stale-claim`, `examples-backing`) are reported as `info` — not
`fail`/`warn` — when the directory does not look like an unpacked published
artifact (no `Cargo.toml.orig`, no `.cargo_vcs_info.json`, no sibling
`<name>-<version>.crate`). This keeps a clean local source tree such as
`gridclaw-wire` at zero `fail`/`warn`.

## Non-goals and limits

- **Not a proof of quality.** These are static, textual checks. They say
  nothing about correctness, soundness, security, or whether the crate works.
- **Static only.** No network calls. "Repository reachable" is deliberately
  *not* checked (a URL is checked for well-formedness, not liveness).
- **Cannot know publish status.** `readme-stale-claim` flags the *textual
  presence* of a "not yet published" sentence; it cannot verify against the
  registry whether the sentence is actually stale.
- **TOML subset.** The manifest parser reads only the fields above; it is not
  a general TOML implementation.
- **Heuristics.** `repository-owner` and `examples-backing` are best-effort
  heuristics over README text; they are labeled as such in their `detail` and
  are `warn`, never `error`.
- **`cargo package --list` is opt-in** (`--package`): it shells out to `cargo`
  against a private copy, so it is neither deterministic across toolchains nor
  part of the default read-only path.

## Usage

```text
cargo run -- --dir ../spasim            # static checks, JSON on stdout
cargo run -- --dir ../spasim --package  # also run cargo package --list
cargo run -- --dir ../spasim --pretty   # pretty-printed JSON
```

As a library:

```rust
use packaging_hygiene_lint::{lint_crate, RunOptions};

let report = lint_crate(std::path::Path::new("../spasim"), &RunOptions::default())?;
println!("{}", report.to_json(false));
# Ok::<(), String>(())
```

Exit codes: `0` on success (findings are in the JSON), `2` on a fatal error
(bad path, no manifest), `1` if an `--output` file cannot be written.

## Validation

`cargo test` (debug and release), `cargo fmt --check`, and
`cargo clippy --all-targets -- -D warnings` all pass; see `logs/`. `RESULTS.md`
records the per-crate findings.
