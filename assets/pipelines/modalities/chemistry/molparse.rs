//! Pure molecule parsing + geometry for the chemistry pipeline (106).
//!
//! No network, no model, no dependencies. Everything here is either computed
//! from the input text or reported ABSENT with a reason (pipeline honesty
//! rule D16): there are no placeholder molecules, no default coordinates.
//!
//! Written under the edits-only rule; built and tested locally since (there is no EU build gate to wait for).
//!
//! Formats: MDL Molfile/SDF V2000 (first molecule), XYZ, small-molecule PDB
//! (ATOM/HETATM/CONECT, first model), SMILES (organic subset + brackets,
//! branches, ring closures; stereo marks are ignored and noted).
//! Frame for coordinates: `molecule:<id>`, unit angstrom.

use std::collections::{BTreeMap, BTreeSet};

// ----------------------------------------------------------------------------
// Element table: average mass, monoisotopic mass (most abundant isotope),
// Cordero 2008 covalent radius (angstrom). A deliberately finite table: an
// element missing here makes mass/bond inference ABSENT, never guessed.
// ----------------------------------------------------------------------------

pub struct ElementInfo {
    pub symbol: &'static str,
    pub z: u8,
    pub mass: f64,
    pub mono: f64,
    pub radius: f64,
}

pub const ELEMENTS: &[ElementInfo] = &[
    ElementInfo { symbol: "H", z: 1, mass: 1.008, mono: 1.00782503, radius: 0.31 },
    ElementInfo { symbol: "He", z: 2, mass: 4.0026, mono: 4.00260325, radius: 0.28 },
    ElementInfo { symbol: "Li", z: 3, mass: 6.94, mono: 7.01600344, radius: 1.28 },
    ElementInfo { symbol: "Be", z: 4, mass: 9.0122, mono: 9.0121831, radius: 0.96 },
    ElementInfo { symbol: "B", z: 5, mass: 10.81, mono: 11.0093054, radius: 0.84 },
    ElementInfo { symbol: "C", z: 6, mass: 12.011, mono: 12.0, radius: 0.76 },
    ElementInfo { symbol: "N", z: 7, mass: 14.007, mono: 14.0030740, radius: 0.71 },
    ElementInfo { symbol: "O", z: 8, mass: 15.999, mono: 15.9949146, radius: 0.66 },
    ElementInfo { symbol: "F", z: 9, mass: 18.998, mono: 18.9984032, radius: 0.57 },
    ElementInfo { symbol: "Ne", z: 10, mass: 20.180, mono: 19.9924402, radius: 0.58 },
    ElementInfo { symbol: "Na", z: 11, mass: 22.990, mono: 22.9897693, radius: 1.66 },
    ElementInfo { symbol: "Mg", z: 12, mass: 24.305, mono: 23.9850417, radius: 1.41 },
    ElementInfo { symbol: "Al", z: 13, mass: 26.982, mono: 26.9815385, radius: 1.21 },
    ElementInfo { symbol: "Si", z: 14, mass: 28.085, mono: 27.9769265, radius: 1.11 },
    ElementInfo { symbol: "P", z: 15, mass: 30.974, mono: 30.9737620, radius: 1.07 },
    ElementInfo { symbol: "S", z: 16, mass: 32.06, mono: 31.9720712, radius: 1.05 },
    ElementInfo { symbol: "Cl", z: 17, mass: 35.45, mono: 34.9688527, radius: 1.02 },
    ElementInfo { symbol: "Ar", z: 18, mass: 39.948, mono: 39.9623831, radius: 1.06 },
    ElementInfo { symbol: "K", z: 19, mass: 39.098, mono: 38.9637065, radius: 2.03 },
    ElementInfo { symbol: "Ca", z: 20, mass: 40.078, mono: 39.9625910, radius: 1.76 },
    ElementInfo { symbol: "Mn", z: 25, mass: 54.938, mono: 54.9380439, radius: 1.39 },
    ElementInfo { symbol: "Fe", z: 26, mass: 55.845, mono: 55.9349363, radius: 1.32 },
    ElementInfo { symbol: "Co", z: 27, mass: 58.933, mono: 58.9331943, radius: 1.26 },
    ElementInfo { symbol: "Ni", z: 28, mass: 58.693, mono: 57.9353429, radius: 1.24 },
    ElementInfo { symbol: "Cu", z: 29, mass: 63.546, mono: 62.9295989, radius: 1.32 },
    ElementInfo { symbol: "Zn", z: 30, mass: 65.38, mono: 63.9291422, radius: 1.22 },
    ElementInfo { symbol: "As", z: 33, mass: 74.922, mono: 74.9215946, radius: 1.19 },
    ElementInfo { symbol: "Se", z: 34, mass: 78.971, mono: 79.9165218, radius: 1.20 },
    ElementInfo { symbol: "Br", z: 35, mass: 79.904, mono: 78.9183376, radius: 1.20 },
    ElementInfo { symbol: "Ag", z: 47, mass: 107.8682, mono: 106.905097, radius: 1.45 },
    ElementInfo { symbol: "Sn", z: 50, mass: 118.71, mono: 119.9022016, radius: 1.39 },
    ElementInfo { symbol: "I", z: 53, mass: 126.904, mono: 126.904473, radius: 1.39 },
    ElementInfo { symbol: "Pt", z: 78, mass: 195.084, mono: 194.9647917, radius: 1.36 },
    ElementInfo { symbol: "Au", z: 79, mass: 196.967, mono: 196.9665687, radius: 1.36 },
    ElementInfo { symbol: "Hg", z: 80, mass: 200.592, mono: 201.970643, radius: 1.32 },
    // 2026-12-14: the rest of the periodic table (atomic weight, most-common-isotope mass, covalent radius: RDKit's periodic table data, BSD)
    ElementInfo { symbol: "Sc", z: 21, mass: 44.9560, mono: 44.95591190, radius: 1.70 },
    ElementInfo { symbol: "Ti", z: 22, mass: 47.8670, mono: 47.94794630, radius: 1.60 },
    ElementInfo { symbol: "V", z: 23, mass: 50.9440, mono: 50.94395950, radius: 1.52 },
    ElementInfo { symbol: "Cr", z: 24, mass: 51.9960, mono: 51.94050750, radius: 1.39 },
    ElementInfo { symbol: "Ga", z: 31, mass: 69.7230, mono: 68.92557360, radius: 1.22 },
    ElementInfo { symbol: "Ge", z: 32, mass: 72.6100, mono: 73.92117780, radius: 1.20 },
    ElementInfo { symbol: "Kr", z: 36, mass: 83.8000, mono: 83.91150700, radius: 1.16 },
    ElementInfo { symbol: "Rb", z: 37, mass: 85.4680, mono: 84.91178974, radius: 2.20 },
    ElementInfo { symbol: "Sr", z: 38, mass: 87.6200, mono: 87.90561210, radius: 1.95 },
    ElementInfo { symbol: "Y", z: 39, mass: 88.9060, mono: 88.90584830, radius: 1.90 },
    ElementInfo { symbol: "Zr", z: 40, mass: 91.2240, mono: 89.90470440, radius: 1.75 },
    ElementInfo { symbol: "Nb", z: 41, mass: 92.9060, mono: 92.90637810, radius: 1.64 },
    ElementInfo { symbol: "Mo", z: 42, mass: 95.9400, mono: 97.90540820, radius: 1.54 },
    ElementInfo { symbol: "Tc", z: 43, mass: 98.0000, mono: 96.90636500, radius: 1.47 },
    ElementInfo { symbol: "Ru", z: 44, mass: 101.0700, mono: 101.90434930, radius: 1.46 },
    ElementInfo { symbol: "Rh", z: 45, mass: 102.9060, mono: 102.90550400, radius: 1.42 },
    ElementInfo { symbol: "Pd", z: 46, mass: 106.4200, mono: 105.90348600, radius: 1.39 },
    ElementInfo { symbol: "Cd", z: 48, mass: 112.4120, mono: 113.90335850, radius: 1.44 },
    ElementInfo { symbol: "In", z: 49, mass: 114.8180, mono: 114.90387800, radius: 1.42 },
    ElementInfo { symbol: "Sb", z: 51, mass: 121.7600, mono: 120.90381570, radius: 1.39 },
    ElementInfo { symbol: "Te", z: 52, mass: 127.6000, mono: 129.90622440, radius: 1.38 },
    ElementInfo { symbol: "Xe", z: 54, mass: 131.2900, mono: 131.90415350, radius: 1.40 },
    ElementInfo { symbol: "Cs", z: 55, mass: 132.9050, mono: 132.90545190, radius: 2.44 },
    ElementInfo { symbol: "Ba", z: 56, mass: 137.3280, mono: 137.90524720, radius: 2.15 },
    ElementInfo { symbol: "La", z: 57, mass: 138.9060, mono: 138.90635330, radius: 2.07 },
    ElementInfo { symbol: "Ce", z: 58, mass: 140.1160, mono: 139.90543870, radius: 2.04 },
    ElementInfo { symbol: "Pr", z: 59, mass: 140.9080, mono: 140.90765280, radius: 2.03 },
    ElementInfo { symbol: "Nd", z: 60, mass: 144.2400, mono: 141.90772330, radius: 2.01 },
    ElementInfo { symbol: "Pm", z: 61, mass: 145.0000, mono: 144.91274900, radius: 1.99 },
    ElementInfo { symbol: "Sm", z: 62, mass: 150.3600, mono: 151.91973240, radius: 1.98 },
    ElementInfo { symbol: "Eu", z: 63, mass: 151.9640, mono: 152.92123030, radius: 1.98 },
    ElementInfo { symbol: "Gd", z: 64, mass: 157.2500, mono: 157.92410390, radius: 1.96 },
    ElementInfo { symbol: "Tb", z: 65, mass: 158.9250, mono: 158.92534680, radius: 1.94 },
    ElementInfo { symbol: "Dy", z: 66, mass: 162.5000, mono: 163.92917480, radius: 1.92 },
    ElementInfo { symbol: "Ho", z: 67, mass: 164.9300, mono: 164.93032210, radius: 1.92 },
    ElementInfo { symbol: "Er", z: 68, mass: 167.2600, mono: 165.93029310, radius: 1.89 },
    ElementInfo { symbol: "Tm", z: 69, mass: 168.9340, mono: 168.93421330, radius: 1.90 },
    ElementInfo { symbol: "Yb", z: 70, mass: 173.0400, mono: 173.93886210, radius: 1.87 },
    ElementInfo { symbol: "Lu", z: 71, mass: 174.9670, mono: 174.94077180, radius: 1.87 },
    ElementInfo { symbol: "Hf", z: 72, mass: 178.4900, mono: 179.94655000, radius: 1.75 },
    ElementInfo { symbol: "Ta", z: 73, mass: 180.9480, mono: 180.94799580, radius: 1.70 },
    ElementInfo { symbol: "W", z: 74, mass: 183.8400, mono: 183.95093120, radius: 1.62 },
    ElementInfo { symbol: "Re", z: 75, mass: 186.2070, mono: 186.95575310, radius: 1.51 },
    ElementInfo { symbol: "Os", z: 76, mass: 190.2300, mono: 191.96148070, radius: 1.44 },
    ElementInfo { symbol: "Ir", z: 77, mass: 192.2170, mono: 192.96292640, radius: 1.41 },
    ElementInfo { symbol: "Tl", z: 81, mass: 204.3830, mono: 204.97442750, radius: 1.45 },
    ElementInfo { symbol: "Pb", z: 82, mass: 207.2000, mono: 207.97665210, radius: 1.46 },
    ElementInfo { symbol: "Bi", z: 83, mass: 208.9800, mono: 208.98039870, radius: 1.48 },
    ElementInfo { symbol: "Po", z: 84, mass: 209.0000, mono: 208.98243040, radius: 1.40 },
    ElementInfo { symbol: "At", z: 85, mass: 210.0000, mono: 209.98714800, radius: 1.50 },
    ElementInfo { symbol: "Rn", z: 86, mass: 222.0000, mono: 222.01757060, radius: 1.50 },
    ElementInfo { symbol: "Fr", z: 87, mass: 223.0000, mono: 223.01973590, radius: 2.60 },
    ElementInfo { symbol: "Ra", z: 88, mass: 226.0000, mono: 226.02540260, radius: 2.20 },
    ElementInfo { symbol: "Ac", z: 89, mass: 227.0000, mono: 227.02775210, radius: 2.15 },
    ElementInfo { symbol: "Th", z: 90, mass: 232.0380, mono: 232.03805530, radius: 2.06 },
    ElementInfo { symbol: "Pa", z: 91, mass: 231.0360, mono: 231.03588400, radius: 2.00 },
    ElementInfo { symbol: "U", z: 92, mass: 238.0290, mono: 238.05078820, radius: 1.96 },
    ElementInfo { symbol: "Np", z: 93, mass: 237.0000, mono: 236.04657000, radius: 1.90 },
    ElementInfo { symbol: "Pu", z: 94, mass: 244.0000, mono: 238.04955990, radius: 1.87 },
    ElementInfo { symbol: "Am", z: 95, mass: 243.0000, mono: 241.05682910, radius: 1.80 },
    ElementInfo { symbol: "Cm", z: 96, mass: 247.0000, mono: 243.06138910, radius: 1.69 },
    ElementInfo { symbol: "Bk", z: 97, mass: 247.0000, mono: 247.07030700, radius: 1.90 },
    ElementInfo { symbol: "Cf", z: 98, mass: 251.0000, mono: 249.07485350, radius: 1.90 },
    ElementInfo { symbol: "Es", z: 99, mass: 252.0000, mono: 252.08298000, radius: 1.90 },
    ElementInfo { symbol: "Fm", z: 100, mass: 257.0000, mono: 257.09510500, radius: 1.90 },
    ElementInfo { symbol: "Md", z: 101, mass: 258.0000, mono: 258.09843100, radius: 1.90 },
    ElementInfo { symbol: "No", z: 102, mass: 259.0000, mono: 259.10103000, radius: 1.90 },
    ElementInfo { symbol: "Lr", z: 103, mass: 262.0000, mono: 262.10963000, radius: 1.90 },
    ElementInfo { symbol: "Rf", z: 104, mass: 267.0000, mono: 267.12153000, radius: 1.90 },
    ElementInfo { symbol: "Db", z: 105, mass: 268.0000, mono: 268.12545000, radius: 1.90 },
    ElementInfo { symbol: "Sg", z: 106, mass: 269.0000, mono: 271.13347000, radius: 1.90 },
    ElementInfo { symbol: "Bh", z: 107, mass: 270.0000, mono: 270.13362000, radius: 1.90 },
    ElementInfo { symbol: "Hs", z: 108, mass: 269.0000, mono: 269.13406000, radius: 1.90 },
    ElementInfo { symbol: "Mt", z: 109, mass: 278.0000, mono: 278.15481000, radius: 1.90 },
    ElementInfo { symbol: "Ds", z: 110, mass: 281.0000, mono: 281.16206000, radius: 1.90 },
    ElementInfo { symbol: "Rg", z: 111, mass: 281.0000, mono: 281.16537000, radius: 1.90 },
    ElementInfo { symbol: "Cn", z: 112, mass: 285.0000, mono: 285.17411000, radius: 1.90 },
    ElementInfo { symbol: "Nh", z: 113, mass: 284.0000, mono: 284.17873000, radius: 1.36 },
    ElementInfo { symbol: "Fl", z: 114, mass: 289.0000, mono: 289.19042000, radius: 1.43 },
    ElementInfo { symbol: "Mc", z: 115, mass: 288.0000, mono: 288.19274000, radius: 1.62 },
    ElementInfo { symbol: "Lv", z: 116, mass: 293.0000, mono: 293.20449000, radius: 1.75 },
    ElementInfo { symbol: "Ts", z: 117, mass: 292.0000, mono: 292.20746000, radius: 1.65 },
    ElementInfo { symbol: "Og", z: 118, mass: 294.0000, mono: 294.21392000, radius: 1.57 },
];

/// "CL" / "cl" / "Cl" -> "Cl".
pub fn normalize_symbol(s: &str) -> String {
    let t = s.trim();
    let mut out = String::new();
    for (i, c) in t.chars().enumerate() {
        if i == 0 {
            out.extend(c.to_uppercase());
        } else {
            out.extend(c.to_lowercase());
        }
    }
    out
}

pub fn element(sym: &str) -> Option<&'static ElementInfo> {
    let n = normalize_symbol(sym);
    ELEMENTS.iter().find(|e| e.symbol == n)
}

pub fn element_by_z(z: i32) -> Option<&'static ElementInfo> {
    if z < 1 || z > 255 {
        return None;
    }
    ELEMENTS.iter().find(|e| e.z as i32 == z)
}

/// Allowed valences of the neutral organic-subset elements (by atomic number).
fn valences(z: u8) -> Option<&'static [u32]> {
    match z {
        5 => Some(&[3]),
        6 => Some(&[4]),
        7 => Some(&[3, 5]),
        8 => Some(&[2]),
        9 => Some(&[1]),
        14 => Some(&[4]),
        15 => Some(&[3, 5]),
        16 => Some(&[2, 4, 6]),
        17 => Some(&[1]),
        33 => Some(&[3, 5]),
        34 => Some(&[2, 4, 6]),
        35 => Some(&[1]),
        53 => Some(&[1]),
        _ => None,
    }
}

/// Implicit hydrogens for an atom given the sum of its bond orders (aromatic
/// bonds count 1.5). A charged atom behaves like its isoelectronic neighbour
/// (N+ like C, O- like F ...). `None` = cannot be determined.
pub fn fill_hydrogens(symbol: &str, charge: i32, bond_sum: f32) -> Option<u8> {
    let e = element(symbol)?;
    let z_eff = e.z as i32 - charge;
    let iso = element_by_z(z_eff).or_else(|| if z_eff == e.z as i32 { Some(e) } else { None })?;
    let list = valences(iso.z)?;
    let used = (bond_sum - 1e-4).ceil().max(0.0) as u32;
    for v in list {
        if *v >= used {
            return Some((*v - used).min(8) as u8);
        }
    }
    Some(0)
}

// ----------------------------------------------------------------------------
// Parsed molecule
// ----------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct PAtom {
    pub element: String,
    pub charge: i32,
    /// partial charge the source states (SDF data field), never computed here
    pub partial: Option<f64>,
    pub isotope: Option<u16>,
    pub pos: Option<[f64; 3]>,
    pub aromatic: bool,
    /// Hydrogens not present as atoms. `None` = unresolved.
    pub implicit_h: Option<u8>,
    /// Source label (PDB atom name) when the format has one.
    pub label: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PBond {
    pub a: usize,
    pub b: usize,
    /// 0.0 = order not perceived (bonds inferred from distances).
    pub order: f32,
    pub aromatic: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ParsedMol {
    pub atoms: Vec<PAtom>,
    pub bonds: Vec<PBond>,
    pub has_coords: bool,
    pub source: String,
    pub id_hint: Option<String>,
    pub notes: Vec<String>,
    /// I2 (2026-11-25): per atom, SMILES tetrahedral chirality (Some(false) = '@' anticlockwise, Some(true) = '@@' clockwise) — SMILES input only
    pub chirality: Vec<Option<bool>>,
    /// I2: per atom, its neighbours in SMILES order (atom index, or -1 for the bracket atom's implicit H) — the frame '@'/'@@' refers to
    pub nbr_order: Vec<Vec<i64>>,
    /// I2b (EDITED 2026-11-26, compiles, unit tests pass 2026-12-14): per bond (same index as `bonds`), the SMILES directional mark as written from `a` to `b`: Some(1) = '/', Some(-1) = '\\', None = no mark
    pub bond_dir: Vec<Option<i8>>,
    /// E10 §A 45 (2026-12-01): distance-inferred pairs within ±0.15 Å of the rule's cutoff (r_i + r_j + 0.45 Å): (a, b, distance, cutoff).
    /// The rule decided them (bond below the cutoff); they are the BORDERLINE cases the judgement site asks about ("is this a bond?").
    pub borderline_bonds: Vec<(usize, usize, f64, f64)>,
    /// I2b: a directional mark sat on a ring-closure bond — that case is not interpreted; stereo identity involving this molecule is UNDECIDED (never guessed)
    pub dir_on_ring_closure: bool,
}

impl ParsedMol {
    fn note(&mut self, s: impl Into<String>) {
        if self.notes.len() < 50 {
            self.notes.push(s.into());
        }
    }

    /// (total hydrogens, resolved). Explicit H atoms always count.
    pub fn hydrogens(&self) -> (u32, bool) {
        let mut total = 0u32;
        let mut resolved = true;
        for a in &self.atoms {
            if a.element == "H" {
                total += 1;
            }
            match a.implicit_h {
                Some(h) => total += h as u32,
                None => {
                    if a.element != "H" {
                        resolved = false;
                    }
                }
            }
        }
        (total, resolved)
    }

    fn degree(&self, i: usize) -> usize {
        self.bonds.iter().filter(|b| b.a == i || b.b == i).count()
    }
}

fn f(s: &str) -> Result<f64, String> {
    s.trim().parse::<f64>().map_err(|_| format!("bad number '{}'", s.trim()))
}

fn finite3(p: [f64; 3]) -> bool {
    p.iter().all(|v| v.is_finite() && v.abs() < 1.0e6)
}

fn bond_sum(mol: &ParsedMol, i: usize) -> f32 {
    mol.bonds.iter().filter(|b| b.a == i || b.b == i).map(|b| b.order).sum()
}

/// Fills `implicit_h` by the valence rule for organic-subset atoms (used for
/// SMILES non-bracket atoms and Molfile atoms, where hydrogens are normally
/// suppressed). Atoms that cannot be resolved stay `None`.
fn apply_valence_fill(mol: &mut ParsedMol, only_unset: bool) {
    for i in 0..mol.atoms.len() {
        if only_unset && mol.atoms[i].implicit_h.is_some() {
            continue;
        }
        if mol.atoms[i].element == "H" {
            mol.atoms[i].implicit_h = Some(0);
            continue;
        }
        let sum = bond_sum(mol, i);
        let (sym, chg) = (mol.atoms[i].element.clone(), mol.atoms[i].charge);
        mol.atoms[i].implicit_h = fill_hydrogens(&sym, chg, sum);
    }
}

// ----------------------------------------------------------------------------
// MDL Molfile / SDF V2000
// ----------------------------------------------------------------------------

/// Partial charges an SDF data field states (PubChem: `> <PUBCHEM_MMFF94_PARTIAL_CHARGES>`, a count line, then "atom charge" rows; an
/// atom not listed has charge 0 in that field). Empty when the file has no such field.
pub fn stated_partial_charges(text: &str, atoms: usize) -> Vec<f64> {
    let mut lines = text.lines().skip_while(|l| !(l.starts_with('>') && l.contains("PARTIAL_CHARGES")));
    if lines.next().is_none() { return Vec::new(); }
    let Some(n) = lines.next().and_then(|l| l.trim().parse::<usize>().ok()) else { return Vec::new() };
    let mut out = vec![0.0; atoms];
    for row in lines.take(n) {
        let mut f = row.split_whitespace();
        match (f.next().and_then(|x| x.parse::<usize>().ok()), f.next().and_then(|x| x.parse::<f64>().ok())) { (Some(i), Some(q)) if i >= 1 && i <= atoms => out[i - 1] = q, _ => return Vec::new() }
    }
    out
}

pub fn parse_molfile(text: &str) -> Result<ParsedMol, String> {
    let lines: Vec<&str> = text.lines().collect();
    let k = lines
        .iter()
        .position(|l| l.contains("V2000") || l.contains("V3000"))
        .ok_or_else(|| "no counts line (V2000) found in Molfile".to_string())?;
    if lines[k].contains("V3000") {
        return Err("Molfile V3000 is not supported by this pipeline (V2000/SDF only)".to_string());
    }
    let counts = lines[k];
    let natoms: usize = counts.get(0..3).unwrap_or("").trim().parse().map_err(|_| "bad atom count in counts line".to_string())?;
    let nbonds: usize = counts.get(3..6).unwrap_or("").trim().parse().map_err(|_| "bad bond count in counts line".to_string())?;
    if lines.len() < k + 1 + natoms + nbonds {
        return Err("Molfile is truncated: fewer atom/bond lines than the counts line states".to_string());
    }
    let mut mol = ParsedMol { source: "molfile-v2000".to_string(), ..Default::default() };
    if let Some(name) = lines.first() {
        let n = name.trim();
        if !n.is_empty() {
            mol.id_hint = Some(n.chars().take(40).collect());
        }
    }
    let mut any_z = false;
    for i in 0..natoms {
        let toks: Vec<&str> = lines[k + 1 + i].split_whitespace().collect();
        if toks.len() < 4 {
            return Err(format!("atom line {} too short", i + 1));
        }
        let pos = [f(toks[0])?, f(toks[1])?, f(toks[2])?];
        if !finite3(pos) {
            return Err(format!("atom {} has out-of-range coordinates", i + 1));
        }
        if pos[2].abs() > 1e-9 {
            any_z = true;
        }
        let raw = toks[3];
        let (sym, iso) = match raw {
            "D" => ("H".to_string(), Some(2u16)),
            "T" => ("H".to_string(), Some(3u16)),
            "A" | "Q" | "*" | "L" | "LP" | "R" | "R#" => {
                return Err(format!("query/pseudo atom '{}' is not supported", raw))
            }
            other => (normalize_symbol(other), None),
        };
        if element(&sym).is_none() {
            mol.note(format!("element '{}' is not in the pipeline's element table: mass and distance-based perception are unavailable for it", sym));
        }
        let mut charge = 0;
        if toks.len() > 5 {
            charge = match toks[5] {
                "1" => 3,
                "2" => 2,
                "3" => 1,
                "5" => -1,
                "6" => -2,
                "7" => -3,
                _ => 0,
            };
        }
        mol.atoms.push(PAtom { element: sym, charge, isotope: iso, pos: Some(pos), aromatic: false, implicit_h: None, label: None, partial: None });
    }
    // A flat (all z = 0) Molfile is a 2D drawing, not a 3D structure.
    mol.has_coords = any_z;
    if !any_z {
        for a in mol.atoms.iter_mut() {
            a.pos = None;
        }
        mol.note("all z coordinates are 0: this Molfile is a 2D drawing, not a 3D structure; coordinates were not kept");
    }
    for j in 0..nbonds {
        let l = lines[k + 1 + natoms + j];
        let a1: usize = l.get(0..3).unwrap_or("").trim().parse().map_err(|_| format!("bad bond line {}", j + 1))?;
        let a2: usize = l.get(3..6).unwrap_or("").trim().parse().map_err(|_| format!("bad bond line {}", j + 1))?;
        let t: u32 = l.get(6..9).unwrap_or("").trim().parse().map_err(|_| format!("bad bond type on line {}", j + 1))?;
        if a1 == 0 || a2 == 0 || a1 > natoms || a2 > natoms || a1 == a2 {
            return Err(format!("bond {} references an invalid atom", j + 1));
        }
        let (order, arom) = match t {
            1 => (1.0, false),
            2 => (2.0, false),
            3 => (3.0, false),
            4 => (1.5, true),
            _ => {
                mol.note(format!("bond {} has query type {}: order not perceived", j + 1, t));
                (0.0, false)
            }
        };
        if arom {
            mol.atoms[a1 - 1].aromatic = true;
            mol.atoms[a2 - 1].aromatic = true;
        }
        mol.bonds.push(PBond { a: a1 - 1, b: a2 - 1, order, aromatic: arom });
    }
    for l in &lines[k + 1 + natoms + nbonds..] {
        if l.starts_with("M  END") || l.starts_with("$$$$") {
            break;
        }
        if l.starts_with("M  CHG") {
            let t: Vec<&str> = l.split_whitespace().collect();
            if t.len() >= 3 {
                let n: usize = t[2].parse().unwrap_or(0);
                for q in 0..n {
                    let (ia, ic) = (3 + q * 2, 4 + q * 2);
                    if ic < t.len() {
                        if let (Ok(ai), Ok(c)) = (t[ia].parse::<usize>(), t[ic].parse::<i32>()) {
                            if ai >= 1 && ai <= mol.atoms.len() {
                                mol.atoms[ai - 1].charge = c;
                            }
                        }
                    }
                }
            }
        }
    }
    apply_valence_fill(&mut mol, true);
    perceive_aromaticity(&mut mol);
    for (atom, q) in mol.atoms.iter_mut().zip(stated_partial_charges(text, natoms)) { atom.partial = Some(q); }
    Ok(mol)
}

/// Aromaticity of structures written with alternating bonds (Hückel 4n+2 on each smallest ring, then on each fused ring system). Only the
/// aromatic FLAGS change; bond orders stay as written, so hydrogen counts are unaffected. Electrons per ring atom: 1 with a double bond
/// inside the ring system; 0 with a double bond out of it to O / S / N, or as a cation; 2 for a lone pair (N, P, O, S, Se, carbanion).
/// Any other atom (sp3 carbon, exocyclic C=C) leaves the ring non-aromatic.
pub fn perceive_aromaticity(mol: &mut ParsedMol) {
    let rings = sssr(mol.atoms.len(), &mol.bonds);
    // fused systems: rings sharing an atom
    let mut systems: Vec<std::collections::BTreeSet<usize>> = Vec::new();
    for r in &rings {
        let mut merged: std::collections::BTreeSet<usize> = r.iter().copied().collect();
        systems.retain(|s| { let touches = s.iter().any(|a| merged.contains(a)); if touches { merged.extend(s.iter().copied()); } !touches });
        systems.push(merged);
    }
    let electrons = |mol: &ParsedMol, atom: usize, system: &std::collections::BTreeSet<usize>| -> Option<u32> {
        let a = &mol.atoms[atom];
        let bonds: Vec<&PBond> = mol.bonds.iter().filter(|b| b.a == atom || b.b == atom).collect();
        let other = |b: &PBond| if b.a == atom { b.b } else { b.a };
        // a sulfur / selenium / phosphorus / arsenic past its lowest valence (sulfoxide, sulfone, phosphazene P) does not take part in an aromatic ring
        // (RDKit's and Ertl's rule; checked on the NCI structures with published TPSA, where a ring with S=O was wrongly aromatic)
        if let Some(lowest) = match a.element.as_str() { "S" | "Se" => Some(2.0), "P" | "As" => Some(3.0), _ => None } {
            let order_sum: f32 = bonds.iter().map(|b| if b.aromatic { 1.5 } else { b.order }).sum::<f32>() + a.implicit_h.unwrap_or(0) as f32;
            if order_sum > lowest + 0.1 { return None; }
        }
        if bonds.iter().any(|b| b.order == 2.0 && system.contains(&other(b))) { return Some(1); }
        if let Some(b) = bonds.iter().find(|b| b.order == 2.0) { return matches!(mol.atoms[other(b)].element.as_str(), "O" | "S" | "N").then_some(0); }
        if a.aromatic { return Some(1); }
        match (a.element.as_str(), a.charge) {
            ("N" | "P", 0) | ("O" | "S" | "Se", 0) | ("C", -1) => Some(2),
            ("C", 1) | ("B", 0) => Some(0),
            _ => None,
        }
    };
    let mut aromatic: Vec<std::collections::BTreeSet<usize>> = Vec::new();
    let mut test = |set: std::collections::BTreeSet<usize>, system: &std::collections::BTreeSet<usize>| {
        let total: Option<u32> = set.iter().map(|&a| electrons(mol, a, system)).sum();
        if total.map(|n| n % 4 == 2).unwrap_or(false) { aromatic.push(set); }
    };
    for r in &rings {
        let set: std::collections::BTreeSet<usize> = r.iter().copied().collect();
        if let Some(system) = systems.iter().find(|s| set.is_subset(s)) { test(set, system); }
    }
    for s in &systems { test(s.clone(), s); }
    for set in aromatic {
        for &a in &set { mol.atoms[a].aromatic = true; }
        // the ring's own bonds: those of a smallest ring lying inside the set
        for r in rings.iter().filter(|r| r.iter().all(|a| set.contains(a))) {
            for i in 0..r.len() {
                let (x, y) = (r[i], r[(i + 1) % r.len()]);
                for b in &mut mol.bonds { if (b.a == x && b.b == y) || (b.a == y && b.b == x) { b.aromatic = true; } }
            }
        }
    }
}

// ----------------------------------------------------------------------------
// XYZ
// ----------------------------------------------------------------------------

pub fn parse_xyz(text: &str) -> Result<ParsedMol, String> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        return Err("empty XYZ".to_string());
    }
    let n: usize = lines[0].trim().parse().map_err(|_| "first XYZ line must be the atom count".to_string())?;
    if n == 0 {
        return Err("XYZ states no atom".to_string());
    }
    if lines.len() < 2 + n {
        return Err("XYZ is truncated: fewer atom lines than the count line states".to_string());
    }
    let mut mol = ParsedMol { source: "xyz".to_string(), has_coords: true, ..Default::default() };
    let comment = lines[1].trim();
    if !comment.is_empty() {
        mol.id_hint = Some(comment.chars().take(40).collect());
    }
    for i in 0..n {
        let t: Vec<&str> = lines[2 + i].split_whitespace().collect();
        if t.len() < 4 {
            return Err(format!("XYZ atom line {} too short", i + 1));
        }
        let sym = if t[0].chars().all(|c| c.is_ascii_digit()) {
            let z: i32 = t[0].parse().unwrap_or(0);
            element_by_z(z).map(|e| e.symbol.to_string()).ok_or_else(|| format!("atomic number {} is not in the element table", t[0]))?
        } else {
            normalize_symbol(t[0])
        };
        let pos = [f(t[1])?, f(t[2])?, f(t[3])?];
        if !finite3(pos) {
            return Err(format!("XYZ atom {} has out-of-range coordinates", i + 1));
        }
        mol.atoms.push(PAtom { element: sym, charge: 0, isotope: None, pos: Some(pos), aromatic: false, implicit_h: None, label: None, partial: None });
    }
    finish_3d_only(&mut mol);
    Ok(mol)
}

/// For sources that give coordinates but no bonds: infer bonds from distances
/// and decide whether hydrogens are all present as atoms.
fn finish_3d_only(mol: &mut ParsedMol) {
    infer_bonds(mol);
    if mol.atoms.iter().any(|a| a.element == "H") {
        for a in mol.atoms.iter_mut() {
            a.implicit_h = Some(0);
        }
    } else if mol.atoms.iter().any(|a| a.element != "H") {
        mol.note("no hydrogen atoms in the input: hydrogen count and formula hydrogens are unresolved (not assumed)");
    }
}

/// Distance-based bonding: a bond exists when 0.4 < d < r1 + r2 + 0.45 (the
/// common covalent-radius rule). Orders are NOT perceived (order 0.0).
pub fn infer_bonds(mol: &mut ParsedMol) {
    // CAPLESS (2026-11-26): every atom is processed — the "more than 5000 atoms: bond inference skipped" refusal is removed — and the pair
    // search is an EXACT uniform cell grid (cell = the largest possible bond length, max(r_i) + max(r_j) + 0.45 A), so only atoms in the 27
    // neighbouring cells are compared: O(n) expected instead of O(n^2). Same bond rule as before: 0.4 A < d < r_i + r_j + 0.45 A.
    let n = mol.atoms.len();
    if mol.atoms.iter().any(|a| element(&a.element).is_none()) {
        mol.note("an element is missing from the radius table: bond inference may be incomplete");
    }
    let existing: BTreeSet<(usize, usize)> = mol.bonds.iter().map(|b| (b.a.min(b.b), b.a.max(b.b))).collect();
    let placed: Vec<(usize, [f64; 3], f64)> = (0..n).filter_map(|i| match (mol.atoms[i].pos, element(&mol.atoms[i].element)) { (Some(p), Some(e)) => Some((i, p, e.radius)), _ => None }).collect();
    let rmax = placed.iter().map(|x| x.2).fold(0.0f64, f64::max);
    let cell = (2.0 * rmax + 0.45).max(0.5);
    let key = |p: &[f64; 3]| ((p[0] / cell).floor() as i64, (p[1] / cell).floor() as i64, (p[2] / cell).floor() as i64);
    let mut grid: std::collections::HashMap<(i64, i64, i64), Vec<usize>> = std::collections::HashMap::new();
    for (k, (_, p, _)) in placed.iter().enumerate() { grid.entry(key(p)).or_default().push(k); }
    let mut new_bonds: Vec<(usize, usize)> = Vec::new();
    let mut borderline: Vec<(usize, usize, f64, f64)> = Vec::new();
    for (k, (i, pi, ri)) in placed.iter().enumerate() {
        let (cx, cy, cz) = key(pi);
        for dx in -1..=1 { for dy in -1..=1 { for dz in -1..=1 {
            if let Some(v) = grid.get(&(cx + dx, cy + dy, cz + dz)) {
                for &m in v {
                    if m <= k { continue; }
                    let (j, pj, rj) = placed[m];
                    let d = dist(pi, &pj);
                    let pair = ((*i).min(j), (*i).max(j));
                    if d > 0.4 && d < ri + rj + 0.45 && !existing.contains(&pair) { new_bonds.push(pair); }
                    // §A 45: near the cutoff the rule's decision is a nomination either way — recorded for the judgement site
                    if d > 0.4 && (d - (ri + rj + 0.45)).abs() < 0.15 && !existing.contains(&pair) { borderline.push((pair.0, pair.1, d, ri + rj + 0.45)); }
                }
            }
        } } }
    }
    new_bonds.sort_unstable();
    for (a, b) in new_bonds { mol.bonds.push(PBond { a, b, order: 0.0, aromatic: false }); }
    borderline.sort_by(|x, y| (x.0, x.1).cmp(&(y.0, y.1)));
    mol.borderline_bonds = borderline;
    if !mol.bonds.is_empty() && mol.bonds.iter().all(|b| b.order == 0.0) {
        mol.note("bonds were inferred from interatomic distances; bond orders are not perceived");
    }
}

// ----------------------------------------------------------------------------
// Small-molecule PDB
// ----------------------------------------------------------------------------

pub fn parse_pdb_small(text: &str) -> Result<ParsedMol, String> {
    let mut mol = ParsedMol { source: "pdb".to_string(), has_coords: true, ..Default::default() };
    let mut serial_to_idx: BTreeMap<i64, usize> = BTreeMap::new();
    let mut conect: Vec<(i64, i64)> = Vec::new();
    for l in text.lines() {
        if l.starts_with("ENDMDL") {
            break;
        }
        if l.starts_with("HEADER") {
            if let Some(id) = l.get(62..66) {
                let id = id.trim();
                if !id.is_empty() {
                    mol.id_hint = Some(id.to_string());
                }
            }
        }
        if l.starts_with("ATOM  ") || l.starts_with("HETATM") {
            if l.len() < 54 {
                return Err("PDB coordinate line is shorter than 54 columns".to_string());
            }
            let alt = l.get(16..17).unwrap_or(" ");
            if alt != " " && alt != "A" {
                continue;
            }
            let serial: i64 = l.get(6..11).unwrap_or("").trim().parse().unwrap_or(mol.atoms.len() as i64 + 1);
            let fld = |a: usize, b: usize| -> Result<f64, String> { f(l.get(a..b).ok_or_else(|| "PDB coordinate columns are not valid text".to_string())?) };
            let pos = [fld(30, 38)?, fld(38, 46)?, fld(46, 54)?];
            if !finite3(pos) {
                return Err("PDB atom with out-of-range coordinates".to_string());
            }
            let name = l.get(12..16).unwrap_or("").trim().to_string();
            let sym = pdb_element(l, &name);
            let charge = l
                .get(78..80)
                .map(|c| {
                    let c = c.trim();
                    if c.len() == 2 {
                        let n: i32 = c[0..1].parse().unwrap_or(0);
                        if c.ends_with('-') { -n } else { n }
                    } else {
                        0
                    }
                })
                .unwrap_or(0);
            serial_to_idx.insert(serial, mol.atoms.len());
            mol.atoms.push(PAtom { element: sym, charge, isotope: None, pos: Some(pos), aromatic: false, implicit_h: None, label: Some(name), partial: None });
        } else if l.starts_with("CONECT") {
            let first: i64 = l.get(6..11).unwrap_or("").trim().parse().unwrap_or(-1);
            for q in 0..4 {
                let lo = 11 + q * 5;
                if let Some(s) = l.get(lo..lo + 5) {
                    if let Ok(o) = s.trim().parse::<i64>() {
                        conect.push((first, o));
                    }
                }
            }
        }
    }
    if mol.atoms.is_empty() {
        return Err("no ATOM/HETATM records found in the PDB text".to_string());
    }
    let mut counts: BTreeMap<(usize, usize), f32> = BTreeMap::new();
    for (a, b) in conect {
        if let (Some(&ia), Some(&ib)) = (serial_to_idx.get(&a), serial_to_idx.get(&b)) {
            if ia != ib {
                *counts.entry((ia.min(ib), ia.max(ib))).or_insert(0.0) += 0.5; // each pair is listed from both ends
            }
        }
    }
    for ((a, b), c) in counts {
        mol.bonds.push(PBond { a, b, order: c.max(1.0), aromatic: false });
    }
    if mol.bonds.is_empty() {
        infer_bonds(&mut mol);
    } else {
        mol.note("bonds taken from CONECT records");
    }
    if mol.atoms.iter().any(|a| a.element == "H") {
        for a in mol.atoms.iter_mut() {
            a.implicit_h = Some(0);
        }
    } else {
        mol.note("no hydrogen atoms in the PDB text: hydrogen count and formula hydrogens are unresolved (not assumed)");
    }
    Ok(mol)
}

fn pdb_element(line: &str, name: &str) -> String {
    if let Some(e) = line.get(76..78) {
        let e = e.trim();
        if !e.is_empty() && e.chars().all(|c| c.is_ascii_alphabetic()) {
            return normalize_symbol(e);
        }
    }
    let letters: String = name.chars().filter(|c| c.is_ascii_alphabetic()).collect();
    if letters.len() >= 2 {
        let two = normalize_symbol(&letters[0..2]);
        if element(&two).is_some() && line.starts_with("HETATM") {
            return two;
        }
    }
    letters.chars().next().map(|c| normalize_symbol(&c.to_string())).unwrap_or_else(|| "X".to_string())
}

// ----------------------------------------------------------------------------
// SMILES (graph only: no coordinates, no stereo)
// ----------------------------------------------------------------------------

pub fn parse_smiles(src: &str) -> Result<ParsedMol, String> {
    let chars: Vec<char> = src.trim().chars().collect();
    if chars.is_empty() {
        return Err("empty SMILES".to_string());
    }
    // 2026-11-25: the 5000-character refusal was removed (never refuse for size)
    let mut mol = ParsedMol { source: "smiles".to_string(), ..Default::default() };
    let mut stack: Vec<usize> = Vec::new();
    let mut prev: Option<usize> = None;
    let mut pending: Option<(f32, bool)> = None;
    let mut rings: BTreeMap<u32, (usize, Option<(f32, bool)>)> = BTreeMap::new();
    let mut stereo_seen = false;
    let (mut chir, mut nbr): (Vec<Option<bool>>, Vec<Vec<i64>>) = (Vec::new(), Vec::new());   // I2
    let (mut bdir, mut pending_dir, mut dir_ring): (Vec<Option<i8>>, Option<i8>, bool) = (Vec::new(), None, false);   // I2b
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '(' => {
                stack.push(prev.ok_or_else(|| "branch before any atom".to_string())?);
                i += 1;
            }
            ')' => {
                prev = Some(stack.pop().ok_or_else(|| "unbalanced ')'".to_string())?);
                i += 1;
            }
            '.' => {
                prev = None;
                pending = None;
                pending_dir = None;
                i += 1;
            }
            '-' => {
                pending = Some((1.0, false));
                i += 1;
            }
            '=' => {
                pending = Some((2.0, false));
                i += 1;
            }
            '#' => {
                pending = Some((3.0, false));
                i += 1;
            }
            '$' => {
                pending = Some((4.0, false));
                i += 1;
            }
            ':' => {
                pending = Some((1.5, true));
                i += 1;
            }
            '/' | '\\' => {
                stereo_seen = true;
                pending = Some((1.0, false));
                pending_dir = Some(if c == '/' { 1 } else { -1 });   // I2b
                i += 1;
            }
            '%' => {
                if i + 2 >= chars.len() || !chars[i + 1].is_ascii_digit() || !chars[i + 2].is_ascii_digit() {
                    return Err("'%' must be followed by two digits".to_string());
                }
                let n = (chars[i + 1].to_digit(10).unwrap() * 10 + chars[i + 2].to_digit(10).unwrap()) as u32;
                let other = rings.get(&n).map(|x| x.0); if pending_dir.take().is_some() { dir_ring = true; } ring_closure(&mut mol, &mut rings, prev, &mut pending, n)?; ring_nbr(&mut nbr, prev, other, n); while bdir.len() < mol.bonds.len() { bdir.push(None); }
                i += 3;
            }
            d if d.is_ascii_digit() => {
                let n = d.to_digit(10).unwrap(); let other = rings.get(&n).map(|x| x.0); if pending_dir.take().is_some() { dir_ring = true; } ring_closure(&mut mol, &mut rings, prev, &mut pending, n)?; ring_nbr(&mut nbr, prev, other, n); while bdir.len() < mol.bonds.len() { bdir.push(None); }
                i += 1;
            }
            '[' => {
                let close = chars[i..].iter().position(|c| *c == ']').ok_or_else(|| "unterminated '[' atom".to_string())? + i;
                let body: String = chars[i + 1..close].iter().collect(); let c_ = if body.contains("@@") { Some(true) } else if body.contains('@') { Some(false) } else { None };
                let atom = parse_bracket(&chars[i + 1..close], &mut stereo_seen)?; let hcount = atom.implicit_h.unwrap_or(0);
                let before = prev; let nb0 = mol.bonds.len(); add_atom(&mut mol, &mut prev, &mut pending, atom); if mol.bonds.len() > nb0 { bdir.push(pending_dir.take()); } else { pending_dir = None; } link_nbr(&mut nbr, before, mol.atoms.len() - 1); chir.push(c_);
                if hcount > 0 { nbr[mol.atoms.len() - 1].push(-1); }
                i = close + 1;
            }
            _ => {
                let (sym, arom, adv) = if c == 'C' && chars.get(i + 1) == Some(&'l') {
                    ("Cl".to_string(), false, 2)
                } else if c == 'B' && chars.get(i + 1) == Some(&'r') {
                    ("Br".to_string(), false, 2)
                } else if "BCNOPSFI".contains(c) {
                    (c.to_string(), false, 1)
                } else if "bcnops".contains(c) {
                    (c.to_ascii_uppercase().to_string(), true, 1)
                } else {
                    return Err(format!("unexpected character '{}' at position {}", c, i));
                };
                let atom = PAtom { element: sym, charge: 0, isotope: None, pos: None, aromatic: arom, implicit_h: None, label: None, partial: None };
                let before = prev; let nb0 = mol.bonds.len(); add_atom(&mut mol, &mut prev, &mut pending, atom); if mol.bonds.len() > nb0 { bdir.push(pending_dir.take()); } else { pending_dir = None; } link_nbr(&mut nbr, before, mol.atoms.len() - 1); chir.push(None);
                i += adv;
            }
        }
    }
    if !stack.is_empty() {
        return Err("unbalanced '(' in SMILES".to_string());
    }
    if !rings.is_empty() {
        return Err("unclosed ring bond digit in SMILES".to_string());
    }
    if stereo_seen {
        mol.note(if dir_ring { "tetrahedral @/@@ and double-bond / \\ marks are interpreted (identity compares them), EXCEPT a / \\ mark on a ring-closure bond: stereo identity with this molecule is undecided" } else { "tetrahedral @/@@ and double-bond / \\ marks are interpreted (identity compares them; a double bond is specified only when both ends carry a marked neighbour bond)" });
    }
    while bdir.len() < mol.bonds.len() { bdir.push(None); }
    mol.chirality = chir; mol.nbr_order = nbr; mol.bond_dir = bdir; mol.dir_on_ring_closure = dir_ring;
    // Hydrogens: bracket atoms were fixed at parse time (implicit_h Some);
    // organic-subset atoms are filled by the valence rule.
    apply_valence_fill(&mut mol, true);
    if mol.atoms.iter().any(|a| a.aromatic) {
        mol.note("aromatic hydrogens are derived from bond-order sums (aromatic bonds = 1.5); they are correct for ordinary rings and should be verified for unusual heteroaromatics");
    }
    perceive_aromaticity(&mut mol);
    Ok(mol)
}

/// I2: neighbour-order bookkeeping in SMILES order
fn link_nbr(nbr: &mut Vec<Vec<i64>>, before: Option<usize>, idx: usize) { while nbr.len() <= idx { nbr.push(Vec::new()); } if let Some(p) = before { nbr[p].push(idx as i64); nbr[idx].push(p as i64); } }
fn ring_nbr(nbr: &mut Vec<Vec<i64>>, cur: Option<usize>, other: Option<usize>, n: u32) {
    let Some(c) = cur else { return }; while nbr.len() <= c { nbr.push(Vec::new()); }
    match other { Some(o) => { if let Some(slot) = nbr[o].iter_mut().find(|x| **x == -(1000 + n as i64)) { *slot = c as i64; } nbr[c].push(o as i64); } None => nbr[c].push(-(1000 + n as i64)) }
}
fn add_atom(mol: &mut ParsedMol, prev: &mut Option<usize>, pending: &mut Option<(f32, bool)>, atom: PAtom) {
    let idx = mol.atoms.len();
    let arom = atom.aromatic;
    mol.atoms.push(atom);
    if let Some(p) = *prev {
        let (order, ar) = pending.take().unwrap_or(if mol.atoms[p].aromatic && arom { (1.5, true) } else { (1.0, false) });
        mol.bonds.push(PBond { a: p, b: idx, order, aromatic: ar });
    } else {
        *pending = None;
    }
    *prev = Some(idx);
}

fn ring_closure(
    mol: &mut ParsedMol,
    rings: &mut BTreeMap<u32, (usize, Option<(f32, bool)>)>,
    prev: Option<usize>,
    pending: &mut Option<(f32, bool)>,
    n: u32,
) -> Result<(), String> {
    let cur = prev.ok_or_else(|| "ring bond digit before any atom".to_string())?;
    if let Some((other, spec)) = rings.remove(&n) {
        if other == cur {
            return Err("ring closure joins an atom to itself".to_string());
        }
        let both_arom = mol.atoms[other].aromatic && mol.atoms[cur].aromatic;
        let (order, ar) = pending.take().or(spec).unwrap_or(if both_arom { (1.5, true) } else { (1.0, false) });
        mol.bonds.push(PBond { a: other, b: cur, order, aromatic: ar });
    } else {
        rings.insert(n, (cur, pending.take()));
    }
    Ok(())
}

fn parse_bracket(body: &[char], stereo_seen: &mut bool) -> Result<PAtom, String> {
    let mut i = 0usize;
    let mut iso: Option<u16> = None;
    let mut digits = String::new();
    while i < body.len() && body[i].is_ascii_digit() {
        digits.push(body[i]);
        i += 1;
    }
    if !digits.is_empty() {
        iso = digits.parse::<u16>().ok();
    }
    if i >= body.len() {
        return Err("empty bracket atom".to_string());
    }
    let first = body[i];
    let (sym, arom) = if first.is_ascii_uppercase() {
        let mut s = first.to_string();
        if i + 1 < body.len() && body[i + 1].is_ascii_lowercase() && element(&format!("{}{}", first, body[i + 1])).is_some() {
            s.push(body[i + 1]);
            i += 1;
        }
        i += 1;
        (s, false)
    } else if first.is_ascii_lowercase() {
        let mut s = first.to_string();
        if i + 1 < body.len() && body[i + 1].is_ascii_lowercase() && matches!(format!("{}{}", first, body[i + 1]).as_str(), "se" | "as") {
            s.push(body[i + 1]);
            i += 1;
        }
        i += 1;
        (normalize_symbol(&s), true)
    } else if first == '*' {
        return Err("wildcard atom '*' is not supported".to_string());
    } else {
        return Err(format!("bad bracket atom start '{}'", first));
    };
    while i < body.len() && (body[i] == '@') {
        *stereo_seen = true;
        i += 1;
    }
    let mut h = 0u8;
    if i < body.len() && body[i] == 'H' {
        i += 1;
        let mut d = String::new();
        while i < body.len() && body[i].is_ascii_digit() {
            d.push(body[i]);
            i += 1;
        }
        h = if d.is_empty() { 1 } else { d.parse::<u8>().unwrap_or(1) };
    }
    let mut charge = 0i32;
    if i < body.len() && (body[i] == '+' || body[i] == '-') {
        let sign = if body[i] == '+' { 1 } else { -1 };
        let mut count = 0i32;
        while i < body.len() && (body[i] == '+' || body[i] == '-') {
            count += 1;
            i += 1;
        }
        let mut d = String::new();
        while i < body.len() && body[i].is_ascii_digit() {
            d.push(body[i]);
            i += 1;
        }
        charge = sign * if d.is_empty() { count } else { d.parse::<i32>().unwrap_or(count) };
    }
    // anything left must be an atom-class label ":n"
    if i < body.len() && body[i] != ':' {
        return Err(format!("unsupported content in bracket atom: '{}'", body[i..].iter().collect::<String>()));
    }
    // 2026-12-16: the atom-map number a reaction SMILES states ("[CH3:1]") is kept as the label "map:1" (it used to be read and discarded); structure::reaction_centres reads it
    let label = if i < body.len() && body[i] == ':' { let d: String = body[i + 1..].iter().collect(); d.parse::<u32>().ok().map(|n| format!("map:{n}")) } else { None };
    Ok(PAtom { element: sym, charge, isotope: iso, pos: None, aromatic: arom, implicit_h: Some(h), label, partial: None })
}

// ----------------------------------------------------------------------------
// Formula, masses, topology
// ----------------------------------------------------------------------------

/// Parses a molecular formula such as "C6H12O6" or "Ca(OH)2" (one level of
/// parentheses). Returns element -> count.
pub fn parse_formula(s: &str) -> Result<BTreeMap<String, u32>, String> {
    let ch: Vec<char> = s.trim().chars().collect();
    if ch.is_empty() {
        return Err("empty formula".to_string());
    }
    fn read_num(ch: &[char], i: &mut usize) -> u32 {
        let mut d = String::new();
        while *i < ch.len() && ch[*i].is_ascii_digit() {
            d.push(ch[*i]);
            *i += 1;
        }
        d.parse::<u32>().unwrap_or(1).max(1)
    }
    let mut out: BTreeMap<String, u32> = BTreeMap::new();
    let mut i = 0usize;
    let mut group: Option<BTreeMap<String, u32>> = None;
    while i < ch.len() {
        let c = ch[i];
        if c == '(' {
            if group.is_some() {
                return Err("nested parentheses are not supported".to_string());
            }
            group = Some(BTreeMap::new());
            i += 1;
        } else if c == ')' {
            let g = group.take().ok_or_else(|| "unbalanced ')'".to_string())?;
            i += 1;
            let m = if i < ch.len() && ch[i].is_ascii_digit() { read_num(&ch, &mut i) } else { 1 };
            for (k, v) in g {
                *out.entry(k).or_insert(0) += v * m;
            }
        } else if c.is_ascii_uppercase() {
            let mut sym = c.to_string();
            i += 1;
            if i < ch.len() && ch[i].is_ascii_lowercase() {
                sym.push(ch[i]);
                i += 1;
            }
            let n = if i < ch.len() && ch[i].is_ascii_digit() { read_num(&ch, &mut i) } else { 1 };
            if element(&sym).is_none() {
                return Err(format!("element '{}' is not in the pipeline's element table", sym));
            }
            match group.as_mut() {
                Some(g) => *g.entry(sym).or_insert(0) += n,
                None => *out.entry(sym).or_insert(0) += n,
            }
        } else if c == '.' || c == ' ' {
            i += 1;
        } else {
            return Err(format!("unexpected character '{}' in formula", c));
        }
    }
    if group.is_some() {
        return Err("unbalanced '(' in formula".to_string());
    }
    Ok(out)
}

/// Hill-system formula string from element counts.
pub fn hill(counts: &BTreeMap<String, u32>) -> String {
    let mut s = String::new();
    let mut push = |sym: &str, n: u32| {
        s.push_str(sym);
        if n > 1 {
            s.push_str(&n.to_string());
        }
    };
    if let Some(c) = counts.get("C") {
        push("C", *c);
        if let Some(h) = counts.get("H") {
            push("H", *h);
        }
        for (k, v) in counts {
            if k != "C" && k != "H" {
                push(k, *v);
            }
        }
    } else {
        for (k, v) in counts {
            push(k, *v);
        }
    }
    s
}

pub struct Composition {
    pub counts: BTreeMap<String, u32>,
    pub hydrogens_resolved: bool,
}

pub fn composition(mol: &ParsedMol) -> Composition {
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    let (h_total, resolved) = mol.hydrogens();
    for a in &mol.atoms {
        if a.element != "H" {
            *counts.entry(a.element.clone()).or_insert(0) += 1;
        }
    }
    if resolved && h_total > 0 {
        counts.insert("H".to_string(), h_total);
    }
    Composition { counts, hydrogens_resolved: resolved }
}

/// (average mass, monoisotopic mass) or None when an element is not in the table.
pub fn masses(counts: &BTreeMap<String, u32>) -> Option<(f64, f64)> {
    let mut avg = 0.0;
    let mut mono = 0.0;
    for (k, v) in counts {
        let e = element(k)?;
        avg += e.mass * *v as f64;
        mono += e.mono * *v as f64;
    }
    Some((avg, mono))
}

/// Bonds that lie on a cycle (non-bridges), by iterative Tarjan low-link.
pub fn ring_bonds(n: usize, bonds: &[PBond]) -> Vec<bool> {
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (bi, b) in bonds.iter().enumerate() {
        adj[b.a].push((b.b, bi));
        adj[b.b].push((b.a, bi));
    }
    let mut disc = vec![0usize; n];
    let mut low = vec![0usize; n];
    let mut timer = 1usize;
    let mut bridge = vec![false; bonds.len()];
    for s in 0..n {
        if disc[s] != 0 {
            continue;
        }
        let mut st: Vec<(usize, usize, usize)> = vec![(s, usize::MAX, 0)];
        disc[s] = timer;
        low[s] = timer;
        timer += 1;
        while !st.is_empty() {
            let top = st.len() - 1;
            let (u, pb, idx) = st[top];
            if idx < adj[u].len() {
                st[top].2 += 1;
                let (v, bi) = adj[u][idx];
                if bi == pb {
                    continue;
                }
                if disc[v] == 0 {
                    disc[v] = timer;
                    low[v] = timer;
                    timer += 1;
                    st.push((v, bi, 0));
                } else if disc[v] < low[u] {
                    low[u] = disc[v];
                }
            } else {
                st.pop();
                if let Some(&(p, _, _)) = st.last() {
                    if low[u] < low[p] {
                        low[p] = low[u];
                    }
                    if low[u] > disc[p] {
                        bridge[pb] = true;
                    }
                }
            }
        }
    }
    bridge.iter().map(|b| !b).collect()
}

/// Connected components count.
pub fn components(n: usize, bonds: &[PBond]) -> usize {
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut Vec<usize>, x: usize) -> usize {
        let mut r = x;
        while p[r] != r {
            r = p[r];
        }
        let mut c = x;
        while p[c] != r {
            let nx = p[c];
            p[c] = r;
            c = nx;
        }
        r
    }
    for b in bonds {
        let (ra, rb) = (find(&mut parent, b.a), find(&mut parent, b.b));
        if ra != rb {
            parent[ra] = rb;
        }
    }
    (0..n).filter(|i| find(&mut parent, *i) == *i).count()
}

/// Simple topological rotatable-bond definition: single (order 1.0, non-aromatic),
/// not in a ring, both ends heavy atoms with at least two heavy neighbours.
/// Bonds whose order was not perceived (0.0) are never counted.
pub fn rotatable_flags(mol: &ParsedMol, in_ring: &[bool]) -> Vec<bool> {
    let heavy_deg = |i: usize| -> usize {
        mol.bonds
            .iter()
            .filter(|b| b.a == i || b.b == i)
            .filter(|b| {
                let other = if b.a == i { b.b } else { b.a };
                mol.atoms[other].element != "H"
            })
            .count()
    };
    mol.bonds
        .iter()
        .enumerate()
        .map(|(bi, b)| {
            (b.order - 1.0).abs() < 1e-6
                && !b.aromatic
                && !in_ring.get(bi).copied().unwrap_or(false)
                && mol.atoms[b.a].element != "H"
                && mol.atoms[b.b].element != "H"
                && heavy_deg(b.a) >= 2
                && heavy_deg(b.b) >= 2
        })
        .collect()
}

pub fn rotatable_bonds(mol: &ParsedMol, in_ring: &[bool]) -> u32 {
    rotatable_flags(mol, in_ring).iter().filter(|r| **r).count() as u32
}

// ----------------------------------------------------------------------------
// Geometry (only when coordinates exist)
// ----------------------------------------------------------------------------

pub fn dist(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

pub fn angle_deg(a: &[f64; 3], c: &[f64; 3], b: &[f64; 3]) -> Option<f64> {
    let u = [a[0] - c[0], a[1] - c[1], a[2] - c[2]];
    let v = [b[0] - c[0], b[1] - c[1], b[2] - c[2]];
    let nu = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
    let nv = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if nu < 1e-9 || nv < 1e-9 {
        return None;
    }
    let cos = ((u[0] * v[0] + u[1] * v[1] + u[2] * v[2]) / (nu * nv)).clamp(-1.0, 1.0);
    Some(cos.acos().to_degrees())
}

#[derive(Debug, Clone, Default)]
pub struct Geom {
    pub centre: [f64; 3],
    pub bbox_min: [f64; 3],
    pub bbox_max: [f64; 3],
    pub bond_lengths: Vec<(usize, f64)>, // (bond index, length)
    pub angles: Vec<(usize, usize, usize, f64)>, // (a, centre, b, degrees)
    pub angles_truncated: bool,
    pub near_contacts: Vec<(usize, usize, f64)>,
    pub near_total: usize,
    pub notes: Vec<String>,
}

// 2026-12-01: MAX_ANGLES (600) and MAX_NEAR (200) removed — geometry measures every angle and every near contact (no caps).
pub const NEAR_CUTOFF: f64 = 3.0;

pub fn geometry(mol: &ParsedMol) -> Option<Geom> {
    if !mol.has_coords || mol.atoms.iter().any(|a| a.pos.is_none()) || mol.atoms.is_empty() {
        return None;
    }
    let mut g = Geom::default();
    let n = mol.atoms.len();
    let mut mn = [f64::MAX; 3];
    let mut mx = [f64::MIN; 3];
    let mut sum = [0.0; 3];
    for a in &mol.atoms {
        let p = a.pos.unwrap();
        for k in 0..3 {
            mn[k] = mn[k].min(p[k]);
            mx[k] = mx[k].max(p[k]);
            sum[k] += p[k];
        }
    }
    g.bbox_min = mn;
    g.bbox_max = mx;
    g.centre = [sum[0] / n as f64, sum[1] / n as f64, sum[2] / n as f64];
    for (bi, b) in mol.bonds.iter().enumerate() {
        g.bond_lengths.push((bi, dist(&mol.atoms[b.a].pos.unwrap(), &mol.atoms[b.b].pos.unwrap())));
    }
    let mut nbr: Vec<Vec<usize>> = vec![Vec::new(); n];
    for b in &mol.bonds {
        nbr[b.a].push(b.b);
        nbr[b.b].push(b.a);
    }
    'outer: for c in 0..n {
        for x in 0..nbr[c].len() {
            for y in (x + 1)..nbr[c].len() {
                // 2026-12-01 (no caps): the MAX_ANGLES (600) break is removed — every bond angle is measured (the count is bounded by the
                // structure: sum of neighbour pairs per atom); `angles_truncated` stays false
                let (a, b) = (nbr[c][x], nbr[c][y]);
                if let Some(d) = angle_deg(&mol.atoms[a].pos.unwrap(), &mol.atoms[c].pos.unwrap(), &mol.atoms[b].pos.unwrap()) {
                    g.angles.push((a, c, b, d));
                }
            }
        }
    }
    {
        // NEAR CONTACTS for EVERY size (2026-12-01; was skipped above 5000 atoms: "more than 5000 atoms: near-contact search skipped"). An exact
        // uniform cell grid (cell = NEAR_CUTOFF) compares each atom only with the 27 surrounding cells — same result as the all-pairs scan.
        let bonded: BTreeSet<(usize, usize)> = mol.bonds.iter().map(|b| (b.a.min(b.b), b.a.max(b.b))).collect();
        let mut grid: std::collections::HashMap<(i64, i64, i64), Vec<usize>> = std::collections::HashMap::new();
        let key = |p: &[f64; 3]| ((p[0] / NEAR_CUTOFF).floor() as i64, (p[1] / NEAR_CUTOFF).floor() as i64, (p[2] / NEAR_CUTOFF).floor() as i64);
        for i in 0..n { grid.entry(key(&mol.atoms[i].pos.unwrap())).or_default().push(i); }
        let mut near: Vec<(usize, usize, f64)> = Vec::new();
        for i in 0..n {
            let pi = mol.atoms[i].pos.unwrap();
            let (cx, cy, cz) = key(&pi);
            for dx in -1..=1 { for dy in -1..=1 { for dz in -1..=1 {
                let Some(cell) = grid.get(&(cx + dx, cy + dy, cz + dz)) else { continue };
                for &j in cell {
                    if j <= i { continue; }
                    let d = dist(&pi, &mol.atoms[j].pos.unwrap());
                    if d >= NEAR_CUTOFF || bonded.contains(&(i, j)) {
                        continue;
                    }
                    // skip 1-3 neighbours (share a bonded atom)
                    if nbr[i].iter().any(|x| nbr[j].contains(x)) {
                        continue;
                    }
                    near.push((i, j, d));
                }
            } } }
        }
        near.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
        g.near_total = near.len();
        // 2026-12-01 (no caps): the top-200 truncation is removed — every near contact is kept, nearest first
        g.near_contacts = near;
    }
    Some(g)
}

// ----------------------------------------------------------------------------
// Functional groups (graph patterns that are exactly definable)
// ----------------------------------------------------------------------------

pub struct Fg {
    pub name: &'static str,
    pub smarts: &'static str,
    pub class: &'static str,
    pub atoms: Vec<usize>,
}

pub fn functional_groups(mol: &ParsedMol) -> Vec<Fg> {
    let n = mol.atoms.len();
    let mut adj: Vec<Vec<(usize, f32)>> = vec![Vec::new(); n];
    for b in &mol.bonds {
        adj[b.a].push((b.b, b.order));
        adj[b.b].push((b.a, b.order));
    }
    let hcount = |i: usize| -> u32 {
        let explicit = adj[i].iter().filter(|(j, _)| mol.atoms[*j].element == "H").count() as u32;
        explicit + mol.atoms[i].implicit_h.unwrap_or(0) as u32
    };
    let heavy_nbrs = |i: usize| -> Vec<(usize, f32)> { adj[i].iter().copied().filter(|(j, _)| mol.atoms[*j].element != "H").collect() };
    let mut out: Vec<Fg> = Vec::new();
    for i in 0..n {
        let e = mol.atoms[i].element.as_str();
        if e == "O" && mol.atoms[i].implicit_h.is_some() {
            let hn = heavy_nbrs(i);
            if hn.len() == 1 && (hn[0].1 - 1.0).abs() < 1e-6 && hcount(i) >= 1 && mol.atoms[hn[0].0].element == "C" {
                // carboxylic acid when the carbon also carries =O
                let c = hn[0].0;
                let has_carbonyl = heavy_nbrs(c).iter().any(|(j, o)| *j != i && mol.atoms[*j].element == "O" && (*o - 2.0).abs() < 1e-6);
                if has_carbonyl {
                    out.push(Fg { name: "Carboxylic acid", smarts: "C(=O)[OX2H]", class: "carboxylic_acid", atoms: vec![c, i] });
                } else {
                    out.push(Fg { name: "Hydroxyl", smarts: "[OX2H]", class: "alcohol_or_phenol", atoms: vec![i] });
                }
            }
        }
        if e == "C" {
            for (j, o) in heavy_nbrs(i) {
                if mol.atoms[j].element == "O" && (o - 2.0).abs() < 1e-6 {
                    out.push(Fg { name: "Carbonyl", smarts: "C=O", class: "carbonyl", atoms: vec![i, j] });
                }
                if mol.atoms[j].element == "N" && (o - 3.0).abs() < 1e-6 {
                    out.push(Fg { name: "Nitrile", smarts: "C#N", class: "nitrile", atoms: vec![i, j] });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const WATER_MOL: &str = "water\n  test\n\n  3  2  0  0  0  0  0  0  0  0999 V2000\n    0.0000    0.0000    0.1173 O   0  0  0  0  0  0  0  0  0  0  0  0\n    0.0000    0.7572   -0.4692 H   0  0  0  0  0  0  0  0  0  0  0  0\n    0.0000   -0.7572   -0.4692 H   0  0  0  0  0  0  0  0  0  0  0  0\n  1  2  1  0\n  1  3  1  0\nM  END\n";

    #[test]
    fn smiles_ethanol_formula_and_mass() {
        let m = parse_smiles("CCO").unwrap();
        let c = composition(&m);
        assert!(c.hydrogens_resolved);
        assert_eq!(hill(&c.counts), "C2H6O");
        let (avg, mono) = masses(&c.counts).unwrap();
        assert!((avg - 46.069).abs() < 0.01);
        assert!((mono - 46.0419).abs() < 0.001);
    }

    #[test]
    fn smiles_benzene_and_branches_and_rings() {
        let b = parse_smiles("c1ccccc1").unwrap();
        assert_eq!(hill(&composition(&b).counts), "C6H6");
        let ring = ring_bonds(b.atoms.len(), &b.bonds);
        assert!(ring.iter().all(|r| *r));
        let acid = parse_smiles("CC(=O)O").unwrap();
        assert_eq!(hill(&composition(&acid).counts), "C2H4O2");
        let fgs = functional_groups(&acid);
        assert!(fgs.iter().any(|f| f.class == "carboxylic_acid"));
    }

    #[test]
    fn smiles_bracket_charge_and_errors() {
        let m = parse_smiles("[NH4+]").unwrap();
        assert_eq!(hill(&composition(&m).counts), "H4N");
        assert_eq!(m.atoms[0].charge, 1);
        assert!(parse_smiles("C(C").is_err());
        assert!(parse_smiles("C1CC").is_err());
        assert!(parse_smiles("X").is_err());
        assert!(parse_smiles("").is_err());
    }

    #[test]
    fn molfile_water_geometry_is_computed_not_defaulted() {
        let m = parse_molfile(WATER_MOL).unwrap();
        assert!(m.has_coords);
        assert_eq!(m.atoms.len(), 3);
        let g = geometry(&m).unwrap();
        // O-H length from the coordinates: sqrt(0.7572^2 + 0.5865^2) ~= 0.9578
        assert!((g.bond_lengths[0].1 - 0.9578).abs() < 0.001);
        let ang = g.angles.iter().find(|a| a.1 == 0).unwrap().3;
        assert!((ang - 104.5).abs() < 0.2);
        assert_eq!(hill(&composition(&m).counts), "H2O");
    }

    #[test]
    fn flat_molfile_is_a_drawing_not_a_structure() {
        let flat = WATER_MOL.replace("0.1173", "0.0000").replace("-0.4692", "0.0000");
        let m = parse_molfile(&flat).unwrap();
        assert!(!m.has_coords);
        assert!(geometry(&m).is_none());
    }

    #[test]
    fn molfile_v3000_and_truncation_are_refused() {
        assert!(parse_molfile("x\n\n\n  0  0  0  0  0  0  0  0  0  0999 V3000\n").is_err());
        assert!(parse_molfile("x\n\n\n  5  0  0  0  0  0  0  0  0  0999 V2000\n").is_err());
    }

    #[test]
    fn xyz_infers_bonds_and_never_assumes_hydrogens() {
        let xyz = "3\nwater\nO 0.0 0.0 0.1173\nH 0.0 0.7572 -0.4692\nH 0.0 -0.7572 -0.4692\n";
        let m = parse_xyz(xyz).unwrap();
        assert_eq!(m.bonds.len(), 2);
        assert!(m.bonds.iter().all(|b| b.order == 0.0));
        let heavy_only = parse_xyz("2\nCO\nC 0 0 0\nO 1.43 0 0\n").unwrap();
        assert!(!composition(&heavy_only).hydrogens_resolved);
    }

    #[test]
    fn pdb_small_reads_coordinates_columns() {
        let pdb = "HETATM    1  O   HOH A   1       0.000   0.000   0.117  1.00  0.00           O  \nHETATM    2  H1  HOH A   1       0.000   0.757  -0.469  1.00  0.00           H  \nHETATM    3  H2  HOH A   1       0.000  -0.757  -0.469  1.00  0.00           H  \nEND\n";
        let m = parse_pdb_small(pdb).unwrap();
        assert_eq!(m.atoms.len(), 3);
        assert!((m.atoms[1].pos.unwrap()[1] - 0.757).abs() < 1e-9);
        assert_eq!(m.bonds.len(), 2);
    }

    #[test]
    fn formula_parser_handles_groups_and_rejects_unknown() {
        let f = parse_formula("Ca(OH)2").unwrap();
        assert_eq!(hill(&f), "CaH2O2");
        assert!(parse_formula("Xx2").is_err());
        assert!(parse_formula("((C)").is_err());
    }

    #[test]
    fn rotatable_bonds_butane_has_one() {
        let m = parse_smiles("CCCC").unwrap();
        let ring = ring_bonds(m.atoms.len(), &m.bonds);
        assert_eq!(rotatable_bonds(&m, &ring), 1);
    }

    #[test]
    fn near_contacts_exclude_bonded_and_one_three() {
        let xyz = "4\nx\nC 0 0 0\nC 1.5 0 0\nC 3.0 0 0\nC 0 2.5 0\n";
        let m = parse_xyz(xyz).unwrap();
        let g = geometry(&m).unwrap();
        // atoms 0 and 3 are 2.5 A apart, not bonded, no shared neighbour -> contact
        assert!(g.near_contacts.iter().any(|c| c.0 == 0 && c.1 == 3));
        assert!(!g.near_contacts.iter().any(|c| c.0 == 0 && c.1 == 2));
    }
}

// ===== MOLECULAR IDENTITY ON THE GRAPH (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14) =====
// Two notations name the SAME molecule when their parsed molecular graphs are isomorphic — not when their strings are equal ("CCO", "OCC", "C(O)C" are one
// molecule). Identity here is CONSTITUTION: heavy atoms (element, charge, isotope, aromaticity, total attached H) and bonds (order / aromatic); explicit H atoms are
// folded into their neighbour's H count so "[H]OC" = "OC". Stereo (@, /, \) is NOT distinguished (stated; a stereo layer is a later addition).
// `identity_key` = Weisfeiler–Lehman colour refinement → an order-independent hash (FNV-1a, stable across builds): equal keys are CANDIDATES (WL can collide on
// rare highly symmetric graphs), so `same_molecule` CONFIRMS by an exact isomorphism search constrained by the refined colours. The search has a step budget; when it
// runs out the answer is `None` = UNDECIDED (reported to the caller, never turned into yes or no).
fn mz_fnv(mut h: u64, x: &[u8]) -> u64 { for b in x { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); } h }
struct HeavyGraph { nb: Vec<Vec<(usize, u8)>>, inv: Vec<u64>, keep: Vec<usize> }
fn heavy_graph(m: &ParsedMol) -> HeavyGraph {
    let all_h = m.atoms.iter().all(|a| a.element == "H");
    let keep: Vec<usize> = (0..m.atoms.len()).filter(|&i| all_h || m.atoms[i].element != "H").collect();
    let pos: std::collections::HashMap<usize, usize> = keep.iter().enumerate().map(|(k, &i)| (i, k)).collect();
    let mut nb: Vec<Vec<(usize, u8)>> = vec![Vec::new(); keep.len()]; let mut hcount = vec![0u32; keep.len()];
    for b in &m.bonds {
        let bt: u8 = if b.aromatic { 9 } else { (b.order * 2.0).round().clamp(0.0, 8.0) as u8 };
        match (pos.get(&b.a), pos.get(&b.b)) { (Some(&x), Some(&y)) => { nb[x].push((y, bt)); nb[y].push((x, bt)); } (Some(&x), None) => hcount[x] += 1, (None, Some(&y)) => hcount[y] += 1, _ => {} }
    }
    let inv = keep.iter().enumerate().map(|(k, &i)| { let a = &m.atoms[i]; mz_fnv(0xcbf29ce484222325, format!("{}|{}|{:?}|{}|{}|{}", a.element, a.charge, a.isotope, a.aromatic, a.implicit_h.unwrap_or(0) as u32 + hcount[k], nb[k].len()).as_bytes()) }).collect();
    HeavyGraph { nb, inv, keep }
}
fn wl_refine(g: &HeavyGraph) -> Vec<u64> {
    let n = g.inv.len(); let mut col = g.inv.clone();
    let distinct = |c: &Vec<u64>| { let mut s = c.clone(); s.sort(); s.dedup(); s.len() };
    for _ in 0..n.max(1) {
        let before = distinct(&col);
        let next: Vec<u64> = (0..n).map(|v| { let mut ns: Vec<u64> = g.nb[v].iter().map(|&(u, bt)| mz_fnv(col[u], &[bt])).collect(); ns.sort(); ns.iter().fold(mz_fnv(0xcbf29ce484222325, &col[v].to_le_bytes()), |h, x| mz_fnv(h, &x.to_le_bytes())) }).collect();
        col = next;
        if distinct(&col) == before { break; }
    }
    col
}
/// Per atom (same indices as `m.atoms`): the Weisfeiler-Lehman colour class of a heavy atom, None for an explicit hydrogen. Different classes PROVE different constitution (2026-12-16).
pub fn atom_classes(m: &ParsedMol) -> Vec<Option<u64>> {
    let g = heavy_graph(m); let c = wl_refine(&g);
    let mut out = vec![None; m.atoms.len()];
    for (k, &i) in g.keep.iter().enumerate() { out[i] = Some(c[k]); }
    out
}
/// Order-independent constitution key of a parsed molecule (a CANDIDATE identity — confirm with `same_molecule`).
pub fn identity_key(m: &ParsedMol) -> String {
    let g = heavy_graph(m); let mut c = wl_refine(&g); c.sort();
    let h = c.iter().fold(mz_fnv(0xcbf29ce484222325, &(c.len() as u64).to_le_bytes()), |h, x| mz_fnv(h, &x.to_le_bytes()));
    format!("wl-{:016x}-{}", h, c.len())
}
/// Some(true) = same constitution (isomorphic), Some(false) = different, None = undecided (search budget exhausted).
pub fn same_molecule(a: &ParsedMol, b: &ParsedMol) -> Option<bool> { same_molecule_inner(a, b, false) }
fn same_molecule_inner(a: &ParsedMol, b: &ParsedMol, stereo_on: bool) -> Option<bool> {
    let (ga, gb) = (heavy_graph(a), heavy_graph(b)); let n = ga.inv.len();
    if n != gb.inv.len() { return Some(false); }
    let (ca, cb) = (wl_refine(&ga), wl_refine(&gb));
    { let (mut x, mut y) = (ca.clone(), cb.clone()); x.sort(); y.sort(); if x != y { return Some(false); } }
    let adj_b: std::collections::HashMap<(usize, usize), u8> = gb.nb.iter().enumerate().flat_map(|(v, l)| l.iter().map(move |&(u, bt)| ((v, u), bt))).collect();
    let mut map = vec![usize::MAX; n]; let mut used = vec![false; n]; let mut budget: u64 = 2_000_000;
    fn go(v: usize, n: usize, ga: &HeavyGraph, ca: &[u64], cb: &[u64], adj_b: &std::collections::HashMap<(usize, usize), u8>, map: &mut Vec<usize>, used: &mut Vec<bool>, budget: &mut u64, accept: &dyn Fn(&[usize]) -> bool) -> Option<bool> {
        if v == n { return Some(accept(map)); }   // I2: a complete mapping is accepted only if `accept` agrees (stereo); otherwise the search backtracks to other mappings
        for w in 0..n {
            if *budget == 0 { return None; } *budget -= 1;
            if used[w] || ca[v] != cb[w] { continue; }
            let ok = ga.nb[v].iter().all(|&(u, bt)| map[u] == usize::MAX || adj_b.get(&(w, map[u])) == Some(&bt));
            if !ok { continue; }
            map[v] = w; used[w] = true;
            match go(v + 1, n, ga, ca, cb, adj_b, map, used, budget, accept) { Some(true) => return Some(true), None => return None, Some(false) => {} }
            map[v] = usize::MAX; used[w] = false;
        }
        Some(false)
    }
    if stereo_on && (a.dir_on_ring_closure || b.dir_on_ring_closure) { return None; }   // I2b: uninterpreted directional mark → undecided, never guessed
    let stereo = stereo_on;
    let accept = |m: &[usize]| -> bool { if !stereo { return true; } stereo_consistent(a, b, &ga, &gb, m) };
    go(0, n, &ga, &ca, &cb, &adj_b, &mut map, &mut used, &mut budget, &accept)
}
/// I2: under a heavy-atom mapping, every tetrahedral centre must agree: both unspecified, or both specified with the same handedness after re-expressing A's neighbour
/// order in B's atoms (parity of the permutation flips @ ↔ @@). One specified and one not = DIFFERENT stereo (stated as such by `same_molecule_stereo`).
fn stereo_consistent(a: &ParsedMol, b: &ParsedMol, ga: &HeavyGraph, gb: &HeavyGraph, m: &[usize]) -> bool {
    let pos_a: std::collections::HashMap<usize, usize> = ga.keep.iter().enumerate().map(|(h, &o)| (o, h)).collect();
    for (ha, &oa) in ga.keep.iter().enumerate() {
        let ob = gb.keep[m[ha]];
        let (ca, cb) = (a.chirality.get(oa).copied().flatten(), b.chirality.get(ob).copied().flatten());
        match (ca, cb) { (None, None) => continue, (Some(_), None) | (None, Some(_)) => return false, _ => {} }
        let norm = |mol: &ParsedMol, x: i64| -> i64 { if x < 0 || mol.atoms.get(x as usize).map_or(true, |at| at.element == "H") { -1 } else { x } };
        let mapped: Vec<i64> = a.nbr_order.get(oa).cloned().unwrap_or_default().iter().map(|&x| { let y = norm(a, x); if y < 0 { -1 } else { pos_a.get(&(y as usize)).map(|&h| gb.keep[m[h]] as i64).unwrap_or(-2) } }).collect();
        let target: Vec<i64> = b.nbr_order.get(ob).cloned().unwrap_or_default().iter().map(|&x| norm(b, x)).collect();
        if mapped.len() != target.len() || mapped.iter().filter(|x| **x == -1).count() > 1 { return false; }
        // permutation parity: positions of `mapped` items in `target`
        let mut perm: Vec<usize> = Vec::with_capacity(mapped.len()); for x in &mapped { match target.iter().position(|t| t == x) { Some(p) => perm.push(p), None => return false } }
        let mut seen = vec![false; perm.len()]; let mut swaps = 0; for i in 0..perm.len() { if seen[i] { continue; } let mut j = i; let mut len = 0; while !seen[j] { seen[j] = true; j = perm[j]; len += 1; } swaps += len - 1; }
        if (ca.unwrap() == cb.unwrap()) != (swaps % 2 == 0) { return false; }
    }
    // I2b (EDITED 2026-11-26, compiles, unit tests pass 2026-12-14): every specified double bond must map onto a specified double bond with the same cis/trans relation. B's relation is
    // re-expressed for the mapped substituents: choosing the OTHER substituent on one end flips cis ↔ trans (an sp2 end has at most two). One side specified, the other not = different.
    let to_b = |o: usize| -> Option<usize> { pos_a.get(&o).map(|&h| gb.keep[m[h]]) };
    let (da, db) = (double_bond_configs(a), double_bond_configs(b));
    if da.len() != db.len() { return false; }
    for &(u, n, v, w, cis) in &da {
        let (Some(u2), Some(n2), Some(v2), Some(w2)) = (to_b(u), to_b(n), to_b(v), to_b(w)) else { return false };
        let Some(&(bu, bn, bv, bw, bcis)) = db.iter().find(|c| (c.0 == u2 && c.2 == v2) || (c.0 == v2 && c.2 == u2)) else { return false };
        let (bn, bw) = if bu == u2 { (bn, bw) } else { let _ = bv; (bw, bn) };
        if (bcis ^ (n2 != bn) ^ (w2 != bw)) != cis { return false; }
    }
    true
}

/// I2b: specified double bonds of a SMILES-parsed molecule as (u, n, v, w, cis): u=v is the double bond (non-aromatic, order 2), n / w a neighbour of u / v whose bond
/// carries a '/' or '\\' mark, cis = n and w lie on the same side. Side of a neighbour: a mark written u→n gives n the mark's side; written n→u, the opposite side
/// (F/C=C/F → trans, F/C=C\\F → cis). A double bond with a mark on only one end is unspecified (SMILES rule) and not listed.
pub fn double_bond_configs(mol: &ParsedMol) -> Vec<(usize, usize, usize, usize, bool)> {
    let side = |end: usize, skip: usize| -> Option<(usize, i8)> {
        mol.bonds.iter().enumerate().filter(|(j, b)| *j != skip && (b.a == end || b.b == end)).find_map(|(j, b)| mol.bond_dir.get(j).copied().flatten().map(|d| if b.a == end { (b.b, d) } else { (b.a, -d) }))
    };
    mol.bonds.iter().enumerate().filter(|(_, b)| !b.aromatic && b.order == 2.0).filter_map(|(k, b)| { let ((n, sn), (w, sw)) = (side(b.a, k)?, side(b.b, k)?); Some((b.a, n, b.b, w, sn == sw)) }).collect()
}
/// I2: identity INCLUDING tetrahedral stereo (Some(true) same stereoisomer, Some(false) different constitution OR different stereo, None undecided)
pub fn same_molecule_stereo(a: &ParsedMol, b: &ParsedMol) -> Option<bool> { same_molecule_inner(a, b, true) }

/// NATIVE FINGERPRINT (EDITED 2026-11-26, compiles, unit tests pass 2026-12-14): circular atom-environment identifiers in the ECFP manner. Iteration 0 = the heavy-atom invariant
/// (element, charge, isotope, aromaticity, total H, heavy degree); iteration r = hash(previous identifier, sorted (bond type, neighbour identifier) pairs). Every identifier
/// of iterations 0..=radius is kept, as an UNFOLDED set of distinct u64 values (no bit folding, so no folding collisions; radius 2 = ECFP4-like). It is not bit-identical to
/// RDKit's Morgan (other invariants and hash), so values compare WITHIN this engine only — stated in every result.
pub fn circular_fingerprint(m: &ParsedMol, radius: usize) -> std::collections::BTreeSet<u64> {
    let g = heavy_graph(m); let mut ids = g.inv.clone(); let mut out: std::collections::BTreeSet<u64> = ids.iter().copied().collect();
    for _ in 0..radius {
        ids = (0..ids.len()).map(|v| { let mut ns: Vec<(u8, u64)> = g.nb[v].iter().map(|&(u, bt)| (bt, ids[u])).collect(); ns.sort();
            ns.iter().fold(mz_fnv(0xcbf29ce484222325, &ids[v].to_le_bytes()), |h, (bt, x)| mz_fnv(mz_fnv(h, &[*bt]), &x.to_le_bytes())) }).collect();
        out.extend(ids.iter().copied());
    }
    out
}

/// NATIVE SUBSTRUCTURE SEARCH (EDITED 2026-11-26, compiles, unit tests pass 2026-12-14): every embedding of a PATTERN parsed from SMILES syntax into a target, over heavy atoms. An atom
/// matches on element, aromaticity and (when the pattern atom is a bracket atom with a charge) charge; a pattern bond matches a target bond of the same order (aromatic ↔
/// aromatic). Hydrogens are not matched. Embeddings are reported once per distinct target atom SET (automorphisms of the pattern collapse). Ok(None) = the search budget
/// ran out (undecided, never a partial answer presented as complete). Full SMARTS (queries like [#6], ~, *, a/A, logical , ; !, recursive $()) is NOT native — the caller refuses it by name.
pub fn substructure_matches(pat: &ParsedMol, tgt: &ParsedMol, budget: u64) -> Option<Vec<Vec<usize>>> {
    let (gp, gt) = (heavy_graph(pat), heavy_graph(tgt)); let n = gp.keep.len();
    if n == 0 || n > gt.keep.len() { return Some(Vec::new()); }
    let adj_t: std::collections::HashMap<(usize, usize), u8> = gt.nb.iter().enumerate().flat_map(|(v, l)| l.iter().map(move |&(u, bt)| ((v, u), bt))).collect();
    let atom_ok = |pv: usize, tv: usize| -> bool { let (a, b) = (&pat.atoms[gp.keep[pv]], &tgt.atoms[gt.keep[tv]]); a.element == b.element && a.aromatic == b.aromatic && (a.charge == 0 || a.charge == b.charge) && gp.nb[pv].len() <= gt.nb[tv].len() };
    // order pattern atoms so each (after the first of its component) has an already-placed neighbour — prunes early
    let mut order: Vec<usize> = Vec::with_capacity(n); let mut placed = vec![false; n];
    while order.len() < n { let start = (0..n).find(|&v| !placed[v]).unwrap(); let mut q = std::collections::VecDeque::from([start]); placed[start] = true;
        while let Some(v) = q.pop_front() { order.push(v); for &(u, _) in &gp.nb[v] { if !placed[u] { placed[u] = true; q.push_back(u); } } } }
    let mut map = vec![usize::MAX; n]; let mut used = vec![false; gt.keep.len()]; let mut budget = budget; let mut found: std::collections::BTreeSet<Vec<usize>> = std::collections::BTreeSet::new();
    fn go(k: usize, order: &[usize], gp: &HeavyGraph, gt: &HeavyGraph, adj_t: &std::collections::HashMap<(usize, usize), u8>, atom_ok: &dyn Fn(usize, usize) -> bool, map: &mut Vec<usize>, used: &mut Vec<bool>, budget: &mut u64, found: &mut std::collections::BTreeSet<Vec<usize>>) -> bool {
        if k == order.len() { let mut set: Vec<usize> = map.iter().map(|&t| gt.keep[t]).collect(); set.sort(); found.insert(set); return true; }
        let v = order[k];
        for w in 0..gt.keep.len() {
            if *budget == 0 { return false; } *budget -= 1;
            if used[w] || !atom_ok(v, w) { continue; }
            if !gp.nb[v].iter().all(|&(u, bt)| map[u] == usize::MAX || adj_t.get(&(w, map[u])) == Some(&bt)) { continue; }
            map[v] = w; used[w] = true;
            let ok = go(k + 1, order, gp, gt, adj_t, atom_ok, map, used, budget, found);
            map[v] = usize::MAX; used[w] = false;
            if !ok { return false; }
        }
        true
    }
    if go(0, &order, &gp, &gt, &adj_t, &atom_ok, &mut map, &mut used, &mut budget, &mut found) { Some(found.into_iter().collect()) } else { None }
}

// ===== NATIVE PERCEPTION ported from the removed RDKit path (EDITED 2026-11-25, compiles, unit tests pass 2026-12-14) =====
// Operator: remove the non-native parse, drop nothing. RDKit (chemistry-mcp `chem_analyze`) gave hybridization, ring count, aromatic-ring count and canonical SMILES;
// the native analysis lacked them. Ported here as stated rules / exact algorithms:
/// Hybridization from the PERCEIVED bonds (orders known): H → "S"; a triple bond or two double bonds on the atom → "SP"; any double / aromatic bond or an aromatic atom → "SP2";
/// only single bonds with degree + H <= 4 → "SP3"; anything else, or any bond whose order was not perceived (distance-inferred bonds, order 0) → None (stays Unspecified, never guessed).
/// Limitation stated: conjugation effects (amide N, enol O lone pairs counted SP2 by some toolkits) are NOT applied.
pub fn hybridization(m: &ParsedMol, i: usize) -> Option<&'static str> {
    let a = &m.atoms[i];
    let bs: Vec<&PBond> = m.bonds.iter().filter(|b| b.a == i || b.b == i).collect();
    if bs.iter().any(|b| b.order == 0.0 && !b.aromatic) { return None; }
    if a.element == "H" { return Some("S"); }
    let triples = bs.iter().filter(|b| !b.aromatic && (b.order - 3.0).abs() < 0.01).count();
    let doubles = bs.iter().filter(|b| !b.aromatic && (b.order - 2.0).abs() < 0.01).count();
    if triples >= 1 || doubles >= 2 { return Some("SP"); }
    if doubles == 1 || a.aromatic || bs.iter().any(|b| b.aromatic) { return Some("SP2"); }
    let h = a.implicit_h.unwrap_or(0) as usize;
    if bs.len() + h <= 4 { Some("SP3") } else { None }
}

// ----------------------------------------------------------------------------
// Topological polar surface area (Ertl, Rohde, Selzer 2000; N and O only, as the NCI reference values and RDKit's default are)
// ----------------------------------------------------------------------------

/// Ertl's polar-fragment contributions (Å²), keyed by element, aromatic, charge, total hydrogens, the sorted bond orders to heavy atoms (S single, D double, T triple,
/// A aromatic) and whether the atom lies in a 3-membered ring. These 29 environments are the ones the 5,000 NCI structures with published TPSA values contain; each maps
/// to one value (checked: no environment has two). An environment outside the table has NO value here: the molecule's TPSA is then absent and the atom is named.
const TPSA_TABLE: &[(&str, bool, i32, u32, &str, bool, f64)] = &[
    ("O", false, 0, 0, "D", false, 17.07),
    ("O", false, 0, 1, "S", false, 20.23),
    ("O", false, 0, 0, "SS", false, 9.23),
    ("N", false, 0, 1, "SS", false, 12.03),
    ("N", true, 0, 0, "AA", false, 12.89),
    ("N", false, 0, 2, "S", false, 26.02),
    ("N", false, 0, 0, "SSS", false, 3.24),
    ("O", false, -1, 0, "S", false, 23.06),
    ("N", false, 1, 0, "DSS", false, 3.01),
    ("N", false, 0, 0, "DS", false, 12.36),
    ("N", false, 0, 0, "T", false, 23.79),
    ("N", true, 1, 0, "AAS", false, 3.88),
    ("N", true, 0, 0, "AAS", false, 4.93),
    ("N", true, 0, 1, "AA", false, 15.79),
    ("N", false, 0, 1, "D", false, 23.85),
    ("O", true, 0, 0, "AA", false, 13.14),
    ("O", false, 1, 0, "DS", false, 11.3),
    ("N", false, 1, 0, "SSSS", false, 0.0),
    ("O", false, 0, 0, "SS", true, 12.53),
    ("O", true, 1, 0, "AA", false, 11.3),
    ("N", false, 0, 0, "SSS", true, 3.01),
    ("O", false, 1, 1, "SS", false, 12.8),
    ("N", true, 0, 0, "AAA", false, 4.41),
    ("N", false, 1, 1, "DS", false, 13.97),
    ("N", false, 1, 3, "S", false, 27.64),
    ("N", false, 1, 0, "DD", false, 14.1),
    ("N", false, -1, 0, "D", false, 22.3),
    ("O", true, 1, 0, "AAS", false, 2.7),
    ("N", true, 1, 0, "AAD", false, 5.9),
];

/// TPSA of a molecule, or why it cannot be stated: hydrogens or bond orders not perceived, or a polar atom whose environment the table does not hold.
pub fn tpsa(mol: &ParsedMol) -> Result<f64, String> {
    if mol.bonds.iter().any(|b| b.order == 0.0 && !b.aromatic) { return Err("bond orders were not perceived".into()); }
    let n = mol.atoms.len();
    let rings = sssr(n, &mol.bonds);
    let mut total = 0.0;
    for (i, a) in mol.atoms.iter().enumerate() {
        if a.element != "N" && a.element != "O" { continue; }
        let Some(implicit) = a.implicit_h else { return Err("hydrogens were not resolved".into()) };
        let (mut hydrogens, mut kinds) = (implicit as u32, Vec::new());
        for b in mol.bonds.iter().filter(|b| b.a == i || b.b == i) {
            let other = if b.a == i { b.b } else { b.a };
            if mol.atoms[other].element == "H" { hydrogens += 1; continue; }
            kinds.push(if b.aromatic { 'A' } else if b.order == 1.0 { 'S' } else if b.order == 2.0 { 'D' } else if b.order == 3.0 { 'T' } else { '?' });
        }
        // the sorted order of RDKit's bond-type names: AROMATIC < DOUBLE < SINGLE < TRIPLE
        let mut by_name: Vec<char> = kinds;
        by_name.sort_by_key(|c| match c { 'A' => 0, 'D' => 1, 'S' => 2, 'T' => 3, _ => 4 });
        let key: String = by_name.into_iter().collect();
        let ring3 = rings.iter().any(|r| r.len() == 3 && r.contains(&i));
        let hit = TPSA_TABLE.iter().find(|r| r.0 == a.element && r.1 == a.aromatic && r.2 == a.charge && r.3 == hydrogens && r.4 == key && r.5 == ring3);
        match hit { Some(r) => total += r.6, None => return Err(format!("{} atom {} (aromatic {}, charge {}, {} H, bonds {}, 3-ring {}) is not an environment of the contribution table", a.element, i + 1, a.aromatic, a.charge, hydrogens, key, ring3)) }
    }
    Ok(total)
}

/// SMALLEST SET OF SMALLEST RINGS (a minimum cycle basis, Horton): candidate cycles = shortest path v→x + edge (x,y) + shortest path y→v for every vertex v and edge;
/// sorted by length, kept when independent over GF(2) (edge-incidence vectors), until the cyclomatic number E − V + C is reached. Returns rings as atom-index lists in ring order.
pub fn sssr(n: usize, bonds: &[PBond]) -> Vec<Vec<usize>> {
    let mut adj: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
    for (bi, b) in bonds.iter().enumerate() { adj[b.a].push((b.b, bi)); adj[b.b].push((b.a, bi)); }
    // components
    let mut comp = vec![usize::MAX; n]; let mut nc = 0;
    for s in 0..n { if comp[s] != usize::MAX { continue; } let mut st = vec![s]; comp[s] = nc; while let Some(v) = st.pop() { for &(u, _) in &adj[v] { if comp[u] == usize::MAX { comp[u] = nc; st.push(u); } } } nc += 1; }
    let target = (bonds.len() + nc).saturating_sub(n);
    if target == 0 { return vec![]; }
    // BFS parents from every vertex
    let bfs = |s: usize| -> (Vec<usize>, Vec<usize>, Vec<usize>) { let (mut d, mut p, mut pe) = (vec![usize::MAX; n], vec![usize::MAX; n], vec![usize::MAX; n]); d[s] = 0; let mut q = std::collections::VecDeque::from([s]); while let Some(v) = q.pop_front() { for &(u, bi) in &adj[v] { if d[u] == usize::MAX { d[u] = d[v] + 1; p[u] = v; pe[u] = bi; q.push_back(u); } } } (d, p, pe) };
    let mut cands: Vec<(usize, Vec<usize>, Vec<usize>)> = Vec::new(); // (len, atoms in order, edge ids)
    for v in 0..n {
        let (d, p, pe) = bfs(v);
        for (bi, b) in bonds.iter().enumerate() {
            let (x, y) = (b.a, b.b);
            if d[x] == usize::MAX || d[y] == usize::MAX || d[x] + d[y] + 1 < 3 { continue; }
            let path = |mut t: usize| { let (mut at, mut es) = (vec![t], vec![]); while t != v { es.push(pe[t]); t = p[t]; at.push(t); } (at, es) };
            let ((px, ex), (py, ey)) = (path(x), path(y));
            let sx: std::collections::HashSet<usize> = px.iter().copied().collect();
            if py.iter().filter(|a| sx.contains(a)).count() != 1 { continue; }   // the two paths must meet only at v
            // ring order: v … x (reverse of px = [x … v]), then y … (py = [y … v] without its final v)
            let mut atoms_full: Vec<usize> = px.into_iter().rev().collect(); atoms_full.extend(py.into_iter().filter(|&a| a != v));
            let mut es = ex; es.extend(ey); es.push(bi);
            let mut key = es.clone(); key.sort(); key.dedup(); if key.len() != es.len() { continue; }
            cands.push((es.len(), atoms_full, key));
        }
    }
    cands.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2))); cands.dedup_by(|a, b| a.2 == b.2);
    // GF(2) independence over edge-incidence bitsets
    let words = (bonds.len() + 63) / 64; let mut basis: Vec<Vec<u64>> = Vec::new(); let mut out = Vec::new();
    for (_, atoms, es) in cands {
        if out.len() == target { break; }
        let mut vct = vec![0u64; words]; for e in &es { vct[e / 64] |= 1 << (e % 64); }
        for bvec in &basis { let lead = bvec.iter().enumerate().find(|(_, w)| **w != 0).map(|(i, w)| i * 64 + w.trailing_zeros() as usize); if let Some(l) = lead { if vct[l / 64] >> (l % 64) & 1 == 1 { for k in 0..words { vct[k] ^= bvec[k]; } } } }
        if vct.iter().any(|w| *w != 0) {
            // keep the reduced basis in echelon form: sort by leading bit
            basis.push(vct); basis.sort_by_key(|b| b.iter().enumerate().find(|(_, w)| **w != 0).map(|(i, w)| i * 64 + w.trailing_zeros() as usize).unwrap_or(usize::MAX));
            out.push(atoms);
        }
    }
    out
}

#[cfg(test)]
mod aromaticity_tests {
    use super::*;
    fn aromatic_atoms(smiles: &str) -> usize { parse_smiles(smiles).unwrap().atoms.iter().filter(|a| a.aromatic).count() }
    #[test]
    fn huckel_on_alternating_bond_input() {
        assert_eq!(aromatic_atoms("C1=CC=CC=C1"), 6);                 // benzene
        assert_eq!(aromatic_atoms("C1=CC=C2C=CC=CC2=C1"), 10);        // naphthalene
        assert_eq!(aromatic_atoms("CN1C=NC2=C1C(=O)N(C)C(=O)N2C"), 9); // caffeine
        assert_eq!(aromatic_atoms("C1=CC=CN1"), 5);                   // pyrrole
        assert_eq!(aromatic_atoms("O=C1C=CC(=O)C=C1"), 0);            // quinone
        assert_eq!(aromatic_atoms("C1=CC=CC1"), 0);                   // cyclopentadiene
        assert_eq!(aromatic_atoms("C1=CC=CC=CC=C1"), 0);              // cyclooctatetraene
        assert_eq!(aromatic_atoms("C1CCCCC1"), 0);
    }
}
