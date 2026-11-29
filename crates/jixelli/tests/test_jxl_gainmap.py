"""HDR gain maps."""

from __future__ import annotations

import pytest
from conftest import requires_djxl
from helpers import JXL_CONTAINER, rgb_image

import jixelli


def _identity_map(width: int = 8, height: int = 8) -> jixelli.GainMap:
    return jixelli.GainMap(
        pixels=bytes([32] * (width * height)),
        width=width,
        height=height,
        format="gray8",
        metadata=jixelli.GainMapMetadata(max=(1.0, 1.0, 1.0), alternate_hdr_headroom=1.0),
    )


def test_gain_map_writes_jhgm_box() -> None:
    encoded = jixelli.encode_jxl(rgb_image(), 16, 16, gain_map=_identity_map())
    assert encoded.startswith(JXL_CONTAINER)
    assert b"jhgm" in encoded


def test_gain_map_rgb_and_distance() -> None:
    gain = jixelli.GainMap(
        pixels=bytes([64] * (8 * 8 * 3)),
        width=8,
        height=8,
        format="rgb8",
        distance=2.0,
        lossless=True,
        alternate_color_space="bt2020_pq",
    )
    encoded = jixelli.encode_jxl(rgb_image(), 16, 16, gain_map=gain, lossless=True)
    assert b"jhgm" in encoded


def test_gain_map_dimension_mismatch() -> None:
    gain = jixelli.GainMap(pixels=b"\x10" * 3, width=8, height=8)
    with pytest.raises(ValueError, match="gain map pixels"):
        jixelli.encode_jxl(rgb_image(), 16, 16, gain_map=gain)


def test_gain_map_empty_alternate_icc() -> None:
    gain = jixelli.GainMap(pixels=b"\x10" * 64, width=8, height=8, alternate_icc_profile=b"")
    with pytest.raises(ValueError, match="alternate_icc_profile"):
        jixelli.encode_jxl(rgb_image(), 16, 16, gain_map=gain)


def test_gain_map_bad_format() -> None:
    gain = jixelli.GainMap(pixels=b"\x10" * 64, width=8, height=8, format="rgba8")
    with pytest.raises(ValueError, match="gain_map"):
        jixelli.encode_jxl(rgb_image(), 16, 16, gain_map=gain)


@requires_djxl
def test_gain_map_decodes() -> None:
    from helpers import decode_jxl

    encoded = jixelli.encode_jxl(rgb_image(), 16, 16, gain_map=_identity_map())
    assert decode_jxl(encoded).size == (16, 16)
