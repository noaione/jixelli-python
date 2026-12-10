"""lukisan.gambaran, against a stand-in so it runs without gambaran installed."""

from __future__ import annotations

import io
from array import array
from dataclasses import dataclass
from typing import Any

import pytest
from helpers import rgb_image
from PIL import Image

import lukisan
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
    palette: memoryview | None = None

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
    for encode in (gambaran.encode_tiff, gambaran.encode_jpeg, gambaran.encode_jhm17):
        decoded = decoder.open(encode(inks))
        assert decoded.mode == "CMYK"
        error = [abs(a - b) for a, b in zip(decoded.tobytes(), inks.tobytes(), strict=True)]
        assert sum(error) / len(error) < 8, encode.__name__


@dataclass
class Planar:
    """The attributes of a YUV gambaran.Image."""

    planes: tuple[memoryview, ...]
    mode: str = "YUV"
    bit_depth: int = 8
    width: int = 16
    height: int = 16
    subsampling: str = "4:2:0"
    chroma_site: tuple[float, float] | None = (0.0, 0.5)
    cicp: tuple[int, int, int, bool] | None = (1, 13, 6, False)
    icc_profile: bytes | None = None
    exif: bytes | None = None


def planar(**attributes: Any) -> Planar:
    # Limited range mid gray with a red cast.
    luma = memoryview(bytes([126]) * 256).cast("B", [16, 16])
    blue, red = (memoryview(bytes([value]) * 64).cast("B", [8, 8]) for value in (128, 200))
    return Planar((luma, blue, red), **attributes)


AVIF = pytest.mark.parametrize("encode", [gambaran.encode_libaom, gambaran.encode_maroontree])


@AVIF
def test_takes_yuv_planes_as_they_are(encode: Any) -> None:
    data = encode(planar(), quality=100)
    # nclx: primaries, transfer, matrix, limited range.
    assert b"nclx\0\x01\0\x0d\0\x06\0" in data
    assert Image.open(io.BytesIO(data)).convert("RGB").getpixel((8, 8)) == pytest.approx((243, 69, 128), abs=4)


@AVIF
@pytest.mark.parametrize(("site", "position"), [((0.0, 0.5), 1), ((0.0, 0.0), 2), ((0.5, 0.5), 0)])
def test_states_the_chroma_position(encode: Any, site: tuple[float, float], position: int) -> None:
    data = encode(planar(chroma_site=site))
    assert data[data.index(b"av1C") + 6] & 3 == position
    # The sequence header says it too, not only the container.
    unknown = encode(planar(chroma_site=(0.5, 0.5)))
    changed = sum(a != b for a, b in zip(data, unknown, strict=True))
    assert changed >= 2 if position else changed == 0


@AVIF
@pytest.mark.parametrize(
    ("attributes", "match"),
    [
        ({"subsampling": "4:4:0"}, "4:4:0"),
        ({"chroma_site": (1.0, 0.5)}, "chroma position"),
        ({"bit_depth": 16}, "16-bit"),
        ({"width": 32}, "expected"),
    ],
)
def test_refuses_yuv(encode: Any, attributes: dict[str, Any], match: str) -> None:
    with pytest.raises(ValueError, match=match):
        encode(planar(**attributes))


@AVIF
@pytest.mark.parametrize("name", ["chroma", "color"])
def test_yuv_options_come_from_the_image(encode: Any, name: str) -> None:
    with pytest.raises(TypeError, match="comes from the image"):
        encode(planar(), **{name: "444"})


@AVIF
@pytest.mark.parametrize("subsampling", ["4:2:0", "4:2:2", "4:4:4"])
@pytest.mark.parametrize("depth", [8, 10])
def test_real_gambaran_yuv(encode: Any, subsampling: str, depth: int) -> None:
    decoder = pytest.importorskip("gambaran")
    source = decoder.open(gambaran.encode_png(Picture(rgb_image()))).convert(
        "YUVA", subsampling=subsampling, bit_depth=depth, matrix="bt709", full_range=False
    )
    decoded = decoder.open(encode(source, quality=100))
    assert (decoded.mode, decoded.subsampling, decoded.bit_depth) == ("YUVA", subsampling, depth)
    assert decoded.cicp[2:] == (1, False)
    for before, after in zip(source.planes, decoded.planes, strict=True):
        old, new = (array("B" if depth == 8 else "H", memoryview(plane).tobytes()) for plane in (before, after))
        error = [abs(a - b) for a, b in zip(old, new, strict=True)]
        assert sum(error) / len(error) < 3 << (depth - 8)


def test_maroontree_av2_takes_yuv() -> None:
    assert b"av02" in gambaran.encode_maroontree(planar(), codec="av2")


def webp_planar(**attributes: Any) -> Planar:
    return planar(**{"chroma_site": (0.5, 0.5), "cicp": (2, 2, 6, False), **attributes})


def test_webp_takes_yuv_planes_as_they_are() -> None:
    data = gambaran.encode_webp(webp_planar(), quality=100)
    assert Image.open(io.BytesIO(data)).convert("RGB").getpixel((8, 8)) == pytest.approx((243, 69, 128), abs=4)


def test_webp_keeps_yuva_alpha() -> None:
    colour = webp_planar()
    alpha = memoryview(bytes([77]) * 256).cast("B", [16, 16])
    source = Planar((*colour.planes, alpha), mode="YUVA", chroma_site=(0.5, 0.5), cicp=(2, 2, 6, False))
    data = gambaran.encode_webp(source)
    assert Image.open(io.BytesIO(data)).getchannel("A").getextrema() == (77, 77)


@pytest.mark.parametrize(
    ("attributes", "options"),
    [
        ({"subsampling": "4:4:4"}, {}),
        ({"chroma_site": (0.0, 0.5)}, {}),
        ({"cicp": (2, 2, 6, True)}, {}),
        ({"cicp": (2, 2, 1, False)}, {}),
        ({"cicp": None}, {}),
        ({"cicp": (9, 16, 6, False)}, {}),
        ({"bit_depth": 10}, {}),
        ({}, {"lossless": True}),
        ({}, {"lossless_level": 6}),
        ({}, {"sharp_yuv": True}),
    ],
)
def test_webp_refuses_yuv(attributes: dict[str, Any], options: dict[str, Any]) -> None:
    with pytest.raises(ValueError):
        gambaran.encode_webp(webp_planar(**attributes), **options)


@pytest.mark.parametrize("mode", ["RGB", "RGBA"])
def test_real_gambaran_lossy_webp(mode: str) -> None:
    decoder = pytest.importorskip("gambaran")
    file = io.BytesIO()
    Image.frombytes("RGB", (16, 16), rgb_image()).convert(mode).save(file, "webp")
    source = decoder.open(file.getvalue())
    decoded = decoder.open(gambaran.encode_webp(source, quality=100))
    assert (decoded.mode, decoded.subsampling) == (source.mode, "4:2:0")
    for before, after in zip(source.planes, decoded.planes, strict=True):
        error = [abs(a - b) for a, b in zip(memoryview(before).tobytes(), memoryview(after).tobytes(), strict=True)]
        assert sum(error) / len(error) < 3


@pytest.mark.parametrize("channels", [3, 4])
def test_png_keeps_a_palette_image_indexed(channels: int) -> None:
    colours = bytes([10, 20, 30, 0, 40, 50, 60, 255, 70, 80, 90, 255])
    if channels == 3:
        colours = bytes([10, 20, 30, 40, 50, 60, 70, 80, 90])
    image = Picture(bytes(index % 3 for index in range(256)), mode="P")
    image.palette = memoryview(colours).cast("B", [3, channels])
    data = gambaran.encode_png(image)
    assert data[24:26] == bytes([2, 3])  # bit depth, colour type
    expected = [tuple(colours[at : at + channels]) for at in range(0, len(colours), channels)]
    decoded = Image.open(io.BytesIO(data)).convert("RGBA" if channels == 4 else "RGB")
    assert [decoded.getpixel((x, 0)) for x in range(3)] == expected


def test_jpeg_xyb_ignores_source_icc() -> None:
    image = Picture(rgb_image(), icc_profile=b"source-rgb-profile")
    data = gambaran.encode_jpeg(image, quality=80, xyb=True)
    estimate = lukisan.estimate_jpeg_quality(data)
    assert (estimate.quality, estimate.table, estimate.xyb) == (80, "jpegli", True)
