"""HEIC encoding through the hpvca encoder."""

from __future__ import annotations

import io
import shutil
import subprocess
import tempfile
from array import array
from pathlib import Path
from typing import Any, cast

import pytest
from helpers import gray_image, psnr, rgb_image, rgba_image, smooth_rgb_image
from PIL import Image

import lukisan

HEIF_DEC = shutil.which("heif-dec")
requires_heif = pytest.mark.skipif(HEIF_DEC is None, reason="heif-dec is not installed")


def decode(data: bytes) -> Image.Image:
    with tempfile.TemporaryDirectory() as folder:
        source, target = Path(folder, "in.heic"), Path(folder, "out.png")
        source.write_bytes(data)
        subprocess.run([str(HEIF_DEC), str(source), str(target)], check=True, capture_output=True)
        image = Image.open(io.BytesIO(target.read_bytes()))
        image.load()
        return image


def test_container_and_determinism() -> None:
    first = lukisan.encode_hpvca(rgb_image(), 16, 16, quality=50)
    assert first[4:8] == b"ftyp"
    assert first == lukisan.encode_hpvca(rgb_image(), 16, 16, quality=50)


@requires_heif
@pytest.mark.parametrize(
    ("format_name", "data"),
    [("gray", gray_image()), ("graya", bytes([90, 200] * 256)), ("rgb", rgb_image()), ("rgba", rgba_image())],
)
def test_formats_decode(format_name: str, data: bytes) -> None:
    image = decode(lukisan.encode_hpvca(data, 16, 16, format=format_name, quality=90))
    assert image.size == (16, 16)
    if format_name.endswith("a"):
        assert "A" in image.mode


@requires_heif
def test_quality_is_close() -> None:
    data = smooth_rgb_image()
    image = decode(lukisan.encode_hpvca(data, 32, 32, quality=95, chroma="444"))
    assert psnr(data, image.convert("RGB").tobytes()) > 30


@requires_heif
@pytest.mark.parametrize(
    ("format_name", "mode", "data"),
    [("rgb", "RGB", rgb_image()), ("gray", "L", gray_image()), ("rgba", "RGBA", rgba_image())],
)
def test_lossless_is_exact(format_name: str, mode: str, data: bytes) -> None:
    image = decode(lukisan.encode_hpvca(data, 16, 16, format=format_name, lossless=True))
    assert image.convert(mode).tobytes() == data


@pytest.mark.parametrize("bit_depth", [10, 12])
def test_high_bit_depth(bit_depth: int) -> None:
    data = array("H", [(1 << bit_depth) - 1]) * (16 * 16 * 3)
    assert lukisan.encode_hpvca(data, 16, 16, bit_depth=bit_depth)[4:8] == b"ftyp"
    data[0] = 1 << bit_depth
    with pytest.raises(ValueError, match="pixel values"):
        lukisan.encode_hpvca(data, 16, 16, bit_depth=bit_depth)


@pytest.mark.parametrize("member", list(lukisan.HpvcaParallelism) + list(lukisan.HpvcaSpeed))
def test_enums_are_accepted(member: str) -> None:
    name = "speed" if isinstance(member, lukisan.HpvcaSpeed) else "parallelism"
    assert lukisan.encode_hpvca(rgb_image(), 16, 16, **cast("dict[str, Any]", {name: member}))


def test_errors() -> None:
    with pytest.raises(TypeError, match="bogus"):
        lukisan.encode_hpvca(rgb_image(), 16, 16, bogus=1)
    with pytest.raises(ValueError, match="quality"):
        lukisan.encode_hpvca(rgb_image(), 16, 16, quality=0)
    with pytest.raises(ValueError, match="16384"):
        lukisan.encode_hpvca(b"", 16385, 1)
