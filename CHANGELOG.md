# Changelog

All notable changes to this project are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and this project adheres to [Semantic Versioning](https://semver.org/).

## [0.1.2] - 2026-12-30

### Changed
- README: replaced internal-process sections (demand statements, naming notes) with user-facing scope and landscape text. No code changes.

## [0.1.0] - 2026-12-29

Initial release. A zero-dependency, std-only static packaging-hygiene lint for
crates.io-bound Rust crates. `#![forbid(unsafe_code)]`, declared
`rust-version = "1.70"` [measured]: `cargo +1.70.0 test` passes in debug and
release (14 unit + 9 integration).

### Added

- **Library + CLI** (`packaging-hygiene-lint --dir <path> [--package]
  [--pretty] [--output <file>]`). Emits a deterministic JSON report with one
  `{ id, name, severity, status, detail }` entry per check and a summary
  count. Exit codes: `0` success (findings live in the JSON), `2` fatal
  (bad path / no manifest / bad args), `1` an `--output` file could not be
  written [proved] (library/CLI integration tests).
- **Eleven checks** [proved] against synthetic fixtures and the staged real
  crates:
  - `readme-stale-claim` (warn) — README text still says "not on crates.io"
  - `documentation-field` (error) — `[package].documentation` missing
  - `homepage-field` (warn) — `[package].homepage` missing
  - `repository-field` (error) — `repository` missing or malformed URL
  - `repository-owner` (warn, heuristic) — repository owner vs. the owner
    the README self-identifies with
  - `shipped-target` (error) — a `target/` build tree is shipped
  - `exclude-target` (warn) — `exclude`/`include` does not cover `target/`
  - `readme-image-refs` (error) — README image references do not resolve to
    files in the package
  - `examples-backing` (warn, heuristic) — README Rust usage example is not
    backed by `examples/` or `[[example]]`
  - `dangling-workspace` (warn) — empty `[workspace]` section in a manifest
  - `cargo-package-list` (info, opt-in via `--package`) — runs
    `cargo package --list` against a private copy
- **Publication-context awareness** [design]: checks that only matter for a
  published crate (`documentation`, `homepage`, `repository`,
  `repository-owner`, `shipped-target`, `exclude-target`,
  `readme-stale-claim`, `examples-backing`) are downgraded to `info` for a
  plain source tree (no `Cargo.toml.orig`, no `.cargo_vcs_info.json`, no
  sibling `<name>-<version>.crate`), so a clean local source tree reports zero
  `fail`/`warn`.
- **Test suite**: 23 tests (14 unit + 9 integration) [measured] on this
  toolchain, green in debug and release. Integration tests reproduce the
  documented defects on staged crates and run a clean-crate control; when
  those external fixtures are absent (e.g. in an extracted `.crate`), the
  fixture-dependent tests skip cleanly [proved].
- **Licensing**: `MIT OR Apache-2.0` with `LICENSE-MIT` and
  `LICENSE-APACHE` (official Apache-2.0 text, 11,358 B) [measured].

### Reproduced findings [measured] (from `RESULTS.md`, 2026-12-29 static runs)

- **spasim 0.5.0** — `{checks: 11, fail: 1, warn: 3, ok: 6, skipped: 1}`:
  missing `documentation`; repository owner points at the upstream author
  while the README self-identifies with `SuperInstance`; missing `homepage`;
  README Rust usage example without `examples/`.
- **deadband-link 0.1.0** — `{checks: 11, fail: 2, warn: 2, ok: 6, skipped: 1}`:
  published tree/tarball ships a `target/` tree (~6 MB tarball); missing
  `documentation`; `exclude` does not cover `target/`; unbacked README usage
  example.
- **eisenstein 0.4.1** — `{checks: 11, fail: 1, warn: 2, ok: 7, skipped: 1}`:
  missing `documentation` and `homepage`; empty `[workspace]` in
  `Cargo.toml.orig`. Two inherited claims were checked and **not** encoded
  because they were stale: eisenstein's README images do resolve (270 KB JPEG
  + 1.1 MB PNG shipped), and the spasim README documents its API rather than
  being "museum text" [measured against the staged tarballs].
- **gridclaw-wire (clean control)** — `{checks: 11, fail: 0, warn: 0, info: 6,
  ok: 3, skipped: 2}`; zero `fail` and zero `warn`.

### Known limits

- **Static heuristic checks, not a full packaging validator** [design]. The
  lint does not build, test, or inspect tarball contents; it does not verify
  license files, dependency resolution, or semantic versioning. It is not a
  proof of quality, correctness, soundness, or security.
- **No network** [proved]: "repository reachable" is not checked; a URL is
  validated only for well-formedness, not liveness. `readme-stale-claim`
  flags the textual presence of a "not yet published" sentence and cannot
  know actual registry status.
- **TOML subset** [proved]: the manifest parser reads only the fields the
  checks need; it is not a general TOML implementation.
- **Heuristics** [design]: `repository-owner` and `examples-backing` are
  best-effort text heuristics and are always `warn`, never `error`.
- **`cargo package --list` is opt-in** [design]: it shells out to `cargo`
  against a private copy, so it is neither toolchain-independent nor part of
  the default read-only path. Modern cargo auto-excludes `target/`, so that
  subprocess check cannot reproduce a historical `target/` leak; the static
  `shipped-target` check on the published tree is the detector [measured].
- **No dedicated content/policy check** for third-party dossier files
  (e.g. the noted `research/notes-superinstance-pincher.md` in spasim 0.5.0)
  — that is a judgment call, not a mechanical packaging fact [design].
- **Staged-fixture tests** rely on sibling directories outside the crate; they
  skip when packaged. `rust-version = "1.70"` is verified [measured] with
  `cargo +1.70.0 test` (debug and release), as the oldest toolchain that
  was available here; older toolchains were not tested.

[0.1.0]: https://crates.io/crates/packaging-hygiene-lint/0.1.0
