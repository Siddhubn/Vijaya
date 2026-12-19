#!/usr/bin/env python3
"""Collect dependency licenses for the target platform from locked build inputs."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess

root = Path(__file__).resolve().parents[1]
p = argparse.ArgumentParser()
p.add_argument("--target", required=True)
p.add_argument("--output", required=True, type=Path)
args = p.parse_args()
args.output.mkdir(parents=True, exist_ok=False)
entries = {}
for manifest in ["Cargo.toml", "apps/desktop/src-tauri/Cargo.toml"]:
    raw = subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked",
                                   "--filter-platform", args.target, "--manifest-path", manifest], cwd=root)
    for package in json.loads(raw)["packages"]:
        if package["source"]:
            entries[package["id"]] = package

def collect(directory, destination, explicit=None):
    files = set()
    if explicit:
        files.add(Path(explicit))
    for pattern in ["LICENSE*", "LICENCE*", "COPYING*", "NOTICE*", "license*", "notice*"]:
        files.update(directory.glob(pattern))
    destination.mkdir(parents=True, exist_ok=True)
    for file in sorted(files):
        if file.is_file() and file.stat().st_size < 2 * 1024 * 1024:
            shutil.copy2(file, destination / file.name)

index = []
for package in sorted(entries.values(), key=lambda x: (x["name"], x["version"])):
    name = package["name"] + "-" + package["version"]
    directory = Path(package["manifest_path"]).parent
    collect(directory, args.output / "rust" / name,
            directory / package["license_file"] if package.get("license_file") else None)
    index.append({"name": name, "license": package.get("license"), "repository": package.get("repository")})

for directory in (root / "apps/desktop/node_modules").glob("*"):
    candidates = list(directory.iterdir()) if directory.name.startswith("@") and directory.is_dir() else [directory]
    for package_dir in candidates:
        meta = package_dir / "package.json"
        if not meta.is_file():
            continue
        info = json.loads(meta.read_text(encoding="utf-8"))
        name = info["name"].replace("/", "__") + "-" + info["version"]
        collect(package_dir, args.output / "npm" / name)
        index.append({"name": name, "license": info.get("license"), "repository": info.get("repository")})
(args.output / "index.json").write_text(json.dumps(index, indent=2) + "\n", encoding="utf-8")
