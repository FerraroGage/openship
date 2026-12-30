"""Pretends to be Fish Audio, ElevenLabs and Cartesia, for scripts/standins.py. The sound is a hum that comes in
pieces, a little slower than it could, like the real ones do. The name of a voice says how it behaves: "slow" takes
two seconds to begin, and "bad" gives an error. The key "wrong" isn't accepted, the key "sk-fish-broke" has
no credit, and "sk-fish-busy" is always asked to wait. /fish/ports lists the connections that sentences came over, to see whether they were used again."""
import json, math, struct, time

ID = {"fish": "%032x", "eleven": "Voice%015d", "cartesia": "00000000-0000-4000-8000-%012d"}
NAMES = ["Calm reader", "Slow reader", "Bad reader", "Warm storyteller"]
TAGS = {"Calm reader": ["male", "calm"], "Slow reader": ["male"], "Bad reader": ["female"], "Warm storyteller": ["female", "warm"]}


def hum(text, rate=24000):
    """As long as it takes to say this, with a short silence in front."""
    n, quiet = int(rate * max(.6, len(text) * .06)), int(rate * .08)
    return b"".join(struct.pack("<h", 0 if k < quiet else int(6000 * math.sin(k * 330 * math.tau / rate) * (.6 + .4 * math.sin(k * 25 / rate)))) for k in range(n))


def stream(web, text, how):
    if how == "slow":
        time.sleep(2)
    if how == "bad":
        return web.give({"status": 500, "message": "It broke"}, 500)
    PORTS.append(web.client_address[1])
    web.send_response(200)
    web.send_header("Content-Type", "audio/pcm")
    web.send_header("Transfer-Encoding", "chunked")
    web.end_headers()
    s = hum(text)
    time.sleep(.15)
    # Pieces of an odd length, because nothing promises whole samples.
    for k in range(0, len(s), 4801):
        p = s[k:k + 4801]
        web.wfile.write(b"%x\r\n%s\r\n" % (len(p), p))
        web.wfile.flush()
        time.sleep(.02)
    web.wfile.write(b"0\r\n\r\n")


def key_of(web):
    return (web.headers.get("Authorization") or "").removeprefix("Bearer ") or web.headers.get("xi-api-key") or ""


PORTS = []


def answer(who, web, how, path, q, b):
    if path == "/ports":
        return web.give(PORTS)
    if who == "fish" and path == "/apikey/self" and key_of(web) == "sk-fish-mute":
        return web.give({"type": "scoped", "scopes": ["models:read"], "expires_at": None})
    # Like the real one, Fish Audio lists its voices to anybody, also with a wrong key.
    if key_of(web) in ("", "wrong") and not (who == "fish" and path.startswith("/model")):
        return web.give({"status": 401, "message": "Invalid token", "detail": {"message": "Invalid API key"}, "title": "Unauthorized"}, 401)
    if who == "fish" and path == "/wallet/self/api-credit":
        return web.give({"_id": "1", "user_id": "1", "credit": "0" if key_of(web) == "sk-fish-broke" else "4.2", "cumulative_top_up": "5"})
    if who == "fish" and how == "POST" and key_of(web) in ("sk-fish-broke", "sk-fish-busy"):
        return web.give({"status": 402, "message": "Insufficient balance"}, 402) if key_of(web) == "sk-fish-broke" else web.give({"status": 429, "message": "Too many"}, 429)
    ids = [ID[who] % (n + 1) for n in range(len(NAMES))]
    kind = lambda i: NAMES[ids.index(i)].split()[0].lower() if i in ids else ""
    if how == "POST":
        voice = {"fish": lambda: b.get("reference_id"), "eleven": lambda: path.split("/")[3], "cartesia": lambda: b["voice"]["id"]}[who]()
        if who == "fish" and web.headers.get("model") == "s3-pro-free" and b.get("prosody", {}).get("speed", 1) != 1:
            return web.give({"status": 400, "message": "The free model has one speed"}, 400)
        if voice not in ids:
            return web.give({"status": 400, "message": "Reference not found"}, 400)
        return stream(web, b.get("text") or b.get("transcript"), kind(voice))
    if path == "/apikey/self":
        return web.give({"type": "classic", "scopes": ["tts:write", "models:read"]})
    want = (q.get("title") or q.get("search") or q.get("q") or [""])[0].lower()
    tag = (q.get("tag") or [""])[0]
    hits = [(i, n) for i, n in zip(ids, NAMES) if want in n.lower() and (not tag or tag in TAGS[n]) and (q.get("page_number") or ["1"])[0] == "1"]
    last = path.rsplit("/", 1)[1]
    if last in ids:
        n = NAMES[ids.index(last)]
        return web.give({"_id": last, "voice_id": last, "id": last, "title": n, "name": n, "tags": TAGS.get(n, [])})
    if last not in ("model", "voices"):
        return web.give({"message": "Not found"}, 404)
    web.give({"fish": {"total": len(hits), "items": [{"_id": i, "type": "tts", "state": "trained", "title": n, "tags": TAGS[n], "author": {"nickname": "someone"}} for i, n in hits]},
              "eleven": {"voices": [{"voice_id": i, "name": n, "labels": {"accent": "american", "gender": "female"}} for i, n in hits]},
              "cartesia": {"data": [{"id": i, "name": n, "tagline": "Made up", "description": ""} for i, n in hits], "has_more": False}}[who])
