use std::path::PathBuf;

use atlas::codes::{query_tags, to_iso3};
use atlas::db::{Row, Store};
use atlas::licenses::classify;
use atlas::{build, glottolog, huggingface, queries};
use serde_json::{json, Value as Json};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("atlas-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn model(id: &str, license: &str, langs: &[&str], extra_tags: &[&str]) -> Json {
    let mut tags: Vec<String> = extra_tags.iter().map(|t| t.to_string()).collect();
    tags.push(format!("license:{license}"));
    json!({ "kind": "model", "queried": null, "info": {
        "id": id, "pipeline_tag": "automatic-speech-recognition", "tags": tags,
        "cardData": { "language": langs, "license": license },
        "downloads": 1, "likes": 0, "lastModified": "2026-11-01T00:00:00"
    }})
}

/// Synthetic records added on top of the JSON fixture to exercise licence inheritance.
fn extra_records() -> Vec<Json> {
    let mut out = vec![
        // Own licence permissive, base model non-commercial: must not count as commercial.
        model(
            "example-org/asr-ach-on-nc-base",
            "apache-2.0",
            &["ach"],
            &["base_model:finetune:example-org/asr-ach-nc"],
        ),
        // No-derivatives licence: fine as-is, blocks models derived from it.
        model("example-org/nd-base", "cc-by-nd-4.0", &["luo"], &[]),
        model(
            "example-org/from-nd-base",
            "apache-2.0",
            &["luo"],
            &["base_model:finetune:example-org/nd-base"],
        ),
    ];
    // A ten-model chain; only the last link is non-commercial (depth 9 from chain-0).
    for i in 0..10 {
        let license = if i == 9 { "cc-by-nc-4.0" } else { "mit" };
        let tags: Vec<String> = if i < 9 {
            vec![format!("base_model:finetune:example-org/chain-{}", i + 1)]
        } else {
            vec![]
        };
        let tags: Vec<&str> = tags.iter().map(String::as_str).collect();
        out.push(model(
            &format!("example-org/chain-{i}"),
            license,
            &["eng"],
            &tags,
        ));
    }
    out
}

fn records() -> Vec<Json> {
    let raw: Vec<Json> = serde_json::from_str(
        &std::fs::read_to_string(fixtures().join("hf_api_sample.json")).unwrap(),
    )
    .unwrap();
    raw.iter()
        .chain(extra_records().iter())
        .map(|r| {
            huggingface::normalise(
                r["kind"].as_str().unwrap(),
                &r["info"],
                r["queried"].as_str(),
            )
        })
        .collect()
}

fn write_jsonl(path: &PathBuf, records: &[Json]) {
    let text: Vec<String> = records.iter().map(|r| r.to_string()).collect();
    std::fs::write(path, text.join("\n")).unwrap();
}

/// Build a store the same way `atlas build` does.
fn build_store(name: &str) -> Store {
    let dir = temp_dir(name);
    let jsonl = dir.join("hf.jsonl");
    write_jsonl(&jsonl, &records());
    let store = dir.join("atlas.rl");
    build::build(
        &store,
        fixtures().join("glottolog_mini"),
        Some(jsonl.to_str().unwrap()),
        false,
    )
    .unwrap();
    Store::open(&store, true).unwrap()
}

fn by<'a>(rows: &'a [Row], key: &str, value: &str) -> &'a Row {
    rows.iter()
        .find(|r| r[key] == value)
        .unwrap_or_else(|| panic!("no row with {key} = {value}"))
}

fn gaps(store: &mut Store, max_langs: i64, speech: bool, task: &str) -> Vec<Row> {
    store
        .rows(
            queries::GAPS,
            json!({ "country": "UG", "task": task, "max_langs": max_langs, "speech": speech }),
        )
        .unwrap()
}

#[test]
fn codes() {
    assert_eq!(to_iso3("lg").as_deref(), Some("lug"));
    assert_eq!(to_iso3("language:sw").as_deref(), Some("swh"));
    assert_eq!(to_iso3("en-US").as_deref(), Some("eng"));
    assert_eq!(to_iso3("pytorch"), None);
    assert_eq!(query_tags("lug"), vec!["lg", "lug"]);
    assert!(query_tags("swh").contains(&"swa".to_string()));
}

#[test]
fn license_classes() {
    let apache = classify(Some("apache-2.0"));
    assert_eq!(
        (apache.commercial, apache.family),
        (Some(true), "permissive")
    );
    assert_eq!(classify(Some("cc-by-nc-4.0")).commercial, Some(false));
    let nd = classify(Some("cc-by-nd-4.0"));
    assert_eq!(
        (nd.commercial, nd.derivatives, nd.family),
        (Some(true), Some(false), "no-derivatives")
    );
    let sa = classify(Some("cc-by-sa-4.0"));
    assert_eq!((sa.commercial, sa.family), (Some(true), "copyleft"));
    assert_eq!(classify(Some("gpl-3.0")).family, "copyleft");
    assert_eq!(classify(Some("other")).commercial, None);
    assert_eq!(classify(None).family, "unknown");
}

#[test]
fn coverage_statuses_and_tiers() {
    let mut store = build_store("gaps");
    let g = gaps(&mut store, 100, true, "asr");
    assert_eq!(by(&g, "language", "Ganda")["status"], "COVERED");
    assert_eq!(by(&g, "language", "Ganda")["targeted_models"], 2);
    assert_eq!(by(&g, "language", "Ganda")["targeted_publishers"], 1);
    assert_eq!(by(&g, "language", "Nyankole")["status"], "DATA_ONLY");
    // Lango is only listed by a 120-language model: recorded, but not coverage.
    let lango = by(&g, "language", "Lango (Uganda)");
    assert_eq!(lango["status"], "MULTILINGUAL_ONLY");
    assert_eq!(
        (
            lango["all_models"].clone(),
            lango["targeted_models"].clone()
        ),
        (json!(1), json!(0))
    );
    // Raising the threshold makes the broad model count.
    let loose = gaps(&mut store, 1000, true, "asr");
    assert_eq!(
        by(&loose, "language", "Lango (Uganda)")["status"],
        "COVERED"
    );

    let lug = store
        .rows(
            queries::MODELS,
            json!({ "lang": "lug", "task": "asr", "max_langs": 100 }),
        )
        .unwrap();
    assert_eq!(
        by(&lug, "model", "example-org/massive-asr-120")["kind"],
        "broad"
    );
    assert_eq!(
        by(&lug, "model", "example-org/whisper-small-lug")["kind"],
        "dedicated"
    );
    let luo = store
        .rows(
            queries::MODELS,
            json!({ "lang": "luo", "task": "asr", "max_langs": 100 }),
        )
        .unwrap();
    assert_eq!(
        by(&luo, "model", "example-org/regional-asr-50")["kind"],
        "regional"
    );
    // With a threshold below 10, nothing above it is called dedicated.
    let tight = store
        .rows(
            queries::MODELS,
            json!({ "lang": "lug", "task": "asr", "max_langs": 1 }),
        )
        .unwrap();
    assert_eq!(
        by(&tight, "model", "example-org/whisper-small-lug")["kind"],
        "broad"
    );
}

#[test]
fn inherited_licence_decides_commercial_coverage() {
    let mut store = build_store("inherit");
    let g = gaps(&mut store, 100, true, "asr");
    // Acoli has a non-commercial model and an Apache model built on it: neither is commercial.
    let acoli = by(&g, "language", "Acoli");
    assert_eq!(acoli["targeted_models"], 2);
    assert_eq!(acoli["commercial_clear"], 0);
    assert_eq!(acoli["status"], "NON_COMMERCIAL_ONLY");

    let verdict = |store: &mut Store, id: &str| {
        let rows = store
            .rows(queries::LINEAGE_BASE, json!({ "id": id }))
            .unwrap();
        let stored = store
            .rows(
                "MATCH (m:Model {id: $id}) RETURN m.base_verdict AS v",
                json!({ "id": id }),
            )
            .unwrap();
        let computed = queries::lineage_verdict(&rows);
        if let Some(row) = stored.first() {
            assert_eq!(
                row["v"], computed,
                "stored and computed verdicts differ for {id}"
            );
        }
        computed
    };
    assert_eq!(
        verdict(&mut store, "example-org/whisper-small-lug"),
        "CLEAR"
    );
    assert_eq!(
        verdict(&mut store, "example-org/asr-ach-on-nc-base"),
        "BLOCKED"
    );
    assert_eq!(
        verdict(&mut store, "example-org/tts-lug-derived"),
        "INCOMPLETE"
    );
    assert_eq!(verdict(&mut store, "example-org/nd-base"), "CLEAR");
    assert_eq!(verdict(&mut store, "example-org/from-nd-base"), "BLOCKED");
    assert_eq!(
        verdict(&mut store, "example-org/does-not-exist"),
        "NOT_FOUND"
    );

    // Each verdict names its cause and the link where it occurs.
    let issue = |store: &mut Store, id: &str| {
        let rows = store
            .rows(
                "MATCH (m:Model {id: $id}) RETURN m.chain_issue AS issue, m.chain_issue_at AS at",
                json!({ "id": id }),
            )
            .unwrap();
        (rows[0]["issue"].clone(), rows[0]["at"].clone())
    };
    assert_eq!(
        issue(&mut store, "example-org/asr-ach-on-nc-base"),
        (json!("non-commercial"), json!("example-org/asr-ach-nc"))
    );
    assert_eq!(
        issue(&mut store, "example-org/tts-lug-derived"),
        (json!("unavailable"), json!("example-org/unknown-base"))
    );
    assert_eq!(
        issue(&mut store, "example-org/from-nd-base"),
        (json!("no-derivatives"), json!("example-org/nd-base"))
    );
    assert_eq!(
        issue(&mut store, "example-org/chain-0"),
        (json!("non-commercial"), json!("example-org/chain-9"))
    );
    assert_eq!(
        issue(&mut store, "example-org/whisper-small-lug"),
        (Json::Null, Json::Null)
    );

    // Non-commercial training data is advisory and doesn't block the base chain.
    assert_eq!(
        verdict(&mut store, "example-org/asr-lug-on-nc-data"),
        "CLEAR"
    );
    let data = store
        .rows(
            queries::LINEAGE_DATA,
            json!({ "id": "example-org/asr-lug-on-nc-data" }),
        )
        .unwrap();
    assert_eq!(queries::data_verdict(&data), "NON_COMMERCIAL_DATA");
}

#[test]
fn lineage_has_no_depth_limit() {
    let mut store = build_store("deep");
    let rows = store
        .rows(
            queries::LINEAGE_BASE,
            json!({ "id": "example-org/chain-0" }),
        )
        .unwrap();
    assert_eq!(rows.len(), 10, "each ancestor appears once");
    assert_eq!(by(&rows, "artifact", "example-org/chain-9")["depth"], 9);
    assert_eq!(queries::lineage_verdict(&rows), "BLOCKED");
}

#[test]
fn nearest_and_transfer() {
    let mut store = build_store("transfer");
    let nearest = store
        .rows(
            queries::NEAREST,
            json!({ "lang": "ach", "task": "asr", "k": 50, "max_langs": 100, "commercial": false }),
        )
        .unwrap();
    assert!(
        nearest.iter().all(|r| r["related_language"] != "Acoli"),
        "target excluded"
    );

    let lango = store
        .rows(queries::NEAREST, json!({ "lang": "lang1324", "task": "asr", "k": 50, "max_langs": 100, "commercial": false }))
        .unwrap();
    // Lango -> Lango-Kumam -> Southern Lwoo <- Acoli
    assert_eq!(by(&lango, "related_language", "Acoli")["distance"], 3);

    let params = |commercial: bool| {
        json!({ "country": "UG", "task": "asr", "max_distance": 6, "max_langs": 100,
                "commercial": commercial, "speech": true })
    };
    let any = store.rows(queries::TRANSFER_READY, params(false)).unwrap();
    assert_eq!(
        by(&any, "gap_language", "Lango (Uganda)")["nearest_resourced"],
        "Acoli"
    );
    assert!(any.iter().all(|r| r["gap_language"] != "Acoli"));

    // Commercial mode: Acoli (non-commercial only) becomes a gap, and sources must be CLEAR.
    let commercial = store.rows(queries::TRANSFER_READY, params(true)).unwrap();
    assert_eq!(
        by(&commercial, "gap_language", "Acoli")["nearest_resourced"],
        "Luo (Kenya and Tanzania)"
    );
    assert_eq!(
        by(&commercial, "gap_language", "Lango (Uganda)")["nearest_resourced"],
        "Luo (Kenya and Tanzania)"
    );
    let count = store
        .rows(queries::TRANSFER_GAP_COUNT, params(true))
        .unwrap();
    assert!(count[0]["gaps"].as_i64().unwrap() >= commercial.len() as i64);
}

#[test]
fn sign_languages_left_out_of_speech_tasks() {
    let mut store = build_store("sign");
    let speech = gaps(&mut store, 100, true, "asr");
    assert!(speech
        .iter()
        .all(|r| r["language"] != "Ugandan Sign Language"));
    let text = gaps(&mut store, 100, false, "mt");
    assert!(text
        .iter()
        .any(|r| r["language"] == "Ugandan Sign Language"));
}

#[test]
fn rebuild_replaces_old_facts() {
    let dir = temp_dir("rebuild");
    let store_path = dir.join("atlas.rl");
    let jsonl = dir.join("hf.jsonl");
    let lic = |store_path: &PathBuf| {
        let mut s = Store::open(store_path, true).unwrap();
        s.rows(
            "MATCH (:Model {id: 'example-org/whisper-small-lug'})-[:LICENSED_AS]->(l) RETURN l.id AS id",
            Json::Null,
        )
        .unwrap()
    };

    let mut recs = records();
    write_jsonl(&jsonl, &recs);
    build::build(
        &store_path,
        fixtures().join("glottolog_mini"),
        jsonl.to_str(),
        false,
    )
    .unwrap();
    assert_eq!(lic(&store_path)[0]["id"], "apache-2.0");

    // The licence changes upstream; a rebuild must hold only the new one.
    for r in recs.iter_mut() {
        if r["id"] == "example-org/whisper-small-lug" {
            r["license"] = classify(Some("cc-by-nc-4.0")).to_json();
        }
    }
    write_jsonl(&jsonl, &recs);
    build::build(
        &store_path,
        fixtures().join("glottolog_mini"),
        jsonl.to_str(),
        false,
    )
    .unwrap();
    let after = lic(&store_path);
    assert_eq!(after.len(), 1);
    assert_eq!(after[0]["id"], "cc-by-nc-4.0");
    assert!(!dir.join("atlas.building.rl").exists());
    assert!(store_path.is_file(), "single-file store, not a directory");
}

#[test]
fn store_persists_and_reopens_read_only() {
    let path = temp_dir("persist").join("atlas.rl");
    {
        let mut store = Store::open(&path, false).unwrap();
        store.init_schema().unwrap();
        glottolog::load(&mut store, fixtures().join("glottolog_mini"), false).unwrap();
    }
    let mut ro = Store::open(&path, true).unwrap();
    let rows = ro
        .rows(
            "MATCH (l:Language {iso: 'ach'}) RETURN l.name AS n",
            Json::Null,
        )
        .unwrap();
    assert_eq!(rows[0]["n"], "Acoli");
    assert!(ro.rows("CREATE (:X)", Json::Null).is_err());
}

#[test]
fn json_output_converts_nodes() {
    let mut store = build_store("json");
    let rows = store
        .rows("MATCH (l:Language {iso: 'ach'}) RETURN l", Json::Null)
        .unwrap();
    assert_eq!(rows[0]["l"]["properties"]["name"], "Acoli");
    assert!(rows[0]["l"]["labels"]
        .as_array()
        .unwrap()
        .contains(&json!("Language")));
}
