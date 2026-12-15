//! NATIVE INTERACTION-LIST READER (SIF and the same three columns tab / space separated; written 2026-12-02; EDITED; compiles and unit tests pass, 2026-12-14): `source interaction target [target…]`.
//! The interaction WORD is the file's statement; only words with one clear meaning are mapped (see `meaning`), every other row is returned as unmapped with its word.

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Meaning { Inhibits, Activates, Catalyzes, SubstrateOf, Interacts, EncodedBy }

pub fn meaning(word: &str) -> Option<Meaning> {
    Some(match word.to_ascii_lowercase().as_str() {
        "inhibits" | "inhibition" | "inhibit" | "-|" => Meaning::Inhibits,
        "activates" | "activation" | "activate" | "->" => Meaning::Activates,
        "catalyzes" | "catalyses" | "catalysis" => Meaning::Catalyzes,
        "substrate" | "substrate_of" => Meaning::SubstrateOf,
        "pp" | "interacts" | "interacts_with" | "physical" | "binding" | "binds" => Meaning::Interacts,
        "encoded_by" => Meaning::EncodedBy,
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row { pub source: String, pub word: String, pub target: String, pub line: usize }

/// (rows — one per source/target pair, lines that are not `source word target…`)
pub fn parse(text: &str) -> (Vec<Row>, Vec<(usize, String)>) {
    let (mut rows, mut unread) = (Vec::new(), Vec::new());
    for (i, line) in text.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') { continue; }
        let p: Vec<&str> = if l.contains('\t') { l.split('\t').map(str::trim).filter(|x| !x.is_empty()).collect() } else { l.split_whitespace().collect() };
        if p.len() < 3 { unread.push((i + 1, l.to_string())); continue; }
        for t in &p[2..] { rows.push(Row { source: p[0].to_string(), word: p[1].to_string(), target: t.to_string(), line: i + 1 }); }
    }
    (rows, unread)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rows_and_words() {
        let (r, u) = parse("A inhibits B C\nX\tactivation\tY\nlonely\nQ coexpr R\n");
        assert_eq!(r.len(), 4);
        assert_eq!(u.len(), 1);
        assert_eq!(meaning(&r[0].word), Some(Meaning::Inhibits));
        assert_eq!(meaning(&r[2].word), Some(Meaning::Activates));
        assert_eq!(meaning("coexpr"), None, "an unknown word is not guessed");
    }
}
