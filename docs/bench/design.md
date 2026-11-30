# Design

One Rust binary, `avifbench`. Rust does the encoding, decoding glue, metrics and timing. Plotting is a separate Python script over the JSON output.

```
bench.toml ──► avifbench run ──► results/<run-id>/{meta.json,rows.jsonl}  (+ out/<run-id>/ encoded + decoded files)
                                  │
                       avifbench report ──► summary.json (aggregates, interpolated curves, BD-rate)
                                  │
                       scripts/plot.py (matplotlib, reads JSON only) ──► rd curves, time-vs-size pareto (SVG/PNG)
```

## Layout

```
src/main.rs            CLI (clap): run | report | verify-lossless
src/config.rs          bench.toml (serde)
src/dataset.rs         walk datasets/, manifest + tags, load PNG -> RGB8 / gray8
src/encoder/mod.rs     trait Encoder { name, version, encode(&Image, &Params) -> Vec<u8> }
src/encoder/maroontree.rs   in-process
src/encoder/ravif.rs        in-process
src/encoder/avifenc.rs      subprocess (PNG in, AVIF out)
src/decode.rs          avifdec subprocess -> PNG -> pixels (ONE decoder for all encoders)
src/metrics/mod.rs     trait Metric { name, compute(&ref, &dist) -> f64 }
src/metrics/{ssim2,butteraugli,psnr,screentone}.rs
src/run.rs             scheduling: timing pass, quality pass
src/report.rs          aggregation, interpolation, BD-rate
scripts/plot.py        python (uv script, inline deps: matplotlib, numpy); NO metric logic here
```

Dependencies (all pinned in Cargo.toml): `maroontree`, `ravif`, `image` (PNG), `serde`/`toml`/`serde_json`,
`clap`, `rayon`, `ssimu2-lite`, `butteraugli`, `rustfft` (screentone spectrum), `sha2`, `anyhow`.

## Why these choices

- **Single decoder for everyone.** Decoded pixels come from `avifdec` (libavif + dav1d) for all three encoders, so
  metric differences are encoder differences, not decoder differences. It also applies the signaled CICP matrix honestly,
  which exposes wrong-matrix bugs instead of hiding them.
- **Two passes.** *Timing pass* is sequential, single-image-at-a-time, nothing else running. *Quality pass* decodes and
  scores, parallel over images with rayon. Mixing them makes timing noisy.
- **Rows, not aggregates.** Every (image, encoder, profile, quality) is one JSONL row; all aggregation happens in `report`,
  so metrics/plots can be redone (JSON is the contract; plot.py never recomputes anything) without re-encoding (encoded files are cached by content hash of input+params).
- **avifenc is a subprocess**, so its time includes process start + PNG read. Mitigation in benchmark-config.md.

## Result row

```json
{"run":"2026-12-01-std","dataset":"kodak","image":"kodim01.png","w":768,"h":512,"tags":["photo"],
 "encoder":"maroontree","enc_version":"0.1.17","profile":"gray-slow","quality":60,
 "bytes":41233,"bpp":0.671,
 "enc_ms":[212,209,211],"enc_ms_med":211,"peak_rss_kb":88123,"dec_ms":4.1,
 "ssim2":78.3,"butteraugli_max":2.1,"butteraugli_3n":0.9,"psnr_y":38.2,
 "ms_ssim_y":0.981,"st_retention_p05":0.83,"...":null}
```

`enc_ms` is a list (repeats); a metric that is not applicable or failed is `null`, never 0.

## Milestones

1. **M0 skeleton**: config, dataset walk, encoder trait, 3 encoders on kodak at one quality, bytes + time, JSONL.
2. **M1 metrics**: decode path, ssim2, butteraugli, psnr-y. First RD plot (kodak).
3. **M2 sweeps + report**: quality grids, interpolation to target scores, BD-rate, time-vs-size Pareto.
4. **M3 lossless**: `verify-lossless` (bit-exact check) + size/time table.
5. **M4 screentone metrics**, validated on a handful of hand-picked manga pages (including known-bad encodes).
6. **M5 manga run** when the dataset exists; grayscale profiles.

Test strategy: unit-test metrics on identical images (PSNR=inf handled, ssim2=100, butteraugli=0) and on a synthetic
halftone with a known blur; a smoke test running M0 on 2 small images in CI-less `cargo test`.

## Python side

`scripts/plot.py results/<run>/` reads `summary.json` + `rows.jsonl` and writes `plots/*.svg`:
RD curves (bpp vs ssim2 / butteraugli / PSNR-Y, per dataset and per tag), time-vs-bytes Pareto, BD-rate bars,
lossless size/time bars, screentone metrics vs bpp. Run via `uv run scripts/plot.py` (inline script deps), no project venv.
