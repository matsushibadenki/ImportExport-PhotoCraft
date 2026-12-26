"""Drive the official PhotoCraft desktop app in a dedicated test workspace."""
import argparse
import json
import os
import shutil
import socket
import subprocess
import tempfile
from pathlib import Path
from urllib.parse import quote
from zipfile import ZipFile

WORKSPACE = Path(__file__).resolve().parents[1] / "target" / "dual-app"
DOCUMENTS = WORKSPACE / "documents"


class PhotoCraft:
    def __enter__(self):
        port = int(os.environ.get("PHOTOCRAFT_TEST_PORT", "46263"))
        token_file = Path(os.environ.get("PHOTOCRAFT_TEST_TOKEN_FILE", WORKSPACE / "config/control.token"))
        self.sock = socket.create_connection(("127.0.0.1", port), timeout=60)
        self.io = self.sock.makefile("rwb")
        try:
            self.request("auth", token=token_file.read_text().strip())
        except BaseException:
            self.__exit__()
            raise
        return self

    def __exit__(self, *args):
        self.io.close()
        self.sock.close()

    def request(self, method, **params):
        request = {"id": 1, "method": method, "params": params}
        self.io.write((json.dumps(request) + "\n").encode())
        self.io.flush()
        response = json.loads(self.io.readline())
        if not response.get("ok"):
            raise RuntimeError(f"{method}: {response.get('error')}")
        return response.get("result")

    def run(self, command, **params):
        return self.request("engine.execute", command=command, params=params)


def layers_in(layers):
    for layer in layers:
        yield layer
        yield from layers_in(layer.get("children", layer.get("content", {}).get("children", [])))


def inspect(pc):
    return {layer["name"]: layer for layer in layers_in(pc.run("document.inspect")["layers"])}


def linked_asset():
    choice = DOCUMENTS / "asset.txt"
    return "external.psb" if choice.exists() and choice.read_text().strip() == "external.psb" else "external.psd"


def originate(pc):
    root = WORKSPACE.parents[1]
    fixtures = root / "target" / "host-fixtures"
    shutil.copyfile(fixtures / "editable.pcraft", DOCUMENTS / "seed.pcraft")
    with tempfile.TemporaryDirectory(prefix="ImportExport-PhotoCraft-") as scratch:
        request = "\n".join(["open", quote(str(fixtures / "asset.pcraft")), quote(scratch)])
        subprocess.run([root / "target/release/importexport-photocraft-engine"],
                       input=request, text=True, check=True)
        shutil.copyfile(Path(scratch) / "transfer.psd", DOCUMENTS / "external.psd")
    pc.request("app.open", path="seed.pcraft")
    layers = inspect(pc)
    pc.run("type.edit", layer=layers["Type"]["id"], text="PhotoCraft: café 日本語")
    pc.run("type.edit", layer=layers["Type"]["id"], runs=[{"start": 0, "end": 10, "size": 19, "tracking": 27}])
    pc.run("layer.setAdjustment", layer=layers["Contrast"]["id"], brightness=27, contrast=41, legacy=False)
    vector = layers["Vector"]["id"]
    pc.run("layer.layerStyle.dropShadow", layer=vector, distance=9, size=7, opacity=63,
           useGlobalLight=False, angle=124, color="#214866")
    pc.run("layer.layerStyle.colorOverlay", layer=vector, color="#cd2076", opacity=46, enabled=False)
    pc.run("layer.layerStyle.dropShadow", layer=vector, distance=3, size=11, opacity=34,
           useGlobalLight=False, angle=88, color="#13729e", add=True)
    pc.run("layer.select", layer=layers["Type"]["id"])
    pixel = pc.run("layer.new.layer", name="Smart seed")["layer"]
    pc.run("select.rect", x=183, y=72, width=31, height=36)
    pc.run("edit.fill", contents="color", color="#e08a39")
    pc.run("select.deselect")
    smart = pc.run("layer.smartObjects.convertToSmartObject", layer=pixel)["layer"]
    pc.run("layer.setProps", layer=smart, name="Smart")
    pc.run("filter.blur.gaussianBlur", radius=2.75)
    pc.run("layer.smartObjects.editContents", layer=smart)
    child = pc.run("document.inspect")["activeLayer"]
    pc.run("layer.setProps", layer=child, name="PhotoCraft child")
    pc.run("layer.smartObjects.saveContents")
    pc.run("file.close", save="discard")
    pc.request("app.save", path="pc-origin.pcraft", pcraftFullComposite=True)
    pc.request("ui.screenshot", path="pc-origin.png")
    (DOCUMENTS / "phase.txt").write_text("edit\n")


def edit_return(pc, input_path):
    pc.request("app.open", path=input_path)
    layers = inspect(pc)
    assert layers["Type"]["text"]["text"] == "Photoshop: café 日本語"
    assert layers["Contrast"]["adjustment"]["params"]["brightness"] == 38
    assert layers["External asset"]["smartSource"]["path"] == str(DOCUMENTS / linked_asset())
    pc.run("type.edit", layer=layers["Type"]["id"], text="PhotoCraft return: café")
    pc.run("layer.setAdjustment", layer=layers["Contrast"]["id"], brightness=45, contrast=58)
    pc.run("layer.layerStyle.dropShadow", layer=layers["Vector"]["id"], distance=21, size=12,
           opacity=51, useGlobalLight=False, angle=124, color="#214866")
    smart = layers["Smart"]["id"]
    pc.run("layer.smartFilter.setParams", layer=smart, index=1, params={"radius": 5.5})
    pc.run("layer.smartObjects.editContents", layer=smart)
    nested = pc.run("document.inspect")
    child = nested["layers"][0]
    assert child["name"] == "Photoshop child"
    assert abs(child["opacity"] - 0.81) < 0.005
    pc.run("layer.setProps", layer=nested["activeLayer"], name="PhotoCraft return child", opacity=0.67)
    pc.run("layer.smartObjects.saveContents")
    pc.run("file.close", save="discard")
    pc.request("app.save", path="pc-return.pcraft", pcraftFullComposite=True)
    pc.request("ui.screenshot", path="pc-return.png")
    (DOCUMENTS / "phase.txt").write_text("verify\n")


def prepare_linked_edit(pc, input_path):
    pc.request("app.open", path=input_path)
    layers = inspect(pc)
    assert layers["External asset"]["smartSource"] == {"kind": "linked", "path": str(DOCUMENTS / linked_asset())}
    pc.run("layer.select", layer=layers["External asset"]["id"])


def edit_linked_source(pc):
    active = pc.run("document.inspect")
    assert any(layer["name"] == "Original pixels" for layer in active["layers"]), "Open the original linked document before editing"
    pc.run("layer.setProps", layer=active["activeLayer"], name="PhotoCraft linked child", opacity=0.62)
    pc.run("layer.new.layer", name="PhotoCraft cyan marker")
    pc.run("edit.fill", contents="color", color="#17cbf2")


def save_linked_parent(pc):
    layers = inspect(pc)
    asset = linked_asset()
    assert layers["External asset"]["smartSource"] == {"kind": "linked", "path": str(DOCUMENTS / asset)}
    # Capture the parent with its prior layer rendering to test Photoshop's refresh on import.
    pc.request("app.save", path="linked-return.pcraft", pcraftFullComposite=True)
    pc.request("app.open", path=asset)
    disk = inspect(pc)
    assert "PhotoCraft cyan marker" in disk
    assert abs(disk["PhotoCraft linked child"]["opacity"] - 0.62) < 0.005
    pc.run("file.close", save="discard")
    (DOCUMENTS / "phase.txt").write_text("link-verify\n")


def verify_link():
    for name in ("linked-return.pcraft", "linked-final.pcraft"):
        with ZipFile(DOCUMENTS / name) as archive:
            manifest = json.loads(archive.read("manifest.json"))
        external = next(layer for layer in layers_in(manifest["document"]["layers"]) if layer["name"] == "External asset")
        assert external["content"]["source"] == {"kind": "linked", "path": str(DOCUMENTS / linked_asset())}
    report = DOCUMENTS / "photoshop-status.txt"
    assert report.stat().st_mtime_ns >= (DOCUMENTS / "phase.txt").stat().st_mtime_ns, "Run the current Photoshop test"
    status = report.read_text(encoding="utf-8-sig")
    assert status.startswith("PASS LINK "), status
    print(status.strip())


def verify():
    def load(filename):
        with ZipFile(DOCUMENTS / filename) as archive:
            manifest = json.loads(archive.read("manifest.json"))
        return {layer["name"]: layer for layer in layers_in(manifest["document"]["layers"])}

    origin = load("pc-origin.pcraft")
    imported = load("ps-imported.pcraft")
    assert origin["Type"]["content"]["text"] == imported["Type"]["content"]["text"]
    def runs(layers):
        return [(run["len"], run["style"]["size_pt"], run["style"]["tracking"])
                for run in layers["Type"]["content"]["runs"]]
    assert runs(origin) == runs(imported)
    assert imported["Contrast"]["content"]["adjustment"] == origin["Contrast"]["content"]["adjustment"]

    final = load("ps-final.pcraft")
    returned = load("pc-return.pcraft")
    assert final["Type"]["content"]["text"] == returned["Type"]["content"]["text"]
    assert runs(final) == runs(returned)
    assert final["Contrast"]["content"]["adjustment"]["BrightnessContrast"] == {
        "brightness": 45.0, "contrast": 58.0, "legacy": False,
    }
    assert final["Contrast"]["clipped"]

    for layers, expected in [(imported, [9, 3]), (final, [21, 3])]:
        effects = layers["Vector"]["effects"]["items"]
        assert [entry["DropShadow"]["distance"] for entry in effects if "DropShadow" in entry] == expected
        assert [entry["ColorOverlay"]["common"]["enabled"] for entry in effects if "ColorOverlay" in entry] == [False]

    filters = final["Smart"]["content"]["smart_filters"]
    assert [effect["params"]["radius"] for effect in filters] == [2.75, 5.5]
    assert final["External asset"]["content"]["source"] == {
        "kind": "linked", "path": str(DOCUMENTS / linked_asset()),
    }
    assert (DOCUMENTS / "photoshop-status.txt").read_text(encoding="utf-8-sig").startswith("PASS RETURN ")
    print("Both-app round trip passed: type runs, clipped adjustment, paired shadows, disabled overlay, embedded edits, smart filters and external link.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("phase", choices=("origin", "return", "verify", "link-prepare", "link-edit", "link-return", "link-verify"))
    parser.add_argument("--input", default="ps-edited.pcraft")
    args = parser.parse_args()
    if args.phase == "verify":
        verify()
    elif args.phase == "link-verify":
        verify_link()
    else:
        with PhotoCraft() as app:
            if args.phase == "origin":
                originate(app)
            elif args.phase == "return":
                edit_return(app, args.input)
            elif args.phase == "link-prepare":
                prepare_linked_edit(app, args.input)
            elif args.phase == "link-edit":
                edit_linked_source(app)
            elif args.phase == "link-return":
                save_linked_parent(app)
