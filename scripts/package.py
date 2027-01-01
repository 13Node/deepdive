#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Package a native build without including workspace configuration or credentials."""
import argparse
import hashlib
import subprocess
import tarfile
import zipfile
from pathlib import Path
from voice import MODELS, install, valid

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "build" / "downloads"


def mac_files():
    app = ROOT / "build" / "Deepdive.app"
    contents = app / "Contents"
    resources = contents / "Resources"
    if (resources / "config.toml").read_bytes() != (ROOT / "config.example.toml").read_bytes():
        raise SystemExit("Package only the public example configuration.")
    for name, digest in MODELS.items():
        if not valid(resources / name, digest):
            raise SystemExit(f"Unexpected model checksum for {name}")
    expected = {
        "Info.plist", "MacOS/DaniloEscritorio", "Helpers/deepdive-engine",
        "Resources/AppIcon.icns", "Resources/config.toml",
        "Resources/Licenses/LICENSE", "Resources/Licenses/NOTICE",
        "Resources/en-es-it-pt.tzf.gz", "Resources/silero_vad.onnx.gz",
        "Resources/Licenses/TinyASR-GPL.txt", "Resources/Licenses/TinyASR-models.txt",
        "Resources/Licenses/Silero-VAD.txt",
        "_CodeSignature/CodeResources",
    }
    files = [p for p in app.rglob("*") if not p.is_dir()]
    if {p.relative_to(contents).as_posix() for p in files} != expected:
        raise SystemExit("Unexpected bundle contents. Rebuild without local overrides.")
    subprocess.run(["codesign", "--verify", "--deep", "--strict", str(app)], check=True)
    subprocess.run(["lipo", str(contents / "MacOS/DaniloEscritorio"), "-verify_arch", "arm64"], check=True)
    return {p.relative_to(app.parent).as_posix(): p for p in files}


def portable_files(folder, suffix):
    resources = folder / "Resources"
    install(resources)
    return {
        **{f"Deepdive/Resources/{name}": resources / name for name in MODELS},
        **{f"Deepdive/licenses/{name}": ROOT / "licenses" / name
           for name in ("TinyASR-GPL.txt", "TinyASR-models.txt", "Silero-VAD.txt")},
        "Deepdive/Deepdive" + suffix: folder / ("deepdive-tray" + suffix),
        "Deepdive/deepdive-engine" + suffix: folder / ("deepdive-engine" + suffix),
        "Deepdive/LICENSE.txt": ROOT / "LICENSE",
        "Deepdive/NOTICE.txt": ROOT / "NOTICE",
        "Deepdive/README.md": ROOT / "README.md",
    }


def package(target, folder):
    files = mac_files() if target == "macos-arm64" else portable_files(
        folder, ".exe" if target == "windows-x64" else ""
    )
    home = Path.home()
    private_paths = {str(home), home.as_posix(), str(ROOT), ROOT.as_posix()}
    if ROOT.parent.parent == home:
        private_paths.add("/builder/" + ROOT.relative_to(home).as_posix())
    for source in files.values():
        if source.is_symlink() or not source.is_file():
            raise SystemExit(f"Invalid input: {source}")
        content = source.read_bytes()
        if any(path.encode() in content for path in private_paths):
            raise SystemExit(f"Local home path in {source.name}. Build with --remap-path-prefix.")
    OUT.mkdir(parents=True, exist_ok=True)
    name = "Deepdive-" + target
    if target == "linux-x64":
        archive = OUT / (name + ".tar.gz")
        with tarfile.open(archive, "w:gz") as bundle:
            for dest, source in files.items():
                entry = bundle.gettarinfo(str(source), arcname=dest)
                entry.uid = entry.gid = 0
                entry.uname = entry.gname = ""
                entry.mode = 0o755 if source.name in ("deepdive-tray", "deepdive-engine") else 0o644
                with source.open("rb") as stream:
                    bundle.addfile(entry, stream)
    else:
        archive = OUT / (name + ".zip")
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as bundle:
            for dest, source in sorted(files.items()):
                bundle.write(source, dest)
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    checksum = archive.with_name(archive.name + ".sha256")
    checksum.write_bytes(f"{digest}  {archive.name}\n".encode())
    print(archive)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=["macos-arm64", "windows-x64", "linux-x64"])
    parser.add_argument("--bin-dir", type=Path, default=ROOT / "engine" / "target" / "release")
    args = parser.parse_args()
    package(args.target, args.bin_dir)
