"""Pin both upstream workspaces locally, without cloning their history."""
from pathlib import Path
import hashlib
import re
import subprocess

vendor = Path(__file__).resolve().parents[1] / ".vendor"
vendor.mkdir(exist_ok=True)

def fetch(name, dest, rev, checksum):
    root = vendor / dest
    if (root / "Cargo.toml").exists():
        return root
    archive = vendor / (name + ".tar.gz")
    if not archive.exists():
        subprocess.run(["curl", "-fL", "--retry", "3",
                        f"https://codeload.github.com/storytold/{name}/tar.gz/{rev}",
                        "-o", str(archive)], check=True)
    if hashlib.sha256(archive.read_bytes()).hexdigest() != checksum:
        raise ValueError(f"Please verify the source archive {archive}")
    root.mkdir(exist_ok=True)
    subprocess.run(["tar", "-xzf", str(archive), "-C", str(root), "--strip-components", "1"], check=True)
    return root

libs = fetch("craft-libs", "libs", "0352075f0a8acbd2e88290c6036838079dc6b6ea",
             "40c0711ade228a7b53da89d3d62051d94688bb9439c01aa9c2248748f8a7df74")
photo = fetch("photocraft", "photocraft", "f1707fe6d3c058b392aa10fcef045ddaaa404780",
              "2c9e756deb829b9fe275a7299a209e106cc43480b77e530fe6a439807545bc85")
paths = {}
for manifest in (libs / "crates").glob("*/Cargo.toml"):
    match = re.search(r'^name\s*=\s*"([^"]+)"', manifest.read_text(encoding="utf-8"), re.M)
    if match:
        paths[match[1]] = manifest.parent.name

def local_dep(match):
    prefix = match[1]
    alias = re.search(r'package = "([^"]+)"', prefix)
    name = alias[1] if alias else prefix.split()[0]
    if name not in paths: return match[0]
    return prefix + 'path = "../libs/crates/' + paths[name] + '"'

manifest = photo / "Cargo.toml"
source = re.sub(r'^(.*?\{ .*?)git = "https://github.com/storytold/craft-libs", rev = "[0-9a-f]+"',
                local_dep, manifest.read_text(encoding="utf-8"), flags=re.M)
if source != manifest.read_text(encoding="utf-8"):
    manifest.write_text(source, encoding="utf-8")
