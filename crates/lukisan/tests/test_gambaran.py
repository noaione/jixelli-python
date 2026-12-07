"""lukisan.gambaran, against a stand-in so it runs without gambaran installed."""

from __future__ import annotations

import io
from array import array
from dataclasses import dataclass
from typing import Any

import pytest
from helpers import rgb_image
from PIL import Image

from lukisan import gambaran

EXIF = b"MM\0*\0\0\0\x08\0\0"


@dataclass
class Picture:
    """The attributes and buffer of a gambaran.Image."""

    data: Any
    mode: str = "RGB"
    bit_depth: int = 8
    width: int = 16
    height: int = 16
    icc_profile: bytes | None = None
    exif: bytes | None = None
    cicp: tuple[int, int, int, bool] | None = None

    @property
    def channels(self) -> int:
        return {"L": 1, "F": 1, "LA": 2, "RGB": 3, "RGBA": 4, "CMYK": 4}.get(self.mode, 1)

    @property
    def is_float(self) -> bool:
        return self.bit_depth == 32

    def __buffer__(self, flags: int) -> memoryview[Any]:
        view = memoryview(self.data).cast("B")
        code = "B" if self.bit_depth == 8 else "f" if self.is_float else "H"
        return view.cast(code, [self.height, self.width, self.channels])


def picture(mode: str = "RGB", bit_depth: int = 8, **attributes: Any) -> Picture:
    made = Picture(b"", mode=mode, bit_depth=bit_depth, **attributes)
    samples = made.width * made.height * made.channels
    if bit_depth == 8:
        made.data = bytes(index % 256 for index in range(samples))
    else:
        made.data = array("f" if bit_depth == 32 else "H", [0] * samples)
    return made


@pytest.mark.parametrize(
    "encode",
    [
        gambaran.encode_jxl,
        gambaran.encode_jpeg,
        gambaran.encode_jhm17,
        gambaran.encode_maroontree,
        gambaran.encode_libaom,
        gambaran.encode_png,
        gambaran.encode_tiff,
        gambaran.encode_webp,
    ],
)
def test_every_encoder_takes_rgb(encode: Any) -> None:
    assert encode(Picture(rgb_image(), exif=EXIF))


@pytest.mark.parametrize(
    ("encode", "mode", "bit_depth"),
    [
        (gambaran.encode_jxl, "LA", 10),
        (gambaran.encode_jxl, "RGBA", 16),
        (gambaran.encode_jxl, "F", 32),
        (gambaran.encode_jpeg, "RGBA", 8),
        (gambaran.encode_jpeg, "L", 16),
        (gambaran.encode_libaom, "RGB", 10),
        (gambaran.encode_png, "LA", 12),
        (gambaran.encode_tiff, "CMYK", 16),
        (gambaran.encode_tiff, "RGB", 32),
        (gambaran.encode_webp, "LA", 8),
    ],
)
def test_layouts(encode: Any, mode: str, bit_depth: int) -> None:
    assert encode(picture(mode, bit_depth))


def test_pixels_and_metadata_arrive() -> None:
    out = gambaran.encode_png(Picture(rgb_image(), exif=b"Exif\0\0" + EXIF))
    image = Image.open(io.BytesIO(out))
    assert image.tobytes() == rgb_image()
    assert out[out.index(b"eXIf") + 4 :].startswith(EXIF)
    assert b"eXIf" not in gambaran.encode_png(Picture(rgb_image(), exif=EXIF), exif=None)


def test_color_tag() -> None:
    hdr = Picture(rgb_image(), cicp=(9, 16, 0, True))
    out = gambaran.encode_png(hdr)
    assert out[out.index(b"cICP") + 4 :][:2] == bytes([9, 16])
    with pytest.raises(ValueError, match="cannot tag"):
        gambaran.encode_webp(hdr)
    assert gambaran.encode_webp(hdr, icc_profile=b"profile")
    assert b"cICP" not in gambaran.encode_png(Picture(rgb_image(), cicp=(1, 13, 0, True)))


@pytest.mark.parametrize(
    ("encode", "mode", "bit_depth"),
    [
        (gambaran.encode_png, "F", 32),
        (gambaran.encode_png, "CMYK", 8),
        (gambaran.encode_tiff, "RGB", 10),
        (gambaran.encode_webp, "RGB", 16),
        (gambaran.encode_jpeg, "LA", 8),
        (gambaran.encode_jxl, "CMYKA", 8),
    ],
)
def test_refused_layouts(encode: Any, mode: str, bit_depth: int) -> None:
    with pytest.raises(ValueError, match=r"convert\(\)"):
        encode(picture(mode, bit_depth))


def test_jpeg_cmyk_keeps_its_inks() -> None:
    inks = bytes([200, 40, 0, 10]) * 256
    source = Picture(inks, mode="CMYK")
    for encode in (gambaran.encode_jpeg, gambaran.encode_jhm17):
        assert Image.open(io.BytesIO(encode(source))).getpixel((0, 0)) == pytest.approx((200, 40, 0, 10), abs=3)


def test_wrong_input() -> None:
    with pytest.raises(ValueError, match=r"convert\(\)"):
        gambaran.encode_png(picture("YUV"))
    with pytest.raises(TypeError, match=r"gambaran\.Image"):
        gambaran.encode_png(b"abc")
    with pytest.raises(TypeError, match="comes from the image"):
        gambaran.encode_png(picture(), bit_depth=8)


def test_real_gambaran_images() -> None:
    decoder = pytest.importorskip("gambaran")
    source = decoder.open(gambaran.encode_png(Picture(rgb_image())))
    for encode in (gambaran.encode_png, gambaran.encode_tiff):
        assert decoder.open(encode(source)).tobytes() == rgb_image()
    # CMYK polarity: 0 means no ink on both sides.
    inks = source.convert("CMYK")
    # gambaran cannot read jhm17's default subsampled CMYK, hence 4:4:4 there.
    for encode, options in (
        (gambaran.encode_tiff, {}),
        (gambaran.encode_jpeg, {}),
        (gambaran.encode_jhm17, {"chroma_subsampling": "444"}),
    ):
        decoded = decoder.open(encode(inks, **options))
        assert decoded.mode == "CMYK"
        error = [abs(a - b) for a, b in zip(decoded.tobytes(), inks.tobytes(), strict=True)]
        assert sum(error) / len(error) < 8, encode.__name__
