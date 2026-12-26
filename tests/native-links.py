"""Edit and reopen native linked PSD/PSB assets in the actual PhotoCraft app."""
import argparse
import importlib.util
import json
import shutil
from pathlib import Path
from zipfile import ZipFile

spec = importlib.util.spec_from_file_location("dual_app", Path(__file__).with_name("dual-app.py"))
dual = importlib.util.module_from_spec(spec)
spec.loader.exec_module(dual)

PROJECT = "native-links"
MOVED = "native-links-moved"
ASSETS = (
    ("Native PSD", "assets/Logo 100%.psd", "#17cbf2", "#14bf81"),
    ("Native PSB", "assets/素材.psb", "#bf39c4", "#1bb5dd"),
)


def verify_paths(layers):
    for name, path, _, _ in ASSETS:
        assert layers[name] == {"kind": "linked", "path": path}, layers[name]


def check_bundle(path):
    with ZipFile(dual.DOCUMENTS / path) as archive:
        manifest = json.loads(archive.read("manifest.json"))
    layers = {layer["name"]: layer["content"].get("source")
              for layer in dual.layers_in(manifest["document"]["layers"])}
    verify_paths(layers)


def create_assets(pc):
    (dual.DOCUMENTS / PROJECT / "assets").mkdir(parents=True, exist_ok=True)
    for name, path, _, _ in ASSETS:
        pc.run("file.new", width=64, height=48, name=name)
        pc.run("layer.new.layer", name="Base artwork")
        pc.run("edit.fill", contents="color", color="#34528e")
        pc.request("app.save", path=f"{PROJECT}/{path}")
        pc.run("file.close", save="discard")


def edit_in_photocraft(pc, output, returning):
    folder = MOVED if returning else PROJECT
    parent = "ps-edited.pcraft" if returning else "relative.pcraft"
    pc.request("app.open", path=f"{folder}/{parent}")
    verify_paths({name: layer.get("smartSource") for name, layer in dual.inspect(pc).items()})
    for name, path, first_color, last_color in ASSETS:
        label = name.split()[-1]
        source = f"{folder}/{path}"
        pc.request("app.open", path=source)
        layers = dual.inspect(pc)
        original = layers[f"Photoshop {label} child" if returning else "Base artwork"]
        if returning:
            assert abs(original["opacity"] - 0.73) < 0.005
            assert f"Photoshop {label} color" in layers
        phase = "Return" if returning else "First"
        pc.run("layer.setProps", layer=original["id"], name=f"PhotoCraft {phase} {label}", opacity=0.61)
        pc.run("layer.new.layer", name=f"PhotoCraft {phase} {label} color")
        pc.run("edit.fill", contents="color", color=last_color if returning else first_color)
        pc.request("app.save", path=source)
        pc.run("file.close", save="discard")
    verify_paths({name: layer.get("smartSource") for name, layer in dual.inspect(pc).items()})
    pc.request("app.save", path=f"{folder}/{output}", pcraftFullComposite=True)
    check_bundle(f"{folder}/{output}")


def return_from_photoshop(pc):
    check_bundle(f"{PROJECT}/ps-edited.pcraft")
    project = dual.DOCUMENTS / PROJECT
    moved = dual.DOCUMENTS / MOVED
    (moved / "assets").mkdir(parents=True, exist_ok=True)
    shutil.copyfile(project / "ps-edited.pcraft", moved / "ps-edited.pcraft")
    for _, path, _, _ in ASSETS:
        shutil.copyfile(project / path, moved / path)
    edit_in_photocraft(pc, "pc-return.pcraft", returning=True)
    (project / "phase.txt").write_text("verify\n")


def verify():
    for name in (f"{PROJECT}/ps-edited.pcraft", f"{MOVED}/pc-return.pcraft", f"{MOVED}/ps-final.pcraft"):
        check_bundle(name)
    project = dual.DOCUMENTS / PROJECT
    report = project / "photoshop-status.txt"
    assert report.stat().st_mtime_ns >= (project / "phase.txt").stat().st_mtime_ns
    status = report.read_text(encoding="utf-8-sig")
    assert status.startswith("PASS VERIFY "), status
    print(status.strip())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=("origin", "edit", "return", "verify"))
    phase = parser.parse_args().phase
    if phase == "verify":
        verify()
    else:
        with dual.PhotoCraft() as app:
            if phase == "origin":
                create_assets(app)
            elif phase == "edit":
                edit_in_photocraft(app, "pc-edited.pcraft", returning=False)
                (dual.DOCUMENTS / PROJECT / "phase.txt").write_text("edit\n")
            else:
                return_from_photoshop(app)
