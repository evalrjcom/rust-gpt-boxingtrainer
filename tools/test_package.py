import hashlib
import struct
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

from package import check_binary, package


def linux_header():
    header = bytearray(64)
    header[:6] = b"\x7fELF\x02\x01"
    struct.pack_into("<HH", header, 16, 3, 0x3E)
    return header


def windows_header(machine=0x8664, subsystem=2):
    header = bytearray(64 + 94)
    header[:2] = b"MZ"
    struct.pack_into("<I", header, 60, 64)
    header[64:68] = b"PE\0\0"
    struct.pack_into("<H", header, 68, machine)
    struct.pack_into("<H2xH", header, 64 + 20, 240, 0x20B)
    struct.pack_into("<H", header, 64 + 92, subsystem)
    return header


class PackageTests(unittest.TestCase):
    def test_wrong_platform_or_architecture_fails_before_replacing_archive(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / "boxingtrainer.exe"
            binary.write_bytes(linux_header())
            version = version_in_manifest()
            old_archive = root / f"corner-coach-{version}-windows-x86_64.zip"
            old_archive.write_bytes(b"previous release")
            with self.assertRaisesRegex(ValueError, "windows x86-64"):
                package("windows", binary, root)
            self.assertEqual(old_archive.read_bytes(), b"previous release")

            for data in (windows_header(machine=0xAA64), windows_header(subsystem=3), b"MZ"):
                binary.write_bytes(data)
                with self.assertRaises(ValueError):
                    check_binary("windows", binary)

    def test_packages_valid_formats_and_writes_lf_checksums(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / "binary"
            with patch("package.collect_notices"):
                for platform, header in (("linux", linux_header()), ("windows", windows_header())):
                    binary.write_bytes(header)
                    archive = package(platform, binary, root)
                    data = archive.read_bytes()
                    expected = hashlib.sha256(data).hexdigest()
                    self.assertEqual(
                        archive.with_suffix(archive.suffix + ".sha256").read_bytes(),
                        f"{expected}  {archive.name}\n".encode("ascii"),
                    )
                    if platform == "windows":
                        with zipfile.ZipFile(archive) as bundle:
                            self.assertEqual(bundle.read("boxingtrainer.exe"), header)
                    else:
                        with tarfile.open(archive) as bundle:
                            self.assertEqual(bundle.getmember("boxingtrainer").mode, 0o755)
                            self.assertEqual(bundle.getmember("README.md").mode, 0o644)


def version_in_manifest():
    import tomllib

    root = Path(__file__).resolve().parents[1]
    return tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]


if __name__ == "__main__":
    unittest.main()
