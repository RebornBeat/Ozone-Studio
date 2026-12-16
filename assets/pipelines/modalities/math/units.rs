//! 2026-12-16 implied structure: DIMENSIONAL CONSISTENCY. Both sides of an equation have the same dimension, and so do the terms of a sum.
//! Units are read only where they are STATED, as a declaration line in the usual bracket notation: `[v] = m/s`. A symbol with no declaration, or a unit outside the SI table below, makes the answer
//! "undecided" with the reason; nothing is inferred from a symbol's name.

use crate::mexpr::{self, Expr};
use std::collections::HashMap;

/// Exponents of m, kg, s, A, K, mol, cd.
pub type Dim = [i32; 7];

fn unit(name: &str) -> Option<Dim> {
    Some(match name {
        "m" => [1, 0, 0, 0, 0, 0, 0],
        "kg" => [0, 1, 0, 0, 0, 0, 0],
        "s" => [0, 0, 1, 0, 0, 0, 0],
        "A" => [0, 0, 0, 1, 0, 0, 0],
        "K" => [0, 0, 0, 0, 1, 0, 0],
        "mol" => [0, 0, 0, 0, 0, 1, 0],
        "cd" => [0, 0, 0, 0, 0, 0, 1],
        "Hz" => [0, 0, -1, 0, 0, 0, 0],
        "N" => [1, 1, -2, 0, 0, 0, 0],
        "Pa" => [-1, 1, -2, 0, 0, 0, 0],
        "J" => [2, 1, -2, 0, 0, 0, 0],
        "W" => [2, 1, -3, 0, 0, 0, 0],
        "C" => [0, 0, 1, 1, 0, 0, 0],
        "V" => [2, 1, -3, -1, 0, 0, 0],
        "Ohm" => [2, 1, -3, -2, 0, 0, 0],
        "F" => [-2, -1, 4, 2, 0, 0, 0],
        "T" => [0, 1, -2, -1, 0, 0, 0],
        "Wb" => [2, 1, -2, -1, 0, 0, 0],
        "H" => [2, 1, -2, -2, 0, 0, 0],
        _ => return None,
    })
}

fn integer(e: &Expr) -> Option<i32> {
    match e {
        Expr::Num(n) if n.fract() == 0.0 && n.abs() < 64.0 => Some(*n as i32),
        Expr::Neg(x) => integer(x).map(|n| -n),
        _ => None,
    }
}

fn of(e: &Expr, symbol: &dyn Fn(&str) -> Result<Dim, String>) -> Result<Result<Dim, String>, String> {
    // outer Err = undecided (with the reason); inner Err = a proven inconsistency
    macro_rules! get { ($x:expr) => { match of($x, symbol)? { Ok(d) => d, Err(bad) => return Ok(Err(bad)) } } }
    Ok(Ok(match e {
        Expr::Num(_) => [0; 7],
        Expr::Var(v) => symbol(v)?,
        Expr::Neg(x) => get!(x),
        Expr::Bin(op, a, b) => {
            let l = get!(a);
            match op {
                '^' => {
                    if let Some(n) = integer(b) { let mut d = l; for x in &mut d { *x *= n; } d }
                    else if l == [0; 7] { if get!(b) != [0; 7] { return Ok(Err(format!("the exponent `{}` is not dimensionless", mexpr::to_string(b)))); } [0; 7] }
                    else { return Err(format!("`{}` has a dimension and is raised to a power that is not a stated integer", mexpr::to_string(a))); }
                }
                _ => {
                    let r = get!(b);
                    match op {
                        '+' | '-' => { if l != r { return Ok(Err(format!("`{}` is {} and `{}` is {}", mexpr::to_string(a), show(&l), mexpr::to_string(b), show(&r)))); } l }
                        '*' => std::array::from_fn(|i| l[i] + r[i]),
                        '/' => std::array::from_fn(|i| l[i] - r[i]),
                        other => return Err(format!("no dimension rule for operator `{other}`")),
                    }
                }
            }
        }
        Expr::Call(f, args) => {
            let [x] = args.as_slice() else { return Err(format!("no dimension rule for `{f}` with {} arguments", args.len())) };
            let d = get!(x);
            match f.as_str() {
                "abs" => d,
                "sqrt" => { if d.iter().any(|x| x % 2 != 0) { return Err(format!("sqrt of {} has half-integer exponents", show(&d))); } std::array::from_fn(|i| d[i] / 2) }
                "sin" | "cos" | "tan" | "exp" | "log" | "ln" => { if d != [0; 7] { return Ok(Err(format!("the argument of `{f}` is {}, not dimensionless", show(&d)))); } [0; 7] }
                _ => return Err(format!("no dimension rule for `{f}`")),
            }
        }
    }))
}

pub fn show(d: &Dim) -> String {
    let parts: Vec<String> = ["m", "kg", "s", "A", "K", "mol", "cd"].iter().zip(d).filter(|(_, e)| **e != 0).map(|(u, e)| if *e == 1 { u.to_string() } else { format!("{u}^{e}") }).collect();
    if parts.is_empty() { "dimensionless".to_string() } else { parts.join("*") }
}

/// `[v] = m/s` -> ("v", Ok(dimension)). None when the line is not a declaration at all.
pub fn declaration(line: &str) -> Option<(String, Result<Dim, String>)> {
    let rest = line.trim().strip_prefix('[')?;
    let (name, rest) = rest.split_once(']')?;
    let text = rest.trim().strip_prefix('=')?.trim();
    let lookup = |u: &str| unit(u).ok_or_else(|| format!("unit `{u}` is not in the SI table (prefixed and non-SI units are not converted)"));
    let dim = match mexpr::parse(text) {
        Err(e) => Err(format!("unit expression `{text}` did not parse: {e}")),
        Ok(e) => match of(&e, &lookup) { Ok(Ok(d)) => Ok(d), Ok(Err(why)) | Err(why) => Err(why) },
    };
    Some((name.trim().to_string(), dim))
}

pub fn check(lhs: &Expr, rhs: &Expr, declared: &HashMap<String, Result<Dim, String>>) -> serde_json::Value {
    let symbol = |v: &str| match declared.get(v) {
        Some(Ok(d)) => Ok(*d),
        Some(Err(why)) => Err(why.clone()),
        None if v == "pi" => Ok([0; 7]),
        None => Err(format!("no unit is stated for `{v}`")),
    };
    match (of(lhs, &symbol), of(rhs, &symbol)) {
        (Ok(Err(bad)), _) | (_, Ok(Err(bad))) => serde_json::json!({ "status": "inconsistent", "reason": bad }),
        (Err(why), _) | (_, Err(why)) => serde_json::json!({ "status": "undecided", "reason": why }),
        (Ok(Ok(l)), Ok(Ok(r))) if l == r => serde_json::json!({ "status": "consistent", "dimension": show(&l) }),
        (Ok(Ok(l)), Ok(Ok(r))) => serde_json::json!({ "status": "inconsistent", "reason": format!("the left side is {} and the right side is {}", show(&l), show(&r)) }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(decls: &[&str], lhs: &str, rhs: &str) -> String {
        let d: HashMap<_, _> = decls.iter().filter_map(|l| declaration(l)).collect();
        check(&mexpr::parse(lhs).unwrap(), &mexpr::parse(rhs).unwrap(), &d)["status"].as_str().unwrap().to_string()
    }

    #[test]
    fn newtons_second_law_is_consistent() { assert_eq!(run(&["[F] = N", "[q] = kg", "[a] = m/s^2"], "F", "q*a"), "consistent"); }
    #[test]
    fn a_missing_square_is_inconsistent() { assert_eq!(run(&["[E] = J", "[q] = kg", "[v] = m/s"], "E", "q*v"), "inconsistent"); }
    #[test]
    fn adding_a_length_to_a_time_is_inconsistent() { assert_eq!(run(&["[x] = m", "[t] = s"], "x", "x + t"), "inconsistent"); }
    #[test]
    fn an_undeclared_symbol_is_undecided() { assert_eq!(run(&["[x] = m"], "x", "y"), "undecided"); }
    #[test]
    fn a_unit_outside_the_table_is_undecided() { assert_eq!(run(&["[x] = furlong", "[y] = m"], "x", "y"), "undecided"); }
    #[test]
    fn a_sine_of_a_length_is_inconsistent() { assert_eq!(run(&["[x] = m", "[y] = m"], "y", "sin(x)"), "inconsistent"); }
    #[test]
    fn a_square_root_halves_the_exponents() { assert_eq!(run(&["[s0] = m^2", "[x] = m"], "x", "sqrt(s0)"), "consistent"); }
}
