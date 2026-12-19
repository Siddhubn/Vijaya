#!/usr/bin/env python3
"""Check all application versions and optionally the release tag."""
import argparse
import json
from pathlib import Path
import tomllib

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("--tag")
args = parser.parse_args()
def toml(path):
    return tomllib.loads((root / path).read_text(encoding="utf-8"))
def obj(path):
    return json.loads((root / path).read_text(encoding="utf-8"))
version = toml("Cargo.toml")["workspace"]["package"]["version"]
versions = {
    "desktop Cargo": toml("apps/desktop/src-tauri/Cargo.toml")["package"]["version"],
    "Tauri": obj("apps/desktop/src-tauri/tauri.conf.json")["version"],
    "npm": obj("apps/desktop/package.json")["version"],
    "npm lock": obj("apps/desktop/package-lock.json")["packages"][""]["version"],
}
if args.tag and args.tag != "v" + version:
    raise SystemExit(f"Tag {args.tag} does not match v{version}")
for name, actual in versions.items():
    if actual != version:
        raise SystemExit(f"{name} version {actual} does not match {version}")
print(f"Version {version} is consistent")
