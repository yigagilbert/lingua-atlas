# Test fixtures

- `glottolog_mini/` is a real subset of Glottolog v5.4 (CC-BY-4.0, https://glottolog.org):
  eight languages (Ganda, Acoli, Lango, Luo, Nyankole, Swahili, English, Ugandan Sign
  Language) and all their ancestors.
- `hf_api_sample.json` is **synthetic**. Every ID is `example-org/...` and does not exist on
  Hugging Face. It mimics the shape of HF Hub API responses (`/api/models`,
  `/api/datasets`) so the loaders and queries can be tested offline. It is never loaded
  into `data/atlas.rl`. The tests add further synthetic records (licence chains, a
  ten-model derivation chain) in code.
