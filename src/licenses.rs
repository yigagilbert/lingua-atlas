//! License classification for commercial use.
//!
//! Each license gets three facts:
//! - `commercial`: Some(true), Some(false) or None (unknown). Unknown is reported as
//!   INCOMPLETE by the queries, never treated as permitted.
//! - `derivatives`: whether adaptations may be distributed. A no-derivatives license allows
//!   using the artifact as-is, but blocks models fine-tuned from it.
//! - `family`: permissive, copyleft, no-derivatives, restricted-use, non-commercial, unknown,
//!   or mixed (several declared licences from different families).
//!
//! A card can declare several licences without saying whether they are alternatives or cover
//! different parts, so [`classify_declared`] only reports what all of them agree on.
//!
//! A screening aid, not legal advice.

use serde_json::{json, Value as Json};

const PERMISSIVE: &[&str] = &[
    "apache-2.0",
    "mit",
    "bsd",
    "bsd-2-clause",
    "bsd-3-clause",
    "bsd-3-clause-clear",
    "bsl-1.0",
    "isc",
    "cc0-1.0",
    "cc-by-2.0",
    "cc-by-2.5",
    "cc-by-3.0",
    "cc-by-4.0",
    "odc-by",
    "pddl",
    "unlicense",
    "afl-3.0",
    "artistic-2.0",
    "ecl-2.0",
    "wtfpl",
    "zlib",
    "postgresql",
    "ncsa",
    "cdla-permissive-1.0",
    "cdla-permissive-2.0",
    "etalab-2.0",
    "openmdw-1.0",
    "openmdw-1.1",
];
/// Commercial use and derivatives allowed, but derivatives must keep the same license.
const COPYLEFT: &[&str] = &[
    "cc-by-sa-3.0",
    "cc-by-sa-4.0",
    "odbl",
    "mpl-2.0",
    "lgpl-2.1",
    "lgpl-3.0",
    "lgpl-lr",
    "gpl-2.0",
    "gpl-3.0",
    "agpl-3.0",
    "epl-1.0",
    "epl-2.0",
    "eupl-1.1",
    "eupl-1.2",
    "osl-3.0",
    "cdla-sharing-1.0",
    "gfdl",
    // Family IDs without a version: every GPL and LGPL version has these two properties.
    "gpl",
    "lgpl",
    "ms-pl",
];
/// Commercial use allowed, adaptations may not be distributed.
const NO_DERIVATIVES: &[&str] = &["cc-by-nd-4.0", "cc-by-nd-3.0", "cc-by-nd-2.0"];
/// Commercial use allowed, with use-based restrictions.
const RESTRICTED: &[&str] = &[
    "openrail",
    "openrail++",
    "creativeml-openrail-m",
    "bigscience-openrail-m",
    "bigscience-bloom-rail-1.0",
    "bigcode-openrail-m",
    "llama2",
    "llama3",
    "llama3.1",
    "llama3.2",
    "llama3.3",
    "llama4",
    "gemma",
    // Data may only be used for "computational use" (analysis by a computer).
    "c-uda",
];
const NON_COMMERCIAL: &[&str] = &[
    "cc-by-nc-2.0",
    "cc-by-nc-3.0",
    "cc-by-nc-4.0",
    "cc-by-nc-sa-2.0",
    "cc-by-nc-sa-3.0",
    "cc-by-nc-sa-4.0",
    "cc-by-nc-nd-3.0",
    "cc-by-nc-nd-4.0",
    "deepfloyd-if-license",
    "apple-ascl",
    "intel-research",
    "apple-amlr",
    "fair-noncommercial-research-license",
    "h-research",
];
/// Joins the IDs of an artifact that declares several licences: `cc-by-4.0 + cc-by-nc-4.0`.
const SEPARATOR: &str = " + ";

#[derive(Debug, Clone, PartialEq)]
pub struct License {
    pub id: String,
    pub commercial: Option<bool>,
    pub derivatives: Option<bool>,
    pub family: &'static str,
}

pub fn classify(license_id: Option<&str>) -> License {
    let id = license_id.unwrap_or("unknown").trim().to_lowercase();
    let is = |list: &[&str]| list.contains(&id.as_str());
    let (commercial, derivatives, family) = if is(PERMISSIVE) {
        (Some(true), Some(true), "permissive")
    } else if is(COPYLEFT) {
        (Some(true), Some(true), "copyleft")
    } else if is(NO_DERIVATIVES) {
        (Some(true), Some(false), "no-derivatives")
    } else if is(RESTRICTED) {
        (Some(true), Some(true), "restricted-use")
    } else if is(NON_COMMERCIAL) || id.contains("-nc") {
        (Some(false), None, "non-commercial")
    } else {
        (None, None, "unknown")
    };
    License {
        id,
        commercial,
        derivatives,
        family,
    }
}

/// Trim, lower-case and de-duplicate declared licence IDs, keeping the card's order.
pub fn normalise_ids(ids: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        let id = id.trim().to_lowercase();
        if !id.is_empty() && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// Classify everything an artifact declares as one `License`.
///
/// One ID is classified as itself, none as `unknown`. Several become one licence whose ID
/// lists them all (sorted). It is `commercial` only when every one of them allows commercial
/// use and they agree on derivatives, and non-commercial only when every one of them is;
/// anything else is None, for a person to check.
pub fn classify_declared(ids: &[String]) -> License {
    let mut ids = normalise_ids(ids);
    if ids.len() < 2 {
        return classify(ids.first().map(String::as_str));
    }
    ids.sort();
    let all: Vec<License> = ids.iter().map(|id| classify(Some(id))).collect();
    let first = &all[0];
    let agree = all
        .iter()
        .all(|l| (l.commercial, l.derivatives) == (first.commercial, first.derivatives));
    License {
        id: ids.join(SEPARATOR),
        commercial: first.commercial.filter(|_| agree),
        derivatives: first.derivatives.filter(|_| agree),
        family: if all.iter().all(|l| l.family == first.family) {
            first.family
        } else {
            "mixed"
        },
    }
}

/// The licences behind a `License` ID, which lists several when the card did.
pub fn components(id: &str) -> Vec<License> {
    id.split(SEPARATOR).map(|i| classify(Some(i))).collect()
}

impl License {
    pub fn to_json(&self) -> Json {
        json!({
            "id": self.id,
            "commercial": self.commercial,
            "derivatives": self.derivatives,
            "family": self.family,
        })
    }
}
