//! NATIVE BUILD-LOG PARSER (written 2026-11-26; EDITED; compiles and unit tests pass, 2026-12-14). Ported BEFORE removal from general pipeline 18 CodeAnalysis
//! (`parse_build_output`): compiler output → structured errors / warnings, so a build log becomes context (it was used by BuildAndCheck /
//! GetBuildErrors / OnFileSave). What is NOT ported, stated: BuildAndCheck ran any `sh -c` command in the project directory, unsandboxed and
//! with no memory cap (the operator's build rule is `tools/build_guarded.sh` / security-mcp `build_guard`), and its ZSEI calls used a wire
//! format the host never accepted, so it never stored anything. Running builds stays with the guarded path; this module only READS a log.
//! Formats:
//!   rust   `error[E0XXX]: msg` / `error: msg` / `warning: msg`, then ` --> file:line:col` (pipeline 18 read the location for errors only and
//!          only coded errors; here bare `error:` and warning locations are read too: an extension, stated)
//!   tsc    `file(line,col): error TSxxxx: msg`
//!   gcc / clang / go / generic `file:line[:col]: error|warning: msg`
//!   anything else: a line containing "error" / "warning" is kept as an UNSTRUCTURED entry (`structured: false`), never dropped.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Diagnostic {
    pub severity: String, // "error" | "warning"
    pub file: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub code: Option<String>,
    pub message: String,
    pub structured: bool,
}

fn diag(sev: &str, code: Option<String>, msg: &str) -> Diagnostic { Diagnostic { severity: sev.into(), file: None, line: None, column: None, code, message: msg.trim().into(), structured: true } }

/// `file:line[:col]: error|warning: msg` (gcc / clang / go vet / many others)
fn colon_form(line: &str) -> Option<Diagnostic> {
    for sev in ["error", "warning"] {
        let pat = format!(": {sev}: ");
        if let Some(i) = line.find(&pat) {
            let loc: Vec<&str> = line[..i].rsplitn(3, ':').collect(); // [col?, line, file] reversed
            let (file, ln, col) = match loc.as_slice() {
                [c, l, f] if l.parse::<u32>().is_ok() && c.parse::<u32>().is_ok() => (f.to_string(), l.parse().ok(), c.parse().ok()),
                [l, f] | [l, f, _] if l.parse::<u32>().is_ok() => (f.to_string(), l.parse().ok(), None),
                _ => continue,
            };
            let mut d = diag(sev, None, &line[i + pat.len()..]); d.file = Some(file); d.line = ln; d.column = col; return Some(d);
        }
    }
    None
}

/// `file(line,col): error TSxxxx: msg`
fn tsc_form(line: &str) -> Option<Diagnostic> {
    let p = line.find("): error TS").or_else(|| line.find("): warning TS"))?;
    let open = line[..p].rfind('(')?; let (l, c) = line[open + 1..p].split_once(',')?;
    let rest = &line[p + 3..]; let (sev, rest) = rest.split_once(' ')?; let (code, msg) = rest.split_once(": ")?;
    let mut d = diag(sev, Some(code.to_string()), msg); d.file = Some(line[..open].to_string()); d.line = l.trim().parse().ok(); d.column = c.trim().parse().ok(); Some(d)
}

pub fn parse(output: &str, language: &str) -> Vec<Diagnostic> {
    let mut out: Vec<Diagnostic> = Vec::new();
    let mut last_rust: Option<usize> = None; // index in `out` of the rust diagnostic a following ` --> ` line belongs to
    for line in output.lines() {
        let t = line.trim_start();
        if language == "rust" {
            if let Some(rest) = t.strip_prefix("error[") {
                if let Some((code, msg)) = rest.split_once("]: ") { out.push(diag("error", Some(code.to_string()), msg)); last_rust = Some(out.len() - 1); continue; }
            }
            if let Some(msg) = t.strip_prefix("error: ") { out.push(diag("error", None, msg)); last_rust = Some(out.len() - 1); continue; }
            if let Some(msg) = t.strip_prefix("warning: ") { out.push(diag("warning", None, msg)); last_rust = Some(out.len() - 1); continue; }
            if let Some(loc) = t.strip_prefix("--> ") {
                if let Some(i) = last_rust.take() {
                    let parts: Vec<&str> = loc.rsplitn(3, ':').collect();
                    if let [c, l, f] = parts.as_slice() { out[i].file = Some(f.to_string()); out[i].line = l.parse().ok(); out[i].column = c.parse().ok(); }
                }
                continue;
            }
            continue;
        }
        if let Some(d) = tsc_form(line).or_else(|| colon_form(line)) { out.push(d); continue; }
        let lower = line.to_lowercase();
        let sev = if lower.contains("error") { Some("error") } else if lower.contains("warning") { Some("warning") } else { None };
        if let Some(sev) = sev { out.push(Diagnostic { severity: sev.into(), file: None, line: None, column: None, code: None, message: line.trim().into(), structured: false }); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rust_errors_and_locations() {
        let log = "error[E0425]: cannot find value `x`\n  --> src/main.rs:3:5\nwarning: unused variable\n --> src/lib.rs:9:1\nerror: aborting";
        let d = parse(log, "rust");
        assert_eq!(d.len(), 3);
        assert_eq!((d[0].code.as_deref(), d[0].file.as_deref(), d[0].line, d[0].column), (Some("E0425"), Some("src/main.rs"), Some(3), Some(5)));
        assert_eq!((d[1].severity.as_str(), d[1].line), ("warning", Some(9)));
    }
    #[test]
    fn tsc_and_gcc() {
        let d = parse("a.ts(4,7): error TS2304: Cannot find name 'y'.\nm.c:10:2: warning: unused\nsomething else failed with error", "typescript");
        assert_eq!((d[0].code.as_deref(), d[0].line, d[0].column), (Some("TS2304"), Some(4), Some(7)));
        assert_eq!((d[1].file.as_deref(), d[1].line, d[1].severity.as_str()), (Some("m.c"), Some(10), "warning"));
        assert!(!d[2].structured);
    }
}
