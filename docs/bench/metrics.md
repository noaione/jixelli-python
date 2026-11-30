# Metrics

All metrics compare **source pixels** vs **avifdec output** (8-bit RGB, or gray). Failed/NA = `null`.

## Core (M1)

| Metric | Crate / method | Report | Notes |
|---|---|---|---|
| SSIMULACRA2 | `ssimu2-lite` 0.1.4 | score, higher better (100 = identical) | Primary RD axis. |
| Butteraugli | `butteraugli` 0.9 (pure Rust port of libjxl) | max-norm **and** 3-norm | Lower better. Max-norm is dominated by one pixel; keep both. Slow on large images; use intensity target 80 (document it). |
| PSNR-Y | own, ~20 lines | dB on luma | See below. |
| MS-SSIM (Y) | `iqa` / own | 0..1 | Cheap structural cross-check. |

### PSNR-Y (manga set, "prepared but not collected")
- Y computed from 8-bit sRGB with the **same matrix** as the encode (BT.601 or 709), full range. For true gray sources, Y = the gray value.
- `psnr = 10·log10(255² / MSE)`; identical images → `inf`, stored as `null` plus `lossless=true`, never as a huge number.
- Computed for every dataset (cheap) but **only plotted** for manga; photos are judged by ssim2/butteraugli.
- Wired in now, so the manga run needs no code change.

## Screentone distortion (M4)

Why generic metrics miss it: screentones are fine periodic patterns (dot/line halftones at ~40 to 100 lpi). Encoders smooth them away
(tone shifts to flat gray), alias them (moiré, especially after the reader rescales), or add ringing around them. Averages hide
this because most of a page is white. So everything below is **local/tile-based and reports the worst tail**, not only the mean.

Preprocessing: luma, tile 64×64 (stride 32), tile counted as "screentone" if the source has strong periodic peak in its 2-D spectrum
(peak ≥ k× median of the non-DC spectrum, auto-detected; tune on hand-labeled pages). Report the fraction of tiles flagged so numbers are interpretable.

| # | Metric | How | Detects |
|---|---|---|---|
| S1 | **Tone-peak retention** | per flagged tile, FFT; ratio = |F_dist(f₀)| / |F_src(f₀)| at the source's dominant peak f₀ (and its harmonic). Report mean, **p05**, and % tiles < 0.5 | pattern smoothed away |
| S2 | **Spurious-peak energy** | energy in the distorted spectrum outside neighborhoods of source peaks, relative to source tile energy | moiré / aliasing / noise |
| S3 | **Band energy ratio** | DoG (or Gabor) band-pass around f₀ band; ratio of local energy dist/src per tile; log-ratio histogram | blur (<1) vs noise/ringing (>1) |
| S4 | **Mean-tone preservation** | |blur_σ(dist) − blur_σ(src)| over tiles, σ ≈ pattern period; max + p95 | tone shift from DC/low-freq drift |
| S5 | **Downscale robustness** | rerun ssim2 + PSNR-Y after Lanczos ×0.5 and ×0.25 of both images | moiré visible when readers zoom out |
| S6 | **Bitonal flip rate** | only for bitonal-tagged pages: threshold at 128, fraction of flipped pixels, split screentone/line/flat regions | binarization damage, e.g. printing |
| S7 | **Worst-tile ssim2/SSIM** | tile-wise score, report p05 / min | local failures the global score averages out |

Cheap first cut if time is short: **S1 + S3 + S7**. They catch smoothing and noise, the two main failure modes.

Validation (don't trust the metrics blindly): build a tiny test set of 10 to 20 manga crops each encoded at 3 qualities by
each encoder; rank by eye; check that S-metrics rank the same way ssim2 / butteraugli / PSNR-Y do or better. Add synthetic halftones
(known period, known blur) as unit tests: S1 must fall monotonically with blur σ.

## Considered, deferred

- DISTS / LPIPS / CVVDP: need an ML runtime or external binary; revisit if S-metrics disagree with eyes.
- VMAF: video-oriented; ffmpeg has it, but low value for stills.
- Edge/ringing metric for line art (max overshoot within N px of an edge): cheap to add after M4 if lines look noisy.
