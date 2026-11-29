"""JPEG XL encoding through the pure-Rust jixel encoder.

The entry points take an interleaved pixel buffer (anything supporting the
buffer protocol: bytes, bytearray, memoryview or a NumPy array) and return
the encoded bytes. Option objects mirror jixel's EncodeConfig; a value of
None means "leave the field untouched", so the encoder default -- including
whatever the chosen speed tier enables -- applies.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

from jixelli._jixelli import (
    encode_fast_lossless as _encode_fast_lossless,
)
from jixelli._jixelli import (
    encode_jxl as _encode_jxl,
)
from jixelli._jixelli import (
    transcode_jpeg_lossless as _transcode_jpeg_lossless,
)
from jixelli._util import native, resolve
from jixelli.enums import (
    Arbiter,
    CodingTransform,
    ColorSpacePreset,
    DecodingSpeed,
    Grain,
    GroupOrder,
    InkConvention,
    LossyModular,
    Orientation,
    PixelFormat,
    Primaries,
    RenderingIntent,
    Speed,
    TransferFunction,
    WhitePoint,
)

__all__ = [
    "FastLosslessOptions",
    "GainMap",
    "GainMapMetadata",
    "JxlOptions",
    "TranscodeOptions",
    "encode",
    "encode_fast_lossless",
    "transcode_jpeg_lossless",
]

#: Anything exposing the buffer protocol (bytes, bytearray, memoryview, NumPy).
PixelBuffer = Any


@dataclass(frozen=True, slots=True, kw_only=True)
class GainMapMetadata:
    """ISO 21496-1 gain map metadata.

    Per-channel arrays are ordered R, G, B. Values follow the Ultra HDR
    conventions: min/max are log2 of the smallest/largest gain, headrooms are
    log2 of each rendition's headroom, offsets are normalised 0..1.
    """

    #: log2 of the minimum gain per channel.
    min: tuple[float, float, float] = (0.0, 0.0, 0.0)
    #: log2 of the maximum gain per channel.
    max: tuple[float, float, float] = (0.0, 0.0, 0.0)
    #: Gamma applied to the stored gain map samples per channel.
    gamma: tuple[float, float, float] = (1.0, 1.0, 1.0)
    #: Offset added to the base rendition before applying the gain.
    base_offset: tuple[float, float, float] = (1 / 64, 1 / 64, 1 / 64)
    #: Offset added to the alternate rendition.
    alternate_offset: tuple[float, float, float] = (1 / 64, 1 / 64, 1 / 64)
    #: log2 of the base rendition's HDR headroom.
    base_hdr_headroom: float = 0.0
    #: log2 of the alternate rendition's HDR headroom.
    alternate_hdr_headroom: float = 0.0
    #: Whether the map is applied base-to-alternate instead of the reverse.
    backward_direction: bool = False
    #: Whether the gain map samples use the base rendition's colour space.
    use_base_color_space: bool = True
    #: Complete ISO 21496-1 metadata blob; overrides the float fields above.
    raw: bytes | None = None


@dataclass(frozen=True, slots=True, kw_only=True)
class GainMap:
    """HDR gain map attached to an encode.

    The primary image is the base rendition; the map is written as a second
    codestream in a jhgm box, which forces the output into the JXL container
    form.
    """

    #: Gain map samples (width * height, or width * height * 3 for RGB).
    pixels: PixelBuffer
    #: Gain map width in pixels.
    width: int
    #: Gain map height in pixels.
    height: int
    #: Sample layout: gray8, rgb8, gray10/12/16 or rgb10/12/16.
    format: str = "gray8"
    #: ISO 21496-1 metadata; None writes the identity map metadata.
    metadata: GainMapMetadata | None = None
    #: Butteraugli distance for the map; None inherits the primary image's.
    distance: float | None = None
    #: Encode the gain map losslessly.
    lossless: bool = False
    #: Colour encoding of the gain map samples.
    color_space: ColorSpacePreset | str | None = None
    #: Colour encoding of the alternate (usually HDR) rendition.
    alternate_color_space: ColorSpacePreset | str | None = None
    #: ICC profile of the alternate rendition.
    alternate_icc_profile: bytes | None = None


@dataclass(frozen=True, slots=True, kw_only=True)
class JxlOptions:
    """Every option accepted by the JPEG XL encoder."""

    #: Interleaved pixel layout of the input buffer.
    format: PixelFormat | str = PixelFormat.RGB8
    #: Butteraugli distance (lower is better). Mutually exclusive with quality.
    distance: float | None = None
    #: libjpeg-style quality mapped onto a distance. Mutually exclusive with distance.
    quality: float | None = None
    #: Encode losslessly (the modular path); distance is then ignored.
    lossless: bool = False
    #: Near-lossless bound for lossless encodes, in code values.
    near_lossless: int = 0
    #: Encoder effort tier.
    speed: Speed | str | None = None
    #: Progressive encoding (2-pass VarDCT for lossy, Squeeze for lossless).
    progressive: bool | None = None
    #: Number of lossy VarDCT passes (1..=4).
    progressive_passes: int | None = None
    #: Explicit per-pass coefficient shift schedule (1..=4 values in 0..=3).
    progressive_shifts: list[int] | None = None
    #: Code the lossy DC image as its own squeezed modular frame.
    progressive_dc: bool | None = None
    #: Cap the progressive DC frame to its N finest squeeze levels.
    progressive_dc_levels: int | None = None
    #: Repeated-content patch dictionary.
    patches: bool | None = None
    #: Fit the edge-preserving filter together with glyph patches.
    patch_epf: bool | None = None
    #: Glyph templates for text screenshots.
    glyph_templates: bool | None = None
    #: Thin-curvilinear-structure spline coding (experimental).
    splines: bool | None = None
    #: Coherent edge spline coding (experimental).
    edge_splines: bool | None = None
    #: Isolated bright/dark dot coding (experimental).
    dots: bool | None = None
    #: Palette-plus-coverage ink layer for line art (experimental).
    ink_layer: bool | None = None
    #: Flat-colour vector layers (experimental).
    vector_layers: bool | None = None
    #: Crop frames over a VarDCT base (experimental).
    crop_frames: bool | None = None
    #: Nearest-neighbour decoder upsampling of integer-upscaled content.
    upsampling: bool | None = None
    #: Function-like extra-channel coding.
    function_fields: bool | None = None
    #: Restrict function fields to syntax older decoders read.
    function_fields_portable: bool | None = None
    #: Price transform candidates from the image's own coefficient statistics.
    learned_rate: bool | None = None
    #: Lossy encoding arm: off, auto (race both) or force (modular).
    lossy_modular: LossyModular | str | None = None
    #: Start the shared Squeeze pyramid vertically in forced modular frames.
    modular_vertical_first: bool | None = None
    #: Order in which lossy groups are stored.
    group_order: GroupOrder | str | None = None
    #: Distance of the alpha channel (0 keeps alpha lossless).
    alpha_distance: float | None = None
    #: Smooth colours underneath fully transparent pixels before lossy coding.
    fill_invisible: bool | None = None
    #: Worker thread count.
    num_threads: int | None = None
    #: Perceptual metric the lossy encoder tunes for.
    arbiter: Arbiter | str | None = None
    #: Decode-speed/density tradeoff for lossless encodes.
    decoding_speed: DecodingSpeed | str | None = None
    #: EXIF orientation signalled in the codestream.
    orientation: Orientation | str | None = None
    #: Named colour encoding preset.
    color_space: ColorSpacePreset | str | None = None
    #: Granular colour encoding override.
    white_point: WhitePoint | str | None = None
    #: Granular colour encoding override.
    primaries: Primaries | str | None = None
    #: Granular colour encoding override.
    transfer_function: TransferFunction | str | None = None
    #: Granular colour encoding override.
    rendering_intent: RenderingIntent | str | None = None
    #: Source ICC profile embedded in the codestream.
    icc_profile: bytes | None = None
    #: Raw TIFF metadata (without the Exif prefix).
    exif: bytes | None = None
    #: XMP packet.
    xmp: bytes | None = None
    #: Compress EXIF/XMP with Brotli (brob boxes).
    brotli_metadata: bool = False
    #: Brotli quality (0..=11).
    brotli_quality: int = 9
    #: Brotli window size (10..=24).
    brotli_lgwin: int = 22
    #: HDR peak display luminance in nits.
    intensity_target: float | None = None
    #: HDR mastering black level in nits.
    min_nits: float | None = None
    #: ToneMapping relative_to_max_display flag.
    relative_to_max_display: bool | None = None
    #: ToneMapping linear_below value.
    linear_below: float | None = None
    #: Colour transform of lossy frames.
    coding_transform: CodingTransform | str | None = None
    #: Grain synthesis mode.
    grain: Grain | str | None = "off"
    #: Grain multiplier used with the measured mode.
    grain_multiplier: float = 1.0
    #: Explicit 8-point grain strength LUT (values in 0..=1).
    grain_lut: list[float] | None = None
    #: Photon-noise ISO; overrides grain when set.
    photon_noise_iso: float | None = None
    #: How CMYK samples encode ink amount.
    ink_convention: InkConvention | str | None = None
    #: HDR gain map to attach.
    gain_map: GainMap | None = None

    def to_native(self) -> dict[str, Any]:
        """Converts the options into the dictionary the native module expects."""
        return native(self)

    def encode(self, data: PixelBuffer, width: int, height: int) -> bytes:
        """Encodes one image with these options."""
        return _encode_jxl(data, width, height, self.to_native())


@dataclass(frozen=True, slots=True, kw_only=True)
class FastLosslessOptions:
    """Options for jixel's fast-lossless encoder."""

    #: Pixel layout: rgb8, rgba8, gray8, graya8 and the 10/12/16-bit variants.
    format: str = "rgb8"
    #: Whether the colour channels are premultiplied by alpha.
    alpha_premultiplied: bool = False
    #: EXIF orientation signalled in the codestream.
    orientation: Orientation | str | None = None
    #: Named colour encoding preset.
    color_space: ColorSpacePreset | str | None = None
    #: Granular colour encoding override.
    white_point: WhitePoint | str | None = None
    #: Granular colour encoding override.
    primaries: Primaries | str | None = None
    #: Granular colour encoding override.
    transfer_function: TransferFunction | str | None = None
    #: Granular colour encoding override.
    rendering_intent: RenderingIntent | str | None = None
    #: Intrinsic (display) size hint.
    intrinsic_size: tuple[int, int] | None = None
    #: Embedded ICC profile.
    icc_profile: bytes | None = None
    #: Raw TIFF metadata.
    exif: bytes | None = None
    #: XMP packet.
    xmp: bytes | None = None

    def to_native(self) -> dict[str, Any]:
        """Converts the options into the dictionary the native module expects."""
        return native(self)

    def encode(self, data: PixelBuffer, width: int, height: int) -> bytes:
        """Encodes one image with these options."""
        return _encode_fast_lossless(data, width, height, self.to_native())


@dataclass(frozen=True, slots=True, kw_only=True)
class TranscodeOptions:
    """Options for lossless JPEG to JPEG XL transcoding."""

    #: Embed the data needed to rebuild the original JPEG bytes.
    jpeg_reconstruction: bool = True
    #: Worker threads used while building the codestream.
    num_threads: int = 1
    #: Entropy-coding effort.
    speed: Speed | str | None = None
    #: Compress the reconstruction data and metadata with Brotli.
    brotli_metadata: bool = False
    #: Brotli quality (0..=11).
    brotli_quality: int = 9
    #: Brotli window size (10..=24).
    brotli_lgwin: int = 22

    def to_native(self) -> dict[str, Any]:
        """Converts the options into the dictionary the native module expects."""
        return native(self)

    def transcode(self, jpeg: bytes) -> bytes:
        """Losslessly transcodes a JPEG with these options."""
        return _transcode_jpeg_lossless(jpeg, self.to_native())


def encode(
    data: PixelBuffer,
    width: int,
    height: int,
    options: JxlOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Encodes an interleaved pixel buffer into a JPEG XL codestream.

    Pass either a prebuilt JxlOptions or keyword options such as
    quality=90 or speed="slow".
    """
    resolved = resolve(options, overrides, JxlOptions, "options")
    return _encode_jxl(data, width, height, resolved.to_native())


def encode_fast_lossless(
    data: PixelBuffer,
    width: int,
    height: int,
    options: FastLosslessOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Encodes an image with jixel's fast lossless path."""
    resolved = resolve(options, overrides, FastLosslessOptions, "options")
    return _encode_fast_lossless(data, width, height, resolved.to_native())


def transcode_jpeg_lossless(
    jpeg: bytes,
    options: TranscodeOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Losslessly transcodes JPEG bytes into JPEG XL."""
    resolved = resolve(options, overrides, TranscodeOptions, "options")
    return _transcode_jpeg_lossless(jpeg, resolved.to_native())
