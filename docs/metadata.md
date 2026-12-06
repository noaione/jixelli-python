# Metadata, HDR and gain maps

## EXIF and XMP in JPEG XL

jixel takes raw bytes for both. EXIF is the TIFF payload without the
`Exif\0\0` prefix that JPEG uses; Pillow produces exactly that:

```python
from PIL import Image

import jixelli

image = Image.open("photo.jpg")
pixels = image.convert("RGB").tobytes()

jxl = jixelli.encode_jxl(
    pixels,
    image.width,
    image.height,
    exif=image.getexif().tobytes(),
    xmp=image.info.get("xmp", b"<x:xmpmeta/>"),
)
```

Adding EXIF or XMP switches the output to the container framing
(`00 00 00 0C JXL `), because codestream framing has no box structure.
Inspect the result with libjxl's `jxlinfo`:

```bash
jxlinfo photo.jxl
```

## Brotli-compressed metadata

EXIF and XMP are usually XML or TIFF and compress well. With
`brotli_metadata=True` they are stored in `brob` boxes instead of `Exif`/`xml `:

```python
plain = jixelli.encode_jxl(pixels, w, h, xmp=xmp_bytes)
compressed = jixelli.encode_jxl(
    pixels,
    w,
    h,
    xmp=xmp_bytes,
    brotli_metadata=True,
    brotli_quality=9,  # 0..=11
    brotli_lgwin=22,  # 10..=24
)
assert b"brob" in compressed
```

Every conforming decoder understands `brob` boxes; the payload is decompressed
before the metadata is handed to the application. Quality 9 is a good default;
10-11 gain a little more at a noticeable encode-time cost.

## ICC profiles

```python
profile = image.info.get("icc_profile")

jxl = jixelli.encode_jxl(pixels, w, h, icc_profile=profile)
jpeg = jixelli.encode_jpeg(pixels, w, h, quality=90, icc_profile=profile)
```

- JPEG XL embeds the profile in the codestream; CMYK formats require one.
- JPEG writes it as a sequence of APP2 `ICC_PROFILE` segments. When the profile
  carries a CICP tag, jpegli derives the transfer function code from it; override
  with `cicp_transfer_function=`.

## HDR signalling

An HDR encode needs a PQ or HLG colour encoding and, optionally, the mastering
metadata:

```python
jxl = jixelli.encode_jxl(
    pq_pixels,
    w,
    h,
    format="rgb16",
    distance=1.0,
    color_space="bt2020_pq",
    intensity_target=1000.0,  # peak luminance in nits
    min_nits=0.02,  # mastering black
    relative_to_max_display=True,
    linear_below=0.0,
)
```

| Option | Meaning |
| --- | --- |
| `intensity_target` | peak display luminance; tells tone mappers how bright the content is |
| `min_nits` | mastering black level |
| `relative_to_max_display` | interpret the target relative to the display's peak |
| `linear_below` | tone-mapping `linear_below` value (0 keeps highlights linear) |

`color_space="bt2020_hlg"` is the HLG variant. For SDR content leave all of these
unset: the default sRGB encoding is correct.

## HDR gain maps

A gain map is a second, usually low-resolution image that describes how to boost an
SDR base image into an HDR rendition. JPEG XL stores it in a `jhgm` container box
together with ISO 21496-1 metadata.

The map itself is 8/10/12/16-bit gray or RGB. In practice it is computed from the
ratio between the HDR and SDR renditions:

```python
import numpy as np

import jixelli

# sdr and hdr: float arrays in 0.0..=1.0, shape (height, width, 3)
ratio = np.maximum(hdr / np.maximum(sdr, 1e-4), 1.0)
gain = np.clip(np.log2(ratio) / 2.0, 0.0, 1.0)  # 0..1 for a +2 stop headroom
gain_samples = (gain.mean(axis=2) * 255.0 + 0.5).astype(np.uint8)

metadata = jixelli.GainMapMetadata(
    max=(2.0, 2.0, 2.0),  # log2 of the largest gain
    gamma=(1.0, 1.0, 1.0),
    base_offset=(1 / 64, 1 / 64, 1 / 64),
    alternate_offset=(1 / 64, 1 / 64, 1 / 64),
    alternate_hdr_headroom=2.0,
    use_base_color_space=True,
)
gain_map = jixelli.GainMap(
    pixels=gain_samples,
    width=width,
    height=height,
    format="gray8",
    metadata=metadata,
    alternate_color_space="bt2020_pq",
)

data = jixelli.encode_jxl(sdr_samples, width, height, distance=1.0, gain_map=gain_map)
```

| Metadata field | Meaning |
| --- | --- |
| `min`, `max` | log2 of the smallest/largest gain per channel |
| `gamma` | gamma applied to the stored samples |
| `base_offset`, `alternate_offset` | normalised 0..1 offsets added before applying the gain |
| `base_hdr_headroom`, `alternate_hdr_headroom` | log2 headroom of each rendition |
| `backward_direction` | apply the map from alternate to base instead |
| `use_base_color_space` | whether the map samples live in the base colour space |
| `raw` | complete ISO 21496-1 blob; overrides every float above |

The alternate rendition can carry its own encoding and profile:

```python
gain_map = jixelli.GainMap(
    pixels=gain_samples,
    width=width,
    height=height,
    format="gray8",
    metadata=metadata,
    alternate_color_space="bt2020_pq",
    alternate_icc_profile=rec2020_profile,
)
```

Gain map dimensions do not have to match the base image, but they usually do.
`djxl` decodes the base rendition; Chrome, and viewers built on libjxl's gain map
API, show the HDR rendition.

## JPEG metadata

```python
segment = b"\xff\xe2" + (len(payload) + 2).to_bytes(2, "big") + payload

jpeg = jixelli.encode_jpeg(
    pixels,
    w,
    h,
    quality=90,
    icc_profile=profile,
    dpi=(300, 300),
    density_unit="inch",
    restart_interval=4,
    app_markers=segment,
)
```

`app_markers` is the complete set of APP segments: the JFIF and Adobe markers are
suppressed when it is used, since the caller is expected to supply everything the
file needs. Each segment must be `FF Ex`, a big-endian length that includes the two
length bytes, and then the payload.

## Fast lossless metadata

`encode_fast_lossless` accepts the same metadata and a display size:

```python
data = jixelli.encode_fast_lossless(
    pixels,
    w,
    h,
    icc_profile=profile,
    exif=image.getexif().tobytes(),
    xmp=xmp_bytes,
    intrinsic_size=(w // 2, h // 2),
)
```

## Transcoding with reconstruction data

```python
data = jixelli.transcode_jpeg_lossless(
    jpeg_bytes,
    jpeg_reconstruction=True,
    brotli_metadata=True,
)
```

The result can be turned back into the byte-identical original JPEG:

```bash
djxl photo.jxl restored.jpg
cmp photo.jpg restored.jpg && echo identical
```

## Reading and editing metadata (`jixelli.metadata`)

`jixelli.metadata` exposes the native `metagambar` metadata reader, rewriter,
and sidecar builder without importing Pillow or spawning external tools:

```python
import jixelli
from jixelli import metadata

# Read from bytes, memoryview, binary file objects, or filesystem paths
meta = metadata.read_path("photo.jpg")
artist = meta.get("IFD0:Artist")
if artist is not None:
    print(artist.value, artist.display_value)

# Rewrite using mapping shorthand or explicit Edit objects
result = jixelli.rewrite_metadata(
    open("photo.jpg", "rb").read(),
    {
        "IFD0:Artist": "Ada Lovelace",
        "XMP:Title-fr": "Bonjour",
        "IPTC:Keywords": ["rust", "python"],
    },
)
print(result.changed, len(result.data))

# Atomic on-disk update (source and destination may match)
report = metadata.rewrite_path(
    "photo.jpg",
    "photo.jpg",
    [metadata.Edit.clear_exif(), metadata.Edit.set("XMP:Creator", ["Ada"])],
    preserve_timestamps=True,
)

# Clear all writable metadata while keeping selected blocks or tags
result = metadata.rewrite(
    open("photo.jpg", "rb").read(),
    [metadata.Edit.clear_except(["ICC_Profile", "Artist"])],
)

# Batch-strip workflow matching exiftool -all= with conditional ICC retention
# ("foreign" preserves non-sRGB profiles such as Display P3 or Dot Gain)
metadata.strip_path(
    "photo.jpg",
    keep_icc=metadata.KeepIcc.FOREIGN,
    preserve_timestamps=True,
)

# Inspect whether an image carries a non-sRGB ICC profile without decoding pixels
has_foreign = metadata.has_foreign_icc_path("photo.jpg")

# Standalone metadata sidecars ("xmp", "exif", "exv", "icc", "mie")
xmp = jixelli.create_sidecar({"XMP:Title": "Sidecar"}, format="xmp")

# Selection by family-1 location, embedded document path, group, or native ID
iptc_city = meta.get(metadata.TagSelector("City", location="IPTC"))
main_only = meta.select(metadata.TagSelector("Artist", document_path=[]))
ifd0_tags = meta.select_group(metadata.MetadataGroup.IFD0)
unique = meta.unique_tags()

# Geolocation city/region enrichment using an ExifTool Geolocation.dat database
enriched = metadata.read_path(
    "photo.jpg",
    filesystem_tags=True,
    geolocation_database="/path/to/Geolocation.dat",
)

# Path policies: _original backups, create-only safety, symlink guard, and writable System tags
metadata.rewrite_path(
    "photo.jpg",
    "photo.jpg",
    {"System:FileModifyDate": "now", "IFD0:Artist": "Ada"},
    backup=True,
    follow_symlinks=False,
)

# Fault-isolated batch operations (per-item BatchResult(path, value, error))
reads = jixelli.read_metadata_batch(
    ["a.jpg", "missing.jpg"],
    geolocation_database="/path/to/Geolocation.dat",
)
rewrites = metadata.rewrite_batch(
    [("a.jpg", "a_out.jpg"), ("b.jpg", "b_out.jpg")],
    {"IFD0:Artist": "Ada"},
    backup=True,
    overwrite=False,
)
strips = metadata.strip_batch(["a_out.jpg", "b_out.jpg"], keep_icc="foreign")
```

Top-level aliases (`jixelli.read_metadata`, `jixelli.read_metadata_path`,
`jixelli.read_metadata_batch`, `jixelli.rewrite_metadata`,
`jixelli.rewrite_metadata_path`, `jixelli.rewrite_metadata_batch`,
`jixelli.strip_metadata`, `jixelli.strip_metadata_path`,
`jixelli.strip_metadata_batch`, `jixelli.has_foreign_icc`,
`jixelli.has_foreign_icc_path`, `jixelli.create_sidecar`), `BatchResult`,
`ReadOptions`, `WriteOptions`, enums (`MetadataGroup`, `MetadataByteOrder`,
`SidecarFormat`, `EditOutcome`, `KeepIcc`), and error types (`MetadataError`
subclasses) are exported directly on `jixelli`.
