# jixelli

Python bindings for a pair of modern still-image encoders:

| Encoder | Output | Upstream |
| --- | --- | --- |
| [jixel](https://github.com/awxkee/jixel) | JPEG XL (`.jxl`) | pure-Rust JPEG XL encoder |
| [jpegli-redux](https://github.com/awxkee/jpegli-redux) | JPEG (`.jpg`) | maintained fork of Google's jpegli |

Both encoders are exposed through one package: a small dict-based native module
(`jixelli._jixelli`) and a typed Python layer with dataclass options, enums and
type stubs. Decoding is not included; use libjxl, Pillow or any other decoder.

## Install

```bash
pip install --index-url https://pypi.serik.at/simple/ jixelli

# optional Pillow helpers (pulls in Pillow and NumPy)
pip install --index-url https://pypi.serik.at/simple/ jixelli[pillow]
```

Wheels target CPython 3.12 and newer (`cp312-abi3`), free-threaded 3.14
(`cp314-cp314t`) and 3.15+ (`cp315-abi3.abi3t`), on Linux (glibc and
musl), macOS arm64 and Windows x64.

## Quickstart

```python
import jixelli

width = height = 16
# interleaved RGB, 8 bits per sample, row-major, no padding
pixels = bytes(
    value
    for y in range(height)
    for x in range(width)
    for value in (x * 16, y * 16, (x + y) * 8)
)

jxl = jixelli.encode_jxl(pixels, width, height, quality=90)
jpeg = jixelli.encode_jpeg(pixels, width, height, quality=85, chroma_subsampling="420")

open("image.jxl", "wb").write(jxl)
open("image.jpg", "wb").write(jpeg)
```

Everything returns `bytes`; the caller writes the file. Quality can be given as a
libjpeg-style `quality=` or as a butteraugli `distance=` (exactly one of the two).

With the optional Pillow extra the layout is inferred from the image mode:

```python
from PIL import Image

import jixelli

image = Image.open("photo.png").convert("RGB")
open("photo.jxl", "wb").write(jixelli.pillow.encode_jxl(image, distance=1.0))
open("photo.jpg", "wb").write(jixelli.pillow.encode_jpeg(image, quality=90))
```

## What you get

### JPEG XL (jixel)

- 24 pixel layouts: RGB/RGBA/gray/gray-alpha at 8, 10, 12 and 16 bits, float and
  half-float, plus 8/16-bit CMYK.
- Lossless, near-lossless and lossy (VarDCT) encoding, or forced modular lossy.
- All seven jixel effort tiers, progressive multi-pass encoding, patches, splines,
  dots, ink layers, vector and crop frames, learned rate modelling.
- EXIF, XMP and ICC metadata, Brotli-compressed metadata boxes, HDR intensity and
  tone mapping, film grain synthesis and photon noise.
- HDR gain maps (ISO 21496-1) written into a `jhgm` container box.
- Fast lossless encoding and lossless JPEG to JPEG XL transcoding.

### JPEG (jpegli-redux)

- 21 input layouts, mirroring libjpeg-turbo's colour spaces, at 8 bits, 16 bits
  and float.
- Quality by libjpeg-style quality, butteraugli distance, target file size or PSNR
  search.
- 4:4:4, 4:4:0, 4:2:2 and 4:2:0 chroma subsampling, automatic RGB output at high
  quality, progressive scan scripts.
- Adaptive quantization, visual energy correction, energy-based RDOQ, Wasserstein
  quantization, sharp YUV and standard Annex K tables.
- ICC profiles, CICP transfer function detection, custom APP markers, JFIF/Adobe
  markers, DPI and restart intervals.

## Documentation

| Document | Contents |
| --- | --- |
| [Quickstart](docs/quickstart.md) | install, buffers, first encode, errors, threads |
| [Options](docs/options.md) | every option, with types, defaults and CLI equivalents |
| [Pixel formats](docs/formats.md) | accepted layouts and buffer sizing |
| [Metadata and HDR](docs/metadata.md) | EXIF/XMP/ICC, Brotli, gain maps, HDR |
| [How it works](docs/how-it-works.md) | architecture, build, GIL strategy, wheels |
| [Releasing](docs/releasing.md) | workflows, secrets and the release process |

## Options at a glance

| Option | Used by | Default | Meaning |
| --- | --- | --- | --- |
| `quality` | both | none | libjpeg-style quality, JXL is `(0, 100]` |
| `distance` | both | `1.0` (JXL) | butteraugli distance, lower is better |
| `lossless` | JXL | `False` | modular lossless encoding |
| `speed` | JXL | jixel's `fast` tier | effort tier, `ultra_fast` .. `extra_slow` |
| `progressive_level` | JPEG | `2` | 0 sequential, 1/2 progressive scan scripts |
| `chroma_subsampling` | JPEG | `"auto"` | 444, 440, 422, 420 or automatic |
| `grain` | JXL | `"off"` | `off`, `auto` or `measured` |
| `brotli_metadata` | JXL | `False` | compress EXIF/XMP into `brob` boxes |

The full surface (60+ options per encoder) is in [docs/options.md](docs/options.md).

## Requirements and limits

- Encoding only; nothing decodes JPEG XL or JPEG.
- JPEG XYB (`cjpegli --xyb`) is not supported: the fork never writes the XYB
  ICC profile.
- Float gray-alpha is not available in jixel, so `graya_f32` and `graya_f16`
  do not exist.
- JPEG output is always 8 bits per sample; 16-bit and float inputs are converted.
- CMYK JPEG XL needs an ICC profile; CMYK JPEG always gets an Adobe APP14 marker.
- `jfif=` defaults to `True`, unlike cjpegli which only writes the marker
  when asked.
- No source distribution is published: the encoder sources live in a git
  submodule that would not be packaged.

## Building from source

```bash
git clone --recurse-submodules https://github.com/noaione/jixelli-python
cd jixelli-python

# jpegli-redux and its nested submodules (highway, lcms, libjpeg-turbo)
git submodule update --init --recursive

# CMake 3.20+, a C++20 compiler, Rust 1.95+ and Python 3.12+
uv venv .venv --python 3.12
uv pip install --python .venv maturin pytest numpy pillow

cd crates/jixelli
VIRTUAL_ENV=../../.venv uv run --no-project --python ../../.venv maturin develop
uv run --no-project --python ../../.venv python -m pytest -q
```

The first build compiles highway, libjpeg-turbo, lcms and jpegli; expect a few
minutes. Rust formatting uses `cargo fmt`, C++ uses the repository
`.clang-format`, Python uses `ruff` and `pyrefly` (configs are in
`crates/jixelli/pyproject.toml`).

## License

MPL-2.0. The bundled encoders keep their own licences: jixel is Apache-2.0/MIT,
jpegli-redux is BSD-3-Clause (see `third_party/jpegli-redux/LICENSE`).
