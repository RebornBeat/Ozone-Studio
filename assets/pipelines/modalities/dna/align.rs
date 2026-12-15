//! NATIVE PAIRWISE NUCLEOTIDE ALIGNMENT (written 2026-12-03; EDITED; compiles and unit tests pass, 2026-12-14): global (Needleman–Wunsch) and local (Smith–Waterman) with affine gaps
//! (Gotoh). Scoring: a match +`matched`, a mismatch −`mismatch`, a gap of length L costs `open` + L × `extend`. Memory grows with the product of the lengths; when the table
//! cannot be allocated that is the error — no size is refused in advance.

#[derive(Debug, Clone, Copy)]
pub struct Scoring { pub matched: f64, pub mismatch: f64, pub open: f64, pub extend: f64 }

#[derive(Debug, Clone)]
pub struct Pairwise {
    pub a: String,
    pub b: String,
    pub score: f64,
    /// 1-based first and last residue of each sequence inside the alignment (0, 0 when nothing aligned)
    pub a_span: (usize, usize),
    pub b_span: (usize, usize),
    pub identities: usize,
    pub gap_columns: usize,
}

const STOP: u8 = 0;
const DIAG: u8 = 1;
const UP: u8 = 2; // a residue of `a` against a gap
const LEFT: u8 = 3; // a residue of `b` against a gap

pub fn align(a: &str, b: &str, s: Scoring, local: bool) -> Result<Pairwise, String> {
    let (x, y): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if x.is_empty() || y.is_empty() { return Err("both sequences need at least one residue".to_string()); }
    let (n, m) = (x.len(), y.len());
    let cells = (n + 1).checked_mul(m + 1).ok_or("the alignment table size overflows")?;
    // per cell: 2 bits state of H, 1 bit "E extends", 1 bit "F extends"
    let mut trace: Vec<u8> = Vec::new();
    trace.try_reserve_exact(cells).map_err(|_| format!("the {n} x {m} alignment table cannot be allocated"))?;
    trace.resize(cells, STOP);
    let neg = f64::NEG_INFINITY;
    let mut h_prev = vec![0.0f64; m + 1];
    let mut f = vec![neg; m + 1]; // gap in b (moving down)
    for j in 1..=m {
        if !local {
            h_prev[j] = -(s.open + s.extend * j as f64);
            trace[j] = LEFT | if j > 1 { 4 } else { 0 };
        }
    }
    let (mut best, mut at) = (0.0f64, (0usize, 0usize));
    let mut h = vec![0.0f64; m + 1];
    for i in 1..=n {
        h[0] = if local { 0.0 } else { -(s.open + s.extend * i as f64) };
        if !local { trace[i * (m + 1)] = UP | if i > 1 { 8 } else { 0 }; }
        let mut e = neg; // gap in a (moving right)
        for j in 1..=m {
            let e_open = h[j - 1] - s.open - s.extend;
            let e_ext = e - s.extend;
            e = e_open.max(e_ext);
            let f_open = h_prev[j] - s.open - s.extend;
            let f_ext = f[j] - s.extend;
            f[j] = f_open.max(f_ext);
            let diag = h_prev[j - 1] + if x[i - 1] == y[j - 1] { s.matched } else { -s.mismatch };
            let (mut value, mut from) = (diag, DIAG);
            if f[j] > value { value = f[j]; from = UP; }
            if e > value { value = e; from = LEFT; }
            if local && value <= 0.0 { value = 0.0; from = STOP; }
            h[j] = value;
            trace[i * (m + 1) + j] = from | if e_ext > e_open { 4 } else { 0 } | if f_ext > f_open { 8 } else { 0 };
            if local && value > best { best = value; at = (i, j); }
        }
        std::mem::swap(&mut h, &mut h_prev);
    }
    if !local { best = h_prev[m]; at = (n, m); }

    // traceback: `state` is DIAG while in H, UP / LEFT while inside a gap
    let (mut i, mut j) = at;
    let (mut ra, mut rb) = (String::new(), String::new());
    let mut state = DIAG;
    while i > 0 || j > 0 {
        let cell = trace[i * (m + 1) + j];
        if state == DIAG {
            match cell & 3 {
                STOP => break,
                DIAG => { ra.push(x[i - 1]); rb.push(y[j - 1]); i -= 1; j -= 1; }
                other => state = other,
            }
            continue;
        }
        if state == UP {
            ra.push(x[i - 1]);
            rb.push('-');
            i -= 1;
            if cell & 8 == 0 { state = DIAG; }
        } else {
            ra.push('-');
            rb.push(y[j - 1]);
            j -= 1;
            if cell & 4 == 0 { state = DIAG; }
        }
    }
    let ra: String = ra.chars().rev().collect();
    let rb: String = rb.chars().rev().collect();
    let identities = ra.chars().zip(rb.chars()).filter(|(p, q)| p == q && *p != '-').count();
    let gap_columns = ra.chars().zip(rb.chars()).filter(|(p, q)| *p == '-' || *q == '-').count();
    let span = |start: usize, end: usize| if end > start { (start + 1, end) } else { (0, 0) };
    Ok(Pairwise { a: ra, b: rb, score: best, a_span: span(i, at.0), b_span: span(j, at.1), identities, gap_columns })
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: Scoring = Scoring { matched: 2.0, mismatch: 1.0, open: 2.0, extend: 1.0 };

    #[test]
    fn global_places_one_affine_gap() {
        let r = align("ACGTTTAC", "ACGAC", S, false).unwrap();
        assert_eq!((r.a.as_str(), r.b.replace('-', "")), ("ACGTTTAC", "ACGAC".to_string()));
        assert_eq!(r.gap_columns, 3);
        assert_eq!(r.score, 5.0 * 2.0 - (2.0 + 3.0));
        assert_eq!((r.a_span, r.b_span), ((1, 8), (1, 5)));
    }

    #[test]
    fn local_keeps_only_the_matching_part() {
        let r = align("TTTTACGTACGG", "CCACGTACCC", S, true).unwrap();
        assert_eq!((r.a.as_str(), r.b.as_str(), r.score, r.identities), ("ACGTAC", "ACGTAC", 12.0, 6));
        assert_eq!((r.a_span, r.b_span), ((5, 10), (3, 8)));
        assert!(align("", "A", S, true).is_err());
        assert_eq!(align("AAAA", "CCCC", S, true).unwrap().a_span, (0, 0));
    }
}
