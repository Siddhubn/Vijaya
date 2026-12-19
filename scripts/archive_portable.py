#!/usr/bin/env python3
"""Create the release archive with executable permissions preserved."""
import argparse
import hashlib
import json
from pathlib import Path
import zipfile

parser = argparse.ArgumentParser()
parser.add_argument("directory", type=Path)
parser.add_argument("output", type=Path)
args = parser.parse_args()
manifest = json.loads((args.directory / "release-manifest.json").read_text(encoding="utf-8"))
with zipfile.ZipFile(args.output, "x", compression=zipfile.ZIP_DEFLATED, compresslevel=6,
                     strict_timestamps=False) as archive:
    for file in sorted(args.directory.rglob("*")):
        if file.is_symlink():
            raise ValueError(f"Unexpected symlink: {file}")
        if file.is_file():
            archive.write(file, "Vijaya/" + file.relative_to(args.directory).as_posix())
h = hashlib.sha256()
with args.output.open("rb") as f:
    for chunk in iter(lambda: f.read(1024 * 1024), b""):
        h.update(chunk)
print(h.hexdigest(), args.output.name)
