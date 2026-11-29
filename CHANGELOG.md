# Changelog

All notable changes to this project are documented in this file.
The format follows Keep a Changelog, and the project adheres to Semantic Versioning.

## [Unreleased]

Nothing yet.

## [0.0.1]

Initial release.

### Added

#### JPEG XL (jixel)

- 24 pixel layouts: RGB, RGBA, grayscale and gray-alpha at 8, 10, 12 and 16 bits,
  float and half-float, plus 8/16-bit CMYK.
- Lossless, near-lossless and lossy (VarDCT) encoding, including forced modular
  lossy encoding.
- All seven jixel effort tiers, from `ultra_fast` to `extra_slow`, with quality
  given as a libjpeg-style quality or a butteraugli distance.
- Progressive multi-pass encoding, patches, glyph templates, splines, edge
  splines, dots, ink layers, vector layers, crop frames, function fields and
  learned rate modelling.
- Metadata: EXIF, XMP, ICC profiles, Brotli-compressed `brob` boxes, HDR intensity
  and tone mapping, film grain synthesis and photon noise.
- HDR gain maps with ISO 21496-1 metadata, written into a `jhgm` container box.
- Fast lossless encoding and lossless JPEG to JPEG XL transcoding with optional
  reconstruction data.

#### JPEG (jpegli-redux)

- 21 input layouts mirroring libjpeg-turbo's colour spaces, at 8 bits, 16 bits
  and float, with alpha channels accepted and dropped.
- Quality by libjpeg-style quality, butteraugli distance, target file size or PSNR
  search with a configurable tolerance and distance range.
- 4:4:4, 4:4:0, 4:2:2 and 4:2:0 chroma subsampling, automatic RGB output at high
  quality, progressive scan levels and Huffman optimisation.
- Adaptive quantization, visual energy correction, energy-based RDOQ, Wasserstein
  quantisation, sharp YUV downsampling, standard Annex K tables, colour-shift
  correction and libjpeg smoothing.
- ICC profiles, CICP transfer function detection, custom APP segments, JFIF and
  Adobe markers, DPI and density units, restart intervals.

#### Python package

- Dict-based native module (`jixelli._jixelli`) with a typed layer on top: keyword-only
  dataclasses, string enums, exceptions with error codes and complete type stubs.
- Optional `pillow` extra that infers the layout from a PIL image mode, with lazy
  Pillow and NumPy imports so the base package never requires them.
- Buffers are read in place when read-only and copied once when writable; the GIL
  is released for the encode.
- `cp312-abi3`, `cp314-cp314t` and `cp315-abi3.abi3t` wheels for Linux (glibc and
  musl), macOS arm64 and Windows x64.

#### Documentation

- A new README plus guides for the quickstart, every option, pixel formats,
  metadata and HDR, the internal architecture and the release process.

#### Tooling

- Pytest suite covering formats, options, metadata, gain maps, transcoding,
  buffers, validation, threads and determinism; round-trip tests use libjxl's
  `djxl` when it is installed and skip otherwise.
- `ruff` and `pyrefly` configuration, with both enforced in CI.
- GitHub Actions: reusable Rust tests, Python linting, a pytest matrix, wheel
  builds for every platform and interpreter, private-index publishing and
  GitHub releases whose body is generated from this file.

### Notes

- `jfif` defaults to `True`, unlike cjpegli which only writes the marker when asked.
- JPEG XYB (`cjpegli --xyb`) is not supported: the fork never writes the XYB ICC
  profile.
- No source distribution is published; the encoder sources are a git submodule.
