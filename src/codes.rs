//! Language-code normalisation between Hugging Face tags and Glottolog.
//!
//! Hugging Face tags use ISO 639-1 where one exists ("lg") and ISO 639-3 otherwise ("ach").
//! Glottolog keys languages by ISO 639-3 individual codes, so macrolanguage codes are mapped
//! to the individual language that model and dataset authors almost always mean.

use isolang::Language;

/// Macrolanguage -> individual language Glottolog lists. Extend with evidence, not guesses.
pub const MACRO_TO_INDIVIDUAL: &[(&str, &str)] = &[
    ("swa", "swh"), // Swahili -> Swahili (individual language)
    ("ara", "arb"), // Arabic -> Standard Arabic
    ("zho", "cmn"), // Chinese -> Mandarin
    ("msa", "zsm"), // Malay -> Standard Malay
    ("fas", "pes"), // Persian -> Iranian Persian
];

fn individual(iso3: &str) -> String {
    MACRO_TO_INDIVIDUAL
        .iter()
        .find(|(m, _)| *m == iso3)
        .map(|(_, i)| i.to_string())
        .unwrap_or_else(|| iso3.to_string())
}

/// Map an HF language tag ("lg", "language:lg", "lug", "en-US") to ISO 639-3, or None.
pub fn to_iso3(tag: &str) -> Option<String> {
    let tag = tag.trim().to_lowercase();
    let tag = tag.strip_prefix("language:").unwrap_or(&tag);
    let primary = tag.split(['-', '_']).next()?;
    if !primary.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let lang = match primary.len() {
        2 => Language::from_639_1(primary),
        3 => Language::from_639_3(primary),
        _ => None,
    }?;
    Some(individual(lang.to_639_3()))
}

/// Codes the WAXAL corpus uses for the wrong language, and the right ISO 639-3 code. WAXAL has
/// Masaaba and Lusoga, not Maasai and Sogdian; its card says so for `sog`
/// (huggingface.co/datasets/google/WaxalNLP), and models trained on it copy both codes.
pub const WAXAL_CODES: &[(&str, &str)] = &[("mas", "myx"), ("sog", "xog")];

/// Whether a dataset is the WAXAL corpus or its authors' benchmark copy.
pub fn is_waxal_dataset(id: &str) -> bool {
    matches!(id, "google/WaxalNLP" | "waxal-benchmarking/waxal")
}

/// The language a WAXAL-derived repo or result means by `iso3`.
pub fn fix_waxal_code(iso3: &str) -> &str {
    WAXAL_CODES
        .iter()
        .find(|(wrong, _)| *wrong == iso3)
        .map_or(iso3, |(_, right)| right)
}

/// Tags to query on HF for one language: the 639-1 code if any, the 639-3 code, any
/// macrolanguage code that maps to it, and any wrong code WAXAL-derived repos use for it.
pub fn query_tags(iso3: &str) -> Vec<String> {
    let mut tags = Vec::new();
    if let Some(short) = Language::from_639_3(iso3).and_then(|l| l.to_639_1()) {
        tags.push(short.to_string());
    }
    tags.push(iso3.to_string());
    for (macro_code, ind) in MACRO_TO_INDIVIDUAL {
        if *ind == iso3 {
            if let Some(short) = Language::from_639_3(macro_code).and_then(|l| l.to_639_1()) {
                tags.push(short.to_string());
            }
            tags.push(macro_code.to_string());
        }
    }
    for (wrong, right) in WAXAL_CODES {
        if *right == iso3 {
            tags.push(wrong.to_string());
        }
    }
    let mut seen = std::collections::HashSet::new();
    tags.retain(|t| seen.insert(t.clone()));
    tags
}
