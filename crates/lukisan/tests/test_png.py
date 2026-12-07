"""PNG encoding."""

from __future__ import annotations

import io
from array import array

import pytest
from helpers import gray_image, rgb_image, rgba_image
from PIL import Image

import lukisan


def decode(data: bytes) -> Image.Image:
    image = Image.open(io.BytesIO(data))
    image.load()
    return image


@pytest.mark.parametrize("compression", [0, 1, 6, 9])
@pytest.mark.parametrize(
    ("format_name", "data", "mode"),
    [
        ("gray", gray_image(), "L"),
        ("graya", bytes([90, 200] * 256), "LA"),
        ("rgb", rgb_image(), "RGB"),
        ("rgba", rgba_image(), "RGBA"),
    ],
)
def test_roundtrip_is_exact(format_name: str, data: bytes, mode: str, compression: int) -> None:
    image = decode(lukisan.encode_png(data, 16, 16, format=format_name, compression=compression))
    assert (image.mode, image.size, image.tobytes()) == (mode, (16, 16), data)


@pytest.mark.parametrize(("bit_depth", "sample", "word"), [(10, 1023, 65535), (12, 0x801, 0x8018), (16, 513, 513)])
def test_high_bit_depth(bit_depth: int, sample: int, word: int) -> None:
    out = lukisan.encode_png(array("H", [sample] * 4), 2, 2, format="gray", bit_depth=bit_depth)
    assert out[24] == 16
    assert (b"sBIT" in out) == (bit_depth != 16)
    assert decode(out).getpixel((1, 1)) == word


def test_metadata_chunks() -> None:
    out = lukisan.encode_png(rgb_image(), 16, 16, color="bt2020_pq", exif=b"MM\x00*\x00\x00\x00\x08\x00\x00")
    assert b"cICP\x09\x10\x00\x01" in out
    assert out.index(b"eXIf") < out.index(b"IDAT")
    icc = bytes(range(128))
    assert decode(lukisan.encode_png(rgb_image(), 16, 16, icc_profile=icc)).info["icc_profile"] == icc


def test_errors() -> None:
    with pytest.raises(TypeError, match="bogus"):
        lukisan.encode_png(rgb_image(), 16, 16, bogus=1)
    with pytest.raises(ValueError, match="compression"):
        lukisan.encode_png(rgb_image(), 16, 16, compression=10)
    with pytest.raises(ValueError, match="pixel values"):
        lukisan.encode_png(array("H", [1024]), 1, 1, format="gray", bit_depth=10)
    with pytest.raises(ValueError, match="non-zero"):
        lukisan.encode_png(b"", 0, 1)
