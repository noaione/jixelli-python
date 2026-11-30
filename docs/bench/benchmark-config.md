# Benchmark configuration (recommended)

Quality knobs are **not comparable across encoders** (maroontree `quality` ≠ ravif `quality` ≠ avifenc `-q`).
So never compare "q=60 vs q=60". Sweep each encoder's own knob and compare **bytes at equal measured quality**
(RD curves, interpolated), plus **time at equal quality**.

## 1. Pin everything that is not the variable

| Setting | Value | Why |
|---|---|---|
| Bit depth | 8 | sources are 8-bit PNG |
| Color signaling | explicit, identical: sRGB primaries/transfer, **same matrix** (BT.601 *or* BT.709, pick one), full range | ravif, avifenc and maroontree default differently; a matrix mismatch silently costs ~dB |
| Chroma / color profile | profiles **`gray`** (4:0:0, priority for manga), `yuv444`, `yuv420` (separate curves, never mixed) | 4:2:0 hurts line art/screentone; this is itself a finding |
| Metadata | none (strip ICC/EXIF; `avifenc --ignore-icc`) | file size must be image data only |
| Alpha | none (flatten/skip RGBA inputs) | out of scope |
| Threads | **1** for the timing headline; `N` as a second run | reproducible timing; multi-thread scaling differs a lot per encoder |
| Tiling | single tile, no autotiling | tiling costs compression and differs by encoder |
| Film grain / denoise | off | |

### Encoder capability matrix (verified 2026-11-30)

| Profile | maroontree 0.1.17 | ravif 0.13 (rav1e 0.8) | avifenc 1.4.2 (aom 3.15.2) |
|---|---|---|---|
| `gray` (4:0:0) | yes: `encode_gray8` (`ChromaFormat::Monochrome`, verified YUV400 via `avifdec --info`) | **no** (RGB w/ identical channels, or direct rav1e `Cs400`: M1 spike) | yes: `-y 400` |
| `yuv444` | yes | yes (only option) | yes |
| `yuv420` | yes | **no** | yes |
| lossless | yes: `encode_lossless*` | unproven (quantizer 0 + Identity); M3 test | yes: `--lossless` |
| tune | none besides flags below | none (Psychovisual fixed) | `psnr`, `ssim`, `iq`, `ssimulacra2` |

Cells that say "no" are `n/a` in tables and plots, not zeros. Gray is run first.

## 2. Speed tiers (compare on matched effort, not matched number)

| Tier | maroontree `Speed` | ravif/rav1e `speed` | avifenc `-s` |
|---|---|---|---|
| fast | `Fast` | 8 | 8 |
| balanced | `Medium` | 6 | 6 |
| slow | `Slow` (its default) | 3 | 3 |
| veryslow | `ExtraSlow` | 1 | 0 |

The mapping is a guess to confirm: after M2, plot **time vs bytes-at-ssim2=70** for *all* speeds of each encoder and
pick tiers from the Pareto fronts. The tier table above is only the starting grid. Timing is reported per tier **and**
as the full Pareto, which is the honest comparison.

Encoder-specific tuning to record explicitly (each as its own named profile, default off for the headline):
- avifenc: `-a tune=iq` (verified working; **the one to watch for stills**), `-a tune=ssim`, `-a tune=ssimulacra2` (biased: it optimizes our own metric; report separately, flagged), `-a enable-chroma-deltaq=1`
- maroontree: `with_adaptive_quant`, `with_variance_boost`, `with_screen_content`, `with_intrabc`, `with_quantization_matrices`, `with_cdef`, `with_wiener`
- ravif: nothing tunable beyond speed/quality/color model; note its speed tweaks change with quality, so its curve can have kinks

Headline = each encoder's **defaults + pinned items above**. Tuned profiles are extra curves, labeled.

## 3. Quality sweep

- 12 points per (encoder, profile): `q ∈ {20,28,36,44,52,60,68,76,82,88,93,97}` as a start. After the first run, **re-space per encoder** so
  every curve covers ssim2 ≈ 30 to 90 with ≥ 8 points inside 50 to 85 (the useful web range).
- Do not bisect to a target in the first version. Fixed grid + monotone (PCHIP) interpolation gives RD curves *and* "bpp at ssim2 = 50/60/70/80/90" for free.
- Summary numbers: **BD-rate** (vs libaom-slow as anchor) per metric over the shared quality interval, on ssim2 and butteraugli. Report mean *and* per-image distribution, since a mean over kodak says little about manga.

## 4. Timing protocol

- Separate pass, one image at a time, machine idle, plugged in, no thermal throttle (macOS: note CPU model; consider `caffeinate`).
- 1 warmup + **3 timed repeats**, report median, keep all three. Only the timing pass repeats; quality is computed once.
- In-process encoders (maroontree, ravif): time `encode()` only, input already in memory, after PNG decode.
- avifenc: wall time of the process includes PNG read and process start. Subtract a **baseline** (avifenc on a 16×16 PNG, median of 10), report both raw and adjusted. Also feed it with the same PNG, not a converted format.
- Record peak RSS (`getrusage` children for avifenc; `/usr/bin/time -l` style or in-process RSS delta for Rust crates).
- Decode time: `avifdec` the same way, reported separately (secondary).
- Seed everything; record CPU model, OS, rustc, crate versions, avifenc/aom/dav1d versions and **git SHA of avifbench** in `meta.json`. Debug builds are an error: refuse to run unless `--release`.

## 5. Lossless

Separate subcommand and table, not mixed with lossy curves.

| Encoder | How | Notes |
|---|---|---|
| maroontree | `encode_lossless` / `encode_lossless_gray` | has Speed tiers |
| avifenc | `--lossless` (forces identity matrix, 4:4:4) | `-s` sweep, also `-a` tune none |
| ravif/rav1e | **test in M3**: `encode_raw_planes_8_bit` with `MatrixCoefficients::Identity` (planes in G,B,R order) + quality 100 (= quantizer 0) *should* be lossless; the bit-exact check decides. If not, mark n/a (or drive rav1e directly). | `encode_rgb`/YCbCr is never lossless |
| reference (optional) | PNG (`oxipng -o4`), lossless WebP, lossless JXL via CLI | context only, behind a flag |

Rules: **bit-exact round trip is a hard check** (decode with avifdec, compare all pixels; mismatch = row marked `FAIL`, excluded from tables, loudly reported).
Report bytes, ratio vs original PNG file, bpp, enc ms, dec ms. For manga also report the bitonal subset separately.

## 6. Run tiers (so you can iterate)

| Tier | Data | Profiles | Quality pts | Approx encodes |
|---|---|---|---|---|
| `smoke` | 2 kodak images | 1 | 3 | ~20 |
| `quick` | kodak (24) | yuv444+yuv420, balanced | 8 | ~1.1k |
| `standard` | kodak+tecnick+cid22+clic (~154) | 2 chroma (444, 420) × 2 tiers (ravif: 444 only) | 12 | ~22k |
| `full` | + manga | all tiers + tuned profiles | 12 | large; run overnight |

Slow tiers dominate cost (rav1e speed 1 and aom `-s 0` on 2k clic images can be minutes each).
Cache by (input hash, encoder version, params) so reruns and metric changes are free. Run `standard` with CLIC downscaled or excluded for the slowest tier.

## 7. Implemented harness (M0 + M1 core), differences from the plan

- **Matrix is fixed: CICP 1/13/6, full range (BT.601)** for all three (maroontree `Cicp::srgb_ycbcr()`, ravif YCbCr, avifenc `--cicp 1/13/6 -r full`). Not configurable.
- `speeds` accept numbers or strings (`"fast"`, `8`). Profiles: `gray` runs only on grayscale sources; `444`/`420` run on everything (gray sources are replicated to RGB).
- **ravif has only `444`.** On gray sources that *is* its gray curve (identical bytes to a "gray" run), so list it once.
- **avifenc quirk**: given a gray PNG it stays 4:0:0 and ignores `-y 444/420`. The harness feeds an RGB copy of gray pages for the 444/420 profiles.
- 420 of a gray source has constant chroma, so it is almost the same as 444 for avifenc. Cheap, kept, but low value.
- Not implemented yet: encode cache/resume, peak RSS, avifenc baseline subtraction, MS-SSIM, screentone metrics, lossless, `report` (BD-rate), `--limit` is per dataset in config (`limit = N`).
- Each job is encoded, then decoded and scored inline by the same worker (parallelism = `dispatch`; see §12). Resume skips encoded+scored jobs, scores only encoded-but-unscored ones, and does both for the rest.

## 8. Example `bench.toml`

```toml
[run]
id = "std"
tier = "standard"
threads = 1            # per-encode threads (timing headline)
repeats = 3

[[dataset]]
path = "datasets/manga"; tags = ["manga", "gray"]   # when available; run first
[[dataset]]
path = "datasets/kodak"; tags = ["photo"]

[sweep]
quality = [20,28,36,44,52,60,68,76,82,88,93,97]

[[encoder]]
name = "maroontree"; speeds = ["fast","medium","slow"]; profiles = ["gray","444","420"]
[[encoder]]
name = "ravif";      speeds = [8,6,3];                  profiles = ["444"]    # + "gray" (identical-channel RGB), labeled
[[encoder]]
name = "avifenc";    speeds = [8,6,3];                  profiles = ["gray","444","420"]
# tuned profiles (separate curves, never the headline)
[[encoder]]
name = "avifenc"; label = "tune-iq";  speeds = [6]; profiles = ["gray","444"]; extra_args = ["-a","tune=iq"]
[[encoder]]
name = "avifenc"; label = "tune-ssim"; speeds = [6]; profiles = ["gray","444"]; extra_args = ["-a","tune=ssim"]

[metrics]
enabled = ["ssim2","butteraugli","psnr_y","ms_ssim_y"]
screentone = true      # only runs on images tagged "manga"
```

## 9. Probe findings (2026-11-30, `configs/probe.toml`, 1 manga page 19 MP + 1 photo, q60, maroontree @ git 20f12b2)

- Cost on the 19 MP page: avifenc `-s 0` 330 s, `-s 2` 90 s, `-s 4` 22 s, `-s 6` 4 s; maroontree slow 9 s (gray) / 21 s (444); ravif `-s 2` 15 s, `-s 1` 51 s.
- **avifenc 1.4.2 defaults to `tune=iq`**: default and `-a tune=iq` are byte-identical. No separate "iq" profile needed; `ssim`, `psnr`, `ssimulacra2` do differ.
- **maroontree `screen_content` and `intrabc` default to true**, so enabling them is a no-op; the ablation is turning them off (`no_screen_content`, `no_intrabc`).
- maroontree `slow` vs `extraslow`: ~same bytes, extraslow 1.3-1.7x slower on this sample (n=2, not conclusive).
- avifenc `-s 8` vs `-s 6` on the manga page: much worse at `-s 8` (earlier smoke: ssim2 81 at 0.41 bpp vs 95 at 0.37 bpp for `-s 6`), likely screen-content tools switching off at high speed.
- On the manga page maroontree **gray was larger than 444 at equal ssim2** (0.39 vs 0.36 bpp); avifenc gray = 444.
- ravif is far behind on the manga page at q60 (ssim2 ~82 at 0.82 bpp vs ~95 at 0.34 to 0.39 bpp for the others). One page, one quality: indicative only.

## 10. Lossless + maroontree AQ (2026-11-30)

`cargo run --release -- lossless configs/lossless.toml` (smoke: `configs/lossless-smoke.toml`), then `uv run scripts/plot_lossless.py results/<run>`.
Rows go to `lossless.jsonl` with `exact`, `ratio_vs_orig`, bpp, enc/dec ms. Non-exact rows are dropped from plots and printed.

Smoke results (1 gray manga page 19 MP, 1 RGB photo; single run, fast/slow tiers):
- **ravif is not lossless** through `encode_rgb` + `ColorModel::RGB` + quality 100: 19112 of 58M samples differ on the manga page, 1199 of 4.3M on the photo. Near-lossless, not exact. Treated as n/a (left out of `configs/lossless.toml`).
- **maroontree needs `Cicp::identity_rgb()`** for lossless RGB (default CICP is BT.601 while the planes are coded G,B,R); set in `encode_lossless`. Bit-exact on all 4 rows.
- Gray page, lossless: maroontree `slow` 870,969 B (0.92x the source PNG) vs avifenc `-s 6` 955,713 B (1.01x): maroontree ~9% smaller but ~9x slower (31 s vs 3.3 s).
- **maroontree lossless 444 on the same gray page: 13.1 MB (13.8x the PNG)** vs avifenc 444 2.5 to 2.8 MB. A gray page stored as RGB is badly handled by maroontree's lossless RGB path; use the gray profile (or ask the author).
- Photo: maroontree slow 0.92x, avifenc `-s 6` 0.96x of the source PNG.

maroontree flags in `extra_args`: `name`, `no_name`, `name=N` for `aq, variance_boost, dark_aq, qm, qm_level=N, screen_content, intrabc, cdef, wiener`.
Defaults in the pinned revision: aq, variance_boost, dark_aq, qm, screen_content, intrabc **on**; cdef on at slow+; wiener off. So the headline already "has aq boost".
`configs/maroontree-aq.toml` ablates each one against avifenc `-s 4`.

## 11. Bit depth (2026-11-30)

Per-encoder `depths = [8, 10, 12]` in the config (default `[8]`); rows carry `depth`, plots label non-8-bit series (`s4 10bit`). Example: `configs/depth.toml` (not run automatically).
- Sources are 8-bit; promoted by bit replication (255 -> 1023 / 4095). Decoding is always `avifdec --depth 8`, so every depth is scored at 8-bit.
- maroontree: `encode_*10/12`; avifenc: `-d N`; ravif: `with_bit_depth`, **8 or 10 only**.
- **Correction:** ravif's own default is `BitDepth::Auto` = 10-bit. All ravif results produced before this change were 10-bit, while maroontree and avifenc were 8-bit. Depth is now explicit (default 8) for every encoder. ravif's docs claim 10-bit is better even for 8-bit input, so a depth run is worth doing before trusting any ravif-vs-others result.
- The earlier "ravif is not lossless" smoke result (section 10) used the 10-bit default; 8-bit RGB + quantizer 0 may well be exact. The lossless path is now forced to 8-bit; rerun `configs/lossless-smoke.toml` to settle it.

## 12. Dispatch, threads and durable results (2026-11-30)

- `[run].threads` is the **total thread budget**. `dispatch` (config `[run].dispatch` or `--dispatch N`) is how many encodes run at once; each gets `threads / dispatch` threads (avifenc `-j`, ravif, maroontree). `dispatch = 0` means "as many as threads" (1 thread each).
- **`dispatch > threads` is an error.** If `threads` is not divisible, the remainder is left unused and a note is printed (e.g. 5 / 2 = 2 each, 1 idle).
- `dispatch > 1` shares cores and memory bandwidth, so **timings are not clean**: rows carry `dispatch` and `threads`, `meta.json` has `timing_clean: false`. Use dispatch 1 for timing headlines; use dispatch > 1 for the quality/size sweeps.
- Dispatch spreads the encodes of one image; images run in order, so memory is bounded by one source plus N in-flight encodes.
- **Results are written immediately**: every finished encode is appended to `encodes.jsonl` (flushed), every scored row to `rows.jsonl`. A half-written last line is ignored on read.
- **Resume**: rerunning the same config and run id skips encodes already recorded (and whose `.avif` still exists) and rows already scored; failed encodes are retried. `--fresh` deletes the run first. A resumed run writes `meta.resumed-<ts>.json` and never overwrites the first `meta.json`.
- Each variant needs a unique `label` (duplicate settings under one label now error out, since the label is part of the resume key).
- Not done: lossless runs still don't dispatch or resume; they do append row by row.
