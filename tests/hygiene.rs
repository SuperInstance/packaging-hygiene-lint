//! Integration tests: reproduction of the real documented defects on the
//! three staged crates, a clean-crate sanity check on gridclaw-wire, and
//! synthetic fixtures that prove the positive (defect) branches of each check.

use packaging_hygiene_lint::{lint_crate, Report, RunOptions, Status};
use std::path::{Path, PathBuf};

fn run(dir: &Path, package_check: bool) -> Report {
    lint_crate(dir, &RunOptions { package_check })
        .expect("lint should succeed on a valid crate dir")
}

fn status(report: &Report, id: &str) -> Status {
    report
        .checks
        .iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("no check with id {}", id))
        .status
}

fn staged(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../staging/packaging-hygiene-test-crates")
        .join(name)
}

fn gridclaw_wire() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../gridclaw-wire")
}

fn has_staged_crates() -> bool {
    staged("spasim").join("Cargo.toml").is_file()
}

// ---- staged-crate reproduction tests ----

#[test]
fn spasim_reproduces_documented_defects() {
    if !has_staged_crates() {
        eprintln!("staged crates not present; skipping");
        return;
    }
    let r = run(&staged("spasim"), false);
    assert_eq!(r.publication_context, "published");
    // missing documentation field (outside-docs finding #4)
    assert_eq!(status(&r, "documentation-field"), Status::Fail);
    // repository points at upstream jabowery, not the self-identified owner
    assert_eq!(status(&r, "repository-owner"), Status::Warn);
    assert_eq!(status(&r, "repository-field"), Status::Ok);
    assert_eq!(status(&r, "homepage-field"), Status::Warn);
    // corrected stale claims: README is not "museum text" and ships no stale
    // "not on crates.io" phrase; no target/ is shipped.
    assert_eq!(status(&r, "readme-stale-claim"), Status::Ok);
    assert_eq!(status(&r, "readme-image-refs"), Status::Ok);
    assert_eq!(status(&r, "shipped-target"), Status::Ok);
    assert_eq!(status(&r, "dangling-workspace"), Status::Ok);
}

#[test]
fn deadband_reproduces_documented_defects() {
    if !has_staged_crates() {
        eprintln!("staged crates not present; skipping");
        return;
    }
    let r = run(&staged("deadband-link"), false);
    assert_eq!(r.publication_context, "published");
    // missing documentation field
    assert_eq!(status(&r, "documentation-field"), Status::Fail);
    // shipped target/ tree (~6 MB in the published tarball)
    assert_eq!(status(&r, "shipped-target"), Status::Fail);
    assert_eq!(status(&r, "exclude-target"), Status::Warn);
    // README usage example not backed by examples/
    assert_eq!(status(&r, "examples-backing"), Status::Warn);
    // homepage IS set, so no false positive here
    assert_eq!(status(&r, "homepage-field"), Status::Ok);
    assert_eq!(status(&r, "repository-field"), Status::Ok);
    assert_eq!(status(&r, "repository-owner"), Status::Ok);
}

#[test]
fn eisenstein_reproduces_documented_defects() {
    if !has_staged_crates() {
        eprintln!("staged crates not present; skipping");
        return;
    }
    let r = run(&staged("eisenstein"), false);
    assert_eq!(r.publication_context, "published");
    // missing documentation and homepage
    assert_eq!(status(&r, "documentation-field"), Status::Fail);
    assert_eq!(status(&r, "homepage-field"), Status::Warn);
    // dangling empty [workspace] in Cargo.toml.orig
    assert_eq!(status(&r, "dangling-workspace"), Status::Warn);
    // corrected stale claim: 0.4.1 actually ships the README images, so the
    // image-reference check must NOT flag them.
    assert_eq!(status(&r, "readme-image-refs"), Status::Ok);
    // examples/ IS backed, repository owner matches.
    assert_eq!(status(&r, "examples-backing"), Status::Ok);
    assert_eq!(status(&r, "repository-owner"), Status::Ok);
}

#[test]
fn gridclaw_wire_has_no_fail_or_warn() {
    if !gridclaw_wire().join("Cargo.toml").is_file() {
        eprintln!("gridclaw-wire not present; skipping");
        return;
    }
    let r = run(&gridclaw_wire(), false);
    assert_eq!(r.publication_context, "source");
    for c in &r.checks {
        assert!(
            c.status != Status::Fail && c.status != Status::Warn,
            "gridclaw-wire check {} was {:?} (\"{}\")",
            c.id,
            c.status,
            c.detail
        );
    }
}

// ---- synthetic fixtures: positive branches ----

struct TempCrate {
    dir: PathBuf,
}

impl TempCrate {
    fn new(label: &str) -> TempCrate {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("phl-test-{}-{}", label, nanos));
        std::fs::create_dir_all(&dir).expect("create temp crate dir");
        TempCrate { dir }
    }

    fn file(&self, rel: &str, content: &str) {
        let p = self.dir.join(rel);
        if let Some(parent) = p.parent() {
            std::fs::create_dir_all(parent).expect("create parent dir");
        }
        std::fs::write(p, content).expect("write fixture file");
    }

    fn dir(&self) -> &Path {
        &self.dir
    }
}

impl Drop for TempCrate {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

const MINIMAL_MANIFEST: &str =
    "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

/// A published (has Cargo.toml.orig) fixture with a fully-defective surface.
fn defective_fixture() -> TempCrate {
    let t = TempCrate::new("defective");
    let manifest = format!("{}\nrepository = \"not-a-url\"\n", MINIMAL_MANIFEST);
    t.file("Cargo.toml", &manifest);
    t.file("Cargo.toml.orig", &manifest);
    t.file(
        "README.md",
        "# fixture\n\nNot yet on crates.io at first push.\n\n![missing](assets/missing.png)\n\n```rust\nuse fixture::X;\n```\n",
    );
    t.file("src/lib.rs", "pub struct X;\n");
    t
}

#[test]
fn synthetic_stale_claim_and_missing_metadata_flagged() {
    let t = defective_fixture();
    let r = run(t.dir(), false);
    assert_eq!(r.publication_context, "published");
    assert_eq!(status(&r, "readme-stale-claim"), Status::Warn);
    assert_eq!(status(&r, "documentation-field"), Status::Fail);
    assert_eq!(status(&r, "homepage-field"), Status::Warn);
    assert_eq!(status(&r, "repository-field"), Status::Fail);
    assert_eq!(status(&r, "repository-owner"), Status::Skipped);
    assert_eq!(status(&r, "readme-image-refs"), Status::Fail);
    assert_eq!(status(&r, "examples-backing"), Status::Warn);
}

#[test]
fn synthetic_clean_published_crate_is_all_ok() {
    let t = TempCrate::new("clean");
    let manifest = format!(
        "{}\ndocumentation = \"https://docs.rs/fixture\"\nhomepage = \"https://example.com/fixture\"\nrepository = \"https://github.com/SuperInstance/fixture\"\n",
        MINIMAL_MANIFEST
    );
    t.file("Cargo.toml", &manifest);
    t.file("Cargo.toml.orig", &manifest);
    t.file(
        "README.md",
        "# fixture\n\nInstall: `cargo add fixture`.\n\n![alt](assets/img.png)\n",
    );
    t.file("assets/img.png", "fake png");
    t.file("src/lib.rs", "pub struct X;\n");
    let r = run(t.dir(), false);
    assert_eq!(status(&r, "readme-stale-claim"), Status::Ok);
    assert_eq!(status(&r, "documentation-field"), Status::Ok);
    assert_eq!(status(&r, "homepage-field"), Status::Ok);
    assert_eq!(status(&r, "repository-field"), Status::Ok);
    assert_eq!(status(&r, "repository-owner"), Status::Ok);
    assert_eq!(status(&r, "readme-image-refs"), Status::Ok);
}

#[test]
fn synthetic_target_shipped_and_excluded() {
    // exclude covers target/ -> shipped-target still fail (tree), exclude-target ok.
    let t = TempCrate::new("target");
    let manifest = format!(
        "{}\nrepository = \"https://github.com/SuperInstance/fixture\"\nexclude = [\"target/**\"]\n",
        MINIMAL_MANIFEST
    );
    t.file("Cargo.toml", &manifest);
    t.file("Cargo.toml.orig", &manifest);
    t.file("README.md", "# fixture\n");
    t.file("src/lib.rs", "pub struct X;\n");
    t.file("target/debug/libfixture.rlib", "artifact");
    let r = run(t.dir(), false);
    assert_eq!(status(&r, "shipped-target"), Status::Fail);
    assert_eq!(status(&r, "exclude-target"), Status::Ok);
}

// ---- determinism and cargo subprocess ----

#[test]
fn report_json_is_deterministic() {
    if !has_staged_crates() {
        eprintln!("staged crates not present; skipping");
        return;
    }
    let a = run(&staged("eisenstein"), false);
    let b = run(&staged("eisenstein"), false);
    assert_eq!(a.to_json(false), b.to_json(false));
    let json = a.to_json(true);
    assert!(json.starts_with('{'));
    assert!(json.contains("\"checks\""));
    assert!(balanced_braces(&json));
}

#[test]
fn cargo_package_list_skipped_by_default_and_runs_when_enabled() {
    let t = TempCrate::new("cargo");
    t.file("Cargo.toml", MINIMAL_MANIFEST);
    t.file("Cargo.toml.orig", MINIMAL_MANIFEST);
    t.file("README.md", "# fixture\n");
    t.file("src/lib.rs", "pub struct X;\n");

    let default = run(t.dir(), false);
    assert_eq!(status(&default, "cargo-package-list"), Status::Skipped);

    let enabled = run(t.dir(), true);
    match status(&enabled, "cargo-package-list") {
        Status::Ok => {
            let detail = enabled
                .checks
                .iter()
                .find(|c| c.id == "cargo-package-list")
                .map(|c| c.detail.as_str())
                .unwrap_or("");
            assert!(
                detail.contains("files listed"),
                "unexpected detail: {}",
                detail
            );
        }
        // cargo may be absent in a minimal environment; that is a skip, not a bug.
        Status::Skipped => {}
        other => panic!("unexpected cargo-package-list status: {:?}", other),
    }
}

fn balanced_braces(s: &str) -> bool {
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for c in s.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
    }
    depth == 0
}
