#!/usr/bin/env python3
"""Stage a portable Vijaya release from built binaries and a verified llama.cpp archive."""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import tarfile
import tempfile
import tomllib
import urllib.request
import zipfile

ROOT = Path(__file__).resolve().parents[1]
CATALOG = json.loads((ROOT / "catalog/llama-runtime.json").read_text(encoding="utf-8"))


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def safe_name(name):
    p = PurePosixPath(name.replace("\\", "/"))
    if p.is_absolute() or ".." in p.parts or any(":" in part for part in p.parts):
        raise ValueError(f"Unsafe archive member: {name}")
    return p.name


def unpack_runtime(archive, dest, windows):
    """Copy only the server and its libraries. Resolve archive links without creating symlinks."""
    dest.mkdir(parents=True, exist_ok=True)
    server = "llama-server.exe" if windows else "llama-server"

    def wanted(name):
        return name == server or name.lower().endswith(".dll") or ".so" in name

    if zipfile.is_zipfile(archive):
        with zipfile.ZipFile(archive) as z:
            for member in z.infolist():
                name = safe_name(member.filename)
                if member.is_dir() or not wanted(name):
                    continue
                if member.file_size > 2 * 1024**3:
                    raise ValueError("Runtime member too large")
                with z.open(member) as src, (dest / name).open("wb") as out:
                    shutil.copyfileobj(src, out)
    else:
        with tarfile.open(archive, "r:*") as tar:
            members = {m.name: m for m in tar.getmembers()}
            for member in members.values():
                name = safe_name(member.name)
                if not wanted(name) or member.isdir():
                    continue
                target = member
                seen = set()
                while target.issym() or target.islnk():
                    if target.name in seen:
                        raise ValueError("Cyclic archive link")
                    seen.add(target.name)
                    link = (PurePosixPath(target.name).parent / target.linkname
                            if target.issym() else PurePosixPath(target.linkname))
                    key = os.path.normpath(str(link)).replace("\\", "/")
                    if key not in members:
                        raise ValueError(f"Missing link target {key}")
                    target = members[key]
                if not target.isfile() or target.size > 2 * 1024**3:
                    raise ValueError("Invalid runtime member")
                with tar.extractfile(target) as src, (dest / name).open("wb") as out:
                    shutil.copyfileobj(src, out)
    if not (dest / server).is_file():
        raise ValueError("llama-server missing from archive")
    if not windows:
        (dest / server).chmod(0o755)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--platform", required=True, choices=CATALOG["bundles"])
    parser.add_argument("--binaries", type=Path, required=True, help="Cargo release output directory")
    parser.add_argument("--output", type=Path, required=True, help="New portable directory")
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--runtime-archive", type=Path)
    source.add_argument("--fetch-runtime", action="store_true")
    parser.add_argument("--notices", type=Path, help="Collected dependency license notices")
    args = parser.parse_args()
    bundle = CATALOG["bundles"][args.platform]
    windows = args.platform.startswith("windows")
    suffix = ".exe" if windows else ""
    if args.output.exists():
        parser.error("Output directory already exists")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=args.output.parent) as tmp:
        tmp = Path(tmp)
        archive = args.runtime_archive
        if args.fetch_runtime:
            archive = tmp / bundle["filename"]
            with urllib.request.urlopen(bundle["url"], timeout=120) as src, archive.open("wb") as out:
                shutil.copyfileobj(src, out)
        if digest(archive) != bundle["sha256"]:
            raise ValueError("Runtime archive checksum mismatch")
        stage = tmp / "Vijaya"
        (stage / "app").mkdir(parents=True)
        for binary in ("vijaya", "vijaya-desktop"):
            shutil.copy2(args.binaries / (binary + suffix), stage / "app" / (binary + suffix))
        shutil.copy2(args.binaries / ("vijaya-launcher" + suffix), stage / ("Vijaya" + suffix))
        platform = "windows-x64" if windows else "linux-x64"
        unpack_runtime(archive, stage / "runtime" / platform, windows)
        shutil.copy2(ROOT / "LICENSE", stage / "LICENSE")
        shutil.copytree(ROOT / "third_party", stage / "third_party")
        if args.notices:
            shutil.copytree(args.notices, stage / "third_party" / "dependencies")
        shutil.copy2(ROOT / "README.md", stage / "README.md")
        files = {p.relative_to(stage).as_posix(): digest(p) for p in sorted(stage.rglob("*")) if p.is_file()}
        version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
        manifest = {"product": "Vijaya", "version": version, "platform": args.platform,
                    "runtime_version": CATALOG["version"], "files": files}
        (stage / "release-manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        shutil.move(str(stage), args.output)
    print(args.output.resolve())


if __name__ == "__main__":
    main()
