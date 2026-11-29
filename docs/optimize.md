# Optimizing existing files

jixelli is an encoder, but it also ships two lossless optimizers for files you
already have. Both return `bytes` and never change the decoded pixels, so they
are safe to run as a post-pass on an archive.

```python
import jixelli

with open("photo.jpg", "rb") as handle:
    optimized = jixelli.optimize_jpeg(handle.read())

with open("scan.png", "rb") as handle:
    optimized = jixelli.optimize_png(handle.read(), level=2)
```

## PNG: `optimize_png(data, level=2)`

Wraps [oxipng](https://github.com/oxipng/oxipng) and re-compresses the image
chunks without touching the pixel data:

- `level` runs from 0 (fastest) to 6 (smallest, and slow); 2 is a good default.
- Ancillary chunks (ICC, EXIF, text) are kept.
- The original bytes are returned when the optimizer cannot make the file
  smaller, so the result never grows.
- An invalid PNG raises `ValueError`.

Typical results on a Pillow-written RGB screenshot or photo are 5-20%; a file
that already went through oxipng or a similar tool barely changes.

## JPEG: `optimize_jpeg(data)`

The equivalent of `jpegtran -optimize`, implemented with the jpegli
coefficient transcoder that the encoder already uses:

1. the quantized DCT coefficients and every marker are read from the source,
2. the coefficients are written back with optimized Huffman tables and the
   smallest progressive script found by the same scan search as
   `JpegOptions(progressive_search=True)`,
3. markers (ICC, EXIF, XMP, comments) are copied byte-for-byte.

Because the coefficients are copied instead of re-quantized, decoding the
result yields exactly the same pixels. Nothing is re-encoded from RGB.

- The original bytes are returned when the rewrite would be larger, so
  jixelli's own progressive output usually comes back unchanged.
- Grayscale and YCbCr files are supported. CMYK/YCCK, 12-bit and
  arithmetic-coded (SOF9/SOF10) files raise `JpegliError`.
- Markers are preserved exactly; the JFIF and Adobe markers are not
  duplicated.

Measured on the test images: a Pillow `quality=90` baseline shrinks by about
8-14% (more at high quality), while jixelli's own progressive output gains
0-0.6% at most, which is why the optimizer never makes it bigger.

## When to use which

- New images: use `encode_jpeg` / `encode_jxl` / `encode_jhm17` and the
  `progressive_search` option; the optimizer has nothing left to gain.
- Files from other tools: run `optimize_jpeg` and `optimize_png` as a
  post-pass before archiving.
