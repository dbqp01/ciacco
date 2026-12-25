use std::cmp::Ordering;

use icu_normalizer::ComposingNormalizerBorrowed;

/// Canonical Unicode composition used to compare paths and metadata keys.
pub fn normalize_nfc(value: &str) -> String {
    ComposingNormalizerBorrowed::new_nfc()
        .normalize(value)
        .into_owned()
}

/// Lowercase and remove common Latin diacritics for display/search matching.
pub fn fold_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for character in value.chars().flat_map(char::to_lowercase) {
        match character {
            '\u{0300}'..='\u{036f}' => {}
            'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => out.push('a'),
            'é' | 'è' | 'ë' | 'ê' => out.push('e'),
            'í' | 'ì' | 'ï' | 'î' => out.push('i'),
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => out.push('o'),
            'ú' | 'ù' | 'ü' | 'û' => out.push('u'),
            'ñ' => out.push('n'),
            'ç' => out.push('c'),
            'ý' | 'ÿ' => out.push('y'),
            'ø' => out.push('o'),
            'œ' => out.push_str("oe"),
            'æ' => out.push_str("ae"),
            'ł' => out.push('l'),
            'ž' => out.push('z'),
            'š' => out.push('s'),
            'ş' => out.push('s'),
            other => out.push(other),
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct NaturalToken {
    kind: u8,
    significant_len: usize,
    value: String,
    leading_zeros: usize,
}

/// Precomputed comparison key for natural, case/diacritic-folded titles.
///
/// Numeric runs compare by value (`2 < 10`) instead of ASCII order. When two
/// runs have the same value, the one without extra leading zeros comes first.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct NaturalTitleKey {
    tokens: Vec<NaturalToken>,
}

impl NaturalTitleKey {
    pub fn new(value: &str) -> Self {
        let mut tokens = Vec::new();
        let mut text = String::new();
        let mut digits = String::new();

        let flush_text = |tokens: &mut Vec<NaturalToken>, text: &mut String| {
            if !text.is_empty() {
                tokens.push(NaturalToken {
                    kind: 1,
                    significant_len: 0,
                    value: std::mem::take(text),
                    leading_zeros: 0,
                });
            }
        };
        let flush_digits = |tokens: &mut Vec<NaturalToken>, digits: &mut String| {
            if digits.is_empty() {
                return;
            }
            let leading_zeros = digits.bytes().take_while(|byte| *byte == b'0').count();
            let significant = digits.trim_start_matches('0');
            let value = if significant.is_empty() {
                "0"
            } else {
                significant
            };
            tokens.push(NaturalToken {
                kind: 0,
                significant_len: value.len(),
                value: value.to_string(),
                leading_zeros: if significant.is_empty() {
                    leading_zeros.saturating_sub(1)
                } else {
                    leading_zeros
                },
            });
            digits.clear();
        };

        for character in value.chars().flat_map(char::to_lowercase) {
            let folded = fold_text(&character.to_string());
            for part in folded.chars() {
                if part.is_ascii_digit() {
                    flush_text(&mut tokens, &mut text);
                    digits.push(part);
                } else {
                    flush_digits(&mut tokens, &mut digits);
                    text.push(part);
                }
            }
        }
        flush_digits(&mut tokens, &mut digits);
        flush_text(&mut tokens, &mut text);
        Self { tokens }
    }
}

/// Natural ordering helper used by album grids and song tables.
pub fn natural_cmp(left: &str, right: &str) -> Ordering {
    NaturalTitleKey::new(left).cmp(&NaturalTitleKey::new(right))
}

pub fn natural_title_key(value: &str) -> NaturalTitleKey {
    NaturalTitleKey::new(value)
}
