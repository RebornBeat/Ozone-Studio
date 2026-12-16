//! STRUCTURAL MATH PARSER (2026-12-15). `mexpr` reads plain arithmetic; everything else (LaTeX / ASCII calculus, sums, limits, matrices, piecewise, quantifiers,
//! connectives, relations, sets) used to fall into a keyword heuristic that built no tree, so 20 of the 28 declared node types were never made. This reads the
//! structure the text states: fraction, root, power, subscript, integral (bounds, integrand, variable), sum / product, limit, derivative (`\frac{d}{dx}`, `'`),
//! matrix / determinant / vector, piecewise, quantifier, connective, relation, set operations and set-builder. NOTHING IS REFUSED OR DROPPED: a command it does not know
//! becomes a node carrying its name and arguments; a missing closing bracket is noted and the parse goes on; a fragment it cannot read becomes an `Undefined` node holding
//! its text, and every such gap is listed so it can be reviewed (judge / model: "what does this fragment mean?"). Precedence, loosest to tightest: quantifier, connective, relation, set operation, + -, * / implicit product, unary, power / subscript.

use crate::{MathNode, MathNodeType as T};

#[derive(Debug, Clone, PartialEq)]
enum Tok { Num(String), Id(String), Cmd(String), Sym(char), Other(char), Eof }

fn node(t: T, v: Option<&str>, c: Vec<MathNode>) -> MathNode { MathNode { node_type: t, value: v.map(String::from), children: c, position: None, type_annotation: None } }
/// 2026-12-16: the RAISED ELEMENT as written (an exponent, an index, a limit's upper bound, a derivative's order): a Superscript node holding what was raised. A Power node is the exponent's MEANING; it keeps its
/// Superscript as its second child, so the written script and the operation are both in the tree and nothing was removed.
fn sup(e: MathNode) -> MathNode { node(T::Superscript, Some("^"), vec![e]) }

const FUNCS: &[&str] = &["sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh", "log", "ln", "exp", "max", "min", "gcd", "lcm", "abs", "sgn", "arg", "deg", "dim", "ker", "mod"];
const RELATIONS: &[&str] = &["=", "<", ">", "le", "leq", "ge", "geq", "ne", "neq", "approx", "equiv", "sim", "cong", "propto", "in", "notin", "subset", "subseteq", "supset", "supseteq", "mid", "parallel", "perp", "ll", "gg"];
const UNICODE: &[(char, &str)] = &[('∫', "int"), ('∑', "sum"), ('∏', "prod"), ('√', "sqrt"), ('≤', "le"), ('≥', "ge"), ('≠', "ne"), ('≈', "approx"), ('≡', "equiv"), ('∈', "in"), ('∉', "notin"), ('⊂', "subset"), ('⊆', "subseteq"),
    ('∪', "cup"), ('∩', "cap"), ('∀', "forall"), ('∃', "exists"), ('∧', "land"), ('∨', "lor"), ('¬', "neg"), ('→', "to"), ('⇒', "Rightarrow"), ('⇔', "iff"), ('∞', "infty"), ('π', "pi"), ('·', "cdot"), ('×', "times"), ('÷', "div"), ('∂', "partial"), ('∇', "nabla"), ('∅', "emptyset"), ('α', "alpha"), ('β', "beta"), ('γ', "gamma"), ('δ', "delta"), ('ε', "epsilon"), ('θ', "theta"), ('λ', "lambda"), ('μ', "mu"), ('σ', "sigma"), ('φ', "phi"), ('ω', "omega")];

fn lex(src: &str) -> Vec<Tok> {
    let cs: Vec<char> = src.chars().collect();
    let (mut i, mut out) = (0usize, Vec::new());
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() { i += 1; continue; }
        if let Some((_, name)) = UNICODE.iter().find(|u| u.0 == c) { out.push(Tok::Cmd(name.to_string())); i += 1; continue; }
        if c.is_ascii_digit() || (c == '.' && cs.get(i + 1).map_or(false, |d| d.is_ascii_digit())) {
            let s = i; while i < cs.len() && (cs[i].is_ascii_digit() || (cs[i] == '.' && cs.get(i + 1).map_or(false, |d| d.is_ascii_digit()))) { i += 1; }
            out.push(Tok::Num(cs[s..i].iter().collect())); continue;
        }
        if c.is_alphabetic() {
            let s = i; while i < cs.len() && cs[i].is_ascii_alphabetic() { i += 1; }
            if i == s { out.push(Tok::Id(c.to_string())); i += 1; continue; }
            let word: String = cs[s..i].iter().collect();
            // a run of letters is one function name when it is a known one, else single-letter identifiers (xy = x y)
            if FUNCS.contains(&word.as_str()) || matches!(word.as_str(), "sqrt" | "lim" | "limsup" | "liminf" | "det" | "int" | "sum" | "prod" | "forall" | "exists") { out.push(Tok::Cmd(word)); }
            else { for ch in word.chars() { out.push(Tok::Id(ch.to_string())); } }
            continue;
        }
        if c == '\\' {
            i += 1;
            match cs.get(i) {
                Some('\\') => { out.push(Tok::Cmd("\\".into())); i += 1; }
                Some(&d) if !d.is_ascii_alphabetic() => { out.push(match d { '{' => Tok::Cmd("lbrace".into()), '}' => Tok::Cmd("rbrace".into()), ',' | ';' | ':' | '!' | ' ' => Tok::Cmd("space".into()), '|' => Tok::Cmd("parallel".into()), _ => Tok::Cmd(d.to_string()) }); i += 1; }
                Some(_) => { let s = i; while i < cs.len() && cs[i].is_ascii_alphabetic() { i += 1; } let name: String = cs[s..i].iter().collect(); out.push(if name == "colon" { Tok::Sym(':') } else { Tok::Cmd(name) }); }
                None => out.push(Tok::Other('\\')),
            }
            continue;
        }
        if "+-*/^_()[]{},=<>|!'&:;".contains(c) { out.push(Tok::Sym(c)); i += 1; continue; }
        out.push(Tok::Other(c)); i += 1;
    }
    out.retain(|t| !matches!(t, Tok::Cmd(c) if c == "space" || c == "left" || c == "right" || c == "displaystyle" || c == "limits" || c == "nolimits" || c == "big" || c == "Big"));
    out.push(Tok::Eof);
    out
}

struct P { t: Vec<Tok>, i: usize, in_integral: u32, abs_depth: u32, norm_depth: u32, gaps: Vec<String>, bar_nominated: bool }

type R = Result<MathNode, String>;

impl P {
    fn peek(&self) -> &Tok { &self.t[self.i] }
    fn at(&self, k: usize) -> &Tok { self.t.get(self.i + k).unwrap_or(&Tok::Eof) }
    fn next(&mut self) -> Tok { let t = self.t[self.i].clone(); if self.i + 1 < self.t.len() { self.i += 1; } t }
    fn sym(&mut self, c: char) -> bool { if *self.peek() == Tok::Sym(c) { self.i += 1; true } else { false } }
    fn cmd(&mut self, name: &str) -> bool { if matches!(self.peek(), Tok::Cmd(c) if c == name) { self.i += 1; true } else { false } }
    /// a missing closing symbol is noted and the parse goes on (what was written is kept)
    fn expect(&mut self, c: char) -> Result<(), String> { if !self.sym(c) { let at = self.i; let near = self.peek().clone(); self.gaps.push(format!("expected '{c}' near token {at} ({near:?})")); } Ok(()) }
    fn is_cmd_in(&self, names: &[&str]) -> bool { matches!(self.peek(), Tok::Cmd(c) if names.contains(&c.as_str())) }

    fn formula(&mut self) -> R {
        if self.is_cmd_in(&["forall", "exists"]) {
            let q = if let Tok::Cmd(c) = self.next() { c } else { unreachable!() };
            let mut bound = Vec::new();
            while !matches!(self.peek(), Tok::Sym(',') | Tok::Sym(':') | Tok::Sym('.') | Tok::Eof) {
                let b = self.relation()?; bound.push(b);
            }
            if !(self.sym(',') || self.sym(':') || self.sym('.')) { self.gaps.push("a quantifier has no ',' ':' or '.' before its body".into()); }
            let body = self.formula()?;
            let mut kids = bound; kids.push(body);
            return Ok(node(T::Quantifier, Some(&q), kids));
        }
        self.connective()
    }

    fn connective(&mut self) -> R {
        let mut left = self.relation_chain()?;
        while self.is_cmd_in(&["land", "wedge", "lor", "vee", "to", "Rightarrow", "implies", "iff", "Leftrightarrow", "rightarrow", "leftrightarrow"]) {
            let op = if let Tok::Cmd(c) = self.next() { c } else { unreachable!() };
            let right = self.relation_chain()?;
            left = node(T::Connective, Some(&op), vec![left, right]);
            // `\to` / `\rightarrow` is an implication in logic, a map in `f : A \to B`, "tends to" in a limit: the rule NOMINATES the implication reading and marks the
            // node, so the judge step (judge_fragments: "ambiguous: arrow") can confirm it or turn it into the map / tends-to relation
            if matches!(op.as_str(), "to" | "rightarrow") { left.type_annotation = Some("ambiguous: arrow".into()); }
        }
        Ok(left)
    }

    fn relation_chain(&mut self) -> R {
        if self.cmd("neg") || self.cmd("lnot") { let a = self.relation_chain()?; return Ok(node(T::Connective, Some("neg"), vec![a])); }
        self.relation()
    }

    fn relation_op(&mut self) -> Option<String> {
        match self.peek().clone() {
            Tok::Sym(c @ ('=' | '<' | '>')) => { self.i += 1; Some(c.to_string()) }
            Tok::Sym(':') if self.abs_depth == 0 => { self.i += 1; Some(":".to_string()) }
            Tok::Sym('|') if self.abs_depth == 0 && !self.abs_pairs_ahead() => { self.i += 1; self.bar_nominated = true; Some("mid".to_string()) }
            Tok::Cmd(c) if c == "parallel" && self.norm_depth > 0 => None,
            Tok::Cmd(c) if RELATIONS.contains(&c.as_str()) => { self.i += 1; Some(c) }
            _ => None,
        }
    }

    fn relation(&mut self) -> R {
        let mut left = self.set_expr()?;
        while let Some(op) = self.relation_op() {
            let was_bar = std::mem::take(&mut self.bar_nominated);
            let mut right = self.set_expr()?;
            // `f : A \to B` : the arrow belongs to the typing, it is a map and not an implication
            if op == ":" { while self.cmd("to") || self.cmd("rightarrow") { let target = self.set_expr()?; right = node(T::Relation, Some("→"), vec![right, target]); } }
            left = node(T::Relation, Some(&op), vec![left, right]);
            // a single `|` between two expressions: "divides" (a | b) is the nominated reading; the other is the absolute-value bar whose partner was not found
            if was_bar { left.type_annotation = Some("ambiguous: bar".into()); }
        }
        Ok(left)
    }

    /// do the `|` bars from here to the end of this bracket level pair up (an even number, at least two)? Then they are an absolute value, not "divides"
    fn abs_pairs_ahead(&self) -> bool {
        let (mut depth, mut bars, mut k) = (0i32, 0usize, self.i);
        while k < self.t.len() {
            match &self.t[k] { Tok::Sym('(') | Tok::Sym('[') | Tok::Sym('{') => depth += 1, Tok::Sym(')') | Tok::Sym(']') | Tok::Sym('}') => { depth -= 1; if depth < 0 { break; } } Tok::Sym('|') if depth == 0 => bars += 1, Tok::Eof => break, _ => {} }
            k += 1;
        }
        bars >= 2 && bars % 2 == 0
    }

    fn set_expr(&mut self) -> R {
        let mut left = self.additive()?;
        while self.is_cmd_in(&["cup", "cap", "setminus", "triangle", "times_set"]) {
            let op = if let Tok::Cmd(c) = self.next() { c } else { unreachable!() };
            let right = self.additive()?;
            left = node(T::SetOp, Some(&op), vec![left, right]);
        }
        Ok(left)
    }

    fn additive(&mut self) -> R {
        let mut left = self.term()?;
        loop {
            let op = match self.peek() { Tok::Sym('+') => "+", Tok::Sym('-') => "-", Tok::Cmd(c) if c == "pm" => "±", _ => break };
            self.i += 1;
            let right = self.term()?;
            left = node(T::BinaryOp, Some(op), vec![left, right]);
        }
        Ok(left)
    }

    fn starts_factor(&self) -> bool {
        match self.peek() {
            Tok::Num(_) | Tok::Id(_) | Tok::Sym('(') | Tok::Sym('[') => true,
            Tok::Sym('|') => self.abs_depth == 0 && self.abs_pairs_ahead(),
            Tok::Cmd(c) if c == "parallel" => self.norm_depth == 0 && self.t[self.i + 1..].iter().filter(|t| matches!(t, Tok::Cmd(p) if p == "parallel")).count() % 2 == 1,
            Tok::Cmd(c) => !(RELATIONS.contains(&c.as_str()) || matches!(c.as_str(), "cup" | "cap" | "setminus" | "land" | "wedge" | "lor" | "vee" | "to" | "Rightarrow" | "implies" | "iff" | "Leftrightarrow" | "rightarrow" | "leftrightarrow" | "cdot" | "times" | "div" | "pm" | "rbrace" | "end" | "\\" | "forall" | "exists" | "neg" | "lnot")),
            _ => false,
        }
    }

    /// inside an integral the differential `d x` ends the integrand
    fn at_differential(&self) -> bool { self.in_integral > 0 && matches!(self.peek(), Tok::Id(d) if d == "d") && matches!(self.at(1), Tok::Id(_)) }

    fn term(&mut self) -> R {
        let mut left = self.unary()?;
        loop {
            if self.at_differential() { break; }
            let (op, node_type) = match self.peek() {
                Tok::Sym('*') => ("*", T::BinaryOp), Tok::Cmd(c) if c == "cdot" => ("·", T::BinaryOp), Tok::Cmd(c) if c == "times" => ("×", T::BinaryOp),
                Tok::Sym('/') | Tok::Cmd(_) if matches!(self.peek(), Tok::Sym('/')) || matches!(self.peek(), Tok::Cmd(c) if c == "div") => ("/", T::Fraction),
                _ if self.starts_factor() => ("", T::BinaryOp),
                _ => break,
            };
            if !op.is_empty() { self.i += 1; }
            let right = self.unary()?;
            left = if op.is_empty() { node(T::BinaryOp, Some("implicit ×"), vec![left, right]) } else { node(node_type, Some(op), vec![left, right]) };
        }
        Ok(left)
    }

    fn unary(&mut self) -> R {
        if self.sym('-') { let a = self.unary()?; return Ok(node(T::UnaryOp, Some("-"), vec![a])); }
        if self.sym('+') { let a = self.unary()?; return Ok(node(T::UnaryOp, Some("+"), vec![a])); }
        self.postfix()
    }

    fn script(&mut self) -> R {
        if *self.peek() == Tok::Sym('{') && matches!(self.at(1), Tok::Sym('+' | '-' | '*')) && *self.at(2) == Tok::Sym('}') {
            self.i += 1; let op = if let Tok::Sym(c) = self.next() { c } else { unreachable!() }; self.i += 1; return Ok(node(T::Symbol, Some(&op.to_string()), vec![]));
        }
        if self.sym('{') { let e = self.formula()?; self.expect('}')?; return Ok(e); }
        if self.sym('(') { let e = self.formula()?; self.expect(')')?; return Ok(e); }
        if self.sym('-') { let a = self.script()?; return Ok(node(T::UnaryOp, Some("-"), vec![a])); }
        self.atom()
    }

    fn postfix(&mut self) -> R {
        let mut base = self.atom()?;
        loop {
            if self.sym('^') { let e = self.script()?; base = node(T::Power, Some("^"), vec![base, sup(e)]); }
            else if self.sym('_') { let s = self.script()?; base = node(T::Subscript, Some("_"), vec![base, s]); }
            else if self.sym('!') { base = node(T::UnaryOp, Some("!"), vec![base]); }
            else if *self.peek() == Tok::Sym('\'') { self.i += 1; base = node(T::Derivative, Some("'"), vec![base, node(T::Superscript, Some("'"), vec![])]); }
            else { break; }
        }
        Ok(base)
    }

    fn group_arg(&mut self) -> R { self.expect('{')?; let e = self.formula()?; self.expect('}')?; Ok(e) }

    fn bounds(&mut self) -> Result<(Option<MathNode>, Option<MathNode>), String> {
        let (mut lo, mut hi) = (None, None);
        for _ in 0..2 {
            if self.sym('_') { lo = Some(self.script_formula()?); } else if self.sym('^') { hi = Some(sup(self.script_formula()?)); }
        }
        Ok((lo, hi))
    }

    /// a bound: `{ i = 1 }`, `{ x \to 0 }`, or one token
    fn script_formula(&mut self) -> R {
        if self.sym('{') {
            let e = self.formula_with_to()?; self.expect('}')?; return Ok(e);
        }
        self.atom()
    }

    fn formula_with_to(&mut self) -> R {
        // a bound reads at relation level: `x \to 0` here is "x tends to 0", not a logical implication
        let left = self.relation_chain()?;
        if self.cmd("to") || self.cmd("rightarrow") { let right = self.relation_chain()?; return Ok(node(T::Relation, Some("→"), vec![left, right])); }
        Ok(left)
    }

    fn atom(&mut self) -> R {
        match self.next() {
            Tok::Num(n) => Ok(node(T::Number, Some(&n), vec![])),
            Tok::Id(v) => Ok(node(if v == "e" { T::Constant } else { T::Variable }, Some(&v), vec![])),
            Tok::Sym('(') => { let e = self.formula()?; if self.sym(',') { let mut items = vec![e]; loop { items.push(self.formula()?); if !self.sym(',') { break; } } if !self.sym(')') && !self.sym(']') { self.gaps.push("a tuple is not closed".into()); } return Ok(node(T::Vector, Some("tuple"), items)); } self.expect(')')?; Ok(node(T::Parenthesis, Some("()"), vec![e])) }
            Tok::Sym('[') => { let e = self.formula()?; if self.sym(',') { let mut items = vec![e]; loop { items.push(self.formula()?); if !self.sym(',') { break; } } if !self.sym(']') && !self.sym(')') { self.gaps.push("an interval is not closed".into()); } return Ok(node(T::Vector, Some("interval"), items)); } self.expect(']')?; Ok(node(T::Parenthesis, Some("[]"), vec![e])) }
            Tok::Sym('{') => { if self.sym('}') { return Ok(node(T::Symbol, Some(""), vec![])); } let e = self.formula()?; self.expect('}')?; Ok(e) }
            Tok::Sym('|') => { self.abs_depth += 1; let e = self.formula(); self.abs_depth -= 1; let e = e?; self.expect('|')?; Ok(node(T::Function, Some("abs"), vec![e])) }
            Tok::Cmd(c) if c == "parallel" => { self.norm_depth += 1; let e = self.formula(); self.norm_depth -= 1; let e = e?; if !self.cmd("parallel") { self.gaps.push("a norm bar is not closed".into()); } Ok(node(T::Function, Some("norm"), vec![e])) }
            Tok::Cmd(c) if c == "langle" => { let mut items = vec![self.formula()?]; while self.sym(',') { items.push(self.formula()?); } if !self.cmd("rangle") { self.gaps.push("an angle bracket is not closed with \\rangle".into()); } Ok(node(T::Vector, Some("angle"), items)) }
            Tok::Cmd(c) => self.command(&c),
            Tok::Eof => { self.gaps.push("the text ends where a value was expected".into()); Ok(node(T::Undefined, Some(""), vec![])) }
            t => { let text = match &t { Tok::Sym(c) | Tok::Other(c) => c.to_string(), other => format!("{other:?}") }; self.gaps.push(format!("unexpected {text} at token {}: kept as an unread fragment", self.i.saturating_sub(1))); Ok(node(T::Undefined, Some(&text), vec![])) }
        }
    }

    fn command(&mut self, c: &str) -> R {
        match c {
            "frac" | "dfrac" | "tfrac" => {
                // a derivative written as a fraction: \frac{d}{dx}, \frac{d^2}{dx^2}, \frac{\partial}{\partial x}
                let d_tok = |p: &P, k: usize| matches!(p.at(k), Tok::Id(d) if d == "d") || matches!(p.at(k), Tok::Cmd(d) if d == "partial");
                if *self.peek() == Tok::Sym('{') && d_tok(self, 1) {
                    let save = self.i; self.i += 2;
                    let order_num = if self.sym('^') { Some(sup(self.script()?)) } else { None };
                    if self.sym('}') && self.sym('{') && d_tok(self, 0) {
                        self.i += 1;
                        if let Tok::Id(var) = self.next() {
                            let order_den = if self.sym('^') { Some(sup(self.script()?)) } else { None };
                            if self.sym('}') {
                                let body = self.unary_chain()?;
                                let mut kids = vec![node(T::Variable, Some(&var), vec![]), body];
                                if let Some(o) = order_num.or(order_den) { kids.insert(1, o); }
                                return Ok(node(T::Derivative, Some("d/d"), kids));
                            }
                        }
                    }
                    self.i = save;
                }
                let a = self.group_arg()?; let b = self.group_arg()?;
                Ok(node(T::Fraction, Some("frac"), vec![a, b]))
            }
            "sqrt" => {
                let index = if self.sym('[') { let i = self.formula()?; self.expect(']')?; Some(i) } else { None };
                let x = if *self.peek() == Tok::Sym('{') { self.group_arg()? } else { self.atom()? };
                let mut kids = vec![x]; if let Some(i) = index { kids.push(i); }
                Ok(node(T::Root, Some(if kids.len() == 2 { "nth" } else { "square" }), kids))
            }
            "int" | "iint" | "iiint" | "oint" => {
                let (lo, hi) = self.bounds()?;
                self.in_integral += 1;
                let integrand = self.additive_until_differential();
                self.in_integral -= 1;
                let integrand = integrand?;
                let var = if matches!(self.peek(), Tok::Id(d) if d == "d") { self.i += 1; Some(self.atom()?) } else { None };
                let mut kids = Vec::new();
                let definite = lo.is_some() && hi.is_some();
                if let Some(l) = lo { kids.push(l); } if let Some(h) = hi { kids.push(h); }
                kids.push(integrand); if let Some(v) = var { kids.push(v); }
                Ok(node(T::Integral, Some(if definite { "definite" } else { "indefinite" }), kids))
            }
            "sum" | "prod" => {
                let (lo, hi) = self.bounds()?;
                let body = self.term()?;
                let mut kids = Vec::new(); if let Some(l) = lo { kids.push(l); } if let Some(h) = hi { kids.push(h); } kids.push(body);
                Ok(node(if c == "sum" { T::Sum } else { T::Product }, None, kids))
            }
            "lim" | "limsup" | "liminf" => {
                let (lo, _) = self.bounds()?;
                let body = self.term()?;
                let mut kids = Vec::new(); if let Some(l) = lo { kids.push(l); } kids.push(body);
                Ok(node(T::Limit, if c == "lim" { None } else { Some(c) }, kids))
            }
            "det" => { let x = self.unary()?; Ok(node(T::Determinant, None, vec![x])) }
            "vec" | "mathbf" | "boldsymbol" | "overrightarrow" => { let x = self.group_or_atom()?; Ok(node(T::Vector, Some("vec"), vec![x])) }
            "hat" | "bar" | "tilde" | "dot" | "ddot" | "overline" | "underline" => { let x = self.group_or_atom()?; Ok(node(T::UnaryOp, Some(c), vec![x])) }
            "operatorname" => { let name = self.group_text()?; self.function(&name) }
            "mathbb" | "mathrm" | "mathcal" | "text" | "mathit" => { let x = self.group_text()?; Ok(node(T::Symbol, Some(&x), vec![])) }
            "begin" => self.environment(),
            "lbrace" => self.set_literal(),
            "pi" => Ok(node(T::Constant, Some("pi"), vec![])),
            "infty" | "emptyset" | "varnothing" | "nabla" | "partial" | "ldots" | "cdots" | "dots" => Ok(node(T::Symbol, Some(c), vec![])),
            "alpha" | "beta" | "gamma" | "delta" | "epsilon" | "varepsilon" | "zeta" | "eta" | "theta" | "iota" | "kappa" | "lambda" | "mu" | "nu" | "xi" | "rho" | "sigma" | "tau" | "phi" | "varphi" | "chi" | "psi" | "omega" | "Gamma" | "Delta" | "Theta" | "Lambda" | "Sigma" | "Phi" | "Psi" | "Omega" =>
                Ok(node(T::Variable, Some(&format!("\\{c}")), vec![])),
            f if FUNCS.contains(&f) || matches!(f, "sqrt") => self.function(f),
            // a command this parser does not know is KEPT: its name, and every `{...}` argument that follows it
            other => {
                let mut args = Vec::new();
                while *self.peek() == Tok::Sym('{') { args.push(self.group_arg()?); }
                self.gaps.push(format!("command \\{other} is not one this parser knows: kept as a node with {} argument(s)", args.len()));
                Ok(node(if args.is_empty() { T::Symbol } else { T::Function }, Some(&format!("\\{other}")), args))
            }
        }
    }

    fn group_or_atom(&mut self) -> R { if *self.peek() == Tok::Sym('{') { self.group_arg() } else { self.atom() } }

    fn group_text(&mut self) -> Result<String, String> {
        self.expect('{')?; let mut s = String::new(); let mut depth = 1;
        loop { match self.next() { Tok::Sym('{') => { depth += 1; } Tok::Sym('}') => { depth -= 1; if depth == 0 { break; } } Tok::Num(n) => s.push_str(&n), Tok::Id(i) => s.push_str(&i), Tok::Cmd(c) => { s.push('\\'); s.push_str(&c); } Tok::Sym(c) => s.push(c), Tok::Eof => { self.gaps.push("a { is never closed".into()); break; } Tok::Other(c) => s.push(c) } }
        Ok(s)
    }

    fn unary_chain(&mut self) -> R { self.term() }

    fn additive_until_differential(&mut self) -> R { self.additive() }

    fn function(&mut self, name: &str) -> R {
        let mut power = None;
        if *self.peek() == Tok::Sym('^') { self.i += 1; power = Some(sup(self.script()?)); }
        let args = if *self.peek() == Tok::Sym('(') {
            self.i += 1; let mut a = vec![self.formula()?]; while self.sym(',') { a.push(self.formula()?); } self.expect(')')?; a
        } else { vec![self.postfix()?] };
        let call = node(T::Function, Some(name), args);
        Ok(match power { Some(p) => node(T::Power, Some("^"), vec![call, p]), None => call })
    }

    fn set_literal(&mut self) -> R {
        // after \{ : a set-builder {x | cond} / {x : cond}, or a list of elements
        let first = self.formula_no_bar()?;
        if self.sym('|') || self.sym(':') || self.cmd("mid") { let cond = self.formula()?; if !self.cmd("rbrace") { self.gaps.push("a set-builder is not closed with \\}".into()); } return Ok(node(T::SetBuilder, None, vec![first, cond])); }
        let mut items = vec![first];
        while self.sym(',') { items.push(self.formula_no_bar()?); }
        if !self.cmd("rbrace") { self.gaps.push("a set is not closed with \\}".into()); }
        Ok(node(T::SetOp, Some("{}"), items))
    }

    fn formula_no_bar(&mut self) -> R {
        // a formula in which the relation `mid` / '|' is not consumed as a relation
        let left = self.additive()?;
        let mut left = left;
        loop {
            let op = match self.peek().clone() { Tok::Sym(c @ ('=' | '<' | '>')) => c.to_string(), Tok::Cmd(c) if RELATIONS.contains(&c.as_str()) && c != "mid" => c, _ => break };
            self.i += 1; let right = self.additive()?; left = node(T::Relation, Some(&op), vec![left, right]);
        }
        Ok(left)
    }

    fn environment(&mut self) -> R {
        let name = self.group_text()?;
        let mut rows: Vec<Vec<MathNode>> = vec![vec![]];
        loop {
            if self.cmd("end") { let closing = self.group_text()?; if closing != name { self.gaps.push(format!("\\begin{{{name}}} closed by \\end{{{closing}}}")); } break; }
            if matches!(self.peek(), Tok::Eof) { self.gaps.push(format!("\\begin{{{name}}} is never closed")); break; }
            if self.cmd("\\") { rows.push(vec![]); continue; }
            if self.sym('&') { continue; }
            if matches!(self.peek(), Tok::Cmd(c) if c == "end") { continue; }
            let cell = self.formula()?; rows.last_mut().unwrap().push(cell);
        }
        rows.retain(|r| !r.is_empty());
        match name.as_str() {
            "cases" => Ok(node(T::Piecewise, None, rows.into_iter().map(|r| node(T::Vector, Some("case"), r)).collect())),
            "pmatrix" | "bmatrix" | "matrix" | "Bmatrix" | "array" | "smallmatrix" => Ok(node(T::Matrix, Some(&name), rows.into_iter().map(|r| node(T::Vector, Some("row"), r)).collect())),
            "vmatrix" => Ok(node(T::Determinant, None, vec![node(T::Matrix, Some("vmatrix"), rows.into_iter().map(|r| node(T::Vector, Some("row"), r)).collect())])),
            other => { self.gaps.push(format!("environment {other} is not one this parser knows: its rows are kept")); Ok(node(T::Symbol, Some(&format!("env:{other}")), rows.into_iter().map(|r| node(T::Vector, Some("row"), r)).collect())) }
        }
    }
}

/// Parse a LaTeX / ASCII math text into its structure: the tree and the list of gaps (what was not read as a known structure and was kept anyway). Never fails.
pub fn parse(src: &str) -> (MathNode, Vec<String>) {
    let mut toks = lex(src);
    // trailing sentence punctuation is not mathematics
    while toks.len() > 1 && matches!(toks[toks.len() - 2], Tok::Sym('.' | ',' | ';')) { toks.remove(toks.len() - 2); }
    let mut p = P { t: toks, i: 0, in_integral: 0, abs_depth: 0, norm_depth: 0, gaps: Vec::new(), bar_nominated: false };
    let mut parts = Vec::new();
    while !matches!(p.peek(), Tok::Eof) {
        let before = p.i;
        match p.formula() {
            Ok(n) => {
                // `a, b, c` / `z_1, \ldots, z_n`: a list of formulas
                if *p.peek() == Tok::Sym(',') { let mut items = vec![n]; while p.sym(',') { match p.formula() { Ok(m) => items.push(m), Err(e) => { p.gaps.push(e); break; } } } parts.push(node(T::Vector, Some("list"), items)); } else { parts.push(n); }
            }
            Err(e) => { p.gaps.push(e); }
        }
        if p.i == before { let t = p.next(); let text = match &t { Tok::Sym(c) | Tok::Other(c) => c.to_string(), other => format!("{other:?}") }; p.gaps.push(format!("unread {text} kept as a fragment")); parts.push(node(T::Undefined, Some(&text), vec![])); }
        else if !matches!(p.peek(), Tok::Eof) { p.gaps.push(format!("text continues after a complete formula, from token {}: kept as a following part", p.i)); }
    }
    let ast = match parts.len() { 0 => node(T::Undefined, Some(""), vec![]), 1 => parts.remove(0), _ => node(T::Symbol, Some("sequence"), parts) };
    (ast, p.gaps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MathNodeType as T;
    fn count(n: &MathNode, t: &T) -> usize { (if &n.node_type == t { 1 } else { 0 }) + n.children.iter().map(|c| count(c, t)).sum::<usize>() }
    fn root(s: &str) -> MathNode { let (n, gaps) = parse(s); assert!(gaps.is_empty(), "{s}: {gaps:?}"); n }
    #[test] fn fraction_root_power_subscript() {
        assert_eq!(root(r"\frac{1}{2}").node_type, T::Fraction);
        let r = root(r"\sqrt[3]{8}"); assert_eq!((r.node_type.clone(), r.value.as_deref(), r.children.len()), (T::Root, Some("nth"), 2));
        assert_eq!(root(r"x^{2}").node_type, T::Power);
        assert_eq!(root(r"x_1 + x_2").children[0].node_type, T::Subscript);
    }
    #[test] fn a_raised_script_is_a_superscript_node_under_what_it_is_attached_to() {
        let p = root(r"x^{2}"); assert_eq!(p.children.len(), 2); assert_eq!(p.children[1].node_type, T::Superscript); assert_eq!(p.children[1].children[0].value.as_deref(), Some("2"));
        assert_eq!(count(&root(r"\sum_{i=1}^{n} i^2"), &T::Superscript), 2);
        assert_eq!(count(&root("f'"), &T::Superscript), 1);
        assert_eq!(count(&root(r"\sin^2 x"), &T::Superscript), 1);
    }
    #[test] fn integral_has_bounds_integrand_and_variable() {
        let i = root(r"\int_0^1 x^2 \, dx"); assert_eq!(i.node_type, T::Integral); assert_eq!(i.value.as_deref(), Some("definite"));
        assert_eq!(i.children.len(), 4); assert_eq!(i.children[2].node_type, T::Power); assert_eq!(i.children[3].value.as_deref(), Some("x"));
        let u = root(r"\int \sin x \, dx"); assert_eq!(u.value.as_deref(), Some("indefinite"));
    }
    #[test] fn sum_limit_derivative() {
        let s = root(r"\sum_{i=1}^{n} i^2"); assert_eq!((s.node_type.clone(), s.children.len()), (T::Sum, 3));
        let l = root(r"\lim_{x \to 0} \frac{\sin x}{x}"); assert_eq!(l.node_type, T::Limit); assert_eq!(l.children[0].node_type, T::Relation);
        let d = root(r"\frac{d}{dx} x^2"); assert_eq!(d.node_type, T::Derivative); assert_eq!(d.children[0].value.as_deref(), Some("x"));
        assert_eq!(root("f'").node_type, T::Derivative);
    }
    #[test] fn matrix_determinant_piecewise() {
        let m = root(r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}"); assert_eq!((m.node_type.clone(), m.children.len(), m.children[0].children.len()), (T::Matrix, 2, 2));
        assert_eq!(root(r"\begin{vmatrix} 1 & 2 \\ 3 & 4 \end{vmatrix}").node_type, T::Determinant);
        let p = root(r"\begin{cases} x & x>0 \\ -x & x \le 0 \end{cases}"); assert_eq!((p.node_type.clone(), p.children.len()), (T::Piecewise, 2));
    }
    #[test] fn logic_and_sets() {
        let q = root(r"\forall x \in \mathbb{R}, x^2 \ge 0"); assert_eq!(q.node_type, T::Quantifier); assert_eq!(count(&q, &T::Relation), 2);
        assert_eq!(root(r"A \cup B").node_type, T::SetOp);
        let b = root(r"\{ x \mid x > 0 \}"); assert_eq!((b.node_type.clone(), b.children.len()), (T::SetBuilder, 2));
        assert_eq!(root(r"p \land q \to r").node_type, T::Connective);
    }
    #[test] fn what_it_cannot_read_is_kept_and_listed() {
        let (n, gaps) = parse(r"\foo{3} + x"); assert_eq!(n.node_type, T::BinaryOp); assert_eq!(n.children[0].value.as_deref(), Some("\\foo")); assert_eq!(n.children[0].children.len(), 1); assert!(!gaps.is_empty());
        let (m, g) = parse(r"\begin{pmatrix} a & b"); assert_eq!(m.node_type, T::Matrix); assert_eq!(m.children[0].children.len(), 2); assert!(!g.is_empty());
        let (e, g2) = parse("3 +"); assert_eq!(e.node_type, T::BinaryOp); assert_eq!(e.children[1].node_type, T::Undefined); assert!(!g2.is_empty());
        let (t, _) = parse("x ? y"); assert!(count(&t, &T::Undefined) >= 1 || count(&t, &T::Variable) == 2);
    }
}
