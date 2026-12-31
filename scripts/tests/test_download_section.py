"""Offline checks of the README's real release updater and bilingual download actions."""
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


class Links(HTMLParser):
    def __init__(self):
        super().__init__()
        self.art, self.labels, self.hrefs, self.href = {}, {}, [], ""
    def handle_starttag(self, tag, attrs):
        data = dict(attrs)
        if tag == "a":
            self.href = data.get("href", "")
            self.hrefs.append(self.href)
        if tag == "img" and data.get("src", "").endswith("-sleeve.svg"):
            name = Path(data["src"]).stem.split("-")[0]
            self.art[name] = self.href
            self.labels[name] = data.get("alt", "")
    def handle_endtag(self, tag):
        if tag == "a":
            self.href = ""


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


class Section(unittest.TestCase):
    def test_staged_release_then_complete_and_installer_fallback(self):
        with tempfile.TemporaryDirectory() as temporary:
            tmp = Path(temporary)
            docs = ["README.md", "README_RU.md"]
            prev_mac = {}
            for name in docs:
                s = (ROOT/name).read_text(encoding="utf-8")
                (tmp/name).write_text(s, encoding="utf-8")
                prev_mac[name] = re.search(r'/releases/download/(v[\d.]+)/Kurotify-[\d.]+-macos-universal\.dmg', s)[1]
            for mac, setup in [(False, True), (False, False), (True, True)]:
                proc = subprocess.run([sys.executable, str(ROOT/"scripts/update-downloads.py")], cwd=tmp,
                                      input=json.dumps(manifest(mac=mac, setup=setup)), text=True,
                                      encoding="utf-8", capture_output=True)
                self.assertEqual(proc.returncode, 0, proc.stderr)
                for name in docs:
                    block = (tmp/name).read_text(encoding="utf-8").split("<!-- downloads:start -->")[1].split("<!-- downloads:end -->")[0]
                    links = Links(); links.feed(block)
                    self.assertEqual(set(links.art), {"windows","macos","linux"})
                    ru = name.endswith("RU.md")
                    kind = (("Установщик EXE" if ru else "Installer EXE") if setup else
                            ("Портативный EXE" if ru else "Portable EXE"))
                    primary = f"Kurotify-{VERSION}-windows-x86_64" + ("-Setup.exe" if setup else ".exe")
                    self.assertTrue(links.art["windows"].endswith("/"+primary))
                    self.assertIn(kind, links.labels["windows"])
                    self.assertIn("/"+primary+'"><strong>'+kind+"</strong>", block)
                    self.assertIn(f'/Kurotify-{VERSION}-windows-x86_64.exe">', block)
                    m = "v"+VERSION if mac else prev_mac[name]
                    self.assertIn(f"/download/{m}/",links.art["macos"])
                    self.assertIn(m,links.labels["macos"])
                    self.assertIn(f"Intel · {m}</sub>",block)
                    self.assertTrue(links.art["linux"].endswith(f"Kurotify-{VERSION}-x86_64.AppImage"))
                    self.assertIn(f"/tag/v{VERSION}",block)

if __name__ == "__main__":
    unittest.main()
