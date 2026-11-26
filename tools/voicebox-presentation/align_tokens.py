"""THE word tokenizer of the native aligner (2026-11-26) — one definition so the aligner, the manifest builder and every extractor agree on
`word_index`. English keeps the original rule exactly (`[a-z']+` on lowercased text: existing alignments stay valid); every other language
uses Unicode letters (accented / non-Latin letters are NOT cut: "café" stays "café"), with an inner apostrophe kept, digits excluded.
The rule used is recorded per manifest row (`word_tokenizer`)."""
import re
EN = re.compile(r"[a-z']+")
UNI = re.compile(r"[^\W\d_]+(?:['’][^\W\d_]+)*")
def rule(language):
    return "en: [a-z']+ on lowercased text" if (language or "en").lower().startswith("en") else "unicode letters (+ inner apostrophe) on casefolded text"
def tokens(text, language="en"):
    t = text or ""
    return EN.findall(t.lower()) if (language or "en").lower().startswith("en") else UNI.findall(t.casefold())
