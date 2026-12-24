"""Verify the latest Illustrator test. Requires Pillow, not Photoshop."""
from pathlib import Path
from io import BytesIO
import json
import zipfile
from PIL import Image, ImageChops, ImageCms

root = Path(__file__).resolve().parents[1]
test = max((root / "target").glob("ai-*"), key=lambda p: p.name)
log = (test / "result.txt").read_text(encoding="utf-8-sig")
print(log)
assert "PASS" in log and "FAIL" not in log
with zipfile.ZipFile(test / "type.pcraft") as archive:
    doc = json.loads(archive.read("manifest.json"))["document"]
    assert doc["icc_profile"]
    if len(doc["layers"]) == 2:
        assert not doc["layers"][0]["visible"] and doc["layers"][1]["visible"]
    else:
        assert len(doc["layers"]) == 3
    full = Image.open(BytesIO(archive.read("composite/full.png")))
    icc = full.info["icc_profile"]
    for name in ["thumb.png", "composite/preview.png"]:
        assert Image.open(BytesIO(archive.read(name))).info["icc_profile"] == icc
    print("ICC", ImageCms.getProfileName(ImageCms.ImageCmsProfile(BytesIO(icc))).strip())
    before = Image.open(test / "before.png").convert("RGBA")
    after = Image.open(test / "after.png").convert("RGBA")
    assert before.size == full.size == after.size == (420, 270)
    for label, candidate in [("PhotoCraft", full), ("Illustrator", after)]:
        diff = ImageChops.difference(before.convert("RGBa"), candidate.convert("RGBa"))
        maximum = max(b for _, b in diff.getextrema())
        print(label, "max premultiplied difference", maximum)
        assert maximum <= 1
    for region in [(18, 20, 198, 240), (275, 20, 387, 240)]:
        assert before.crop(region).getbbox()
    assert 0 < before.getpixel((247, 45))[3] < 255, "Expected feathered edge"
with zipfile.ZipFile(test / "flat.pcraft") as archive:
    flat = Image.open(BytesIO(archive.read("composite/full.png"))).convert("RGBA")
    assert flat.getpixel((35,35)) == (10,110,235,255)
    assert flat.getpixel((220,35)) == (240,70,25,255)
    assert flat.getpixel((0,0))[3] == 0
if "Destination sRGB" in log:
    expected = json.loads((root / "target/P3-expected.txt").read_text())
    actual = Image.open(test / "rgb.png").convert("RGBA").getpixel((20,20))
    print("Display P3 to sRGB", actual, "expected", expected)
    assert max(abs(a - b) for a, b in zip(actual, expected)) <= 1
