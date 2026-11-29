"""Pillow integration for jixelli.

This module derives the pixel format and buffer from a PIL image, so callers
do not have to describe the layout themselves.

Pillow and NumPy are imported lazily through get_pillow() and get_numpy(), so
importing jixelli (or this module) never fails when they are not installed.
"""

from __future__ import annotations

import functools
from array import array
from typing import TYPE_CHECKING, Any

from jixelli import jpeg, jxl

if TYPE_CHECKING:
    from PIL import Image

__all__ = [
    "encode_jpeg",
    "encode_jxl",
    "format_from_image",
    "get_numpy",
    "get_pillow",
]

_JXL_MODES: dict[str, str] = {
    "L": "gray8",
    "LA": "graya8",
    "RGB": "rgb8",
    "RGBA": "rgba8",
    "CMYK": "cmyk8",
    "I;16": "gray16",
    "I;16B": "gray16",
    "I;16L": "gray16",
    "I;16N": "gray16",
    "F": "gray_f32",
}

_JPEG_MODES: dict[str, str] = {
    "L": "gray",
    "RGB": "rgb",
    "RGBA": "ext_rgba",
    "RGBX": "ext_rgbx",
    "CMYK": "cmyk",
    "YCbCr": "ycbcr",
    "I;16": "gray16",
    "I;16B": "gray16",
    "I;16L": "gray16",
    "I;16N": "gray16",
    "F": "gray_f32",
}

_PALETTE_MODES = frozenset({"1", "P", "PA"})
_COLOUR_MODES = frozenset({"LAB", "HSV", "YCbCr"})


@functools.lru_cache(maxsize=1)
def get_pillow() -> Any:
    """Imports Pillow on first use."""
    try:
        from PIL import Image
    except ImportError as exc:
        raise ImportError(
            "Pillow is required for jixelli.pillow; install it with pip install jixelli[pillow].",
        ) from exc
    return Image


@functools.lru_cache(maxsize=1)
def get_numpy() -> Any:
    """Imports NumPy on first use."""
    try:
        import numpy
    except ImportError as exc:
        raise ImportError(
            "NumPy is required for jixelli.pillow; install it with pip install jixelli[pillow].",
        ) from exc
    return numpy


def _typed_buffer(typecode: str, samples: Any) -> array:
    """Wraps wide samples in an array so the buffer exposes the right format."""
    buffer = array(typecode)
    buffer.frombytes(samples.tobytes())
    return buffer


def _normalize(image: "Image.Image", *, jpeg_output: bool) -> "Image.Image":
    """Converts modes that have no direct pixel format into a supported one."""
    mode = image.mode
    if jpeg_output:
        if mode == "LA":
            return image.convert("L")
        if mode in _PALETTE_MODES:
            opaque = mode == "1" or "transparency" not in image.info
            return image.convert("RGB" if opaque else "RGBA")
        if mode in _COLOUR_MODES or mode == "RGBa":
            return image.convert("RGB")
        if mode == "I":
            return image.convert("I;16")
        return image
    if mode in _PALETTE_MODES:
        opaque = mode == "1" or "transparency" not in image.info
        return image.convert("RGB" if opaque else "RGBA")
    if mode in _COLOUR_MODES or mode in {"RGBX", "RGBa"}:
        return image.convert("RGBA" if "A" in mode else "RGB")
    if mode == "I":
        return image.convert("I;16")
    return image


def _buffer_from_image(image: "Image.Image") -> Any:
    numpy = get_numpy()
    samples = numpy.asarray(image)
    if samples.dtype == numpy.uint8:
        return numpy.ascontiguousarray(samples).tobytes()
    if samples.dtype == numpy.uint16:
        return _typed_buffer("H", samples)
    if samples.dtype == numpy.float32:
        return _typed_buffer("f", samples)
    if samples.dtype == numpy.int32:
        clipped = numpy.clip(samples, 0, 65535).astype(numpy.uint16)
        return _typed_buffer("H", clipped)
    raise TypeError(f"unsupported Pillow mode {image.mode!r}")


def _prepare(image: "Image.Image", *, jpeg_output: bool) -> tuple[Any, int, int, str]:
    Image = get_pillow()
    if not isinstance(image, Image.Image):
        raise TypeError("expected a PIL.Image.Image instance")
    prepared = _normalize(image, jpeg_output=jpeg_output)
    table = _JPEG_MODES if jpeg_output else _JXL_MODES
    pixel_format = table.get(prepared.mode)
    if pixel_format is None:
        raise ValueError(f"unsupported Pillow mode {image.mode!r}")
    return (
        _buffer_from_image(prepared),
        prepared.width,
        prepared.height,
        pixel_format,
    )


def format_from_image(image: "Image.Image", *, jpeg: bool = False) -> str:
    """Returns the jixelli pixel format that matches a PIL image.

    Modes without a direct layout are converted first, so the result always
    describes the samples the encoder will receive.
    """
    _, _, _, pixel_format = _prepare(image, jpeg_output=jpeg)
    return pixel_format


def _resolve_format(options: dict[str, Any], pixel_format: str) -> None:
    explicit = options.pop("format", None)
    if explicit is None:
        options["format"] = pixel_format
        return
    if str(explicit) != pixel_format:
        raise ValueError(
            f"format {explicit!r} does not match the image layout ({pixel_format!r})",
        )
    options["format"] = pixel_format


def encode_jxl(image: "Image.Image", **options: Any) -> bytes:
    """Encodes a PIL image into JPEG XL.

    Extra keyword arguments are forwarded to jixelli.jxl.encode.
    """
    buffer, width, height, pixel_format = _prepare(image, jpeg_output=False)
    options = dict(options)
    _resolve_format(options, pixel_format)
    return jxl.encode(buffer, width, height, **options)


def encode_jpeg(image: "Image.Image", **options: Any) -> bytes:
    """Encodes a PIL image into JPEG.

    Extra keyword arguments are forwarded to jixelli.jpeg.encode. Alpha
    channels are encoded as an ignored fourth channel.
    """
    buffer, width, height, pixel_format = _prepare(image, jpeg_output=True)
    options = dict(options)
    _resolve_format(options, pixel_format)
    return jpeg.encode(buffer, width, height, **options)
