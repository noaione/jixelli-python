# lukisan

![rust powered](https://img.shields.io/badge/_-rust_powered-%23F74C00?logo=rust&labelColor=%23000)
![python minimum](https://img.shields.io/python/required-version-toml?tomlFilePath=https%3A%2F%2Fraw.githubusercontent.com%2Fnoaione%2Flukisan-python%2Frefs%2Fheads%2Fmaster%2Fcrates%2Flukisan%2Fpyproject.toml)
![version](https://img.shields.io/endpoint?url=https%3A%2F%2Fpypi.serik.at%2Fapi%2Fbadges%2Fversion%2Flukisan)
[![License](https://img.shields.io/github/license/noaione/lukisan-python)](https://github.com/noaione/lukisan-python/blob/master/LICENSE)
[![CI](https://github.com/noaione/lukisan-python/actions/workflows/ci.yml/badge.svg)](https://github.com/noaione/lukisan-python/actions/workflows/ci.yml)

Encode **JPEG XL** and **JPEG** images directly from Python pixel buffers — fast,
deterministic, and self-contained.

`lukisan` wraps eight still-image encoders in a single typed Python package:

| Format | Encoder | Upstream |
| --- | --- | --- |
| JPEG XL (`.jxl`) | [jixel](https://github.com/awxkee/jixel) | Pure-Rust JPEG XL encoder |
| JPEG (`.jpg`) | [jpegli-redux](https://github.com/Galaxy4594/jpegli-redux) | Maintained C++ fork of Google's jpegli |
| JPEG (`.jpg`) | [jhm17](https://github.com/awxkee/jhm17) | Pure-Rust JPEG encoder with RDO |
| AVIF (`.avif`) | [maroontree](https://github.com/awxkee/maroontree) | Pure-Rust AV1 still-image encoder |
| AVIF (`.avif`) | [libaom](https://aomedia.googlesource.com/aom) | The reference AV1 encoder, with colour conversion and the container done in Rust |
| PNG (`.png`) | [image-png](https://github.com/image-rs/image-png) | Pure-Rust PNG writer on zlib-rs |
| TIFF (`.tif`) | [image-tiff](https://github.com/image-rs/image-tiff) | Pure-Rust TIFF writer |
| WebP (`.webp`) | [libwebp](https://chromium.googlesource.com/webm/libwebp) | Google's reference WebP encoder |

Everything is **encoding only**: you pass an interleaved pixel buffer (or a Pillow
`Image`) and get `bytes` back. If you need decoding, pair it with `libjxl`,
Pillow, or any decoder you already use.

## Installation

`lukisan` is published on the [serik.at package index](https://pypi.serik.at/simple/):

```bash
pip install --index-url https://pypi.serik.at/simple/ lukisan
```

To encode `PIL.Image.Image` objects directly without converting pixel buffers by
hand, install the `pillow` extra (which pulls in Pillow and NumPy):

```bash
pip install --index-url https://pypi.serik.at/simple/ "lukisan[pillow]"
```

**Supported environments:**
- **Python:** CPython 3.12+ (including free-threaded 3.14t and 3.15t)
- **Platforms:** Linux `x86_64` (glibc and musl), macOS `arm64`, and Windows `x64`

## Quickstart

### With Pillow

With `lukisan[pillow]`, the pixel format is inferred automatically from the image
mode:

```python
from pathlib import Path
from PIL import Image
import lukisan

image = Image.open("photo.png").convert("RGB")

Path("photo.jxl").write_bytes(lukisan.pillow.encode_jxl(image, distance=1.0))
Path("photo.jpg").write_bytes(lukisan.pillow.encode_jpeg(image, quality=90))
Path("photo-jhm17.jpg").write_bytes(lukisan.pillow.encode_jhm17(image, quality=90))
```

Importing `lukisan` never imports Pillow or NumPy until you touch
`lukisan.pillow`.

### With raw buffers or NumPy

Without Pillow, pass any contiguous row-major buffer (`bytes`, `bytearray`,
`memoryview`, `array.array`, or a NumPy `ndarray`) along with `width` and
`height`:

```python
from pathlib import Path
import lukisan

width, height = 64, 64
# Interleaved 8-bit RGB, row-major, no padding
pixels = bytes([128, 64, 32] * (width * height))

# Lossy and lossless JPEG XL
Path("out.jxl").write_bytes(lukisan.encode_jxl(pixels, width, height, quality=90))
Path("lossless.jxl").write_bytes(lukisan.encode_jxl(pixels, width, height, lossless=True))

# JPEG with 4:2:0 chroma subsampling
Path("out.jpg").write_bytes(lukisan.encode_jpeg(pixels, width, height, quality=85, chroma_subsampling="420"))
```

For quality control, specify either `quality=` (libjpeg-style) or `distance=`

The same buffer also feeds the alternative JPEG encoder, which has its own
option set and the same dataclass pattern:

```python
jhm17_bytes = lukisan.encode_jhm17(pixels, width, height, quality=90, polish="trellis_greedy")
```

AVIF comes from maroontree and takes the same interleaved buffers (8-bit bytes,
or 16-bit samples for `bit_depth=10` and `12`):

```python
avif_bytes = lukisan.encode_maroontree(pixels, width, height, quality=60, format="rgb")
```

libaom is the second AVIF encoder, with its own option set (`speed` 0 to 9;
`tune` defaults to `"iq"`, as in libavif):

```python
avif_bytes = lukisan.encode_libaom(pixels, width, height, quality=60, speed=6)
```
(butteraugli distance, where lower means higher fidelity) — never both.

### Reusable options and JPEG transcoding

Every entry point accepts either keyword arguments or a reusable dataclass
(`JxlOptions`, `JpegOptions`, `Jhm17Options`, `MaroontreeOptions`, `LibaomOptions`, `FastLosslessOptions`,
`TranscodeOptions`):

```python
import lukisan

opts = lukisan.JxlOptions(distance=1.0, speed=lukisan.Speed.SLOW, progressive=True)
jxl_bytes = opts.encode(pixels, width, height)

# Losslessly recompress an existing JPEG into JPEG XL (reversible back to identical JPEG)
jpeg_bytes = lukisan.encode_jpeg(pixels, width, height, quality=90)
transcoded = lukisan.transcode_jpeg_lossless(jpeg_bytes, jpeg_reconstruction=True)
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

### JPEG (`jhm17`)

- **Pure-Rust encoder:** No C bridge, 8-bit interleaved input in nine layouts
  (RGB, RGBA, BGR, BGRA, grayscale, YCbCr, CMYK, YCbCrK).
- **Rate-distortion tuning:** Rate-distortion optimized quantization (on by
  default), a choice of nine quantization tables, per-component step tuning,
  deadzone and adaptive chroma scaling.
- **Entropy and scans:** Optimized Huffman tables, arithmetic coding
  (SOF9/SOF10), sequential or standard/optimized/spectral progressive layouts,
  and restart markers.
- **Coefficient polish:** Optional decoder-feedback polish judged by
  SSIMULACRA2 and ColorVideoVDP for the smallest files, at a large time cost.

### Python ergonomics

- **Zero-copy & GIL-free:** Read-only buffers (`bytes`, read-only NumPy arrays)
  are read in place without copying; writable buffers are copied once. The GIL
  is released during encoding, scaling across threads and free-threaded Python.
- **Deterministic:** Identical inputs and options always produce byte-for-byte
  identical output.
- **Typed API:** Frozen dataclasses, `StrEnum` choices, structured exceptions
  (`EncodeError`, `JxlEncodeError`, `JpegliError`), and complete `.pyi` stubs.

### Optimizers

- **`optimize_png(data, options=None, **overrides)`:** re-compresses an
  existing PNG with [oxipng](https://github.com/oxipng/oxipng), losslessly.
  Every oxipng knob is exposed: `level`, `filters`, `interlace`, the four
  reductions, `strip`, `deflate` (`libdeflater`/`zopfli`), `compression`,
  `timeout` and more. Never returns a larger file.
- **`optimize_jpeg(data, options=None, **overrides)`:** the
  `jpegtran -optimize` equivalent, built on the jpegli coefficient
  transcoder: optimized Huffman tables plus the smallest progressive
  script, with marker copying per category (`keep_icc`, `keep_exif`,
  `keep_xmp`, `keep_comments`), `restart_interval`, `progressive_level` and
  custom `scan_script`. lukisan's own output usually comes back unchanged
  because it is already optimal.
- Both take an options object (`PngOptimizeOptions` / `JpegOptimizeOptions`)
  or keyword arguments, like the encoders.

See [docs/optimize.md](docs/optimize.md).

## Metrics

`lukisan.ssimulacra2` scores two decoded RGB images with
[SSIMULACRA2](https://github.com/awxkee/ssimu2-lite) — the same metric `jixel`
tunes for when `arbiter="ssimulacra2"`. It is encoder agnostic, so it
scores JPEG XL output, JPEG output, or anything you decoded elsewhere.

```python
import lukisan

score = lukisan.ssimulacra2(reference, distorted, width, height)  # rgb8
score = lukisan.ssimulacra2(ref16, dist16, width, height, format="rgb16")  # or rgb_f32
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
| `progressive_search` | JPEG | `False` | Run mozjpeg's scan-script search on quantized DCT coefficients |
| `chroma_subsampling` | JPEG | `"auto"` | `444`, `440`, `422`, `420`, or automatic |
| `rdo` | jhm17 | `True` | Rate-distortion optimized quantization |
| `polish` | jhm17 | `"off"` | Decoder-feedback polish (`greedy`/`trellis`/`trellis_greedy`) |
| `grain` | JXL | `"off"` | Film grain synthesis (`off`, `auto`, or `measured`) |
| `brotli_metadata` | JXL | `False` | Compress EXIF/XMP boxes with Brotli (`brob`) |

See [docs/options.md](https://github.com/noaione/lukisan-python/blob/master/docs/options.md)
for the complete option reference.

## Documentation

| Guide | What's inside |
| --- | --- |
| [Quickstart](https://github.com/noaione/lukisan-python/blob/master/docs/quickstart.md) | Installation, the buffer contract, error handling, and threading |
| [Options](https://github.com/noaione/lukisan-python/blob/master/docs/options.md) | Every JXL and JPEG option with types, defaults, and CLI equivalents |
| [Pixel formats](https://github.com/noaione/lukisan-python/blob/master/docs/formats.md) | All 24 JXL, 21 jpegli and 9 jhm17 layouts and buffer sizing |
| [Metadata & HDR](https://github.com/noaione/lukisan-python/blob/master/docs/metadata.md) | EXIF, XMP, ICC, Brotli boxes, HDR signalling, and gain maps |
| [How it works](https://github.com/noaione/lukisan-python/blob/master/docs/how-it-works.md) | Crate architecture, C++ bridge, GIL handling, and wheel flavours |
| [Metrics](https://github.com/noaione/lukisan-python/blob/master/docs/metrics.md) | SSIMULACRA2 scoring of decoded images |
| [Releasing](https://github.com/noaione/lukisan-python/blob/master/docs/releasing.md) | CI workflows, index configuration, and release checklist |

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
- **maroontree is pinned to a git revision:** the AVIF encoder is a git
  dependency at a fixed commit because its API still moves, and gain maps are
  not exposed yet.
- **libaom needs nasm on x86-64:** the vendored libaom assembles its x86
  kernels with nasm (arm64 needs nothing). Install it before building from
  source on x86-64 Linux or Windows.
- **jhm17 is 8-bit only:** the pure-Rust JPEG encoder
  takes byte buffers and dimensions up to 65535; use `encode_jpeg` for 16-bit
  and float input.
- **Arithmetic JPEG is picky:** `arithmetic_coding=True` produces valid
  SOF9/SOF10 files that `djpeg` and ImageMagick read, but Pillow's bundled
  decoder fails once the image no longer fits its read buffer.
- **Polish is slow:** `polish` decodes the image inside the encoder to judge
  coefficient moves, around 6-9 seconds per megapixel versus milliseconds.

## Building from source

**Prerequisites:** CMake 3.20+, a C++20 compiler, Rust 1.95+, and Python 3.12+; nasm on x86-64.

```bash
git clone --recurse-submodules https://github.com/noaione/lukisan-python
cd lukisan-python

# If you cloned without --recurse-submodules, pull jpegli-redux, highway, lcms, libjpeg-turbo, and libaom:
git submodule update --init --recursive

uv venv .venv --python 3.12
uv pip install --python .venv maturin pytest numpy pillow

cd crates/lukisan
VIRTUAL_ENV="$PWD/../../.venv" \
  uv run --no-project --python "$PWD/../../.venv" maturin develop
uv run --no-project --python ../../.venv python -m pytest -q
```

The first build compiles Highway and `jpegli-redux` via CMake, so expect it to
take a few minutes.

Code formatting and checks use `cargo fmt` and `cargo clippy` for Rust,
`.clang-format` for C++, and `ruff` + `pyrefly` for Python (configured in
`crates/lukisan/pyproject.toml`).

## License

`lukisan` is licensed under **MPL-2.0** (see `LICENSE`). Third-party licenses
for the bundled libraries are collected in `licenses/` (and inside every
wheel's `.dist-info/licenses/` directory):

- `jixel`, `jhm17`, `maroontree`, `yuv` (yuvutils-rs), `ssimu2-lite`, `cvvdp-lite`, `msssim-lite`: **BSD-3-Clause OR Apache-2.0**
- `libaom`: **BSD-2-Clause** with the AOM patent license (see `licenses/libaom.txt`)
- `jpegli-redux`: **BSD-3-Clause** (see `third_party/jpegli-redux/LICENSE`)
- `highway`: **Apache-2.0 OR BSD-3-Clause**
- `libjpeg-turbo`: **IJG / Modified BSD-3-Clause** (this software is based in part on the work of the Independent JPEG Group)
- `brotli`: **BSD-3-Clause OR MIT**
- `png` (image-png): **MIT OR Apache-2.0** (see `licenses/image-png.txt`)
- `tiff` (image-tiff): **MIT** (see `licenses/image-tiff.txt`)
- `libwebp`: **BSD-3-Clause** with a patent grant (see `licenses/libwebp.txt`), built through `libwebp-sys` (**MIT**)
