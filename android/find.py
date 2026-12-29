"""Finds words on the phone's screen and prints where to tap. Without words it prints everything there."""
import re, sys
import xml.etree.ElementTree as ET

text = sys.stdin.read()
spots, seen = [], []
for n in ET.fromstring(text[text.index("<hierarchy"):text.rindex(">") + 1]).iter("node"):
    words = " ".join([n.get("text", ""), n.get("content-desc", ""), n.get("hint", ""), n.get("class").split(".")[-1], "secret-box" if n.get("password") == "true" else ""])
    x, y, r, b = map(int, re.findall(r"-?\d+", n.get("bounds")))
    seen.append(words.strip())
    if len(sys.argv) > 1 and sys.argv[1] in words and r > x and b > y:
        # The best match is one that can be pressed or typed in, and the lowest one, where the bar is.
        spots.append((n.get("class") in ("android.widget.Button", "android.widget.EditText"), y, x, r, b))
if len(sys.argv) < 2:
    print("\n".join(dict.fromkeys(seen)))
if not spots:
    sys.exit(1)
_, y, x, r, b = max(spots)
print((x + r) // 2, (y + b) // 2)
