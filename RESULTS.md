# RESULTS — packaging-hygiene-lint

Generated 2026-12-29. Each crate was checked with the default static checks
(read-only; the `cargo package --list` subprocess check was not part of these
runs). Summaries below are the JSON `summary` counts; every `fail`/`warn` line
is the check id and the finding.

## Confirmed vs. corrected outside-docs findings

Two outside-docs claims were found **stale** against the actual staged 0.x
artifacts and were deliberately *not* encoded as expected defects:

1. **eisenstein images** — the outside-docs note said `0.4.1` ships "empty
   assets/images/ dir". It does not: `assets/images/gallery-eisenstein.jpg`
   (270 KB) and `assets/images/hex-room-map.png` (1.1 MB) are both present in
   the `.crate` tarball and resolve. `readme-image-refs` correctly reports
   `ok` for eisenstein.
2. **spasim "README museum text"** — the outside-docs note (finding #2) said
   the spasim README is "entirely a history of the 1974 SPASIM PLATO game".
   The shipped `0.5.0` README is a Rust-facing doc (`cargo run --release --
   layout`, `use spasim::commands::Action`, the `Environment` API, determinism
   by seed). The historical framing is still there, but the README does
   document the API, so no "museum text" defect was encoded.

## spasim 0.5.0 — `summary {checks: 11, fail: 1, warn: 3, ok: 6, skipped: 1}`

- `documentation-field` **fail** — no `[package].documentation` (outside-docs
  finding #4).
- `repository-owner` **warn** — `repository = https://github.com/jabowery/spasim`
  points at the upstream author, while the README self-identifies with
  `SuperInstance` (`SuperInstance/pincher is MIT (Casey Digennaro)`). Heuristic.
- `homepage-field` **warn** — no `[package].homepage` (additional; not in the
  outside-docs list, but true).
- `examples-backing` **warn** — README shows a Rust usage example but ships no
  `examples/` and no `[[example]]` (additional).
- Third-party dossier: `research/notes-superinstance-pincher.md` is shipped in
  the tarball (outside-docs finding #7). This lint has no dedicated check for
  it (it is a content/policy judgment, not a mechanical packaging fact); noted
  here for completeness.

## deadband-link 0.1.0 — `summary {checks: 11, fail: 2, warn: 2, ok: 6, skipped: 1}`

- `shipped-target` **fail** — the published tree (and `.crate` tarball) ships a
  full `target/` build directory (~6 MB tarball; crate size on crates.io is
  6,017,419 bytes).
- `documentation-field` **fail** — no `[package].documentation`.
- `exclude-target` **warn** — `package.exclude` is only
  `["experiments/__pycache__/**"]`; it does not exclude `target/`.
- `examples-backing` **warn** — README `Usage` snippet
  (`use deadband_link::DeadbandLink`) is not backed by `examples/` or
  `[[example]]`.
- `homepage-field` **ok** — `homepage` *is* set, so no false positive there.
- Note: `cargo package --list` under modern cargo auto-excludes `target/`, so
  the subprocess check cannot reproduce the historical leak; the static
  `shipped-target` check on the published tree is the authoritative detector.

## eisenstein 0.4.1 — `summary {checks: 11, fail: 1, warn: 2, ok: 7, skipped: 1}`

- `documentation-field` **fail** — no `[package].documentation`.
- `homepage-field` **warn** — no `[package].homepage`.
- `dangling-workspace` **warn** — `Cargo.toml.orig` ends with an empty
  `[workspace]` section (no members, no resolver).
- `readme-image-refs` **ok** — both README images resolve (corrects the stale
  outside-docs claim).
- `examples-backing` **ok** — `examples/hex_mud.rs` + `[[example]] hex_mud`.
- `repository-owner` **ok** — repository owner matches README self-identification.

## gridclaw-wire (clean-crate sanity check) — `summary {checks: 11, fail: 0, warn: 0, info: 6, ok: 3, skipped: 2}`

Zero `fail` and zero `warn`. The `info` entries are honest "unpublished source
Tree; not required" notes (no `Cargo.toml.orig`, so the directory is not an
unpacked published artifact), and `repository-owner`/`cargo-package-list` are
`skipped` (no repository field; subprocess not requested).
