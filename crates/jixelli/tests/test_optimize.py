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


def png_chunks(data: bytes) -> list[tuple[bytes, bytes]]:
    """Splits a PNG into (chunk type, payload) pairs."""
    chunks: list[tuple[bytes, bytes]] = []
    position = 8
    while position < len(data):
        length = int.from_bytes(data[position : position + 4], "big")
        kind = data[position + 4 : position + 8]
        chunks.append((kind, data[position + 8 : position + 8 + length]))
        position += 12 + length
    return chunks


def test_png_strip_all_drops_ancillary_chunks() -> None:
    from PIL.PngImagePlugin import PngInfo

    image = Image.frombytes("RGB", (48, 48), smooth_rgb_image(48, 48))
    info = PngInfo()
    info.add_text("Comment", "jixelli")
    buffer = io.BytesIO()
    image.save(buffer, "PNG", pnginfo=info, compress_level=0)
    source = buffer.getvalue()
    assert any(kind == b"tEXt" for kind, _ in png_chunks(source))
    stripped = jixelli.optimize_png(source, strip="all")
    assert not any(kind == b"tEXt" for kind, _ in png_chunks(stripped))
    assert Image.open(io.BytesIO(stripped)).tobytes() == image.tobytes()


def test_png_filters_and_deflate_options() -> None:
    image = Image.frombytes("RGB", (48, 48), smooth_rgb_image(48, 48))
    source = png_bytes(image)
    for optimized in (
        jixelli.optimize_png(source, filters=("none", "sub")),
        jixelli.optimize_png(source, filters=("entropy", "bigrams")),
        jixelli.optimize_png(source, deflate="zopfli", zopfli_iterations=1),
        jixelli.optimize_png(source, compression=12),
        jixelli.optimize_png(source, interlace=True),
    ):
        assert Image.open(io.BytesIO(optimized)).tobytes() == image.tobytes()


def test_png_interlace_option_sets_adam7() -> None:
    # Store without compression: any optimized rewrite is smaller, so the
    # never-grow rule cannot return the input and swallow the interlace request.
    image = Image.frombytes("RGB", (256, 256), smooth_rgb_image(256, 256))
    buffer = io.BytesIO()
    image.save(buffer, "PNG", compress_level=0)
    source = buffer.getvalue()
    optimized = jixelli.optimize_png(source, interlace=True)
    assert len(optimized) < len(source)
    ihdr = next(payload for kind, payload in png_chunks(optimized) if kind == b"IHDR")
    assert ihdr[12] == 1


def test_png_rejects_unknown_and_out_of_range_options() -> None:
    source = png_bytes(Image.frombytes("RGB", (32, 32), rgb_image(32, 32)))
    with pytest.raises(TypeError):
        jixelli.optimize_png(source, bogus=1)
    with pytest.raises(ValueError):
        jixelli.optimize_png(source, compression=13)
    with pytest.raises(ValueError):
        jixelli.optimize_png(source, filters=("bogus",))


def test_png_options_object() -> None:
    image = Image.frombytes("RGB", (32, 32), smooth_rgb_image(32, 32))
    source = png_bytes(image)
    options = jixelli.PngOptimizeOptions(level=1)
    assert Image.open(io.BytesIO(options.optimize(source))).tobytes() == image.tobytes()
    with pytest.raises(TypeError):
        jixelli.optimize_png(source, options, level=3)


def test_jpeg_sequential_layout() -> None:
    image = Image.frombytes("RGB", (48, 48), smooth_rgb_image(48, 48))
    source = jpeg_bytes(image, quality=90)
    optimized = jixelli.optimize_jpeg(source, progressive_search=False, progressive_level=0)
    marker, *_ = frame_info(optimized)
    assert marker == 0xC0
    assert count_scans(optimized) == 1
    assert Image.open(io.BytesIO(optimized)).tobytes() == Image.open(io.BytesIO(source)).tobytes()


def test_jpeg_fixed_progressive_level() -> None:
    image = Image.frombytes("RGB", (48, 48), smooth_rgb_image(48, 48))
    source = jpeg_bytes(image, quality=90)
    optimized = jixelli.optimize_jpeg(source, progressive_search=False, progressive_level=1)
    marker, *_ = frame_info(optimized)
    assert marker == 0xC2
    assert count_scans(optimized) >= 3


def test_jpeg_custom_scan_script() -> None:
    # A Pillow baseline leaves the Huffman tables unoptimised, so the
    # sequential rewrite is guaranteed to be smaller and therefore kept.
    image = Image.frombytes("RGB", (48, 48), smooth_rgb_image(48, 48))
    source = jpeg_bytes(image, quality=90)
    optimized = jixelli.optimize_jpeg(source, scan_script=(((0, 1, 2), 0, 63, 0, 0),))
    marker, *_ = frame_info(optimized)
    assert marker == 0xC0
    assert Image.open(io.BytesIO(optimized)).tobytes() == Image.open(io.BytesIO(source)).tobytes()
    forced = jixelli.optimize_jpeg(source, scan_script=(((0, 1, 2), 0, 63, 0, 0),), progressive_search=True)
    marker, *_ = frame_info(forced)
    assert marker == 0xC0


def test_jpeg_restart_interval() -> None:
    image = Image.frombytes("RGB", (48, 48), smooth_rgb_image(48, 48))
    source = jpeg_bytes(image, quality=90)
    optimized = jixelli.optimize_jpeg(source, restart_interval=2)
    segments = list(jpeg_segments(optimized))
    assert any(marker == 0xDD for marker, _ in segments)
    assert Image.open(io.BytesIO(optimized)).tobytes() == Image.open(io.BytesIO(source)).tobytes()


def test_jpeg_drops_selected_markers() -> None:
    image = Image.frombytes("RGB", (48, 48), smooth_rgb_image(48, 48))
    icc = b"jixelli-test-icc" * 8
    comment = b"jixelli test comment"
    source = jpeg_bytes(image, quality=88, icc_profile=icc, comment=comment)
    optimized = jixelli.optimize_jpeg(source, keep_icc=False, keep_comments=False)
    segments = list(jpeg_segments(optimized))
    assert not any(marker == 0xE2 for marker, _ in segments)
    assert not any(marker == 0xFE for marker, _ in segments)
    assert Image.open(io.BytesIO(optimized)).tobytes() == Image.open(io.BytesIO(source)).tobytes()


def test_jpeg_optimize_huffman_off_and_unknown_option() -> None:
    pixels = smooth_rgb_image(48, 48)
    source = jixelli.encode_jpeg(pixels, 48, 48, quality=90)
    plain = jixelli.optimize_jpeg(source, optimize_huffman=False)
    optimized = jixelli.optimize_jpeg(source)
    assert len(optimized) <= len(plain)
    with pytest.raises(TypeError):
        jixelli.optimize_jpeg(source, bogus=True)


def test_jpeg_options_object() -> None:
    image = Image.frombytes("RGB", (32, 32), smooth_rgb_image(32, 32))
    source = jpeg_bytes(image, quality=88)
    options = jixelli.JpegOptimizeOptions(keep_comments=False)
    assert Image.open(io.BytesIO(options.optimize(source))).tobytes() == Image.open(io.BytesIO(source)).tobytes()


def test_jpeg_optimize_threads_match_serial() -> None:
    image = Image.frombytes("RGB", (256, 256), smooth_rgb_image(256, 256))
    source = jpeg_bytes(image, quality=90)
    serial = jixelli.optimize_jpeg(source, threads=1)
    two = jixelli.optimize_jpeg(source, threads=2)
    auto_zero = jixelli.optimize_jpeg(source, threads=0)
    auto_none = jixelli.optimize_jpeg(source, threads=None)
    assert two == serial
    assert auto_zero == serial
    assert auto_none == serial
    assert len(serial) <= len(source)
