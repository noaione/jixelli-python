# Changelog

All notable changes to this project are documented in this file.
The format follows Keep a Changelog, and the project adheres to Semantic Versioning.

## [Unreleased]

Nothing yet.

## [0.0.1]

Initial release.

### Added

- JPEG XL encoding through jixel, covering every format the encoder accepts:
  8/10/12/16-bit integer, float and half-float RGB, RGBA and grayscale, plus CMYK.
- JPEG encoding through the vendored jpegli-redux encoder, with libjpeg-turbo
  compatible pixel formats, 8/16-bit and float input, chroma subsampling,
  progressive levels, adaptive quantization, target-size and PSNR search.
- Perceptual quality control: a butteraugli distance or a libjpeg-style quality,
  mapped through the encoder's own quality-to-distance table.
- JPEG XL metadata: EXIF, XMP, ICC profiles, HDR intensity and tone mapping,
  Brotli-compressed metadata boxes (brob), film grain synthesis and photon noise.
- HDR gain maps written as a jhgm box, with ISO 21496-1 metadata or raw metadata
  bytes.
- Fast lossless encoding and lossless JPEG to JPEG XL transcoding.
- Pillow integration in the optional pillow extra: format detection from the
  image mode, with lazy Pillow and NumPy imports.
- Type stubs (py.typed), dict-based native entry points, rich dataclass options
  and pyo3 abi3/abi3t wheels for CPython 3.12 and newer.
