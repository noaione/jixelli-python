# Metrics

`jixelli.ssimulacra2` scores how close two decoded RGB images are, using the
SSIMULACRA2 metric from [ssimu2-lite](https://github.com/awxkee/ssimu2-lite) - the
same metric jixel tunes for when `arbiter="ssimulacra2"`.

It is encoder agnostic: score JPEG XL output, JPEG output, or anything else you
decoded with libjxl, Pillow or another decoder.

## Score

100 means identical, and anything below is progressively worse:

| Score | Meaning |
| --- | --- |
| 100 | identical |
| ~90 | visually lossless |
| ~70 | high quality |
| ~50 | medium quality |
| < 30 | low quality; very bad images go below zero |

## Signature

```python
jixelli.ssimulacra2(reference, distorted, width, height, *, format="rgb8") -> float
```

| Parameter | Meaning |
| --- | --- |
| `reference` | original image, interleaved RGB |
| `distorted` | image to score |
| `width`, `height` | dimensions of both images |
| `format` | `rgb8` (default), `rgb16` or `rgb_f32` |

Both buffers follow the usual contract: flat, row-major, three channels, C
contiguous, `width * height * 3` samples. `bytes` works for `rgb8`, while
`rgb16` and `rgb_f32` need an `array("H")`/`array("f")` or the matching NumPy
dtype. The metric needs at least 8x8 pixels and both images must have the same
size; alpha is not accepted, composite it first.

## Example

```python
import io

import jixelli
from PIL import Image

pixels = bytes(
    value
    for y in range(64)
    for x in range(64)
    for value in ((x * 4) % 256, (y * 4) % 256, ((x + y) * 2) % 256)
)

for quality in (95, 85, 60, 30):
    encoded = jixelli.encode_jpeg(pixels, 64, 64, quality=quality)
    decoded = Image.open(io.BytesIO(encoded)).convert("RGB").tobytes()
    score = jixelli.ssimulacra2(pixels, decoded, 64, 64)
    print(f"q{quality}: {score:.2f}")
```

The same works for JPEG XL:

```python
for distance in (0.5, 1.0, 2.0):
    encoded = jixelli.encode_jxl(pixels, 64, 64, distance=distance)
    # decode with djxl or any libjxl binding first
    decoded = decode_with_libjxl(encoded)
    print(distance, jixelli.ssimulacra2(pixels, decoded, 64, 64))
```

## Picking a quality target

A common loop is to encode, decode and score, and stop when the score crosses a
threshold:

```python
for distance in (0.5, 1.0, 1.5, 2.0, 3.0):
    encoded = jixelli.encode_jxl(pixels, 64, 64, distance=distance)
    score = jixelli.ssimulacra2(pixels, decode_with_libjxl(encoded), 64, 64)
    if score >= 80.0:
        break
```

The metric is single threaded and dependency free, so it is fine to call it from
a worker thread. It reads read-only buffers in place and copies writable ones,
like the encoders.
