//! Optional `cargo package --list` subprocess check.
//!
//! This check shells out to `cargo` against a private copy of the crate (with
//! `Cargo.toml.orig` and any `target/` removed) so it never touches the
//! directory being linted. It is deliberately NOT part of the default static
//! checks: it depends on `cargo` being installed and takes real time.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::checks::CrateContext;
use crate::report::{CheckResult, Severity, Status};

/// Run `cargo package --list` on a sanitized copy of the crate.
pub fn check_cargo_package(ctx: &CrateContext) -> CheckResult {
    let Some(cargo) = find_cargo() else {
        return CheckResult::new(
            "cargo-package-list",
            "cargo package --list behavior",
            Severity::Info,
            Status::Skipped,
            "cargo not found on PATH".to_string(),
        );
    };

    let tmp = match make_temp_copy(&ctx.dir) {
        Ok(p) => p,
        Err(e) => {
            return CheckResult::new(
                "cargo-package-list",
                "cargo package --list behavior",
                Severity::Info,
                Status::Skipped,
                format!("cannot stage a copy: {}", e),
            );
        }
    };

    let result = Command::new(cargo)
        .arg("package")
        .arg("--list")
        .arg("--manifest-path")
        .arg(tmp.join("Cargo.toml"))
        .output();

    // Best-effort cleanup of our own scratch directory.
    let _ = std::fs::remove_dir_all(&tmp);

    match result {
        Ok(o) => {
            let stdout = String::from_utf8_lossy(&o.stdout).to_string();
            let stderr = String::from_utf8_lossy(&o.stderr).to_string();
            let listed: Vec<&str> = stdout
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect();
            if o.status.success() {
                let target_lines = listed.iter().filter(|l| l.contains("/target/")).count();
                CheckResult::new(
                    "cargo-package-list",
                    "cargo package --list behavior",
                    Severity::Info,
                    Status::Ok,
                    format!(
                        "cargo package --list ok: {} files listed, {} target/ entries (target/ auto-excluded by modern cargo)",
                        listed.len(),
                        target_lines
                    ),
                )
            } else {
                CheckResult::new(
                    "cargo-package-list",
                    "cargo package --list behavior",
                    Severity::Info,
                    Status::Fail,
                    format!(
                        "cargo package --list failed: {}",
                        first_line(&stderr).unwrap_or("(no stderr)")
                    ),
                )
            }
        }
        Err(e) => CheckResult::new(
            "cargo-package-list",
            "cargo package --list behavior",
            Severity::Info,
            Status::Skipped,
            format!("failed to run cargo: {}", e),
        ),
    }
}

fn find_cargo() -> Option<PathBuf> {
    let probe = Command::new("cargo").arg("--version").output().ok()?;
    if probe.status.success() {
        Some(PathBuf::from("cargo"))
    } else {
        None
    }
}

fn first_line(s: &str) -> Option<&str> {
    s.lines().find(|l| !l.trim().is_empty())
}

/// Copy `dir` into a fresh temp directory, skipping `target/` and
/// `Cargo.toml.orig` (the two things that make `cargo package` on an unpacked
/// published crate fail or reproduce historical target/ leaks).
fn make_temp_copy(dir: &Path) -> Result<PathBuf, String> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("phl-{}-{}", std::process::id(), nanos));
    std::fs::create_dir_all(&tmp)
        .map_err(|e| format!("create temp dir {}: {}", tmp.display(), e))?;

    for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy().to_string();
        if name_str == "target" || name_str == "Cargo.toml.orig" {
            continue;
        }
        let src = entry.path();
        let dst = tmp.join(&name);
        let ft = entry.file_type().map_err(|e| e.to_string())?;
        if ft.is_dir() {
            copy_dir(&src, &dst)?;
        } else if ft.is_file() {
            std::fs::copy(&src, &dst).map_err(|e| e.to_string())?;
        }
    }
    Ok(tmp)
}

fn copy_dir(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let s = entry.path();
        let d = dst.join(entry.file_name());
        let ft = entry.file_type().map_err(|e| e.to_string())?;
        if ft.is_dir() {
            copy_dir(&s, &d)?;
        } else if ft.is_file() {
            std::fs::copy(&s, &d).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
