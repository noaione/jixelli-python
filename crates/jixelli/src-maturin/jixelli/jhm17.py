"""JPEG encoding through the pure-Rust jhm17 encoder.

jhm17 adds rate-distortion optimized quantization, decoder-feedback coefficient
polish, arithmetic coding and a choice of quantization tables on top of a
baseline or progressive JPEG writer. It takes interleaved 8-bit buffers only;
use the jpegli entry point for 16-bit and float input.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

from jixelli._jixelli import encode_jhm17 as _encode_jhm17
from jixelli._util import native, resolve
from jixelli.enums import (
    DensityUnit,
    Jhm17ChromaSubsampling,
    Jhm17PixelFormat,
    Jhm17Polish,
    Jhm17Progressive,
    Jhm17QuantizationTable,
)

__all__ = ["Jhm17Options", "encode"]

#: Anything exposing the buffer protocol (bytes, bytearray, memoryview, NumPy).
PixelBuffer = Any


@dataclass(frozen=True, slots=True, kw_only=True)
class Jhm17Options:
    """Every option accepted by the jhm17 JPEG encoder.

    The defaults are the ones measured against jpegli on real photographs:
    quality 90 with the optimized progressive script, the improved detection
    model tables and rate-distortion optimized quantization left on.
    """

    #: Interleaved pixel layout of the input buffer (all 8-bit).
    format: Jhm17PixelFormat | str = Jhm17PixelFormat.RGB
    #: libjpeg-style quality (1..=100).
    quality: int = 90
    #: Chroma subsampling; "auto" picks 4:2:0 up to quality 98 and 4:4:4 above.
    chroma_subsampling: Jhm17ChromaSubsampling | str = Jhm17ChromaSubsampling.AUTO
    #: How a chroma block becomes one sample: "average" (libjpeg) or "nearest".
    chroma_subsampling_method: str | None = None
    #: Precision of the RGB to YCbCr conversion: "integer", "luma" or "all".
    sample_precision: str | None = None
    #: Quantization table for both components; None uses improved detection
    #: tables up to q97 and psnr_hvs from q98 upwards.
    quantization_table: Jhm17QuantizationTable | str | None = None
    #: Quantization table for chroma; None reuses the luma table.
    quantization_table_chroma: Jhm17QuantizationTable | str | None = None
    #: Progressive layout: "off", "standard", "optimized" or "spectral".
    progressive: Jhm17Progressive | str = Jhm17Progressive.OPTIMIZED
    #: Scans per component for the "spectral" layout (2..=64).
    progressive_scans: int | None = None
    #: Optimize the Huffman tables; None keeps the encoder default.
    optimize_huffman: bool | None = None
    #: Arithmetic entropy coding (SOF9/SOF10). Not readable by every decoder.
    arithmetic_coding: bool = False
    #: MCUs between restart markers; 0 disables them.
    restart_interval: int | None = None
    #: Rate-distortion optimized quantization; None keeps it on.
    rdo: bool | None = None
    #: Coefficient polish: "off", "greedy", "trellis" or "trellis_greedy".
    polish: Jhm17Polish | str | None = None
    #: Refine the chroma steps on saturated reds; None keeps it on.
    auto_chroma_scale: bool | None = None
    #: Pixel density as (x, y); None writes no density.
    dpi: tuple[int, int] | None = None
    #: Unit of the density fields: "aspect", "inch" or "cm".
    density_unit: DensityUnit | str = DensityUnit.INCH
    #: ICC profile to embed.
    icc_profile: bytes | None = None
    #: Exif metadata as the TIFF payload (Pillow's Image.getexif().tobytes()).
    exif: bytes | None = None
    #: Extra APP segments as (1..=15, payload) pairs.
    app_segments: list[tuple[int, bytes]] | None = None

    def to_native(self) -> dict[str, Any]:
        """Converts the options to the plain dict the native encoder takes."""
        return native(self)


def encode(
    data: PixelBuffer,
    width: int,
    height: int,
    options: Jhm17Options | None = None,
    **overrides: Any,
) -> bytes:
    """Encodes an interleaved 8-bit pixel buffer into a JPEG with jhm17.

    Pass either a prebuilt Jhm17Options or keyword options such as
    quality=90 or progressive="off".
    """
    resolved = resolve(options, overrides, Jhm17Options, "options")
    return _encode_jhm17(data, width, height, resolved.to_native())
