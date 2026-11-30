# /// script
# dependencies = ["matplotlib", "numpy"]
# ///
"""RD curves from results/<run>/rows.jsonl: bpp (log x) vs each metric, one figure per (dataset, profile).
Usage: uv run scripts/plot.py results/<run>   -> results/<run>/plots/*.svg
Mean over images per (encoder, speed, quality); no metric logic here (see docs/design.md)."""

import collections
import json
import pathlib
import sys

import matplotlib
import matplotlib.ticker
import numpy as np

matplotlib.use("svg")
matplotlib.rcParams["svg.fonttype"] = "none"  # keep text searchable/selectable

import matplotlib.pyplot as plt  # ruff: ignore[module-import-not-at-top-of-file]

run = pathlib.Path(sys.argv[1])
rows = [json.loads(r) for r in (run / "rows.jsonl").read_text().splitlines() if r]
rows = [r for r in rows if not r["error"]]
(run / "plots").mkdir(exist_ok=True)
# metric, label, higher-is-better
METRICS = [
    ("ssim2", "SSIMULACRA2", 1),
    ("butteraugli_max", "Butteraugli max", 0),
    ("butteraugli_3n", "Butteraugli 3-norm", 0),
    ("psnr_y", "PSNR-Y (dB)", 1),
]

groups = collections.defaultdict(list)
for r in rows:
    groups[r["dataset"], r["profile"]].append(r)

for (ds, prof), rs in groups.items():
    fig, axes = plt.subplots(
        1, len(METRICS), figsize=(5.5 * len(METRICS), 5), squeeze=False
    )
    series = collections.defaultdict(lambda: collections.defaultdict(list))
    for r in rs:
        series[r["encoder"], f"{r['speed']}" + (f" {r['depth']}bit" if r.get("depth", 8) != 8 else "")][r["quality"]].append(r)  # ruff: ignore[line-too-long]
    for ax, (key, label, hib) in zip(axes[0], METRICS):
        for (enc, speed), byq in sorted(series.items()):
            pts = []
            for q, items in sorted(byq.items()):
                vals = [
                    i[key] for i in items if i[key] is not None
                ]  # lossless/identical -> None, skipped
                if vals:
                    pts.append((np.mean([i["bpp"] for i in items]), np.mean(vals)))
            if pts:
                x, y = zip(*sorted(pts))
                ax.plot(x, y, marker="o", ms=3, label=f"{enc} s{speed}")
        ax.set_xscale("log")
        ax.xaxis.set_major_formatter(matplotlib.ticker.ScalarFormatter())
        ax.xaxis.set_minor_formatter(matplotlib.ticker.ScalarFormatter())
        ax.tick_params(axis="x", which="both", labelsize=7)
        ax.set_xlabel(
            "file size: bits per pixel (bpp = bytes*8 / pixels)\n"
            "<- smaller files   |   bigger files ->"
        )
        ax.set_ylabel(
            f"{label}\n"
            + ("higher = better quality" if hib else "lower = better quality")
        )
        ax.set_title(
            "best corner: top-left" if hib else "best corner: bottom-left",
            fontsize=8,
            color="gray",
        )
        ax.grid(alpha=0.3)
    axes[0][0].legend(fontsize=7)
    n_img = len({r["image"] for r in rs})
    fig.suptitle(f"{ds} / {prof}  ({n_img} images, mean)")
    fig.tight_layout()
    fig.savefig(run / "plots" / f"rd_{ds}_{prof}.svg")
    plt.close(fig)

    # Speed figure. Times are per megapixel so 19 MP pages and 1.4 MP photos can be averaged.
    def per_mp(r, key):
        return r[key] / (r["w"] * r["h"] / 1e6) / 1e3 if r[key] is not None else None

    SPEED = [
        ("ssim2", "SSIMULACRA2 (quality)", "higher = better quality", "enc", "encode"),
        ("bpp", "file size: bits per pixel (bpp)", "<- smaller files", "enc", "encode"),
        ("ssim2", "SSIMULACRA2 (quality)", "higher = better quality", "dec", "decode"),
    ]
    fig, axes = plt.subplots(
        1, len(SPEED), figsize=(5.5 * len(SPEED), 5), squeeze=False
    )
    for ax, (xkey, xlabel, xhint, kind, name) in zip(axes[0], SPEED):
        for (enc, speed), byq in sorted(series.items()):
            pts = []
            for items in byq.values():
                ts = [
                    t
                    for i in items
                    if (t := per_mp(i, "enc_ms_med" if kind == "enc" else "dec_ms"))
                ]
                xs = [i[xkey] for i in items if i[xkey] is not None]
                if ts and xs:
                    pts.append((np.mean(xs), np.mean(ts)))
            if pts:
                x, y = zip(*sorted(pts))
                ax.plot(x, y, marker="o", ms=3, label=f"{enc} s{speed}")
        ax.set_yscale("log")
        ax.yaxis.set_major_formatter(matplotlib.ticker.ScalarFormatter())
        ax.yaxis.set_minor_formatter(matplotlib.ticker.ScalarFormatter())
        ax.tick_params(axis="y", which="both", labelsize=7)
        if xkey == "bpp":
            ax.set_xscale("log")
            ax.xaxis.set_major_formatter(matplotlib.ticker.ScalarFormatter())
            ax.xaxis.set_minor_formatter(matplotlib.ticker.ScalarFormatter())
            ax.tick_params(axis="x", which="both", labelsize=7)
        ax.set_xlabel(f"{xlabel}\n{xhint}")
        ax.set_ylabel(f"{name} time: seconds per megapixel (log)\nlower = faster")
        ax.set_title(
            "best corner: bottom-right (fast + good)"
            if xkey == "ssim2"
            else "best corner: bottom-left (fast + small)",
            fontsize=8,
            color="gray",
        )
        ax.grid(alpha=0.3, which="both")
    axes[0][0].legend(fontsize=7)
    fig.suptitle(
        f"{ds} / {prof}  speed ({n_img} images, mean; encode = median of repeats, wall time)"
    )
    fig.tight_layout()
    fig.savefig(run / "plots" / f"speed_{ds}_{prof}.svg")
    plt.close(fig)
print("wrote", run / "plots")
