"""Puts the app's own screens and some sample items into one HTML file that opens in any browser.
With `phone` as the first word it makes the page that the Android app starts with, into the file named after it."""
import base64, json, os, pathlib, re, sys

ui, own = pathlib.Path("ui"), pathlib.Path("preview")
phone = sys.argv[1:2] == ["phone"]
version = os.environ.get("VERSION", "0.1.0")
repo = os.environ.get("GITHUB_REPOSITORY", "FerraroGage/openship")
# Where "Get the app" goes. On the website that is the page around it.
get = os.environ.get("GET", f"https://github.com/{repo}/releases/latest")
read = lambda p: p.read_text("utf-8")
data = lambda name, kind: "data:%s;base64,%s" % (kind, base64.b64encode((ui / name).read_bytes()).decode())


def style(m):
    return "<style>%s</style>" % re.sub(r"url\((fonts/[^)]+)\)", lambda f: "url(%s)" % data(f[1], "font/woff2"), read(ui / m[1]))


strip = '<span>A made-up shop. Nothing is saved.</span> <a class="go" href="connect.html">Link my PC</a>' if phone else \
    f'<span><span class="long">Preview of OpenShip {version}. </span>Made-up orders. Nothing is saved.<span class="long"></span></span> <a href="{get}">Get the app</a>'
# The same sample parts and orders that the real app has. SAMPLE can name another file to try things with.
sample = json.dumps(json.loads(read(pathlib.Path(os.environ.get("SAMPLE", "src-tauri/src/sample.json")))), ensure_ascii=False).replace("</", "<\\/")
page = re.sub(r'<link rel="stylesheet" href="([a-z-]+\.css)">', style, read(ui / "index.html"))
for old, new in [
    ("</head>", f"<style>{read(own / 'preview.css')}</style>\n</head>"),
    # One file has no other files beside it, so its icons are inside it.
    ('<link rel="manifest" href="manifest.webmanifest"><link rel="icon" href="icons/192.png"><link rel="apple-touch-icon" href="icons/180.png">', f'<link rel="icon" href="{data("icons/192.png", "image/png")}"><link rel="apple-touch-icon" href="{data("icons/180.png", "image/png")}">'),
    ("<title>OpenShip</title>", "<title>OpenShip</title>" if phone else "<title>OpenShip preview</title>"),
    ("<body>", f'<body>\n<div id="strip">{strip}</div>'),
    ('<script src="remote.js"></script>', f'<script>window.PREVIEW_VERSION="{version}";window.SAMPLE={sample}</script>\n<script>{read(own / "voice.js")}{read(own / "change.js")}{read(own / "slip.js")}</script>\n<script>{read(own / "backend.js")}</script>'),
]:
    assert old in page, old
    page = page.replace(old, new, 1)
page = re.sub(r'<script src="([a-z-]+\.js)"></script>', lambda m: f"<script>{read(ui / m[1])}</script>", page)
pathlib.Path(sys.argv[2] if phone else os.environ.get("OUT", "OpenShip-Preview.html")).write_text(page, "utf-8")
