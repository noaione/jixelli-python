# jixelli

Encode **JPEG XL** and **JPEG** images directly from Python pixel buffers — fast,
deterministic, and self-contained.

`jixelli` wraps two modern still-image encoders in a single typed Python package:

| Format | Encoder | Upstream |
| --- | --- | --- |
| JPEG XL (`.jxl`) | [jixel](https://github.com/awxkee/jixel) | Pure-Rust JPEG XL encoder |
| JPEG (`.jpg`) | [jpegli-redux](https://github.com/awxkee/jpegli-redux) | Maintained C++ fork of Google's jpegli |

Everything is **encoding only**: you pass an interleaved pixel buffer (or a Pillow
`Image`) and get `bytes` back. If you need decoding, pair it with `libjxl`,
Pillow, or any decoder you already use.

## Installation

`jixelli` is published on the [serik.at package index](https://pypi.serik.at/simple/):

```bash
pip install --index-url https://pypi.serik.at/simple/ jixelli
```

To encode `PIL.Image.Image` objects directly without converting pixel buffers by
hand, install the `pillow` extra (which pulls in Pillow and NumPy):

```bash
pip install --index-url https://pypi.serik.at/simple/ "jixelli[pillow]"
```

**Supported environments:**
- **Python:** CPython 3.12+ (including free-threaded 3.14t and 3.15t)
- **Platforms:** Linux `x86_64` (glibc and musl), macOS `arm64`, and Windows `x64`

## Quickstart

### With Pillow

With `jixelli[pillow]`, the pixel format is inferred automatically from the image
mode:

```python
from pathlib import Path
from PIL import Image
import jixelli

image = Image.open("photo.png").convert("RGB")

Path("photo.jxl").write_bytes(jixelli.pillow.encode_jxl(image, distance=1.0))
Path("photo.jpg").write_bytes(jixelli.pillow.encode_jpeg(image, quality=90))
```

Importing `jixelli` never imports Pillow or NumPy until you touch
`jixelli.pillow`.

### With raw buffers or NumPy

Without Pillow, pass any contiguous row-major buffer (`bytes`, `bytearray`,
`memoryview`, `array.array`, or a NumPy `ndarray`) along with `width` and
`height`:

```python
from pathlib import Path
import jixelli

width, height = 64, 64
# Interleaved 8-bit RGB, row-major, no padding
pixels = bytes([128, 64, 32] * (width * height))

# Lossy and lossless JPEG XL
Path("out.jxl").write_bytes(jixelli.encode_jxl(pixels, width, height, quality=90))
Path("lossless.jxl").write_bytes(jixelli.encode_jxl(pixels, width, height, lossless=True))

# JPEG with 4:2:0 chroma subsampling
Path("out.jpg").write_bytes(
    jixelli.encode_jpeg(pixels, width, height, quality=85, chroma_subsampling="420")
)
```

For quality control, specify either `quality=` (libjpeg-style) or `distance=`
(butteraugli distance, where lower means higher fidelity) — never both.

### Reusable options and JPEG transcoding

Every entry point accepts either keyword arguments or a reusable dataclass
(`JxlOptions`, `JpegOptions`, `FastLosslessOptions`, `TranscodeOptions`):

```python
import jixelli

opts = jixelli.JxlOptions(distance=1.0, speed=jixelli.Speed.SLOW, progressive=True)
jxl_bytes = opts.encode(pixels, width, height)

# Losslessly recompress an existing JPEG into JPEG XL (reversible back to identical JPEG)
jpeg_bytes = jixelli.encode_jpeg(pixels, width, height, quality=90)
transcoded = jixelli.transcode_jpeg_lossless(jpeg_bytes, jpeg_reconstruction=True)
```

## Features

### JPEG XL (`jixel`)

- **Wide format support:** 24 interleaved layouts — RGB, RGBA, grayscale, and
  gray-alpha at 8, 10, 12, and 16 bits, `float32`, and half-float (`f16`), plus
  8/16-bit CMYK.
- **Lossy & lossless modes:** VarDCT lossy, modular lossless, near-lossless,
  and `encode_fast_lossless`.
- **Coding & effort controls:** All seven `jixel` speed tiers (`ultra_fast` to
  `extra_slow`), progressive passes, patches, glyph templates, splines, dots,
  ink/vector layers, and learned rate modelling.
- **Metadata & HDR:** EXIF, XMP, and ICC profiles (with optional Brotli
  `brob` box compression), PQ/HLG HDR signalling, film grain / photon noise
  synthesis, and ISO 21496-1 HDR gain maps (`jhgm`).
- **JPEG transcoding:** Lossless JPEG-to-JXL transcoding with optional
  byte-exact reconstruction data.

### JPEG (`jpegli-redux`)

- **Flexible inputs:** 21 input layouts matching `libjpeg-turbo` colour spaces
  at 8-bit, 16-bit, and `float32` (JPEG output is always 8-bit; alpha channels
  are dropped).
- **Rate control:** Aim for a libjpeg `quality`, a butteraugli `distance`, a
  `target_size` in bytes, or a `psnr_target`.
- **Compression tuning:** `444`, `440`, `422`, `420`, or automatic chroma
  subsampling; progressive scan levels; sharp YUV; adaptive quantization;
  Wasserstein quantization; and standard Annex K tables.
- **Markers & profiles:** ICC profiles, CICP transfer function detection, DPI
  and density units, restart intervals, JFIF/Adobe markers, and custom `APPn`
  segments.

### Python ergonomics

- **Zero-copy & GIL-free:** Read-only buffers (`bytes`, read-only NumPy arrays)
  are read in place without copying; writable buffers are copied once. The GIL
  is released during encoding, scaling across threads and free-threaded Python.
- **Deterministic:** Identical inputs and options always produce byte-for-byte
  identical output.
- **Typed API:** Frozen dataclasses, `StrEnum` choices, structured exceptions
  (`EncodeError`, `JxlEncodeError`, `JpegliError`), and complete `.pyi` stubs.

## Metrics

`jixelli.ssimulacra2` scores two decoded RGB images with
[SSIMULACRA2](https://github.com/awxkee/ssimu2-lite) — the same metric `jixel`
tunes for when `arbiter="ssimulacra2"`. It is encoder agnostic, so it
scores JPEG XL output, JPEG output, or anything you decoded elsewhere.

```python
import jixelli

score = jixelli.ssimulacra2(reference, distorted, width, height)          # rgb8
score = jixelli.ssimulacra2(ref16, dist16, width, height, format="rgb16")  # or rgb_f32
```

100 is identical, ~90 visually lossless, ~70 high quality. Both images need
the same size, at least 8x8 pixels, and three interleaved channels (composite
alpha first).

## Options at a glance

| Option | Encoder | Default | What it does |
| --- | --- | --- | --- |
| `quality` | Both | `None` | libjpeg-style quality (`(0, 100]` for JXL, `1..100` for JPEG) |
| `distance` | Both | `1.0` (JXL) | Butteraugli distance; lower means higher quality |
| `lossless` | JXL | `False` | Bit-exact modular lossless encoding |
| `speed` | JXL | `"fast"` | Effort tier (`ultra_fast` .. `extra_slow`) |
| `progressive_level` | JPEG | `2` | `0` for sequential baseline, `1` or `2` for progressive scans |
| `chroma_subsampling` | JPEG | `"auto"` | `444`, `440`, `422`, `420`, or automatic |
| `grain` | JXL | `"off"` | Film grain synthesis (`off`, `auto`, or `measured`) |
| `brotli_metadata` | JXL | `False` | Compress EXIF/XMP boxes with Brotli (`brob`) |

See [docs/options.md](https://github.com/noaione/jixelli-python/blob/master/docs/options.md)
for the complete option reference.

## Documentation

| Guide | What's inside |
| --- | --- |
| [Quickstart](https://github.com/noaione/jixelli-python/blob/master/docs/quickstart.md) | Installation, the buffer contract, error handling, and threading |
| [Options](https://github.com/noaione/jixelli-python/blob/master/docs/options.md) | Every JXL and JPEG option with types, defaults, and CLI equivalents |
| [Pixel formats](https://github.com/noaione/jixelli-python/blob/master/docs/formats.md) | All 24 JXL and 21 JPEG layouts and buffer sizing |
| [Metadata & HDR](https://github.com/noaione/jixelli-python/blob/master/docs/metadata.md) | EXIF, XMP, ICC, Brotli boxes, HDR signalling, and gain maps |
| [How it works](https://github.com/noaione/jixelli-python/blob/master/docs/how-it-works.md) | Crate architecture, C++ bridge, GIL handling, and wheel flavours |
| [Metrics](https://github.com/noaione/jixelli-python/blob/master/docs/metrics.md) | SSIMULACRA2 scoring of decoded images |
| [Releasing](https://github.com/noaione/jixelli-python/blob/master/docs/releasing.md) | CI workflows, index configuration, and release checklist |

## Good to know

- **Encoding only:** Decoding is out of scope; use `libjxl` (`djxl`), Pillow,
  or another decoder.
- **No JPEG XYB:** `jpegli-redux` never writes the XYB ICC profile, so
  `cjpegli --xyb` mode is not supported.
- **No float gray-alpha:** `jixel` has no `graya_f32` or `graya_f16` entry
  points.
- **8-bit JPEG output:** JPEG output is always 8 bits per sample; 16-bit and
  float inputs are converted internally by `jpegli`.
- **CMYK requirements:** CMYK JPEG XL requires an `icc_profile`; CMYK/YCCK
  JPEG always writes an Adobe APP14 marker by default.
- **`jfif=True` by default:** Unlike `cjpegli`, JPEG output includes the JFIF
  APP0 marker by default unless disabled (`jfif=False`) or replaced with
  `app_markers`.
- **Wheels only (no sdist):** `jpegli-redux` and its nested dependencies live
  in git submodules, so only prebuilt wheels are published.

- **x86-64 requires AVX2:** x86-64 wheels and local x86-64 builds target the
  AVX2 baseline (Haswell, 2013+), configured in `.cargo/config.toml`. The
  SIMD paths in `jixel` and `ssimu2-lite` still dispatch at runtime; drop the
  flags to build for older CPUs.

## Building from source

**Prerequisites:** CMake 3.20+, a C++20 compiler, Rust 1.95+, and Python 3.12+.

```bash
git clone --recurse-submodules https://github.com/noaione/jixelli-python
cd jixelli-python

# If you cloned without --recurse-submodules, pull jpegli-redux, highway, lcms, and libjpeg-turbo:
git submodule update --init --recursive

uv venv .venv --python 3.12
uv pip install --python .venv maturin pytest numpy pillow

cd crates/jixelli
VIRTUAL_ENV="$PWD/../../.venv" \
  uv run --no-project --python "$PWD/../../.venv" maturin develop
uv run --no-project --python ../../.venv python -m pytest -q
```

The first build compiles Highway and `jpegli-redux` via CMake, so expect it to
take a few minutes.

Code formatting and checks use `cargo fmt` and `cargo clippy` for Rust,
`.clang-format` for C++, and `ruff` + `pyrefly` for Python (configured in
`crates/jixelli/pyproject.toml`).

## License

`jixelli` is licensed under **MPL-2.0**. The bundled encoders keep their own
licenses: `jixel` is **Apache-2.0 / MIT**, and `jpegli-redux` is
**BSD-3-Clause** (see `third_party/jpegli-redux/LICENSE`).
