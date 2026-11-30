# Datasets

`datasets/` (and `dataset/`) are **gitignored**; they'll be published separately for reproducibility.

| Folder | Images | Size | Tags | Role |
|---|---|---|---|---|
| `kodak` | 24 | 15M | photo | quick iteration, community-comparable |
| `tecnick` | 40 | 65M | photo | 1200×1200 |
| `cid22_valid` | 49 | 17M | photo | |
| `clic2021_valid` | 41 | 132M | photo | large; slow tiers expensive |
| `anime` | 0 | 0 | | empty; drop or fill |
| `manga` (planned) | ? | ? | manga, gray/bitonal, screentone | the real target |

(`datasets/README.md` is the HF dataset card for the photo sets; leave it alone, the loader ignores non-image files.)

## Actual state (2026-11-30)

| Folder | Images | Notes |
|---|---|---|
| `manga` | 20 | 4 series x 5 pages, **4 to 19.6 MP each**; 14 `L`, 5 `RGB` ("Colored" series), 1 `P`; **3 are JPG** (source was already lossy, caveat when judging artifacts) |
| `anime` | 140 | danbooru categories (flat_color, game_cg, scenery, ...), 1 to 17.8 MP; some have alpha (images with real transparency are skipped, opaque alpha is dropped) |
| `tecnick`, `cid22_valid`, `clic2021_valid` | 40 / 49 / 41 | photos. **kodak is gone** from `datasets/` |

Each of `manga` and `anime` ships a `manifest.jsonl` (sha256, size, series/book, etc.); the loader uses it for the file list
and **replaces the `manifest.toml` idea below**. Folders without one are globbed (`png|jpg|jpeg`).
Gray vs RGB is detected from the decoded image (`L8`), not from the manifest.

## Manifest (for repro): superseded, kept for the tag idea

Each folder gets `manifest.toml`, **generated** by `avifbench dataset-index` and later published with the data:

```toml
[[image]]
file = "001.png"
sha256 = "…"
w = 1200
h = 1700
mode = "gray"           # gray | rgb
tags = ["manga", "bitonal", "screentone"]
```

Tags drive which metrics run (screentone only on `manga`) and which subsets the report splits by.
Hashes also key the encode cache, and `meta.json` of every run records the manifest hash, so a result can be tied to exact data.

## Manga notes

- Keep pages as lossless PNG at native scan resolution; decide gray vs RGB-with-equal-channels **once** and tag it (an RGB-stored gray page costs chroma bits on the wrong encoder and muddies comparisons).
- Mixed content: tag pages with screentone, plain line art, and bitonal separately; expect very different winners.
- Copyright: manga pages are likely not redistributable. For the public repro, consider releasing only a crop set you have rights to, plus hashes of the full set.
