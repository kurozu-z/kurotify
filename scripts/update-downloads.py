"""Refresh the READMEs from `gh release view --json tagName,assets` on stdin."""

import json
import re
import sys
from pathlib import Path

LABELS = {
    "README.md": ("Setup", "Portable EXE"),
    "README_RU.md": ("Установщик", "Портативный EXE"),
}


def refresh(readme, release, labels=("Setup", "Portable EXE")):
    tag = release["tagName"]
    if not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
        raise ValueError(f"Unexpected release tag: {tag}")
    version = tag[1:]
    assets = {asset["name"] for asset in release["assets"] if asset["state"] == "uploaded"}
    start = readme.index("<!-- downloads:start -->")
    end = readme.index("<!-- downloads:end -->", start)
    block = readme[start:end]
    previous = re.search(r"/releases/tag/v(\d+\.\d+\.\d+)", block).group(1)
    # The previous Mac pair may be older than the previous Windows/Linux build.
    mac_link = r"/releases/download/v[\d.]+/Kurotify-[\d.]+-macos-universal\.(dmg|zip)"
    mac = re.search(r"/releases/download/v([\d.]+)/Kurotify-[\d.]+-macos-universal\.dmg", block)
    if not mac:
        raise ValueError("Missing macOS download block")
    mac_ready = all(f"Kurotify-{version}-macos-universal.{ext}" in assets for ext in ("dmg", "zip"))
    mac_version = version if mac_ready else mac.group(1)
    block = block.replace(previous, version)
    block = re.sub(mac_link, rf"/releases/download/v{mac_version}/Kurotify-{mac_version}-macos-universal.\1", block)
    block = re.sub(r"(<sub>Apple Silicon[^<]*?)(?: · v[\d.]+)?</sub>",
                   rf"\1 · v{mac_version}</sub>", block)

    # The first Windows link is the main button. Keep the portable link below it.
    base = f"Kurotify-{version}-windows-x86_64"
    setup = f"{base}-Setup.exe"
    primary = setup if setup in assets else f"{base}.exe"
    block = re.sub(re.escape(base) + r"(?:-Setup)?\.exe", primary, block, count=1)
    regular, portable = labels
    label = regular if primary == setup else portable
    block = re.sub(
        r"(x64\s*(?:·|—|-)\s*)(?:Setup|Portable EXE|Установщик|Портативный EXE)",
        lambda m: m.group(1) + label,
        block,
    )

    files = re.findall(r'/releases/download/v[\d.]+/([^\s"]+)', block)
    missing = set(files) - assets
    if not mac_ready and mac_version != version:
        missing -= {f"Kurotify-{mac_version}-macos-universal.{ext}" for ext in ("zip", "dmg")}
    if missing or len(set(files)) < 9 or primary not in files:
        raise ValueError(f"Check README download links; missing assets: {sorted(missing)}")
    return readme[:start] + block + readme[end:]


if __name__ == "__main__":
    release = json.load(sys.stdin)
    for name, labels in LABELS.items():
        path = Path(name)
        if not path.exists():
            continue
        updated = refresh(path.read_text(encoding="utf-8"), release, labels)
        path.write_text(updated, encoding="utf-8")
