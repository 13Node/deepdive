#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Install pinned voice assets without checking weights into source control."""
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

BASE = "https://raw.githubusercontent.com/dkaraush/tinyasr/388ffb2eb7d3ba39d9c6b39272f2d6a47b1dc454/models"
MODELS = {
    "en-es-it-pt.tzf.gz": "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20",
    "silero_vad.onnx.gz": "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
}


def valid(path, digest):
    return path.is_file() and not path.is_symlink() and hashlib.sha256(path.read_bytes()).hexdigest() == digest


def install(destination):
    cache = Path(__file__).resolve().parents[1] / "build" / "voice"
    cache.mkdir(parents=True, exist_ok=True)
    destination.mkdir(parents=True, exist_ok=True)
    for name, digest in MODELS.items():
        path = cache / name
        if not valid(path, digest):
            with tempfile.TemporaryDirectory(dir=cache) as temp:
                download = Path(temp) / name
                subprocess.run(["curl", "--fail", "--location", "--proto", "=https", "--retry", "2",
                                f"{BASE}/{name}", "-o", str(download)], check=True)
                if not valid(download, digest):
                    raise SystemExit(f"Unexpected model checksum for {name}")
                download.replace(path)
        shutil.copyfile(path, destination / name)


if __name__ == "__main__":
    install(Path(sys.argv[1]))
