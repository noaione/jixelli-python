# Quickstart

This page takes you from `pip install` to encoded files, explains the buffer
contract and lists what can go wrong.

## Install

```bash
pip install --index-url https://pypi.serik.at/simple/ jixelli
pip install --index-url https://pypi.serik.at/simple/ jixelli[pillow]   # optional helpers
```

Python 3.12 or newer. Check the build:

```python
import jixelli

print(jixelli.__version__)  # 0.0.4
print(jixelli.__build_info__)  # jixelli, jpegli, git sha, libjpeg version, python
print(jixelli.jpegli_version())  # JpegliVersion(version='0.1.0', ...)
```

If Pillow is missing, `import jixelli` still works: Pillow and NumPy are only
imported by `jixelli.pillow`, on first use.

## The buffer contract

Every encoder takes the pixels as an existing Python buffer plus explicit
dimensions; nothing needs to be copied by you:

- one flat, row-major, interleaved sequence of samples, channels in the format's
  order, no padding or stride;
- `width * height * channels` samples, no trailing data;
- C-contiguous, with a NumPy-style dtype that matches the format;

| Format family | Accepted buffers |
| --- | --- |
| 8-bit (`rgb8`, `rgba8`, `gray8`, `cmyk8`, ...) | `bytes`, `bytearray`, `memoryview`, `array("B")`, NumPy `uint8` |
| 10/12/16-bit (`rgb16`, `gray12`, `cmyk16`, ...) | `array("H")`, NumPy `uint16` (binary data is little-endian) |
| float (`rgb_f32`, `gray_f32`, ...) | `array("f")`, NumPy `float32` (values in 0.0..=1.0) |

Plain `bytes` only works for 8-bit formats, because its buffer format is `B`.
For a 16-bit format pass an `array("H")` or a NumPy `uint16` array; a `bytes` object is
rejected with `TypeError: expected a C-contiguous buffer of 16-bit unsigned samples`.

Read-only buffers (`bytes`, NumPy arrays) are read in place. Writable buffers
(`bytearray`, NumPy arrays) are copied once, so prefer `bytes` for hot paths.
The GIL is released for the whole encode.

```python
import array

import numpy as np

wide = array("H", [0] * (8 * 8 * 3))  # 8x8 RGB, 16 bits
float_pixels = np.zeros((8, 8, 3), np.float32)  # 8x8 RGB, float
```

Non-contiguous arrays (slices, transposes) are rejected; call
`np.ascontiguousarray` first.

## Encode JPEG XL

```python
import jixelli

width = height = 32
pixels = bytes(
    value for y in range(height) for x in range(width) for value in ((x * 8) % 256, (y * 8) % 256, ((x + y) * 4) % 256)
)

lossy = jixelli.encode_jxl(pixels, width, height, quality=90)
lossless = jixelli.encode_jxl(pixels, width, height, lossless=True)

open("lossy.jxl", "wb").write(lossy)
open("lossless.jxl", "wb").write(lossless)
```

The result is either a bare codestream (starts with `FF 0A`) or a container
(starts with `00 00 00 0C` `JXL `). Metadata, gain maps and some wide-bit-depth
paths use the container; both are valid `.jxl` files.

Verify with the libjxl tools; a lossless encode round-trips exactly:

```bash
djxl lossless.jxl lossless.png
```

```python
from PIL import Image

assert Image.open("lossless.png").convert("RGB").tobytes() == pixels
```

## Encode JPEG

```python
import jixelli

jpeg = jixelli.encode_jpeg(pixels, 32, 32, quality=85, chroma_subsampling="420")
open("image.jpg", "wb").write(jpeg)

# or aim at a file size / a PSNR instead of a quality
small = jixelli.encode_jpeg(pixels, 32, 32, target_size=4000)
sharp = jixelli.encode_jpeg(pixels, 32, 32, psnr_target=42.0)
```

## Encode AVIF with maroontree

The pure-Rust AV1 encoder writes a complete AVIF file:

```python
import jixelli

avif = jixelli.encode_maroontree(pixels, 32, 32, quality=60)
fast = jixelli.encode_maroontree(pixels, 32, 32, speed="fast", chroma="444")
```

See [options.md](options.md) for the full list.

## Encode AVIF with libaom

The reference AV1 encoder takes the same buffers:

```python
import jixelli

avif = jixelli.encode_libaom(pixels, 32, 32, quality=60)
sharp = jixelli.encode_libaom(pixels, 32, 32, quality=80, speed=4)
old = jixelli.encode_libaom(pixels, 32, 32, tune="psnr")  # libaom's own default
```

See [options.md](options.md) for the full list. Building from source on x86-64
needs nasm, because libaom assembles its x86 kernels.

## Encode JPEG with jhm17

The pure-Rust JPEG encoder takes the same buffers, has its own option set and
defaults to quality 90 with the optimized progressive script:

```python
import jixelli

jpeg = jixelli.encode_jhm17(pixels, 32, 32, quality=90)
smallest = jixelli.encode_jhm17(pixels, 32, 32, polish="trellis_greedy")
```

`polish` is much slower than a plain encode and only applies to `format="rgb"`
with 4:4:4 or 4:2:0 sampling. See [options.md](options.md) for the full list.

JPEG output is baseline (`progressive_level=0`) or progressive (level 1 or 2,
default 2), always 8 bits per sample.

## Options: keywords or an object

Every entry point accepts either keyword options or a prebuilt options object,
never both:

```python
import jixelli

# keywords
data = jixelli.encode_jxl(pixels, 32, 32, distance=1.0, speed="slow")

# object, reusable
options = jixelli.JxlOptions(distance=1.0, speed=jixelli.Speed.SLOW, progressive=True)
data = options.encode(pixels, 32, 32)

# the native dict protocol is public as well
data = jixelli._jixelli.encode_jxl(pixels, 32, 32, options.to_native())
```

Unknown names raise `TypeError`; invalid values raise `ValueError`. The full
list is in [options.md](options.md).

## Pillow integration

```python
from PIL import Image

import jixelli

image = Image.open("photo.png").convert("RGB")

# the pixel format is derived from the image mode (RGB -> rgb8)
jxl = jixelli.pillow.encode_jxl(image, distance=1.0)
jpeg = jixelli.pillow.encode_jpeg(image, quality=90)
jhm17 = jixelli.pillow.encode_jhm17(image, quality=90)

print(jixelli.pillow.format_from_image(image))  # rgb8
print(jixelli.pillow.format_from_image(image, jpeg=True))  # rgb
print(jixelli.pillow.format_from_image(image, jhm17=True))  # rgb
```

`L`, `LA`, `RGB`, `RGBA`, `CMYK`, `I;16` and `F` map directly; palette, `1`,
`LAB`, `HSV` and `YCbCr` images are converted first. Passing a mismatched
`format=` explicitly raises `ValueError`.

jhm17 reads 8-bit layouts only: `L`, `RGB`, `RGBA`, `CMYK` and `YCbCr` map
directly (alpha is dropped), `LA` is converted to `L`, and `I;16`/`F` raise
`ValueError`. Asking for both `jpeg=True` and `jhm17=True` raises `TypeError`.

## HDR gain map in ten lines

```python
import jixelli

width = height = 64
sdr = bytes([128] * (width * height * 3))
gain = jixelli.GainMap(pixels=bytes([32] * (width * height)), width=width, height=height)

data = jixelli.encode_jxl(sdr, width, height, distance=1.0, gain_map=gain)
open("hdr.jxl", "wb").write(data)
```

The output is always a container with a `jhgm` box. See
[metadata.md](metadata.md) for real metadata and the alternate rendition.

## Errors

| Exception | Raised for |
| --- | --- |
| `TypeError` | wrong buffer type/dtype, unknown option, wrong option type |
| `ValueError` | out-of-range option, buffer length mismatch, zero dimensions |
| `jixelli.JxlEncodeError` | jixel refused the input |
| `jixelli.JpegliError` | jpegli failed; also has `.code` and `.message` |

Every encoder exception subclasses `jixelli.EncodeError`.

```python
try:
    jixelli.encode_jpeg(pixels, 32, 32, quality=0)
except ValueError as error:
    print(error)  # quality must be in 1..=100
```

## Threads and determinism

Encodes are independent and deterministic: the same input and options produce the
same bytes. The GIL is released while encoding, so a thread pool scales, including
on the free-threaded builds.

```python
from concurrent.futures import ThreadPoolExecutor

import jixelli

with ThreadPoolExecutor() as pool:
    results = list(pool.map(lambda _: jixelli.encode_jxl(pixels, 32, 32), range(8)))

assert len(set(results)) == 1
```

`num_threads` controls the encoder's own workers, not Python threads.

## Next

- [options.md](options.md) for every knob
- [formats.md](formats.md) for layouts and buffer sizes
- [metadata.md](metadata.md) for EXIF, XMP, ICC, Brotli and gain maps
- [how-it-works.md](how-it-works.md) for the build and the C++ bridge
