"""WebP still images through libwebp.

Input is 8-bit only and at most 16383 pixels on each side. WebP has no gray
mode, so gray input is stored as colour.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any

from lukisan._lukisan import encode_webp as _encode_webp
from lukisan._util import native, resolve
from lukisan.enums import WebpPixelFormat

__all__ = ["WebpOptions", "encode"]

PixelBuffer = Any
"""Anything exposing the buffer protocol: bytes, memoryview or NumPy."""


@dataclass(frozen=True, slots=True, kw_only=True)
class WebpOptions:
    """Every option accepted by the WebP encoder.

    None means "leave the encoder default".
    """

    format: WebpPixelFormat | str = WebpPixelFormat.RGB
    """Interleaved pixel layout of the input buffer."""
    quality: float | None = None
    """0 to 100, default 75. With lossless it is the effort spent, not the fidelity."""
    lossless: bool | None = None
    """Lossless coding."""
    method: int | None = None
    """Effort, 0 (fast) to 6 (smallest); default 4."""
    alpha_quality: int | None = None
    """Alpha quality of a lossy image, 0 to 100; default 100."""
    sharp_yuv: bool | None = None
    """Slower, more accurate RGB to YUV conversion for lossy images."""
    exact: bool | None = None
    """Keep the colour of fully transparent pixels."""
    threads: bool | None = None
    """Let libwebp use a second thread."""
    icc_profile: bytes | None = None
    """ICC profile to embed."""
    exif: bytes | None = None
    """Exif metadata to embed."""
    xmp: bytes | None = None
    """XMP packet to embed."""

    def to_native(self) -> dict[str, Any]:
        """Converts the options to the plain dict the native encoder takes."""
        return native(self)


def encode(
    data: PixelBuffer,
    width: int,
    height: int,
    options: WebpOptions | None = None,
    **overrides: Any,
) -> bytes:
    """Encodes an interleaved 8-bit pixel buffer into a WebP file.

    Pass either a prebuilt WebpOptions or keyword options such as quality=80
    or lossless=True.
    """
    resolved = resolve(options, overrides, WebpOptions, "options")
    return _encode_webp(data, width, height, resolved.to_native())
