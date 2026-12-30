"""A pretend GitHub with one new version of the app, for the test. It sends downloads elsewhere.
It is also a pretend PC with OpenShip on it, for whoever has its key."""
import hashlib, json, math, socket, sys, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

apk = open(sys.argv[1], "rb").read()
base = "http://10.0.2.2:8123"
asset = {"name": "OpenShip.apk", "url": base + "/asset", "digest": "sha256:" + hashlib.sha256(apk).hexdigest()}
answer = json.dumps([{"tag_name": "android-9", "draft": False, "prerelease": True, "assets": [asset]}, {"tag_name": "v0.0.3", "draft": False, "assets": []}, {"tag_name": "v0.0.2", "draft": False, "prerelease": False, "assets": [asset]}]).encode()


PC = "/" + "0123456789abcdef" * 2 + "/"
SHOP = b"<!doctype html><title>OpenShip</title><meta name=viewport content='width=device-width'><h1>Orders from the PC</h1><button onclick='Phone.mic()'>Talk</button><button onclick='Phone.hush()'>Hush</button><button onclick='Phone.home()'>Use another PC</button><p id=o>Quiet</p><script>let top_=0;phoneTalk=t=>{if(t.mic){Phone.talk('0123456789abcdef')}if('level' in t)o.textContent='Levels '+(++top_>20?'keep coming':'');if(t.off)o.textContent='Ended '+t.why}</script>"
heard = []
# Somebody asks to be let in. The test says yes with /yes.
door = {"digits": "4821", "yes": False}


class Pretend(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def do_GET(self):
        print(self.path, flush=True)
        if self.path == PC + "state":
            return self.say(200, b"{}")
        if self.path == PC + "app/":
            return self.say(200, SHOP, "text/html")
        if self.path == "/knock/abc":
            return self.say(200, json.dumps({"go": PC + "app/"} if door["yes"] else {}).encode())
        if self.path == "/yes":
            door["yes"] = True
            return self.say(200, b"{}")
        if self.path == "/file":
            return self.say(200, apk)
        if self.path == "/heard":
            return self.say(200, json.dumps([len(heard), sum(heard)]).encode())
        if self.path == "/asset":
            self.send_response(302)
            self.send_header("Location", base + "/file")
            self.end_headers()
        else:
            self.say(200, answer)

    def do_POST(self):
        b = self.rfile.read(int(self.headers["Content-Length"]))
        if self.path == "/knock":
            print("knock", b.decode(), flush=True)
            return self.say(200, json.dumps({"id": "abc", "digits": door["digits"]}).encode())
        if self.path != PC + "app/voice" or self.headers.get("X-Phone") != "0123456789abcdef":
            return self.say(404, b"")
        heard.append(len(b))
        # A tone, as much of it as was heard, at the speed of the way back.
        self.say(200, b"".join(int(8000 * math.sin(k / 8)).to_bytes(2, "little", signed=True) for k in range(len(b) // 2 * 3 // 2)))

    def say(self, code, body, kind="application/octet-stream"):
        self.send_response(code)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *a):
        pass


def call_out():
    """What the PC says every other second. The pretend phone hears it once its port is passed on (adb emu redir)."""
    s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    while True:
        try:
            s.sendto(json.dumps({"openship": 1, "at": "10.0.2.2:8123", "name": "PRETEND-PC", "mark": "0" * 16}).encode(), ("127.0.0.1", 8718))
        except OSError:
            pass
        time.sleep(2)


threading.Thread(target=call_out, daemon=True).start()
ThreadingHTTPServer(("0.0.0.0", 8123), Pretend).serve_forever()
