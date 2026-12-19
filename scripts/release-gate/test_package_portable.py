"""Portable packaging checks, independent of a CUDA installation."""
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile

SCRIPT = Path(__file__).with_name("package-portable.py")
spec = importlib.util.spec_from_file_location("package_portable", SCRIPT)
portable = importlib.util.module_from_spec(spec)
spec.loader.exec_module(portable)


class PortableTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        self.stage = root / "desktop"
        self.stage.mkdir()
        self.archive = root / "portable.zip"
        self.kit = root / "kit local"
        (self.kit / "licenses").mkdir(parents=True)
        for name in ("mlx-ollama-desktop.exe", "LICENSE", "mlx_airllm_bridge.py", "uninstall.exe"):
            (self.stage / name).write_bytes(b"desktop")
        for name in portable.ENGINE_BINARIES:
            (self.kit / name).write_bytes(b"MZ" + bytes(58) + b"\x40\0\0\0PE\0\0\x64\x86")
        for name in portable.ENGINE_LICENSES:
            (self.kit / "licenses" / name).write_bytes(b"license")

    def test_without_kit_does_not_bundle_stale_binaries(self):
        (self.stage / "ENGINE-KIT").mkdir()
        (self.stage / "ENGINE-KIT" / "old.dll").write_bytes(b"old")
        portable.package_windows(self.stage, self.archive)
        with ZipFile(self.archive) as archive:
            self.assertCountEqual(archive.namelist(), (
                "mlx-ollama-desktop.exe", "LICENSE", "mlx_airllm_bridge.py",
                "portable.marker", "README.txt",
            ))

    def test_desktop_resources_exclude_legacy_calibrator(self):
        config = SCRIPT.resolve().parents[2] / "apps/desktop-ui/src-tauri/tauri.conf.json"
        resources = json.loads(config.read_text(encoding="utf-8"))["bundle"]["resources"]
        self.assertIn("mlx_airllm_bridge.py", resources.values())
        for path in (*resources.keys(), *resources.values()):
            self.assertFalse(portable.legacy_calibrator(path), path)

    def test_windows_skips_calibrator_left_in_staging(self):
        scripts = self.stage / "Scripts"
        scripts.mkdir()
        for name in ("strata-profile-bench.mjs", "strata-profile-probe.mjs", "strata-hardware-smoke.mjs"):
            (scripts / name).write_bytes(b"legacy")
        (scripts / "notice.txt").write_bytes(b"keep")
        portable.package_windows(self.stage, self.archive, self.kit)
        with ZipFile(self.archive) as archive:
            self.assertEqual([p for p in archive.namelist() if p.startswith("Scripts/")], ["Scripts/notice.txt"])
            self.assertIn("engine-kit/strata.exe", archive.namelist())

    def test_linux_skips_calibrator_from_older_deb(self):
        def extract(command, check):
            self.assertEqual(command[:2], ["dpkg-deb", "-x"])
            root = Path(command[-1])
            for path in ("usr/bin/mlx-ollama-desktop", "usr/lib/pilot/mlx_airllm_bridge.py",
                         "usr/lib/pilot/LICENSE", "usr/lib/pilot/scripts/strata-profile-bench.mjs"):
                dest = root / path
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(b"payload")
        archive = self.stage.parent / "portable.tar.gz"
        with patch.object(portable.subprocess, "run", side_effect=extract):
            portable.package_linux(self.stage.parent / "pilot.deb", archive)
        with tarfile.open(archive) as package:
            self.assertIn("MLX-Pilot/usr/lib/pilot/mlx_airllm_bridge.py", package.getnames())
            self.assertFalse(any(name.endswith(".mjs") for name in package.getnames()))

    def test_windows_cli_bundles_exactly_the_kit_allowlist(self):
        (self.kit / "untrusted.cubin").write_bytes(b"local")
        (self.kit / "licenses" / "extra.txt").write_bytes(b"private")
        subprocess.run([sys.executable, str(SCRIPT), "windows", str(self.stage),
                        str(self.archive), "--engine-kit", str(self.kit)], check=True)
        expected = set(portable.ENGINE_BINARIES)
        expected.update("licenses/" + name for name in portable.ENGINE_LICENSES)
        with ZipFile(self.archive) as archive:
            self.assertCountEqual([p for p in archive.namelist() if p.startswith("engine-kit/")],
                                  ["engine-kit/" + p for p in expected])
            for name in expected:
                self.assertEqual(archive.read("engine-kit/" + name), (self.kit / name).read_bytes())

    def test_local_staging_does_not_duplicate_kit_or_include_archive(self):
        kit = self.kit.rename(self.stage / "candidate")
        (kit / "local.log").write_bytes(b"private")
        output = self.stage / "local.zip"
        portable.package_windows(self.stage, output, kit)
        with ZipFile(output) as archive:
            self.assertIn("engine-kit/strata.exe", archive.namelist())
            self.assertNotIn("local.zip", archive.namelist())
            self.assertFalse(any(p.startswith("candidate/") for p in archive.namelist()))

    def test_missing_or_empty_required_file_prevents_zip_creation(self):
        for name in ("strata.exe", "cudart64_13.dll", "nvrtc-builtins64_130.dll",
                     "licenses/Strata-MIT.txt", "licenses/cuda_nvrtc-LICENSE.txt"):
            with self.subTest(file=name):
                path = self.kit / name
                data = path.read_bytes()
                path.write_bytes(b"")
                with self.assertRaisesRegex(SystemExit, "engine kit file"):
                    portable.package_windows(self.stage, self.archive, self.kit)
                self.assertFalse(self.archive.exists())
                path.write_bytes(data)
        (self.kit / "licenses" / "strata-static-components.txt").unlink()
        with self.assertRaisesRegex(SystemExit, "engine kit file"):
            portable.package_windows(self.stage, self.archive, self.kit)
        self.assertFalse(self.archive.exists())

    def test_rejects_unpinned_libraries_and_wrong_architecture(self):
        foreign = self.kit / "plugin.DLL"
        foreign.write_bytes(b"unexpected")
        with self.assertRaisesRegex(SystemExit, "Unexpected DLL"):
            portable.package_windows(self.stage, self.archive, self.kit)
        foreign.unlink()
        path = self.kit / "strata.exe"
        path.write_bytes(path.read_bytes()[:-2] + b"\x4c\x01")
        with self.assertRaisesRegex(SystemExit, "Windows x64"):
            portable.package_windows(self.stage, self.archive, self.kit)
        self.assertFalse(self.archive.exists())

    def test_rejects_linked_licenses(self):
        path = self.kit / "licenses" / "Strata-MIT.txt"
        path.unlink()
        try:
            path.symlink_to(self.stage / "LICENSE")
        except OSError as exc:
            self.skipTest(f"Symlink creation unavailable: {exc}")
        with self.assertRaisesRegex(SystemExit, "engine kit file"):
            portable.package_windows(self.stage, self.archive, self.kit)
        self.assertFalse(self.archive.exists())

    def test_linux_cli_rejects_engine_kit(self):
        result = subprocess.run([sys.executable, str(SCRIPT), "linux", str(self.stage),
                                 str(self.archive), "--engine-kit", str(self.kit)],
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 2)
        self.assertIn("only supported on Windows", result.stderr)
        self.assertFalse(self.archive.exists())


if __name__ == "__main__":
    unittest.main()
