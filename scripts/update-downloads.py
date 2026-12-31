"""Refresh the READMEs from `gh release view --json tagName,assets` on stdin."""

import json
import re
import sys
from pathlib import Path

LABELS = {
    "README.md": ("Installer EXE", "Portable EXE"),
    "README_RU.md": ("Установщик EXE", "Портативный EXE"),
}


def refresh(readme, release, labels=("Installer EXE", "Portable EXE")):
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

    # Both the Windows sleeve and the primary text link follow the installer, or
    # the portable binary if the release has no installer. The explicit portable
    # alternative never turns into an installer on the next release.
    base = f"Kurotify-{version}-windows-x86_64"
    setup = f"{base}-Setup.exe"
    primary = setup if setup in assets else f"{base}.exe"
    regular, portable = labels
    label = regular if primary == setup else portable
    package = re.escape(base) + r"(?:-Setup)?\.exe"
    for marker in (r'(?="><img src="docs/downloads/windows-sleeve\.svg")',
                   r'(?="><strong>)'):
        block, changed = re.subn(package + marker, primary, block, count=1)
        if changed != 1:
            raise ValueError("Missing Windows download action")
    names = r"(?:Installer EXE|Portable EXE|Установщик EXE|Портативный EXE)"
    block = re.sub(r"(<strong>)" + names + r"(</strong>)",
                   lambda m: m[1] + label + m[2], block, count=1)
    block = re.sub(r'(alt="[^"]*?Windows: )' + names + r'(, x64")',
                   lambda m: m[1] + label + m[2], block, count=1)
    block = re.sub(r'(alt="[^"]*?macOS: Universal DMG, )v[\d.]+(")',
                   lambda m: m[1] + f"v{mac_version}" + m[2], block, count=1)

    files = re.findall(r'/releases/download/v[\d.]+/([^\s"]+)', block)
    missing = set(files) - assets
    if not mac_ready and mac_version != version:
        missing -= {f"Kurotify-{mac_version}-macos-universal.{ext}" for ext in ("zip", "dmg")}
    if missing or len(set(files)) < 9 or primary not in files:
        raise ValueError(f"Check README download links; missing assets: {sorted(missing)}")
    return readme[:start] + block + readme[end:]


def refresh_site(html, release):
    tag = release["tagName"]
    if not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
        raise ValueError(f"Unexpected release tag: {tag}")
    assets = {a["name"] for a in release["assets"] if a["state"] == "uploaded"}
    version = tag[1:]
    pair = all(f"Kurotify-{version}-macos-universal.{ext}" in assets for ext in ("dmg", "zip"))
    def replace_link(match):
        name = re.sub(r"\d+\.\d+\.\d+", version, match.group(2), count=1)
        if "-macos-universal." in name and not pair:
            return match.group(0)
        if name not in assets:
            return match.group(0)
        return f"/releases/download/{tag}/{name}"
    html = re.sub(r'/releases/download/(v\d+\.\d+\.\d+)/([^\s"<>]+)', replace_link, html)
    return re.sub(r'(/releases/tag/)v\d+\.\d+\.\d+("><b>)v\d+\.\d+\.\d+(</b>)',
                  lambda m: m[1] + tag + m[2] + tag + m[3], html, count=1)

if __name__ == "__main__":
    release = json.load(sys.stdin)
    for name, labels in LABELS.items():
        path = Path(name)
        if not path.exists():
            continue
        updated = refresh(path.read_text(encoding="utf-8"), release, labels)
        path.write_text(updated, encoding="utf-8")

    path = Path("docs/index.html")
    if path.exists():
        updated = refresh_site(path.read_text(encoding="utf-8"), release)
        path.write_text(updated, encoding="utf-8")
