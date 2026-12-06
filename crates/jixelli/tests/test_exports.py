"""Public surface and version reporting."""

from __future__ import annotations

import re

import pytest

import jixelli

ENUM_CASES = [
    (jixelli.Speed, "speed"),
    (jixelli.Orientation, "orientation"),
    (jixelli.CodingTransform, "coding_transform"),
    (jixelli.LossyModular, "lossy_modular"),
    (jixelli.GroupOrder, "group_order"),
    (jixelli.Arbiter, "arbiter"),
    (jixelli.DecodingSpeed, "decoding_speed"),
    (jixelli.ColorSpacePreset, "color_space"),
    (jixelli.WhitePoint, "white_point"),
    (jixelli.Primaries, "primaries"),
    (jixelli.TransferFunction, "transfer_function"),
    (jixelli.RenderingIntent, "rendering_intent"),
]


def test_version_string() -> None:
    assert re.match(r"^\d+\.\d+\.\d+", jixelli.__version__)


def test_all_names_resolve() -> None:
    for name in jixelli.__all__:
        assert hasattr(jixelli, name), name


def test_build_info() -> None:
    info = jixelli.__build_info__
    assert info["jixelli"] == jixelli.__version__
    assert isinstance(info["libjpeg_version"], int)
    assert info["python"]


def test_jpegli_version() -> None:
    version = jixelli.jpegli_version()
    assert version.version.count(".") == 2
    assert version.libjpeg_version > 0


def test_quality_to_distance_is_monotonic() -> None:
    distances = [jixelli.quality_to_distance(quality) for quality in (10, 50, 90, 100)]
    assert distances == sorted(distances, reverse=True)
    assert distances[-1] < distances[0]


@pytest.mark.parametrize(("enum", "option"), ENUM_CASES)
def test_jxl_enum_values_are_accepted(enum: type, option: str) -> None:
    pixel = b"\x80\x80\x80"
    for member in enum:
        encoded = jixelli.encode_jxl(pixel, 1, 1, lossless=True, **{option: member})
        assert encoded[:2] in (b"\xff\x0a", b"\x00\x00")


def test_jpeg_enum_values_are_accepted() -> None:
    pixel = bytes([128] * (4 * 4 * 3))
    for member in jixelli.ChromaSubsampling:
        assert jixelli.encode_jpeg(pixel, 4, 4, quality=80, chroma_subsampling=member)
    for member in jixelli.DensityUnit:
        assert jixelli.encode_jpeg(pixel, 4, 4, quality=80, density_unit=member)


def test_plain_strings_are_accepted() -> None:
    pixel = bytes([128] * (4 * 4 * 3))
    assert jixelli.encode_jxl(pixel, 4, 4, speed="medium_slow", lossless=True)
    assert jixelli.encode_jpeg(pixel, 4, 4, quality=70, chroma_subsampling="422")


def test_metadata_enums_are_str_enums() -> None:
    assert jixelli.MetadataGroup.IFD0 == "IFD0"
    assert jixelli.MetadataGroup.PDF == "PDF"
    assert jixelli.MetadataGroup.POST_SCRIPT == "PostScript"
    assert jixelli.MetadataGroup.PDF_UPDATE == "PDF-update"
    assert jixelli.SidecarFormat.XMP == "xmp"
    assert jixelli.MetadataByteOrder.BIG == "big"
    assert jixelli.EditOutcome.APPLIED == "applied"
    assert jixelli.KeepIcc.FOREIGN == "foreign"
    assert jixelli.metadata.read is jixelli.read_metadata
    assert jixelli.metadata.read_path is jixelli.read_metadata_path
    assert jixelli.metadata.read_batch is jixelli.read_metadata_batch
    assert jixelli.metadata.rewrite is jixelli.rewrite_metadata
    assert jixelli.metadata.rewrite_path is jixelli.rewrite_metadata_path
    assert jixelli.metadata.rewrite_batch is jixelli.rewrite_metadata_batch
    assert jixelli.metadata.strip is jixelli.strip_metadata
    assert jixelli.metadata.strip_path is jixelli.strip_metadata_path
    assert jixelli.metadata.strip_batch is jixelli.strip_metadata_batch
    assert jixelli.metadata.has_foreign_icc is jixelli.has_foreign_icc
    assert jixelli.metadata.has_foreign_icc_path is jixelli.has_foreign_icc_path
    assert jixelli.metadata.create_sidecar is jixelli.create_sidecar
    assert hasattr(jixelli.metadata, "BatchResult")
