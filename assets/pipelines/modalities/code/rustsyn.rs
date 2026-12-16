//! NATIVE exact Rust parsing for the code pipeline (written 2026-11-25; EDITED; compiles and unit tests pass, 2026-12-14) — `syn` 2 (full grammar) replaces tree-sitter-rust in graph-mcp
//! extractors/codegraph.py and the code pipeline's regex path for Rust. Output per function (free fns, impl methods, trait default methods, nested fns as their own
//! entries): name, 1-based line, line count, cyclomatic complexity (1 + if / while / for / loop / each match arm beyond the first / `?` / && / ||, closures counted
//! with their enclosing fn — stated), called names (function-call paths' last segment and method names; plus `name(` inside macro token trees, as the tree-sitter
//! path did, because tests call code inside assert!/assert_eq!), the owning impl type, and is_test (#[test] / #[tokio::test] attribute or a `test` name prefix).
use syn::visit::Visit;
#[derive(Debug, Clone, serde::Serialize)]
pub struct RFlow { pub from: String, pub to: String, pub flow_type: String, pub line: usize }
#[derive(Debug, Clone, serde::Serialize)]
pub struct RFn { pub params: Vec<(String, Option<String>)>, pub returns: Option<String>, pub is_async: bool, pub is_pub: bool, pub doc: Option<String>, pub flows: Vec<RFlow>, /// control-flow blocks in the body: (kind, first line, last line); closures are counted into their function, as for complexity
    pub blocks: Vec<(String, usize, usize)>, pub name: String, /// line of the function name itself (`line` is where the item starts: attributes and doc comment included)
    pub name_line: usize, pub line: usize, pub lines: usize, pub complexity: usize, pub calls: Vec<String>, pub owner: Option<String>, pub is_test: bool }
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct RFile { /// every `struct` / `enum` / `trait` / `union` with its first and last line
    pub type_spans: Vec<(String, String, usize, usize, bool)>, /// every `use` item: the paths it names and its line
    pub use_items: Vec<(Vec<String>, usize)>, pub functions: Vec<RFn>, pub types: Vec<(String, String, usize)>, pub uses: Vec<String>, pub error: Option<String> }

struct Body { /// 2026-12-16: control-flow blocks seen while walking the body: (kind, first line, last line)
    blocks: Vec<(String, usize, usize)>, cx: usize, calls: std::collections::BTreeSet<String>, owner: Option<String>, locals: std::collections::HashMap<String, String>,
    // DATA FLOW (spec §8 DataFlowGraph, 2026-12-01): tracked names (parameters + `let` / assigned locals), flows, and how many if / match arms enclose the current expression
    tracked: std::collections::BTreeSet<String>, flows: Vec<RFlow>, cond_depth: usize }
/// Tracked single-segment names READ by an expression (callee paths are not reads; call ARGUMENTS and method receivers are).
struct Reads<'t> { tracked: &'t std::collections::BTreeSet<String>, names: Vec<String> }
impl<'a, 't> Visit<'a> for Reads<'t> {
    fn visit_expr_path(&mut self, p: &'a syn::ExprPath) { if let Some(id) = p.path.get_ident() { let n = id.to_string(); if self.tracked.contains(&n) && !self.names.contains(&n) { self.names.push(n); } } }
    fn visit_expr_call(&mut self, e: &'a syn::ExprCall) { for a in &e.args { self.visit_expr(a); } }
}
impl Body {
    /// One flow per tracked name read in `rhs` into `target`. Type: Conditional (inside an if / match arm, or the rhs is an if / match), PassThrough (the rhs is exactly one tracked
    /// name), Transformation (call / method call / binary / unary / macro / cast), else Assignment (field / index / reference reads). Nothing is guessed for patterns other than a plain ident.
    fn flow(&mut self, target: &str, rhs: &syn::Expr, line: usize, also_self: bool) {
        let mut r = Reads { tracked: &self.tracked, names: Vec::new() }; r.visit_expr(rhs); let mut names = r.names;
        if also_self && self.tracked.contains(target) && !names.contains(&target.to_string()) { names.push(target.to_string()); }
        let rhs_cond = matches!(rhs, syn::Expr::If(_) | syn::Expr::Match(_));
        let single = matches!(rhs, syn::Expr::Path(p) if p.path.get_ident().is_some());
        let transform = also_self || matches!(rhs, syn::Expr::Call(_) | syn::Expr::MethodCall(_) | syn::Expr::Binary(_) | syn::Expr::Unary(_) | syn::Expr::Macro(_) | syn::Expr::Cast(_));
        let kind = if self.cond_depth > 0 || rhs_cond { "Conditional" } else if single { "PassThrough" } else if transform { "Transformation" } else { "Assignment" };
        for from in names { self.flows.push(RFlow { from, to: target.to_string(), flow_type: kind.to_string(), line }); }
        if target != "<return>" { self.tracked.insert(target.to_string()); }
    }
}
impl<'a> Visit<'a> for Body {
    fn visit_expr_if(&mut self, e: &'a syn::ExprIf) {
        { use syn::spanned::Spanned; let s = e.span(); self.blocks.push(("if".to_string(), s.start().line, s.end().line));
          if let Some((_, eb)) = &e.else_branch { if let syn::Expr::Block(b) = &**eb { let s = b.span(); self.blocks.push(("else".to_string(), s.start().line, s.end().line)); } } }
        self.cx += 1; self.cond_depth += 1; syn::visit::visit_expr_if(self, e); self.cond_depth -= 1; }
    fn visit_expr_while(&mut self, e: &'a syn::ExprWhile) { { use syn::spanned::Spanned; let s = e.span(); self.blocks.push(("while".to_string(), s.start().line, s.end().line)); } self.cx += 1; syn::visit::visit_expr_while(self, e); }
    fn visit_expr_for_loop(&mut self, e: &'a syn::ExprForLoop) { { use syn::spanned::Spanned; let s = e.span(); self.blocks.push(("for".to_string(), s.start().line, s.end().line)); } self.cx += 1; syn::visit::visit_expr_for_loop(self, e); }
    fn visit_expr_loop(&mut self, e: &'a syn::ExprLoop) { { use syn::spanned::Spanned; let s = e.span(); self.blocks.push(("loop".to_string(), s.start().line, s.end().line)); } self.cx += 1; syn::visit::visit_expr_loop(self, e); }
    fn visit_expr_match(&mut self, e: &'a syn::ExprMatch) { { use syn::spanned::Spanned; let s = e.span(); self.blocks.push(("match".to_string(), s.start().line, s.end().line)); } self.cx += e.arms.len().saturating_sub(1); self.cond_depth += 1; syn::visit::visit_expr_match(self, e); self.cond_depth -= 1; }
    fn visit_expr_try(&mut self, e: &'a syn::ExprTry) { self.cx += 1; syn::visit::visit_expr_try(self, e); }
    fn visit_expr_binary(&mut self, e: &'a syn::ExprBinary) {
        if matches!(e.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) { self.cx += 1; }
        // compound assignment (`x += rhs`): the target is read too
        if matches!(e.op, syn::BinOp::AddAssign(_) | syn::BinOp::SubAssign(_) | syn::BinOp::MulAssign(_) | syn::BinOp::DivAssign(_) | syn::BinOp::RemAssign(_) | syn::BinOp::BitXorAssign(_) | syn::BinOp::BitAndAssign(_) | syn::BinOp::BitOrAssign(_) | syn::BinOp::ShlAssign(_) | syn::BinOp::ShrAssign(_)) {
            if let syn::Expr::Path(p) = &*e.left { if let Some(id) = p.path.get_ident() { use syn::spanned::Spanned; let t = id.to_string(); let line = e.span().start().line; self.flow(&t, &e.right, line, true); } }
        }
        syn::visit::visit_expr_binary(self, e);
    }
    fn visit_expr_assign(&mut self, e: &'a syn::ExprAssign) {
        if let syn::Expr::Path(p) = &*e.left { if let Some(id) = p.path.get_ident() { use syn::spanned::Spanned; let t = id.to_string(); let line = e.span().start().line; self.flow(&t, &e.right, line, false); } }
        syn::visit::visit_expr_assign(self, e);
    }
    fn visit_expr_return(&mut self, e: &'a syn::ExprReturn) {
        if let Some(x) = &e.expr { use syn::spanned::Spanned; let line = e.span().start().line; self.flow("<return>", x, line, false); }
        syn::visit::visit_expr_return(self, e);
    }
    fn visit_expr_call(&mut self, e: &'a syn::ExprCall) { if let syn::Expr::Path(p) = &*e.func { if let Some(s) = p.path.segments.last() { self.calls.insert(s.ident.to_string()); } } syn::visit::visit_expr_call(self, e); }
    // F11 (EDITED 2026-11-25): a method call whose RECEIVER TYPE is knowable is recorded as `Type::method` (beside the bare name): `self.m()` → the impl owner; a local bound by
    // `let x: Type = …` or `let x = Type::ctor(…)` → Type. Unknown receivers stay name-only (no guessing).
    fn visit_expr_method_call(&mut self, e: &'a syn::ExprMethodCall) {
        let m = e.method.to_string(); self.calls.insert(m.clone());
        if let syn::Expr::Path(p) = &*e.receiver { if let Some(id) = p.path.get_ident() { let n = id.to_string(); let ty = if n == "self" { self.owner.clone() } else { self.locals.get(&n).cloned() }; if let Some(t) = ty { self.calls.insert(format!("{t}::{m}")); } } }
        syn::visit::visit_expr_method_call(self, e);
    }
    fn visit_local(&mut self, l: &'a syn::Local) {
        {
            let name = match &l.pat { syn::Pat::Ident(i) => Some(i.ident.to_string()), syn::Pat::Type(pt) => match &*pt.pat { syn::Pat::Ident(i) => Some(i.ident.to_string()), _ => None }, _ => None };
            if let (Some(n), Some(init)) = (name, &l.init) { use syn::spanned::Spanned; let line = l.span().start().line; self.flow(&n, &init.expr, line, false); }
        }
        let (name, ty) = match &l.pat { syn::Pat::Type(pt) => (match &*pt.pat { syn::Pat::Ident(i) => Some(i.ident.to_string()), _ => None }, match &*pt.ty { syn::Type::Path(tp) => tp.path.segments.last().map(|s| s.ident.to_string()), _ => None }), syn::Pat::Ident(i) => (Some(i.ident.to_string()), None), _ => (None, None) };
        let ty = ty.or_else(|| l.init.as_ref().and_then(|i| if let syn::Expr::Call(c) = &*i.expr { if let syn::Expr::Path(p) = &*c.func { let segs: Vec<String> = p.path.segments.iter().map(|s| s.ident.to_string()).collect(); if segs.len() >= 2 { Some(segs[segs.len() - 2].clone()) } else { None } } else { None } } else { None }));
        if let (Some(n), Some(t)) = (name, ty) { self.locals.insert(n, t); }
        syn::visit::visit_local(self, l);
    }
    fn visit_macro(&mut self, m: &'a syn::Macro) {
        let t = m.tokens.to_string(); let b = t.as_bytes(); let mut i = 0;
        while i < b.len() { if (b[i] as char).is_ascii_alphabetic() || b[i] == b'_' { let st = i; while i < b.len() && ((b[i] as char).is_ascii_alphanumeric() || b[i] == b'_') { i += 1; } let mut j = i; while j < b.len() && b[j] == b' ' { j += 1; } if j < b.len() && b[j] == b'(' { self.calls.insert(t[st..i].to_string()); } } else { i += 1; } }
        syn::visit::visit_macro(self, m);
    }
    fn visit_item_fn(&mut self, _f: &'a syn::ItemFn) { /* nested fn items are their own functions (collected by the file visitor) */ }
}
fn is_test_attr(attrs: &[syn::Attribute]) -> bool { attrs.iter().any(|a| a.path().segments.last().map_or(false, |s| s.ident == "test")) }
fn span_lines(s: proc_macro2::Span) -> (usize, usize) { let (a, b) = (s.start().line, s.end().line); (a, b.saturating_sub(a) + 1) }

fn input_names<'a>(it: impl Iterator<Item = &'a syn::FnArg>) -> Vec<String> { it.filter_map(|a| if let syn::FnArg::Typed(pt) = a { if let syn::Pat::Ident(i) = &*pt.pat { Some(i.ident.to_string()) } else { None } } else { None }).collect() }
struct FileV { out: RFile, owner: Option<String> }
impl FileV {
    fn type_item(&mut self, kind: &str, ident: &syn::Ident, span: proc_macro2::Span, vis: &syn::Visibility) {
        let line = ident.span().start().line;
        self.out.types.push((kind.into(), ident.to_string(), line));
        self.out.type_spans.push((kind.into(), ident.to_string(), line, span.end().line, matches!(vis, syn::Visibility::Public(_))));
    }
    fn push(&mut self, name: String, attrs: &[syn::Attribute], span: proc_macro2::Span, block: &syn::Block, sig: &syn::Signature, is_pub: bool) {
        let inputs: Vec<String> = input_names(sig.inputs.iter());
        let mut b = Body { blocks: Vec::new(), cx: 1, calls: Default::default(), owner: self.owner.clone(), locals: Default::default(), tracked: inputs.into_iter().filter(|n| n != "self").collect(), flows: Vec::new(), cond_depth: 0 }; b.visit_block(block);
        // the TAIL expression (no semicolon) is the function's value
        if let Some(syn::Stmt::Expr(e, None)) = block.stmts.last() { use syn::spanned::Spanned; let line = e.span().start().line; b.flow("<return>", e, line, false); }
        let (line, lines) = span_lines(span);
        let params: Vec<(String, Option<String>)> = sig.inputs.iter().filter_map(|a| if let syn::FnArg::Typed(pt) = a { if let syn::Pat::Ident(i) = &*pt.pat { Some((i.ident.to_string(), Some(quote_type_any(&pt.ty)))) } else { None } } else { None }).collect();
        let returns = match &sig.output { syn::ReturnType::Type(_, t) => Some(quote_type_any(t)), syn::ReturnType::Default => None };
        let doc_lines: Vec<String> = attrs.iter().filter(|a| a.path().is_ident("doc")).filter_map(|a| if let syn::Meta::NameValue(nv) = &a.meta { if let syn::Expr::Lit(l) = &nv.value { if let syn::Lit::Str(s) = &l.lit { return Some(s.value().trim().to_string()); } } None } else { None }).collect();
        let doc = if doc_lines.is_empty() { None } else { Some(doc_lines.join("\n")) };
        self.out.functions.push(RFn { params, returns, is_async: sig.asyncness.is_some(), is_pub, doc, flows: b.flows, blocks: b.blocks, is_test: is_test_attr(attrs) || name.starts_with("test"), name_line: sig.ident.span().start().line, name, line, lines, complexity: b.cx, calls: b.calls.into_iter().collect(), owner: self.owner.clone() });
    }
}
impl<'a> Visit<'a> for FileV {
    fn visit_item_fn(&mut self, f: &'a syn::ItemFn) { use syn::spanned::Spanned; self.push(f.sig.ident.to_string(), &f.attrs, f.span(), &f.block, &f.sig, matches!(f.vis, syn::Visibility::Public(_))); syn::visit::visit_item_fn(self, f); }
    fn visit_item_impl(&mut self, i: &'a syn::ItemImpl) { let prev = self.owner.clone(); self.owner = Some(quote_type(&i.self_ty)); syn::visit::visit_item_impl(self, i); self.owner = prev; }
    fn visit_impl_item_fn(&mut self, f: &'a syn::ImplItemFn) { use syn::spanned::Spanned; self.push(f.sig.ident.to_string(), &f.attrs, f.span(), &f.block, &f.sig, matches!(f.vis, syn::Visibility::Public(_))); syn::visit::visit_impl_item_fn(self, f); }
    fn visit_trait_item_fn(&mut self, f: &'a syn::TraitItemFn) { use syn::spanned::Spanned; if let Some(b) = &f.default { self.push(f.sig.ident.to_string(), &f.attrs, f.span(), b, &f.sig, true); } syn::visit::visit_trait_item_fn(self, f); }
    fn visit_item_struct(&mut self, s: &'a syn::ItemStruct) { use syn::spanned::Spanned; self.type_item("struct", &s.ident, s.span(), &s.vis); syn::visit::visit_item_struct(self, s); }
    fn visit_item_enum(&mut self, s: &'a syn::ItemEnum) { use syn::spanned::Spanned; self.type_item("enum", &s.ident, s.span(), &s.vis); syn::visit::visit_item_enum(self, s); }
    fn visit_item_trait(&mut self, s: &'a syn::ItemTrait) { use syn::spanned::Spanned; self.type_item("trait", &s.ident, s.span(), &s.vis); syn::visit::visit_item_trait(self, s); }
    fn visit_item_union(&mut self, s: &'a syn::ItemUnion) { use syn::spanned::Spanned; self.type_item("union", &s.ident, s.span(), &s.vis); syn::visit::visit_item_union(self, s); }
    fn visit_item_use(&mut self, u: &'a syn::ItemUse) {
        let mut prefix = String::new();
        let mut names = Vec::new();
        use_tree(&u.tree, &mut prefix, &mut names);
        self.out.uses.extend(names.iter().cloned());
        self.out.use_items.push((names, u.use_token.span.start().line));
        syn::visit::visit_item_use(self, u);
    }
}
/// Any type as source-like text (`Vec<Foo>`, `&mut Bar`, `Option<(A, B)>`), from its tokens.
fn quote_type_any(t: &syn::Type) -> String { use quote::ToTokens; t.to_token_stream().to_string().replace(" < ", "<").replace(" >", ">").replace("& ", "&").replace(" ,", ",") }
fn quote_type(t: &syn::Type) -> String { match t { syn::Type::Path(p) => p.path.segments.iter().map(|s| s.ident.to_string()).collect::<Vec<_>>().join("::"), _ => "?".into() } }
fn use_tree(t: &syn::UseTree, prefix: &mut String, out: &mut Vec<String>) {
    match t { syn::UseTree::Path(p) => { let l = prefix.len(); prefix.push_str(&p.ident.to_string()); prefix.push_str("::"); use_tree(&p.tree, prefix, out); prefix.truncate(l); }
        syn::UseTree::Name(n) => out.push(format!("{prefix}{}", n.ident)), syn::UseTree::Rename(r) => out.push(format!("{prefix}{}", r.ident)), syn::UseTree::Glob(_) => out.push(format!("{prefix}*")),
        syn::UseTree::Group(g) => for x in &g.items { use_tree(x, prefix, out) } }
}
pub fn parse_file(text: &str) -> RFile {
    match syn::parse_file(text) { Ok(f) => { let mut v = FileV { out: RFile::default(), owner: None }; v.visit_file(&f); v.out } Err(e) => RFile { error: Some(format!("syn parse error at line {}: {e}", e.span().start().line)), ..Default::default() } }
}

#[cfg(test)]
mod flow_tests {
    use super::*;
    #[test]
    fn rust_data_flow_kinds() {
        let src = "fn f(a: i32, b: i32) -> i32 {\n    let x = a;\n    let mut y = x + b;\n    if y > 0 { y = x; }\n    y += b;\n    let w = g(y);\n    w\n}\n";
        let r = parse_file(src);
        let f = &r.functions[0];
        let has = |from: &str, to: &str, k: &str| f.flows.iter().any(|x| x.from == from && x.to == to && x.flow_type == k);
        assert!(has("a", "x", "PassThrough"));
        assert!(has("x", "y", "Transformation") && has("b", "y", "Transformation"));
        assert!(has("x", "y", "Conditional"), "an assignment inside an if block is Conditional");
        assert!(has("y", "w", "Transformation") && !f.flows.iter().any(|x| x.from == "g"));
        assert!(has("w", "<return>", "PassThrough"), "the tail expression is the return value");
    }
}
