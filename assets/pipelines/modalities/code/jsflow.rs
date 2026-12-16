//! NATIVE JavaScript / TypeScript DATA FLOW (written 2026-12-02; EDITED; compiles and unit tests pass, 2026-12-14). The counterpart of `pysyn`'s `scan_flow` (spec §8 `DataFlowGraph`): a real
//! tokenizer (comments, `'` / `"` strings, template literals with their `${…}` expressions, regex literals told apart from division by the preceding token) and, per
//! `function name(…)` declaration, name-level flows: parameters / earlier assigned locals → locals / `<return>`.
//!   * statements: `let|const|var x = rhs` (each declarator), `x = rhs`, `x op= rhs` and `x++ / x--` (the target is a source too), `return rhs`;
//!   * flow type: `Conditional` under an `if` / `else` / `switch` block or braceless branch, or a `?` in the rhs; else `PassThrough` (the rhs is one tracked name); else
//!     `Transformation` (a call, an operator or a template); else `Assignment` (member / index reads);
//!   * destructuring declarations (`const {a, b: c} = x`, `const [i, j] = y`) give each bound name a flow from the right-hand side (2026-12-03);
//!   * writes to members (`this.x = …`, `a.b += …`) have the dotted chain as their target (2026-12-03); later READS of a member are not tracked;
//!   * NOT tracked (stated, nothing guessed): destructuring ASSIGNMENTS without `let|const|var` , loop-header variables, destructured parameters, the bodies of nested functions
//!     and arrow functions (their names shadow), object keys, and — because the existing extractor only finds `function` declarations — arrow functions and class methods
//!     as functions of their own. Statement ends without `;` follow a simplified automatic-semicolon rule.

#[derive(Debug, Clone, PartialEq)]
pub struct JFlow { pub from: String, pub to: String, pub flow_type: String, pub line: usize }
#[derive(Debug, Clone)]
pub struct JFn { pub name: String, pub line: usize, pub flows: Vec<JFlow>, /// token indices of the body's `{` and its matching `}` (for `control_blocks`)
    pub body: (usize, usize) }

#[derive(Debug, Clone)]
enum K { Name(String), Num, Str(String), Regex, Tmpl(Vec<Tok>), P(&'static str) }
#[derive(Debug, Clone)]
struct Tok { k: K, line: usize, nl_before: bool }

impl Tok {
    fn is(&self, p: &str) -> bool { matches!(&self.k, K::P(x) if *x == p) }
    fn name(&self) -> Option<&str> { match &self.k { K::Name(n) => Some(n.as_str()), _ => None } }
}

/// Longest first.
const PUNCT: &[&str] = &[
    ">>>=", "===", "!==", "**=", "<<=", ">>=", ">>>", "&&=", "||=", "??=", "...",
    "=>", "==", "!=", "<=", ">=", "&&", "||", "??", "?.", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "**", "<<", ">>",
    "{", "}", "(", ")", "[", "]", ";", ",", "<", ">", "+", "-", "*", "/", "%", "&", "|", "^", "!", "~", "?", ":", "=", ".", "@", "#",
];
const COMPOUND: &[&str] = &["+=", "-=", "*=", "/=", "%=", "**=", "<<=", ">>=", ">>>=", "&=", "|=", "^=", "&&=", "||=", "??="];

fn regex_may_start(prev: Option<&Tok>) -> bool {
    match prev.map(|t| &t.k) {
        None => true,
        Some(K::P(p)) => !matches!(*p, ")" | "]" | "}" | "++" | "--"),
        Some(K::Name(n)) => matches!(n.as_str(), "return" | "typeof" | "case" | "delete" | "void" | "throw" | "in" | "of" | "new" | "instanceof" | "yield" | "await" | "else" | "do"),
        _ => false,
    }
}

/// Tokenise from `i`; with `in_interpolation` stop at the `}` that closes a `${`. Returns the tokens and the index after the last consumed character.
fn lex(c: &[char], mut i: usize, line: &mut usize, in_interpolation: bool) -> (Vec<Tok>, usize) {
    let mut out: Vec<Tok> = Vec::new();
    let mut nl = false;
    let mut depth = 0usize;
    while i < c.len() {
        let ch = c[i];
        if ch == '\n' { *line += 1; nl = true; i += 1; continue; }
        if ch.is_whitespace() { i += 1; continue; }
        if ch == '/' && c.get(i + 1) == Some(&'/') { while i < c.len() && c[i] != '\n' { i += 1; } continue; }
        if ch == '/' && c.get(i + 1) == Some(&'*') {
            i += 2;
            while i < c.len() && !(c[i] == '*' && c.get(i + 1) == Some(&'/')) { if c[i] == '\n' { *line += 1; nl = true; } i += 1; }
            i += 2;
            continue;
        }
        let at = *line;
        let k = if ch == '"' || ch == '\'' {
            i += 1;
            let start_of_string = i;
            while i < c.len() && c[i] != ch && c[i] != '\n' { if c[i] == '\\' { if c.get(i + 1) == Some(&'\n') { *line += 1; } i += 1; } i += 1; }
            let text: String = c[start_of_string..i.min(c.len())].iter().collect();
            i += 1;
            K::Str(text)
        } else if ch == '`' {
            i += 1;
            let mut inner: Vec<Tok> = Vec::new();
            while i < c.len() && c[i] != '`' {
                if c[i] == '\\' { i += 2; continue; }
                if c[i] == '$' && c.get(i + 1) == Some(&'{') {
                    let (mut toks, next) = lex(c, i + 2, line, true);
                    if !inner.is_empty() { inner.push(Tok { k: K::P(","), line: *line, nl_before: false }); }
                    inner.append(&mut toks);
                    i = next;
                    continue;
                }
                if c[i] == '\n' { *line += 1; }
                i += 1;
            }
            i += 1;
            K::Tmpl(inner)
        } else if ch.is_alphabetic() || ch == '_' || ch == '$' || (ch == '#' && c.get(i + 1).is_some_and(|n| n.is_alphabetic() || *n == '_')) {
            // `#name` is a private class member: the `#` is part of the name
            let s = i;
            if c[i] == '#' { i += 1; }
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_' || c[i] == '$') { i += 1; }
            K::Name(c[s..i].iter().collect())
        } else if ch.is_ascii_digit() {
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '.' || c[i] == '_') { i += 1; }
            K::Num
        } else {
            // a regex literal, when the position allows one and it closes on this line
            let mut regex_end = None;
            if ch == '/' && regex_may_start(out.last()) {
                let (mut j, mut in_class) = (i + 1, false);
                while j < c.len() && c[j] != '\n' {
                    match c[j] { '\\' => j += 1, '[' => in_class = true, ']' => in_class = false, '/' if !in_class => { regex_end = Some(j + 1); break; } _ => {} }
                    j += 1;
                }
            }
            if let Some(mut e) = regex_end {
                while e < c.len() && c[e].is_alphabetic() { e += 1; }
                i = e;
                K::Regex
            } else {
                let found = PUNCT.iter().find(|p| p.chars().enumerate().all(|(n, pc)| c.get(i + n) == Some(&pc))).copied();
                match found {
                    Some(p) => {
                        if in_interpolation && p == "}" && depth == 0 { return (out, i + 1); }
                        if p == "{" { depth += 1; } else if p == "}" { depth = depth.saturating_sub(1); }
                        i += p.len();
                        K::P(p)
                    }
                    None => { i += 1; continue; }
                }
            }
        };
        out.push(Tok { k, line: at, nl_before: nl });
        nl = false;
    }
    (out, i)
}

/// Every identifier USED in the file (2026-12-03): names outside comments and strings (template expressions included), except members (`x.name`), object keys written
/// `name:` after `{` or `,`, and everything inside `import …` statements.
pub fn identifiers(code: &str) -> Vec<String> {
    fn walk(t: &[Tok], out: &mut Vec<String>) {
        let mut k = 0;
        while k < t.len() {
            if t[k].name() == Some("import") && !t.get(k + 1).map(|n| n.is("(")).unwrap_or(false) {
                // skip to the module string that ends the statement
                while k < t.len() && !matches!(t[k].k, K::Str(_)) && !t[k].is(";") { k += 1; }
                k += 1;
                continue;
            }
            match &t[k].k {
                K::Name(n) => {
                    let member = k > 0 && (t[k - 1].is(".") || t[k - 1].is("?."));
                    let key = k > 0 && (t[k - 1].is("{") || t[k - 1].is(",")) && t.get(k + 1).map(|x| x.is(":")).unwrap_or(false);
                    if !member && !key { out.push(n.clone()); }
                }
                K::Tmpl(inner) => walk(inner, out),
                _ => {}
            }
            k += 1;
        }
    }
    let chars: Vec<char> = code.chars().collect();
    let mut line = 1usize;
    let (t, _) = lex(&chars, 0, &mut line, false);
    let mut out = Vec::new();
    walk(&t, &mut out);
    out
}

/// Index of the bracket closing the one at `open` (any of `(`, `[`, `{`), or the end of the list.
fn matching(t: &[Tok], open: usize) -> usize {
    let mut d = 0i32;
    for (k, x) in t.iter().enumerate().skip(open) {
        if x.is("(") || x.is("[") || x.is("{") { d += 1; } else if x.is(")") || x.is("]") || x.is("}") { d -= 1; if d == 0 { return k; } }
    }
    t.len()
}

/// Does the expression run on across a line break between `prev` and `next`?
fn continues(prev: &Tok, next: &Tok) -> bool {
    let prev_open = match &prev.k { K::P(p) => !matches!(*p, ")" | "]" | "}" | "++" | "--"), K::Name(n) => matches!(n.as_str(), "await" | "new" | "typeof" | "in" | "of" | "instanceof"), _ => false };
    let next_joins = match &next.k { K::P(p) => !matches!(*p, "{" | "}" | "(" | "[" | "++" | "--" | "!" | "~" | ";" | "@" | "#"), K::Name(n) => matches!(n.as_str(), "in" | "instanceof"), _ => false };
    prev_open || next_joins
}

/// End (exclusive) of the expression starting at `from`, within `end`.
fn expr_end(t: &[Tok], from: usize, end: usize) -> usize {
    let mut d = 0i32;
    let mut k = from;
    while k < end {
        let x = &t[k];
        if d == 0 && k > from && x.nl_before && !continues(&t[k - 1], x) { break; }
        if x.is("(") || x.is("[") || x.is("{") { d += 1; }
        else if x.is(")") || x.is("]") || x.is("}") { if d == 0 { break; } d -= 1; }
        else if d == 0 && (x.is(";") || x.is(",")) { break; }
        k += 1;
    }
    k
}

/// Tracked names read by `rhs` (call names, member names and object keys are not reads; arrow functions are skipped whole).
fn reads(rhs: &[Tok], tracked: &std::collections::BTreeSet<String>, out: &mut Vec<String>) {
    let mut skip = vec![false; rhs.len()];
    for a in 0..rhs.len() {
        if !rhs[a].is("=>") { continue; }
        // parameters before the arrow: `x =>` or `(…) =>`
        let mut start = a.saturating_sub(1);
        if a > 0 && rhs[a - 1].is(")") {
            let mut d = 0i32;
            for k in (0..a).rev() {
                if rhs[k].is(")") { d += 1; } else if rhs[k].is("(") { d -= 1; if d == 0 { start = k; break; } }
            }
        }
        let stop = match rhs.get(a + 1) {
            Some(x) if x.is("{") => matching(rhs, a + 1).saturating_add(1),
            _ => expr_end(rhs, a + 1, rhs.len()),
        };
        for s in skip.iter_mut().take(stop.min(rhs.len())).skip(start) { *s = true; }
    }
    for (k, x) in rhs.iter().enumerate() {
        if skip[k] { continue; }
        match &x.k {
            K::Name(n) => {
                let prev = k.checked_sub(1).map(|p| &rhs[p]);
                let next = rhs.get(k + 1);
                let member = prev.map(|p| p.is(".") || p.is("?.")).unwrap_or(false);
                let call = next.map(|q| q.is("(")).unwrap_or(false);
                let key = next.map(|q| q.is(":")).unwrap_or(false) && prev.map(|p| p.is("{") || p.is(",")).unwrap_or(false);
                if !member && !call && !key && tracked.contains(n) && !out.contains(n) { out.push(n.clone()); }
            }
            K::Tmpl(inner) => reads(inner, tracked, out),
            _ => {}
        }
    }
}

fn record(target: &str, rhs: &[Tok], also_self: bool, conditional: bool, line: usize, tracked: &mut std::collections::BTreeSet<String>, flows: &mut Vec<JFlow>) {
    let mut sources = Vec::new();
    reads(rhs, tracked, &mut sources);
    if also_self && tracked.contains(target) && !sources.iter().any(|s| s == target) { sources.push(target.to_string()); }
    let ternary = rhs.iter().any(|x| x.is("?"));
    let single = rhs.len() == 1 && rhs[0].name().is_some();
    let call = rhs.windows(2).any(|w| w[0].name().is_some() && w[1].is("("));
    let operator = rhs.iter().any(|x| match &x.k { K::P(p) => !matches!(*p, "." | "?." | "(" | ")" | "[" | "]" | "," | "{" | "}" | ":"), K::Tmpl(_) => true, _ => false });
    let kind = if conditional || ternary { "Conditional" } else if single && !also_self { "PassThrough" } else if call || operator || also_self { "Transformation" } else { "Assignment" };
    for from in sources { flows.push(JFlow { from, to: target.to_string(), flow_type: kind.to_string(), line }); }
    if target != "<return>" { tracked.insert(target.to_string()); }
}

const KEYWORDS: &[&str] = &["if", "else", "for", "while", "switch", "case", "default", "break", "continue", "return", "function", "let", "const", "var", "new", "delete", "typeof", "throw", "try", "catch", "finally", "do", "this", "super", "class", "import", "export", "await", "yield", "type", "interface"];

/// The names a destructuring pattern between `open` (`{` or `[`) and `close` BINDS: shorthand names, the name after `key:`, names after `...`, nested patterns. Default
/// expressions (`a = expr`) are not bindings. A computed key `[k]: v` binds `v`.
fn pattern_names(t: &[Tok], open: usize, close: usize) -> Vec<String> {
    let mut out = Vec::new();
    let object = t[open].is("{");
    let mut k = open + 1;
    while k < close {
        let x = &t[k];
        if x.is("{") || x.is("[") {
            let end = matching(t, k).min(close);
            // `[key]:` in an object pattern is a computed key, not a nested pattern
            if !(object && x.is("[") && t.get(end + 1).map(|n| n.is(":")).unwrap_or(false)) { out.extend(pattern_names(t, k, end)); }
            k = end + 1;
            continue;
        }
        if x.is("=") { k = expr_end(t, k + 1, close).max(k + 1); continue; }
        if let Some(name) = x.name() {
            if !t.get(k + 1).map(|n| n.is(":")).unwrap_or(false) { out.push(name.to_string()); }
        }
        k += 1;
    }
    out
}

/// Flows of one function body: tokens strictly between `open` (its `{`) and `close`.
fn body_flows(t: &[Tok], open: usize, close: usize, params: Vec<String>) -> Vec<JFlow> {
    let mut tracked: std::collections::BTreeSet<String> = params.into_iter().collect();
    let mut flows = Vec::new();
    let mut blocks: Vec<bool> = Vec::new(); // is each open block a branch?
    let (mut next_block_is_branch, mut braceless_branch, mut at_start) = (false, false, true);
    let mut i = open + 1;
    while i < close {
        let x = &t[i];
        if x.name() == Some("function") {
            // a nested function is its own scope: skip its whole body
            let mut j = i + 1;
            while j < close && !t[j].is("(") { j += 1; }
            let mut b = matching(t, j).saturating_add(1);
            while b < close && !t[b].is("{") { b += 1; }
            i = matching(t, b).saturating_add(1);
            at_start = true;
            continue;
        }
        if x.is("=>") {
            i = if t.get(i + 1).map(|n| n.is("{")).unwrap_or(false) { matching(t, i + 1).saturating_add(1) } else { i + 1 };
            continue;
        }
        if matches!(x.name(), Some("if" | "switch" | "while" | "for" | "catch")) && t.get(i + 1).map(|n| n.is("(")).unwrap_or(false) {
            let branch = matches!(x.name(), Some("if" | "switch"));
            let after = matching(t, i + 1).saturating_add(1);
            if t.get(after).map(|n| n.is("{")).unwrap_or(false) { next_block_is_branch = branch; } else if branch { braceless_branch = true; }
            i = after;
            at_start = true;
            continue;
        }
        if x.name() == Some("else") {
            match t.get(i + 1) {
                Some(n) if n.is("{") => next_block_is_branch = true,
                Some(n) if n.name() == Some("if") => {}
                _ => braceless_branch = true,
            }
            i += 1;
            at_start = true;
            continue;
        }
        if x.is("{") { blocks.push(next_block_is_branch); next_block_is_branch = false; i += 1; at_start = true; continue; }
        if x.is("}") { blocks.pop(); i += 1; at_start = true; continue; }
        if x.is(";") { braceless_branch = false; i += 1; at_start = true; continue; }
        if !(at_start || x.nl_before) { i += 1; continue; }
        at_start = false;
        let conditional = braceless_branch || blocks.iter().any(|&b| b);
        let line = x.line;
        match x.name() {
            Some("let" | "const" | "var") => {
                let mut j = i + 1;
                while j < close {
                    let target = t[j].name().map(String::from);
                    // skip the pattern (`{…}` / `[…]`) or the name, then a TypeScript annotation, up to `=`, `,` or `;`
                    let mut k = if target.is_some() { j + 1 } else if t[j].is("{") || t[j].is("[") { matching(t, j).saturating_add(1) } else { break };
                    let mut d = 0i32;
                    while k < close && !(d == 0 && (t[k].is("=") || t[k].is(",") || t[k].is(";"))) {
                        if d == 0 && t[k].nl_before && !continues(&t[k - 1], &t[k]) { break; }
                        if t[k].is("(") || t[k].is("[") || t[k].is("{") || t[k].is("<") { d += 1; }
                        else if t[k].is(")") || t[k].is("]") || t[k].is("}") || t[k].is(">") { d -= 1; }
                        k += 1;
                    }
                    if k < close && t[k].is("=") {
                        let end = expr_end(t, k + 1, close);
                        if let Some(name) = &target {
                            record(name, &t[k + 1..end], false, conditional, t[j].line, &mut tracked, &mut flows);
                        } else {
                            // destructuring: every bound name receives from the right-hand side (name-level; which element goes where is not modelled)
                            for name in pattern_names(t, j, matching(t, j).min(close)) { record(&name, &t[k + 1..end], false, conditional, t[j].line, &mut tracked, &mut flows); }
                        }
                        k = end;
                    }
                    if k < close && t[k].is(",") { j = k + 1; continue; }
                    j = k;
                    break;
                }
                i = j.max(i + 1);
            }
            Some("return") => {
                let has_value = t.get(i + 1).map(|n| !n.nl_before && !n.is(";") && !n.is("}")).unwrap_or(false) && i + 1 < close;
                if has_value {
                    let end = expr_end(t, i + 1, close);
                    record("<return>", &t[i + 1..end], false, conditional, line, &mut tracked, &mut flows);
                    i = end.max(i + 1);
                } else {
                    i += 1;
                }
            }
            // writes to a member (`this.x = rhs`, `o.a.b += rhs`): the target is the dotted chain as written (2026-12-03)
            Some(name) if (name == "this" || !KEYWORDS.contains(&name)) && t.get(i + 1).map(|n| n.is(".")).unwrap_or(false) => {
                let mut chain = name.to_string();
                let mut k = i + 1;
                while k + 1 < close && t[k].is(".") {
                    let Some(member) = t[k + 1].name() else { break };
                    chain.push('.');
                    chain.push_str(member);
                    k += 2;
                }
                if k < close && (t[k].is("=") || COMPOUND.iter().any(|c| t[k].is(c))) {
                    let end = expr_end(t, k + 1, close);
                    record(&chain, &t[k + 1..end], !t[k].is("="), conditional, line, &mut tracked, &mut flows);
                    i = end.max(k + 1);
                } else {
                    i += 1;
                }
            }
            Some(name) if !KEYWORDS.contains(&name) && i + 1 < close => {
                let op = &t[i + 1];
                if op.is("=") || COMPOUND.iter().any(|c| op.is(c)) {
                    let end = expr_end(t, i + 2, close);
                    record(name, &t[i + 2..end], !op.is("="), conditional, line, &mut tracked, &mut flows);
                    i = end.max(i + 2);
                } else if op.is("++") || op.is("--") {
                    record(name, &[], true, conditional, line, &mut tracked, &mut flows);
                    i += 2;
                } else {
                    i += 1;
                }
            }
            _ => i += 1,
        }
        braceless_branch = false; // a braceless branch is exactly that one statement, with or without `;`
    }
    flows
}

/// Simple identifier parameters of the list between `open` `(` and `close` `)` (a leading `...` is dropped; destructured parameters are not tracked).
fn parameters(t: &[Tok], open: usize, close: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut d = 0i32;
    let mut at_param = true;
    for x in t.iter().take(close).skip(open + 1) {
        if x.is("(") || x.is("[") || x.is("{") || x.is("<") { d += 1; at_param = false; continue; }
        if x.is(")") || x.is("]") || x.is("}") || x.is(">") { d -= 1; continue; }
        if d == 0 && x.is(",") { at_param = true; continue; }
        if d == 0 && at_param {
            if x.is("...") { continue; }
            if let Some(n) = x.name() { out.push(n.to_string()); }
            at_param = false;
        }
    }
    out
}

/// Every `function name(…) {…}` declaration of a file (nested ones too) with its data flows. `line` is the line of the `function` keyword.
pub fn function_flows(code: &str) -> Vec<JFn> {
    let chars: Vec<char> = code.chars().collect();
    let mut line = 1usize;
    let (t, _) = lex(&chars, 0, &mut line, false);
    let mut out = Vec::new();
    for i in 0..t.len() {
        if t[i].name() != Some("function") { continue; }
        let mut j = i + 1;
        if t.get(j).map(|x| x.is("*")).unwrap_or(false) { j += 1; }
        let Some(name) = t.get(j).and_then(|x| x.name()).map(String::from) else { continue };
        let mut open = j + 1;
        while open < t.len() && !t[open].is("(") { open += 1; }
        if open >= t.len() { continue; }
        let close = matching(&t, open);
        // a TypeScript return type may itself be an object type `{…}`: skip it before looking for the body
        let mut b = close.saturating_add(1);
        if t.get(b).map(|x| x.is(":")).unwrap_or(false) && t.get(b + 1).map(|x| x.is("{")).unwrap_or(false) { b = matching(&t, b + 1).saturating_add(1); }
        while b < t.len() && !t[b].is("{") && !t[b].is(";") { b += 1; }
        if b >= t.len() || !t[b].is("{") { continue; } // an overload / ambient declaration has no body
        let end = matching(&t, b);
        let flows = body_flows(&t, b, end.min(t.len()), parameters(&t, open, close.min(t.len())));
        out.push(JFn { name, line: t[i].line, flows, body: (b, end.min(t.len().saturating_sub(1))) });
    }
    out
}

/// A function the `function`-declaration regex of the extractor does not see: an arrow or function expression bound to a name, or a class method.
#[derive(Debug, Clone)]
pub struct JDef { pub name: String, pub line: usize, pub end_line: usize, pub params: Vec<String>, pub is_async: bool, pub exported: bool, pub owner: Option<String>, pub flows: Vec<JFlow>, /// token indices where the body starts (a `{`, or the first token of an arrow's expression) and its last token
    pub body: (usize, usize) }

/// The body at `b`: a `{` block (its flows) or, for an arrow, an expression (which is what the arrow returns). Returns (flows, index of the last body token).
fn body_at(t: &[Tok], b: usize, params: Vec<String>) -> (Vec<JFlow>, usize) {
    if t[b].is("{") {
        let end = matching(t, b);
        (body_flows(t, b, end.min(t.len()), params), end.min(t.len().saturating_sub(1)))
    } else {
        let end = expr_end(t, b, t.len());
        let mut tracked: std::collections::BTreeSet<String> = params.into_iter().collect();
        let mut flows = Vec::new();
        record("<return>", &t[b..end], false, false, t[b].line, &mut tracked, &mut flows);
        (flows, end.saturating_sub(1).max(b))
    }
}

/// `const|let|var NAME [: type] = [async] (…) => …`, `… = [async] x => …`, `… = [async] function (…) {…}`, and the methods of `class NAME { … }` bodies
/// (`[static] [async] [get|set] [*] name(…) {…}`). Anything else (object-literal methods, callbacks passed as arguments) is not a named definition and is not listed.
/// `import` statements from the tokens (so none inside a string or comment, and any number of lines): module, first line, the names bound
/// (`a`, `a as b`, `* as ns`; none for `import 'x'`).
pub fn imports(code: &str) -> Vec<(String, usize, Vec<String>)> {
    let chars: Vec<char> = code.chars().collect();
    let mut line = 1usize;
    let (t, _) = lex(&chars, 0, &mut line, false);
    let mut out = Vec::new();
    for i in 0..t.len() {
        if t[i].name() != Some("import") || (i > 0 && t[i - 1].is(".")) || t.get(i + 1).is_some_and(|n| n.is("(") || n.is(".")) { continue; }
        let (mut items, mut item): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        for x in &t[i + 1..] {
            match &x.k {
                K::Str(module) => {
                    if !item.is_empty() { items.push(item.join(" ")); }
                    out.push((module.clone(), t[i].line, items));
                    break;
                }
                K::Name(n) if n == "from" => {}
                K::Name(n) => item.push(n.clone()),
                K::P("*") => item.push("*".to_string()),
                K::P(",") | K::P("{") | K::P("}") => { if !item.is_empty() { items.push(item.join(" ")); item.clear(); } }
                _ => break,
            }
        }
    }
    out
}

pub fn declared(code: &str) -> std::collections::HashSet<(String, usize)> {
    let chars: Vec<char> = code.chars().collect();
    let mut line = 1usize;
    let (t, _) = lex(&chars, 0, &mut line, false);
    (1..t.len()).filter_map(|i| {
        let after = t[i - 1].name() == Some("function") || (i > 1 && t[i - 1].is("*") && t[i - 2].name() == Some("function"));
        if after { t[i].name().map(|n| (n.to_string(), t[i].line)) } else { None }
    }).collect()
}

pub fn definitions(code: &str) -> Vec<JDef> {
    let chars: Vec<char> = code.chars().collect();
    let mut line = 1usize;
    let (t, _) = lex(&chars, 0, &mut line, false);
    let mut out = Vec::new();
    let name_at = |i: usize| t.get(i).and_then(|x| x.name());
    let is_at = |i: usize, p: &str| t.get(i).map(|x| x.is(p)).unwrap_or(false);
    for i in 0..t.len() {
        // `function name(…) {…}` declarations, read from the tokens: defaults and destructuring in the parameters are no obstacle
        if name_at(i) == Some("function") {
            let n = if is_at(i + 1, "*") { i + 2 } else { i + 1 };
            if let Some(name) = name_at(n).map(String::from) {
                let mut open = n + 1;
                while open < t.len() && !t[open].is("(") { open += 1; }
                if open < t.len() {
                    let close = matching(&t, open);
                    let mut b = close.saturating_add(1);
                    if is_at(b, ":") && is_at(b + 1, "{") { b = matching(&t, b + 1).saturating_add(1); }
                    while b < t.len() && !t[b].is("{") && !t[b].is(";") { b += 1; }
                    let assigned = i > 0 && (is_at(i - 1, "=") || (name_at(i - 1) == Some("async") && i > 1 && is_at(i - 2, "=")));
                    if b < t.len() && t[b].is("{") && !assigned {
                        let params = parameters(&t, open, close.min(t.len()));
                        let (flows, last) = body_at(&t, b, params.clone());
                        let is_async = i > 0 && name_at(i - 1) == Some("async");
                        let start = if is_async { i - 1 } else { i };
                        let exported = start > 0 && matches!(name_at(start - 1), Some("export" | "default"));
                        out.push(JDef { name, line: t[i].line, end_line: t[last].line, params, is_async, exported, owner: None, flows, body: (b, last) });
                    }
                }
            }
        }
        // bound expressions
        if matches!(name_at(i), Some("const" | "let" | "var")) {
            let Some(name) = name_at(i + 1).map(String::from) else { continue };
            let mut k = i + 2;
            let mut d = 0i32;
            // only `NAME =` or `NAME: Type =` binds the name (`for (const p of list)` does not)
            if !is_at(k, "=") && !is_at(k, ":") { continue; }
            while k < t.len() && !(d == 0 && (t[k].is("=") || t[k].is(";"))) {
                if t[k].is("(") || t[k].is("{") || t[k].is("[") || t[k].is("<") { d += 1; } else if t[k].is(")") || t[k].is("}") || t[k].is("]") || t[k].is(">") { d -= 1; }
                k += 1;
            }
            if !is_at(k, "=") { continue; }
            let mut j = k + 1;
            let is_async = name_at(j) == Some("async");
            if is_async { j += 1; }
            let (params, body) = if name_at(j) == Some("function") {
                let mut open = j + 1;
                while open < t.len() && !t[open].is("(") { open += 1; }
                let close = matching(&t, open);
                let mut b = close.saturating_add(1);
                while b < t.len() && !t[b].is("{") { b += 1; }
                (parameters(&t, open, close.min(t.len())), b)
            } else if is_at(j, "(") {
                let close = matching(&t, j);
                let mut a = close.saturating_add(1);
                // a TypeScript return annotation may sit between `)` and `=>`
                if is_at(a, ":") { while a < t.len() && !t[a].is("=>") && !t[a].is(";") { a += 1; } }
                if !is_at(a, "=>") { continue; }
                (parameters(&t, j, close.min(t.len())), a + 1)
            } else if name_at(j).is_some() && is_at(j + 1, "=>") {
                (vec![name_at(j).unwrap_or_default().to_string()], j + 2)
            } else {
                continue;
            };
            if body >= t.len() { continue; }
            let (flows, last) = body_at(&t, body, params.clone());
            let exported = i > 0 && name_at(i - 1) == Some("export");
            out.push(JDef { name, line: t[i].line, end_line: t[last].line, params, is_async, exported, owner: None, flows, body: (body, last) });
        }
        // class methods
        if name_at(i) == Some("class") {
            let Some(owner) = name_at(i + 1).map(String::from) else { continue };
            let mut open = i + 2;
            while open < t.len() && !t[open].is("{") { open += 1; }
            if open >= t.len() { continue; }
            let end = matching(&t, open).min(t.len());
            let exported = i > 0 && name_at(i - 1) == Some("export");
            let mut k = open + 1;
            while k < end {
                // a member that is a block or a call-like initialiser is skipped whole
                if t[k].is("{") || t[k].is("[") { k = matching(&t, k).saturating_add(1); continue; }
                if t[k].is("=") { k = expr_end(&t, k + 1, end).max(k + 1); continue; }
                let Some(name) = name_at(k).map(String::from) else { k += 1; continue };
                if !is_at(k + 1, "(") { k += 1; continue; }
                let close = matching(&t, k + 1);
                let mut b = close.saturating_add(1);
                if is_at(b, ":") && is_at(b + 1, "{") { b = matching(&t, b + 1).saturating_add(1); }
                while b < end && !t[b].is("{") && !t[b].is(";") { b += 1; }
                if b >= end || !t[b].is("{") { k = b.max(k + 1); continue; } // an abstract / overload signature has no body
                let params = parameters(&t, k + 1, close.min(t.len()));
                let (flows, last) = body_at(&t, b, params.clone());
                let is_async = k > 0 && name_at(k - 1) == Some("async");
                out.push(JDef { name, line: t[k].line, end_line: t[last].line, params, is_async, exported, owner: Some(owner.clone()), flows, body: (b, last) });
                k = last + 1;
            }
        }
    }
    out
}

/// 2026-12-16: the CONTROL-FLOW BLOCKS inside a function body, read from the tokens (a keyword in a string, template, regex or comment is never a token of its own, so it is never a block).
/// `from` is the body's `{`, `to` its closing `}`. A block is a control construct (`if` / `else if` / `else` / `for` / `while` / `do` / `switch` / `try` / `catch` / `finally`) and its body: the header line to the line of the
/// matching `}`; a body with no braces is its own header line only. The cases of a `switch` are not blocks, and the `while (…)` that closes a `do { … }` belongs to the `do`. The bodies in `nested` (named
/// definitions of their own) are skipped: their blocks are theirs. Anonymous callbacks have no definition of their own, so their blocks belong to the function that holds them.
fn blocks_in(t: &[Tok], from: usize, to: usize, nested: &[(usize, usize)]) -> Vec<(String, usize, usize)> {
    let to = to.min(t.len().saturating_sub(1));
    let mut out: Vec<(String, usize, usize)> = Vec::new();
    let mut do_whiles: Vec<usize> = Vec::new();
    let opens = |i: usize| t.get(i).map_or(false, |x| x.is("{"));
    // the line the body starting at `b` ends on (its matching `}`), or the header line when it has no braces
    let body_end = |b: usize, header_line: usize| -> usize { if opens(b) { t[matching(t, b).min(t.len() - 1)].line } else { header_line } };
    let mut k = from + 1;
    while k < to {
        if let Some(&(_, e)) = nested.iter().find(|(b, e)| *b <= k && k <= *e) { k = e + 1; continue; }
        let Some(kw) = t[k].name() else { k += 1; continue };
        if t[k - 1].is(".") || t[k - 1].is("?.") { k += 1; continue; }                                          // a member that is called `if`
        if t.get(k + 1).map_or(false, |x| x.is(":")) && (t[k - 1].is("{") || t[k - 1].is(",")) { k += 1; continue; }   // an object key
        let line = t[k].line;
        match kw {
            "if" | "for" | "while" | "switch" | "catch" => {
                if kw == "while" && do_whiles.contains(&k) { k += 1; continue; }
                let mut h = k + 1;
                if kw == "for" && t.get(h).and_then(|x| x.name()) == Some("await") { h += 1; }
                if t.get(h).map_or(false, |x| x.is("(")) { h = matching(t, h) + 1; }
                else if !(kw == "catch" && opens(h)) { k += 1; continue; }   // `catch {` has no parameter list; anything else without `(` is not the construct
                out.push((kw.to_string(), line, body_end(h, line)));
            }
            "else" => {
                if t.get(k + 1).and_then(|x| x.name()) == Some("if") {
                    if t.get(k + 2).map_or(false, |x| x.is("(")) { let h = matching(t, k + 2) + 1; out.push(("else if".to_string(), line, body_end(h, line))); }
                    k += 2; continue;
                }
                out.push(("else".to_string(), line, body_end(k + 1, line)));
            }
            "do" => {
                out.push(("do".to_string(), line, body_end(k + 1, line)));
                if opens(k + 1) { let c = matching(t, k + 1); if t.get(c + 1).and_then(|x| x.name()) == Some("while") { do_whiles.push(c + 1); } }
            }
            "try" | "finally" => { if opens(k + 1) { out.push((kw.to_string(), line, body_end(k + 1, line))); } }
            _ => {}
        }
        k += 1;
    }
    out
}

/// Per function (every `function` declaration, arrow / function expression bound to a name, and class method): its name, the line the function starts on (the same line the definitions above report) and its
/// control-flow blocks as (kind, first line, last line). A function that is also nested inside another definition keeps its own blocks out of the outer one.
pub fn control_blocks(code: &str) -> Vec<(String, usize, Vec<(String, usize, usize)>)> {
    let chars: Vec<char> = code.chars().collect();
    let mut line = 1usize;
    let (t, _) = lex(&chars, 0, &mut line, false);
    let mut bodies: Vec<(String, usize, usize, usize)> = function_flows(code).into_iter().map(|f| (f.name, f.line, f.body.0, f.body.1)).collect();
    bodies.extend(definitions(code).into_iter().filter(|d| t.get(d.body.0).map_or(false, |x| x.is("{"))).map(|d| (d.name, d.line, d.body.0, d.body.1)));
    let mut seen = std::collections::HashSet::new();
    bodies.retain(|b| seen.insert((b.0.clone(), b.1)));
    let ranges: Vec<(usize, usize)> = bodies.iter().map(|b| (b.2, b.3)).collect();
    bodies.iter().map(|(name, line, b, e)| {
        let nested: Vec<(usize, usize)> = ranges.iter().copied().filter(|(b2, e2)| *b2 > *b && *e2 < *e).collect();
        (name.clone(), *line, blocks_in(&t, *b, *e, &nested))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(f: &JFn, from: &str, to: &str, kind: &str) -> bool { f.flows.iter().any(|x| x.from == from && x.to == to && x.flow_type == kind) }

    #[test]
    fn flow_kinds_strings_templates_regex_and_branches() {
        let src = "export function f(a: number, b = 2, ...rest): string {\n  const x = a;\n  let y: number = x + b\n  if (y > 0) {\n    y = x;\n  }\n  y += b;\n  const w = g(y);\n  const s = `n=${w} // not a comment`;\n  const re = /a\\/b = c/g;\n  const m = rest.length;\n  if (a) b = x;\n  return s;\n}\n";
        let r = function_flows(src);
        assert_eq!(r.len(), 1);
        let f = &r[0];
        assert_eq!((f.name.as_str(), f.line), ("f", 1));
        assert!(has(f, "a", "x", "PassThrough"));
        assert!(has(f, "x", "y", "Transformation") && has(f, "b", "y", "Transformation"), "a line without `;` ends the statement");
        assert!(has(f, "x", "y", "Conditional"));
        assert!(has(f, "y", "y", "Transformation"), "compound assignment reads its target");
        assert!(has(f, "y", "w", "Transformation") && !f.flows.iter().any(|x| x.from == "g"), "the call name is not a source");
        assert!(has(f, "w", "s", "Transformation"), "template expressions are read");
        assert!(!f.flows.iter().any(|x| x.to == "re"), "a regex literal reads nothing");
        assert!(has(f, "rest", "m", "Assignment"));
        assert!(has(f, "x", "b", "Conditional"), "braceless branch");
        assert!(has(f, "s", "<return>", "PassThrough"));
    }

    #[test]
    fn arrows_nested_functions_keys_and_destructuring_are_not_guessed() {
        let src = "function outer(items, k) {\n  const m = items.map(k => k + 1);\n  function inner(z) { const q = z; return q; }\n  const o = { k: items };\n  const { p } = items;\n  this.v = k;\n  return m;\n}\n";
        let r = function_flows(src);
        let outer = r.iter().find(|f| f.name == "outer").unwrap();
        assert!(has(outer, "items", "m", "Transformation"));
        // the only real read of the outer `k` is the member write: nothing reaches `m` (arrow parameter shadows) or `o` (object key)
        let from_k: Vec<&str> = outer.flows.iter().filter(|x| x.from == "k").map(|x| x.to.as_str()).collect();
        assert_eq!(from_k, vec!["this.v"], "the arrow parameter shadows and an object key is not a read");
        assert!(!outer.flows.iter().any(|x| x.to == "q" || x.to == "v"));
        assert!(has(outer, "k", "this.v", "PassThrough"), "a member write targets the dotted chain");
        assert!(has(outer, "items", "p", "PassThrough"), "a destructured binding receives from the right-hand side");
        assert!(has(outer, "m", "<return>", "PassThrough"));
        let inner = r.iter().find(|f| f.name == "inner").unwrap();
        assert!(has(inner, "z", "q", "PassThrough") && has(inner, "q", "<return>", "PassThrough"));
    }

    #[test]
    fn arrows_expressions_and_class_methods_are_definitions() {
        let src = "export const double = (n: number): number => n * 2;\nconst id = x => x\nconst later = async function (a) {\n  return a;\n};\nclass Box {\n  size = 1;\n  static of(v) { return v; }\n  async load(url: string): Promise<void> {\n    const r = get(url);\n  }\n}\nconst n = 3;\n";
        let d = super::definitions(src);
        let got: Vec<(&str, usize, Option<&str>, bool)> = d.iter().map(|x| (x.name.as_str(), x.line, x.owner.as_deref(), x.is_async)).collect();
        assert_eq!(got, vec![("double", 1, None, false), ("id", 2, None, false), ("later", 3, None, true), ("of", 8, Some("Box"), false), ("load", 9, Some("Box"), true)]);
        assert!(d[0].exported && d[0].flows.iter().any(|f| f.from == "n" && f.to == "<return>"));
        assert_eq!((d[2].end_line, d[4].end_line), (5, 11));
        assert!(d[4].flows.iter().any(|f| f.from == "url" && f.to == "r"));
    }

    #[test]
    fn destructuring_binds_names_not_keys_or_defaults() {
        let r = super::function_flows("function f(o, k) {\n  const { a, b: c, d = k, ...rest } = o;\n  let [i, [j]] = rest;\n}\n");
        let to: Vec<&str> = r[0].flows.iter().map(|x| x.to.as_str()).collect();
        assert_eq!(to, vec!["a", "c", "d", "rest", "i", "j"]);
        assert!(r[0].flows.iter().all(|x| x.from == "o" || x.from == "rest"));
    }

    #[test]
    fn identifier_uses_skip_imports_members_keys_strings_and_comments() {
        let src = "import { a, b } from \"a\";\n// a comment a\nconst x = { a: 1, c: b };\nx.a(); `t ${a}`; \"a\";\n";
        let ids = super::identifiers(src);
        assert_eq!(ids.iter().filter(|i| i.as_str() == "a").count(), 1, "only the template expression uses `a`");
        assert_eq!(ids.iter().filter(|i| i.as_str() == "b").count(), 1);
    }
}

#[cfg(test)]
mod import_tests {
    #[test]
    fn imports_from_tokens() {
        let got = super::imports("import {\n  a, b as c,\n} from './x.js';\nimport * as ns from \"y\";\nimport 'z';\nimport d, { e } from 'w';\nconst s = `import no from 'no'`;\nawait import('dyn');\n'é import q from \"r\"';\n");
        assert_eq!(got.iter().map(|g| (g.0.as_str(), g.1)).collect::<Vec<_>>(), [("./x.js", 1), ("y", 4), ("z", 5), ("w", 6)]);
        assert_eq!(got[0].2, ["a", "b as c"]);
        assert_eq!(got[1].2, ["* as ns"]);
        assert_eq!(got[3].2, ["d", "e"]);
    }
}


#[cfg(test)]
mod block_tests {
    fn of(src: &str, name: &str) -> Vec<(String, usize, usize)> {
        super::control_blocks(src).into_iter().find(|f| f.0 == name).unwrap_or_else(|| panic!("no function {name}")).2
    }
    fn b(k: &str, a: usize, z: usize) -> (String, usize, usize) { (k.to_string(), a, z) }

    #[test]
    fn a_nested_if_inside_a_for() {
        let src = "function f(xs) {\n  for (const x of xs) {\n    if (x > 1) {\n      g(x);\n    }\n  }\n}\n";
        assert_eq!(of(src, "f"), vec![b("for", 2, 6), b("if", 3, 5)]);
    }
    #[test]
    fn an_else_if_chain_is_three_blocks() {
        let src = "function h(a) {\n  if (a == 1) {\n    x();\n  } else if (a == 2) {\n    y();\n  } else {\n    z();\n  }\n}\n";
        assert_eq!(of(src, "h"), vec![b("if", 2, 4), b("else if", 4, 6), b("else", 6, 8)]);
    }
    #[test]
    fn a_switch_is_one_block_and_its_cases_are_not() {
        let src = "function s(v) {\n  switch (v) {\n    case 1:\n      return 1;\n    default:\n      return 2;\n  }\n}\n";
        assert_eq!(of(src, "s"), vec![b("switch", 2, 7)]);
    }
    #[test]
    fn try_catch_finally_are_three_blocks_and_a_bare_catch_counts() {
        let src = "function t1() {\n  try {\n    a();\n  } catch (e) {\n    b();\n  } finally {\n    c();\n  }\n}\nfunction t2() {\n  try { a(); } catch { b(); }\n}\n";
        assert_eq!(of(src, "t1"), vec![b("try", 2, 4), b("catch", 4, 6), b("finally", 6, 8)]);
        assert_eq!(of(src, "t2"), vec![b("try", 11, 11), b("catch", 11, 11)]);
    }
    #[test]
    fn keywords_in_strings_templates_regexes_and_comments_are_no_blocks() {
        let src = "function q() {\n  const s = \"if (x) { y }\";\n  // if (z) { w }\n  /* while (k) { } */\n  const t = `for (;;) { ${1} }`;\n  const r = /if (a) {/;\n  return s + t;\n}\n";
        assert_eq!(of(src, "q"), Vec::<(String, usize, usize)>::new());
    }
    #[test]
    fn an_if_without_braces_is_its_header_line_only() {
        let src = "function r(a) {\n  if (a) b();\n  else c();\n  while (a) a--;\n}\n";
        assert_eq!(of(src, "r"), vec![b("if", 2, 2), b("else", 3, 3), b("while", 4, 4)]);
    }
    #[test]
    fn a_do_while_is_one_block_and_a_named_inner_function_keeps_its_own() {
        let src = "function o() {\n  do {\n    x();\n  } while (y);\n  function inner() {\n    if (z) { w(); }\n  }\n}\n";
        assert_eq!(of(src, "o"), vec![b("do", 2, 4)]);
        assert_eq!(of(src, "inner"), vec![b("if", 6, 6)]);
    }
    #[test]
    fn arrow_functions_and_class_methods_have_blocks_and_an_anonymous_callback_belongs_to_its_holder() {
        let src = "const k = (a) => {\n  if (a) {\n    b();\n  }\n};\nclass C {\n  m(xs) {\n    xs.forEach(function (x) {\n      if (x) { y(); }\n    });\n  }\n}\n";
        assert_eq!(of(src, "k"), vec![b("if", 2, 4)]);
        assert_eq!(of(src, "m"), vec![b("if", 9, 9)]);
    }
    #[test]
    fn a_member_named_if_and_an_object_key_are_not_constructs() {
        let src = "function m(o) {\n  o.if(1);\n  const p = { if: 1, for: 2 };\n  return p;\n}\n";
        assert_eq!(of(src, "m"), Vec::<(String, usize, usize)>::new());
    }
}
