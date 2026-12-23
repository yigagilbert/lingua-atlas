//! What is known about the licences of a model's declared training data.
//!
//! Whether a dataset's licence binds the models trained on it is legally unsettled, so
//! nothing here changes `base_verdict` and there is no combined "final" licence. Instead each
//! model gets, over its whole base-model chain:
//! - `data_disclosure`: which links of the chain declare training datasets at all;
//! - `data_flags`: reasons for a person to look closer, from [`FLAGS`].
//!
//! An empty flag list means "nothing found in what the cards declare", not "cleared": a card
//! can't show that its dataset list is complete.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;
use serde_json::{json, Value as Json};

use crate::db::{Row, Store};
use crate::licenses;

/// Review flags, in the order they are reported.
/// - `non_commercial_data`: a declared licence of the dataset is non-commercial;
/// - `no_derivatives_data`: one forbids sharing adaptations;
/// - `share_alike_data`: one is share-alike or copyleft;
/// - `custom_terms`: one is `other` (terms only in the card or a file) or restricts uses;
/// - `unknown_licence`: the dataset states no licence, or one the atlas doesn't recognise;
/// - `dataset_unavailable`: the dataset isn't publicly fetchable, so its licence is unseen;
/// - `undisclosed_data`: at least one link of the chain declares no training data.
pub const FLAGS: &[&str] = &[
    "non_commercial_data",
    "no_derivatives_data",
    "share_alike_data",
    "custom_terms",
    "unknown_licence",
    "dataset_unavailable",
    "undisclosed_data",
];

/// Flags for one dataset. `commercial` is the stored `License.commercial`: when that is null
/// and no declared ID explains why, the licence is reported as unknown, so the flags never
/// look cleaner than the store they describe.
pub fn dataset_flags(license: Option<&str>, commercial: &Json, stub: bool) -> Vec<&'static str> {
    if stub {
        return vec!["dataset_unavailable"];
    }
    let mut found = BTreeSet::new();
    for l in licenses::components(license.unwrap_or("unknown")) {
        // cc-by-nc-sa-4.0 -> [cc, by, nc, sa, 4.0]
        let terms: Vec<&str> = l.id.split('-').collect();
        if l.family == "non-commercial" {
            found.insert("non_commercial_data");
        }
        if l.family == "no-derivatives" || terms.contains(&"nd") {
            found.insert("no_derivatives_data");
        }
        if l.family == "copyleft" || terms.contains(&"sa") {
            found.insert("share_alike_data");
        }
        if l.family == "restricted-use" || l.id == "other" {
            found.insert("custom_terms");
        } else if l.family == "unknown" {
            found.insert("unknown_licence");
        }
    }
    if commercial.is_null() && found.is_empty() {
        found.insert("unknown_licence");
    }
    in_order(&found)
}

fn in_order(found: &BTreeSet<&str>) -> Vec<&'static str> {
    FLAGS
        .iter()
        .copied()
        .filter(|f| found.contains(f))
        .collect()
}

/// Which links of a base-model chain declare training data, given one bool per link. Links
/// that weren't fetched count as not declaring any.
pub fn disclosure(declares: &[bool]) -> &'static str {
    if declares.iter().all(|d| !d) {
        "none_declared"
    } else if declares.iter().all(|d| *d) {
        "every_link_declares"
    } else {
        "some_links_declare"
    }
}

/// A model's flags: the union over its datasets, plus `undisclosed_data` unless every link
/// declares something.
pub fn model_flags<'a>(
    datasets: impl IntoIterator<Item = &'a Vec<&'static str>>,
    disclosure: &str,
) -> Vec<&'static str> {
    let mut found: BTreeSet<&str> = datasets.into_iter().flatten().copied().collect();
    if disclosure != "every_link_declares" {
        found.insert("undisclosed_data");
    }
    in_order(&found)
}

/// Training-data view of one model, from the rows of [`crate::queries::LINEAGE_DISCLOSURE`]
/// and [`crate::queries::LINEAGE_DATA`].
#[derive(Debug)]
pub struct Review {
    /// None when the model isn't in the store or is itself a stub.
    pub disclosure: Option<&'static str>,
    pub flags: Vec<&'static str>,
    /// Datasets per flag, in [`FLAGS`] order.
    pub counts: Vec<(&'static str, usize)>,
    /// Chain links that declare no training data.
    pub undisclosed_links: Vec<String>,
    /// The dataset rows with a `flags` column added.
    pub datasets: Vec<Row>,
}

pub fn review(links: &[Row], data: Vec<Row>) -> Review {
    let declares: Vec<bool> = links
        .iter()
        .map(|r| r["datasets"].as_i64().unwrap_or(0) > 0)
        .collect();
    let known = links.first().is_some_and(|root| root["stub"] == false);
    let per_dataset: Vec<Vec<&'static str>> = data
        .iter()
        .map(|r| dataset_flags(r["license"].as_str(), &r["commercial"], r["stub"] == true))
        .collect();
    let disclosure = known.then(|| disclosure(&declares));
    let counts = FLAGS
        .iter()
        .map(|f| (*f, per_dataset.iter().filter(|d| d.contains(f)).count()))
        .filter(|(_, n)| *n > 0)
        .collect();
    Review {
        flags: disclosure.map_or(Vec::new(), |d| model_flags(&per_dataset, d)),
        disclosure,
        counts,
        undisclosed_links: links
            .iter()
            .zip(&declares)
            .filter(|(_, declares)| !**declares)
            .filter_map(|(r, _)| r["artifact"].as_str().map(String::from))
            .collect(),
        datasets: data
            .into_iter()
            .zip(&per_dataset)
            .map(|(mut row, flags)| {
                row.insert("flags".into(), json!(flags));
                row
            })
            .collect(),
    }
}

/// Build-time pass: set `data_disclosure` and `data_flags` on every fetched model. Stubs get
/// neither, because their cards were never seen. Must agree with [`review`].
pub fn compute(store: &mut Store) -> Result<()> {
    let pairs = |store: &mut Store, cypher: &str| -> Result<BTreeMap<String, Vec<String>>> {
        let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for r in store.rows(cypher, Json::Null)? {
            if let (Some(a), Some(b)) = (r["a"].as_str(), r["b"].as_str()) {
                out.entry(a.into()).or_default().push(b.into());
            }
        }
        Ok(out)
    };
    let bases = pairs(
        store,
        "MATCH (m:Model)-[:DERIVED_FROM]->(b:Model) RETURN m.id AS a, b.id AS b",
    )?;
    let trained = pairs(
        store,
        "MATCH (m:Model)-[:TRAINED_ON]->(d:Dataset) RETURN m.id AS a, d.id AS b",
    )?;
    let flags: BTreeMap<String, Vec<&'static str>> = store
        .rows(
            "MATCH (d:Dataset) WHERE EXISTS { (d)<-[:TRAINED_ON]-(:Model) }
             OPTIONAL MATCH (d)-[:LICENSED_AS]->(lic:License)
             RETURN d.id AS id, coalesce(d.stub, false) AS stub, lic.id AS license,
                    lic.commercial AS commercial",
            Json::Null,
        )?
        .iter()
        .filter_map(|r| {
            let f = dataset_flags(r["license"].as_str(), &r["commercial"], r["stub"] == true);
            Some((r["id"].as_str()?.to_string(), f))
        })
        .collect();

    let mut rows = Vec::new();
    for r in store.rows(
        "MATCH (m:Model) WHERE m.stub = false RETURN m.id AS id",
        Json::Null,
    )? {
        let Some(id) = r["id"].as_str() else { continue };
        let mut chain = BTreeSet::from([id]);
        let mut todo = vec![id];
        while let Some(link) = todo.pop() {
            for base in bases.get(link).into_iter().flatten() {
                if chain.insert(base) {
                    todo.push(base);
                }
            }
        }
        let declares: Vec<bool> = chain.iter().map(|l| trained.contains_key(*l)).collect();
        let disclosure = disclosure(&declares);
        let datasets = chain
            .iter()
            .filter_map(|l| trained.get(*l))
            .flatten()
            .filter_map(|d| flags.get(d));
        rows.push(json!({ "id": id, "disclosure": disclosure,
                          "flags": model_flags(datasets, disclosure) }));
    }
    store.write_batches(
        "UNWIND $rows AS r
         MATCH (m:Model {id: r.id})
         SET m.data_disclosure = r.disclosure, m.data_flags = r.flags",
        &rows,
        500,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_per_dataset() {
        let f = |id: &str| {
            let commercial = json!(licenses::classify(Some(id)).commercial);
            dataset_flags(Some(id), &commercial, false)
        };
        assert!(f("cc-by-4.0").is_empty());
        assert_eq!(f("cc-by-nc-4.0"), ["non_commercial_data"]);
        assert_eq!(
            f("cc-by-nc-sa-4.0"),
            ["non_commercial_data", "share_alike_data"]
        );
        assert_eq!(
            f("cc-by-nc-nd-4.0"),
            ["non_commercial_data", "no_derivatives_data"]
        );
        assert_eq!(f("cc-by-nd-4.0"), ["no_derivatives_data"]);
        assert_eq!(f("gemma"), ["custom_terms"]);
        assert_eq!(f("other"), ["custom_terms"]);
        assert_eq!(f("unknown"), ["unknown_licence"]);
        // One of several licences is enough to flag the dataset.
        assert_eq!(
            dataset_flags(Some("cc-by-4.0 + cc-by-nc-4.0"), &Json::Null, false),
            ["non_commercial_data"]
        );
        // Unfetched is not the same as unlicensed.
        assert_eq!(
            dataset_flags(None, &Json::Null, true),
            ["dataset_unavailable"]
        );
        // A store built before the ID was recognised still says null: don't look cleaner.
        assert_eq!(
            dataset_flags(Some("etalab-2.0"), &Json::Null, false),
            ["unknown_licence"]
        );
    }

    #[test]
    fn disclosure_never_claims_completeness() {
        assert_eq!(disclosure(&[false, false]), "none_declared");
        assert_eq!(disclosure(&[true, false]), "some_links_declare");
        assert_eq!(disclosure(&[true]), "every_link_declares");
        assert_eq!(model_flags([], "none_declared"), ["undisclosed_data"]);
        assert!(model_flags([], "every_link_declares").is_empty());
    }
}
