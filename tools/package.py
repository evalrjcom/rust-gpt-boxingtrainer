"""Package a native Corner Coach release and the dependency notices."""

import argparse
import hashlib
import json
import shutil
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


def package(platform, binary, output):
    executable = "boxingtrainer.exe" if platform == "windows" else "boxingtrainer"
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    extension = ".zip" if platform == "windows" else ".tar.gz"
    output.mkdir(parents=True, exist_ok=True)
    archive = output / f"corner-coach-{version}-{platform}-x86_64{extension}"

    with tempfile.TemporaryDirectory() as directory:
        stage = Path(directory)
        target = stage / executable
        shutil.copyfile(binary, target)
        target.chmod(0o755)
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
            with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as bundle:
                for path in files:
                    bundle.write(path, path.relative_to(stage))
            with zipfile.ZipFile(archive) as bundle:
                if bundle.testzip() is not None:
                    raise RuntimeError(f"Corrupt ZIP archive {archive}")
        else:
            with tarfile.open(archive, "w:gz") as bundle:
                for path in files:
                    bundle.add(path, arcname=path.relative_to(stage))
            with tarfile.open(archive) as bundle:
                if bundle.getmember(executable).mode & 0o111 == 0:
                    raise RuntimeError("The packaged executable lost its execute bit.")

    checksum = hashlib.sha256(archive.read_bytes()).hexdigest()
    archive.with_suffix(archive.suffix + ".sha256").write_text(
        f"{checksum}  {archive.name}\n", encoding="ascii", newline="\n")
    print(archive)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--platform", choices=("linux", "windows"), required=True)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--output", type=Path, default=ROOT / "dist")
    arguments = parser.parse_args()
    executable = "boxingtrainer.exe" if arguments.platform == "windows" else "boxingtrainer"
    binary = arguments.binary or ROOT / "target" / "release" / executable
    package(arguments.platform, binary, arguments.output)


if __name__ == "__main__":
    main()
