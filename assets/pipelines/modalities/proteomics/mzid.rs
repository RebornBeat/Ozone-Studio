//! NATIVE mzIdentML READER (2026-12-15; HUPO-PSI identification results, versions 1.0 to 1.3). Read from the file: the searched protein sequences (DBSequence), the
//! peptides (sequence and each modification with its position and mass change), the evidence that places a peptide in a protein (start, end, flanking residues, decoy),
//! and every spectrum identification (charge, calculated and measured m/z, rank, whether it passed the threshold, every score the file gives). The two layouts are
//! both read: 1.0 nests a PeptideEvidence inside the identification it supports; 1.1 and later list evidence once and refer to it by id. A reference to something the
//! file does not hold is KEPT as written and listed as a gap; nothing is dropped.

use crate::xml::{parse_xml, El};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DbSeq { pub id: String, pub accession: String, pub name: Option<String>, pub length: Option<u32>, pub sequence: Option<String> }
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Modification { pub name: String, pub location: Option<u32>, pub mono_delta: Option<f64>, pub residues: Option<String> }
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Peptide { pub id: String, pub sequence: String, pub modifications: Vec<Modification> }
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Evidence { pub id: String, pub peptide: String, pub dbsequence: String, pub start: Option<u32>, pub end: Option<u32>, pub pre: Option<String>, pub post: Option<String>, pub decoy: bool }
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Item { pub id: String, pub spectrum: String, pub peptide: String, pub charge: Option<u32>, pub exp_mz: Option<f64>, pub calc_mz: Option<f64>, pub rank: Option<u32>, pub passed: Option<bool>, pub scores: Vec<(String, f64)>, pub evidence: Vec<String> }
#[derive(Debug, Clone, Default)]
pub struct Mzid { pub sequences: Vec<DbSeq>, pub peptides: Vec<Peptide>, pub evidence: Vec<Evidence>, pub items: Vec<Item>, pub gaps: Vec<String> }

fn num<T: std::str::FromStr>(e: &El, k: &str) -> Option<T> { e.attr(k).and_then(|v| v.trim().parse().ok()) }
fn flag(e: &El, k: &str) -> Option<bool> { e.attr(k).map(|v| v.trim().eq_ignore_ascii_case("true")) }
/// attribute written in either capitalisation (1.0 writes `DBSequence_Ref`, later versions `dBSequence_ref`)
fn aref(e: &El, names: &[&str]) -> String { names.iter().find_map(|n| e.attr(n)).unwrap_or("").to_string() }

pub fn parse(text: &str) -> Result<Mzid, String> {
    let root = parse_xml(text)?;
    if !root.name.ends_with("MzIdentML") { return Err(format!("root element is <{}>, not <MzIdentML>", root.name)); }
    let mut m = Mzid::default();
    let mut dbs = Vec::new(); root.descendants("DBSequence", &mut dbs);
    for d in dbs {
        m.sequences.push(DbSeq { id: d.attr("id").unwrap_or("").to_string(), accession: d.attr("accession").unwrap_or("").to_string(), name: d.attr("name").map(String::from), length: num(d, "length"),
            sequence: d.child("Seq").map(|s| s.text.trim().to_string()).filter(|s| !s.is_empty()) });
    }
    let mut peps = Vec::new(); root.descendants("Peptide", &mut peps);
    for p in peps {
        let Some(seq) = p.child("PeptideSequence").or_else(|| p.child("peptideSequence")) else { continue };
        let mods = p.all("Modification").map(|md| {
            let cv = md.all("cvParam").next();
            Modification { name: cv.and_then(|c| c.attr("name")).unwrap_or("").to_string(), location: num(md, "location"), mono_delta: num(md, "monoisotopicMassDelta"), residues: md.attr("residues").map(String::from) }
        }).collect();
        m.peptides.push(Peptide { id: p.attr("id").unwrap_or("").to_string(), sequence: seq.text.trim().to_string(), modifications: mods });
    }
    // evidence listed once (1.1+)
    let mut listed = Vec::new(); root.descendants("PeptideEvidence", &mut listed);
    let mut seen = std::collections::BTreeSet::new();
    let mut items_el = Vec::new(); root.descendants("SpectrumIdentificationItem", &mut items_el);
    // evidence nested in an item (1.0) belongs to that item's peptide
    let mut nested: BTreeMap<String, String> = BTreeMap::new();
    for it in &items_el { for e in it.all("PeptideEvidence") { nested.insert(e.attr("id").unwrap_or("").to_string(), aref(it, &["Peptide_ref", "peptide_ref", "peptideRef"])); } }
    for e in listed {
        let id = e.attr("id").unwrap_or("").to_string();
        if !seen.insert(id.clone()) { m.gaps.push(format!("PeptideEvidence id {id} appears twice: both kept as written")); }
        let peptide = { let p = aref(e, &["peptide_ref", "Peptide_ref"]); if p.is_empty() { nested.get(&id).cloned().unwrap_or_default() } else { p } };
        m.evidence.push(Evidence { id, peptide, dbsequence: aref(e, &["dBSequence_ref", "DBSequence_Ref", "dBSequence_Ref", "DBSequence_ref"]), start: num(e, "start"), end: num(e, "end"), pre: e.attr("pre").map(String::from), post: e.attr("post").map(String::from), decoy: flag(e, "isDecoy").unwrap_or(false) });
    }
    for res in { let mut v = Vec::new(); root.descendants("SpectrumIdentificationResult", &mut v); v } {
        let spectrum = res.attr("spectrumID").unwrap_or("").to_string();
        for it in res.all("SpectrumIdentificationItem") {
            let scores = it.all("cvParam").chain(it.all("userParam")).filter_map(|c| Some((c.attr("name")?.to_string(), c.attr("value")?.trim().parse::<f64>().ok()?))).collect();
            let mut evidence: Vec<String> = it.all("PeptideEvidenceRef").map(|r| aref(r, &["peptideEvidence_ref", "PeptideEvidence_ref", "peptideEvidenceRef"])).collect();
            evidence.extend(it.all("PeptideEvidence").map(|e| e.attr("id").unwrap_or("").to_string()));
            m.items.push(Item { id: it.attr("id").unwrap_or("").to_string(), spectrum: spectrum.clone(), peptide: aref(it, &["Peptide_ref", "peptide_ref", "peptideRef"]), charge: num(it, "chargeState"), exp_mz: num(it, "experimentalMassToCharge"), calc_mz: num(it, "calculatedMassToCharge"),
                rank: num(it, "rank"), passed: flag(it, "passThreshold"), scores, evidence });
        }
    }
    let known: std::collections::BTreeSet<&str> = m.sequences.iter().map(|s| s.id.as_str()).collect();
    for e in &m.evidence { if !known.contains(e.dbsequence.as_str()) { m.gaps.push(format!("evidence {} refers to DBSequence {:?} the file does not hold: kept", e.id, e.dbsequence)); } }
    let peps: std::collections::BTreeSet<&str> = m.peptides.iter().map(|p| p.id.as_str()).collect();
    for i in &m.items { if !peps.contains(i.peptide.as_str()) { m.gaps.push(format!("identification {} refers to Peptide {:?} the file does not hold: kept", i.id, i.peptide)); } }
    Ok(m)
}

#[cfg(test)]
mod tests {
    const V10: &str = r#"<MzIdentML id="x" version="1.0.0"><SequenceCollection>
      <DBSequence id="DB1" accession="P1" length="100"><Seq>AAAA</Seq></DBSequence>
      <Peptide id="pep1"><peptideSequence>PEPTK</peptideSequence><Modification location="2" monoisotopicMassDelta="15.99"><cvParam name="Oxidation" accession="UNIMOD:35" /></Modification></Peptide></SequenceCollection>
      <DataCollection><AnalysisData><SpectrumIdentificationList>
        <SpectrumIdentificationResult id="R1" spectrumID="query=1"><SpectrumIdentificationItem id="S1" calculatedMassToCharge="600.1" chargeState="2" experimentalMassToCharge="600.2" Peptide_ref="pep1" rank="1" passThreshold="true">
          <PeptideEvidence id="E1" start="5" end="9" pre="K" post="L" isDecoy="false" DBSequence_Ref="DB1" /><cvParam name="mascot:score" value="42.5" /></SpectrumIdentificationItem></SpectrumIdentificationResult>
      </SpectrumIdentificationList></AnalysisData></DataCollection></MzIdentML>"#;
    const V11: &str = r#"<MzIdentML id="x" version="1.1.0"><SequenceCollection>
      <DBSequence id="DB1" accession="P1" length="100" />
      <Peptide id="pep1"><PeptideSequence>PEPTK</PeptideSequence></Peptide>
      <PeptideEvidence id="E1" peptide_ref="pep1" dBSequence_ref="DB1" start="5" end="9" isDecoy="true" /></SequenceCollection>
      <DataCollection><AnalysisData><SpectrumIdentificationList><SpectrumIdentificationResult id="R1" spectrumID="s=1">
        <SpectrumIdentificationItem id="S1" peptide_ref="pep1" chargeState="3" rank="2" passThreshold="false"><PeptideEvidenceRef peptideEvidence_ref="E1" /></SpectrumIdentificationItem>
      </SpectrumIdentificationResult></SpectrumIdentificationList></AnalysisData></DataCollection></MzIdentML>"#;
    #[test] fn version_1_0_nests_evidence_in_the_identification() {
        let m = super::parse(V10).unwrap();
        assert_eq!((m.sequences.len(), m.peptides.len(), m.evidence.len(), m.items.len()), (1, 1, 1, 1));
        assert_eq!((m.evidence[0].peptide.as_str(), m.evidence[0].start, m.evidence[0].end, m.evidence[0].dbsequence.as_str()), ("pep1", Some(5), Some(9), "DB1"));
        assert_eq!((m.peptides[0].modifications[0].name.as_str(), m.peptides[0].modifications[0].location, m.peptides[0].modifications[0].mono_delta), ("Oxidation", Some(2), Some(15.99)));
        assert_eq!((m.items[0].charge, m.items[0].scores.clone(), m.items[0].passed), (Some(2), vec![("mascot:score".to_string(), 42.5)], Some(true)));
        assert!(m.gaps.is_empty());
    }
    #[test] fn version_1_1_refers_to_evidence_by_id() {
        let m = super::parse(V11).unwrap();
        assert_eq!((m.evidence[0].decoy, m.items[0].evidence.clone(), m.items[0].rank, m.items[0].passed), (true, vec!["E1".to_string()], Some(2), Some(false)));
    }
    #[test] fn a_reference_to_nothing_is_kept_and_listed() {
        let m = super::parse(&V11.replace(r#"peptide_ref="pep1" chargeState"#, r#"peptide_ref="nope" chargeState"#)).unwrap();
        assert_eq!(m.items[0].peptide, "nope"); assert!(m.gaps.iter().any(|g| g.contains("nope")));
    }
}
