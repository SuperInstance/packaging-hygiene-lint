//! README text analysis: stale-publish-claim detection, image-reference
//! extraction, GitHub-owner extraction, and Rust-usage-snippet detection.
//! All heuristics are pure functions over the README string.

/// Phrases that describe a crate as "not published yet". If the crate is
/// actually published, such a sentence is stale and misleads a downstream
/// reader about whether `cargo add` will work.
const STALE_PUBLISH_PHRASES: &[&str] = &[
    "not yet on crates.io",
    "not on crates.io",
    "not yet published",
    "not published yet",
    "not yet available on crates.io",
    "coming soon to crates.io",
];

/// Return the distinct stale-publish phrases found in `text`, lower-cased and
/// de-duplicated, in the order of the phrase list above.
pub fn find_stale_publish_claims(text: &str) -> Vec<&'static str> {
    let lower = text.to_ascii_lowercase();
    STALE_PUBLISH_PHRASES
        .iter()
        .copied()
        .filter(|p| lower.contains(p))
        .collect()
}

/// Extract the URL targets of markdown image syntax `![alt](target)`.
/// Only relative targets are returned; absolute `http(s)://`, `data:`, and
/// fragment (`#...`) targets are skipped because they cannot be resolved as
/// local files in the package.
///
/// The scan keys off the literal `![` marker (exclamation + opening bracket)
/// so macro invocations such as `assert!(!x)` or `assert_eq!(z.norm(), 49)` are
/// never mistaken for images.
pub fn find_image_refs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut rest = line;
        while let Some(bang) = rest.find("![") {
            let after_bang = &rest[bang + 2..];
            let Some(bracket) = after_bang.find("](") else {
                break;
            };
            let url_part = &after_bang[bracket + 2..];
            let Some(close) = url_part.find(')') else {
                break;
            };
            let target = url_part[..close].trim();
            if is_relative_file_target(target) {
                out.push(strip_fragment_query(target).to_string());
            }
            rest = &url_part[close + 1..];
        }
    }
    out
}

fn is_relative_file_target(target: &str) -> bool {
    !target.is_empty()
        && !target.starts_with("http://")
        && !target.starts_with("https://")
        && !target.starts_with("data:")
        && !target.starts_with('#')
        && !target.starts_with("mailto:")
}

fn strip_fragment_query(target: &str) -> &str {
    let cut = target.find(['#', '?']).unwrap_or(target.len());
    &target[..cut]
}

/// Extract GitHub owners from `github.com/<owner>/...` URLs in `text`.
/// Owners are lower-cased (GitHub owner names are case-insensitive) and
/// de-duplicated.
pub fn find_github_owner_urls(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    let mut out = Vec::new();
    let needle = "github.com/";
    let mut rest = lower.as_str();
    while let Some(pos) = rest.find(needle) {
        let after = &rest[pos + needle.len()..];
        if let Some(owner) = read_owner_token(after) {
            if !out.iter().any(|o| o == &owner) {
                out.push(owner);
            }
        }
        rest = after;
    }
    out
}

/// Read a GitHub owner token (the path segment up to `/` or a terminator).
fn read_owner_token(after: &str) -> Option<String> {
    let end = after
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_alphanumeric() || *c == '-' || *c == '_' || *c == '.'))
        .map(|(i, _)| i)
        .unwrap_or(after.len());
    if end == 0 {
        None
    } else {
        Some(after[..end].to_string())
    }
}

/// True when `token` looks like a GitHub owner name rather than an ordinary
/// capitalized word: it must start uppercase, be made of owner-safe bytes,
/// and contain an uppercase letter past the first position (camelCase or
/// ALLCAPS). This rejects sentence-initial words like `Improve` in prose
/// such as `Improve/expand` while accepting `SuperInstance`.
fn is_owner_like(token: &str) -> bool {
    let bytes = token.as_bytes();
    if bytes.len() < 2 || bytes.len() > 64 {
        return false;
    }
    if !bytes[0].is_ascii_uppercase() {
        return false;
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_' || *b == b'.')
    {
        return false;
    }
    bytes[1..].iter().any(|b| b.is_ascii_uppercase())
}

/// Extract owners from bare `Owner/repo` references in `text` (e.g.
/// `SuperInstance/pincher`). `Owner` must look like a GitHub owner name
/// (uppercase-initial, alphanumeric with `-_.`) so ordinary path references
/// such as `docs/README.md` or `src/lib.rs` are not mistaken for owners.
pub fn find_bare_owner_repos(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let trimmed = word.trim_matches(|c: char| {
            !c.is_ascii_alphanumeric() && c != '-' && c != '_' && c != '.' && c != '/'
        });
        if let Some(slash) = trimmed.find('/') {
            let owner = &trimmed[..slash];
            let repo = &trimmed[slash + 1..];
            if is_owner_like(owner) && !repo.is_empty() && repo != ".." {
                let owner_lower = owner.to_ascii_lowercase();
                if !out.iter().any(|o| o == &owner_lower) {
                    out.push(owner_lower);
                }
            }
        }
    }
    out
}

/// All GitHub owners the README references as the project's own ecosystem
/// (from `github.com/<owner>/` URLs and bare `Owner/repo` references).
pub fn self_identified_owners(text: &str) -> Vec<String> {
    let mut owners = find_github_owner_urls(text);
    for o in find_bare_owner_repos(text) {
        if !owners.iter().any(|x| x == &o) {
            owners.push(o);
        }
    }
    owners
}

/// True if the README shows a Rust usage example for this crate: it mentions
/// `<lib_name>::` (a `use`/call into the crate) or an `--example` invocation.
pub fn has_rust_usage(text: &str, lib_name: &str) -> bool {
    if !lib_name.is_empty() && text.contains(&format!("{}::", lib_name)) {
        return true;
    }
    text.contains("cargo run --example") || text.contains("cargo run --release --example")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_claims_case_insensitive() {
        let claims = find_stale_publish_claims("MIT. Not yet on crates.io at first push.");
        assert_eq!(claims, vec!["not yet on crates.io"]);
        assert!(find_stale_publish_claims("cargo add spasim").is_empty());
    }

    #[test]
    fn extracts_relative_image_refs() {
        let text = "![x](assets/img.png)\n![y](https://example.com/a.png)\n![z](#frag)\n";
        assert_eq!(find_image_refs(text), vec!["assets/img.png".to_string()]);
    }

    #[test]
    fn strips_fragment_and_query() {
        let text = "![x](assets/img.png?raw=1)\n";
        assert_eq!(find_image_refs(text), vec!["assets/img.png".to_string()]);
    }

    #[test]
    fn extracts_github_owners() {
        let text = "see https://github.com/SuperInstance/eisenstein and https://github.com/jabowery/spasim";
        assert_eq!(
            find_github_owner_urls(text),
            vec!["superinstance".to_string(), "jabowery".to_string()]
        );
    }

    #[test]
    fn bare_owner_repo_matches_camelcase_only() {
        let text = "SuperInstance/pincher docs/README.md src/lib.rs jim/foo Improve/expand";
        assert_eq!(
            find_bare_owner_repos(text),
            vec!["superinstance".to_string()]
        );
    }

    #[test]
    fn image_scan_ignores_macro_invocations() {
        let text = "assert!(!step.terminated); assert_eq!(z.norm(), 49); ![x](assets/a.png)";
        assert_eq!(find_image_refs(text), vec!["assets/a.png".to_string()]);
    }

    #[test]
    fn detects_rust_usage() {
        assert!(has_rust_usage(
            "use deadband_link::DeadbandLink;",
            "deadband_link"
        ));
        assert!(has_rust_usage("cargo run --example hex_mud", ""));
        assert!(!has_rust_usage("just words", "deadband_link"));
    }
}
