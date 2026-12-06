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

from jixelli import _jixelli, metadata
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
    EditOutcome,
    Grain,
    GroupOrder,
    InkConvention,
    Jhm17ChromaSubsampling,
    Jhm17PixelFormat,
    Jhm17Polish,
    Jhm17Progressive,
    Jhm17QuantizationTable,
    JpegPixelFormat,
    KeepIcc,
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
    MetadataByteOrder,
    MetadataGroup,
    Orientation,
    PixelFormat,
    Primaries,
    RenderingIntent,
    SidecarFormat,
    Speed,
    TransferFunction,
    WhitePoint,
)
from jixelli.errors import (
    EncodeError,
    InvalidMetadataError,
    InvalidTagValueError,
    Jhm17Error,
    JpegliError,
    JxlEncodeError,
    LibaomError,
    MaroontreeError,
    MetadataError,
    MetadataLimitError,
    UnsafeRewriteError,
    UnsupportedFormatError,
    UnsupportedTagError,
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
from jixelli.metadata import (
    BatchResult,
    Diagnostic,
    Edit,
    EditPlan,
    Metadata,
    Rational,
    ReadOptions,
    Tag,
    TagSelector,
    WriteOptions,
    WriteReport,
    WriteResult,
    create_sidecar,
    has_foreign_icc,
    has_foreign_icc_path,
)
from jixelli.metadata import read as read_metadata
from jixelli.metadata import read_batch as read_metadata_batch
from jixelli.metadata import read_path as read_metadata_path
from jixelli.metadata import rewrite as rewrite_metadata
from jixelli.metadata import rewrite_batch as rewrite_metadata_batch
from jixelli.metadata import rewrite_path as rewrite_metadata_path
from jixelli.metadata import strip as strip_metadata
from jixelli.metadata import strip_batch as strip_metadata_batch
from jixelli.metadata import strip_path as strip_metadata_path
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
    "BatchResult",
    "ChromaSubsampling",
    "CodingTransform",
    "ColorSpacePreset",
    "DecodingSpeed",
    "DensityUnit",
    "Diagnostic",
    "Edit",
    "EditOutcome",
    "EditPlan",
    "EncodeError",
    "FastLosslessOptions",
    "GainMap",
    "GainMapMetadata",
    "Grain",
    "GroupOrder",
    "InkConvention",
    "InvalidMetadataError",
    "InvalidTagValueError",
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
    "KeepIcc",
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
    "Metadata",
    "MetadataByteOrder",
    "MetadataError",
    "MetadataGroup",
    "MetadataLimitError",
    "Orientation",
    "PixelFormat",
    "PngOptimizeOptions",
    "Primaries",
    "Rational",
    "ReadOptions",
    "RenderingIntent",
    "SidecarFormat",
    "Speed",
    "Tag",
    "TagSelector",
    "TranscodeOptions",
    "TransferFunction",
    "UnsafeRewriteError",
    "UnsupportedFormatError",
    "UnsupportedTagError",
    "WhitePoint",
    "WriteOptions",
    "WriteReport",
    "WriteResult",
    "__build_info__",
    "__version__",
    "create_sidecar",
    "encode_fast_lossless",
    "encode_jhm17",
    "encode_jpeg",
    "encode_jxl",
    "encode_libaom",
    "encode_maroontree",
    "has_foreign_icc",
    "has_foreign_icc_path",
    "jpegli_version",
    "metadata",
    "optimize_jpeg",
    "optimize_png",
    "quality_to_distance",
    "read_metadata",
    "read_metadata_batch",
    "read_metadata_path",
    "rewrite_metadata",
    "rewrite_metadata_batch",
    "rewrite_metadata_path",
    "ssimulacra2",
    "strip_metadata",
    "strip_metadata_batch",
    "strip_metadata_path",
    "transcode_jpeg_lossless",
]
