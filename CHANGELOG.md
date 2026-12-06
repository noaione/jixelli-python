# Changelog

All notable changes to this project are documented in this file.
The format follows [Keep a Changelog](https://keepachangelog.com/), and the
project adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- **Metadata editing (`metagambar`):**
  - Reads CinemaDNG SMPTE time codes and extracts DNG linearization tables
    in the same form as ExifTool.
  - Reads Print Image Matching data in camera MakerNotes and uses the raw
    frame dimensions for Minolta MRW image-size composites.
  - Converts Canon MakerNote timestamps and raw white-balance words, and
    displays numeric picture-style settings.
  - Reads FujiFilm RAF sensor metadata from the FujiIFD and RAFData
    directories, including as-shot white balance and distortion parameters.
  - Converts Pentax PEF sensor dimensions, white-balance presets and Kelvin gains.
  - Recognizes JPEG-based THM thumbnails and Insta360 INSP photos by extension.
  - Reads FLIR FPF thermal image headers and exposes their metadata in the
    `FLIR` group.
  - Rewrites EXIF, XMP, IPTC, and ICC metadata in Minolta MRW files, including
    TTW segments with a preview outside the MakerNote.
  - Reads Nikon NRW thumbnails and secondary images and converts Nikon
    white balance, retouch history, and Picture Control settings.
  - Reads Lytro LFP and LFR metadata and extracts JSON blocks and JPEG previews.
  - Reads EOS-1D RAW capture dimensions, shutter counts, focus points, and
    personal functions, and extracts Canon tone and white-balance tables.
  - Reads Kodak DCR and KDC camera metadata from KodakIFD and its text records.
  - Batch metadata workflows (`read_batch`, `rewrite_batch`, `strip_batch` on
    `jixelli.metadata` and `*_metadata_batch` aliases on `jixelli`, returning
    `BatchResult` per path) plus `metagambar::read_batch` and
    `rewrite_batch`.
  - Filesystem publication policies on `rewrite_path`, `strip_path`, and
    batch writes (`backup`, `overwrite`, `follow_symlinks`, alongside
    `metagambar::PathOptions`), plus writable `System:FileModifyDate`
    (set/shift/`"now"`) and Unix `System:FilePermissions`.
  - Optional `Geolocation.dat` city enrichment via
    `ReadOptions.geolocation_database` (`geolocation_database=...` in Python).
  - Expanded tag selection (`TagSelector` `location` and `document_path`
    filters, plus `Metadata.select_group`, `select_by_id`, `get_by_id`, and
    `unique_tags`), added `MetadataGroup.POST_SCRIPT`, `PDF`, and
    `PDF_UPDATE`, fixed misaligned docstrings on `ReadOptions`, and matched
    ExifTool 13.64 tie-breaking priority and XMP/XML/LensID composites.
  - In-place Python metadata edits preserve permissions and keep the original
    file when the edit reports no change.
  - Path reads can opt into filesystem pseudo-tags for the filename, size,
    timestamps and available permissions.
  - Reads ON1 preset JSON metadata and exposes embedded settings as bytes.
  - Reads Capture One settings from COS and NEWER sidecars.
  - Reads MRC image headers and FEI microscope metadata, including optional per-frame extraction.
  - Reads XML metadata from CZI and LIF microscopy images and Nikon NKA adjustments.
  - Reads iTunes Cover Flow metadata and extracts embedded artwork from ITC files.
  - Reads FITS primary headers and Portable FloatMap image metadata.
  - Reads DICOM and ACR-NEMA metadata for `ACR`, `DC3`, `DCM`, `DIC` and
    `DICM`, including implicit, big-endian and deflated datasets.
  - Reads MSF3 image sequences, including picture-track metadata. MSF3 edits
    return the same refusal as ExifTool 13.64.
  - Reads SEAL metadata in JPEG, TIFF, XMP, PNG, WebP, HEIF, AVIF, Netpbm and
    PDF.
  - Reads Olympus ORF/ORI, DNG camera profiles, Panasonic TIFF `RAW` and
    Canon 1D RAW files, typed from the TIFF header as ExifTool 13.64 does.
    Rewrites of these are refused for now. Files read as TIFF are retyped
    from their content (Sony ARQ as ARW, RAW compression values).
  - Sony ARW and SR2 files report the SR2Private, SR2SubIFD and SR2DataIFD
    tags, with the encrypted SR2SubIFD decrypted as the reference does.
  - Sony maker notes read Tag9402, LensSpec, PixelShiftInfo, Shutter and
    TiffMeteringImage as the reference does, and add the FocusDistance2
    composite. 16-bit maker-note rationals round to 7 digits.
  - Reads Canon DPP recipe data: VRD and DR4 files, and the full CanonVRD
    trailer of CRW files (edit data, DR4 records, IHL previews and XMP),
    under the CanonVRD family 0 group as ExifTool 13.64 does.
  - Reads CanonVRD trailers after JPEG, PSD and TIFF-based files (CR2
    included: trailers are now read after every TIFF-based file) and the
    CanonVRD block inside MIE files.
  - Nikon maker-note prints with a sign (`%+.2f`, such as FlashLevel and
    the FineTuneOpt values) now print as ExifTool does.
  - Reads FLIR thermal images: standalone FFF files (FileType FLIR), the
    first frame of SEQ sequences, and the FLIR APP1 segments of JPEG files,
    with every record ExifTool 13.64 reads (raw thermal image, camera and
    Planck values, measurements, palette, text, GPS, MeterLink and more)
    and the PeakSpectralSensitivity composite. A FLIR GPS record also gives
    Composite:GPSPosition.
  - TIFF reads no longer stop IFD0 at a HasselbladXML value that runs past
    the end of the file (Hasselblad FFF): like ExifTool, they warn
    "[minor] Error reading value ..." and read the rest of IFD0 and IFD1.
    The warnings a TIFF read gives for skipped entries are now reported.
  - TIFF reads extract the AFCP_IPTC block (tag 0x8568) as a numbered IPTC
    group.
  - Composite:LightValue is no longer computed from a list ISO (XMP's
    `exif:ISOSpeedRatings`), matching ExifTool's structured output.
  - Canon maker notes of newer bodies (CR3) now read like ExifTool 13.64:
    ImageUniqueID and LensSerialNumber in hex, BatteryType without its
    length prefix, the LensInfo counters as numbers, MPUVersion, RollAngle
    and PitchAngle in degrees, TimeZone as `+hh:mm`, ExitPupilCode, and
    values such as Clarity or AFConfigTool that ExifTool prints as
    themselves. Ricoh InternalSerialNumber is now hex too.
  - Maker-note values that ExifTool marks `PrintHex` print their unknown
    values in hex (`Unknown (0x1b)`), as ExifTool does, in every vendor.
  - Sony SRF files report the SRF0 to SRF6 maker-note directories, decrypted
    as the reference does, with SRF6's image tags under `EXIF:SRF6`.
  - Samsung SRW files read the Samsung maker notes, decrypting the
    encrypted integer fields with the camera's key, and their PreviewIFD,
    both SubIFDs, LensID and `WB_RGGBLevels` as the reference does.
  - GoPro `.gpr` files report FileType GPR rather than DNG, as the reference
    does.
  - Builds composites in ExifTool's pass order, with LensID from the
    vendor lens tables, the Canon composites, `RedBalance`/`BlueBalance` and
    `CFAPattern`.
  - Pure-Rust metadata reader, rewriter, stripper, and sidecar creator in
    `crates/metagambar` with ExifTool 13.64 parity across EXIF, XMP (including
    Extended XMP, structures, lists, lang-alt, and shifts), IPTC-IIM,
    Photoshop IRB, ICC profiles, JUMBF/C2PA manifests, trailers (`MIE`,
    `AFCP`, `FotoStation`, `PhotoMechanic`, `Vivo`, plus Google, OnePlus, and
    Samsung trailer reads), composites, and camera MakerNotes. Writable
    Photoshop resources (`CopyrightFlag`, `URL`, `GlobalAngle`,
    `GlobalAltitude`, thumbnails, resolution, `PhotoshopQuality`) and JFIF
    density.
  - Native read and write support across JPEG (`MPO`, `JPS`), Classic TIFF,
    DNG (self-contained private data), HD Photo / JPEG XR, PNG / APNG / MNG /
    JNG, GIF, WebP, Photoshop (`PSD`/`PSB`/`PSDT`), standalone `MIE` (also
    creatable), InDesign (`IND`/`INDD`/`INDT`), PostScript/EPS (`PS`, `EPS`,
    DOS EPS), PDF (and Illustrator `AI`/`AIT` in PDF form, written as
    reversible incremental updates), JPEG 2000 (`JP2`/`JPH`/`JPM`), JPEG XL (container and
    wrapped codestreams), HEIF / HEIC / AVIF / SlimHEIF (`mini`), FLIF, Netpbm
    (`PBM`/`PGM`/`PPM`), and sidecars (`XMP`, `EXIF`, `EXV`, `ICC`, `MIE`, Nikon `NKSC`/`NXD`), including
    `Edit::ClearAll` and `Edit::ClearExcept` (`ClearExif`, `JUMBF:All`,
    `Trailer:All`) and read-only extraction for legacy rasters, camera RAW,
    XML/SVG/INX, and OLE2/FlashPix compound documents.
- **Python metadata API (`jixelli.metadata`):**
  - High-level bindings (`read`, `read_path`, `rewrite`, `rewrite_path`,
    `strip`, `strip_path`, `has_foreign_icc`, `has_foreign_icc_path`,
    `create_sidecar`, and top-level aliases on `jixelli`) with `Metadata`,
    `Tag`, `Diagnostic`, `Rational`, `TagSelector`, `Edit` (including
    `Edit.clear_all()`, `Edit.clear_except(...)`, and `Edit.clear_exif()`),
    `EditPlan`, `ReadOptions`, `WriteOptions`, `WriteReport`, `WriteResult`,
    enums (`MetadataGroup`, `MetadataByteOrder`, `SidecarFormat`,
    `EditOutcome`, `KeepIcc`), atomic in-place path rewrites with
    `preserve_timestamps=True`, and `MetadataError` subclasses without
    importing Pillow or NumPy.

### Build

- **JXL**: Bump jixel to 0.5.15

## [0.0.5] - 2026-12-01

### Added

- **JPEG `threads`:** `encode_jpeg` / `JpegOptions` and `optimize_jpeg` / `JpegOptimizeOptions`
  now accept `threads` (`None` or `0` for auto, `1` for serial) to cap worker threads used when
  `progressive_search` evaluates scan scripts in parallel, producing bit-identical output faster
  on multi-core CPUs.

### Build

- **JPEG**: Bump jpegli-redux to 0.2.0 pin.
  This version has way more speed-up for some stuff which should encode faster (around 1.3-1.6x)

## [0.0.4] - 2026-11-30

### Added

- **JPEG `yuv`:** with RGB input, jpegli writes an RGB JPEG (component ids R, G, B) at
  `quality=100` on its own. `yuv=True` keeps YCbCr there, like cjpegli's `--yuv`. It cannot
  be combined with `rgb=True`.

### Changed

- **JPEG XL `progressive`:** it is now the shortcut for cjxl's `-p`: `qprogressive_ac`,
  `progressive_dc`, `group_order="center_first"` and `patches=False`, each of which still
  yields to an explicit value. The old meaning (shift-split AC passes, or the Squeeze
  transform for lossless) is the new `qprogressive_ac` option, so
  `progressive=True` now also writes a progressive DC frame and center-first groups.
- **jpegli:** Re-pin to commit `4f4283de4c8a9fa18069017cf5e0b96a7534d78a`

### Added

- **AVIF encoding (`libaom`):**
  - `quality` follows libavif 1.4.2: its `tune=iq` lookup table by default (60 is
    quantizer 30) and the linear map for other tunes, so the same quality gives
    the same size and score as `avifenc` (within about 1% on one photo).
  - `tiling` picks an automatic tile layout: `none` (default, best compression),
    `libavif` (what avifenc does by default) or `libaom` (libaom's auto tiles).
  - `encode_libaom(...)` and `LibaomOptions` encode through the vendored libaom
    v3.15.3 (`jixelli.__build_info__["libaom"]` reports the version). Colour
    conversion (BT.601, BT.709, BT.2020 or identity, full range) and the AVIF
    container are done in Rust (colour conversion through yuvutils-rs), with alpha, ICC, Exif, orientation and light
    level.
  - 8, 10 and 12-bit input in 4:2:0, 4:2:2 and 4:4:4 with `quality`, `speed`,
    `tune` (default `iq`, as in libavif; also `ssimulacra2`) and the main
    libaom tuning controls.
  - `LibaomError` is raised on encoder failure; unknown options raise
    `TypeError` and out-of-range values raise `ValueError`.
  - Building on x86-64 needs nasm.
- **AVIF encoding (`maroontree`):**
  - `encode_maroontree(...)` and `MaroontreeOptions` write AVIF from gray,
    gray+alpha, RGB and RGBA buffers at 8, 10 or 12 bits, with alpha, ICC,
    Exif, orientation, light level and colour signalling.
  - `codec="av2"` writes an experimental AV2 bitstream; the AV1-only options
    raise `ValueError` with it.
  - `MaroontreeError` is raised on encoder failure; unknown options raise
    `TypeError` and out-of-range values raise `ValueError`.
  - maroontree is pinned to a git revision.
  - Documentation in `docs/options.md`, `docs/formats.md`, `docs/quickstart.md`
    and `docs/how-it-works.md`.

## [0.0.3] - 2026-11-29

### Added

- **Lossless optimizers:**
  - `optimize_png(data, options=None, **overrides)` re-compresses an existing
    PNG with oxipng and returns the original when it cannot shrink. Every
    oxipng knob is available: `level`, `filters`, `interlace`,
    `optimize_alpha`, the four reductions, `idat_recoding`, `scale_16`,
    `strip`, `deflate` (`libdeflater` or `zopfli`), `compression`,
    `zopfli_iterations`, `fast_evaluation`, `timeout`,
    `max_decompressed_size` and `fix_errors`.
  - `optimize_jpeg(data, options=None, **overrides)` is the `jpegtran
    -optimize` equivalent: the quantized coefficients of an existing JPEG are
    rewritten with optimized Huffman tables and the smallest progressive
    script, so the decoded pixels do not change. Options cover
    `progressive_search`, `progressive_level`, `scan_script`,
    `optimize_huffman`, `restart_interval` and per-category marker copying
    (`keep_icc`, `keep_exif`, `keep_xmp`, `keep_comments`). Arithmetic-coded,
    12-bit and CMYK files are rejected.

## [0.0.2] - 2026-11-29

### Added

- **Metrics (`ssimu2-lite`):**
  - `ssimulacra2(reference, distorted, width, height, format=...)` scores two
    decoded RGB images (8-bit, 16-bit, or float) on the same scale `jixel`
    tunes for with `arbiter="ssimulacra2"`.
  - Documentation guide under `docs/metrics.md`.
- **JPEG encoding (`jhm17`):**
  - Pure-Rust JPEG encoder with rate-distortion optimized quantization,
    optional decoder-feedback polish (`greedy`, `trellis`, `trellis_greedy`),
    arithmetic coding (SOF9/SOF10), and standard/optimized/spectral
    progressive layouts.
  - Nine quantization table presets, per-component step tuning, adaptive
    chroma scaling, restart markers, and the usual JPEG marker set (ICC,
    Exif, custom APP segments, DPI).
  - `encode_jhm17(...)` and `Jhm17Options` with measured defaults: quality 90,
    the optimized progressive script, the improved detection model tables
    and RDO on.
  - `jixelli.pillow.encode_jhm17(image, ...)` derives the 8-bit layout from the
    image mode, and `format_from_image(image, jhm17=True)` reports it.
  - Documentation in `docs/options.md`, `docs/formats.md` and
    `docs/how-it-works.md`.
- **JPEG progressive scripts (`jpegli`):**
  - `scan_script` accepts a custom scan list (`(components, ss, se, ah, al)`
    tuples) and validates it before the encoder sees it.
  - `progressive_search` (`bool`, default `False`) runs mozjpeg's progressive
    scan-script search over the quantized DCT coefficients in the C++ bridge
    and keeps the smallest output, preserving identical pixels.

- **The JPEG encoder no longer reads uninitialised jpegli state.**
  jpegli-redux allocates its master struct without a constructor, so
  `chroma_subsampling_set_by_cli` held allocator garbage and
  `jpegli_set_distance` read it as a `bool` (undefined behaviour, caught by
  UBSan). The bridge now initialises the flag, and the quality-100 RGB switch
  resets the sampling factors to 1x1 instead of depending on that garbage
  value.

### Fixed

- **Automatic JPEG chroma subsampling is deterministic again.** jpegli-redux
  reads an uninitialised `chroma_subsampling_set_by_cli` flag, so the auto
  path could pick 4:2:0 or 4:4:4 per call (Windows was failing the pixel
  equality check in the scan-script search test). The bridge now always sets
  the sampling factors itself: 4:2:0 at distance 1.9 and above, 4:4:4 below.

### Changed

- **x86-64 builds use the AVX2 baseline** (Haswell, 2013+) through
  `.cargo/config.toml` (`-C target-feature=+avx2,+bmi1,+bmi2,+popcnt`).
  Wheels and local x86-64 builds therefore require AVX2; `jixel` and
  `ssimu2-lite` still dispatch their SIMD paths at runtime. `fma` stays out of
  the baseline because `jixel` 0.5.14 does not compile with it as a global
  target feature.
- **The `adobe_marker` option is gone.** The bridge now derives the APP14
  marker from the final colour space exactly like jpegli: CMYK, YCCK and
  RGB output write it, YCbCr and grayscale do not. `app_markers` still
  suppresses it because the caller owns the segment list.
- **jhm17 defaults now follow the q90-q100 measurements**: automatic chroma
  subsampling switches at quality 98 (4:2:0 up to q98, 4:4:4 above), and the
  quantization table switches at q98 too (improved detection tables below,
  `psnr_hvs` above, about 10% smaller at the same SSIMULACRA2).

## [0.0.1] - 2026-11-29

Initial release.

### Added

- **JPEG XL encoding (`jixel`):**
  - 24 interleaved pixel layouts: RGB, RGBA, grayscale, and gray-alpha at 8, 10,
    12, and 16 bits, `float32`, and half-float (`f16`), plus 8/16-bit CMYK.
  - Lossy VarDCT, modular lossless, near-lossless, and `encode_fast_lossless`
    modes, with quality specified via `quality` or butteraugli `distance`.
  - All seven `jixel` effort tiers (`ultra_fast` to `extra_slow`), progressive
    encoding, and coding tools (patches, glyph templates, splines, dots,
    ink/vector layers, crop frames, and learned rate modelling).
  - EXIF, XMP, and ICC metadata support with optional Brotli (`brob`) box
    compression, HDR signalling, film grain / photon noise synthesis, and
    ISO 21496-1 HDR gain maps (`jhgm`).
  - Lossless JPEG-to-JPEG XL transcoding (`transcode_jpeg_lossless`) with
    optional byte-exact reconstruction data.
- **JPEG encoding (`jpegli-redux`):**
  - 21 input layouts matching `libjpeg-turbo` colour spaces at 8-bit, 16-bit,
    and `float32` (alpha channels are accepted and dropped).
  - Rate control by libjpeg `quality`, butteraugli `distance`, `target_size` in
    bytes, or `psnr_target` search.
  - Chroma subsampling (`444`, `440`, `422`, `420`, or `auto`), high-quality RGB
    output, progressive scan levels, Huffman optimization, adaptive quantization,
    sharp YUV, Wasserstein quantization, and Annex K tables.
  - ICC profiles, CICP transfer function detection, custom `APPn` segments,
    DPI/density units, restart intervals, and JFIF/Adobe markers.
- **Python package & Pillow integration:**
  - Dict-based native extension (`jixelli._jixelli`) paired with a typed Python
    layer (`JxlOptions`, `JpegOptions`, `FastLosslessOptions`, `TranscodeOptions`,
    `GainMap`, `GainMapMetadata`, `StrEnum` choices, structured `EncodeError`
    subclasses, and `.pyi` stubs).
  - Optional `jixelli[pillow]` extra (`jixelli.pillow`) that infers pixel
    formats from `PIL.Image.Image` modes while keeping Pillow and NumPy imports
    lazy.
  - Zero-copy reads on read-only buffers (`bytes`, read-only NumPy arrays),
    single-copy handling for writable buffers, and GIL release during encoding
    for safe multithreading.
- **Wheels, documentation & CI:**
  - Prebuilt wheels (`cp312-abi3`, `cp314-cp314t`, `cp315-abi3.abi3t`) for
    Linux (`manylinux_2_28` and `musllinux_1_2`), macOS `arm64`, and Windows
    `x64`.
  - README and documentation guides under `docs/` (`quickstart`, `options`,
    `formats`, `metadata`, `how-it-works`, `releasing`).
  - Pytest suite (with optional `djxl` round-trip verification), `ruff` and
    `pyrefly` checks, and GitHub Actions CI and release workflows.

### Notes

- `jfif` defaults to `True`, unlike `cjpegli` which only writes the JFIF marker
  when requested.
- JPEG XYB (`cjpegli --xyb`) is not supported because `jpegli-redux` never
  writes the XYB ICC profile.
- No source distribution (`sdist`) is published because the vendored encoders
  live in git submodules.
