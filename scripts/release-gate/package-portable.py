#!/usr/bin/env python3
"""Package the tested desktop payload for use without an installer."""

import argparse
from pathlib import Path, PurePosixPath
import shutil
import stat
import subprocess
import tarfile
import tempfile
from zipfile import ZIP_DEFLATED, ZipFile


WINDOWS_README = """MLX Pilot portátil — Windows x64

Extraia todo o ZIP para uma pasta gravável e abra mlx-ollama-desktop.exe.
Mantenha portable.marker junto do executável. O app usa MLX-Pilot-Data/
nessa pasta para configurações e dados. O WebView2 Runtime deve estar disponível
no Windows. O primeiro uso pode baixar runtimes e modelos.
"""

ENGINE_BINARIES = (
    "strata.exe", "cublas64_13.dll", "cublasLt64_13.dll", "cudart64_13.dll",
    "nvrtc64_130_0.dll", "nvrtc-builtins64_130.dll",
)
ENGINE_LICENSES = (
    "Strata-MIT.txt", "strata-static-components.txt", "nvidia-cuda-runtime.txt",
    "cuda_cudart-LICENSE.txt", "cuda_nvrtc-LICENSE.txt", "libcublas-LICENSE.txt",
)

LINUX_README = """MLX Pilot portátil — Linux

Extraia o arquivo em uma pasta gravável e abra run-mlx-pilot (ou execute
./run-mlx-pilot). As configurações e os modelos ficam em MLX-Pilot-Data/.
O aplicativo usa as bibliotecas do sistema, incluindo GTK e WebKitGTK 4.1.
Use Debian/Ubuntu compatível com o pacote .deb da mesma arquitetura.
O primeiro uso pode baixar runtimes e modelos.
"""

LINUX_LAUNCHER = """#!/bin/sh
set -eu
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
data="$here/MLX-Pilot-Data"
export APP_SETTINGS_PATH="${APP_SETTINGS_PATH:-$data/settings.json}"
export APP_MODELS_DIR="${APP_MODELS_DIR:-$data/models}"
export APP_REMOTE_DOWNLOADS_DIR="${APP_REMOTE_DOWNLOADS_DIR:-$data/downloads}"
export APP_OLLAMA_RUNTIME_ROOT="${APP_OLLAMA_RUNTIME_ROOT:-$data/ollama}"
export OLLAMA_MODELS="${OLLAMA_MODELS:-$APP_OLLAMA_RUNTIME_ROOT/models}"
export APP_MLX_AIRLLM_RUNNER="${APP_MLX_AIRLLM_RUNNER:-$here/@BRIDGE@}"
mkdir -p "$data"
exec "$here/usr/bin/mlx-ollama-desktop" "$@"
"""


def engine_kit_files(root):
    def redirected(path):
        return path.is_symlink() or (
            getattr(path.lstat(), "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT
        )

    files = []
    for directory, names in ((root, ENGINE_BINARIES), (root / "licenses", ENGINE_LICENSES)):
        if not directory.is_dir() or redirected(directory):
            raise SystemExit(f"Invalid engine kit directory: {directory}")
        for name in names:
            file = directory / name
            if not file.is_file() or redirected(file) or not file.stat().st_size:
                raise SystemExit(f"Missing or invalid engine kit file: {file}")
            if directory == root:
                with file.open("rb") as binary:
                    header = binary.read(64)
                    binary.seek(int.from_bytes(header[60:64], "little"))
                    if header[:2] != b"MZ" or binary.read(6) != b"PE\0\0\x64\x86":
                        raise SystemExit(f"Expected a Windows x64 executable: {file}")
            files.append(file)
    # The desktop build pins the digest of every DLL in the kit root.
    if any(p.suffix.lower() == ".dll" and p.name not in ENGINE_BINARIES for p in root.iterdir()):
        raise SystemExit("Unexpected DLL in engine kit")
    return files


def legacy_calibrator(path):
    # Local staging folders and older installers can still contain the Node CLI.
    return PurePosixPath(path.casefold()).match("scripts/strata-*.mjs")


def package_windows(installed, archive, engine_kit=None):
    installed = installed.resolve()
    archive = archive.resolve()
    for filename in ("mlx-ollama-desktop.exe", "LICENSE", "mlx_airllm_bridge.py"):
        if not (installed / filename).is_file():
            raise SystemExit(f"Installed Windows payload is missing {filename}")
    kit_files = engine_kit_files(engine_kit) if engine_kit is not None else []
    kit_root = engine_kit.resolve() if engine_kit is not None else None
    if kit_root is not None and installed.is_relative_to(kit_root):
        raise SystemExit("Expected a separate engine kit directory")
    uninstallers = {"uninstall.exe", "uninstaller.exe"}
    with ZipFile(archive, "x", compression=ZIP_DEFLATED) as package:
        for file in sorted(installed.rglob("*")):
            relative = file.relative_to(installed)
            if legacy_calibrator(relative.as_posix()):
                continue
            if file == archive or relative.parts[0].casefold() == "engine-kit" or (
                kit_root is not None and file.is_relative_to(kit_root)
            ):
                continue
            if file.is_file() and relative.as_posix().lower() not in uninstallers:
                package.write(file, relative.as_posix())
        for file in kit_files:
            package.write(file, "engine-kit/" + file.relative_to(engine_kit).as_posix())
        package.writestr("portable.marker", "")
        package.writestr("README.txt", WINDOWS_README)


def package_linux(deb, archive):
    with tempfile.TemporaryDirectory(prefix="mlx-linux-portable-") as temporary:
        root = Path(temporary) / "MLX-Pilot"
        root.mkdir()
        subprocess.run(["dpkg-deb", "-x", str(deb), str(root)], check=True)
        binary = root / "usr" / "bin" / "mlx-ollama-desktop"
        resources = root / "usr" / "lib"
        bridges = list(resources.rglob("mlx_airllm_bridge.py"))
        if not binary.is_file() or len(bridges) != 1:
            raise SystemExit("Expected the desktop executable and AirLLM resource in the Debian payload")
        if not bridges[0].with_name("LICENSE").is_file():
            raise SystemExit("Debian payload is missing the bundled license")
        launcher = root / "run-mlx-pilot"
        launcher.write_text(
            LINUX_LAUNCHER.replace("@BRIDGE@", bridges[0].relative_to(root).as_posix()),
            encoding="utf-8",
            newline="\n",
        )
        launcher.chmod(0o755)
        readme = root / "README.txt"
        readme.write_text(LINUX_README, encoding="utf-8")
        with tarfile.open(archive, "x:gz") as package:
            for item in (binary, resources, launcher, readme):
                package.add(item, arcname=f"{root.name}/{item.relative_to(root).as_posix()}",
                            filter=lambda info: None if legacy_calibrator(info.name) else info)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=("windows", "linux"))
    parser.add_argument("payload", type=Path)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--engine-kit", type=Path,
                        help="Windows only, same kit directory used as MLX_ENGINE_KIT at build time")
    args = parser.parse_args()
    if args.platform != "windows" and args.engine_kit is not None:
        parser.error("--engine-kit is only supported on Windows")
    archive = args.archive.resolve()
    archive.parent.mkdir(parents=True, exist_ok=True)
    payload = args.payload.resolve(strict=True)
    if args.platform == "windows":
        package_windows(payload, archive, args.engine_kit)
    else:
        package_linux(payload, archive)


if __name__ == "__main__":
    main()
