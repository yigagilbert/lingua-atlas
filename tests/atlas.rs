use std::path::PathBuf;

use atlas::codes::{query_tags, to_iso3};
use atlas::db::{Row, Store};
use atlas::licenses::{classify, classify_declared};
use atlas::{build, evals, glottolog, huggingface, linguameta, queries, training_data};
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

fn dataset(id: &str, license: &str, langs: &[String], task: &str) -> Json {
    json!({ "kind": "dataset", "queried": null, "info": {
        "id": id,
        "tags": [format!("task_categories:{task}"), format!("license:{license}")],
        "cardData": { "language": langs, "license": license },
        "downloads": 1, "likes": 0, "lastModified": "2026-11-01T00:00:00"
    }})
}

/// Language tags of the synthetic 120-language model, plus `extra`.
fn broad_langs(extra: &str) -> Vec<String> {
    let raw: Vec<Json> = serde_json::from_str(
        &std::fs::read_to_string(fixtures().join("hf_api_sample.json")).unwrap(),
    )
    .unwrap();
    let massive = raw
        .iter()
        .find(|r| r["info"]["id"] == "example-org/massive-asr-120")
        .unwrap();
    let mut langs: Vec<String> = massive["info"]["cardData"]["language"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|l| l.as_str().map(String::from))
        .filter(|l| l != "ach" && l != "laj" && l != "lg")
        .collect();
    langs.push(extra.to_string());
    langs
}

/// Synthetic records added on top of the JSON fixture to exercise licence inheritance and
/// data-ready gaps.
fn extra_records() -> Vec<Json> {
    let mut out = vec![
        // Lango: only a non-commercial targeted ASR dataset (not data-ready).
        dataset(
            "example-org/laj-nc-speech",
            "cc-by-nc-4.0",
            &["laj".to_string()],
            "automatic-speech-recognition",
        ),
        // Acoli: a commercial ASR dataset, but broad (not data-ready at the default threshold).
        dataset(
            "example-org/broad-speech-120",
            "cc-by-4.0",
            &broad_langs("ach"),
            "automatic-speech-recognition",
        ),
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
        .map(|r| huggingface::normalise(r["kind"].as_str().unwrap(), &r["info"]))
        .collect()
}

fn write_jsonl(path: &PathBuf, records: &[Json]) {
    let text: Vec<String> = records.iter().map(|r| r.to_string()).collect();
    std::fs::write(path, text.join("\n")).unwrap();
}

/// Build a store the same way `atlas build` does.
fn build_store(name: &str) -> Store {
    build_store_with(name, None).1
}

/// Build with an optional LinguaMeta speaker TSV; also returns the build report.
fn build_store_with(name: &str, speakers: Option<&PathBuf>) -> (build::BuildReport, Store) {
    let dir = temp_dir(name);
    let jsonl = dir.join("hf.jsonl");
    write_jsonl(&jsonl, &records());
    let store = dir.join("atlas.rl");
    let report = build::build(
        &store,
        fixtures().join("glottolog_mini"),
        Some(jsonl.to_str().unwrap()),
        speakers.map(|p| p.to_str().unwrap()),
        None,
        Default::default(),
        false,
    )
    .unwrap();
    (report, Store::open(&store, true).unwrap())
}

/// Extract the real LinguaMeta fixture (CC-BY-SA-4.0) to a TSV, as `extract-linguameta` does.
fn linguameta_tsv(name: &str) -> (linguameta::ExtractReport, PathBuf) {
    let out = temp_dir(name).join("linguameta.tsv");
    let report = linguameta::extract(fixtures().join("linguameta"), &out).unwrap();
    (report, out)
}

fn spoken_in_edges(store: &mut Store) -> Vec<Row> {
    store
        .rows(
            "MATCH (l:Language)-[:SPOKEN_IN]->(c:Country)
             RETURN l.glottocode AS l, c.code AS c ORDER BY l, c",
            Json::Null,
        )
        .unwrap()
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
    // Official Hugging Face IDs that used to count as unknown.
    for id in ["cdla-permissive-2.0", "etalab-2.0", "openmdw-1.1"] {
        assert_eq!(classify(Some(id)).family, "permissive", "{id}");
    }
    assert_eq!(classify(Some("gpl")).family, "copyleft");
    assert_eq!(classify(Some("c-uda")).family, "restricted-use");
    for id in [
        "fair-noncommercial-research-license",
        "apple-amlr",
        "h-research",
    ] {
        assert_eq!(classify(Some(id)).commercial, Some(false), "{id}");
    }
}

#[test]
fn several_declared_licences_count_only_where_they_agree() {
    let facts = |ids: &[&str]| {
        let ids: Vec<String> = ids.iter().map(|i| i.to_string()).collect();
        let l = classify_declared(&ids);
        (l.id, l.commercial, l.derivatives, l.family)
    };
    assert_eq!(
        facts(&["mit"]),
        ("mit".into(), Some(true), Some(true), "permissive")
    );
    assert_eq!(facts(&[]), ("unknown".into(), None, None, "unknown"));
    // Order on the card doesn't matter, and a permissive one can't hide the other.
    for ids in [["cc-by-4.0", "cc-by-nc-4.0"], ["cc-by-nc-4.0", "CC-BY-4.0"]] {
        assert_eq!(
            facts(&ids),
            ("cc-by-4.0 + cc-by-nc-4.0".into(), None, None, "mixed")
        );
    }
    assert_eq!(facts(&["cc0-1.0", "other"]).1, None);
    // No-derivatives next to permissive needs a person too.
    assert_eq!(facts(&["cc-by-4.0", "cc-by-nd-4.0"]).1, None);
    assert_eq!(
        facts(&["cc-by-sa-4.0", "cc-by-4.0"]),
        (
            "cc-by-4.0 + cc-by-sa-4.0".into(),
            Some(true),
            Some(true),
            "mixed"
        )
    );
    assert_eq!(
        facts(&["cc-by-nc-4.0", "cc-by-nc-sa-4.0"]).1,
        Some(false),
        "all non-commercial"
    );
}

/// Disclosure and flags of one model, checking that the stored properties and the ones
/// `lineage` computes agree.
fn data_review(store: &mut Store, id: &str) -> training_data::Review {
    let links = store
        .rows(queries::LINEAGE_DISCLOSURE, json!({ "id": id }))
        .unwrap();
    let data = store
        .rows(queries::LINEAGE_DATA, json!({ "id": id }))
        .unwrap();
    let review = training_data::review(&links, data);
    let stored = store
        .rows(
            "MATCH (m:Model {id: $id}) RETURN m.data_disclosure AS d, m.data_flags AS f",
            json!({ "id": id }),
        )
        .unwrap();
    if let Some(row) = stored.first() {
        assert_eq!(row["d"], json!(review.disclosure), "disclosure of {id}");
        if review.disclosure.is_some() {
            assert_eq!(row["f"], json!(review.flags), "flags of {id}");
        }
    }
    review
}

#[test]
fn training_data_disclosure_and_flags() {
    let data = |id: &str, licenses: Json| {
        json!({ "kind": "dataset", "queried": null, "info": {
            "id": id, "tags": [], "gated": "auto",
            "cardData": { "language": ["lg"], "license": licenses }, "downloads": 1 }})
    };
    let mut recs: Vec<Json> = [
        data("example-org/d-open", json!("cc-by-4.0")),
        data("example-org/d-sa", json!("cc-by-nc-sa-4.0")),
        data("example-org/d-two", json!(["cc-by-4.0", "cc-by-nc-4.0"])),
        data("example-org/d-none", Json::Null),
        model(
            "example-org/t-open",
            "mit",
            &["lg"],
            &["dataset:example-org/d-open"],
        ),
        model(
            "example-org/t-direct",
            "mit",
            &["lg"],
            &["dataset:example-org/d-sa", "dataset:example-org/d-open"],
        ),
        // Declares nothing itself; its base does.
        model(
            "example-org/t-inherits",
            "mit",
            &["lg"],
            &["base_model:finetune:example-org/t-direct"],
        ),
        model("example-org/t-silent", "mit", &["lg"], &[]),
        model(
            "example-org/t-mixed",
            "mit",
            &["lg"],
            &[
                "dataset:example-org/d-two",
                "dataset:example-org/d-none",
                "dataset:example-org/d-gone",
            ],
        ),
        model(
            "example-org/t-local",
            "mit",
            &["lg"],
            &["dataset:datasets/train.jsonl"],
        ),
        model(
            "example-org/t-on-stub",
            "mit",
            &["lg"],
            &[
                "base_model:finetune:example-org/gone",
                "dataset:example-org/d-open",
            ],
        ),
    ]
    .iter()
    .map(|r| huggingface::normalise(r["kind"].as_str().unwrap(), &r["info"]))
    .collect();
    // A record from a snapshot that kept only the first licence.
    let mut old = recs[2].clone();
    old["id"] = json!("example-org/d-old");
    old["license"] = json!({ "id": "cc-by-4.0" });
    old.as_object_mut().unwrap().remove("declared_licenses");
    recs.push(old);

    let dir = temp_dir("training-data");
    let jsonl = dir.join("hf.jsonl");
    write_jsonl(&jsonl, &recs);
    let path = dir.join("atlas.rl");
    build::build(
        &path,
        fixtures().join("glottolog_mini"),
        Some(jsonl.to_str().unwrap()),
        None,
        None,
        Default::default(),
        false,
    )
    .unwrap();
    let mut store = Store::open(&path, true).unwrap();
    let mut check = |id: &str, disclosure: Option<&str>, flags: &[&str]| {
        let r = data_review(&mut store, &format!("example-org/{id}"));
        assert_eq!(r.disclosure, disclosure, "{id}");
        assert_eq!(r.flags, flags, "{id}");
        r
    };
    check("t-open", Some("every_link_declares"), &[]);
    let nc_sa = ["non_commercial_data", "share_alike_data"];
    let direct = check("t-direct", Some("every_link_declares"), &nc_sa);
    assert_eq!(
        by(&direct.datasets, "artifact", "example-org/d-sa")["depth"],
        1
    );
    let inherited = check(
        "t-inherits",
        Some("some_links_declare"),
        &[
            "non_commercial_data",
            "share_alike_data",
            "undisclosed_data",
        ],
    );
    let row = by(&inherited.datasets, "artifact", "example-org/d-sa");
    assert_eq!(row["depth"], 2);
    assert_eq!(row["declared_by"], "example-org/t-direct");
    assert_eq!(row["gated"], "auto");
    assert_eq!(inherited.undisclosed_links, ["example-org/t-inherits"]);
    check("t-silent", Some("none_declared"), &["undisclosed_data"]);
    let mixed = check(
        "t-mixed",
        Some("every_link_declares"),
        &[
            "non_commercial_data",
            "unknown_licence",
            "dataset_unavailable",
        ],
    );
    assert_eq!(
        mixed.counts,
        [
            ("non_commercial_data", 1),
            ("unknown_licence", 1),
            ("dataset_unavailable", 1)
        ]
    );
    // A local file isn't an identifiable dataset.
    check("t-local", Some("none_declared"), &["undisclosed_data"]);
    check(
        "t-on-stub",
        Some("some_links_declare"),
        &["undisclosed_data"],
    );
    // Nothing is claimed about a model whose card was never seen, or that doesn't exist.
    check("gone", None, &[]);
    check("does-not-exist", None, &[]);

    let rows = store
        .rows(
            "MATCH (d:Dataset)-[:LICENSED_AS]->(l:License)
             WHERE d.id IN ['example-org/d-two', 'example-org/d-old']
             RETURN d.id AS id, l.id AS license, l.commercial AS commercial,
                    d.declared_licenses AS declared ORDER BY id",
            Json::Null,
        )
        .unwrap();
    assert_eq!(rows.len(), 2, "one LICENSED_AS edge each");
    assert_eq!(rows[0]["license"], "cc-by-4.0");
    assert_eq!(rows[0]["declared"], Json::Null, "not claimed for old data");
    assert_eq!(rows[1]["license"], "cc-by-4.0 + cc-by-nc-4.0");
    assert_eq!(rows[1]["commercial"], Json::Null);
    assert_eq!(rows[1]["declared"], json!(["cc-by-4.0", "cc-by-nc-4.0"]));
    // Training data never changes the base-chain verdict.
    let verdicts = store
        .rows(
            "MATCH (m:Model) WHERE m.id IN ['example-org/t-direct', 'example-org/t-mixed',
                                            'example-org/t-silent']
             RETURN DISTINCT m.base_verdict AS v",
            Json::Null,
        )
        .unwrap();
    assert_eq!(verdicts.len(), 1);
    assert_eq!(verdicts[0]["v"], "CLEAR");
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
    let review = data_review(&mut store, "example-org/asr-lug-on-nc-data");
    assert!(review.flags.contains(&"non_commercial_data"));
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
        None,
        None,
        Default::default(),
        false,
    )
    .unwrap();
    assert_eq!(lic(&store_path)[0]["id"], "apache-2.0");

    // The licence changes upstream; a rebuild must hold only the new one.
    for r in recs.iter_mut() {
        if r["id"] == "example-org/whisper-small-lug" {
            r["license"] = classify(Some("cc-by-nc-4.0")).to_json();
            r["declared_licenses"] = json!(["cc-by-nc-4.0"]);
        }
    }
    write_jsonl(&jsonl, &recs);
    build::build(
        &store_path,
        fixtures().join("glottolog_mini"),
        jsonl.to_str(),
        None,
        None,
        Default::default(),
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

#[test]
fn description_level_from_glottolog_med() {
    let mut store = build_store("med");
    let g = gaps(&mut store, 100, true, "asr");
    assert_eq!(
        by(&g, "language", "Nyankole")["description_level"],
        "grammar"
    );
    assert_eq!(
        by(&g, "language", "Ganda")["description_level"],
        "long_grammar"
    );
}

#[test]
fn linguameta_extract_is_sorted_and_skips_languages_without_figures() {
    let (report, tsv) = linguameta_tsv("lm-extract");
    // swh.json has no figures at all; the other six are written.
    assert_eq!((report.files, report.languages), (7, 6));
    assert_eq!(report.without_figures, 1);
    let text = std::fs::read_to_string(&tsv).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[0],
        "bcp_47\tglottocode\tiso_639_3\ttotal_population\tcountry\tspeakers"
    );
    assert!(lines.contains(&"lg\tgand1255\tlug\t5600000\tug\t5600000"));
    // Swahili macrolanguage: Latin and Arabic script rows for TZ collapse to one.
    assert_eq!(lines.iter().filter(|l| l.starts_with("sw\t")).count(), 4);
    let mut sorted = lines[1..].to_vec();
    sorted.sort();
    assert_eq!(sorted, lines[1..].to_vec());
    let (_, again) = linguameta_tsv("lm-extract-2");
    assert_eq!(text, std::fs::read_to_string(again).unwrap());
}

#[test]
fn speakers_on_languages_and_existing_edges_only() {
    let (_, tsv) = linguameta_tsv("lm-load-tsv");
    let (report, mut store) = build_store_with("lm-load", Some(&tsv));
    let s = report.speakers.unwrap();
    // ach, laj, lg, luo, nyn by glottocode; the Swahili macrolanguage (swa, no glottocode)
    // matches no Glottolog language.
    assert_eq!(
        (
            s.entries,
            s.matched_by_glottocode,
            s.matched_by_iso,
            s.unmatched
        ),
        (6, 5, 0, 1)
    );
    assert_eq!(s.examples["unmatched"], vec!["sw"]);

    let lang = |store: &mut Store, g: &str| {
        store
            .rows(
                "MATCH (l:Language {glottocode: $g})
                 RETURN l.speakers_total AS total, l.speakers_source AS source",
                json!({ "g": g }),
            )
            .unwrap()
            .remove(0)
    };
    let ganda = lang(&mut store, "gand1255");
    assert_eq!(
        (ganda["total"].clone(), ganda["source"].clone()),
        (json!(5600000), json!("LinguaMeta"))
    );
    assert!(lang(&mut store, "swah1253")["total"].is_null());

    let edge = |store: &mut Store, g: &str, c: &str| {
        store
            .rows(
                "MATCH (:Language {glottocode: $g})-[s:SPOKEN_IN]->(:Country {code: $c})
                 RETURN s.speakers AS n",
                json!({ "g": g, "c": c }),
            )
            .unwrap()
            .remove(0)["n"]
            .clone()
    };
    assert_eq!(edge(&mut store, "luok1236", "KE"), json!(5200000));
    assert!(
        edge(&mut store, "luok1236", "TZ").is_null(),
        "no TZ figure in LinguaMeta"
    );
    assert_eq!(edge(&mut store, "acol1236", "UG"), json!(1600000));

    // Glottolog stays the denominator: same SPOKEN_IN edges with and without speakers.
    let (_, mut plain) = build_store_with("lm-plain", None);
    assert_eq!(spoken_in_edges(&mut store), spoken_in_edges(&mut plain));

    let g = gaps(&mut store, 100, true, "asr");
    let ganda = by(&g, "language", "Ganda");
    assert_eq!(ganda["speakers_in_country"], 5600000);
    assert_eq!(ganda["speakers_total"], 5600000);
    assert!(by(&g, "language", "Swahili")["speakers_in_country"].is_null());
}

#[test]
fn summary_speaker_sums_skip_missing_figures() {
    let (_, tsv) = linguameta_tsv("lm-summary-tsv");
    let (_, mut store) = build_store_with("lm-summary", Some(&tsv));
    let rows = queries::summary(
        &mut store,
        &["UG".to_string(), "TZ".to_string()],
        &[100],
        "asr",
    )
    .unwrap();
    let ug = &rows[0];
    // UG (sign language excluded): Acoli, Lango, Ganda, Nyankole have figures; Swahili doesn't.
    assert_eq!(ug["languages"], 5);
    assert_eq!(ug["with_speaker_figure"], 4);
    // COVERED is Ganda (5.6M) and Swahili (no figure): Swahili adds nothing, and its
    // LinguaMeta total isn't substituted.
    assert_eq!(ug["covered"], 2);
    assert_eq!(ug["covered_speakers"], 5600000);
    assert_eq!(ug["data_only_speakers"], 2700000);
    assert_eq!(ug["non_commercial_only_speakers"], 1600000);
    assert_eq!(ug["multilingual_only_speakers"], 1600000);
    assert_eq!(ug["ready"], 1);
    assert_eq!(ug["ready_speakers"], 2700000);
    // TZ: Luo, Nyankole and Swahili have Glottolog edges but no TZ figure.
    let tz = &rows[1];
    assert_eq!(tz["with_speaker_figure"], 0);
    assert_eq!(tz["covered_speakers"], 0);
}

#[test]
fn linguameta_matching_glottocode_first_then_iso() {
    // Synthetic entries (not LinguaMeta data) to exercise every matching branch.
    let dir = temp_dir("lm-match");
    let tsv = dir.join("speakers.tsv");
    std::fs::write(
        &tsv,
        [
            "bcp_47\tglottocode\tiso_639_3\ttotal_population\tcountry\tspeakers",
            // Glottocode says Acoli, ISO says Lango: glottocode wins.
            "x1\tacol1236\tlaj\t10\tug\t10",
            // No glottocode: ISO fallback to Luo; Luo has no UG edge in Glottolog.
            "x2\t\tluo\t20\tke\t20",
            "x2\t\tluo\t20\tug\t5",
            // Unknown glottocode: ISO fallback to Nyankole.
            "x3\tzzzz9999\tnyn\t30\tug\t30",
            // ISO matches Acoli, which already has a glottocode match: left out.
            "x4\t\tach\t40\tug\t40",
            // Two glottocode matches for Ganda: both left out.
            "x5\tgand1255\t\t50\tug\t50",
            "x6\tgand1255\t\t60\tug\t60",
            // Matches nothing.
            "x7\t\tqqq\t70\t\t",
        ]
        .join("\n"),
    )
    .unwrap();
    let (report, mut store) = build_store_with("lm-match-store", Some(&tsv));
    let s = report.speakers.unwrap();
    assert_eq!(s.matched_by_glottocode, 1);
    assert_eq!(s.matched_by_iso, 2);
    assert_eq!(s.code_disagreements, 1);
    assert_eq!(s.superseded_by_glottocode, 1);
    assert_eq!(s.conflicting, 2);
    assert_eq!(s.unmatched, 1);
    assert_eq!(s.country_figures_without_edge, 1);

    let totals: Vec<Row> = store
        .rows(
            "MATCH (l:Language) WHERE l.speakers_total IS NOT NULL
             RETURN l.glottocode AS g, l.speakers_total AS n ORDER BY g",
            Json::Null,
        )
        .unwrap();
    assert_eq!(
        totals,
        vec![
            json!({ "g": "acol1236", "n": 10 })
                .as_object()
                .unwrap()
                .clone(),
            json!({ "g": "luok1236", "n": 20 })
                .as_object()
                .unwrap()
                .clone(),
            json!({ "g": "nyan1307", "n": 30 })
                .as_object()
                .unwrap()
                .clone(),
        ]
    );
    let luo_ug = store
        .rows(
            "MATCH (:Language {glottocode: 'luok1236'})-[r:SPOKEN_IN]->(:Country {code: 'UG'})
             RETURN count(r) AS n",
            Json::Null,
        )
        .unwrap();
    assert_eq!(
        luo_ug[0]["n"], 0,
        "no SPOKEN_IN edge created from LinguaMeta"
    );
}

#[test]
fn data_ready_gaps() {
    let mut store = build_store("ready");
    let ready = |store: &mut Store, max_langs: i64| {
        store
            .rows(
                queries::DATA_READY,
                json!({ "country": "UG", "task": "asr", "max_langs": max_langs, "speech": true }),
            )
            .unwrap()
    };
    let rows = ready(&mut store, 100);
    let names: Vec<&str> = rows.iter().filter_map(|r| r["language"].as_str()).collect();
    // Nyankole: commercial targeted dataset, no models.
    // Lango: only a non-commercial dataset. Ganda: has a CLEAR model. Acoli: only a broad
    // commercial dataset.
    assert_eq!(names, vec!["Nyankole"]);
    let nyn = &rows[0];
    assert_eq!(nyn["status"], "DATA_ONLY");
    assert_eq!(nyn["commercial_datasets"], 1);
    assert_eq!(nyn["example_datasets"], json!(["example-org/nyn-speech"]));
    assert_eq!(nyn["other_datasets"], 0);
    assert_eq!(nyn["description_level"], "grammar");

    let size = |store: &mut Store, label: &str, id: &str| {
        store
            .rows(
                &format!("MATCH (a:{label} {{id: $id}}) RETURN a.language_count AS n"),
                json!({ "id": id }),
            )
            .unwrap()[0]["n"]
            .as_i64()
            .unwrap()
    };
    let dataset_size = size(&mut store, "Dataset", "example-org/broad-speech-120");
    let model_size = size(&mut store, "Model", "example-org/massive-asr-120");
    assert!(dataset_size > 100, "fixture dataset must be broad");
    assert!(dataset_size < model_size);

    // At a threshold that admits the broad dataset but not the 120-language model, the
    // dataset counts and Acoli becomes data-ready.
    let loose = ready(&mut store, dataset_size);
    let acoli = by(&loose, "language", "Acoli");
    assert_eq!(
        acoli["example_datasets"],
        json!(["example-org/broad-speech-120"])
    );
    // The status matches gaps at the same threshold.
    let g = gaps(&mut store, dataset_size, true, "asr");
    for r in &loose {
        let lang = r["language"].as_str().unwrap();
        assert_eq!(r["status"], by(&g, "language", lang)["status"], "{lang}");
    }
}

/// Records for the evaluation tests: the usual fixture plus a second dedicated Luganda
/// model, a Luganda-English model, an English-only speech dataset (a LibriSpeech stand-in)
/// and a three-language speech dataset (a FLEURS stand-in).
fn eval_records() -> Vec<Json> {
    let extra = [
        model(
            "example-org/asr-lug-dataset-eval",
            "apache-2.0",
            &["lg"],
            &[],
        ),
        model("example-org/asr-lug-eng", "apache-2.0", &["lg", "en"], &[]),
        dataset(
            "example-org/multi-speech",
            "cc-by-4.0",
            &["lg".to_string(), "en".to_string(), "sw".to_string()],
            "automatic-speech-recognition",
        ),
        dataset(
            "example-org/eng-read-speech",
            "cc-by-4.0",
            &["en".to_string()],
            "automatic-speech-recognition",
        ),
    ];
    let mut out = records();
    out.extend(
        extra
            .iter()
            .map(|r| huggingface::normalise(r["kind"].as_str().unwrap(), &r["info"])),
    );
    out
}

/// Build from `eval_records()`, with and without the synthetic model-card results
/// (tests/fixtures/model_index_sample.json). Returns the build report, the store with
/// results, the store without, and the number of result lines and skipped entries.
fn build_stores_with_evals(name: &str) -> (build::BuildReport, Store, Store, usize, usize) {
    let dir = temp_dir(name);
    let jsonl = dir.join("hf.jsonl");
    write_jsonl(&jsonl, &eval_records());
    let sample: Json = serde_json::from_str(
        &std::fs::read_to_string(fixtures().join("model_index_sample.json")).unwrap(),
    )
    .unwrap();
    let (mut lines, mut skipped) = (Vec::new(), 0);
    for (model, index) in sample.as_object().unwrap() {
        if model.starts_with('_') {
            continue;
        }
        let (recs, skips) = evals::normalise(model, index);
        lines.extend(recs);
        skipped += skips.values().sum::<usize>();
    }
    let n = lines.len();
    let evals_path = dir.join("evals.jsonl");
    write_jsonl(&evals_path, &lines);
    let build_at = |file: &str, evals: Option<&str>| {
        let store = dir.join(file);
        let report = build::build(
            &store,
            fixtures().join("glottolog_mini"),
            Some(jsonl.to_str().unwrap()),
            None,
            evals,
            Default::default(),
            false,
        )
        .unwrap();
        (report, Store::open(&store, true).unwrap())
    };
    let (report, with) = build_at("atlas.rl", Some(evals_path.to_str().unwrap()));
    let (_, without) = build_at("plain.rl", None);
    (report, with, without, n, skipped)
}

#[test]
fn model_card_evaluations() {
    let (report, mut store, mut plain, lines, skipped) = build_stores_with_evals("evals");
    // The "n/a" value is skipped and counted; the rest load.
    assert_eq!(skipped, 1);
    assert_eq!(lines, 11);
    assert_eq!(report.evals.unwrap().results, 11);

    let reports = store
        .rows(
            "MATCH (m:Model)-[r:REPORTS]->(d:Dataset)
             RETURN m.id AS model, d.id AS dataset, d.stub AS stub, d.url AS url,
                    r.metric AS metric, r.value AS value, r.scale AS scale,
                    r.value_fraction AS fraction, r.language_iso AS iso, r.split AS split,
                    r.training_split AS training, r.source AS source
             ORDER BY model, dataset, metric, value",
            Json::Null,
        )
        .unwrap();
    let find = |model: &str, dataset: &str, metric: &str| {
        reports
            .iter()
            .find(|r| r["model"] == model && r["dataset"] == dataset && r["metric"] == metric)
            .unwrap_or_else(|| panic!("{model} {dataset} {metric}"))
            .clone()
    };
    // WER on a config that names the language: matched to an existing dataset, lug.
    let wer = find(
        "example-org/whisper-small-lug",
        "example-org/lug-speech",
        "wer",
    );
    assert_eq!(wer["iso"], "lug");
    assert_eq!(wer["stub"], false);
    assert_eq!(wer["source"], "model-card");
    // 0.305 could be a fraction or 0.305 %: scale unknown, not rescaled.
    assert_eq!(wer["scale"], "unknown");
    assert_eq!(wer["fraction"], Json::Null);
    assert_eq!(wer["value"], 0.305);
    // "9.8%" is provably percent: kept as 9.8, fraction 0.098.
    let cer = find(
        "example-org/whisper-small-lug",
        "example-org/lug-speech",
        "cer",
    );
    assert_eq!(cer["scale"], "percent");
    assert_eq!(cer["value"], 9.8);
    assert!((cer["fraction"].as_f64().unwrap() - 0.098).abs() < 1e-12);
    // A dataset name that isn't a repo ID becomes a stub named as given, with no URL.
    let local = find(
        "example-org/asr-lug-on-nc-data",
        "Kampala held-out recordings",
        "wer",
    );
    assert_eq!(local["stub"], true);
    assert_eq!(local["url"], Json::Null);
    assert_eq!(local["iso"], Json::Null);
    // A repo-shaped ID not in the store becomes a stub with a URL.
    let mixed = find(
        "example-org/whisper-small-lug",
        "example-org/mixed-eval",
        "wer",
    );
    assert_eq!(mixed["stub"], true);
    assert_eq!(
        mixed["url"],
        "https://huggingface.co/datasets/example-org/mixed-eval"
    );
    // A packed "config: en, split: test" names English.
    let packed = reports
        .iter()
        .find(|r| r["model"] == "example-org/asr-lug-on-nc-data" && r["value"] == 8.0)
        .unwrap();
    assert_eq!(packed["iso"], "eng");
    let train = reports
        .iter()
        .find(|r| r["model"] == "example-org/asr-lug-on-nc-data" && r["value"] == 12.0)
        .unwrap();
    assert_eq!(train["training"], true);

    // evaluated_clear for Luganda counts:
    // - whisper-small-lug: config lg on a test split;
    // - asr-lug-dataset-eval: no config, on a three-language dataset, but Luganda is the only
    //   language the model and the dataset share.
    // It doesn't count asr-lug-eng, whose only result has no config on that dataset: the
    // model and the dataset share Luganda and English, so the language is ambiguous.
    // It doesn't count asr-lug-on-nc-data, whose results are a training split on a lug
    // dataset, a stub with no language, an English-only dataset (no config) and a config
    // naming English; nor the BLOCKED Acoli model.
    let rows = gaps(&mut store, 100, true, "asr");
    let lug = by(&rows, "iso", "lug");
    assert_eq!(lug["status"], "COVERED");
    assert_eq!(lug["evaluated_clear"], 2);
    assert_eq!(by(&rows, "iso", "ach")["evaluated_clear"], 0);
    // English: whisper-small-lug covers it, but none of its results is about English.
    assert!(rows
        .iter()
        .all(|r| r["iso"] != "eng" || r["evaluated_clear"] == 0));

    let summary = queries::summary(&mut store, &["UG".to_string()], &[100], "asr").unwrap();
    let covered_evaluated = rows
        .iter()
        .filter(|r| r["status"] == "COVERED" && r["evaluated_clear"].as_i64().unwrap() > 0)
        .count();
    assert_eq!(summary[0]["covered_evaluated"], json!(covered_evaluated));
    assert!(covered_evaluated >= 1);

    // `evals` for Luganda.
    let ev = store
        .rows(
            queries::EVALS,
            json!({ "lang": "lug", "task": "asr", "max_langs": 100 }),
        )
        .unwrap();
    let row = |model: &str, value: f64| {
        ev.iter()
            .find(|r| r["model"] == model && r["value"] == value)
            .unwrap_or_else(|| panic!("{model} {value}"))
            .clone()
    };
    let by_config = row("example-org/whisper-small-lug", 0.305);
    assert_eq!(by_config["attributed_by"], "config");
    assert_eq!(by_config["counts"], true);
    let by_dataset = row("example-org/asr-lug-dataset-eval", 31.0);
    assert_eq!(by_dataset["attributed_by"], "dataset covers language");
    assert_eq!(by_dataset["counts"], true);
    // The same no-config result from models covering two of the dataset's languages.
    for (model, value) in [
        ("example-org/asr-lug-eng", 27.0),
        ("example-org/whisper-small-lug", 22.0),
    ] {
        let ambiguous = row(model, value);
        assert_eq!(ambiguous["attributed_by"], "language ambiguous", "{model}");
        assert_eq!(ambiguous["counts"], false, "{model}");
    }
    // ...and for English, the other shared language, it doesn't count either.
    let eng = store
        .rows(
            queries::EVALS,
            json!({ "lang": "eng", "task": "asr", "max_langs": 100 }),
        )
        .unwrap();
    let eng_ambiguous = eng
        .iter()
        .find(|r| r["model"] == "example-org/asr-lug-eng")
        .unwrap();
    assert_eq!(eng_ambiguous["attributed_by"], "language ambiguous");
    assert_eq!(eng_ambiguous["counts"], false);
    // Training split: kept, flagged, not counted.
    let train = row("example-org/asr-lug-on-nc-data", 12.0);
    assert_eq!(train["training_split"], true);
    assert_eq!(train["attributed_by"], "dataset covers language");
    assert_eq!(train["counts"], false);
    // No config, English-only dataset (the LibriSpeech case): shown, language unknown.
    let english = row("example-org/asr-lug-on-nc-data", 6.0);
    assert_eq!(english["attributed_by"], "language unknown");
    assert_eq!(english["counts"], false);
    let stub = row("example-org/asr-lug-on-nc-data", 41.2);
    assert_eq!(stub["attributed_by"], "language unknown");
    assert_eq!(stub["counts"], false);
    // A config naming another language (the "config: hi" case): not a Luganda result.
    assert!(ev.iter().all(|r| r["value"] != 8.0));
    // Scales aren't mixed: on lug-speech WER, percent rows come first and the lowest is
    // picked per scale.
    let lug_wer: Vec<&Row> = ev
        .iter()
        .filter(|r| r["dataset"] == "example-org/lug-speech" && r["metric"] == "wer")
        .collect();
    let scales: Vec<&str> = lug_wer
        .iter()
        .map(|r| r["scale"].as_str().unwrap())
        .collect();
    assert_eq!(scales, ["percent", "unknown"]);
    assert_eq!(lug_wer[0]["value"], 12.0);
    assert_eq!(lug_wer[0]["lowest_in_group"], true);
    assert_eq!(lug_wer[1]["lowest_in_group"], true);
    // Within one dataset, metric and scale, rows run lowest first.
    let multi: Vec<f64> = ev
        .iter()
        .filter(|r| r["dataset"] == "example-org/multi-speech")
        .map(|r| r["value"].as_f64().unwrap())
        .collect();
    assert_eq!(multi, [22.0, 27.0, 31.0]);
    let lowest: Vec<&Json> = ev
        .iter()
        .filter(|r| r["dataset"] == "example-org/multi-speech")
        .map(|r| &r["lowest_in_group"])
        .collect();
    assert_eq!(lowest, [&json!(true), &json!(false), &json!(false)]);
    assert!(ev.iter().all(|r| r["scale"].is_string()));

    let blocked = store
        .rows(
            queries::EVALS,
            json!({ "lang": "ach", "task": "asr", "max_langs": 100 }),
        )
        .unwrap();
    assert!(blocked
        .iter()
        .any(|r| r["base_verdict"] == "BLOCKED" && r["counts"] == false));

    // Results don't change any existing status or count.
    let before = gaps(&mut plain, 100, true, "asr");
    assert_eq!(before.len(), rows.len());
    for (a, b) in before.iter().zip(&rows) {
        for (k, v) in a {
            if k != "evaluated_clear" {
                assert_eq!(&b[k], v, "{k}");
            }
        }
    }
}

#[test]
fn digest_ignores_file_layout() {
    let (_, mut with, mut without, _, _) = build_stores_with_evals("digest-a");
    let (_, mut again, _, _, _) = build_stores_with_evals("digest-b");
    let a = atlas::digest::digest(&mut with).unwrap();
    let b = atlas::digest::digest(&mut again).unwrap();
    assert_eq!(a.sha256, b.sha256);
    assert_eq!((a.nodes, a.relationships), (b.nodes, b.relationships));
    // Different content, different digest.
    let c = atlas::digest::digest(&mut without).unwrap();
    assert_ne!(a.sha256, c.sha256);
    assert_eq!(a.relationships - c.relationships, 11);
}

#[test]
fn evals_need_hf() {
    let dir = temp_dir("evals-no-hf");
    let err = build::build(
        dir.join("atlas.rl"),
        fixtures().join("glottolog_mini"),
        None,
        None,
        Some("nothing.jsonl"),
        Default::default(),
        false,
    );
    assert!(err.is_err());
}

fn caveats_tsv(dir: &std::path::Path, rows: &[(&str, &str)]) -> PathBuf {
    let path = dir.join("caveats.tsv");
    let mut text = format!("{}\n", atlas::caveats::HEADER);
    for (id, code) in rows {
        text.push_str(&format!(
            "{id}\t{code}\tA note.\thttps://example.org/source\t2026-12-03\n"
        ));
    }
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn dataset_caveats() {
    let dir = temp_dir("caveats");
    let jsonl = dir.join("hf.jsonl");
    write_jsonl(&jsonl, &records());
    let store_path = dir.join("atlas.rl");
    let build_with = |caveats: &PathBuf| {
        build::build(
            &store_path,
            fixtures().join("glottolog_mini"),
            Some(jsonl.to_str().unwrap()),
            None,
            None,
            atlas::caveats::Files {
                datasets: Some(caveats.to_str().unwrap()),
                languages: None,
            },
            false,
        )
    };
    // Nyankole's only commercial targeted dataset gets a caveat; a second caveat goes on a
    // dataset that isn't commercial-and-targeted for any data-ready language.
    let tsv = caveats_tsv(
        &dir,
        &[
            ("example-org/nyn-speech", "rehosted_restricted"),
            ("example-org/laj-text", "not_training_data"),
        ],
    );
    let report = build_with(&tsv).unwrap();
    let c = report.caveats.unwrap();
    assert_eq!((c.rows, c.matched), (2, 2));

    let mut store = Store::open(&store_path, true).unwrap();
    let flagged = store
        .rows(
            "MATCH (d:Dataset) WHERE d.caveat IS NOT NULL
             RETURN d.id AS id, d.caveat AS caveat, d.caveat_note AS note,
                    d.caveat_source AS source ORDER BY id",
            Json::Null,
        )
        .unwrap();
    assert_eq!(
        flagged
            .iter()
            .map(|r| (r["id"].as_str().unwrap(), r["caveat"].as_str().unwrap()))
            .collect::<Vec<_>>(),
        [
            ("example-org/laj-text", "not_training_data"),
            ("example-org/nyn-speech", "rehosted_restricted"),
        ]
    );
    assert_eq!(flagged[0]["note"], "A note.");
    assert_eq!(flagged[0]["source"], "https://example.org/source");

    // Readiness is unchanged; the caveat is listed and the language isn't verified.
    let ready = store
        .rows(
            queries::DATA_READY,
            json!({ "country": "UG", "task": "asr", "max_langs": 100, "speech": true }),
        )
        .unwrap();
    let nyn = by(&ready, "language", "Nyankole");
    assert_eq!(nyn["commercial_datasets"], 1);
    assert_eq!(
        nyn["dataset_caveats"],
        json!(["example-org/nyn-speech: rehosted_restricted"])
    );
    assert_eq!(nyn["verified_commercial_datasets"], 0);
    let summary = queries::summary(&mut store, &["UG".to_string()], &[100], "asr").unwrap();
    assert_eq!(summary[0]["ready"], 1);
    assert_eq!(summary[0]["ready_verified"], 0);
    drop(store);

    // Without caveats the same language is verified.
    let empty = caveats_tsv(&dir, &[]);
    build_with(&empty).unwrap();
    let mut store = Store::open(&store_path, true).unwrap();
    let summary = queries::summary(&mut store, &["UG".to_string()], &[100], "asr").unwrap();
    assert_eq!(summary[0]["ready"], 1);
    assert_eq!(summary[0]["ready_verified"], 1);
    drop(store);

    // A row that matches nothing fails the build and leaves the previous store in place.
    let stale = caveats_tsv(
        &dir,
        &[
            ("example-org/nyn-speech", "rehosted_restricted"),
            ("example-org/no-such-dataset", "not_training_data"),
        ],
    );
    let err = build_with(&stale).unwrap_err();
    assert!(format!("{err:#}").contains("example-org/no-such-dataset"));
    let mut store = Store::open(&store_path, true).unwrap();
    let still = store
        .rows(
            "MATCH (d:Dataset) WHERE d.caveat IS NOT NULL RETURN count(d) AS n",
            Json::Null,
        )
        .unwrap();
    assert_eq!(still[0]["n"], 0, "the earlier caveat-free store is kept");

    // Unknown codes are rejected when reading.
    let bad = caveats_tsv(&dir, &[("example-org/nyn-speech", "dubious")]);
    assert!(atlas::caveats::read(&bad).is_err());
}

#[test]
fn language_caveats() {
    let dir = temp_dir("language-caveats");
    let jsonl = dir.join("hf.jsonl");
    // One commercial corpus for two languages and two tasks; only Lango has no speech.
    let mut recs = records();
    let mut info = dataset(
        "example-org/two-language-corpus",
        "cc-by-4.0",
        &["laj".to_string(), "nyn".to_string()],
        "automatic-speech-recognition",
    )["info"]
        .clone();
    info["tags"]
        .as_array_mut()
        .unwrap()
        .push(json!("task_categories:translation"));
    recs.push(huggingface::normalise("dataset", &info));
    write_jsonl(&jsonl, &recs);
    let store_path = dir.join("atlas.rl");
    let tsv = |rows: &[(&str, &str, &str, &str)]| {
        let path = dir.join("language_caveats.tsv");
        let mut text = format!("{}\n", atlas::caveats::LANGUAGE_HEADER);
        for (id, iso, tasks, code) in rows {
            text.push_str(&format!(
                "{id}\t{iso}\t{tasks}\t{code}\tA note.\thttps://example.org/s\t2026-12-23\n"
            ));
        }
        std::fs::write(&path, text).unwrap();
        path
    };
    let build_with = |path: &PathBuf| {
        build::build(
            &store_path,
            fixtures().join("glottolog_mini"),
            Some(jsonl.to_str().unwrap()),
            None,
            None,
            atlas::caveats::Files {
                datasets: None,
                languages: Some(path.to_str().unwrap()),
            },
            false,
        )
    };
    let id = "example-org/two-language-corpus";
    let ready = |store: &mut Store, task: &str| {
        store
            .rows(
                queries::DATA_READY,
                json!({ "country": "UG", "task": task, "max_langs": 100, "speech": true }),
            )
            .unwrap()
    };

    build_with(&tsv(&[])).unwrap();
    let mut store = Store::open(&store_path, true).unwrap();
    let before = ready(&mut store, "asr");
    let plain_digest = atlas::digest::digest(&mut store).unwrap().sha256;
    assert_eq!(
        by(&before, "language", "Lango (Uganda)")["verified_commercial_datasets"],
        1
    );
    drop(store);

    let report = build_with(&tsv(&[(id, "laj", "asr, tts", "text_only")]));
    assert!(report.is_err(), "the corpus has no tts link");
    let report = build_with(&tsv(&[(id, "laj", "asr", "text_only")])).unwrap();
    let c = report.language_caveats.unwrap();
    assert_eq!((c.rows, c.matched), (1, 1));
    let mut store = Store::open(&store_path, true).unwrap();
    assert_ne!(
        atlas::digest::digest(&mut store).unwrap().sha256,
        plain_digest,
        "the digest covers language caveats"
    );
    let after = ready(&mut store, "asr");
    assert_eq!(
        before.len(),
        after.len(),
        "a caveat never changes readiness"
    );
    // Lango's only commercial dataset is caveated for speech recognition...
    let lango = by(&after, "language", "Lango (Uganda)");
    assert_eq!(lango["commercial_datasets"], 1);
    assert_eq!(lango["verified_commercial_datasets"], 0);
    assert_eq!(
        lango["dataset_caveats"],
        json!([format!("{id}: text_only")])
    );
    // ...but not for translation, and the corpus's other language is untouched.
    let mt = ready(&mut store, "mt");
    let lango_mt = by(&mt, "language", "Lango (Uganda)");
    assert!(lango_mt["verified_commercial_datasets"].as_i64().unwrap() > 0);
    assert_eq!(
        by(&before, "language", "Nyankole"),
        by(&after, "language", "Nyankole")
    );
    drop(store);

    // A language the dataset doesn't list fails the build; bad codes fail when reading.
    let err = build_with(&tsv(&[(id, "ach", "asr", "text_only")])).unwrap_err();
    assert!(format!("{err:#}").contains("(ach, asr)"));
    assert!(
        atlas::caveats::read_languages(tsv(&[(id, "laj", "asr", "not_training_data")])).is_err()
    );
    let twice = tsv(&[
        (id, "laj", "asr", "text_only"),
        (id, "laj", "mt", "text_only"),
    ]);
    assert!(atlas::caveats::read_languages(twice).is_err());
}

#[test]
fn highest_leverage_fix() {
    let dir = temp_dir("leverage");
    let jsonl = dir.join("hf.jsonl");
    let base = "base_model:finetune:example-org/missing-base";
    let extra = [
        // Lango: only issue is the unavailable base, so fixing it gains Lango.
        model(
            "example-org/asr-laj-missing-base",
            "apache-2.0",
            &["laj"],
            &[base],
        ),
        // Ganda: same base, but Ganda already has a CLEAR model, so it gains nothing.
        model(
            "example-org/asr-lug-missing-base",
            "apache-2.0",
            &["lg"],
            &[base],
        ),
        // Nyankole and Lango: an unknown own licence and the missing base; no single fix
        // makes it CLEAR.
        model(
            "example-org/asr-two-issues",
            "other",
            &["nyn", "laj"],
            &[base],
        ),
    ];
    let mut recs = records();
    recs.extend(
        extra
            .iter()
            .map(|r| huggingface::normalise(r["kind"].as_str().unwrap(), &r["info"])),
    );
    write_jsonl(&jsonl, &recs);
    let store_path = dir.join("atlas.rl");
    build::build(
        &store_path,
        fixtures().join("glottolog_mini"),
        Some(jsonl.to_str().unwrap()),
        None,
        None,
        Default::default(),
        false,
    )
    .unwrap();
    let mut store = Store::open(&store_path, true).unwrap();
    let rows = store
        .rows(
            queries::LEVERAGE,
            json!({ "country": "UG", "task": "asr", "max_langs": 100, "speech": true }),
        )
        .unwrap();
    let summary: Vec<(String, i64, Vec<String>)> = rows
        .iter()
        .map(|r| {
            let strings = |v: &Json| -> Vec<String> {
                let mut out: Vec<String> = v
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_str().unwrap().to_string())
                    .collect();
                out.sort();
                out
            };
            (
                r["link"].as_str().unwrap().to_string(),
                r["languages_gained"].as_i64().unwrap(),
                strings(&r["languages"]),
            )
        })
        .collect();
    // Two links gain one language each (ties sort by models affected, then link).
    let pos = |link: &str| summary.iter().position(|r| r.0 == link).unwrap();
    let missing_at = pos("example-org/missing-base");
    assert!(missing_at < 2);
    assert_eq!(summary[missing_at].1, 1);
    assert_eq!(summary[missing_at].2, ["Lango (Uganda)"]);
    let missing = &rows[missing_at];
    let mut models: Vec<&str> = missing["models"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap())
        .collect();
    models.sort();
    assert_eq!(
        models,
        [
            "example-org/asr-laj-missing-base",
            "example-org/asr-lug-missing-base"
        ]
    );
    assert_eq!(missing["issue"], "unavailable");
    let acoli = summary
        .iter()
        .find(|r| r.0 == "example-org/asr-ach-nc")
        .unwrap();
    assert_eq!((acoli.1, acoli.2.clone()), (1, vec!["Acoli".to_string()]));
    // The two-issue model is listed under its deciding link, but gains nothing.
    let two = summary
        .iter()
        .find(|r| r.0 == "example-org/asr-two-issues")
        .unwrap();
    assert_eq!(two.1, 0);
    // Rows are sorted by languages gained.
    assert!(summary.windows(2).all(|w| w[0].1 >= w[1].1));
}
