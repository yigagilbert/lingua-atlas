//! License classification for commercial use.
//!
//! `commercial` is Some(true), Some(false) or None (unknown). Unknown is reported as INCOMPLETE
//! by the queries, never treated as permitted. A screening aid, not legal advice.

use serde_json::{json, Value as Json};

const PERMISSIVE: &[&str] = &[
    "apache-2.0",
    "mit",
    "bsd",
    "bsd-2-clause",
    "bsd-3-clause",
    "bsl-1.0",
    "isc",
    "cc0-1.0",
    "cc-by-2.0",
    "cc-by-2.5",
    "cc-by-3.0",
    "cc-by-4.0",
    "cc-by-sa-3.0",
    "cc-by-sa-4.0",
    "odc-by",
    "odbl",
    "pddl",
    "unlicense",
    "mpl-2.0",
    "lgpl-3.0",
    "lgpl-2.1",
    "gpl-3.0",
    "gpl-2.0",
    "agpl-3.0",
    "afl-3.0",
    "artistic-2.0",
    "ecl-2.0",
    "epl-2.0",
    "wtfpl",
    "zlib",
];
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
    "cc-by-nd-4.0",
    "deepfloyd-if-license",
    "apple-ascl",
    "intel-research",
];

#[derive(Debug, Clone, PartialEq)]
pub struct License {
    pub id: String,
    pub commercial: Option<bool>,
    pub family: &'static str,
}

pub fn classify(license_id: Option<&str>) -> License {
    let id = license_id.unwrap_or("unknown").trim().to_lowercase();
    let (commercial, family) = if PERMISSIVE.contains(&id.as_str()) {
        (Some(true), "permissive")
    } else if RESTRICTED.contains(&id.as_str()) {
        (Some(true), "restricted-use")
    } else if NON_COMMERCIAL.contains(&id.as_str()) || id.contains("-nc") {
        (Some(false), "non-commercial")
    } else {
        (None, "unknown")
    };
    License {
        id,
        commercial,
        family,
    }
}

impl License {
    pub fn to_json(&self) -> Json {
        json!({ "id": self.id, "commercial": self.commercial, "family": self.family })
    }
}
