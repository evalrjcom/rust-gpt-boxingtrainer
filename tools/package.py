"""Package a native Corner Coach release and the dependency notices."""

import argparse
import hashlib
import json
import shutil
import struct
import subprocess
import tarfile
import tempfile
import tomllib
import zipfile
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


def collect_notices(stage):
    notices = stage / "Third-party notices"
    notices.mkdir()
    output = subprocess.check_output(["cargo", "metadata", "--locked", "--format-version", "1"],
                                     cwd=ROOT, text=True)
    for package in json.loads(output)["packages"]:
        manifest = Path(package["manifest_path"])
        if manifest.parent == ROOT:
            continue
        files = sorted(manifest.parent.glob("LICENSE*"))
        files.extend(manifest.parent.glob("COPYING*"))
        if package["name"] == "fltk-sys":
            files.extend(manifest.parent / path for path in
                         ("cfltk/LICENSE", "cfltk/fltk/COPYING", "cfltk/fltk/png/LICENSE"))
        for source in files:
            if source.is_file():
                relative = str(source.relative_to(manifest.parent)).replace("\\", "/")
                name = relative.replace("/", "-")
                shutil.copyfile(source, notices / f"{package['name']}-{package['version']}-{name}")

    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    licenses = sysroot / "share" / "doc" / "rust" / "licenses"
    if licenses.is_dir():
        shutil.copytree(licenses, notices / "Rust runtime")


def check_binary(platform, binary):
    """Reject a mislabeled release before touching its output files."""
    with binary.open("rb") as executable:
        header = executable.read(64)
        if platform == "linux" and len(header) == 64:
            file_type, machine = struct.unpack_from("<HH", header, 16)
            if header[:6] == b"\x7fELF\x02\x01" and machine == 0x3E and file_type in (2, 3):
                return
        if platform == "windows" and len(header) == 64 and header[:2] == b"MZ":
            offset = struct.unpack_from("<I", header, 60)[0]
            executable.seek(offset)
            pe = executable.read(94)
            if len(pe) == 94 and pe[:4] == b"PE\0\0":
                machine = struct.unpack_from("<H", pe, 4)[0]
                optional_size, magic = struct.unpack_from("<H2xH", pe, 20)
                subsystem = struct.unpack_from("<H", pe, 92)[0]
                if machine == 0x8664 and optional_size >= 70 and magic == 0x20B and subsystem == 2:
                    return
    raise ValueError(f"{binary} is not a supported {platform} x86-64 desktop executable")


def package(platform, binary, output):
    check_binary(platform, binary)
    executable = "boxingtrainer.exe" if platform == "windows" else "boxingtrainer"
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    extension = ".zip" if platform == "windows" else ".tar.gz"
    output.mkdir(parents=True, exist_ok=True)
    archive = output / f"corner-coach-{version}-{platform}-x86_64{extension}"

    # Write and verify the complete package before replacing existing release files.
    # Stage on the destination filesystem so each replacement is atomic.
    with tempfile.TemporaryDirectory(dir=output) as directory:
        work = Path(directory)
        stage = work / "contents"
        stage.mkdir()
        pending_archive = work / archive.name
        pending_checksum = work / f"{archive.name}.sha256"
        target = stage / executable
        shutil.copyfile(binary, target)
        shutil.copyfile(ROOT / "README.md", stage / "README.md")
        collect_notices(stage)

        command = f"Open {executable}." if platform == "windows" else f"Run ./{executable}."
        dependencies = "" if platform == "windows" else (
            "\nThe Linux CI build uses Ubuntu 24.04. It needs an X11-compatible desktop and the "
            "X11, Cairo and Pango runtime libraries.\n")
        (stage / "Start here.txt").write_text(
            f"Corner Coach {version}\n\nExtract this archive. {command}\n"
            f"{dependencies}\nSee README.md for controls, drills and replay.\n",
            encoding="utf-8")
        files = sorted(path for path in stage.rglob("*") if path.is_file())
        if platform == "windows":
            with zipfile.ZipFile(pending_archive, "w", zipfile.ZIP_DEFLATED) as bundle:
                for path in files:
                    bundle.write(path, path.relative_to(stage))
            with zipfile.ZipFile(pending_archive) as bundle:
                if bundle.testzip() is not None:
                    raise RuntimeError(f"Corrupt ZIP archive {archive}")
        else:
            def set_linux_permissions(member):
                # Windows hosts cannot set Unix execute bits on the staging file.
                member.mode = 0o755 if member.name == executable else 0o644
                return member

            with tarfile.open(pending_archive, "w:gz") as bundle:
                for path in files:
                    bundle.add(path, arcname=path.relative_to(stage), filter=set_linux_permissions)
            with tarfile.open(pending_archive) as bundle:
                if bundle.getmember(executable).mode & 0o111 == 0:
                    raise RuntimeError("The packaged executable lost its execute bit.")

        with pending_archive.open("rb") as bundle:
            checksum = hashlib.file_digest(bundle, "sha256").hexdigest()
        pending_checksum.write_text(
            f"{checksum}  {archive.name}\n", encoding="ascii", newline="\n")
        pending_archive.replace(archive)
        pending_checksum.replace(archive.with_suffix(archive.suffix + ".sha256"))

    return archive


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--platform", choices=("linux", "windows"), required=True)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--output", type=Path, default=ROOT / "dist")
    arguments = parser.parse_args()
    executable = "boxingtrainer.exe" if arguments.platform == "windows" else "boxingtrainer"
    binary = arguments.binary or ROOT / "target" / "release" / executable
    try:
        print(package(arguments.platform, binary, arguments.output))
    except (OSError, ValueError) as error:
        parser.exit(1, f"Packaging failed: {error}\n")


if __name__ == "__main__":
    main()
