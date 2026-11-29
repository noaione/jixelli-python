"""Lossless optimization of existing PNG and JPEG files."""

from __future__ import annotations

import io

import pytest
from helpers import count_scans, frame_info, jpeg_segments, rgb_image, smooth_rgb_image
from PIL import Image

import jixelli


def png_bytes(image: Image.Image) -> bytes:
    buffer = io.BytesIO()
    image.save(buffer, "PNG")
    return buffer.getvalue()


def jpeg_bytes(image: Image.Image, **kwargs) -> bytes:
    buffer = io.BytesIO()
    image.save(buffer, "JPEG", **kwargs)
    return buffer.getvalue()


def test_png_shrinks_and_preserves_pixels() -> None:
    image = Image.frombytes("RGB", (96, 96), smooth_rgb_image(96, 96))
    source = png_bytes(image)
    optimized = jixelli.optimize_png(source)
    assert len(optimized) <= len(source)
    assert Image.open(io.BytesIO(optimized)).tobytes() == image.tobytes()


def test_png_is_deterministic() -> None:
    source = png_bytes(Image.frombytes("RGB", (64, 64), rgb_image(64, 64)))
    assert jixelli.optimize_png(source) == jixelli.optimize_png(source)


def test_png_level_zero_is_accepted() -> None:
    source = png_bytes(Image.frombytes("RGB", (32, 32), rgb_image(32, 32)))
    assert jixelli.optimize_png(source, level=0)[:8] == b"\x89PNG\r\n\x1a\n"


def test_png_level_out_of_range() -> None:
    source = png_bytes(Image.frombytes("RGB", (32, 32), rgb_image(32, 32)))
    with pytest.raises(ValueError, match=r"0\.\.=6"):
        jixelli.optimize_png(source, level=7)


def test_png_rejects_invalid_data() -> None:
    with pytest.raises(ValueError):
        jixelli.optimize_png(b"not a png")


def test_jpeg_shrinks_baseline_and_preserves_pixels() -> None:
    pixels = smooth_rgb_image(96, 96)
    image = Image.frombytes("RGB", (96, 96), pixels)
    source = jpeg_bytes(image, quality=90)
    optimized = jixelli.optimize_jpeg(source)
    assert len(optimized) <= len(source)
    assert Image.open(io.BytesIO(optimized)).tobytes() == Image.open(io.BytesIO(source)).tobytes()
    marker, *_ = frame_info(optimized)
    assert marker == 0xC2
    assert count_scans(optimized) >= 1


def test_jpeg_never_grows_our_own_output() -> None:
    source = jixelli.encode_jpeg(smooth_rgb_image(64, 64), 64, 64, quality=90)
    optimized = jixelli.optimize_jpeg(source)
    assert len(optimized) <= len(source)
    assert Image.open(io.BytesIO(optimized)).tobytes() == Image.open(io.BytesIO(source)).tobytes()


def test_jpeg_preserves_markers() -> None:
    pixels = smooth_rgb_image(64, 64)
    image = Image.frombytes("RGB", (64, 64), pixels)
    icc = b"jixelli-test-icc" * 8
    comment = b"jixelli test comment"
    source = jpeg_bytes(image, quality=88, icc_profile=icc, comment=comment)
    optimized = jixelli.optimize_jpeg(source)
    segments = list(jpeg_segments(optimized))
    assert any(marker == 0xE2 and icc in payload for marker, payload in segments)
    assert any(marker == 0xFE and comment in payload for marker, payload in segments)
    assert Image.open(io.BytesIO(optimized)).tobytes() == Image.open(io.BytesIO(source)).tobytes()


def test_jpeg_rejects_invalid_data() -> None:
    with pytest.raises(jixelli.JpegliError):
        jixelli.optimize_jpeg(b"not a jpeg")


def test_jpeg_rejects_arithmetic() -> None:
    source = jixelli.encode_jhm17(rgb_image(16, 16), 16, 16, arithmetic_coding=True)
    with pytest.raises(jixelli.JpegliError):
        jixelli.optimize_jpeg(source)
