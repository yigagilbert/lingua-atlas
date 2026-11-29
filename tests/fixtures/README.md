# Test fixtures

- `glottolog_mini/` is a real subset of Glottolog (CC-BY-4.0, https://glottolog.org): seven
  languages (Ganda, Acoli, Lango, Luo, Nyankole, Swahili, English) and all their ancestors.
- `hf_api_sample.json` is **synthetic**. Every ID is `example-org/...` and does not exist on
  Hugging Face. It mimics the shape of HF Hub API responses (`/api/models`, `/api/datasets`) so the loaders and queries can be
  tested offline. It is never loaded into `data/atlas.rl`.
