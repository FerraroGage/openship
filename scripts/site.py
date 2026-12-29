"""Brings the website in docs/ up to date: the preview to try, what it shares with the app, and the
link to the newest Android app. Run it after each release: python3 scripts/site.py 0.3.0"""
import os, pathlib, re, shutil, subprocess, sys

docs = pathlib.Path("docs")
subprocess.run([sys.executable, "scripts/preview.py"], check=True, env={**os.environ, "VERSION": sys.argv[1], "GET": "./#get-it", "OUT": "docs/try.html"})
for old, new in [("ui/fonts/schibsted-grotesk.woff2", "font.woff2"), ("ui/fonts/OFL.txt", "OFL.txt"), ("ui/icons/192.png", "icon.png"), ("installer/ui/box.js", "box.js")]:
    shutil.copy(old, docs / "site" / new)
page = docs / "index.html"
number = pathlib.Path("android/number").read_text().strip()
page.write_text(re.sub(r"/android-\d+/", f"/android-{number}/", page.read_text("utf-8")), "utf-8")
