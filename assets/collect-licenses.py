#!/usr/bin/env python3
"""Rebuilds third-party-licenses.txt, the notices of the Rust libraries in the program.

    python -I assets/collect-licenses.py

Run it after every change of Cargo.lock; a test compares the names and versions. It asks
`cargo tree` for what the Windows program contains and reads the license files of these
packages from cargo's registry folder. Some packages ship none: their texts, from their
repositories, are in assets/licenses. Where a license may be chosen, it is MIT.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

ASSETS = Path(__file__).resolve().parent
OUT = ASSETS / "third-party-licenses.txt"
TARGET = "x86_64-pc-windows-msvc"
IS_LICENSE = re.compile(r"(licen[sc]e|copying|copyright|notice|unlicense)", re.I)
# Package -> files in assets/licenses.
UPSTREAM = {
    **dict.fromkeys(["ecolor", "eframe", "egui", "egui-winit", "egui_glow", "emath", "epaint", "epaint_default_fonts"], ["egui.txt"]),
    "accesskit": ["accesskit.txt"],
    "clipboard-win": ["clipboard-win.txt"],
    "dasp_sample": ["dasp.txt"],
    "profiling": ["profiling.txt"],
}
RULE = "-" * 70


def cargo(*args):
    return subprocess.run(["cargo", *args], cwd=ASSETS.parent, check=True, capture_output=True, encoding="utf-8").stdout


def packages():
    """The packages of the Windows program, sorted, without the program itself."""
    tree = cargo("tree", "--locked", "-e", "normal", "--target", TARGET, "--prefix", "none", "-f", "{p}")
    used = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    found = {}
    for p in json.loads(cargo("metadata", "--format-version", "1", "--locked"))["packages"]:
        if p["source"] and (p["name"], "v" + p["version"]) in used:
            found[p["name"], p["version"]] = p
    assert len(found) == len(used) - 1, "a package is not in the metadata"
    return [found[k] for k in sorted(found)]


def license_files(package):
    folder = Path(package["manifest_path"]).parent
    files = []
    for entry in sorted(folder.iterdir()):
        if IS_LICENSE.match(entry.name):
            files += sorted(entry.iterdir()) if entry.is_dir() else [entry]
    expression = package["license"] or ""
    mit = [f for f in files if "mit" in f.name.lower()]
    # `A OR MIT`: the MIT text is enough, with what is needed in any case.
    if mit and ("OR" in expression or "/" in expression):
        files = mit + [f for f in files if re.search(r"unicode|third|notice", f.name, re.I)]
    elif "GPL" in expression:
        files = [f for f in files if "GPL" not in f.name]
    if package["name"] == "epaint_default_fonts":
        files += sorted((folder / "fonts").glob("*.txt"))
    files += [ASSETS / "licenses" / name for name in UPSTREAM.get(package["name"], [])]
    assert files, f"{package['name']} {package['version']} ({expression}) has no license file"
    return files


def clean(text):
    lines = [line.rstrip() for line in text.replace("\r\n", "\n").replace("\f", "\n").lstrip("\ufeff").split("\n")]
    return "\n".join(lines).strip("\n")


def main():
    # The same text once, below the names of all packages that have it.
    groups = {}
    for p in packages():
        line = f"{p['name']} {p['version']}"
        if "MPL" in (p["license"] or ""):
            line += f" (source: https://crates.io/crates/{p['name']}/{p['version']})"
        for f in license_files(p):
            text = clean(f.read_text(encoding="utf-8"))
            _, names = groups.setdefault(" ".join(text.split()), (text, []))
            if line not in names:
                names.append(line)
    rust = clean((ASSETS / "licenses" / "rust.txt").read_text(encoding="utf-8"))
    parts = [f"Rust standard library\n\n{rust}"]
    parts += ["\n".join(names) + "\n\n" + text for text, names in groups.values()]
    OUT.write_text(f"\n\n{RULE}\n\n".join(parts) + "\n", encoding="utf-8", newline="\n")
    print(f"{OUT.name}: {len(groups) + 1} texts, {OUT.stat().st_size} bytes", file=sys.stderr)


if __name__ == "__main__":
    main()
