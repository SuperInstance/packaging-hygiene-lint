//! `packaging-hygiene-lint` — a zero-dependency, std-only static lint for
//! crates.io-bound Rust crates.
//!
//! It checks a local crate directory against a fixed hygiene checklist:
//! README freshness, the `documentation`/`homepage`/`repository` metadata
//! fields, repository-owner consistency, accidentally shipped `target/`
//! trees, README image references that do not resolve, `examples/` backing,
//! and dangling `[workspace]` sections. It emits a deterministic JSON report
//! with one `{ id, name, severity, status, detail }` entry per check.
//!
//! This is a *static* checker. It does not prove anything about crate
//! quality, correctness, or whether the crate is actually published. It only
//! reads files in the target directory (and, optionally, shells out to
//! `cargo package --list` against a private copy).

#![forbid(unsafe_code)]

pub mod cargo_check;
pub mod checks;
pub mod manifest;
pub mod readme;
pub mod report;

use std::path::Path;

pub use checks::{run_checks, CrateContext, RunOptions};
pub use report::{CheckResult, Report, Severity, Status, Summary};

/// Whether the directory looks like a published/unpacked crates.io artifact or
/// a plain source tree. Several checks are only actionable for published
/// crates; for a source tree they are reported as informational.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PubContext {
    Published,
    Source,
}

impl PubContext {
    pub fn as_str(self) -> &'static str {
        match self {
            PubContext::Published => "published",
            PubContext::Source => "source",
        }
    }
}

/// Convenience entry point: lint the crate rooted at `dir`.
///
/// `dir` must contain a `Cargo.toml` (or `Cargo.toml.orig`). All static checks
/// are read-only; the `cargo package --list` subprocess check only runs when
/// [`RunOptions::package_check`] is enabled.
pub fn lint_crate(dir: &Path, options: &RunOptions) -> Result<Report, String> {
    run_checks(dir, options)
}
