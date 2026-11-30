# /// script
# dependencies = ["matplotlib", "numpy"]
# ///
"""Lossless bars from results/<run>/lossless.jsonl -> results/<run>/plots/lossless_<dataset>.svg
Usage: uv run scripts/plot_lossless.py results/<run>. Rows that failed the bit-exact check are dropped and reported."""

from __future__ import annotations

import collections
import json
import pathlib
import sys

import matplotlib
import matplotlib.pyplot as plt
import numpy as np

matplotlib.use("svg")
matplotlib.rcParams["svg.fonttype"] = "none"

run = pathlib.Path(sys.argv[1])
rows = [json.loads(r) for r in (run / "lossless.jsonl").read_text().splitlines() if r]
bad = [r for r in rows if not r["exact"]]
for r in bad:
    print(
        f"NOT EXACT (dropped): {r['dataset']}/{r['image']} {r['encoder']} {r['profile']} s{r['speed']} "
        f"{r['error'] or r['mismatched_samples']}"
    )
rows = [r for r in rows if r["exact"]]
(run / "plots").mkdir(exist_ok=True)

by_ds = collections.defaultdict(list)
for r in rows:
    by_ds[r["dataset"]].append(r)

PANELS = [
    (
        "ratio_vs_orig",
        "size / original file (lower = smaller)\n1.0 = same as the source PNG/JPG",
        lambda r: r["ratio_vs_orig"],
        False,
    ),
    ("bpp", "bits per pixel (lower = smaller)", lambda r: r["bpp"], False),
    (
        "enc",
        "encode seconds per megapixel (log, lower = faster)",
        lambda r: r["enc_ms_med"] / (r["w"] * r["h"] / 1e6) / 1e3,
        True,
    ),
]
for ds, rs in by_ds.items():
    keys = sorted({(r["encoder"], r["profile"], r["speed"]) for r in rs})
    fig, axes = plt.subplots(1, len(PANELS), figsize=(6 * len(PANELS), 5), squeeze=False)
    for ax, (_, label, f, log) in zip(axes[0], PANELS, strict=False):
        vals = [np.mean([f(r) for r in rs if (r["encoder"], r["profile"], r["speed"]) == k]) for k in keys]
        ax.bar(
            range(len(keys)),
            vals,
            color=[f"C{sorted({k[0] for k in keys}).index(k[0])}" for k in keys],
        )
        ax.set_xticks(
            range(len(keys)),
            [f"{e}\n{p} s{s}" for e, p, s in keys],
            rotation=60,
            ha="right",
            fontsize=7,
        )
        ax.set_ylabel(label)
        if log:
            ax.set_yscale("log")
        ax.grid(alpha=0.3, axis="y")
    n = len({r["image"] for r in rs})
    fig.suptitle(f"{ds} lossless ({n} images, mean; bit-exact rows only)")
    fig.tight_layout()
    fig.savefig(run / "plots" / f"lossless_{ds}.svg")
    plt.close(fig)
print("wrote", run / "plots")
