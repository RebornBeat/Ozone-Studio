//! 2026-12-16: A VALUE THE SOURCE DID NOT STATE IS ABSENT, AND THE TEXT SAYS SO. Many enums default to `Unknown` meaning "not stated"; printing one with `{:?}` writes the word "Unknown" into a node as if the source had said it.
//! The established way to say an absence (BCI command latency "not measured", link mass "not stated") is to SAY it, so `shown` renders an Unknown as `not stated` and any other value as its Debug. Fix the WRITER that formats the
//! value (use `shown`, or omit the fragment with `is_stated`), never rewrite finished text. Nothing here changes what a source states: a source value that happens to be spelled "Unknown" is a stated string and is left to the caller.
#![allow(dead_code)]

use std::fmt::Debug;

/// A free-text label that says nothing: empty, or the word "unknown" in any case.
pub fn is_unknown_label(s: &str) -> bool { let t = s.trim(); t.is_empty() || t.eq_ignore_ascii_case("unknown") }

/// Is this enum value a stated one? `Unknown` and `Unknown(..)` variants are not.
pub fn is_stated<T: Debug>(v: &T) -> bool { let d = format!("{v:?}"); d != "Unknown" && !d.starts_with("Unknown(") }

/// The value as text for a node: its Debug when stated, `not stated` when it is an Unknown variant.
pub fn shown<T: Debug>(v: &T) -> String { if is_stated(v) { format!("{v:?}") } else { "not stated".to_string() } }

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Debug)] enum Kind { Unknown, Server, Custom(String), Unknown2(u8) }
    #[test] fn an_unknown_variant_is_not_stated() { assert!(!is_stated(&Kind::Unknown)); assert_eq!(shown(&Kind::Unknown), "not stated"); }
    #[test] fn a_stated_variant_is_shown_as_it_is() { assert_eq!(shown(&Kind::Server), "Server"); assert_eq!(shown(&Kind::Custom("x".into())), "Custom(\"x\")"); }
    #[test] fn a_variant_that_only_starts_with_unknown_is_a_different_word() { assert!(is_stated(&Kind::Unknown2(1)) == false); }
    #[test] fn a_label_that_says_nothing() { assert!(is_unknown_label("")); assert!(is_unknown_label(" UNKNOWN ")); assert!(!is_unknown_label("Server")); }
}
