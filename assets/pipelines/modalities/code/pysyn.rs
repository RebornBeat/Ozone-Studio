//! NATIVE exact-structure Python parsing for the code pipeline (written 2026-12-01; EDITED; compiles and unit tests pass, 2026-12-14). The counterpart of `rustsyn.rs` for Python: no
//! crate (no Python parser is in the offline registry), a real TOKENIZER + indentation-block scanner instead of the regex `def` / `class` patterns:
//!   - strings (all prefixes, single / triple quoted, escapes), comments, bracket depth, backslash continuations are tokenised, so a `def` or `(` inside a string or
//!     comment is never read as code, and a signature spread over many lines is ONE logical line;
//!   - blocks come from INDENTATION of logical lines (tabs count to the next multiple of 8, as Python does); a def / class ends at the first later logical line
//!     indented at or below its own;
//!   - per function: name, 1-based line, last line, async, decorators, owner (dotted class path), parameters (name, annotation, default), return annotation, called names,
//!     cyclomatic complexity (1 + `if` / `elif` / `for` / `while` / `except` / `case` / `and` / `or` / conditional-expression `if` / comprehension `for` — nested defs are
//!     their own entries and are NOT counted into the enclosing function; stated), and the DOCSTRING (the first statement of the body when it is a string literal) —
//!     exact `has_doc`, which the line-window measure in the graph builder cannot be for Python;
//!   - per class: name, line, last line, bases, decorators, owner; imports: `import a.b as c`, `from .. import x as y` (level, module, names).
//! NOT done (stated): one-line bodies (`def f(): return g()`: the tokens after the signature's colon are not scanned for calls); decorators' arguments are not parsed; `match` statements count each `case` once; calls are `name(` / `.name(` / `a.b.name(` last segments (keywords
//! excluded); dynamic calls and aliases are not resolved. A parse problem (unterminated string / bracket at EOF) is reported in `error`, never swallowed.
use serde::Serialize;

#[derive(Debug, Clone, Serialize, Default)]
pub struct PParam { pub name: String, pub annotation: Option<String>, pub default: Option<String> }
#[derive(Debug, Clone, Serialize, Default)]
pub struct PFlow { pub from: String, pub to: String, pub flow_type: String, pub line: usize }
#[derive(Debug, Clone, Serialize, Default)]
pub struct PFn {
    /// 2026-12-16: control-flow blocks in the body: (kind, first line, last line). A block is its header line and the lines indented deeper after it (the same indentation rule the scanner uses for a def); a one-line `if x: y` is its own line only.
    pub blocks: Vec<(String, usize, usize)>,
    /// DATA FLOW (spec §8 `DataFlowGraph`, 2026-12-01): name-level flows inside this function (parameters / local assignments → locals / `<return>`); see `scan_flow`.
    pub flows: Vec<PFlow>,
    pub name: String, pub line: usize, pub end_line: usize, pub is_async: bool, pub decorators: Vec<String>, pub owner: Option<String>,
    pub params: Vec<PParam>, pub returns: Option<String>, pub calls: Vec<String>, pub complexity: usize, pub docstring: Option<String>, pub has_doc: bool,
}
#[derive(Debug, Clone, Serialize, Default)]
pub struct PClass { pub name: String, pub line: usize, pub end_line: usize, pub bases: Vec<String>, pub decorators: Vec<String>, pub owner: Option<String>, pub docstring: Option<String> }
#[derive(Debug, Clone, Serialize, Default)]
pub struct PImport { pub level: usize, pub module: String, pub names: Vec<(String, Option<String>)>, pub line: usize }
#[derive(Debug, Clone, Serialize, Default)]
pub struct PFile { pub functions: Vec<PFn>, pub classes: Vec<PClass>, pub imports: Vec<PImport>, pub error: Option<String> }

#[derive(Debug, Clone, PartialEq)]
enum Tk { Name(String), Num, Str(String), Op(String) }
struct Logical { indent: usize, line: usize, last_line: usize, toks: Vec<Tk>, fcalls: Vec<String> }

/// Every identifier USED in the file (2026-12-03): names outside comments and strings, except members (`x.name`) and the names on `import` / `from … import` statements.
pub fn identifiers(src: &str) -> Vec<String> {
    let (lines, _) = logical_lines(src);
    let mut out = Vec::new();
    for l in &lines {
        if matches!(l.toks.first(), Some(Tk::Name(n)) if n.as_str() == "import" || n.as_str() == "from") { continue; }
        let mut after_dot = false;
        for t in &l.toks {
            match t {
                Tk::Name(n) => { if !after_dot { out.push(n.clone()); } after_dot = false; }
                Tk::Op(o) => after_dot = o.as_str() == ".",
                _ => after_dot = false,
            }
        }
    }
    out
}

/// Tokenise into LOGICAL lines (a logical line ends at a newline outside brackets / continuations).
/// Is this the `:` of a compound statement's header, with more code after it on the same line?
fn header_with_body(cur: Option<&Logical>, rest: &[char]) -> bool {
    let Some(l) = cur else { return false };
    let header = matches!(l.toks.first(), Some(Tk::Name(n)) if ["def", "async", "class", "if", "for", "while", "with", "try", "else", "elif", "except", "finally"].contains(&n.as_str()));
    let lambda = l.toks.iter().any(|t| matches!(t, Tk::Name(n) if n == "lambda"));
    header && !lambda && rest.iter().find(|c| !matches!(c, ' ' | '\t' | '\r')).is_some_and(|c| !matches!(c, '\n' | '#' | '\\'))
}

/// Names called inside the `{…}` expressions of an f-string (`{{` is a literal brace).
fn fstring_calls(body: &str, out: &mut Vec<String>) {
    let c: Vec<char> = body.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i] != '{' { i += 1; continue; }
        if c.get(i + 1) == Some(&'{') { i += 2; continue; }
        let (mut d, mut j) = (1, i + 1);
        while j < c.len() { match c[j] { '{' => d += 1, '}' => { d -= 1; if d == 0 { break; } } _ => {} } j += 1; }
        let expr: String = c[i + 1..j.min(c.len())].iter().collect();
        let mut calls = std::collections::BTreeSet::new(); let mut cx = 0usize;
        for l in logical_lines(&format!("({expr})")).0 { scan_line(&l.toks, &mut calls, &mut cx); out.extend(l.fcalls); }
        out.extend(calls);
        i = j + 1;
    }
}

fn logical_lines(src: &str) -> (Vec<Logical>, Option<String>) {
    let b: Vec<char> = src.chars().collect();
    let (mut i, mut line) = (0usize, 1usize);
    let mut out: Vec<Logical> = Vec::new();
    let mut cur: Option<Logical> = None;
    let mut depth = 0i32;
    let mut at_line_start = true;
    let mut err: Option<String> = None;
    while i < b.len() {
        let c = b[i];
        if at_line_start && depth == 0 {
            // measure indentation of a new physical line
            let mut col = 0usize; let mut j = i;
            while j < b.len() && (b[j] == ' ' || b[j] == '\t' || b[j] == '\x0c') { col = if b[j] == '\t' { (col / 8 + 1) * 8 } else if b[j] == ' ' { col + 1 } else { 0 }; j += 1; }
            if j < b.len() && (b[j] == '\n' || b[j] == '\r' || b[j] == '#') { // blank / comment-only line: no logical line
                while j < b.len() && b[j] != '\n' { j += 1; }
                i = j; if i < b.len() { i += 1; line += 1; } continue;
            }
            if j >= b.len() { break; }
            cur = Some(Logical { indent: col, line, last_line: line, toks: Vec::new(), fcalls: Vec::new() });
            i = j; at_line_start = false; continue;
        }
        match c {
            '\n' => { line += 1; i += 1; if depth == 0 { if let Some(mut l) = cur.take() { l.last_line = line - 1; out.push(l); } at_line_start = true; } }
            '\r' | ' ' | '\t' | '\x0c' => i += 1,
            '\\' if i + 1 < b.len() && (b[i + 1] == '\n' || b[i + 1] == '\r') => { i += 2; if b[i - 1] == '\r' && i < b.len() && b[i] == '\n' { i += 1; } line += 1; }
            '#' => { while i < b.len() && b[i] != '\n' { i += 1; } }
            // `a; b` is two statements at the same depth
            ';' if depth == 0 => {
                i += 1;
                if let Some(mut l) = cur.take() {
                    l.last_line = line;
                    let indent = l.indent;
                    out.push(l);
                    cur = Some(Logical { indent, line, last_line: line, toks: Vec::new(), fcalls: Vec::new() });
                }
            }
            // a body written on its header's line (`def f(): return g()`, `if x: import a`) is read as an indented line
            ':' if depth == 0 && b.get(i + 1) != Some(&'=') && header_with_body(cur.as_ref(), &b[i + 1..]) => {
                i += 1;
                if let Some(mut l) = cur.take() {
                    l.toks.push(Tk::Op(":".into()));
                    l.last_line = line;
                    let indent = l.indent + 1;
                    out.push(l);
                    cur = Some(Logical { indent, line, last_line: line, toks: Vec::new(), fcalls: Vec::new() });
                }
            }
            '"' | '\'' => { let (s, ni, nl, e) = read_string(&b, i, line); if let Some(e) = e { err.get_or_insert(e); } if let Some(l) = cur.as_mut() { l.toks.push(Tk::Str(s)); } i = ni; line = nl; }
            c if c.is_alphabetic() || c == '_' => {
                let st = i; while i < b.len() && (b[i].is_alphanumeric() || b[i] == '_') { i += 1; }
                let word: String = b[st..i].iter().collect();
                // string prefix (r, b, f, u, rb, br, fr, rf …) directly followed by a quote
                if i < b.len() && (b[i] == '"' || b[i] == '\'') && word.len() <= 2 && word.chars().all(|c| "rRbBfFuU".contains(c)) {
                    let (s, ni, nl, e) = read_string(&b, i, line); if let Some(e) = e { err.get_or_insert(e); }
                    if let Some(l) = cur.as_mut() { if word.contains(['f', 'F']) { fstring_calls(&s, &mut l.fcalls); } l.toks.push(Tk::Str(s)); }
                    i = ni; line = nl;
                } else if let Some(l) = cur.as_mut() { l.toks.push(Tk::Name(word)); }
            }
            c if c.is_ascii_digit() => { while i < b.len() && (b[i].is_alphanumeric() || b[i] == '.' || b[i] == '_') { i += 1; } if let Some(l) = cur.as_mut() { l.toks.push(Tk::Num); } }
            _ => {
                if matches!(c, '(' | '[' | '{') { depth += 1; } else if matches!(c, ')' | ']' | '}') { depth -= 1; }
                // two-char operators that matter here: `->`, `:=`, `**`, `//`
                let two: String = b[i..(i + 2).min(b.len())].iter().collect();
                let op = if matches!(two.as_str(), "->" | ":=" | "**" | "//" | "==" | "!=" | "<=" | ">=") { i += 2; two } else { i += 1; c.to_string() };
                if let Some(l) = cur.as_mut() { l.toks.push(Tk::Op(op)); }
            }
        }
    }
    if let Some(mut l) = cur.take() { l.last_line = line; out.push(l); }
    if depth != 0 { err.get_or_insert(format!("unbalanced brackets at end of file (depth {depth})")); }
    (out, err)
}

/// Read one string literal starting at the opening quote; returns (text, next index, next line, error).
fn read_string(b: &[char], start: usize, mut line: usize) -> (String, usize, usize, Option<String>) {
    let q = b[start];
    let triple = start + 2 < b.len() && b[start + 1] == q && b[start + 2] == q;
    let mut i = start + if triple { 3 } else { 1 };
    let mut s = String::new();
    while i < b.len() {
        let c = b[i];
        if c == '\\' && i + 1 < b.len() { s.push(c); s.push(b[i + 1]); if b[i + 1] == '\n' { line += 1; } i += 2; continue; }
        if c == q && (!triple || (i + 2 < b.len() + 0 && b.get(i + 1) == Some(&q) && b.get(i + 2) == Some(&q))) { return (s, i + if triple { 3 } else { 1 }, line, None); }
        if c == '\n' { line += 1; if !triple { return (s, i, line, Some(format!("unterminated string at line {}", line - 1))); } }
        s.push(c); i += 1;
    }
    (s, i, line, Some(format!("unterminated string starting at line {}", line)))
}

fn text(toks: &[Tk]) -> String {
    let mut out = String::new();
    for t in toks { let p = match t { Tk::Name(s) => s.clone(), Tk::Num => "0".to_string(), Tk::Str(_) => "\"…\"".to_string(), Tk::Op(o) => o.clone() };
        if !out.is_empty() && matches!(t, Tk::Name(_) | Tk::Num | Tk::Str(_)) && matches!(toks.get(0), Some(_)) { if let Some(last) = out.chars().last() { if last.is_alphanumeric() || last == '_' || last == '"' || last == ')' || last == ']' { out.push(' '); } } }
        out.push_str(&p); }
    out
}

/// The `:` ending a `def` header: the first one outside every bracket at or after `from`.
fn signature_colon(t: &[Tk], from: usize) -> Option<usize> {
    let mut d = 0i32;
    for (j, x) in t.iter().enumerate().skip(from) {
        if let Tk::Op(o) = x { match o.as_str() { "(" | "[" | "{" => d += 1, ")" | "]" | "}" => d -= 1, ":" if d <= 0 => return Some(j), _ => {} } }
    }
    None
}

/// Split tokens on top-level commas (depth 0 of (), [], {}).
fn split_commas(toks: &[Tk]) -> Vec<Vec<Tk>> {
    let (mut out, mut cur, mut d) = (Vec::new(), Vec::new(), 0i32);
    for t in toks {
        if let Tk::Op(o) = t { match o.as_str() { "(" | "[" | "{" => d += 1, ")" | "]" | "}" => d -= 1, "," if d == 0 => { out.push(std::mem::take(&mut cur)); continue; } _ => {} } }
        cur.push(t.clone());
    }
    if !cur.is_empty() { out.push(cur); }
    out
}

const KW: &[&str] = &["if", "elif", "else", "for", "while", "return", "yield", "await", "not", "and", "or", "in", "is", "lambda", "print_", "with", "assert", "del", "raise", "except", "import", "from", "as", "def", "class", "pass", "break", "continue", "global", "nonlocal", "try", "finally", "match", "case"];

/// Calls and complexity of one logical line's tokens (names followed by `(`; last segment of dotted chains; keywords excluded).
fn scan_line(toks: &[Tk], calls: &mut std::collections::BTreeSet<String>, cx: &mut usize) {
    let mut first = true;
    for (k, t) in toks.iter().enumerate() {
        if let Tk::Name(n) = t {
            match n.as_str() {
                "if" | "elif" | "for" | "while" | "except" | "and" | "or" => *cx += 1,
                "case" if first => *cx += 1,
                _ => {}
            }
            let member = k > 0 && matches!(toks.get(k - 1), Some(Tk::Op(o)) if o == ".");   // `re.match(…)` is a call
            // `match` / `case` are keywords only when they open a statement that ends in `:`; elsewhere they are ordinary names
            let soft = (n == "match" || n == "case") && !(k == 0 && matches!(toks.last(), Some(Tk::Op(o)) if o == ":"));
            if (member || soft || !KW.contains(&n.as_str())) && matches!(toks.get(k + 1), Some(Tk::Op(o)) if o == "(") && !matches!(toks.get(k.wrapping_sub(1)), Some(Tk::Name(p)) if p == "def" || p == "class") { calls.insert(n.clone()); }
        }
        first = false;
    }
}

/// DATA FLOW of one body line (2026-12-01): `NAME = rhs` / `NAME op= rhs` (augmented counts the target as a source too) and `return rhs`. Sources = the TRACKED names (parameters
/// and earlier assigned locals; `self` / `cls` excluded) read in `rhs`, call names excluded. Flow type: `Conditional` when the line sits under an `if` / `elif` / `else`
/// block or the rhs has an inline `if … else`; else `PassThrough` when rhs is one tracked name; else `Transformation` when rhs has a call or an operator; else `Assignment`
/// (attribute / subscript reads of a tracked name). Tuple targets, comprehension variables, `global` / attribute targets (`self.x = …`) and loop variables are NOT tracked
/// (stated) — nothing is guessed for them.
fn scan_flow(l: &Logical, tracked: &mut std::collections::BTreeSet<String>, conditional: bool, out: &mut Vec<PFlow>) {
    let t = &l.toks;
    let (target, rhs, aug): (Option<String>, &[Tk], bool) = match t.first() {
        Some(Tk::Name(n)) if n == "return" => (Some("<return>".to_string()), &t[1..], false),
        Some(Tk::Name(n)) if !KW.contains(&n.as_str()) => match (t.get(1), t.get(2)) {
            (Some(Tk::Op(o)), _) if o == "=" => (Some(n.clone()), &t[2..], false),
            (Some(Tk::Op(a)), Some(Tk::Op(e))) if e == "=" && matches!(a.as_str(), "+" | "-" | "*" | "/" | "%" | "|" | "&" | "^" | "<" | ">") => (Some(n.clone()), &t[3..], true),
            (Some(Tk::Op(a)), Some(Tk::Op(e))) if e == "=" && (a == "**" || a == "//") => (Some(n.clone()), &t[3..], true),
            _ => (None, &t[0..0], false),
        },
        _ => (None, &t[0..0], false),
    };
    let Some(target) = target else { return };
    let mut sources: Vec<String> = Vec::new();
    for (k, x) in rhs.iter().enumerate() {
        if let Tk::Name(n) = x {
            let is_call = matches!(rhs.get(k + 1), Some(Tk::Op(o)) if o == "(");
            let after_dot = matches!(k.checked_sub(1).and_then(|p| rhs.get(p)), Some(Tk::Op(o)) if o == ".");
            if !is_call && !after_dot && tracked.contains(n) && !sources.contains(n) { sources.push(n.clone()); }
        }
    }
    if aug && tracked.contains(&target) && !sources.contains(&target) { sources.push(target.clone()); }
    let inline_cond = rhs.iter().any(|x| matches!(x, Tk::Name(n) if n == "if")) && rhs.iter().any(|x| matches!(x, Tk::Name(n) if n == "else"));
    let has_call = rhs.iter().enumerate().any(|(k, x)| matches!(x, Tk::Name(_)) && matches!(rhs.get(k + 1), Some(Tk::Op(o)) if o == "("));
    let has_op = rhs.iter().any(|x| matches!(x, Tk::Op(o) if !matches!(o.as_str(), "(" | ")" | "," | "." | "[" | "]")));
    let single = rhs.len() == 1 && matches!(rhs.first(), Some(Tk::Name(_)));
    let kind = if conditional || inline_cond { "Conditional" } else if single { "PassThrough" } else if has_call || has_op || aug { "Transformation" } else { "Assignment" };
    for from in sources { out.push(PFlow { from, to: target.clone(), flow_type: kind.to_string(), line: l.line }); }
    if target != "<return>" { tracked.insert(target); }
}

pub fn parse_file(src: &str) -> PFile {
    let (lines, err) = logical_lines(src);
    let mut out = PFile { error: err, ..Default::default() };
    // scope stack: (indent, kind, name) for owner paths; function indices for end-line closing
    struct Open { indent: usize, is_fn: bool, idx: usize, name: String }
    let mut stack: Vec<Open> = Vec::new();
    let mut pending_decorators: Vec<String> = Vec::new();
    let last_line_of_file = lines.last().map(|l| l.last_line).unwrap_or(0);
    for (li, l) in lines.iter().enumerate() {
        // close scopes whose body ended before this line
        while let Some(top) = stack.last() {
            if l.indent <= top.indent {
                let end = lines[..li].iter().rev().find(|x| x.indent > top.indent || false).map(|x| x.last_line).unwrap_or_else(|| lines[li - 1].last_line);
                let end = end.max(if top.is_fn { out.functions[top.idx].line } else { out.classes[top.idx].line });
                if top.is_fn { out.functions[top.idx].end_line = end; } else { out.classes[top.idx].end_line = end; }
                stack.pop();
            } else { break; }
        }
        let t = &l.toks;
        if t.is_empty() { continue; }
        // decorator
        if matches!(&t[0], Tk::Op(o) if o == "@") { pending_decorators.push(text(&t[1..])); continue; }
        let (is_async, k0) = if matches!(&t[0], Tk::Name(n) if n == "async") && matches!(t.get(1), Some(Tk::Name(n)) if n == "def") { (true, 1) } else { (false, 0) };
        let owner = || { let names: Vec<&str> = stack.iter().filter(|o| !o.is_fn || true).map(|o| o.name.as_str()).collect(); if names.is_empty() { None } else { Some(names.join(".")) } };
        match t.get(k0) {
            Some(Tk::Name(kw)) if kw == "def" => {
                let name = match t.get(k0 + 1) { Some(Tk::Name(n)) => n.clone(), _ => continue };
                // parameters: tokens between the first `(` and its matching `)`
                let open = t.iter().position(|x| matches!(x, Tk::Op(o) if o == "("));
                let mut params: Vec<PParam> = Vec::new(); let mut returns = None;
                if let Some(op) = open {
                    let (mut d, mut close) = (0i32, None);
                    for (j, x) in t.iter().enumerate().skip(op) { if let Tk::Op(o) = x { match o.as_str() { "(" | "[" | "{" => d += 1, ")" | "]" | "}" => { d -= 1; if d == 0 { close = Some(j); break; } } _ => {} } } }
                    if let Some(cl) = close {
                        for part in split_commas(&t[op + 1..cl]) {
                            let mut p = PParam::default();
                            let mut it = part.iter().peekable();
                            while matches!(it.peek(), Some(Tk::Op(o)) if o == "*" || o == "**" || o == "/") { it.next(); }
                            if let Some(Tk::Name(n)) = it.next() { p.name = n.clone(); } else { continue; }
                            let rest: Vec<Tk> = it.cloned().collect();
                            let eq = rest.iter().position(|x| matches!(x, Tk::Op(o) if o == "="));
                            let (ann, def) = match eq { Some(e) => (&rest[..e], Some(&rest[e + 1..])), None => (&rest[..], None) };
                            if matches!(ann.first(), Some(Tk::Op(o)) if o == ":") { p.annotation = Some(text(&ann[1..])); }
                            p.default = def.map(|d| text(d));
                            params.push(p);
                        }
                        if let Some(ar) = t.iter().skip(cl).position(|x| matches!(x, Tk::Op(o) if o == "->")) { let from = cl + ar + 1; let to = signature_colon(t, cl).unwrap_or(t.len().saturating_sub(1)); if to > from { returns = Some(text(&t[from..to])); } }
                    }
                }
                // body: lines after this one that are indented deeper
                let mut calls = std::collections::BTreeSet::new(); let mut cx = 1usize;
                let mut doc: Option<String> = None; let mut first_body = true;
                let mut flows: Vec<PFlow> = Vec::new();
                let mut tracked: std::collections::BTreeSet<String> = params.iter().map(|p| p.name.clone()).filter(|n| n != "self" && n != "cls").collect();
                let mut cond: Vec<usize> = Vec::new();
                let mut blocks: Vec<(String, usize, usize)> = Vec::new();
                let mut j = li + 1;
                while j < lines.len() && lines[j].indent > l.indent {
                    let bl = &lines[j];
                    // nested def / class lines are their own entries: skip their own tokens for this function's calls / complexity
                    let nested = matches!(bl.toks.first(), Some(Tk::Name(n)) if n == "def" || n == "class") || (matches!(bl.toks.first(), Some(Tk::Name(n)) if n == "async") && matches!(bl.toks.get(1), Some(Tk::Name(n)) if n == "def"));
                    if first_body { if let (Some(Tk::Str(s)), 1) = (bl.toks.first(), bl.toks.len()) { doc = Some(s.clone()); } first_body = false; }
                    if nested { let ni = bl.indent; j += 1; while j < lines.len() && lines[j].indent > ni { j += 1; } continue; }
                    scan_line(&bl.toks, &mut calls, &mut cx);
                    calls.extend(bl.fcalls.iter().cloned());
                    while matches!(cond.last(), Some(&c) if bl.indent <= c) { cond.pop(); }
                    scan_flow(bl, &mut tracked, !cond.is_empty(), &mut flows);
                    // 2026-12-16: a control-flow block, from the indentation the scanner already reads
                    {
                        let kind: Option<&str> = match bl.toks.first() {
                            Some(Tk::Name(n)) if n == "async" => match bl.toks.get(1) { Some(Tk::Name(m)) if m == "for" || m == "with" => Some(m.as_str()), _ => None },
                            Some(Tk::Name(n)) if matches!(n.as_str(), "if" | "elif" | "else" | "for" | "while" | "try" | "except" | "finally" | "with") => Some(n.as_str()),
                            Some(Tk::Name(n)) if n == "match" && bl.toks.len() > 2 && matches!(bl.toks.last(), Some(Tk::Op(o)) if o == ":") => Some("match"),
                            _ => None,
                        };
                        if let Some(kind) = kind {
                            let header = matches!(bl.toks.last(), Some(Tk::Op(o)) if o == ":");
                            let end = if header { let mut k = j + 1; while k < lines.len() && lines[k].indent > bl.indent { k += 1; } lines[k - 1].last_line.max(bl.last_line) } else { bl.last_line };
                            blocks.push((kind.to_string(), bl.line, end));
                        }
                    }
                    if matches!(bl.toks.first(), Some(Tk::Name(n)) if n == "if" || n == "elif" || n == "else") { cond.push(bl.indent); }
                    j += 1;
                }
                let decorators = std::mem::take(&mut pending_decorators);
                let idx = out.functions.len();
                out.functions.push(PFn { blocks, name: name.clone(), line: l.line, end_line: l.last_line, is_async, decorators, owner: owner(), params, returns, flows, calls: calls.into_iter().collect(), complexity: cx, has_doc: doc.is_some(), docstring: doc });
                stack.push(Open { indent: l.indent, is_fn: true, idx, name });
            }
            Some(Tk::Name(kw)) if kw == "class" => {
                let name = match t.get(1) { Some(Tk::Name(n)) => n.clone(), _ => continue };
                let mut bases = Vec::new();
                if let Some(op) = t.iter().position(|x| matches!(x, Tk::Op(o) if o == "(")) {
                    let (mut d, mut close) = (0i32, t.len());
                    for (j, x) in t.iter().enumerate().skip(op) { if let Tk::Op(o) = x { match o.as_str() { "(" | "[" | "{" => d += 1, ")" | "]" | "}" => { d -= 1; if d == 0 { close = j; break; } } _ => {} } } }
                    for part in split_commas(&t[op + 1..close.min(t.len())]) { if !part.iter().any(|x| matches!(x, Tk::Op(o) if o == "=")) { let s = text(&part); if !s.is_empty() { bases.push(s); } } }
                }
                let doc = match lines.get(li + 1) { Some(n) if n.indent > l.indent && n.toks.len() == 1 => if let Some(Tk::Str(s)) = n.toks.first() { Some(s.clone()) } else { None }, _ => None };
                let idx = out.classes.len();
                out.classes.push(PClass { name: name.clone(), line: l.line, end_line: l.last_line, bases, decorators: std::mem::take(&mut pending_decorators), owner: owner(), docstring: doc });
                stack.push(Open { indent: l.indent, is_fn: false, idx, name });
            }
            Some(Tk::Name(kw)) if kw == "import" => {
                pending_decorators.clear();
                for part in split_commas(&t[1..]) {
                    let as_at = part.iter().position(|x| matches!(x, Tk::Name(n) if n == "as"));
                    let (m, a) = match as_at { Some(p) => (&part[..p], part.get(p + 1).and_then(|x| if let Tk::Name(n) = x { Some(n.clone()) } else { None })), None => (&part[..], None) };
                    let module: String = m.iter().map(|x| match x { Tk::Name(n) => n.clone(), Tk::Op(o) => o.clone(), _ => String::new() }).collect();
                    out.imports.push(PImport { level: 0, module, names: vec![(String::new(), a)], line: l.line });
                }
            }
            Some(Tk::Name(kw)) if kw == "from" => {
                pending_decorators.clear();
                let imp = t.iter().position(|x| matches!(x, Tk::Name(n) if n == "import")).unwrap_or(t.len());
                let head = &t[1..imp.min(t.len())];
                // leading dots are the relative level; dots inside the module name stay part of it
                let dots = head.iter().take_while(|x| matches!(x, Tk::Op(o) if o == "." || o == "...")).count();
                let level = head[..dots].iter().map(|x| match x { Tk::Op(o) if o == "..." => 3, _ => 1 }).sum::<usize>();
                let module: String = head[dots..].iter().filter_map(|x| match x { Tk::Name(n) => Some(n.clone()), Tk::Op(o) => Some(o.clone()), _ => None }).collect();
                let mut names = Vec::new();
                let body: Vec<Tk> = t.get(imp + 1..).unwrap_or(&[]).iter().filter(|x| !matches!(x, Tk::Op(o) if o == "(" || o == ")")).cloned().collect();
                for part in split_commas(&body) {
                    let as_at = part.iter().position(|x| matches!(x, Tk::Name(n) if n == "as"));
                    let n = match part.first() { Some(Tk::Name(n)) => n.clone(), Some(Tk::Op(o)) if o == "*" => "*".to_string(), _ => continue };
                    let a = as_at.and_then(|p| part.get(p + 1)).and_then(|x| if let Tk::Name(n) = x { Some(n.clone()) } else { None });
                    names.push((n, a));
                }
                out.imports.push(PImport { level, module, names, line: l.line });
            }
            _ => { pending_decorators.clear(); }
        }
    }
    // close scopes still open at EOF
    while let Some(top) = stack.pop() {
        if top.is_fn { out.functions[top.idx].end_line = last_line_of_file.max(out.functions[top.idx].line); } else { out.classes[top.idx].end_line = last_line_of_file.max(out.classes[top.idx].line); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multiline_signature_decorator_docstring_and_nested() {
        let src = "import os, sys as s\nfrom ..pkg import a as b, c\n\nclass A(Base, metaclass=M):\n    \"\"\"doc\"\"\"\n    @staticmethod\n    async def f(self,\n                x: int = 3,\n                *args) -> dict:\n        \"\"\"def fake(): pass\"\"\"\n        if x and y:\n            g(x)\n        def inner():\n            h()\n        return [k(i) for i in x if i]\n\ndef top():\n    return 1\n";
        let r = parse_file(src);
        assert!(r.error.is_none(), "{:?}", r.error);
        let f = r.functions.iter().find(|f| f.name == "f").unwrap();
        assert!(f.is_async && f.has_doc && f.decorators == vec!["staticmethod".to_string()]);
        assert_eq!(f.owner.as_deref(), Some("A"));
        assert_eq!(f.params.len(), 3);
        assert_eq!(f.params[1].default.as_deref(), Some("0"));
        assert_eq!(f.returns.as_deref(), Some("dict"));
        assert!(f.calls.contains(&"g".to_string()) && f.calls.contains(&"k".to_string()) && !f.calls.contains(&"h".to_string()));
        assert!(r.functions.iter().any(|f| f.name == "inner" && f.owner.as_deref() == Some("A.f")));
        assert!(!r.functions.iter().any(|f| f.name == "fake"), "a def inside a docstring is not code");
        assert_eq!(r.classes[0].bases, vec!["Base".to_string()], "keyword arguments (metaclass=M) are not bases");
        assert_eq!(r.imports.len(), 3);
        assert_eq!(r.imports[2].level, 2, "imports: os, sys as s, then the relative from-import");
    }

    #[test]
    fn data_flow_kinds() {
        let src = "def f(a, b):\n    x = a\n    y = x + b\n    if y:\n        z = y\n    w = len(z)\n    y += 1\n    return w\n";
        let r = parse_file(src);
        let f = &r.functions[0];
        let has = |from: &str, to: &str, k: &str| f.flows.iter().any(|x| x.from == from && x.to == to && x.flow_type == k);
        assert!(has("a", "x", "PassThrough"));
        assert!(has("x", "y", "Transformation") && has("b", "y", "Transformation"));
        assert!(has("y", "z", "Conditional"));
        assert!(has("z", "w", "Transformation"), "an argument of a call is a source; the call name is not");
        assert!(has("y", "y", "Transformation"), "augmented assignment reads its own target");
        assert!(has("w", "<return>", "PassThrough"));
        assert!(!f.flows.iter().any(|x| x.from == "len"));
    }
}

#[cfg(test)]
mod identifier_tests {
    #[test]
    fn uses_skip_imports_members_strings_and_comments() {
        let ids = super::identifiers("from a import b\nimport c\n# b c\nx = b(c.b, \"b\")\n");
        assert_eq!(ids.iter().filter(|i| i.as_str() == "b").count(), 1);
        assert_eq!(ids.iter().filter(|i| i.as_str() == "c").count(), 1);
    }
}
