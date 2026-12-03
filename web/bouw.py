"""Bouwt de webversie in dist/: wasm, pagina en de bijbehorende JavaScript."""

import json
import pathlib
import shutil
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = "wasm32-unknown-unknown"
# Volgorde telt: gl.js levert de lader, de rest zijn plugins daarop.
SCRIPTS = [
    ("miniquad", "gl.js"),
    ("quad-snd", "audio.js"),
    ("sapp-jsutils", "sapp_jsutils.js"),
    ("quad-url", "quad-url.js"),
]


def main():
    subprocess.run(["cargo", "build", "--release", "--locked", "--target", TARGET], cwd=ROOT, check=True)
    metadata = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET],
        cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout)
    # De scripts komen uit precies de versies die ook in de wasm zitten.
    crates = {p["name"]: pathlib.Path(p["manifest_path"]).parent for p in metadata["packages"]}

    dist = ROOT / "dist"
    shutil.rmtree(dist, ignore_errors=True)
    dist.mkdir()
    # Aparte bestanden: gl.js zet strict mode aan, de plugins werken daar niet onder.
    for crate, name in SCRIPTS:
        shutil.copy(crates[crate] / "js" / name, dist)
    shutil.copy(ROOT / "web" / "index.html", dist)
    shutil.copy(pathlib.Path(metadata["target_directory"]) / TARGET / "release" / "arena-sim.wasm", dist)


if __name__ == "__main__":
    main()
