"""HEIC encoding through the pure-Rust hpvca HEVC encoder.

hpvca writes a complete HEIC file from an interleaved buffer. 8-bit input is
bytes; 10 and 12-bit input is a buffer of 16-bit samples below 2**depth.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

from lukisan._lukisan import encode_hpvca as _encode_hpvca
from lukisan._util import native, resolve
from lukisan.enums import (
    HpvcaChroma,
    HpvcaColor,
    HpvcaParallelism,
    HpvcaPixelFormat,
    HpvcaSpeed,
    Orientation,
)

__all__ = ["HpvcaOptions", "encode"]

PixelBuffer = Any
"""Anything exposing the buffer protocol: bytes, array("H"), memoryview or NumPy."""


@dataclass(frozen=True, slots=True, kw_only=True)
class HpvcaOptions:
    """Every option accepted by the hpvca HEIC encoder.

    None means "leave the encoder default".
    """

    format: HpvcaPixelFormat | str = HpvcaPixelFormat.RGB
    """Interleaved pixel layout of the input buffer."""
    bit_depth: int = 8
    """Sample depth: 8 (bytes), 10 or 12 (16-bit samples)."""
    quality: int | None = None
    """Visual quality, 1 to 100; the encoder default is 90."""
    lossless: bool | None = None
    """Lossless coding; quality is ignored."""
    chroma: HpvcaChroma | str | None = None
    """Chroma subsampling; the encoder default is 4:2:0."""
    speed: HpvcaSpeed | str | None = None
    """Effort tier; the encoder default is "fast"."""
    parallelism: HpvcaParallelism | str | None = None
    """How the picture is split for threading; the encoder default is "wpp"."""
    threads: int | None = None
    """Worker threads; 0 uses every core. The output does not depend on it."""
    sao: bool | None = None
    """Sample adaptive offset filter; on by default."""
    screen_content: bool | None = None
    """Screen content tools; only SCC-capable decoders can read the result."""
    color: HpvcaColor | str | None = None
    """Colour signalling; the encoder default is "unspecified"."""
    icc_profile: bytes | None = None
    """ICC profile to embed."""
    exif: bytes | None = None
    """Exif metadata to embed."""
    orientation: Orientation | str | None = None
    """Orientation stored in the container; the pixels are not rotated."""
    content_light_level: tuple[int, int] | None = None
    """HDR light level as (max content, max frame average) in nits."""

    def to_native(self) -> dict[str, Any]:
        """Converts the options to the plain dict the native encoder takes."""
        return native(self)


def encode(
    data: PixelBuffer,
    width: int,
    height: int,
    options: HpvcaOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Encodes an interleaved pixel buffer into a HEIC file with hpvca.

    Pass either a prebuilt HpvcaOptions or keyword options such as quality=60
    or format="rgba".
    """
    resolved = resolve(options, overrides, HpvcaOptions, "options")
    return _encode_hpvca(data, width, height, resolved.to_native())
