"""Offline checks of the real bilingual README release updater."""
import json
import re
import subprocess
import sys
import tempfile
import unittest
from html.parser import HTMLParser
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
VERSION = "99.8.7"
DOCS = ["README.md", "README_RU.md"]


class Downloads(HTMLParser):
    def __init__(self):
        super().__init__()
        self.hrefs = []
        self.icons = set()
        self.details_count = 0
        self.downloads_hidden = []
        self.platforms = 0

    def handle_starttag(self, tag, attrs):
        data = dict(attrs)
        if tag == "details":
            self.details_count += 1
        if tag == "a":
            href = data.get("href", "")
            self.hrefs.append(href)
            if self.details_count and "/releases/download/" in href:
                self.downloads_hidden.append(href)
        if tag == "img":
            self.icons.add(data.get("src", ""))
            if data.get("src", "").endswith("-mono.svg"):
                self.platforms += 1

    def handle_endtag(self, tag):
        if tag == "details":
            self.details_count -= 1


def manifest(*, mac, setup):
    v = VERSION
    names = ["SHA256SUMS.txt", f"Kurotify-{v}-windows-x86_64.exe",
             f"Kurotify-{v}-x86_64.AppImage", f"kurotify_{v}_amd64.deb",
             f"kurotify-{v}-1.x86_64.rpm", f"kurotify-{v}-1-x86_64.pkg.tar.zst",
             f"kurotify-{v}-linux-x86_64.tar.gz"]
    if setup:
        names.append(f"Kurotify-{v}-windows-x86_64-Setup.exe")
    if mac:
        names.extend(f"Kurotify-{v}-macos-universal.{ext}" for ext in ("dmg", "zip"))
    return {"tagName": "v"+v, "assets": [{"name": n, "state": "uploaded"} for n in names]}


def block_of(doc):
    return doc.split("<!-- downloads:start -->", 1)[1].split("<!-- downloads:end -->", 1)[0]


def mac_tag(doc):
    return re.search(r'/releases/download/(v[\d.]+)/Kurotify-[\d.]+-macos-universal\.dmg', doc)[1]


class Section(unittest.TestCase):
    def apply_and_check(self, tmp, release, expected_mac):
        version = release["tagName"][1:]
        assets = {a["name"] for a in release["assets"] if a["state"] == "uploaded"}
        base = f"Kurotify-{version}-windows-x86_64"
        setup = base+"-Setup.exe" in assets
        primary = base + ("-Setup.exe" if setup else ".exe")
        proc = subprocess.run([sys.executable, str(ROOT/"scripts/update-downloads.py")], cwd=tmp,
                              input=json.dumps(release), text=True, encoding="utf-8", capture_output=True)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        for name in DOCS:
            block = block_of((tmp/name).read_text(encoding="utf-8"))
            links = Downloads()
            links.feed(block)
            self.assertEqual(links.platforms, 3)
            self.assertFalse(links.downloads_hidden)
            self.assertEqual(links.icons, {f"docs/downloads/{p}-mono.svg" for p in ("windows","macos","linux")} |
                             {"docs/downloads/release-wave.svg"})
            ru = name.endswith("RU.md")
            installer = "Установщик EXE" if ru else "Installer EXE"
            portable = "Портативный EXE" if ru else "Portable EXE"
            kind = installer if setup else portable
            self.assertIn("/"+primary+'"><strong>'+kind+"</strong>",block)
            self.assertEqual(sum(h.endswith("/"+base+".exe") for h in links.hrefs), 1)
            self.assertEqual(sum(h.endswith("/"+base+"-Setup.exe") for h in links.hrefs), int(setup))
            m = expected_mac[name]
            self.assertEqual(mac_tag(block), m)
            self.assertIn(f"Intel · {m}<br>",block)
            self.assertIn(f"/download/{m}/Kurotify-{m[1:]}-macos-universal.zip",block)
            self.assertIn(f"/tag/v{version}", block)
            self.assertIn("MACOS.md#running-on-a-mac", links.hrefs)
            self.assertIn("LINUX.md", links.hrefs)
            self.assertIn("#установка-в-windows" if ru else "#windows-installation", links.hrefs)
            self.assertIn("nix run github:kurozu-z/kurotify", block)
            self.assertIn("curl -fsSL https://raw.githubusercontent.com/kurozu-z/kurotify/main/scripts/install-macos.sh | bash",block)
            # Verify every release link directly against current manifest except the
            # explicitly labelled older macOS release.
            for href in links.hrefs:
                if "/releases/download/" in href:
                    actual_tag, asset = href.split("/releases/download/",1)[1].split("/",1)
                    if actual_tag != release["tagName"]:
                        self.assertEqual(actual_tag, m)
                        self.assertTrue(asset.endswith(("macos-universal.dmg","macos-universal.zip")))
                    else:
                        self.assertIn(asset, assets)

    def test_staged_release_then_complete_and_installer_fallback(self):
        with tempfile.TemporaryDirectory() as temporary:
            tmp = Path(temporary)
            previous = {}
            for name in DOCS:
                doc = (ROOT/name).read_text(encoding="utf-8")
                previous[name] = mac_tag(block_of(doc))
                (tmp/name).write_text(doc, encoding="utf-8")
            for mac, setup in [(False, True), (False, False), (True, True)]:
                self.apply_and_check(tmp, manifest(mac=mac, setup=setup),
                                     {name: "v"+VERSION if mac else previous[name] for name in DOCS})

if __name__ == "__main__":
    unittest.main()
