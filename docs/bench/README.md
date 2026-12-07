# AVIF encoder bench: plan

Compare **maroontree**, **rav1e (via ravif)** and **libaom (via `libaom-bridge`)** on still images.

> **Where things live in lukisan-python.** The harness is the `bench/` workspace member (`cargo run --release -p
> rust-avif-bench -- run configs/smoke.toml`, from `bench/`), these docs are in `docs/bench/`, and the plotting and
> dataset scripts are in `scripts/`. There are two libaom arms, so you can see what our bridge does against the
> reference tool:
>
> - **`avifenc`**, shown as "libaom (avifenc)": the avifenc CLI (needs libavif's `avifenc` on the PATH). Its time
>   includes process start and reading the PNG. Extra flags are CLI style, e.g. `-a tune=ssim`.
> - **`libaom`**, shown as "libaom (lukisan)": in process through `crates/libaom-bridge` (tune `iq` by default,
>   BT.601 full range, libavif's quality to quantizer map). Extra flags are `key=value`, e.g. `tune=ssim`.
>   It has no lossless mode, so it is skipped in `lossless` runs.
>
> Entries without an explicit `label` get those display names; `scripts/report.py` uses "libaom (avifenc)" as the
> BD-rate anchor. `avifdec` decodes every encoder's output. The datasets and results are not in this repo.

Axes: rate-distortion, encode time, lossless size. Final focus: manga (screentone fidelity).

| Doc | What |
|---|---|
| [design.md](design.md) | Architecture, CLI, result schema, milestones |
| [benchmark-config.md](benchmark-config.md) | **Recommended config**: fairness rules, knob mapping, sweeps, timing + lossless protocol, example `bench.toml` |
| [metrics.md](metrics.md) | Metric list, how each is computed, screentone-specific metrics |
| [datasets.md](datasets.md) | Layout, manifest, tags, repro/upload notes |

## Findings that change the plan (checked 2026-11-30)

1. **SSIMULACRA2 crate is `ssimu2-lite` 0.1.4** ([repo](https://github.com/awxkee/ssimu2-lite), same author as maroontree, Rust >= 1.94). Resolved.
2. **ravif is much narrower than avifenc/maroontree** (verified in ravif 0.13.0 source):
   - **4:4:4 only** (`ChromaSampling::Cs444` hard-coded; docs say subsampling is unsupported). So no 4:2:0 curve for ravif.
   - **No grayscale/4:0:0 for color** (`Cs400` is used only for the alpha plane).
   - **No `tune` exposed** (rav1e `Tune::Psychovisual` fixed).
   - Quality maps to a quantizer via its own curve, and ravif **changes rav1e speed settings depending on quantizer** (cdef/lrf only at low quality, etc.). Another reason to compare on measured quality only.
   - Color model is `YCbCr` (BT.601) or `RGB` (identity matrix). Raw-plane API lets you pick the matrix.
   - **Lossless**: `with_quality(100)` gives quantizer 0, and rav1e at quantizer 0 + identity matrix + 4:4:4 *should* be AV1-lossless via `encode_raw_planes_8_bit(..., Identity)`. Not proven; M3 tests it with a bit-exact check.
3. **libaom 3.15.2 supports `tune=iq` and `tune=ssimulacra2`** (verified: `aomenc --help` lists `psnr, ssim, vmaf*, butteraugli, iq, ssimulacra2`; `avifenc -a tune=iq` and `-a tune=ssimulacra2` both encode successfully; avifenc's own help only documents `psnr|ssim|iq`). Sizes differ per tune, so each is its own profile.
   `tune=ssimulacra2` optimizes the very metric we score with, so it is **biased**; label it and never use it in the headline.
4. avifenc 1.4.2: `-y 400` (gray), `--lossless`, `--cicp P/T/M`, `-r full`, `--ignore-icc` all present.
5. Your folder is `datasets/` (plural). Both spellings are gitignored. `datasets/anime/` is empty; no manga set yet.
6. Branch is `master` with no commits; your main branch is `main`. Rename before the first commit.

## Decisions (answered)

| # | Decision |
|---|---|
| 1 | `ssimu2-lite` 0.1.4 |
| 2 | Rust writes JSON (`rows.jsonl`, `meta.json`, `summary.json`); `scripts/plot.py` draws all graphs |
| 3 | Both gray and RGB profiles, **gray prioritized** (run first, headline for manga) |

## Still open

- ravif gray: only via RGB with identical channels (constant-chroma waste) or driving `rav1e` + `avif-serialize` directly with `Cs400`. Plan: ship RGB-identical first, label it, try direct rav1e gray in M1 and keep it if avif-serialize can write 4:0:0.

## Status (2026-11-30)

M0 + M1 core done: `cargo run --release -- run configs/smoke.toml`, then `uv run scripts/plot.py results/smoke`.
See "Implemented harness" in [benchmark-config.md](benchmark-config.md) for deviations and what is still missing.
