"""Buffer-protocol handling."""

from __future__ import annotations

from array import array

import numpy as np
import pytest
from helpers import rgb_image

import jixelli


def test_bytes_and_bytearray() -> None:
    pixels = rgb_image()
    expected = jixelli.encode_jxl(pixels, 16, 16, lossless=True)
    assert jixelli.encode_jxl(bytearray(pixels), 16, 16, lossless=True) == expected


def test_memoryview() -> None:
    pixels = rgb_image()
    expected = jixelli.encode_jxl(pixels, 16, 16, lossless=True)
    assert jixelli.encode_jxl(memoryview(pixels), 16, 16, lossless=True) == expected


def test_numpy_array() -> None:
    pixels = np.frombuffer(rgb_image(), dtype=np.uint8).reshape(16, 16, 3)
    expected = jixelli.encode_jxl(pixels.tobytes(), 16, 16, lossless=True)
    assert jixelli.encode_jxl(pixels, 16, 16, lossless=True) == expected
    assert jixelli.encode_jpeg(pixels, 16, 16, quality=90) == jixelli.encode_jpeg(pixels.tobytes(), 16, 16, quality=90)


def test_numpy_non_contiguous_rejected() -> None:
    pixels = np.zeros((16, 16, 3), dtype=np.uint8)
    view = pixels[::2]
    with pytest.raises(ValueError, match="C-contiguous"):
        jixelli.encode_jxl(view, 8, 16, lossless=True)


def test_wrong_dtype_rejected() -> None:
    pixels = np.zeros((16, 16, 3), dtype=np.uint8)
    with pytest.raises(TypeError):
        jixelli.encode_jxl(pixels, 16, 16, format="rgb16", lossless=True)


def test_list_rejected() -> None:
    with pytest.raises(TypeError):
        jixelli.encode_jxl([0] * 768, 16, 16)


def test_bytearray_is_not_mutated() -> None:
    pixels = bytearray(rgb_image())
    snapshot = bytes(pixels)
    jixelli.encode_jxl(pixels, 16, 16, distance=2.0)
    jixelli.encode_jpeg(pixels, 16, 16, quality=80)
    assert bytes(pixels) == snapshot


def test_uint16_array() -> None:
    values = array("H", [1000] * (8 * 8 * 3))
    assert jixelli.encode_jxl(values, 8, 8, format="rgb16", lossless=True)
    assert jixelli.encode_jpeg(values, 8, 8, format="rgb16", quality=80)


def test_float32_array() -> None:
    values = array("f", [0.5] * (8 * 8 * 3))
    assert jixelli.encode_jxl(values, 8, 8, format="rgb_f32", distance=1.0)
    assert jixelli.encode_jpeg(values, 8, 8, format="rgb_f32", quality=80)
