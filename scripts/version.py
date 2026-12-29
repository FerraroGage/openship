"""Picks the version to build: the one asked for, or the one after the newest release."""
import json, os, re, subprocess, sys

asked = os.environ.get("ASKED", "").strip().lstrip("v")
own = json.load(open("src-tauri/tauri.conf.json"))["version"]


def parts(v):
    m = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", v)
    return tuple(map(int, m.groups())) if m else None


tags = subprocess.run(
    ["gh", "release", "list", "--limit", "100", "--json", "tagName", "--jq", ".[].tagName"],
    capture_output=True, text=True, check=True,
).stdout.split()
out = [p for t in tags if (p := parts(t.lstrip("v")))]
newest = max(out, default=None)

if asked:
    if not parts(asked):
        sys.exit(f"::error::{asked} is not a version number. Use three numbers, like 0.2.0.")
    if newest and parts(asked) <= newest:
        sys.exit("::error::Version %d.%d.%d is already out. Pick a higher number, or leave it empty." % newest)
    pick = parts(asked)
elif newest and parts(own) <= newest:
    pick = (newest[0], newest[1], newest[2] + 1)
else:
    pick = parts(own)
print("version=%d.%d.%d" % pick)
