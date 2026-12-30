//! The hygiene checks and the top-level runner that produces a `Report`.

use std::path::{Path, PathBuf};

use crate::manifest::{parse_manifest_file, Manifest};
use crate::readme;
use crate::report::{CheckResult, Report, Severity, Status, Summary};
use crate::PubContext;

/// Options controlling which checks run.
#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    /// Also run the `cargo package --list` subprocess check against a private
    /// copy of the crate. Off by default because it shells out to `cargo`.
    pub package_check: bool,
}

/// Everything a check needs to inspect one crate, owned for simplicity.
#[derive(Debug, Clone)]
pub struct CrateContext {
    pub dir: PathBuf,
    pub name: String,
    pub version: String,
    pub lib_name: String,
    pub pub_context: PubContext,
    pub manifest: Manifest,
    pub orig_manifest: Option<Manifest>,
    pub readme: Option<String>,
}

impl CrateContext {
    fn is_published(&self) -> bool {
        self.pub_context == PubContext::Published
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.dir.join(rel)
    }
}

fn is_dir(p: &Path) -> bool {
    p.is_dir()
}

fn is_file(p: &Path) -> bool {
    p.is_file()
}

/// Lint the crate rooted at `dir`, returning a JSON-ready `Report`.
///
/// Fails only when `dir` is unusable or has no manifest at all.
pub fn run_checks(dir: &Path, options: &RunOptions) -> Result<Report, String> {
    let crate_dir = std::fs::canonicalize(dir)
        .map_err(|e| format!("cannot resolve directory {}: {}", dir.display(), e))?;

    let cargo_toml = crate_dir.join("Cargo.toml");
    let cargo_toml_orig = crate_dir.join("Cargo.toml.orig");

    let (primary_path, primary) = if is_file(&cargo_toml) {
        (cargo_toml.clone(), parse_manifest_file(&cargo_toml)?)
    } else if is_file(&cargo_toml_orig) {
        (
            cargo_toml_orig.clone(),
            parse_manifest_file(&cargo_toml_orig)?,
        )
    } else {
        return Err(format!(
            "no Cargo.toml or Cargo.toml.orig found in {}",
            crate_dir.display()
        ));
    };

    let orig_manifest = if is_file(&cargo_toml_orig) && primary_path != cargo_toml_orig {
        parse_manifest_file(&cargo_toml_orig).ok()
    } else {
        None
    };

    let name = primary.package_str("name").unwrap_or("unknown").to_string();
    let version = primary
        .package_str("version")
        .unwrap_or("0.0.0")
        .to_string();
    let lib_name = primary
        .lib_name
        .clone()
        .unwrap_or_else(|| name.replace('-', "_"));

    let pub_context = detect_pub_context(&crate_dir, &name, &version);

    let readme_name = primary.package_str("readme").unwrap_or("README.md");
    let readme = std::fs::read_to_string(crate_dir.join(readme_name)).ok();

    let ctx = CrateContext {
        dir: crate_dir.clone(),
        name,
        version,
        lib_name,
        pub_context,
        manifest: primary,
        orig_manifest,
        readme,
    };

    let mut checks: Vec<CheckResult> = vec![
        check_documentation(&ctx),
        check_homepage(&ctx),
        check_repository_field(&ctx),
        check_repository_owner(&ctx),
        check_shipped_target(&ctx),
        check_exclude_target(&ctx),
        check_readme_stale_claim(&ctx),
        check_readme_image_refs(&ctx),
        check_examples_backing(&ctx),
        check_dangling_workspace(&ctx),
        check_cargo_package(&ctx, options),
    ];
    checks.sort_by(|a, b| a.id.cmp(b.id));

    let mut summary = Summary {
        checks: checks.len(),
        ..Summary::default()
    };
    for c in &checks {
        match c.status {
            Status::Ok => summary.ok += 1,
            Status::Info => summary.info += 1,
            Status::Warn => summary.warn += 1,
            Status::Fail => summary.fail += 1,
            Status::Skipped => summary.skipped += 1,
        }
    }

    Ok(Report {
        tool: "packaging-hygiene-lint",
        tool_version: env!("CARGO_PKG_VERSION"),
        crate_dir: crate_dir.to_string_lossy().into_owned(),
        crate_name: ctx.name.clone(),
        crate_version: ctx.version.clone(),
        publication_context: pub_context.as_str(),
        checks,
        summary,
    })
}

/// Decide whether the directory looks like an unpacked published artifact.
fn detect_pub_context(dir: &Path, name: &str, version: &str) -> PubContext {
    if dir.join("Cargo.toml.orig").is_file() || dir.join(".cargo_vcs_info.json").is_file() {
        return PubContext::Published;
    }
    if let Some(parent) = dir.parent() {
        if parent.join(format!("{}-{}.crate", name, version)).is_file() {
            return PubContext::Published;
        }
    }
    PubContext::Source
}

fn check_documentation(ctx: &CrateContext) -> CheckResult {
    let present = ctx
        .manifest
        .package_str("documentation")
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    if present {
        CheckResult::new(
            "documentation-field",
            "documentation metadata field",
            Severity::Error,
            Status::Ok,
            "[package].documentation is set".to_string(),
        )
    } else if ctx.is_published() {
        CheckResult::new(
            "documentation-field",
            "documentation metadata field",
            Severity::Error,
            Status::Fail,
            "missing [package].documentation; crates.io will show no docs.rs link".to_string(),
        )
    } else {
        CheckResult::new(
            "documentation-field",
            "documentation metadata field",
            Severity::Error,
            Status::Info,
            "no [package].documentation (unpublished source tree; not required)".to_string(),
        )
    }
}

fn check_homepage(ctx: &CrateContext) -> CheckResult {
    let present = ctx
        .manifest
        .package_str("homepage")
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    if present {
        CheckResult::new(
            "homepage-field",
            "homepage metadata field",
            Severity::Warn,
            Status::Ok,
            "[package].homepage is set".to_string(),
        )
    } else if ctx.is_published() {
        CheckResult::new(
            "homepage-field",
            "homepage metadata field",
            Severity::Warn,
            Status::Warn,
            "missing [package].homepage".to_string(),
        )
    } else {
        CheckResult::new(
            "homepage-field",
            "homepage metadata field",
            Severity::Warn,
            Status::Info,
            "no [package].homepage (unpublished source tree; not required)".to_string(),
        )
    }
}

fn check_repository_field(ctx: &CrateContext) -> CheckResult {
    match ctx.manifest.package_str("repository") {
        Some(url) if !url.trim().is_empty() => {
            if is_well_formed_repo_url(url) {
                CheckResult::new(
                    "repository-field",
                    "repository URL format",
                    Severity::Error,
                    Status::Ok,
                    format!("repository = \"{}\"", url),
                )
            } else {
                CheckResult::new(
                    "repository-field",
                    "repository URL format",
                    Severity::Error,
                    Status::Fail,
                    format!("malformed repository URL: \"{}\"", url),
                )
            }
        }
        _ => {
            if ctx.is_published() {
                CheckResult::new(
                    "repository-field",
                    "repository URL format",
                    Severity::Error,
                    Status::Fail,
                    "missing [package].repository".to_string(),
                )
            } else {
                CheckResult::new(
                    "repository-field",
                    "repository URL format",
                    Severity::Error,
                    Status::Info,
                    "no [package].repository (unpublished source tree; not required)".to_string(),
                )
            }
        }
    }
}

fn check_repository_owner(ctx: &CrateContext) -> CheckResult {
    let Some(url) = ctx.manifest.package_str("repository") else {
        return CheckResult::new(
            "repository-owner",
            "repository owner consistency",
            Severity::Warn,
            Status::Skipped,
            "no repository field to compare".to_string(),
        );
    };
    let Some(repo_owner) = extract_repo_owner(url) else {
        return CheckResult::new(
            "repository-owner",
            "repository owner consistency",
            Severity::Warn,
            Status::Skipped,
            format!("cannot extract owner from repository URL \"{}\"", url),
        );
    };
    let Some(readme_text) = &ctx.readme else {
        return CheckResult::new(
            "repository-owner",
            "repository owner consistency",
            Severity::Warn,
            Status::Skipped,
            "no README to compare against".to_string(),
        );
    };

    let owners = readme::self_identified_owners(readme_text);
    if owners.is_empty() {
        return CheckResult::new(
            "repository-owner",
            "repository owner consistency",
            Severity::Warn,
            Status::Ok,
            "no GitHub owner references in README; nothing to compare".to_string(),
        );
    }
    if owners.iter().any(|o| o == &repo_owner) {
        CheckResult::new(
            "repository-owner",
            "repository owner consistency",
            Severity::Warn,
            Status::Ok,
            format!(
                "repository owner \"{}\" matches README self-identification",
                repo_owner
            ),
        )
    } else {
        CheckResult::new(
            "repository-owner",
            "repository owner consistency",
            Severity::Warn,
            Status::Warn,
            format!(
                "repository points to owner \"{}\" but README self-identifies with {} (heuristic: verify)",
                repo_owner,
                join_quoted(&owners)
            ),
        )
    }
}

fn check_shipped_target(ctx: &CrateContext) -> CheckResult {
    let target_present = is_dir(&ctx.path("target"));
    if !target_present {
        CheckResult::new(
            "shipped-target",
            "no target/ shipped",
            Severity::Error,
            Status::Ok,
            "no target/ directory present".to_string(),
        )
    } else if ctx.is_published() {
        CheckResult::new(
            "shipped-target",
            "no target/ shipped",
            Severity::Error,
            Status::Fail,
            "target/ build directory is shipped in the crate tree".to_string(),
        )
    } else {
        CheckResult::new(
            "shipped-target",
            "no target/ shipped",
            Severity::Error,
            Status::Info,
            "target/ present (local build dir; not a published artifact)".to_string(),
        )
    }
}

fn check_exclude_target(ctx: &CrateContext) -> CheckResult {
    let target_present = is_dir(&ctx.path("target"));
    if !target_present {
        return CheckResult::new(
            "exclude-target",
            "exclude covers target/",
            Severity::Warn,
            Status::Ok,
            "no target/ directory to exclude".to_string(),
        );
    }
    let covered = target_effectively_excluded(&ctx.manifest);
    if covered {
        CheckResult::new(
            "exclude-target",
            "exclude covers target/",
            Severity::Warn,
            Status::Ok,
            "manifest exclude/include covers target/".to_string(),
        )
    } else if ctx.is_published() {
        CheckResult::new(
            "exclude-target",
            "exclude covers target/",
            Severity::Warn,
            Status::Warn,
            "target/ present but package.exclude does not exclude target/".to_string(),
        )
    } else {
        CheckResult::new(
            "exclude-target",
            "exclude covers target/",
            Severity::Warn,
            Status::Info,
            "target/ present and not excluded (local source tree)".to_string(),
        )
    }
}

fn check_readme_stale_claim(ctx: &CrateContext) -> CheckResult {
    let Some(readme_text) = &ctx.readme else {
        return CheckResult::new(
            "readme-stale-claim",
            "README freshness",
            Severity::Warn,
            Status::Ok,
            "no README found".to_string(),
        );
    };
    let claims = readme::find_stale_publish_claims(readme_text);
    if claims.is_empty() {
        CheckResult::new(
            "readme-stale-claim",
            "README freshness",
            Severity::Warn,
            Status::Ok,
            "no stale \"not on crates.io\" style claim".to_string(),
        )
    } else if ctx.is_published() {
        CheckResult::new(
            "readme-stale-claim",
            "README freshness",
            Severity::Warn,
            Status::Warn,
            format!(
                "README claims the crate is not published: {}",
                join_quoted(&claims)
            ),
        )
    } else {
        CheckResult::new(
            "readme-stale-claim",
            "README freshness",
            Severity::Warn,
            Status::Info,
            format!(
                "README claims the crate is not published ({}) — appears unpublished, so likely accurate",
                join_quoted(&claims)
            ),
        )
    }
}

fn check_readme_image_refs(ctx: &CrateContext) -> CheckResult {
    let Some(readme_text) = &ctx.readme else {
        return CheckResult::new(
            "readme-image-refs",
            "README image references resolve",
            Severity::Error,
            Status::Ok,
            "no README found".to_string(),
        );
    };
    let refs = readme::find_image_refs(readme_text);
    if refs.is_empty() {
        return CheckResult::new(
            "readme-image-refs",
            "README image references resolve",
            Severity::Error,
            Status::Ok,
            "no local image references in README".to_string(),
        );
    }
    let broken: Vec<&String> = refs.iter().filter(|r| !is_file(&ctx.path(r))).collect();
    if broken.is_empty() {
        CheckResult::new(
            "readme-image-refs",
            "README image references resolve",
            Severity::Error,
            Status::Ok,
            format!("{} image reference(s) resolve", refs.len()),
        )
    } else {
        CheckResult::new(
            "readme-image-refs",
            "README image references resolve",
            Severity::Error,
            Status::Fail,
            format!(
                "README image reference(s) missing from package: {}",
                join_quoted(&broken)
            ),
        )
    }
}

fn check_examples_backing(ctx: &CrateContext) -> CheckResult {
    let usage = ctx
        .readme
        .as_deref()
        .map(|t| readme::has_rust_usage(t, &ctx.lib_name))
        .unwrap_or(false);
    let has_examples = is_dir(&ctx.path("examples")) || ctx.manifest.example_count > 0;

    if !usage {
        CheckResult::new(
            "examples-backing",
            "examples/ exist when claimed",
            Severity::Warn,
            Status::Ok,
            "README shows no Rust usage example to back".to_string(),
        )
    } else if has_examples {
        CheckResult::new(
            "examples-backing",
            "examples/ exist when claimed",
            Severity::Warn,
            Status::Ok,
            "README usage example is backed by examples/ or [[example]]".to_string(),
        )
    } else if ctx.is_published() {
        CheckResult::new(
            "examples-backing",
            "examples/ exist when claimed",
            Severity::Warn,
            Status::Warn,
            "README shows a Rust usage example but ships no examples/ and no [[example]] target"
                .to_string(),
        )
    } else {
        CheckResult::new(
            "examples-backing",
            "examples/ exist when claimed",
            Severity::Warn,
            Status::Info,
            "README usage example is not backed by examples/ (source tree; informational)"
                .to_string(),
        )
    }
}

fn check_dangling_workspace(ctx: &CrateContext) -> CheckResult {
    let mut dangling = ctx.manifest.workspace.seen && !ctx.manifest.workspace.has_content;
    let mut which = "Cargo.toml";
    if let Some(orig) = &ctx.orig_manifest {
        if orig.workspace.seen && !orig.workspace.has_content {
            dangling = true;
            which = "Cargo.toml.orig";
        }
    }
    if dangling {
        CheckResult::new(
            "dangling-workspace",
            "no dangling [workspace]",
            Severity::Warn,
            Status::Warn,
            format!(
                "empty [workspace] section in {} (no members/resolver)",
                which
            ),
        )
    } else {
        CheckResult::new(
            "dangling-workspace",
            "no dangling [workspace]",
            Severity::Warn,
            Status::Ok,
            "no empty [workspace] section".to_string(),
        )
    }
}

fn check_cargo_package(ctx: &CrateContext, options: &RunOptions) -> CheckResult {
    if !options.package_check {
        return CheckResult::new(
            "cargo-package-list",
            "cargo package --list behavior",
            Severity::Info,
            Status::Skipped,
            "cargo subprocess check not requested (enable with --package)".to_string(),
        );
    }
    crate::cargo_check::check_cargo_package(ctx)
}

// ---- helpers ----

fn is_well_formed_repo_url(url: &str) -> bool {
    let u = url.trim();
    if u.is_empty() || u.contains("TODO") || u.contains('<') || u.contains('>') {
        return false;
    }
    (u.starts_with("https://") || u.starts_with("http://")) && u.len() > 12
}

fn extract_repo_owner(url: &str) -> Option<String> {
    let u = url.trim();
    let without_scheme = u
        .strip_prefix("https://")
        .or_else(|| u.strip_prefix("http://"))?;
    let rest = without_scheme.trim_start_matches('/');
    let slash = rest.find('/')?;
    let path = rest[slash + 1..].trim_end_matches('/');
    let owner = path.split('/').next()?;
    let owner = owner.strip_suffix(".git").unwrap_or(owner);
    if owner.is_empty() {
        None
    } else {
        Some(owner.to_ascii_lowercase())
    }
}

fn pattern_covers_target(p: &str) -> bool {
    let trimmed = p.trim().trim_matches('/');
    if trimmed == "target" || trimmed == "target/**" || trimmed == "**" || trimmed == "*" {
        return true;
    }
    trimmed.starts_with("target/")
}

fn target_effectively_excluded(m: &Manifest) -> bool {
    if let Some(include) = m.package_list("include") {
        // With `include` present, target/ ships only if explicitly listed.
        return !include.iter().any(|p| pattern_covers_target(p));
    }
    m.package_list("exclude")
        .map(|ex| ex.iter().any(|p| pattern_covers_target(p)))
        .unwrap_or(false)
}

fn join_quoted<S: AsRef<str>>(items: &[S]) -> String {
    items
        .iter()
        .map(|s| format!("\"{}\"", s.as_ref()))
        .collect::<Vec<_>>()
        .join(", ")
}
