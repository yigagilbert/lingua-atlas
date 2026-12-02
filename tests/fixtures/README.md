# Test fixtures

- `glottolog_mini/` is a real subset of Glottolog v5.4 (CC-BY-4.0, https://glottolog.org):
  eight languages (Ganda, Acoli, Lango, Luo, Nyankole, Swahili, English, Ugandan Sign
  Language) and all their ancestors, with their `classification`, `aes` and `med` values.
- `linguameta/` holds seven real LinguaMeta records (`ach`, `laj`, `lg`, `luo`, `nyn`, `swh`,
  `sw`), copied unchanged from https://github.com/google-research/url-nlp (folder
  `linguameta/data`, commit `452a21ad3dae5668c06ceeac21ff073e1e40f9be`). LinguaMeta
  (Ritchie, van Esch, Okonkwo, Vashishth and Drummond, LREC-COLING 2024, Google Research)
  is licensed CC-BY-SA-4.0; individual figures cite CLDR, Wikipedia or Google Research.
  These files remain under CC-BY-SA-4.0. Ugandan Sign Language has no LinguaMeta record. The
  matching test builds its own **synthetic** TSV in code (`x1`…`x7` codes).
- `hf_api_sample.json` is **synthetic**. Every ID is `example-org/...` and does not exist on
  Hugging Face. It mimics the shape of HF Hub API responses (`/api/models`,
  `/api/datasets`) so the loaders and queries can be tested offline. It is never loaded
  into `data/atlas.rl`. The tests add further synthetic records (licence chains, a
  ten-model derivation chain, a non-commercial Lango dataset and a broad commercial
  dataset for data-ready gaps) in code.
