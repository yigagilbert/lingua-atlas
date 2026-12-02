use std::path::PathBuf;

use atlas::codes::{query_tags, to_iso3};
use atlas::db::{Row, Store};
use atlas::licenses::classify;
use atlas::{build, glottolog, huggingface, linguameta, queries};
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
        None,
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
        None,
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
