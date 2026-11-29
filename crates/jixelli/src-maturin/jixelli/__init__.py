"""
jixelli
~~~~~~~
Safe Python bindings to jixel and jpegli-redux project

:copyright: (c) 2026-present serik.at collective
:license: MPL 2.0, see LICENSE for more details.
"""

from __future__ import annotations

import importlib
from typing import TYPE_CHECKING

from jixelli import _jixelli
from jixelli._jixelli import __build_info__, __version__, quality_to_distance, ssimulacra2
from jixelli.enums import (
    Arbiter,
    ChromaSubsampling,
    CodingTransform,
    ColorSpacePreset,
    DecodingSpeed,
    DensityUnit,
    Grain,
    GroupOrder,
    InkConvention,
    JpegPixelFormat,
    LossyModular,
    Orientation,
    PixelFormat,
    Primaries,
    RenderingIntent,
    Speed,
    TransferFunction,
    WhitePoint,
)
from jixelli.errors import EncodeError, JpegliError, JxlEncodeError
from jixelli.jpeg import JpegOptions
from jixelli.jpeg import encode as encode_jpeg
from jixelli.jxl import (
    FastLosslessOptions,
    GainMap,
    GainMapMetadata,
    JxlOptions,
    TranscodeOptions,
    encode_fast_lossless,
    transcode_jpeg_lossless,
)
from jixelli.jxl import (
    encode as encode_jxl,
)
from jixelli.version import JpegliVersion, jpegli_version

if TYPE_CHECKING:
    from typing import Any


def __getattr__(name: str) -> Any:
    """Lazily exposes the Pillow integration without importing Pillow."""
    if name == "pillow":
        return importlib.import_module("jixelli.pillow")
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


__all__ = [
    "Arbiter",
    "ChromaSubsampling",
    "CodingTransform",
    "ColorSpacePreset",
    "DecodingSpeed",
    "DensityUnit",
    "EncodeError",
    "FastLosslessOptions",
    "GainMap",
    "GainMapMetadata",
    "Grain",
    "GroupOrder",
    "InkConvention",
    "JpegOptions",
    "JpegPixelFormat",
    "JpegliError",
    "JpegliVersion",
    "JxlEncodeError",
    "JxlOptions",
    "LossyModular",
    "Orientation",
    "PixelFormat",
    "Primaries",
    "RenderingIntent",
    "Speed",
    "TranscodeOptions",
    "TransferFunction",
    "WhitePoint",
    "__build_info__",
    "__version__",
    "encode_fast_lossless",
    "encode_jpeg",
    "encode_jxl",
    "jpegli_version",
    "quality_to_distance",
    "ssimulacra2",
    "transcode_jpeg_lossless",
]
