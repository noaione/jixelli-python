"""Exceptions raised by jixelli.

The native module defines the classes; this module only re-exports them so
that jixelli.errors and jixelli expose the same objects.
"""

from __future__ import annotations

from jixelli._jixelli import (
    EncodeError,
    Jhm17Error,
    JpegliError,
    JxlEncodeError,
    LibaomError,
    MaroontreeError,
)

__all__ = [
    "EncodeError",
    "Jhm17Error",
    "JpegliError",
    "JxlEncodeError",
    "LibaomError",
    "MaroontreeError",
]
