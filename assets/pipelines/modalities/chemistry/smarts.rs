//! NATIVE SMARTS SUBSET (2026-12-15; EDITED, not compiled). Enough SMARTS to run the Wildman-Crippen atom typing and to answer substructure questions that are written as SMARTS:
//!   atoms   organic subset outside brackets (B C N O P S F Cl Br I aliphatic, b c n o p s aromatic), `*`, and inside `[...]`: element symbol, `#<Z>`, `A` (aliphatic) / `a`
//!           (aromatic), `H<n>` (total hydrogens, `H` alone = 1), `D<n>` (explicit connections), `X<n>` (total connections), `+` `-` `+n` `-n` `++` `--` (charge), `!` not,
//!           `&` and (also implicit), `,` or, `;` low-precedence and
//!   bonds   (none) single-or-aromatic, `-` single, `=` double, `#` triple, `:` aromatic, `~` any
//!   shape   branches `( ... )`; NOT supported (reported as an error naming the character, never ignored): ring-closure digits, recursive `$( )`, `@` chirality, `/ \` directions,
//!           ring / ring-size primitives, atom maps.
//! A target molecule is matched with every hydrogen as an atom of its own (the way Crippen's table is written), see `Target::from_mol`.

use crate::molparse::{element, ParsedMol};

#[derive(Debug, Clone, PartialEq)]
pub enum AtomExpr {
    Any,
    Z(u8),
    Aliphatic,
    Aromatic,
    /// element symbol with the aromaticity the symbol states (`c` aromatic carbon, `C` aliphatic carbon)
    Element(u8, bool),
    H(u32),
    D(u32),
    X(u32),
    Charge(i32),
    Not(Box<AtomExpr>),
    And(Vec<AtomExpr>),
    Or(Vec<AtomExpr>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum QBond { SingleOrAromatic, Single, Double, Triple, Aromatic, Any }

#[derive(Debug, Clone)]
pub struct Query { pub atoms: Vec<AtomExpr>, /// (parent atom, this atom, bond): atom i > 0 hangs from `parent` by `bond`, parents come first
    pub links: Vec<(usize, usize, QBond)> }

struct Cursor<'a> { s: &'a [u8], i: usize }

fn z_of(sym: &str) -> Result<u8, String> { element(sym).map(|e| e.z).ok_or_else(|| format!("unknown element '{sym}'")) }

impl<'a> Cursor<'a> {
    fn peek(&self) -> Option<u8> { self.s.get(self.i).copied() }
    fn next(&mut self) -> Option<u8> { let c = self.peek(); if c.is_some() { self.i += 1; } c }
    fn number(&mut self) -> Option<u32> { let st = self.i; while self.peek().map_or(false, |c| c.is_ascii_digit()) { self.i += 1; } if st == self.i { None } else { std::str::from_utf8(&self.s[st..self.i]).ok()?.parse().ok() } }

    // ---- one primitive of a bracket atom
    fn primitive(&mut self) -> Result<AtomExpr, String> {
        let c = self.next().ok_or("an atom expression ends too early")?;
        Ok(match c {
            b'!' => AtomExpr::Not(Box::new(self.primitive()?)),
            b'*' => AtomExpr::Any,
            b'#' => AtomExpr::Z(self.number().ok_or("'#' needs an atomic number")? as u8),
            // `A` = aliphatic unless it starts a two-letter element (Al, Ar, As, Au, Ag ...); `a` = aromatic
            b'A' if !matches!(self.peek(), Some(n) if n.is_ascii_lowercase() && element(&format!("A{}", n as char)).is_some()) => AtomExpr::Aliphatic,
            b'a' => AtomExpr::Aromatic,
            b'H' => AtomExpr::H(self.number().unwrap_or(1)),
            b'D' => AtomExpr::D(self.number().unwrap_or(1)),
            b'X' => AtomExpr::X(self.number().unwrap_or(1)),
            b'+' => { let mut n = 1i32; while self.peek() == Some(b'+') { self.i += 1; n += 1; } if let Some(k) = self.number() { n = k as i32; } AtomExpr::Charge(n) }
            b'-' => { let mut n = 1i32; while self.peek() == Some(b'-') { self.i += 1; n += 1; } if let Some(k) = self.number() { n = k as i32; } AtomExpr::Charge(-n) }
            c if c.is_ascii_alphabetic() => {
                // an element symbol: one capital and, when that pair is an element, one lower-case letter; a lone lower-case letter is the aromatic form
                let mut sym = (c as char).to_string();
                if c.is_ascii_uppercase() { if let Some(n) = self.peek() { if n.is_ascii_lowercase() && element(&format!("{}{}", c as char, n as char)).is_some() { sym.push(n as char); self.i += 1; } } }
                let aromatic = c.is_ascii_lowercase();
                AtomExpr::Element(z_of(&sym)?, aromatic)
            }
            other => return Err(format!("'{}' is not in the SMARTS subset", other as char)),
        })
    }

    // ---- precedence: ! > & (and implicit) > , > ;
    fn and_high(&mut self) -> Result<AtomExpr, String> {
        let mut parts = vec![self.primitive()?];
        loop {
            match self.peek() {
                Some(b'&') => { self.i += 1; parts.push(self.primitive()?); }
                Some(b']') | Some(b',') | Some(b';') | None => break,
                Some(_) => parts.push(self.primitive()?),
            }
        }
        Ok(if parts.len() == 1 { parts.pop().unwrap() } else { AtomExpr::And(parts) })
    }
    fn or_expr(&mut self) -> Result<AtomExpr, String> {
        let mut parts = vec![self.and_high()?];
        while self.peek() == Some(b',') { self.i += 1; parts.push(self.and_high()?); }
        Ok(if parts.len() == 1 { parts.pop().unwrap() } else { AtomExpr::Or(parts) })
    }
    fn and_low(&mut self) -> Result<AtomExpr, String> {
        let mut parts = vec![self.or_expr()?];
        while self.peek() == Some(b';') { self.i += 1; parts.push(self.or_expr()?); }
        Ok(if parts.len() == 1 { parts.pop().unwrap() } else { AtomExpr::And(parts) })
    }

    fn atom(&mut self) -> Result<AtomExpr, String> {
        match self.peek() {
            Some(b'[') => { self.i += 1; let e = self.and_low()?; if self.next() != Some(b']') { return Err("a bracket atom is not closed".into()); } Ok(e) }
            Some(b'*') => { self.i += 1; Ok(AtomExpr::Any) }
            Some(c) if c.is_ascii_alphabetic() => {
                // organic subset outside brackets
                let two = self.s.get(self.i..self.i + 2).and_then(|b| std::str::from_utf8(b).ok()).unwrap_or("");
                if two == "Cl" || two == "Br" { self.i += 2; return Ok(AtomExpr::Element(z_of(two)?, false)); }
                self.i += 1;
                match c { b'B' | b'C' | b'N' | b'O' | b'P' | b'S' | b'F' | b'I' => Ok(AtomExpr::Element(z_of(&(c as char).to_string())?, false)),
                    b'b' | b'c' | b'n' | b'o' | b'p' | b's' => Ok(AtomExpr::Element(z_of(&(c as char).to_ascii_uppercase().to_string())?, true)),
                    b'a' => Ok(AtomExpr::Aromatic), b'A' => Ok(AtomExpr::Aliphatic),   // SMARTS wildcards: any aromatic / any aliphatic atom
                    _ => Err(format!("'{}' outside brackets is not an organic-subset atom", c as char)) }
            }
            other => Err(format!("an atom was expected, found {:?}", other.map(|c| c as char))),
        }
    }

    fn bond(&mut self) -> Option<QBond> {
        let b = match self.peek() { Some(b'-') => QBond::Single, Some(b'=') => QBond::Double, Some(b'#') => QBond::Triple, Some(b':') => QBond::Aromatic, Some(b'~') => QBond::Any, _ => return None };
        self.i += 1; Some(b)
    }

    /// One chain of atoms; `parent` None = the query's first atom. Branches `( ... )` hang from the atom before them; the chain goes on after them.
    fn chain(&mut self, q: &mut Query, parent: Option<usize>, first_bond: QBond) -> Result<(), String> {
        let mut parent = parent;
        let mut bond = first_bond;
        loop {
            let a = self.atom()?;
            q.atoms.push(a);
            let me = q.atoms.len() - 1;
            if let Some(p) = parent { q.links.push((p, me, bond)); }
            parent = Some(me);
            while self.peek() == Some(b'(') {
                self.i += 1;
                let b = self.bond().unwrap_or(QBond::SingleOrAromatic);
                self.chain(q, Some(me), b)?;
                if self.next() != Some(b')') { return Err("a branch is not closed".into()); }
            }
            match self.peek() {
                None | Some(b')') => return Ok(()),
                Some(c) if c.is_ascii_digit() || c == b'%' => return Err("ring-closure digits are not in the SMARTS subset".into()),
                Some(b'@') | Some(b'/') | Some(b'\\') => return Err(format!("'{}' (stereochemistry) is not in the SMARTS subset", self.peek().unwrap() as char)),
                _ => { bond = self.bond().unwrap_or(QBond::SingleOrAromatic); }
            }
        }
    }
}

/// `links[k - 1]` is (parent, k, bond) for atom k (atom 0 has none).
pub fn parse(smarts: &str) -> Result<Query, String> {
    let mut c = Cursor { s: smarts.as_bytes(), i: 0 };
    let mut q = Query { atoms: Vec::new(), links: Vec::new() };
    c.chain(&mut q, None, QBond::Any)?;
    if c.i != c.s.len() { return Err(format!("unread text from character {}", c.i)); }
    Ok(q)
}

// ---------------------------------------------------------------------------- target

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TBond { Single, Double, Triple, Aromatic, Other }

/// A molecule ready to be matched: every hydrogen is an atom of its own.
#[derive(Debug, Clone, Default)]
pub struct Target { pub z: Vec<u8>, pub charge: Vec<i32>, pub aromatic: Vec<bool>, pub nbrs: Vec<Vec<(usize, TBond)>> }

impl Target {
    /// From a parsed molecule: implicit hydrogens become atoms. Err when the hydrogen counts are not resolved (nothing is assumed).
    pub fn from_mol(mol: &ParsedMol) -> Result<Target, String> {
        let mut t = Target::default();
        for a in &mol.atoms {
            t.z.push(element(&a.element).map(|e| e.z).ok_or_else(|| format!("unknown element {}", a.element))?);
            t.charge.push(a.charge); t.aromatic.push(a.aromatic); t.nbrs.push(Vec::new());
        }
        for b in &mol.bonds {
            let k = if b.aromatic { TBond::Aromatic } else if b.order == 1.0 { TBond::Single } else if b.order == 2.0 { TBond::Double } else if b.order == 3.0 { TBond::Triple } else { TBond::Other };
            t.nbrs[b.a].push((b.b, k)); t.nbrs[b.b].push((b.a, k));
        }
        for (i, a) in mol.atoms.iter().enumerate() {
            if a.element == "H" { continue; }
            let n = a.implicit_h.ok_or("hydrogens were not resolved")?;
            for _ in 0..n {
                let h = t.z.len(); t.z.push(1); t.charge.push(0); t.aromatic.push(false); t.nbrs.push(vec![(i, TBond::Single)]);
                t.nbrs[i].push((h, TBond::Single));
            }
        }
        Ok(t)
    }
    fn h_count(&self, i: usize) -> u32 { self.nbrs[i].iter().filter(|(n, _)| self.z[*n] == 1).count() as u32 }
}

fn atom_ok(e: &AtomExpr, t: &Target, i: usize) -> bool {
    match e {
        AtomExpr::Any => true,
        AtomExpr::Z(z) => t.z[i] == *z,
        AtomExpr::Aliphatic => !t.aromatic[i],
        AtomExpr::Aromatic => t.aromatic[i],
        AtomExpr::Element(z, arom) => t.z[i] == *z && t.aromatic[i] == *arom,
        AtomExpr::H(n) => t.h_count(i) == *n,
        AtomExpr::D(n) | AtomExpr::X(n) => t.nbrs[i].len() as u32 == *n,
        AtomExpr::Charge(c) => t.charge[i] == *c,
        AtomExpr::Not(x) => !atom_ok(x, t, i),
        AtomExpr::And(v) => v.iter().all(|x| atom_ok(x, t, i)),
        AtomExpr::Or(v) => v.iter().any(|x| atom_ok(x, t, i)),
    }
}

fn bond_ok(q: QBond, b: TBond) -> bool {
    match q { QBond::Any => true, QBond::SingleOrAromatic => matches!(b, TBond::Single | TBond::Aromatic), QBond::Single => b == TBond::Single, QBond::Double => b == TBond::Double, QBond::Triple => b == TBond::Triple, QBond::Aromatic => b == TBond::Aromatic }
}

/// Does the query match with its FIRST atom on target atom `start`? (atoms of one match are distinct)
pub fn matches_at(q: &Query, t: &Target, start: usize) -> bool {
    if !atom_ok(&q.atoms[0], t, start) { return false; }
    let mut map = vec![usize::MAX; q.atoms.len()]; map[0] = start;
    fn go(q: &Query, t: &Target, k: usize, map: &mut Vec<usize>) -> bool {
        if k == q.atoms.len() { return true; }
        let (parent, _, bond) = q.links[k - 1];
        let p = map[parent];
        for &(n, tb) in &t.nbrs[p] {
            if !bond_ok(bond, tb) || map[..k].contains(&n) || !atom_ok(&q.atoms[k], t, n) { continue; }
            map[k] = n;
            if go(q, t, k + 1, map) { return true; }
        }
        map[k] = usize::MAX;
        false
    }
    go(q, t, 1, &mut map)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(smiles: &str) -> Target { Target::from_mol(&crate::molparse::parse_smiles(smiles).unwrap()).unwrap() }
    fn count(smarts: &str, smiles: &str) -> usize { let q = parse(smarts).unwrap(); let tg = t(smiles); (0..tg.z.len()).filter(|&i| matches_at(&q, &tg, i)).count() }
    #[test] fn atoms_hydrogen_counts_and_logic() {
        assert_eq!(count("[CH3]", "CCO"), 1);          // the methyl carbon
        assert_eq!(count("[CH2]", "CCO"), 1);
        assert_eq!(count("[#8]", "CCO"), 1);
        assert_eq!(count("[#6;H0]", "CC(=O)O"), 1);      // the carboxyl carbon only
        assert_eq!(count("[N,O]", "CCO"), 1);
        assert_eq!(count("[!#6;!#1]", "CCO"), 1);
        assert_eq!(count("c", "c1ccccc1"), 6);
        assert_eq!(count("[A;!#1]", "CC"), 2);
    }
    #[test] fn bonds_and_branches() {
        assert_eq!(count("[CH3]C", "CCO"), 1);
        assert_eq!(count("C(=O)O", "CC(=O)O"), 1);
        assert_eq!(count("C=O", "CCO"), 0);
        assert_eq!(count("[CH3][N,O,P,S,F,Cl,Br,I]", "CO"), 1);
        assert_eq!(count("[#6](-[#1])(-[#1])", "CC"), 2);   // each methyl carbon has two H neighbours to choose
    }
    #[test] fn charges() {
        assert_eq!(count("[N+]", "C[N+](C)(C)C"), 1);
        assert_eq!(count("[O-]", "CC(=O)[O-]"), 1);
        assert_eq!(count("[n;+,+2,+3]", "C[n+]1ccccc1"), 1);
    }
    #[test] fn what_is_not_in_the_subset_is_named() {
        assert!(parse("c1ccccc1").unwrap_err().contains("ring-closure"));
        assert!(parse("[$(C=O)]").is_err());
        assert!(parse("C@C").unwrap_err().contains("stereochemistry"));
    }
}
