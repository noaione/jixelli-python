"""Exceptions raised by jixelli.

The native module defines the classes; this module only re-exports them so
that jixelli.errors and jixelli expose the same objects.
"""

from __future__ import annotations

from jixelli._jixelli import (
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

__all__ = [
    "EncodeError",
    "InvalidMetadataError",
    "InvalidTagValueError",
    "Jhm17Error",
    "JpegliError",
    "JxlEncodeError",
    "LibaomError",
    "MaroontreeError",
    "MetadataError",
    "MetadataLimitError",
    "UnsafeRewriteError",
    "UnsupportedFormatError",
    "UnsupportedTagError",
]
