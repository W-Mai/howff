#!/usr/bin/env python3
"""Build the game overlay frontends from the pinned RetroArch source archive."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile

from build_paths import BUILD_ROOT

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "native/retroarch_overlay"
ASSETS = ROOT / "build/retroarch"
VERSION = "1.22.2"
UPSTREAM = "245ef18c8fa8fbd9fbb5eb25cf43e17c6aace2f95c1ed99873cbd794012bb232"
ARCHITECTURES = {
    "aarch64-linux-gnu": ("retroarch", 2, 183),
    "arm-linux-gnueabihf": ("retroarch32", 1, 40),
}
BUILD_FLAGS = (
    "--enable-opengles",
    "--enable-egl",
    "--enable-kms",
    "--enable-udev",
    "--disable-x11",
    "--disable-wayland",
    "--disable-sdl2",
    "--disable-ffmpeg",
    "--disable-opengl_core",
    "--disable-vulkan",
    "--disable-qt",
    "--disable-caca",
    "--disable-discord",
    "--disable-pulse",
    "--disable-jack",
)
PATCHES = sorted(SOURCE.glob(f"retroarch-{VERSION}-*.patch"))
HEADERS = {
    "gl2_overlay.h": "gfx/drivers/howff_gl2_overlay.h",
    **{path.name: path.name for path in SOURCE.glob("howff_game_*")},
}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def source_sha256():
    data = hashlib.sha256()
    for file in sorted([*PATCHES, *(SOURCE / filename for filename in HEADERS)]):
        data.update(file.name.encode() + b"\0" + file.read_bytes())
    return data.hexdigest()


def validated_frontend(path, target):
    filename, elf_class, machine = ARCHITECTURES[target]
    data = path.read_bytes()
    if (
        len(data) < 64
        or data[:6] != b"\x7fELF" + bytes((elf_class, 1))
        or int.from_bytes(data[18:20], "little") != machine
    ):
        raise ValueError(f"{filename} does not match {target}")
    return data


def artifacts(directory=ASSETS):
    files = {}
    for target, (filename, _, _) in ARCHITECTURES.items():
        data = validated_frontend(directory / filename, target)
        record_name = f"{filename}-build.json"
        record_data = (directory / record_name).read_bytes()
        expected = record(data, target)
        if json.loads(record_data) != expected:
            raise ValueError(f"{filename} differs from its overlay build record")
        files[f"assets/retroarch/{filename}"] = data
        files[f"assets/retroarch/{record_name}"] = record_data
    files["licenses/retroarch-COPYING.txt"] = (directory / "COPYING").read_bytes()
    return files


def record(data, target):
    return {
        "schema": 1,
        "target": target,
        "upstream_version": VERSION,
        "upstream_sha256": UPSTREAM,
        "source_sha256": source_sha256(),
        "bytes": len(data),
        "sha256": sha(data),
    }


def build(archive_path, target, destination, jobs):
    if sha(archive_path.read_bytes()) != UPSTREAM:
        raise ValueError("Unexpected RetroArch source archive")
    root = BUILD_ROOT / "retroarch-overlay"
    root.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=f"{target}-", dir=root) as directory:
        build_source(archive_path, Path(directory), target, destination, jobs)


def build_source(archive_path, stage, target, destination, jobs):
    with tarfile.open(archive_path) as archive:
        archive.extractall(stage, filter="data")
    source = stage / f"RetroArch-{VERSION}"
    for patch in PATCHES:
        subprocess.run(
            ["git", "apply", "--unidiff-zero", str(patch)], cwd=source, check=True
        )
    for name, relative in HEADERS.items():
        shutil.copyfile(SOURCE / name, source / relative)
    subprocess.run(
        ["./configure", f"--host={target}", *BUILD_FLAGS], cwd=source, check=True
    )
    config = (source / "config.h").read_text()
    expected = ("ALSA", "EGL", "GBM", "KMS", "MENU", "OPENGLES", "RPNG", "UDEV")
    if any(f"#define HAVE_{feature} 1" not in config for feature in expected):
        raise ValueError("The sysroot did not supply all required RetroArch drivers")
    subprocess.run(["make", "OS=Linux", f"-j{jobs}"], cwd=source, check=True)
    binary = source / "retroarch"
    subprocess.run([os.environ.get("STRIP", target + "-strip"), binary], check=True)
    data = validated_frontend(binary, target)
    filename = ARCHITECTURES[target][0]
    destination.mkdir(parents=True, exist_ok=True)
    shutil.copy2(binary, destination / filename)
    shutil.copyfile(source / "COPYING", destination / "COPYING")
    (destination / f"{filename}-build.json").write_text(
        json.dumps(record(data, target), indent=2) + "\n"
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("build", "check"))
    parser.add_argument("--archive", type=Path)
    parser.add_argument("--target", choices=ARCHITECTURES)
    parser.add_argument("--assets", type=Path, default=ASSETS)
    parser.add_argument("--jobs", type=int, default=5)
    args = parser.parse_args()
    if args.action == "check":
        print(json.dumps({"files": len(artifacts(args.assets))}))
    else:
        if args.archive is None or args.target is None or args.jobs < 1:
            parser.error(
                "Provide the source archive, target architecture and positive job count"
            )
        build(args.archive, args.target, args.assets, args.jobs)


if __name__ == "__main__":
    main()
