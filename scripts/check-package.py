#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Exercise the shipped engine and speech models without microphone access."""
from pathlib import Path
import os
import subprocess
import sys
import tarfile
import tempfile
import wave
import zipfile

target = sys.argv[1]
suffix = ".tar.gz" if target == "linux-x64" else ".zip"
archive = Path("build/downloads") / f"Deepdive-{target}{suffix}"
with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    if suffix == ".zip":
        with zipfile.ZipFile(archive) as bundle:
            bundle.extractall(root)
    else:
        with tarfile.open(archive) as bundle:
            bundle.extractall(root, filter="data")
    if target == "macos-arm64":
        engine = root / "Deepdive.app/Contents/Helpers/deepdive-engine"
        engine.chmod(0o755)
    else:
        engine = root / "Deepdive" / ("deepdive-engine.exe" if os.name == "nt" else "deepdive-engine")
    subprocess.run([engine, "--version"], check=True, timeout=15)
    audio = root / "silence.wav"
    with wave.open(str(audio), "wb") as stream:
        stream.setparams((1, 2, 16000, 0, "NONE", "NONE"))
        stream.writeframes(bytes(32000))
    for language in ("es", "en", "pt"):
        output = root / f"{language}.txt"
        subprocess.run([engine, "--dictate", language, audio, output], check=True, timeout=60)
        if output.read_text(encoding="utf-8").strip():
            raise SystemExit(f"Unexpected transcript for silence in {language}")
