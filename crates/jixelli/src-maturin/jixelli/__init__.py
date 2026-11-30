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
from jixelli._jixelli import (
    __build_info__,
    __version__,
    quality_to_distance,
    ssimulacra2,
)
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
    Jhm17ChromaSubsampling,
    Jhm17PixelFormat,
    Jhm17Polish,
    Jhm17Progressive,
    Jhm17QuantizationTable,
    JpegPixelFormat,
    LibaomChroma,
    LibaomColor,
    LibaomPixelFormat,
    LibaomTiling,
    LibaomTune,
    LossyModular,
    MaroontreeChroma,
    MaroontreeCodec,
    MaroontreeColor,
    MaroontreePixelFormat,
    MaroontreeSpeed,
    Orientation,
    PixelFormat,
    Primaries,
    RenderingIntent,
    Speed,
    TransferFunction,
    WhitePoint,
)
from jixelli.errors import (
    EncodeError,
    Jhm17Error,
    JpegliError,
    JxlEncodeError,
    LibaomError,
    MaroontreeError,
)
from jixelli.jhm17 import Jhm17Options
from jixelli.jhm17 import encode as encode_jhm17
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
from jixelli.libaom import LibaomOptions
from jixelli.libaom import encode as encode_libaom
from jixelli.maroontree import MaroontreeOptions
from jixelli.maroontree import encode as encode_maroontree
from jixelli.optimize import (
    JpegOptimizeOptions,
    PngOptimizeOptions,
    optimize_jpeg,
    optimize_png,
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
    "Jhm17ChromaSubsampling",
    "Jhm17Error",
    "Jhm17Options",
    "Jhm17PixelFormat",
    "Jhm17Polish",
    "Jhm17Progressive",
    "Jhm17QuantizationTable",
    "JpegOptimizeOptions",
    "JpegOptions",
    "JpegPixelFormat",
    "JpegliError",
    "JpegliVersion",
    "JxlEncodeError",
    "JxlOptions",
    "LibaomChroma",
    "LibaomColor",
    "LibaomError",
    "LibaomOptions",
    "LibaomPixelFormat",
    "LibaomTiling",
    "LibaomTune",
    "LossyModular",
    "MaroontreeChroma",
    "MaroontreeCodec",
    "MaroontreeColor",
    "MaroontreeError",
    "MaroontreeOptions",
    "MaroontreePixelFormat",
    "MaroontreeSpeed",
    "Orientation",
    "PixelFormat",
    "PngOptimizeOptions",
    "Primaries",
    "RenderingIntent",
    "Speed",
    "TranscodeOptions",
    "TransferFunction",
    "WhitePoint",
    "__build_info__",
    "__version__",
    "encode_fast_lossless",
    "encode_jhm17",
    "encode_jpeg",
    "encode_jxl",
    "encode_libaom",
    "encode_maroontree",
    "jpegli_version",
    "optimize_jpeg",
    "optimize_png",
    "quality_to_distance",
    "ssimulacra2",
    "transcode_jpeg_lossless",
]
