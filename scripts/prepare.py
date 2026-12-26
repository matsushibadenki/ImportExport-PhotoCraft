"""Pin both upstream workspaces locally, without cloning their history."""
from pathlib import Path
import hashlib
import re
import subprocess

vendor = Path(__file__).resolve().parents[1] / ".vendor"
vendor.mkdir(exist_ok=True)
PHOTOCRAFT_REV = "f1707fe6d3c058b392aa10fcef045ddaaa404780"
PHOTOCRAFT_SHA256 = "2c9e756deb829b9fe275a7299a209e106cc43480b77e530fe6a439807545bc85"


def source_archive(name, rev, checksum, directory=vendor):
    archive = directory / (name + ".tar.gz")
    if not archive.exists():
        temporary = archive.with_suffix(".download")
        try:
            subprocess.run(["curl", "-fL", "--retry", "3",
                            f"https://codeload.github.com/storytold/{name}/tar.gz/{rev}",
                            "-o", str(temporary)], check=True)
            if hashlib.sha256(temporary.read_bytes()).hexdigest() != checksum:
                raise ValueError(f"Unexpected checksum for {name} at {rev}")
            temporary.rename(archive)
        finally:
            temporary.unlink(missing_ok=True)
    if hashlib.sha256(archive.read_bytes()).hexdigest() != checksum:
        raise ValueError(f"Please verify the source archive {archive}")
    return archive


def unpack(archive, root):
    root.mkdir(exist_ok=True)
    subprocess.run(["tar", "-xzf", str(archive), "-C", str(root), "--strip-components", "1"], check=True)


def fetch(name, dest, rev, checksum):
    root = vendor / dest
    if not (root / "Cargo.toml").exists():
        unpack(source_archive(name, rev, checksum), root)
    return root


def prepare_converter():
    libs = fetch("craft-libs", "libs", "0352075f0a8acbd2e88290c6036838079dc6b6ea",
                 "40c0711ade228a7b53da89d3d62051d94688bb9439c01aa9c2248748f8a7df74")
    photo = fetch("photocraft", "photocraft", PHOTOCRAFT_REV, PHOTOCRAFT_SHA256)
    paths = {}
    for manifest in (libs / "crates").glob("*/Cargo.toml"):
        match = re.search(r'^name\s*=\s*"([^"]+)"', manifest.read_text(encoding="utf-8"), re.M)
        if match:
            paths[match[1]] = manifest.parent.name

    def local_dep(match):
        prefix = match[1]
        alias = re.search(r'package = "([^"]+)"', prefix)
        name = alias[1] if alias else prefix.split()[0]
        if name not in paths:
            return match[0]
        return prefix + 'path = "../libs/crates/' + paths[name] + '"'

    manifest = photo / "Cargo.toml"
    original = manifest.read_text(encoding="utf-8")
    source = re.sub(r'^(.*?\{ .*?)git = "https://github.com/storytold/craft-libs", rev = "[0-9a-f]+"', local_dep, original, flags=re.M)
    if source != original:
        manifest.write_text(source, encoding="utf-8")


def prepare_desktop():
    repository = vendor.parent
    workspace = repository / "target" / "photocraft-desktop"
    workspace.mkdir(parents=True, exist_ok=True)
    source = workspace / "source"
    if not (source / "apps" / "photocraft" / "Cargo.toml").exists():
        unpack(source_archive("photocraft", PHOTOCRAFT_REV, PHOTOCRAFT_SHA256), source)
    translations = workspace / "craft-i18n"
    if not (translations / "locales" / "ja" / "photocraft.tsv").exists():
        archive = source_archive("craft-i18n", (source / "craft-i18n.rev").read_text().strip(),
                                 "5f02e8f1380ab5a6ced4b61c04509d9cccfcdfe5805edcb16b23992d90769814", workspace)
        unpack(archive, translations)
    patch = repository / "photocraft" / "linked-contents.patch"
    command = ["patch", "-p1", "-f", "-i", str(patch)]
    if subprocess.run([*command, "-R", "--dry-run"], cwd=source, capture_output=True).returncode != 0:
        subprocess.run([*command, "--dry-run"], cwd=source, check=True)
        subprocess.run(command, cwd=source, check=True)


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--desktop", action="store_true")
    if parser.parse_args().desktop:
        prepare_desktop()
    else:
        prepare_converter()
