use std::path::PathBuf;

use atlas::codes::{query_tags, to_iso3};
use atlas::db::{Row, Store};
use atlas::licenses::classify;
use atlas::{glottolog, huggingface, queries};
use serde_json::{json, Value as Json};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn temp_store(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("atlas-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("atlas.rl")
}

fn build() -> Store {
    let mut store = Store::open(temp_store("full"), false).unwrap();
    store.init_schema().unwrap();
    glottolog::load(&mut store, fixtures().join("glottolog_mini"), false).unwrap();
    let raw: Vec<Json> = serde_json::from_str(
        &std::fs::read_to_string(fixtures().join("hf_api_sample.json")).unwrap(),
    )
    .unwrap();
    let records: Vec<Json> = raw
        .iter()
        .map(|r| {
            huggingface::normalise(
                r["kind"].as_str().unwrap(),
                &r["info"],
                r["queried"].as_str(),
            )
        })
        .collect();
    huggingface::load_records(&mut store, &records).unwrap();
    store
}

fn by<'a>(rows: &'a [Row], key: &str, value: &str) -> &'a Row {
    rows.iter()
        .find(|r| r[key] == value)
        .unwrap_or_else(|| panic!("no row with {key} = {value}"))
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
    assert_eq!(classify(Some("apache-2.0")).commercial, Some(true));
    assert_eq!(classify(Some("cc-by-nc-4.0")).commercial, Some(false));
    assert_eq!(classify(Some("other")).commercial, None);
    assert_eq!(classify(None).family, "unknown");
}

#[test]
fn queries_answer_the_four_questions() {
    let mut store = build();

    // Q2: Lango -> Lango-Kumam -> Southern Lwoo <- Acoli
    let nearest = store
        .rows(
            queries::NEAREST,
            json!({ "lang": "lang1324", "task": "asr", "k": 50, "max_langs": 100 }),
        )
        .unwrap();
    assert_eq!(by(&nearest, "related_language", "Acoli")["distance"], 3);

    // Q1
    let gaps = store
        .rows(
            queries::GAPS,
            json!({ "country": "UG", "task": "asr", "max_langs": 100 }),
        )
        .unwrap();
    assert_eq!(by(&gaps, "language", "Ganda")["status"], "COVERED");
    assert_eq!(
        by(&gaps, "language", "Acoli")["status"],
        "NON_COMMERCIAL_ONLY"
    );
    assert_eq!(by(&gaps, "language", "Nyankole")["status"], "DATA_ONLY");
    // Lango is only listed by a 120-language model: recorded, but not coverage.
    let lango = by(&gaps, "language", "Lango (Uganda)");
    assert_eq!(lango["status"], "MULTILINGUAL_ONLY");
    assert_eq!(lango["all_models"], 1);
    assert_eq!(lango["targeted_models"], 0);
    // Ganda: two dedicated models from one publisher.
    let ganda = by(&gaps, "language", "Ganda");
    assert_eq!(ganda["targeted_models"], 2);
    assert_eq!(ganda["targeted_publishers"], 1);
    // Raising the threshold makes the broad model count.
    let loose = store
        .rows(
            queries::GAPS,
            json!({ "country": "UG", "task": "asr", "max_langs": 1000 }),
        )
        .unwrap();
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

    // Q4
    let transfer = store
        .rows(
            queries::TRANSFER_READY,
            json!({ "country": "UG", "task": "asr", "max_distance": 6, "max_langs": 100 }),
        )
        .unwrap();
    assert_eq!(
        by(&transfer, "gap_language", "Lango (Uganda)")["nearest_resourced"],
        "Acoli"
    );
    assert!(transfer.iter().all(|r| r["gap_language"] != "Ganda"));

    // Q3
    for (model, verdict) in [
        ("example-org/whisper-small-lug", "CLEAR"),
        ("example-org/tts-lug-derived", "INCOMPLETE"),
        ("example-org/asr-lug-on-nc-data", "BLOCKED"),
        ("example-org/does-not-exist", "NOT_FOUND"),
    ] {
        let rows = store
            .rows(queries::LINEAGE, json!({ "id": model }))
            .unwrap();
        assert_eq!(queries::lineage_verdict(&rows), verdict, "{model}");
    }

    let stats = store.rows(queries::STATS, Json::Null).unwrap();
    assert_eq!(stats[0]["models"], 7);
    assert_eq!(stats[0]["stubs"], 1);
}

#[test]
fn store_persists_and_reopens_read_only() {
    let path = temp_store("persist");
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
