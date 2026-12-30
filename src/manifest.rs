//! Minimal, dependency-free TOML-subset parser for the fields packaging
//! hygiene actually needs. This is deliberately NOT a general TOML parser: it
//! reads `[package]` scalar/list fields, `[lib].name`, `[[example]]`/`[[bin]]`
//! table counts, and whether a `[workspace]` section is empty. Everything else
//! is ignored.

use std::collections::HashMap;
use std::path::Path;

/// A parsed manifest value: a quoted string, a string list, or a bare scalar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldValue {
    Str(String),
    List(Vec<String>),
}

impl FieldValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            FieldValue::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[String]> {
        match self {
            FieldValue::List(v) => Some(v),
            _ => None,
        }
    }
}

/// What we learned about the `[workspace]` section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkspaceInfo {
    pub seen: bool,
    pub has_content: bool,
}

/// A minimal parsed manifest.
#[derive(Debug, Clone, Default)]
pub struct Manifest {
    pub package: HashMap<String, FieldValue>,
    pub workspace: WorkspaceInfo,
    pub example_count: usize,
    pub bin_count: usize,
    pub lib_name: Option<String>,
}

impl Manifest {
    pub fn package_str(&self, key: &str) -> Option<&str> {
        self.package.get(key).and_then(|v| v.as_str())
    }

    pub fn package_list(&self, key: &str) -> Option<&[String]> {
        self.package.get(key).and_then(|v| v.as_list())
    }
}

/// Unescape the contents of a TOML basic string (already stripped of the
/// surrounding quotes).
fn unescape_basic_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Extract every double-quoted string from `s` (which is expected to be the
/// inside of a TOML array). Whitespace and commas between elements are
/// skipped, so commas inside strings are handled correctly.
fn extract_strings(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '"' {
            i += 1;
            let mut buf = String::new();
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 1;
                    match chars[i] {
                        'n' => buf.push('\n'),
                        't' => buf.push('\t'),
                        'r' => buf.push('\r'),
                        '"' => buf.push('"'),
                        '\\' => buf.push('\\'),
                        other => {
                            buf.push('\\');
                            buf.push(other);
                        }
                    }
                } else {
                    buf.push(chars[i]);
                }
                i += 1;
            }
            i += 1; // closing quote
            out.push(buf);
        } else {
            i += 1;
        }
    }
    out
}

/// True when the bracket level introduced by `value` (assumed to start with
/// '[') is balanced within the string.
fn brackets_balanced(value: &str) -> bool {
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for c in value.chars() {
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
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => {}
        }
    }
    depth <= 0
}

fn trim_comment(s: &str) -> &str {
    // Strip a trailing '#' comment outside of quotes.
    let mut in_string = false;
    let mut escaped = false;
    for (idx, c) in s.char_indices() {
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
        if c == '"' {
            in_string = true;
        } else if c == '#' {
            return &s[..idx];
        }
    }
    s
}

fn section_name(line: &str) -> Option<(&str, bool)> {
    // Returns (name, is_array_of_tables).
    let t = line.trim();
    if let Some(rest) = t.strip_prefix("[[") {
        let rest = rest.strip_suffix("]]")?;
        return Some((rest.trim(), true));
    }
    if let Some(rest) = t.strip_prefix('[') {
        let rest = rest.strip_suffix(']')?;
        return Some((rest.trim(), false));
    }
    None
}

fn parse_value(raw: &str) -> FieldValue {
    let t = raw.trim();
    if t.starts_with('[') {
        let inner = t.strip_prefix('[').unwrap_or(t);
        let inner = inner.strip_suffix(']').unwrap_or(inner);
        FieldValue::List(extract_strings(inner))
    } else if t.starts_with('"') {
        let inner = t
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .unwrap_or(t);
        FieldValue::Str(unescape_basic_string(inner))
    } else {
        // Bare scalar (bool/number/inline table): keep the raw text.
        FieldValue::Str(t.to_string())
    }
}

/// Parse a Cargo.toml (or Cargo.toml.orig) text into a `Manifest`.
pub fn parse_manifest_text(text: &str) -> Manifest {
    let mut m = Manifest::default();
    let lines: Vec<&str> = text.lines().collect();
    let mut section: Option<String> = None;
    let mut i = 0usize;

    while i < lines.len() {
        let line = lines[i];
        let trimmed = trim_comment(line).trim();

        if trimmed.is_empty() {
            i += 1;
            continue;
        }

        if let Some((name, is_array)) = section_name(line) {
            if name == "workspace" {
                m.workspace.seen = true;
            }
            section = Some(name.to_string());
            if is_array {
                if name == "example" {
                    m.example_count += 1;
                } else if name == "bin" {
                    m.bin_count += 1;
                }
            }
            i += 1;
            continue;
        }

        if let Some(eq) = trimmed.find('=') {
            let key = trimmed[..eq].trim().trim_matches('"');
            let mut value = trimmed[eq + 1..].trim().to_string();

            // Consume continuation lines for a multi-line list.
            if value.starts_with('[') && !brackets_balanced(&value) {
                let mut acc = value.clone();
                let mut j = i + 1;
                while j < lines.len() && !brackets_balanced(&acc) {
                    acc.push('\n');
                    acc.push_str(trim_comment(lines[j]).trim());
                    j += 1;
                }
                value = acc;
                i = j; // move past the consumed lines
            } else {
                i += 1;
            }

            let parsed = parse_value(&value);

            match section.as_deref() {
                Some("package") => {
                    m.package.insert(key.to_string(), parsed);
                }
                Some("lib") => {
                    if key == "name" {
                        if let FieldValue::Str(s) = &parsed {
                            m.lib_name = Some(s.clone());
                        }
                    }
                }
                Some("workspace") => {
                    m.workspace.has_content = true;
                }
                _ => {}
            }
            continue;
        }

        // A bare line that is not a key/value and not a section: for the
        // workspace section it still counts as content only if it's not empty.
        if section.as_deref() == Some("workspace") && !trimmed.is_empty() {
            m.workspace.has_content = true;
        }
        i += 1;
    }

    m
}

/// Read and parse a manifest file, mapping IO errors to a readable message.
pub fn parse_manifest_file(path: &Path) -> Result<Manifest, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read manifest {}: {}", path.display(), e))?;
    Ok(parse_manifest_text(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_package_string_fields() {
        let text = "[package]\nname = \"spasim\"\nversion = \"0.5.0\"\nrepository = \"https://github.com/jabowery/spasim\"\n";
        let m = parse_manifest_text(text);
        assert_eq!(m.package_str("name"), Some("spasim"));
        assert_eq!(m.package_str("version"), Some("0.5.0"));
        assert_eq!(
            m.package_str("repository"),
            Some("https://github.com/jabowery/spasim")
        );
        assert_eq!(m.package_str("documentation"), None);
    }

    #[test]
    fn parses_multiline_list() {
        let text = "[package]\nname = \"deadband-link\"\nexclude = [\n    \"experiments/__pycache__/**\",\n    \"*.tmp\",\n]\n";
        let m = parse_manifest_text(text);
        let list = m.package_list("exclude").unwrap();
        assert_eq!(
            list,
            &[
                "experiments/__pycache__/**".to_string(),
                "*.tmp".to_string()
            ]
        );
    }

    #[test]
    fn parses_inline_list() {
        let text = "[package]\nkeywords = [\"plato\", \"tutor\", \"spasim\"]\n";
        let m = parse_manifest_text(text);
        assert_eq!(
            m.package_list("keywords").unwrap(),
            &[
                "plato".to_string(),
                "tutor".to_string(),
                "spasim".to_string()
            ]
        );
    }

    #[test]
    fn detects_empty_workspace() {
        let text = "[package]\nname = \"x\"\n\n[features]\ndefault = [\"snap\"]\n\n[workspace]\n";
        let m = parse_manifest_text(text);
        assert!(m.workspace.seen);
        assert!(!m.workspace.has_content);
    }

    #[test]
    fn detects_nonempty_workspace() {
        let text = "[workspace]\nmembers = [\"a\", \"b\"]\nresolver = \"2\"\n";
        let m = parse_manifest_text(text);
        assert!(m.workspace.seen);
        assert!(m.workspace.has_content);
    }

    #[test]
    fn counts_example_and_bin_tables() {
        let text = "[[bin]]\nname = \"spasim\"\n\n[[example]]\nname = \"hex_mud\"\n\n[[example]]\nname = \"other\"\n";
        let m = parse_manifest_text(text);
        assert_eq!(m.bin_count, 1);
        assert_eq!(m.example_count, 2);
    }

    #[test]
    fn extracts_lib_name() {
        let text = "[lib]\nname = \"deadband_link\"\npath = \"src/lib.rs\"\n";
        let m = parse_manifest_text(text);
        assert_eq!(m.lib_name.as_deref(), Some("deadband_link"));
    }
}
