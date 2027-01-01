//! Accent, case and punctuation insensitive text matching.

use unicode_normalization::{UnicodeNormalization as _, char::is_combining_mark};

/// Lowercases, removes accents and turns every run of punctuation or spaces into one space.
pub fn normalize(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut separator = false;
    for c in text.nfd().filter(|c| !is_combining_mark(*c)) {
        if c.is_alphanumeric() {
            if separator && !result.is_empty() {
                result.push(' ');
            }
            separator = false;
            for lower in c.to_lowercase() {
                match lower {
                    'œ' => result.push_str("oe"),
                    'æ' => result.push_str("ae"),
                    other => result.push(other),
                }
            }
        } else {
            separator = true;
        }
    }
    result
}

/// `needle` must already be normalized. An empty needle matches everything.
pub fn matches(normalized: &str, needle: &str) -> bool {
    normalized.contains(needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_case_and_punctuation() {
        assert_eq!(normalize("Saint-Étienne"), "saint etienne");
        assert_eq!(normalize("L'Haÿ-les-Roses"), "l hay les roses");
        assert_eq!(normalize("  Œting "), "oeting");
        assert!(matches(
            &normalize("Saint-Étienne"),
            &normalize("saint etienne")
        ));
        assert!(matches("abc", ""));
    }
}
