//! NATIVE exact Rust parsing for the code pipeline (written 2026-11-25; EDITED, not compiled, not tested) — `syn` 2 (full grammar) replaces tree-sitter-rust in graph-mcp
//! extractors/codegraph.py and the code pipeline's regex path for Rust. Output per function (free fns, impl methods, trait default methods, nested fns as their own
//! entries): name, 1-based line, line count, cyclomatic complexity (1 + if / while / for / loop / each match arm beyond the first / `?` / && / ||, closures counted
//! with their enclosing fn — stated), called names (function-call paths' last segment and method names; plus `name(` inside macro token trees, as the tree-sitter
//! path did, because tests call code inside assert!/assert_eq!), the owning impl type, and is_test (#[test] / #[tokio::test] attribute or a `test` name prefix).
use syn::visit::Visit;
#[derive(Debug, Clone, serde::Serialize)]
pub struct RFn { pub name: String, pub line: usize, pub lines: usize, pub complexity: usize, pub calls: Vec<String>, pub owner: Option<String>, pub is_test: bool }
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct RFile { pub functions: Vec<RFn>, pub types: Vec<(String, String, usize)>, pub uses: Vec<String>, pub error: Option<String> }

struct Body { cx: usize, calls: std::collections::BTreeSet<String>, owner: Option<String>, locals: std::collections::HashMap<String, String> }
impl<'a> Visit<'a> for Body {
    fn visit_expr_if(&mut self, e: &'a syn::ExprIf) { self.cx += 1; syn::visit::visit_expr_if(self, e); }
    fn visit_expr_while(&mut self, e: &'a syn::ExprWhile) { self.cx += 1; syn::visit::visit_expr_while(self, e); }
    fn visit_expr_for_loop(&mut self, e: &'a syn::ExprForLoop) { self.cx += 1; syn::visit::visit_expr_for_loop(self, e); }
    fn visit_expr_loop(&mut self, e: &'a syn::ExprLoop) { self.cx += 1; syn::visit::visit_expr_loop(self, e); }
    fn visit_expr_match(&mut self, e: &'a syn::ExprMatch) { self.cx += e.arms.len().saturating_sub(1); syn::visit::visit_expr_match(self, e); }
    fn visit_expr_try(&mut self, e: &'a syn::ExprTry) { self.cx += 1; syn::visit::visit_expr_try(self, e); }
    fn visit_expr_binary(&mut self, e: &'a syn::ExprBinary) { if matches!(e.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) { self.cx += 1; } syn::visit::visit_expr_binary(self, e); }
    fn visit_expr_call(&mut self, e: &'a syn::ExprCall) { if let syn::Expr::Path(p) = &*e.func { if let Some(s) = p.path.segments.last() { self.calls.insert(s.ident.to_string()); } } syn::visit::visit_expr_call(self, e); }
    // F11 (EDITED 2026-11-25): a method call whose RECEIVER TYPE is knowable is recorded as `Type::method` (beside the bare name): `self.m()` → the impl owner; a local bound by
    // `let x: Type = …` or `let x = Type::ctor(…)` → Type. Unknown receivers stay name-only (no guessing).
    fn visit_expr_method_call(&mut self, e: &'a syn::ExprMethodCall) {
        let m = e.method.to_string(); self.calls.insert(m.clone());
        if let syn::Expr::Path(p) = &*e.receiver { if let Some(id) = p.path.get_ident() { let n = id.to_string(); let ty = if n == "self" { self.owner.clone() } else { self.locals.get(&n).cloned() }; if let Some(t) = ty { self.calls.insert(format!("{t}::{m}")); } } }
        syn::visit::visit_expr_method_call(self, e);
    }
    fn visit_local(&mut self, l: &'a syn::Local) {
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

struct FileV { out: RFile, owner: Option<String> }
impl FileV {
    fn push(&mut self, name: String, attrs: &[syn::Attribute], span: proc_macro2::Span, block: &syn::Block) {
        let mut b = Body { cx: 1, calls: Default::default(), owner: self.owner.clone(), locals: Default::default() }; b.visit_block(block);
        let (line, lines) = span_lines(span);
        self.out.functions.push(RFn { is_test: is_test_attr(attrs) || name.starts_with("test"), name, line, lines, complexity: b.cx, calls: b.calls.into_iter().collect(), owner: self.owner.clone() });
    }
}
impl<'a> Visit<'a> for FileV {
    fn visit_item_fn(&mut self, f: &'a syn::ItemFn) { use syn::spanned::Spanned; self.push(f.sig.ident.to_string(), &f.attrs, f.span(), &f.block); syn::visit::visit_item_fn(self, f); }
    fn visit_item_impl(&mut self, i: &'a syn::ItemImpl) { let prev = self.owner.clone(); self.owner = Some(quote_type(&i.self_ty)); syn::visit::visit_item_impl(self, i); self.owner = prev; }
    fn visit_impl_item_fn(&mut self, f: &'a syn::ImplItemFn) { use syn::spanned::Spanned; self.push(f.sig.ident.to_string(), &f.attrs, f.span(), &f.block); syn::visit::visit_impl_item_fn(self, f); }
    fn visit_trait_item_fn(&mut self, f: &'a syn::TraitItemFn) { use syn::spanned::Spanned; if let Some(b) = &f.default { self.push(f.sig.ident.to_string(), &f.attrs, f.span(), b); } syn::visit::visit_trait_item_fn(self, f); }
    fn visit_item_struct(&mut self, s: &'a syn::ItemStruct) { use syn::spanned::Spanned; self.out.types.push(("struct".into(), s.ident.to_string(), s.span().start().line)); syn::visit::visit_item_struct(self, s); }
    fn visit_item_enum(&mut self, s: &'a syn::ItemEnum) { use syn::spanned::Spanned; self.out.types.push(("enum".into(), s.ident.to_string(), s.span().start().line)); syn::visit::visit_item_enum(self, s); }
    fn visit_item_trait(&mut self, s: &'a syn::ItemTrait) { use syn::spanned::Spanned; self.out.types.push(("trait".into(), s.ident.to_string(), s.span().start().line)); syn::visit::visit_item_trait(self, s); }
    fn visit_item_use(&mut self, u: &'a syn::ItemUse) { let mut s = String::new(); use_tree(&u.tree, &mut s, &mut self.out.uses); syn::visit::visit_item_use(self, u); }
}
fn quote_type(t: &syn::Type) -> String { match t { syn::Type::Path(p) => p.path.segments.iter().map(|s| s.ident.to_string()).collect::<Vec<_>>().join("::"), _ => "?".into() } }
fn use_tree(t: &syn::UseTree, prefix: &mut String, out: &mut Vec<String>) {
    match t { syn::UseTree::Path(p) => { let l = prefix.len(); prefix.push_str(&p.ident.to_string()); prefix.push_str("::"); use_tree(&p.tree, prefix, out); prefix.truncate(l); }
        syn::UseTree::Name(n) => out.push(format!("{prefix}{}", n.ident)), syn::UseTree::Rename(r) => out.push(format!("{prefix}{}", r.ident)), syn::UseTree::Glob(_) => out.push(format!("{prefix}*")),
        syn::UseTree::Group(g) => for x in &g.items { use_tree(x, prefix, out) } }
}
pub fn parse_file(text: &str) -> RFile {
    match syn::parse_file(text) { Ok(f) => { let mut v = FileV { out: RFile::default(), owner: None }; v.visit_file(&f); v.out } Err(e) => RFile { error: Some(format!("syn parse error at line {}: {e}", e.span().start().line)), ..Default::default() } }
}
