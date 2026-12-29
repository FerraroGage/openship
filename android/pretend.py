"""A pretend GitHub with one new version of the app, for the test. It wants a key, and sends downloads elsewhere.
It is also a pretend PC with OpenShip on it, for whoever has its key."""
import hashlib, json, sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

apk = open(sys.argv[1], "rb").read()
base = "http://10.0.2.2:8123"
asset = {"name": "OpenShip.apk", "url": base + "/asset", "digest": "sha256:" + hashlib.sha256(apk).hexdigest()}
answer = json.dumps([{"tag_name": "v0.1.0", "draft": False, "assets": []}, {"tag_name": "android-2", "draft": False, "assets": [asset]}]).encode()


PC = "/" + "0123456789abcdef" * 2 + "/"
SHOP = b"<!doctype html><title>OpenShip</title><meta name=viewport content='width=device-width'><h1>Orders from the PC</h1><button onclick='Phone.home()'>Use another PC</button>"


class Pretend(BaseHTTPRequestHandler):
    def do_GET(self):
        key = self.headers.get("Authorization")
        print(self.path, "with a key" if key else "without a key", flush=True)
        if self.path == PC + "state":
            return self.say(200, b"{}")
        if self.path == PC + "app/":
            return self.say(200, SHOP, "text/html")
        if self.path == "/file":
            return self.say(400 if key else 200, apk)
        if key != "Bearer test-key":
            return self.say(404, b"{}")
        if self.path == "/asset":
            self.send_response(302)
            self.send_header("Location", base + "/file")
            self.end_headers()
        else:
            self.say(200, answer)

    def say(self, code, body, kind="application/octet-stream"):
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *a):
        pass


ThreadingHTTPServer(("0.0.0.0", 8123), Pretend).serve_forever()
