"""JPEG encoding through the vendored jpegli encoder.

The entry points take an interleaved pixel buffer (anything supporting the
buffer protocol) and return baseline or progressive JPEG bytes. Option
objects mirror cjpegli's flags; None means "let jpegli decide".
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

from jixelli._jixelli import encode_jpeg as _encode_jpeg
from jixelli._util import native, resolve
from jixelli.enums import ChromaSubsampling, DensityUnit, JpegPixelFormat

__all__ = ["JpegOptions", "encode"]

#: Anything exposing the buffer protocol (bytes, bytearray, memoryview, NumPy).
PixelBuffer = Any


@dataclass(frozen=True, slots=True, kw_only=True)
class JpegOptions:
    """Every option accepted by the JPEG encoder."""

    #: Interleaved pixel layout of the input buffer.
    format: JpegPixelFormat | str = JpegPixelFormat.RGB
    #: libjpeg-style quality (1..=100).
    quality: int | None = None
    #: Butteraugli distance (0..=25). Mutually exclusive with quality.
    distance: float | None = None
    #: Target output size in bytes; runs an iterative distance search.
    target_size: int | None = None
    #: Aim for a PSNR instead of a distance.
    psnr_target: float | None = None
    #: PSNR search tolerance.
    psnr_tolerance: float = 0.01
    #: PSNR search lower distance bound.
    psnr_min_distance: float = 0.1
    #: PSNR search upper distance bound.
    psnr_max_distance: float = 25.0
    #: Explicit chroma subsampling.
    chroma_subsampling: ChromaSubsampling | str | None = None
    #: Progressive level: 0 sequential, 1 and 2 progressively more scans.
    progressive_level: int = 2
    #: Optimise the Huffman tables. Disabling requires progressive_level 0.
    optimize_coding: bool = True
    #: Encode in the RGB colour space rather than YCbCr.
    rgb: bool = False
    #: Use linear-light sharp YUV downsampling for 4:2:0.
    sharp_yuv: bool = False
    #: Adaptive quantization mode: 0 off, 1 legacy, 2 AQ plus visual energy correction.
    aq_mode: int | None = None
    #: Adaptive quantization scale; None derives it from the distance.
    aq_scale: float | None = None
    #: Visual energy correction toggle; None derives it from aq_mode.
    visual_energy_correction: bool | None = None
    #: Energy-based RDOQ toggle; None derives it from aq_mode.
    energy_based_rdoq: bool | None = None
    #: Wasserstein optimal-transport quantization.
    wasserstein_quant: bool = False
    #: Use the Annex K standard quantization tables.
    std_quant: bool = False
    #: Colour-shift correction factor in 0..=1; None auto-detects it.
    color_shift_correction: float | None = None
    #: libjpeg smoothing factor (0..=100).
    smoothing_factor: int = 0
    #: CICP transfer function code; None derives it from the ICC profile.
    cicp_transfer_function: int | None = None
    #: Physical resolution in dots per inch.
    dpi: tuple[int, int] | None = None
    #: Unit of the JFIF density fields.
    density_unit: DensityUnit | str | None = None
    #: Write the JFIF APP0 marker.
    jfif: bool | None = True
    #: Restart interval in MCUs (0 disables restart markers).
    restart_interval: int = 0
    #: ICC profile embedded as APP2 segments.
    icc_profile: bytes | None = None
    #: Raw concatenated APPn segments; suppresses the JFIF and Adobe markers.
    app_markers: bytes | None = None
    #: Custom progressive scan script: `(components, ss, se, ah, al)` tuples.
    #: Mutually exclusive with ``progressive_search``.
    scan_script: list[tuple[tuple[int, ...], int, int, int, int]] | None = None
    #: Run mozjpeg's progressive scan-script search on the quantized DCT
    #: coefficients and keep the smallest output.
    progressive_search: bool = False

    def to_native(self) -> dict[str, Any]:
        """Converts the options into the dictionary the native module expects."""
        return native(self)

    def encode(self, data: PixelBuffer, width: int, height: int) -> bytes:
        """Encodes one image with these options."""
        return _encode_jpeg(data, width, height, self.to_native())


def encode(
    data: PixelBuffer,
    width: int,
    height: int,
    options: JpegOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Encodes an interleaved pixel buffer into a JPEG.

    Pass either a prebuilt JpegOptions or keyword options such as
    quality=90 or chroma_subsampling="420".
    """
    resolved = resolve(options, overrides, JpegOptions, "options")
    return _encode_jpeg(data, width, height, resolved.to_native())
