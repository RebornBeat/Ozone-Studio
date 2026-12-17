//! Native definitions for Java, Go and Kotlin, read from tokens (comments and strings are never code). Functions / methods with their first
//! line, end line, owner and called names; types; imports. Replaces the line patterns, which found no Java method, nothing in Kotlin and no
//! Go import. NOT done (stated): parameter types, data flow, generics resolution.

#[derive(Debug, Clone, PartialEq)]
enum K { Name(String), Str(String), P(char), Num }

#[derive(Debug, Clone)]
struct Tok { k: K, line: usize }

impl Tok {
    fn name(&self) -> Option<&str> { match &self.k { K::Name(n) => Some(n), _ => None } }
    fn is(&self, c: char) -> bool { self.k == K::P(c) }
}

#[derive(Debug, Clone, Default)]
pub struct Def { pub name: String, pub line: usize, pub end_line: usize, pub owner: Option<String>, pub calls: Vec<String>, pub params: Vec<String>, pub public: bool, pub complexity: usize,
    /// 2026-12-16: control-flow blocks in the body as (kind, first line, last line), filled by `parse` from the body range below
    pub blocks: Vec<(String, usize, usize)>,
    /// token indices of the body: its `{` (or a Kotlin expression body's `=`) and its last token; None for a function with no body
    pub body: Option<(usize, usize)> }
#[derive(Debug, Clone, Default)]
pub struct Type { pub name: String, pub kind: String, pub line: usize, pub end_line: usize }
#[derive(Debug, Clone, Default)]
pub struct File { pub functions: Vec<Def>, pub types: Vec<Type>, pub imports: Vec<(String, Option<String>, usize)> }

/// `kotlin`: block comments nest and `"""` is a raw string. `go`: back-quoted raw strings.
fn lex(src: &str, lang: &str) -> Vec<Tok> {
    let c: Vec<char> = src.chars().collect();
    let (mut i, mut line, mut out) = (0usize, 1usize, Vec::new());
    let at = |i: usize| c.get(i).copied().unwrap_or('\0');
    while i < c.len() {
        let ch = c[i];
        if ch == '\n' { line += 1; i += 1; continue; }
        if ch == '/' && at(i + 1) == '/' { while i < c.len() && c[i] != '\n' { i += 1; } continue; }
        if ch == '/' && at(i + 1) == '*' {
            let mut depth = 1;
            i += 2;
            while i < c.len() && depth > 0 {
                if c[i] == '*' && at(i + 1) == '/' { depth -= 1; i += 2; }
                else if lang == "kotlin" && c[i] == '/' && at(i + 1) == '*' { depth += 1; i += 2; }
                else { if c[i] == '\n' { line += 1; } i += 1; }
            }
            continue;
        }
        if ch == '"' && at(i + 1) == '"' && at(i + 2) == '"' {
            let start = line; i += 3; let mut s = String::new();
            while i < c.len() && !(c[i] == '"' && at(i + 1) == '"' && at(i + 2) == '"' && at(i + 3) != '"') { if c[i] == '\n' { line += 1; } s.push(c[i]); i += 1; }
            i += 3; out.push(Tok { k: K::Str(s), line: start }); continue;
        }
        if ch == '`' && lang == "go" {
            let start = line; i += 1; let mut s = String::new();
            while i < c.len() && c[i] != '`' { if c[i] == '\n' { line += 1; } s.push(c[i]); i += 1; }
            i += 1; out.push(Tok { k: K::Str(s), line: start }); continue;
        }
        if ch == '`' {   // Kotlin back-quoted identifier
            i += 1; let mut s = String::new();
            while i < c.len() && c[i] != '`' && c[i] != '\n' { s.push(c[i]); i += 1; }
            i += 1; out.push(Tok { k: K::Name(s), line }); continue;
        }
        if ch == '"' || ch == '\'' {
            i += 1; let mut s = String::new(); let mut braces = 0;
            // a Kotlin template `${ … "x" … }` may hold quotes of its own
            while i < c.len() && c[i] != '\n' && (c[i] != ch || braces > 0) {
                if c[i] == '\\' { s.push(c[i]); i += 1; }
                else if lang == "kotlin" && c[i] == '$' && at(i + 1) == '{' { braces += 1; s.push(c[i]); i += 1; }
                else if c[i] == '}' && braces > 0 { braces -= 1; }
                if i < c.len() { s.push(c[i]); i += 1; }
            }
            i += 1; out.push(Tok { k: K::Str(s), line }); continue;
        }
        if ch.is_alphabetic() || ch == '_' || ch == '$' {
            let mut s = String::new();
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_' || c[i] == '$') { s.push(c[i]); i += 1; }
            out.push(Tok { k: K::Name(s), line }); continue;
        }
        if ch.is_ascii_digit() {
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_' || (c[i] == '.' && at(i + 1).is_ascii_digit())) { i += 1; }
            out.push(Tok { k: K::Num, line }); continue;
        }
        if !ch.is_whitespace() { out.push(Tok { k: K::P(ch), line }); }
        i += 1;
    }
    out
}

/// Index of the bracket closing the one at `i` (the last token when unbalanced).
fn close_of(t: &[Tok], i: usize) -> usize {
    let (o, c) = match t.get(i).map(|x| &x.k) { Some(K::P('(')) => ('(', ')'), Some(K::P('{')) => ('{', '}'), Some(K::P('[')) => ('[', ']'), Some(K::P('<')) => ('<', '>'), _ => return i };
    let mut d = 0i32;
    for j in i..t.len() {
        if t[j].is(o) { d += 1; } else if t[j].is(c) && !(c == '>' && j > 0 && t[j - 1].is('-')) { d -= 1; if d == 0 { return j; } }
    }
    t.len().saturating_sub(1)
}

const NOT_CALLS: &[&str] = &["if", "for", "while", "switch", "catch", "synchronized", "return", "when", "func", "fun", "select", "go", "defer", "throw", "new", "else", "do", "try", "constructor", "init", "super", "this"];

fn calls_in(t: &[Tok], from: usize, to: usize) -> Vec<String> {
    let mut out = std::collections::BTreeSet::new();
    for k in from..to.min(t.len()) {
        let Some(n) = t[k].name() else { continue };
        if NOT_CALLS.contains(&n) { continue; }
        // `name(`, `name<T>(`, and Kotlin / Go trailing lambdas `list.map {`
        let mut j = k + 1;
        if t.get(j).is_some_and(|x| x.is('<')) { let e = close_of(t, j); if e - j < 12 && t.get(e + 1).is_some_and(|x| x.is('(')) { j = e + 1; } }
        let member = k > 0 && t[k - 1].is('.');
        if t.get(j).is_some_and(|x| x.is('(')) || (member && t.get(j).is_some_and(|x| x.is('{'))) { out.insert(n.to_string()); }
    }
    out.into_iter().collect()
}

/// Cyclomatic complexity of a body: 1 + each `if` / `for` / `while` / `case` / `catch` and each `&&` / `||`; Kotlin `when` counts its `->` arms.
fn complexity_of(t: &[Tok], from: usize, to: usize, lang: &str) -> usize {
    let mut n = 1;
    for k in from..to.min(t.len()) {
        if matches!(t[k].name(), Some("if" | "for" | "while" | "case" | "catch")) { n += 1; }
        let next = t.get(k + 1);
        if (t[k].is('&') && next.is_some_and(|x| x.is('&'))) || (t[k].is('|') && next.is_some_and(|x| x.is('|'))) { n += 1; }
        if lang == "kotlin" && t[k].is('-') && next.is_some_and(|x| x.is('>')) && !(k > 0 && t[k - 1].is(')')) { n += 1; }
    }
    n
}

fn parameter_names(t: &[Tok], open: usize, lang: &str) -> Vec<String> {
    let close = close_of(t, open);
    let (mut out, mut part, mut d) = (Vec::new(), Vec::new(), 0i32);
    for k in open + 1..=close {
        let x = &t[k];
        if d == 0 && (x.is(',') || k == close) {
            // Java writes the type first (the name is last); Go and Kotlin write the name first
            let names: Vec<&str> = if lang == "java" { part.iter().rev().filter_map(|&i: &usize| t[i].name()).take(1).collect() }
                else { part.iter().filter_map(|&i: &usize| t[i].name()).filter(|n| !["val", "var", "vararg", "private", "override"].contains(n)).take(1).collect() };
            out.extend(names.into_iter().map(String::from));
            part.clear();
            continue;
        }
        if x.is('(') || x.is('<') || x.is('[') || x.is('{') { d += 1; } else if x.is(')') || (x.is('>') && !t[k - 1].is('-')) || x.is(']') || x.is('}') { d -= 1; }
        if d == 0 { part.push(k); }
    }
    out
}

/// Java / Kotlin: the dotted path after `import` (with `static`, `.*` and Kotlin's `as`).
fn dotted(t: &[Tok], mut i: usize) -> (String, Option<String>, usize) {
    let line = t.get(i).map(|x| x.line).unwrap_or(0);
    let mut path = String::new();
    while let Some(x) = t.get(i) {
        if x.line != line { break; }
        match &x.k {
            K::Name(n) if n == "static" && path.is_empty() => {}
            K::Name(n) if n == "as" => return (path, t.get(i + 1).and_then(|x| x.name()).map(String::from), i + 2),
            K::Name(n) if path.is_empty() || path.ends_with('.') => path.push_str(n),
            K::P('.') => path.push('.'),
            K::P('*') => path.push('*'),
            _ => break,
        }
        i += 1;
    }
    (path, None, i)
}

/// Go: is the `{` at `j` the start of a composite literal in a statement header (`[]int{1, 2}`, `map[string]int{…}`, `struct{}{}`) and so not the construct's body? A `{` after `]` directly is an index
/// (`if ok[i] {`), not a literal. Go requires parentheses around any other composite literal in a header, and those are stepped over whole.
fn go_literal_brace(t: &[Tok], j: usize) -> bool {
    if j == 0 { return false; }
    if matches!(t[j - 1].name(), Some("struct" | "interface")) { return true; }
    if t[j - 1].is('}') {
        // a `{` right after a `}`: the literal braces of `struct{…}{…}`, but NOT the body of `for … range []int{1, 2} {` (the `}` there closes a literal, and the `{` is the construct's body).
        // It is a literal only when that `}` closes a `struct` / `interface` TYPE body.
        let mut d = 0i32;
        let mut s = j - 1;
        loop {
            if t[s].is('}') { d += 1; } else if t[s].is('{') { d -= 1; if d == 0 { break; } }
            if s == 0 { return false; }
            s -= 1;
        }
        return s > 0 && matches!(t[s - 1].name(), Some("struct" | "interface"));
    }
    if t[j - 1].name().is_none() || j < 2 || !t[j - 2].is(']') { return false; }
    // `… ] Type {`: the `[` that opens this `]`
    let mut d = 0i32;
    let mut s = j - 2;
    loop {
        if t[s].is(']') { d += 1; } else if t[s].is('[') { d -= 1; if d == 0 { break; } }
        if s == 0 { return false; }
        s -= 1;
    }
    let empty_or_length = t.get(s + 1).is_some_and(|x| x.is(']')) || (matches!(t.get(s + 1).map(|x| &x.k), Some(K::Num)) && t.get(s + 2).is_some_and(|x| x.is(']')));
    empty_or_length || (s > 0 && t[s - 1].name() == Some("map"))
}

/// 2026-12-16: the CONTROL-FLOW BLOCKS inside a function body, from the tokens (strings and comments are never tokens of their own). `from` is the body's `{` (a Kotlin expression body's `=`), `to` its last token.
/// A block is a control construct and its body: the header line to the line of the matching `}`; a body with no braces is its own header line only. Java: `if` / `else if` / `else` / `for` / `while` / `do` / `switch` /
/// `try` / `catch` / `finally`; Kotlin: the same with `when` for `switch`; Go: `if` / `else if` / `else` / `for` / `switch` / `select`. The cases of a `switch` / `select` and the arms of a `when` are not blocks, and the
/// `while (…)` closing a `do { … }` belongs to the `do`. `nested` bodies (definitions of their own) are skipped; closures and lambdas have none of their own, so their blocks belong to the function holding them.
fn blocks_in(t: &[Tok], from: usize, to: usize, nested: &[(usize, usize)], lang: &str) -> Vec<(String, usize, usize)> {
    let to = to.min(t.len().saturating_sub(1));
    let kinds: &[&str] = match lang { "go" => &["if", "for", "switch", "select"], "kotlin" => &["if", "for", "while", "when", "catch"], _ => &["if", "for", "while", "switch", "catch"] };
    let name = |i: usize| t.get(i).and_then(|x| x.name());
    let is = |i: usize, c: char| t.get(i).is_some_and(|x| x.is(c));
    // the line a body starting at `b` ends on (its matching `}`), or the header line when it has no braces
    let body_end = |b: usize, header_line: usize| -> usize { if is(b, '{') { t[close_of(t, b).min(t.len() - 1)].line } else { header_line } };
    // where the body of the construct whose keyword is at `kw` begins
    let body_start = |kw: usize| -> Option<usize> {
        if lang == "go" {
            let mut j = kw + 1;
            while j <= to {
                if is(j, '(') || is(j, '[') { j = close_of(t, j) + 1; continue; }
                if is(j, '{') { if go_literal_brace(t, j) { j = close_of(t, j) + 1; continue; } return Some(j); }
                if is(j, '}') { return None; }
                j += 1;
            }
            None
        } else if is(kw + 1, '(') { Some(close_of(t, kw + 1) + 1) } else { Some(kw + 1) }
    };
    let mut out: Vec<(String, usize, usize)> = Vec::new();
    let mut do_whiles: Vec<usize> = Vec::new();
    let mut k = from + 1;
    while k <= to {
        if let Some(&(_, e)) = nested.iter().find(|(b, e)| *b <= k && k <= *e) { k = e + 1; continue; }
        let Some(kw) = name(k) else { k += 1; continue };
        if is(k - 1, '.') { k += 1; continue; }
        let line = t[k].line;
        match kw {
            "if" | "for" | "while" | "switch" | "select" | "when" | "catch" if kinds.contains(&kw) => {
                if kw == "while" && do_whiles.contains(&k) { k += 1; continue; }
                if let Some(b) = body_start(k) { out.push((kw.to_string(), line, body_end(b, line))); }
            }
            "else" => {
                if lang == "kotlin" && is(k + 1, '-') && is(k + 2, '>') { k += 1; continue; }   // `else ->` is the last arm of a `when`
                if name(k + 1) == Some("if") {
                    if let Some(b) = body_start(k + 1) { out.push(("else if".to_string(), line, body_end(b, line))); }
                    k += 2; continue;
                }
                out.push(("else".to_string(), line, body_end(k + 1, line)));
            }
            "do" if lang != "go" => {
                out.push(("do".to_string(), line, body_end(k + 1, line)));
                if is(k + 1, '{') { let c = close_of(t, k + 1); if name(c + 1) == Some("while") { do_whiles.push(c + 1); } }
            }
            "try" | "finally" if lang != "go" => {
                let b = if kw == "try" && is(k + 1, '(') { close_of(t, k + 1) + 1 } else { k + 1 };   // try-with-resources
                if is(b, '{') { out.push((kw.to_string(), line, body_end(b, line))); }
            }
            _ => {}
        }
        k += 1;
    }
    out
}

pub fn parse(src: &str, lang: &str) -> File {
    let t = lex(src, lang);
    let mut out = File::default();
    match lang { "go" => go(&t, &mut out), "kotlin" => kotlin(&t, &mut out), _ => java(&t, &mut out) }
    // control-flow blocks, once every definition (and so every nested one) is known: a nested definition's blocks are its own, not its holder's
    let ranges: Vec<(usize, usize)> = out.functions.iter().filter_map(|f| f.body).collect();
    for f in out.functions.iter_mut() {
        if let Some((b, e)) = f.body {
            let nested: Vec<(usize, usize)> = ranges.iter().copied().filter(|(b2, e2)| *b2 > b && *e2 < e).collect();
            f.blocks = blocks_in(&t, b, e, &nested, lang);
        }
    }
    out.functions.sort_by_key(|f| f.line);
    out.types.sort_by_key(|x| x.line);
    out
}

fn go(t: &[Tok], out: &mut File) {
    let name = |i: usize| t.get(i).and_then(|x| x.name());
    let is = |i: usize, c: char| t.get(i).is_some_and(|x| x.is(c));
    let mut i = 0;
    while i < t.len() {
        match name(i) {
            Some("import") => {
                let (mut j, end) = if is(i + 1, '(') { (i + 2, close_of(t, i + 1)) } else { (i + 1, (i + 3).min(t.len())) };
                let mut alias = None;
                while j < end {
                    match &t[j].k {
                        K::Str(s) => { out.imports.push((s.clone(), alias.take(), t[j].line)); if !is(i + 1, '(') { break; } }
                        K::Name(n) => alias = Some(n.clone()),
                        K::P(c @ ('.' | '_')) => alias = Some(c.to_string()),
                        _ => {}
                    }
                    j += 1;
                }
                i = j + 1;
                continue;
            }
            Some("func") => {
                let mut j = i + 1;
                let mut owner = None;
                if is(j, '(') { let e = close_of(t, j); owner = t[j..e].iter().filter_map(|x| x.name()).last().map(String::from); j = e + 1; }
                let Some(n) = name(j) else { i += 1; continue };   // a function literal has no name
                let mut open = j + 1;
                if is(open, '[') { open = close_of(t, open) + 1; }
                if !is(open, '(') { i += 1; continue; }
                // the body is the first `{` after the signature; a `{` of `interface{}` / `struct{}` in the result type is stepped over
                let mut b = close_of(t, open) + 1;
                let sig_line = t[close_of(t, open)].line;
                let mut body = None;
                while b < t.len() {
                    if is(b, '(') || is(b, '[') { b = close_of(t, b) + 1; continue; }
                    if is(b, '{') { if matches!(name(b - 1), Some("interface" | "struct")) { b = close_of(t, b) + 1; continue; } body = Some(b); break; }
                    if t[b].line != sig_line { break; }
                    b += 1;
                }
                let end = body.map(|b| close_of(t, b));
                out.functions.push(Def { name: n.to_string(), line: t[i].line, end_line: end.map(|e| t[e].line).unwrap_or(sig_line), owner,
                    calls: end.map(|e| calls_in(t, body.unwrap_or(e), e)).unwrap_or_default(), params: parameter_names(t, open, "go"), public: n.starts_with(char::is_uppercase), complexity: end.map(|e| complexity_of(t, body.unwrap_or(e), e, "go")).unwrap_or(1), blocks: Vec::new(), body: body.zip(end) });
                i = end.unwrap_or(b) + 1;
                continue;
            }
            Some("type") => {
                let specs: Vec<usize> = if is(i + 1, '(') {
                    let end = close_of(t, i + 1);
                    let (mut v, mut j) = (Vec::new(), i + 2);
                    while j < end {
                        v.push(j);
                        let line = t[j].line;
                        while j < end && t[j].line == line { if is(j, '{') { j = close_of(t, j); } j += 1; }
                    }
                    v
                } else { vec![i + 1] };
                for s in specs {
                    let Some(n) = name(s) else { continue };
                    let mut k = s + 1;
                    if is(k, '[') && !is(k + 1, ']') { k = close_of(t, k) + 1; }
                    if is(k, '=') { k += 1; }
                    let kind = match name(k) { Some(x @ ("struct" | "interface")) => x.to_string(), _ => "type".to_string() };
                    let end = if is(k + 1, '{') { close_of(t, k + 1) } else { k };
                    out.types.push(Type { name: n.to_string(), kind, line: t[s].line, end_line: t.get(end).map(|x| x.line).unwrap_or(t[s].line) });
                }
            }
            _ => {}
        }
        i += 1;
    }
}

fn kotlin(t: &[Tok], out: &mut File) {
    let name = |i: usize| t.get(i).and_then(|x| x.name());
    let is = |i: usize, c: char| t.get(i).is_some_and(|x| x.is(c));
    // types first: their brace ranges give each function its owner
    let mut ranges: Vec<(String, usize, usize)> = Vec::new();
    for i in 0..t.len() {
        let Some(kw @ ("class" | "interface" | "object")) = name(i) else { continue };
        if i > 0 && (is(i - 1, ':') || is(i - 1, '.')) { continue; }   // `Foo::class`
        if kw == "interface" && i > 0 && name(i - 1) == Some("fun") { /* `fun interface` is a type */ }
        let n = match name(i + 1) { Some(n) => n.to_string(), None if kw == "object" && i > 0 && name(i - 1) == Some("companion") => "Companion".to_string(), None => continue };
        // the body `{` if the header has one before the next declaration
        let mut j = i + 1;
        let mut body = None;
        while j < t.len() {
            if is(j, '(') || is(j, '<') { j = close_of(t, j) + 1; continue; }
            if is(j, '{') { body = Some(j); break; }
            if is(j, '}') || matches!(name(j), Some("fun" | "val" | "var" | "class" | "interface" | "object" | "import")) && j > i + 1 { break; }
            j += 1;
        }
        let end = body.map(|b| close_of(t, b));
        out.types.push(Type { name: n.clone(), kind: kw.to_string(), line: t[i].line, end_line: end.map(|e| t[e].line).unwrap_or(t[i].line) });
        if let (Some(b), Some(e)) = (body, end) { ranges.push((n, b, e)); }
    }
    let mut i = 0;
    while i < t.len() {
        if name(i) == Some("import") { let (path, alias, next) = dotted(t, i + 1); if !path.is_empty() { out.imports.push((path, alias, t[i].line)); } i = next.max(i + 1); continue; }
        if name(i) != Some("fun") || name(i + 1) == Some("interface") { i += 1; continue; }
        // `fun <T> Receiver<T>.name(` — the name is the last identifier before the parameter list
        let mut j = i + 1;
        if is(j, '<') { j = close_of(t, j) + 1; }
        let mut found = None;
        while j < t.len() {
            if is(j, '<') { j = close_of(t, j) + 1; continue; }
            if is(j, '(') {
                // a function-type receiver `(() -> Unit).name(` closes before a `.`
                let e = close_of(t, j);
                if is(e + 1, '.') || (is(e + 1, '?') && is(e + 2, '.')) { j = e + 1; continue; }
                break;
            }
            if let Some(n) = name(j) { found = Some(n.to_string()); }
            if is(j, '{') || is(j, '=') { break; }
            j += 1;
        }
        let (Some(n), true) = (found, is(j, '(')) else { i += 1; continue };
        let params = parameter_names(t, j, "kotlin");
        let mut b = close_of(t, j) + 1;
        let header_line = t[close_of(t, j)].line;
        let (mut from, mut to) = (None, None);
        while b < t.len() {
            if is(b, '(') || is(b, '<') { b = close_of(t, b) + 1; continue; }
            if is(b, '{') { let e = close_of(t, b); from = Some(b); to = Some(e); break; }
            if is(b, '=') {   // expression body: it runs to the next declaration at this depth
                let mut e = b + 1;
                while e < t.len() {
                    if is(e, '(') || is(e, '{') || is(e, '[') { e = close_of(t, e) + 1; continue; }
                    if is(e, '}') || (t[e].line != t[e - 1].line && !is(e, '.') && !is(e, '?') && !is(e - 1, '=') && !is(e - 1, '.')) { break; }
                    e += 1;
                }
                from = Some(b); to = Some(e.saturating_sub(1).max(b)); break;
            }
            if is(b, '}') || matches!(name(b), Some("fun" | "val" | "var" | "class" | "object" | "interface")) { break; }
            b += 1;
        }
        let owner = ranges.iter().filter(|(_, a, z)| *a < i && i < *z).min_by_key(|(_, a, z)| z - a).map(|r| r.0.clone());
        let private = (i.saturating_sub(4)..i).any(|k| name(k) == Some("private"));
        out.functions.push(Def { name: n, line: t[i].line, end_line: to.map(|e| t[e].line).unwrap_or(header_line), owner,
            calls: match (from, to) { (Some(a), Some(z)) => calls_in(t, a, z + 1), _ => Vec::new() }, params, public: !private, complexity: match (from, to) { (Some(a), Some(z)) => complexity_of(t, a, z + 1, "kotlin"), _ => 1 }, blocks: Vec::new(), body: from.zip(to) });
        i = j;
    }
}

/// Java: a method is `name(…)` written directly in a type body (not after `.`, `=`, `new` or `@`) and followed by a body, `throws`, `;` or `default`.
fn java(t: &[Tok], out: &mut File) {
    let mut i = 0;
    while i < t.len() {
        match t[i].name() {
            Some("import") => { let (path, _, next) = dotted(t, i + 1); if !path.is_empty() { out.imports.push((path, None, t[i].line)); } i = next.max(i + 1); }
            Some(kw @ ("class" | "interface" | "enum" | "record")) if !(i > 0 && t[i - 1].is('.')) && t.get(i + 1).and_then(|x| x.name()).is_some() => i = java_type(t, i, kw, out),
            _ => i += 1,
        }
    }
}

fn java_type(t: &[Tok], i: usize, kw: &str, out: &mut File) -> usize {
    let n = t[i + 1].name().unwrap_or_default().to_string();
    let mut b = i + 2;
    while b < t.len() && !t[b].is('{') { if t[b].is('(') || t[b].is('<') { b = close_of(t, b); } b += 1; }
    if b >= t.len() { return i + 1; }
    let end = close_of(t, b);
    out.types.push(Type { name: n.clone(), kind: kw.to_string(), line: t[i].line, end_line: t[end].line });
    java_body(t, b, end, &n, kw == "enum", out);
    end + 1
}

fn java_body(t: &[Tok], open: usize, end: usize, owner: &str, is_enum: bool, out: &mut File) {
    let name = |i: usize| t.get(i).and_then(|x| x.name());
    let is = |i: usize, c: char| t.get(i).is_some_and(|x| x.is(c));
    let mut k = open + 1;
    if is_enum {   // the constants, up to the first `;`, may carry arguments and bodies
        while k < end && !is(k, ';') {
            if is(k, '(') { k = close_of(t, k) + 1; continue; }
            if is(k, '{') { let e = close_of(t, k); java_body(t, k, e, owner, false, out); k = e + 1; continue; }
            k += 1;
        }
    }
    let mut member = k;          // where the current member starts
    let mut assigned = false;    // inside a field initialiser
    while k < end {
        if let Some(kw @ ("class" | "interface" | "enum" | "record")) = name(k) {
            if !is(k - 1, '.') && name(k + 1).is_some() { k = java_type(t, k, kw, out); member = k; assigned = false; continue; }
        }
        if is(k, '@') {
            k += 2;
            while is(k, '.') { k += 2; }   // a dotted annotation name
            if is(k, '(') { k = close_of(t, k) + 1; }
            continue;
        }
        if is(k, '=') { assigned = true; k += 1; continue; }
        if is(k, ';') { k += 1; member = k; assigned = false; continue; }
        if is(k, '<') && !assigned { k = close_of(t, k) + 1; continue; }
        if is(k, '{') {   // an initialiser block, or an anonymous class / lambda in a field initialiser
            let e = close_of(t, k);
            if assigned && is(k - 1, ')') { java_body(t, k, e, owner, false, out); }
            k = e + 1; if !assigned { member = k; } continue;
        }
        if assigned { if is(k, '(') { k = close_of(t, k) + 1; } else { k += 1; } continue; }
        // a compact record constructor has no parameter list and is not a `name(`
        if let Some(n) = name(k) {
            if is(k + 1, '(') && !is(k - 1, '.') && name(k - 1) != Some("new") {
                let close = close_of(t, k + 1);
                let mut b = close + 1;
                while is(b, '[') || is(b, ']') { b += 1; }
                if name(b) == Some("throws") { while b < end && !is(b, '{') && !is(b, ';') { b += 1; } }
                if name(b) == Some("default") { while b < end && !is(b, ';') { b += 1; } }
                if is(b, '{') || is(b, ';') {
                    let last = if is(b, '{') { close_of(t, b) } else { b };
                    let public = (member..k).any(|j| name(j) == Some("public"));
                    out.functions.push(Def { name: n.to_string(), line: t[k].line, end_line: t[last].line, owner: Some(owner.to_string()),
                        calls: if is(b, '{') { calls_in(t, b, last) } else { Vec::new() }, params: parameter_names(t, k + 1, "java"), public, complexity: if is(b, '{') { complexity_of(t, b, last, "java") } else { 1 }, blocks: Vec::new(), body: if is(b, '{') { Some((b, last)) } else { None } });
                    // methods of anonymous and local classes inside this body
                    if is(b, '{') { java_inner(t, b, last, out); }
                    k = last + 1; member = k; continue;
                }
                k = close + 1; continue;
            }
        }
        k += 1;
    }
}

/// Anonymous (`new X(…) { … }`) and local classes written inside a method body.
fn java_inner(t: &[Tok], open: usize, end: usize, out: &mut File) {
    let mut k = open + 1;
    while k < end {
        if let Some(kw @ ("class" | "interface" | "enum" | "record")) = t[k].name() {
            if !t[k - 1].is('.') && t.get(k + 1).and_then(|x| x.name()).is_some() && t.get(k + 2).is_some_and(|x| x.is('{') || x.is('(') || x.is('<') || matches!(x.name(), Some("extends" | "implements"))) { k = java_type(t, k, kw, out); continue; }
        }
        if t[k].name() == Some("new") {
            let mut j = k + 1;
            while j < end && !t[j].is('(') && !t[j].is('[') && !t[j].is(';') { if t[j].is('<') { j = close_of(t, j); } j += 1; }
            if j < end && t[j].is('(') {
                let c = close_of(t, j);
                if t.get(c + 1).is_some_and(|x| x.is('{')) {
                    let e = close_of(t, c + 1);
                    let owner = t[k + 1].name().unwrap_or("anonymous").to_string();
                    java_body(t, c + 1, e, &owner, false, out);
                    k = e + 1; continue;
                }
            }
        }
        k += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn names(f: &File) -> Vec<&str> { f.functions.iter().map(|d| d.name.as_str()).collect() }

    #[test]
    fn java_methods_not_calls() {
        assert_eq!(names(&parse("class B { @a.b.Opt(x = Y.class) public int f() { return 1; } int g() { return 2; } }", "java")), ["f", "g"]);
        let f = parse("import static a.B.c;\nclass A<T> {\n  private int x = foo(1) + bar();\n  A() { super(); }\n  @Override\n  public <R> R map(int a, String[] b) throws E { run(new Thread() { public void run() { go(); } }); return null; }\n  abstract void z();\n  enum E { X(1), Y(2); E(int v) {} }\n}\n", "java");
        assert_eq!(names(&f), ["A", "map", "run", "z", "E"]);
        assert_eq!(f.imports[0].0, "a.B.c");
        assert!(f.functions[1].calls.contains(&"run".to_string()));
        assert_eq!(f.functions[1].params, ["a", "b"]);
    }

    #[test]
    fn go_funcs_types_imports() {
        let f = parse("package p\nimport (\n \"fmt\"\n x \"os\"\n)\ntype (\n A struct { f func() }\n B interface { M() }\n)\nfunc (a *A) Run(n int) (interface{}, error) { fmt.Println(x.Args); return nil, nil }\nfunc g[T any](v T) {}\n", "go");
        assert_eq!(names(&f), ["Run", "g"]);
        assert_eq!(f.functions[0].owner.as_deref(), Some("A"));
        assert_eq!(f.imports.iter().map(|i| i.0.as_str()).collect::<Vec<_>>(), ["fmt", "os"]);
        assert_eq!(f.types.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["A", "B"]);
    }

    #[test]
    fn kotlin_funs() {
        let f = parse("import a.b.C as D\n/* /* nested */ fun no() */\nclass K(val a: Int) {\n  private fun <T> List<T>.pick(i: Int = 0): T = get(i)\n  fun run() { listOf(1).map { it }; println(\"fun fake() ${x(\"y\")}\") }\n}\n", "kotlin");
        assert_eq!(names(&f), ["pick", "run"]);
        assert_eq!(f.functions[0].owner.as_deref(), Some("K"));
        assert_eq!(f.imports[0], ("a.b.C".to_string(), Some("D".to_string()), 1));
        assert!(f.functions[1].calls.contains(&"map".to_string()));
    }
}


#[cfg(test)]
mod block_tests {
    use super::*;
    fn blocks(src: &str, lang: &str, func: &str) -> Vec<(String, usize, usize)> {
        parse(src, lang).functions.into_iter().find(|f| f.name == func).unwrap_or_else(|| panic!("no function {func}")).blocks
    }
    fn b(k: &str, a: usize, z: usize) -> (String, usize, usize) { (k.to_string(), a, z) }

    #[test]
    fn java_nested_chains_switch_try_do_and_text_that_only_looks_like_code() {
        let src = "class A {\n  void m(int[] xs) {\n    for (int x : xs) {\n      if (x > 1) {\n        g(x);\n      } else if (x < 0) {\n        h();\n      } else {\n        k();\n      }\n    }\n    switch (n) {\n      case 1: a(); break;\n      default: b();\n    }\n    try {\n      w();\n    } catch (Exception e) {\n      z();\n    } finally {\n      y();\n    }\n    String s = \"if (a) { b }\"; // while (c) { }\n    if (ok) go();\n    do {\n      q();\n    } while (r);\n  }\n}\n";
        assert_eq!(blocks(src, "java", "m"), vec![b("for", 3, 11), b("if", 4, 6), b("else if", 6, 8), b("else", 8, 10), b("switch", 12, 15), b("try", 16, 18), b("catch", 18, 20), b("finally", 20, 22), b("if", 24, 24), b("do", 25, 27)]);
    }
    #[test]
    fn java_try_with_resources_and_an_anonymous_class_method_keeps_its_own_blocks() {
        let src = "class A {\n  void m() {\n    try (var r = open()) {\n      use(r);\n    }\n    Runnable q = new Runnable() {\n      public void run() {\n        if (x) { y(); }\n      }\n    };\n  }\n}\n";
        assert_eq!(blocks(src, "java", "m"), vec![b("try", 3, 5)]);
        assert_eq!(blocks(src, "java", "run"), vec![b("if", 8, 8)]);
    }
    #[test]
    fn go_for_range_literal_if_else_switch_select_and_an_indexed_condition() {
        let src = "package p\nfunc f(xs []int) {\n\tfor _, x := range []int{1, 2} {\n\t\tif x > 1 {\n\t\t\tg()\n\t\t} else {\n\t\t\th()\n\t\t}\n\t}\n\tswitch v := y.(type) {\n\tcase int:\n\t\ta()\n\t}\n\tselect {\n\tcase <-c:\n\t}\n\tif ok[0] { z() }\n}\n";
        assert_eq!(blocks(src, "go", "f"), vec![b("for", 3, 9), b("if", 4, 6), b("else", 6, 8), b("switch", 10, 13), b("select", 14, 16), b("if", 17, 17)]);
    }
    #[test]
    fn go_else_if_chain_and_a_closure_belongs_to_its_function() {
        let src = "package p\nfunc g(a int) {\n\tif a == 1 {\n\t\tx()\n\t} else if a == 2 {\n\t\ty()\n\t}\n\tgo func() {\n\t\tfor {\n\t\t\tz()\n\t\t}\n\t}()\n}\n";
        assert_eq!(blocks(src, "go", "g"), vec![b("if", 3, 5), b("else if", 5, 7), b("for", 9, 11)]);
    }
    #[test]
    fn kotlin_when_arms_and_else_arm_are_not_blocks_but_if_else_try_catch_are() {
        let src = "class K {\n    fun m(xs: List<Int>): Int {\n        for (x in xs) {\n            if (x > 1) {\n                g(x)\n            } else {\n                h()\n            }\n        }\n        val r = when (n) {\n            1 -> a()\n            else -> b()\n        }\n        try {\n            w()\n        } catch (e: Exception) {\n            z()\n        }\n        return r\n    }\n}\n";
        assert_eq!(blocks(src, "kotlin", "m"), vec![b("for", 3, 9), b("if", 4, 6), b("else", 6, 8), b("when", 10, 13), b("try", 14, 16), b("catch", 16, 18)]);
    }
    #[test]
    fn kotlin_expression_body_with_a_braceless_if_is_a_header_line() {
        let src = "fun pick(a: Int) = if (a > 0) 1 else 2\n";
        assert_eq!(blocks(src, "kotlin", "pick"), vec![b("if", 1, 1), b("else", 1, 1)]);
    }
    #[test]
    fn go_a_composite_literal_in_a_header_is_not_the_body_even_when_a_brace_follows_its_closing_brace() {
        let src = "package p\nfunc f() {\n\tfor _, p := range []point{{1, 2}} {\n\t\tg(p)\n\t}\n\tvar e = struct{}{}\n\tif e == (struct{}{}) {\n\t\th()\n\t}\n}\n";
        assert_eq!(blocks(src, "go", "f"), vec![b("for", 3, 5), b("if", 7, 9)]);
    }
    #[test]
    fn go_keywords_in_strings_raw_strings_runes_and_comments_are_no_blocks() {
        let src = "package p\nfunc s() {\n\tx := \"if a { b }\"\n\ty := `for { }`\n\tr := '{'\n\t// if z { w }\n\tif x != \"\" {\n\t\tz()\n\t}\n}\n";
        assert_eq!(blocks(src, "go", "s"), vec![b("if", 7, 9)]);
    }
    #[test]
    fn kotlin_keywords_in_strings_templates_and_comments_are_no_blocks() {
        let src = "class K {\n    fun s(): Int {\n        val a = \"if (x) { y }\"\n        // while (z) { }\n        val b = \"${if (q) 1 else 2}\"\n        if (a.isEmpty()) {\n            return 1\n        }\n        return 2\n    }\n}\n";
        assert_eq!(blocks(src, "kotlin", "s"), vec![b("if", 6, 8)]);
    }
    #[test]
    fn a_function_with_no_body_has_no_blocks() {
        let src = "interface I {\n  void m();\n}\n";
        assert_eq!(blocks(src, "java", "m"), Vec::<(String, usize, usize)>::new());
    }
}
