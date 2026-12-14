//! NATIVE GMT (gene set) READER (written 2026-12-02; compiled and tested; checked on public sample files 2026-12-14): one set per line, tab separated: `set_name <TAB> description <TAB> gene …`.
//! Membership is the file's statement; nothing else is derived. A line with fewer than three fields states no member and is returned as unread.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GeneSet { pub name: String, pub description: String, pub genes: Vec<String>, pub line: usize }

pub fn parse(text: &str) -> (Vec<GeneSet>, Vec<(usize, String)>) {
    let (mut sets, mut unread) = (Vec::new(), Vec::new());
    for (i, line) in text.lines().enumerate() {
        let l = line.trim_end_matches(['\r', '\n']);
        if l.trim().is_empty() { continue; }
        let f: Vec<&str> = l.split('\t').collect();
        let genes: Vec<String> = f.iter().skip(2).map(|g| g.trim()).filter(|g| !g.is_empty()).map(String::from).collect();
        if f.len() < 3 || genes.is_empty() || f[0].trim().is_empty() { unread.push((i + 1, "not `name<TAB>description<TAB>gene…`".to_string())); continue; }
        sets.push(GeneSet { name: f[0].trim().to_string(), description: f[1].trim().to_string(), genes, line: i + 1 });
    }
    (sets, unread)
}

#[cfg(test)]
mod tests {
    #[test]
    fn sets_members_and_unread_lines() {
        let (s, u) = super::parse("HALLMARK_X\thttp://x\tTP53\tEGFR\t\nbad line\nEMPTY\tdesc\n");
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].genes, vec!["TP53".to_string(), "EGFR".to_string()]);
        assert_eq!(u.len(), 2);
    }
}
