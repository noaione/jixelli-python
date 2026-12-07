"""WebP encoding through libwebp."""

from __future__ import annotations

import io
from typing import Any, cast

import pytest
from helpers import gray_image, psnr, rgb_image, rgba_image, smooth_rgb_image
from PIL import Image, features

import lukisan

pytestmark = pytest.mark.skipif(not features.check("webp"), reason="Pillow has no WebP decoder")


def decode(data: bytes) -> Image.Image:
    image = Image.open(io.BytesIO(data))
    image.load()
    return image


@pytest.mark.parametrize(
    ("format_name", "mode", "data"),
    [
        ("gray", "L", gray_image()),
        ("graya", "LA", bytes([90, 200, 17, 0] * 128)),
        ("rgb", "RGB", rgb_image()),
        ("rgba", "RGBA", rgba_image()),
    ],
)
def test_lossless_is_exact(format_name: str, mode: str, data: bytes) -> None:
    out = lukisan.encode_webp(data, 16, 16, format=format_name, lossless=True, exact=True)
    assert (out[:4], out[8:12]) == (b"RIFF", b"WEBP")
    assert decode(out).convert(mode).tobytes() == data


@pytest.mark.parametrize("sharp_yuv", [False, True])
def test_lossy_is_close(sharp_yuv: bool) -> None:
    # No colour jumps: WebP always subsamples chroma, which blurs hard edges.
    data = bytes(value for y in range(32) for x in range(32) for value in (x * 6, y * 6, 128))
    out = lukisan.encode_webp(data, 32, 32, quality=95, sharp_yuv=sharp_yuv)
    assert psnr(data, decode(out).tobytes()) > 30


def test_threads_do_not_change_the_output() -> None:
    data = smooth_rgb_image(600, 600)
    for lossless in (False, True):
        serial = lukisan.encode_webp(data, 600, 600, lossless=lossless, threads=False)
        assert serial == lukisan.encode_webp(data, 600, 600, lossless=lossless, threads=True)


def test_metadata() -> None:
    icc, exif, xmp = bytes(range(128)), b"MM\x00*\x00\x00\x00\x08\x00\x00", b"<x:xmpmeta/>"
    image = decode(lukisan.encode_webp(rgba_image(), 16, 16, format="rgba", icc_profile=icc, exif=exif, xmp=xmp))
    assert image.mode == "RGBA"
    assert (image.info["icc_profile"], image.info["xmp"]) == (icc, xmp)
    assert image.info["exif"].endswith(exif)


@pytest.mark.parametrize(
    ("options", "message"),
    [({"quality": 101}, "quality"), ({"method": 7}, "method"), ({"alpha_quality": 101}, "alpha_quality")],
)
def test_option_ranges(options: dict[str, int], message: str) -> None:
    with pytest.raises(ValueError, match=message):
        lukisan.encode_webp(rgb_image(), 16, 16, **cast("dict[str, Any]", options))


def test_size_limit() -> None:
    with pytest.raises(ValueError, match="16383"):
        lukisan.encode_webp(b"", 16384, 1)
    assert lukisan.encode_webp(bytes(16383 * 3), 16383, 1)
