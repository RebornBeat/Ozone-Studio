//! STRUCTURE THE FILE STATES OR THE DEFINITIONS IMPLY, as nodes the graph can hold (2026-12-16; EDITED, not compiled). Call sites 181-185 of CALL_SITE_EXPANSION_REVIEW.
//! Every function here is a DEFINITION on the parsed molecular graph (a rule that NOMINATES); nothing is a model or a guess, and anything the input does not determine
//! stays ABSENT and named:
//!   * stereocentre (181): a tetrahedral atom (C, Si, N+, P+) whose four substituents (hydrogen counts as one) are pairwise CONSTITUTIONALLY different, decided by the
//!     Weisfeiler-Lehman colour classes of molparse (different colours prove different constitution). The configuration is the PARITY THE FILE STATES ('@' / '@@'),
//!     never computed CIP R/S; a stated mark on an atom that is not a centre by the definition is listed, not dropped. A centre whose substituents are equal by
//!     constitution only (cis / trans ring pseudo-asymmetry, meso partners) is not found by this definition: stated, not hidden.
//!   * double-bond stereo (181): a non-ring, non-aromatic double bond whose two ends each carry two constitutionally different substituents; cis / trans as the file states.
//!   * tautomer sites (182): the 1,3-prototropic pattern H-D-M=A (D = C, N, O, S with a hydrogen; M = carbon; A = N, O, S, or O / N when D is carbon), non-aromatic
//!     bonds only. A site is a CANDIDATE: moving the hydrogen is checked on a copy, and when the result has the same constitution (the carboxylic acid's two oxygens)
//!     the site is marked `degenerate`. Whether two RECORDS are the same compound is the identity_equivalence judge's, not decided here. Aromatic tautomers
//!     (pyridone / hydroxypyridine) are not enumerated: stated.
//!   * fragments (184): the connected components of the bond graph, each with its atoms, net charge and Hill formula (absent when a hydrogen count is unresolved).
//!     Which fragment is the parent is NOT decided here (the rule 'largest heavy-atom fragment' nominates it, flagged). No pH is stated by any supported format, so the
//!     protonation state is the one written; none is assumed.
//!   * H-bond sites and pharmacophore features (183): donors (N / O with a hydrogen) and acceptors (N / O), the same Lipinski definitions the property counts use, aromatic
//!     rings, formal charges as written; with coordinates, the centre of each feature and the distance between every pair. RELEVANCE of a feature set to a target is a
//!     judgement that needs the target; none is made here.
//!   * reaction centres (185): from the atom-map numbers a reaction SMILES STATES ([CH3:1]); an atom whose set of bonds (neighbour map and order) differs between the
//!     reactant and the product side. Without stated maps a mapping is NOMINATED by `mcs_mapping` below and, when the caller is asked to judge, judged there
//!     (`chemistry:mapping_review` on the whole mapping, `chemistry:mapping_pair` on each pair); it is never assumed.
use crate::molparse::{self, PBond, ParsedMol};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct StructureFeatures {
    pub stereocentres: Vec<StereoCentre>,
    /// chirality marks the file states on atoms that are NOT stereocentres by the definition (kept, listed)
    pub stated_marks_off_definition: Vec<usize>,
    pub double_bond_stereo: Vec<StereoBond>,
    pub tautomer_sites: Vec<TautomerSite>,
    pub fragments: Vec<Fragment>,
    pub features: Vec<PharmFeature>,
    pub resonance_sites: Vec<ResonanceSite>,
    /// 2026-12-16: the forms those sites imply under resonance.rs's stated convention; absent when only the drawn form exists
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resonance_forms: Option<serde_json::Value>,
    pub smarts_groups: Vec<GroupHit>,
    /// the 166 public MACCS keys: computed ones and a named gap for every key the native engine cannot evaluate (maccs.rs)
    pub maccs: Option<crate::maccs::Maccs>,
    /// SMARTS patterns the native subset could not parse or that matched nowhere are not hidden: parse failures are listed here
    pub group_gaps: Vec<String>,
    /// (feature index a, feature index b, distance in angstrom): only when coordinates are present
    pub feature_distances: Vec<(usize, usize, f64)>,
    pub notes: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StereoCentre {
    pub atom: usize,
    pub element: String,
    /// heavy-atom substituents (indices); a hydrogen is a substituent without an index
    pub substituents: Vec<usize>,
    pub has_hydrogen: bool,
    /// "@" or "@@" exactly as the file states; absent when it states none
    pub stated_parity: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StereoBond {
    pub a: usize,
    pub b: usize,
    /// "cis" / "trans" as the file states (the two marked neighbours on the same / opposite side); absent when none is stated
    pub stated: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TautomerSite {
    pub donor: usize,
    pub middle: usize,
    pub acceptor: usize,
    pub kind: String,
    /// the hydrogen move gives the same constitution (the two forms are one compound); absent when it could not be checked
    pub degenerate: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Fragment {
    pub atoms: Vec<usize>,
    pub net_charge: i32,
    pub heavy_atoms: usize,
    pub formula: Option<String>,
    /// nominated by the rule 'most heavy atoms' (ties: the first); a nomination, not a verdict
    pub nominated_parent: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ResonanceSite { pub donor: usize, pub middle: usize, pub acceptor: usize, pub kind: String }
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GroupHit { pub name: String, pub smarts: String, /// atoms the pattern's FIRST atom matched (the engine reports where a match starts, not the whole mapping)
    pub anchors: Vec<usize> }

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PharmFeature {
    /// "donor" | "acceptor" | "aromatic_ring" | "positive_charge" | "negative_charge"
    pub kind: String,
    pub atoms: Vec<usize>,
    pub centre: Option<[f64; 3]>,
}

fn nbrs(m: &ParsedMol, i: usize) -> Vec<(usize, &PBond)> {
    m.bonds.iter().filter_map(|b| if b.a == i { Some((b.b, b)) } else if b.b == i { Some((b.a, b)) } else { None }).collect()
}
fn h_total(m: &ParsedMol, i: usize) -> Option<u32> {
    let a = &m.atoms[i];
    let imp = a.implicit_h? as u32;
    Some(imp + nbrs(m, i).iter().filter(|(j, _)| m.atoms[*j].element == "H").count() as u32)
}
fn single(b: &PBond) -> bool { !b.aromatic && (b.order - 1.0).abs() < 1e-6 }
fn double(b: &PBond) -> bool { !b.aromatic && (b.order - 2.0).abs() < 1e-6 }

pub fn stereocentres(m: &ParsedMol) -> (Vec<StereoCentre>, Vec<usize>) {
    let cls = molparse::atom_classes(m);
    let (mut out, mut found) = (Vec::new(), BTreeSet::new());
    for i in 0..m.atoms.len() {
        let a = &m.atoms[i];
        let tetra = match a.element.as_str() { "C" | "Si" => a.charge == 0, "N" | "P" => a.charge == 1, _ => false };
        if !tetra || a.aromatic { continue; }
        let nb = nbrs(m, i);
        if nb.iter().any(|(_, b)| !single(b)) { continue; }
        let Some(h) = h_total(m, i) else { continue };
        let heavy: Vec<usize> = nb.iter().map(|(j, _)| *j).filter(|j| m.atoms[*j].element != "H").collect();
        if heavy.len() as u32 + h != 4 || h > 1 { continue; }
        let mut keys: Vec<u64> = heavy.iter().map(|j| cls[*j].unwrap_or(u64::MAX - 1)).collect();
        if h == 1 { keys.push(u64::MAX); }
        let mut sorted = keys.clone(); sorted.sort(); sorted.dedup();
        if sorted.len() != 4 { continue; }
        found.insert(i);
        let stated_parity = m.chirality.get(i).copied().flatten().map(|p| if p { "@@".to_string() } else { "@".to_string() });
        out.push(StereoCentre { atom: i, element: a.element.clone(), substituents: heavy, has_hydrogen: h == 1, stated_parity });
    }
    let off: Vec<usize> = m.chirality.iter().enumerate().filter(|(i, c)| c.is_some() && !found.contains(i)).map(|(i, _)| i).collect();
    (out, off)
}

pub fn double_bond_stereo(m: &ParsedMol) -> Vec<StereoBond> {
    let cls = molparse::atom_classes(m);
    let ring = molparse::ring_bonds(m.atoms.len(), &m.bonds);
    let stated = molparse::double_bond_configs(m);
    let mut out = Vec::new();
    for (k, b) in m.bonds.iter().enumerate() {
        if !double(b) || ring.get(k).copied().unwrap_or(false) { continue; }
        let end_ok = |end: usize, other: usize| -> bool {
            let el = &m.atoms[end].element;
            if !(el == "C" || el == "N") { return false; }
            let subs: Vec<u64> = nbrs(m, end).iter().filter(|(j, _)| *j != other).map(|(j, _)| if m.atoms[*j].element == "H" { u64::MAX } else { cls[*j].unwrap_or(u64::MAX - 1) }).collect();
            let h = m.atoms[end].implicit_h.unwrap_or(0) as usize;
            let mut keys = subs; for _ in 0..h { keys.push(u64::MAX); }
            if el == "N" { return keys.len() == 1 && m.atoms[end].charge == 0; }   // one substituent and the lone pair
            let mut s = keys.clone(); s.sort(); s.dedup(); keys.len() == 2 && s.len() == 2
        };
        if !(end_ok(b.a, b.b) && end_ok(b.b, b.a)) { continue; }
        let st = stated.iter().find(|c| (c.0 == b.a && c.2 == b.b) || (c.0 == b.b && c.2 == b.a)).map(|c| if c.4 { "cis".to_string() } else { "trans".to_string() });
        out.push(StereoBond { a: b.a, b: b.b, stated: st });
    }
    out
}

pub fn tautomer_sites(m: &ParsedMol) -> Vec<TautomerSite> {
    let mut out = Vec::new();
    for d in 0..m.atoms.len() {
        let da = &m.atoms[d];
        if da.aromatic || !matches!(da.element.as_str(), "C" | "N" | "O" | "S") { continue; }
        let Some(h) = h_total(m, d) else { continue };
        if h == 0 { continue; }
        if da.element == "C" && molparse::hybridization(m, d) != Some("SP3") { continue; }
        for (mid, bdm) in nbrs(m, d) {
            if !single(bdm) || m.atoms[mid].element != "C" || m.atoms[mid].aromatic { continue; }
            for (acc, bma) in nbrs(m, mid) {
                if acc == d || !double(bma) || m.atoms[acc].aromatic { continue; }
                let ae = m.atoms[acc].element.as_str();
                let ok = if da.element == "C" { matches!(ae, "O" | "N") } else { matches!(ae, "N" | "O" | "S") };
                if !ok { continue; }
                let kind = match (da.element.as_str(), ae) {
                    ("C", "O") => "keto-enol", ("C", "N") => "imine-enamine",
                    ("N", "O") => "amide-imidic acid", ("N", "N") => "amidine", ("N", "S") => "thioamide",
                    ("O", "O") => "carboxylic acid-like", ("O", "N") => "enol-imine", ("S", "O") => "thio-enol",
                    (x, y) => return_kind(x, y),
                }.to_string();
                out.push(TautomerSite { donor: d, middle: mid, acceptor: acc, kind, degenerate: degenerate(m, d, mid, acc) });
            }
        }
    }
    out
}
fn return_kind(x: &str, y: &str) -> &'static str { let _ = (x, y); "1,3 proton shift" }

/// move the hydrogen D -> A on a copy (D-M becomes double, M=A single) and compare constitution; absent when D's or A's hydrogens are explicit atoms
fn degenerate(m: &ParsedMol, d: usize, mid: usize, acc: usize) -> Option<bool> {
    let (hd, ha) = (m.atoms[d].implicit_h?, m.atoms[acc].implicit_h?);
    if hd == 0 { return None; }
    let mut c = m.clone();
    c.atoms[d].implicit_h = Some(hd - 1);
    c.atoms[acc].implicit_h = Some(ha + 1);
    for b in c.bonds.iter_mut() {
        if (b.a == d && b.b == mid) || (b.a == mid && b.b == d) { b.order = 2.0; }
        if (b.a == acc && b.b == mid) || (b.a == mid && b.b == acc) { b.order = 1.0; }
    }
    Some(molparse::identity_key(m) == molparse::identity_key(&c))
}

pub fn fragments(m: &ParsedMol) -> Vec<Fragment> {
    let n = m.atoms.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut Vec<usize>, x: usize) -> usize { let mut r = x; while p[r] != r { r = p[r]; } let mut c = x; while p[c] != r { let nx = p[c]; p[c] = r; c = nx; } r }
    for b in &m.bonds { let (x, y) = (find(&mut parent, b.a), find(&mut parent, b.b)); if x != y { parent[x] = y; } }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..n { let r = find(&mut parent, i); groups.entry(r).or_default().push(i); }
    let mut out: Vec<Fragment> = groups.into_values().map(|atoms| {
        let net_charge = atoms.iter().map(|&i| m.atoms[i].charge).sum();
        let heavy_atoms = atoms.iter().filter(|&&i| m.atoms[i].element != "H").count();
        let mut counts: BTreeMap<String, u32> = BTreeMap::new();
        let mut resolved = true;
        for &i in &atoms { let a = &m.atoms[i]; *counts.entry(a.element.clone()).or_insert(0) += 1; match a.implicit_h { Some(h) if h > 0 => *counts.entry("H".into()).or_insert(0) += h as u32, Some(_) => {}, None => if a.element != "H" { resolved = false; } } }
        Fragment { atoms, net_charge, heavy_atoms, formula: if resolved { Some(molparse::hill(&counts)) } else { None }, nominated_parent: false }
    }).collect();
    if out.len() > 1 {
        let best = out.iter().enumerate().max_by_key(|(k, f)| (f.heavy_atoms, std::cmp::Reverse(*k))).map(|(k, _)| k);
        if let Some(k) = best { out[k].nominated_parent = true; }
    }
    out
}

fn centroid(m: &ParsedMol, atoms: &[usize]) -> Option<[f64; 3]> {
    let mut s = [0.0; 3];
    for &i in atoms { let p = m.atoms[i].pos?; for k in 0..3 { s[k] += p[k]; } }
    let n = atoms.len() as f64;
    if n == 0.0 { None } else { Some([s[0] / n, s[1] / n, s[2] / n]) }
}

pub fn pharmacophore(m: &ParsedMol) -> (Vec<PharmFeature>, Vec<(usize, usize, f64)>, Vec<String>) {
    let mut f: Vec<PharmFeature> = Vec::new();
    let mut notes = Vec::new();
    for i in 0..m.atoms.len() {
        let a = &m.atoms[i];
        if a.element == "N" || a.element == "O" {
            f.push(PharmFeature { kind: "acceptor".into(), atoms: vec![i], centre: a.pos });
            match h_total(m, i) { Some(h) if h > 0 => f.push(PharmFeature { kind: "donor".into(), atoms: vec![i], centre: a.pos }), Some(_) => {}, None => notes.push(format!("atom {i} ({}): hydrogens unresolved, donor status unknown", a.element)) }
        }
        if a.charge > 0 { f.push(PharmFeature { kind: "positive_charge".into(), atoms: vec![i], centre: a.pos }); }
        if a.charge < 0 { f.push(PharmFeature { kind: "negative_charge".into(), atoms: vec![i], centre: a.pos }); }
    }
    for ring in molparse::sssr(m.atoms.len(), &m.bonds) {
        if !ring.is_empty() && ring.iter().all(|&i| m.atoms[i].aromatic) { let c = centroid(m, &ring); f.push(PharmFeature { kind: "aromatic_ring".into(), atoms: ring, centre: c }); }
    }
    let mut d = Vec::new();
    for x in 0..f.len() { for y in (x + 1)..f.len() { if let (Some(p), Some(q)) = (f[x].centre, f[y].centre) { d.push((x, y, molparse::dist(&p, &q))); } } }
    notes.push("features are the definition-based nominations; whether a set is relevant to a target is a judgement that needs the target, none is made".to_string());
    notes.push("hydrophobic regions are not listed: no definition of 'hydrophobic atom' is fixed by the file (the Crippen logP contributions are the measured quantity)".to_string());
    (f, d, notes)
}

pub fn features(m: &ParsedMol) -> StructureFeatures {
    let (stereocentres, off) = stereocentres(m);
    let (features, feature_distances, mut notes) = pharmacophore(m);
    notes.push("protonation state is as written: no pH is stated by the input and none is assumed".to_string());
    notes.push("R / S (CIP) is not computed: the parity is the one the file states".to_string());
    let mut features = features; features.extend(hydrophobic_regions(m));
    let mut tautomer_sites = tautomer_sites(m); tautomer_sites.extend(aromatic_tautomer_sites(m));
    let (smarts_groups, group_gaps) = smarts_groups(m);
    notes.push("hydrophobic regions follow a stated CONVENTION (carbon atoms bonded only to carbon and hydrogen, connected, at least HYDROPHOBIC_MIN atoms), not a measurement".to_string());
    notes.push("resonance sites are the X-M=Y delocalisation pattern; the number of contributing forms is not enumerated".to_string());
    StructureFeatures { stereocentres, stated_marks_off_definition: off, double_bond_stereo: double_bond_stereo(m), tautomer_sites, fragments: fragments(m), features, resonance_sites: resonance_sites(m), resonance_forms: crate::resonance::forms(m, 256), smarts_groups, group_gaps, maccs: Some(crate::maccs::compute(m)), feature_distances, notes }
}

/// Reaction centres and atom mapping from STATED atom-map numbers. Each species is a parsed SMILES; an atom's map number is its label `map:N`.
/// Returns None when no atom on either side carries a map (nothing is computed). Centres are map numbers.
pub fn reaction_centres(reactants: &[ParsedMol], products: &[ParsedMol]) -> Option<(Vec<u32>, Vec<(usize, usize, usize, usize)>)> {
    fn map_of(a: &molparse::PAtom) -> Option<u32> { a.label.as_ref()?.strip_prefix("map:")?.parse().ok() }
    type Key = (i64, String, u8);
    let bondset = |species: &[ParsedMol]| -> (BTreeMap<u32, BTreeSet<Key>>, BTreeMap<u32, (usize, usize)>) {
        let (mut sets, mut at) = (BTreeMap::new(), BTreeMap::new());
        for (si, m) in species.iter().enumerate() {
            for (i, a) in m.atoms.iter().enumerate() {
                let Some(n) = map_of(a) else { continue };
                at.insert(n, (si, i));
                let set: &mut BTreeSet<Key> = sets.entry(n).or_default();
                for (j, b) in nbrs(m, i) {
                    let bt = if b.aromatic { 9 } else { (b.order * 2.0).round().clamp(0.0, 8.0) as u8 };
                    match map_of(&m.atoms[j]) { Some(k) => { set.insert((k as i64, String::new(), bt)); } None => { set.insert((-1, m.atoms[j].element.clone(), bt)); } }
                }
            }
        }
        (sets, at)
    };
    let (rs, ra) = bondset(reactants);
    let (ps, pa) = bondset(products);
    if rs.is_empty() && ps.is_empty() { return None; }
    let mut centres = Vec::new();
    for (n, set) in &rs { if let Some(p) = ps.get(n) { if p != set { centres.push(*n); } } }
    // an atom mapped on one side only is also a change (it appears or disappears)
    for n in rs.keys().chain(ps.keys()) { if (rs.contains_key(n) != ps.contains_key(n)) && !centres.contains(n) { centres.push(*n); } }
    centres.sort();
    let mut mapping: Vec<(usize, usize, usize, usize)> = ra.iter().filter_map(|(n, (rm, rat))| pa.get(n).map(|(pm, pat)| (*rm, *rat, *pm, *pat))).collect();
    mapping.sort();
    Some((centres, mapping))
}


// ---------------------------------------------------------------------------------------------------------------------------------------------------------------------
// 2026-12-16 (second batch; EDITED, not compiled): resonance, aromatic tautomers, hydrophobic regions, SMARTS group library, nominated atom mapping
// ---------------------------------------------------------------------------------------------------------------------------------------------------------------------

/// RESONANCE site X-M=Y: X carries a lone pair (neutral N, O, S) or a negative charge, is joined by a SINGLE non-aromatic bond to M, and M is joined by a DOUBLE non-aromatic bond to a different atom Y.
/// X's pair delocalises over M=Y (the amide, carboxylate, enol ether, enamine and vinylogous patterns). Aromatic rings are not listed here (their delocalisation is the ring's aromatic flag and the
/// ConjugatedSystem nodes). The count of contributing forms is NOT enumerated (that is a larger search and a convention about which forms count).
pub fn resonance_sites(m: &ParsedMol) -> Vec<ResonanceSite> {
    let mut out = Vec::new();
    for x in 0..m.atoms.len() {
        let a = &m.atoms[x];
        if a.aromatic || a.charge > 0 { continue; }
        let lone = a.charge < 0 || (a.charge == 0 && matches!(a.element.as_str(), "N" | "O" | "S"));
        if !lone { continue; }
        for (mid, bxm) in nbrs(m, x) {
            if !single(bxm) || m.atoms[mid].aromatic || m.atoms[mid].element == "H" { continue; }
            for (y, bmy) in nbrs(m, mid) {
                if y == x || !double(bmy) || m.atoms[y].aromatic { continue; }
                // the pair of a neutral N / O / S that is itself double-bonded elsewhere is not a lone-pair donor of this pattern
                if a.charge == 0 && nbrs(m, x).iter().any(|(_, b)| double(b)) { continue; }
                out.push(ResonanceSite { donor: x, middle: mid, acceptor: y, kind: format!("{}-{}={}", a.element, m.atoms[mid].element, m.atoms[y].element) });
            }
        }
    }
    out
}

/// AROMATIC TAUTOMER (lactam-lactim, 2-pyridone / 2-hydroxypyridine): a ring atom M (aromatic) next to a ring nitrogen N (aromatic) and carrying an exocyclic O / N / S E. Oxo form: N has a hydrogen and E is
/// double-bonded to M (donor N). Hydroxy form: N has none (two ring connections) and E is single-bonded with a hydrogen (donor E). The site is a candidate; whether the other form is the same COMPOUND is
/// the identity judge's, and the aromaticity of the moved form is NOT recomputed here (`degenerate` stays absent).
pub fn aromatic_tautomer_sites(m: &ParsedMol) -> Vec<TautomerSite> {
    let mut out = Vec::new();
    for mid in 0..m.atoms.len() {
        if !m.atoms[mid].aromatic || m.atoms[mid].element != "C" { continue; }
        for (e, be) in nbrs(m, mid) {
            if m.atoms[e].aromatic || !matches!(m.atoms[e].element.as_str(), "O" | "N" | "S") { continue; }
            for (n, bn) in nbrs(m, mid) {
                if n == e || !m.atoms[n].aromatic || m.atoms[n].element != "N" || !(bn.aromatic) { continue; }
                let (hn, he) = (h_total(m, n).unwrap_or(0), h_total(m, e).unwrap_or(0));
                if double(be) && hn >= 1 { out.push(TautomerSite { donor: n, middle: mid, acceptor: e, kind: "aromatic lactam-lactim (oxo form)".into(), degenerate: None }); }
                else if single(be) && he >= 1 && hn == 0 { out.push(TautomerSite { donor: e, middle: mid, acceptor: n, kind: "aromatic lactam-lactim (hydroxy form)".into(), degenerate: None }); }
            }
        }
    }
    out
}

/// minimum atoms in a hydrophobic region: a SETTING of the convention, stated (three carbons is the smallest region that is more than a bonded pair plus a neighbour)
pub const HYDROPHOBIC_MIN: usize = 3;
/// HYDROPHOBIC regions by a stated convention: a hydrophobic atom is a carbon whose heavy neighbours are all carbon; a region is a connected set of them (at least HYDROPHOBIC_MIN atoms). Not a measured
/// logP; the Crippen contributions are the measured quantity and are carried separately.
pub fn hydrophobic_regions(m: &ParsedMol) -> Vec<PharmFeature> {
    let n = m.atoms.len();
    let hydro: Vec<bool> = (0..n).map(|i| m.atoms[i].element == "C" && nbrs(m, i).iter().all(|(j, _)| matches!(m.atoms[*j].element.as_str(), "C" | "H"))).collect();
    let mut seen = vec![false; n]; let mut out = Vec::new();
    for s in 0..n {
        if !hydro[s] || seen[s] { continue; }
        let (mut comp, mut stack) = (Vec::new(), vec![s]); seen[s] = true;
        while let Some(u) = stack.pop() { comp.push(u); for (v, _) in nbrs(m, u) { if hydro[v] && !seen[v] { seen[v] = true; stack.push(v); } } }
        if comp.len() >= HYDROPHOBIC_MIN { comp.sort(); let c = centroid(m, &comp); out.push(PharmFeature { kind: "hydrophobic".into(), atoms: comp, centre: c }); }
    }
    out
}

/// A functional-group LIBRARY written as SMARTS (native subset: no ring closures, no recursion). The engine reports where a match STARTS (the pattern's first atom), so a hit carries the anchor atoms, not the
/// whole atom set; the hand-written `molparse::functional_groups` keeps the full atom sets. A pattern the subset cannot parse is listed in the gaps, never skipped silently. MACCS keys
/// (166 published patterns) are in maccs.rs, computed from the published file (2026-12-25: this line still said they were held out).
pub const GROUP_LIBRARY: &[(&str, &str)] = &[
    ("carboxylic acid", "[CX3](=O)[OH]"), ("carboxylate", "[CX3](=O)[O-]"), ("aldehyde", "[CX3H1](=O)[#6]"), ("ketone", "[#6][CX3](=O)[#6]"),
    ("ester", "[#6][CX3](=O)[OX2][#6]"), ("amide", "[CX3](=O)[NX3]"), ("primary amine", "[CX4][NX3;H2]"), ("nitrile", "[CX2]#[NX1]"),
    ("nitro", "[N+](=O)[O-]"), ("alcohol", "[CX4][OH]"), ("phenol", "c[OH]"), ("thiol", "[CX4][SH]"), ("ether", "[#6][OX2][#6]"),
    ("alkene", "[CX3]=[CX3]"), ("alkyne", "[CX2]#[CX2]"), ("alkyl halide", "[CX4][F,Cl,Br,I]"), ("sulfonamide", "[SX4](=O)(=O)[NX3]"),
    ("imine", "[CX3]=[NX2]"), ("azo", "[#6][NX2]=[NX2][#6]"), ("acyl halide", "[CX3](=O)[Cl,Br,F,I]"),
];
pub fn smarts_groups(m: &ParsedMol) -> (Vec<GroupHit>, Vec<String>) {
    use crate::smarts;
    let (mut hits, mut gaps) = (Vec::new(), Vec::new());
    let target = match smarts::Target::from_mol(m) { Ok(t) => t, Err(e) => { gaps.push(format!("SMARTS group library not run: {e}")); return (hits, gaps); } };
    for (name, pat) in GROUP_LIBRARY {
        match smarts::parse(pat) {
            Ok(q) => { let anchors: Vec<usize> = (0..m.atoms.len().min(target.z.len())).filter(|&i| smarts::matches_at(&q, &target, i)).collect(); if !anchors.is_empty() { hits.push(GroupHit { name: (*name).into(), smarts: (*pat).into(), anchors }); } }
            Err(e) => gaps.push(format!("{name} `{pat}`: the SMARTS subset cannot parse it ({e}); kept as a gap")),
        }
    }
    (hits, gaps)
}

/// ATOM MAPPING by greedy common-substructure extension (call site 185, second half). NOMINATES a mapping when the reaction states none: heavy atoms are paired by element and aromaticity, seeds are
/// tried in turn (up to `budget`), each extended along bonds of equal order to an unmapped neighbour of the same element; the best-extended seed wins and the remaining heavy atoms are paired by element
/// in index order. NOT proven maximal. Not judged here: `analyze_reaction` puts the nomination to its judges when the call asks for the judge
/// (`chemistry:mapping_review` on the whole mapping, `chemistry:mapping_pair` on each pair). None when a side has no heavy atom or the budget is 0.
pub fn mcs_mapping(reactants: &[ParsedMol], products: &[ParsedMol], budget: u64) -> Option<Vec<(usize, usize, usize, usize)>> {
    type At = (usize, usize);
    let heavy = |ms: &[ParsedMol]| -> Vec<At> { ms.iter().enumerate().flat_map(|(s, mm)| (0..mm.atoms.len()).filter(move |&i| mm.atoms[i].element != "H").map(move |i| (s, i))).collect() };
    let (ra, pa) = (heavy(reactants), heavy(products));
    if ra.is_empty() || pa.is_empty() || budget == 0 { return None; }
    let key = |ms: &[ParsedMol], a: At| (ms[a.0].atoms[a.1].element.clone(), ms[a.0].atoms[a.1].aromatic);
    let hn = |ms: &[ParsedMol], a: At| -> Vec<(At, u8)> { nbrs(&ms[a.0], a.1).into_iter().filter(|(j, _)| ms[a.0].atoms[*j].element != "H").map(|(j, b)| ((a.0, j), if b.aromatic { 9 } else { (b.order * 2.0).round() as u8 })).collect() };
    let mut best: std::collections::BTreeMap<At, At> = std::collections::BTreeMap::new();
    let mut tries = 0u64;
    'seeds: for &r in &ra { for &p in &pa {
        if key(reactants, r) != key(products, p) || hn(reactants, r).len() != hn(products, p).len() { continue; }
        tries += 1; if tries > budget { break 'seeds; }
        let (mut map, mut used): (std::collections::BTreeMap<At, At>, std::collections::BTreeSet<At>) = (std::collections::BTreeMap::new(), std::collections::BTreeSet::new());
        map.insert(r, p); used.insert(p);
        let mut queue = vec![(r, p)];
        while let Some((x, y)) = queue.pop() {
            for (nx, bx) in hn(reactants, x) {
                if map.contains_key(&nx) { continue; }
                let cand = hn(products, y).into_iter().find(|(ny, by)| !used.contains(ny) && *by == bx && key(products, *ny) == key(reactants, nx) && hn(products, *ny).len() == hn(reactants, nx).len())
                    .or_else(|| hn(products, y).into_iter().find(|(ny, by)| !used.contains(ny) && *by == bx && key(products, *ny) == key(reactants, nx)));
                if let Some((ny, _)) = cand { map.insert(nx, ny); used.insert(ny); queue.push((nx, ny)); }
            }
        }
        if map.len() > best.len() { best = map; }
    } }
    let mut used: std::collections::BTreeSet<At> = best.values().copied().collect();
    for &r in &ra { if best.contains_key(&r) { continue; } if let Some(&p) = pa.iter().find(|p| !used.contains(*p) && key(products, **p) == key(reactants, r)) { best.insert(r, p); used.insert(p); } }
    if best.is_empty() { return None; }
    Some(best.into_iter().map(|((rm, ra_), (pm, pa_))| (rm, ra_, pm, pa_)).collect())
}

/// Reaction centres under a (stated or nominated) mapping: ids (1-based positions in `mapping`) of mapped atoms whose set of bonds, expressed in the product's atoms, differs between the sides. A reactant
/// neighbour with no partner counts as a bond that is gone; a product neighbour with no partner as a bond that is new.
pub fn centres_from_mapping(reactants: &[ParsedMol], products: &[ParsedMol], mapping: &[(usize, usize, usize, usize)]) -> Vec<usize> {
    use std::collections::{BTreeMap, BTreeSet};
    let to_p: BTreeMap<(usize, usize), (usize, usize)> = mapping.iter().map(|&(rm, ra, pm, pa)| ((rm, ra), (pm, pa))).collect();
    let bt = |b: &PBond| if b.aromatic { 9u8 } else { (b.order * 2.0).round() as u8 };
    let mut out = Vec::new();
    for (k, &(rm, ra, pm, pa)) in mapping.iter().enumerate() {
        let before: BTreeSet<(Option<(usize, usize)>, u8)> = nbrs(&reactants[rm], ra).into_iter().filter(|(j, _)| reactants[rm].atoms[*j].element != "H").map(|(j, b)| (to_p.get(&(rm, j)).copied(), bt(b))).collect();
        let after: BTreeSet<(Option<(usize, usize)>, u8)> = nbrs(&products[pm], pa).into_iter().filter(|(j, _)| products[pm].atoms[*j].element != "H").map(|(j, b)| (Some((pm, j)), bt(b))).collect();
        let before_known: BTreeSet<_> = before.iter().filter(|(p, _)| p.is_some()).cloned().collect();
        let unmatched_before = before.iter().any(|(p, _)| p.is_none());
        let all_after_mapped = after.iter().all(|(p, _)| to_p.values().any(|v| Some(*v) == *p));
        if before_known != after || unmatched_before || !all_after_mapped { out.push(k + 1); }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(s: &str) -> ParsedMol { molparse::parse_smiles(s).unwrap() }

    // DEFINITION: a stereocentre has four pairwise constitutionally different substituents (hydrogen counts as one).
    #[test] fn alanine_has_exactly_one_stereocentre_and_states_its_parity() { let (c, off) = stereocentres(&p("C[C@H](N)C(=O)O")); assert_eq!(c.len(), 1); assert_eq!(c[0].atom, 1); assert_eq!(c[0].stated_parity.as_deref(), Some("@")); assert!(off.is_empty()); }
    #[test] fn glycine_and_isopropanol_have_no_stereocentre() { assert!(stereocentres(&p("NCC(=O)O")).0.is_empty()); assert!(stereocentres(&p("CC(O)C")).0.is_empty()); }
    #[test] fn tartaric_acid_has_two_stereocentres_by_the_definition() { assert_eq!(stereocentres(&p("OC(C(O)C(=O)O)C(=O)O")).0.len(), 2); }
    #[test] fn a_stated_mark_on_a_symmetric_carbon_is_listed_not_dropped() { let (c, off) = stereocentres(&p("C[C@H](C)O")); assert!(c.is_empty()); assert_eq!(off, vec![1]); }
    #[test] fn a_quaternary_carbon_with_four_different_groups_is_a_centre() { assert_eq!(stereocentres(&p("C(F)(Cl)(Br)I")).0.len(), 1); }
    // DEFINITION: double-bond stereo needs two different substituents on each end; 2-butene has it, isobutene does not.
    #[test] fn butene_has_a_stereo_double_bond_and_states_trans() { let s = double_bond_stereo(&p("C/C=C/C")); assert_eq!(s.len(), 1); assert_eq!(s[0].stated.as_deref(), Some("trans")); }
    #[test] fn butene_without_marks_is_a_site_with_no_stated_configuration() { let s = double_bond_stereo(&p("CC=CC")); assert_eq!(s.len(), 1); assert!(s[0].stated.is_none()); }
    #[test] fn isobutene_and_a_ring_double_bond_are_not_stereo() { assert!(double_bond_stereo(&p("CC(C)=C")).is_empty()); assert!(double_bond_stereo(&p("C1=CCCCC1")).is_empty()); }
    // DEFINITION: H-D-M=A with non-aromatic bonds.
    #[test] fn acetone_has_keto_enol_sites_and_none_is_degenerate() { let t = tautomer_sites(&p("CC(C)=O")); assert!(!t.is_empty()); assert!(t.iter().all(|s| s.kind == "keto-enol" && s.degenerate == Some(false))); }
    #[test] fn acetamide_has_an_amide_imidic_acid_site() { assert!(tautomer_sites(&p("CC(N)=O")).iter().any(|s| s.kind == "amide-imidic acid")); }
    #[test] fn acetic_acid_proton_move_gives_the_same_compound() { let t = tautomer_sites(&p("CC(=O)O")); assert!(t.iter().any(|s| s.kind == "carboxylic acid-like" && s.degenerate == Some(true))); }
    #[test] fn benzene_and_ethane_have_no_tautomer_site() { assert!(tautomer_sites(&p("c1ccccc1")).is_empty()); assert!(tautomer_sites(&p("CC")).is_empty()); }
    // DEFINITION: a fragment is a connected component; a salt has two with opposite net charge.
    #[test] fn sodium_chloride_is_two_fragments_with_opposite_charge() { let f = fragments(&p("[Na+].[Cl-]")); assert_eq!(f.len(), 2); let mut q: Vec<i32> = f.iter().map(|x| x.net_charge).collect(); q.sort(); assert_eq!(q, vec![-1, 1]); }
    #[test] fn one_molecule_is_one_fragment_and_no_parent_is_nominated() { let f = fragments(&p("CCO")); assert_eq!(f.len(), 1); assert!(!f[0].nominated_parent); }
    #[test] fn the_largest_fragment_is_nominated_parent_and_formula_is_hill() { let f = fragments(&p("CCO.[Cl-]")); assert_eq!(f.iter().filter(|x| x.nominated_parent).count(), 1); assert_eq!(f.iter().find(|x| x.nominated_parent).unwrap().formula.as_deref(), Some("C2H6O")); }
    // DEFINITION: Lipinski donors (N / O with H) and acceptors (N / O).
    #[test] fn ethanol_has_one_donor_and_one_acceptor_and_ether_no_donor() { let (f, _, _) = pharmacophore(&p("CCO")); assert_eq!(f.iter().filter(|x| x.kind == "donor").count(), 1); assert_eq!(f.iter().filter(|x| x.kind == "acceptor").count(), 1); let (g, _, _) = pharmacophore(&p("COC")); assert_eq!(g.iter().filter(|x| x.kind == "donor").count(), 0); }
    #[test] fn benzene_is_one_aromatic_ring_feature_and_there_are_no_distances_without_coordinates() { let (f, d, _) = pharmacophore(&p("c1ccccc1")); assert_eq!(f.iter().filter(|x| x.kind == "aromatic_ring").count(), 1); assert!(d.is_empty()); }
    // DEFINITION: a reaction centre is a mapped atom whose set of bonds differs between sides.
    #[test] fn substitution_centres_are_the_three_atoms_whose_bonds_change_and_not_the_spectator() {
        let (rs, ps) = (vec![p("[CH3:4][CH2:1][Cl:2]"), p("[OH-:3]")], vec![p("[CH3:4][CH2:1][OH:3]"), p("[Cl-:2]")]);
        let (c, map) = reaction_centres(&rs, &ps).unwrap();
        assert_eq!(c, vec![1, 2, 3]); assert_eq!(map.len(), 4);
    }
    #[test] fn a_reaction_with_no_stated_maps_computes_nothing() { assert!(reaction_centres(&[p("CCO")], &[p("CC=O")]).is_none()); }

    // ---- second batch ----
    // DEFINITION: X-M=Y with X a lone-pair / negative donor, single bond X-M, double bond M=Y, non-aromatic.
    #[test] fn acetate_and_acetamide_have_a_resonance_site_and_ethane_and_propanone_have_none() {
        assert!(resonance_sites(&p("CC(=O)[O-]")).iter().any(|r| r.kind == "O-C=O"));
        assert!(resonance_sites(&p("CC(N)=O")).iter().any(|r| r.kind == "N-C=O"));
        assert!(resonance_sites(&p("CC")).is_empty()); assert!(resonance_sites(&p("CC(C)=O")).is_empty());
    }
    #[test] fn an_enol_ether_has_a_resonance_site() { assert!(resonance_sites(&p("C=COC")).iter().any(|r| r.kind == "O-C=C")); }
    #[test] fn benzene_is_not_listed_as_a_resonance_site_its_aromatic_flag_carries_it() { assert!(resonance_sites(&p("c1ccccc1")).is_empty()); }
    // DEFINITION: a ring N next to a ring C carrying exocyclic O: oxo form has N-H and C=O; hydroxy form has no N-H and C-OH.
    #[test] fn pyridone_and_hydroxypyridine_each_give_one_aromatic_lactam_lactim_site() {
        assert_eq!(aromatic_tautomer_sites(&p("O=c1cccc[nH]1")).len(), 1);
        assert_eq!(aromatic_tautomer_sites(&p("Oc1ccccn1")).len(), 1);
        assert!(aromatic_tautomer_sites(&p("c1ccccn1")).is_empty()); assert!(aromatic_tautomer_sites(&p("c1ccccc1")).is_empty());
    }
    // DEFINITION: hydrophobic atom = carbon with only carbon / hydrogen neighbours; region = connected set of at least HYDROPHOBIC_MIN.
    #[test] fn propane_and_benzene_are_one_hydrophobic_region_and_ethanol_is_none() {
        assert_eq!(hydrophobic_regions(&p("CCC")).len(), 1); assert_eq!(hydrophobic_regions(&p("CCC"))[0].atoms.len(), 3);
        assert_eq!(hydrophobic_regions(&p("c1ccccc1"))[0].atoms.len(), 6); assert!(hydrophobic_regions(&p("CCO")).is_empty());
    }
    #[test] fn toluene_is_one_region_of_seven() { let r = hydrophobic_regions(&p("Cc1ccccc1")); assert_eq!(r.len(), 1); assert_eq!(r[0].atoms.len(), 7); }
    // DEFINITION: the library finds each group where its SMARTS starts; every pattern must parse (a gap is a failure of the library, listed).
    #[test] fn the_group_library_parses_completely_and_finds_the_obvious_groups() {
        let (h, gaps) = smarts_groups(&p("CC(=O)O")); assert!(gaps.is_empty(), "{gaps:?}"); assert!(h.iter().any(|g| g.name == "carboxylic acid" && g.anchors == vec![1]));
        assert!(smarts_groups(&p("CCO")).0.iter().any(|g| g.name == "alcohol")); assert!(smarts_groups(&p("CC#N")).0.iter().any(|g| g.name == "nitrile"));
        assert!(!smarts_groups(&p("CCO")).0.iter().any(|g| g.name == "carboxylic acid"));
    }
    // DEFINITION: a mapping pairs atoms of one element along bonds of equal order; the substitution CCCl + OH- >> CCO + Cl- maps five heavy atoms and its centres are the carbon, the chlorine and the oxygen.
    #[test] fn a_nominated_mapping_of_a_substitution_pairs_every_heavy_atom_and_finds_the_three_centres() {
        let (r, pr) = (vec![p("CCCl"), p("[OH-]")], vec![p("CCO"), p("[Cl-]")]);
        let map = mcs_mapping(&r, &pr, 1000).unwrap(); assert_eq!(map.len(), 5);
        let c = centres_from_mapping(&r, &pr, &map); assert_eq!(c.len(), 3, "{c:?} {map:?}");
    }
    #[test] fn no_heavy_atoms_or_no_budget_gives_no_mapping() { assert!(mcs_mapping(&[p("CC")], &[p("CC")], 0).is_none()); }
}
