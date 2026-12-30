//! Report data model and a small, deterministic JSON serializer (std only).

use std::fmt;

/// Per-check outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Info,
    Warn,
    Fail,
    Skipped,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Info => "info",
            Status::Warn => "warn",
            Status::Fail => "fail",
            Status::Skipped => "skipped",
        }
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// How severe a `fail`/`warn` finding is, for human triage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warn,
    Info,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warn => "warn",
            Severity::Info => "info",
        }
    }
}

/// One check result. `detail` is a stable, human-readable explanation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckResult {
    pub id: &'static str,
    pub name: &'static str,
    pub severity: Severity,
    pub status: Status,
    pub detail: String,
}

impl CheckResult {
    pub fn new(
        id: &'static str,
        name: &'static str,
        severity: Severity,
        status: Status,
        detail: String,
    ) -> Self {
        CheckResult {
            id,
            name,
            severity,
            status,
            detail,
        }
    }
}

/// Counts of each status across a report's checks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    pub checks: usize,
    pub fail: usize,
    pub warn: usize,
    pub info: usize,
    pub ok: usize,
    pub skipped: usize,
}

/// The full report for one crate directory.
#[derive(Debug, Clone)]
pub struct Report {
    pub tool: &'static str,
    pub tool_version: &'static str,
    pub crate_dir: String,
    pub crate_name: String,
    pub crate_version: String,
    pub publication_context: &'static str,
    pub checks: Vec<CheckResult>,
    pub summary: Summary,
}

struct W<'a> {
    out: &'a mut String,
    pretty: bool,
}

impl<'a> W<'a> {
    fn nl(&mut self) {
        if self.pretty {
            self.out.push('\n');
        }
    }

    fn ind(&mut self, n: usize) {
        if self.pretty {
            for _ in 0..n {
                self.out.push_str("  ");
            }
        }
    }

    fn key(&mut self, k: &str) {
        push_json_string(self.out, k);
        self.out.push_str(": ");
    }

    fn str(&mut self, s: &str) {
        push_json_string(self.out, s);
    }

    fn num(&mut self, n: usize) {
        self.out.push_str(&n.to_string());
    }

    fn comma(&mut self) {
        self.out.push(',');
    }
}

impl Report {
    pub fn to_json(&self, pretty: bool) -> String {
        let mut out = String::new();
        {
            let mut w = W {
                out: &mut out,
                pretty,
            };
            self.write_json(&mut w);
        }
        out
    }

    fn write_json(&self, w: &mut W<'_>) {
        w.out.push('{');
        w.nl();

        w.ind(1);
        w.key("tool");
        w.str(self.tool);
        w.comma();
        w.nl();

        w.ind(1);
        w.key("tool_version");
        w.str(self.tool_version);
        w.comma();
        w.nl();

        w.ind(1);
        w.key("crate_dir");
        w.str(&self.crate_dir);
        w.comma();
        w.nl();

        w.ind(1);
        w.key("crate_name");
        w.str(&self.crate_name);
        w.comma();
        w.nl();

        w.ind(1);
        w.key("crate_version");
        w.str(&self.crate_version);
        w.comma();
        w.nl();

        w.ind(1);
        w.key("publication_context");
        w.str(self.publication_context);
        w.comma();
        w.nl();

        // summary object
        w.ind(1);
        w.key("summary");
        w.out.push('{');
        w.nl();
        w.ind(2);
        w.key("checks");
        w.num(self.summary.checks);
        w.comma();
        w.nl();
        w.ind(2);
        w.key("fail");
        w.num(self.summary.fail);
        w.comma();
        w.nl();
        w.ind(2);
        w.key("warn");
        w.num(self.summary.warn);
        w.comma();
        w.nl();
        w.ind(2);
        w.key("info");
        w.num(self.summary.info);
        w.comma();
        w.nl();
        w.ind(2);
        w.key("ok");
        w.num(self.summary.ok);
        w.comma();
        w.nl();
        w.ind(2);
        w.key("skipped");
        w.num(self.summary.skipped);
        w.nl();
        w.ind(1);
        w.out.push('}');
        w.comma();
        w.nl();

        // checks array
        w.ind(1);
        w.key("checks");
        w.out.push('[');
        w.nl();
        for (i, c) in self.checks.iter().enumerate() {
            self.write_check(w, c);
            if i + 1 < self.checks.len() {
                w.comma();
            }
            w.nl();
        }
        w.ind(1);
        w.out.push(']');

        w.nl();
        w.out.push('}');
    }

    fn write_check(&self, w: &mut W<'_>, c: &CheckResult) {
        w.ind(2);
        w.out.push('{');
        w.nl();

        w.ind(3);
        w.key("id");
        w.str(c.id);
        w.comma();
        w.nl();

        w.ind(3);
        w.key("name");
        w.str(c.name);
        w.comma();
        w.nl();

        w.ind(3);
        w.key("severity");
        w.str(c.severity.as_str());
        w.comma();
        w.nl();

        w.ind(3);
        w.key("status");
        w.str(c.status.as_str());
        w.comma();
        w.nl();

        w.ind(3);
        w.key("detail");
        w.str(&c.detail);
        w.nl();

        w.ind(2);
        w.out.push('}');
    }
}

fn push_json_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
