"""Start an isolated Chrome profile, inject the nfplay Netflix cookies over CDP,
open a /watch URL and report the playing video's resolution.

Usage: python3 tools/chrome_netflix.py <profile-dir> <watch-url> [port]
The Chrome process keeps running; stop it with: pkill -f <profile-dir>
Cookie values are read from ~/.config/nfplay/cookies.json and never printed.
"""
import json, os, subprocess, sys, time, urllib.request
import websocket

prof, url = sys.argv[1], sys.argv[2]
port = int(sys.argv[3]) if len(sys.argv) > 3 else 9333
cookies = json.load(open(os.path.expanduser("~/.config/nfplay/cookies.json")))

subprocess.Popen(
    ["google-chrome-stable", f"--user-data-dir={prof}", f"--remote-debugging-port={port}",
     "--no-first-run", "--no-default-browser-check", "--autoplay-policy=no-user-gesture-required",
     "--window-size=1920,1080", "about:blank"],
    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

for _ in range(60):
    try:
        tabs = json.load(urllib.request.urlopen(f"http://127.0.0.1:{port}/json"))
        page = next(t for t in tabs if t.get("type") == "page")
        break
    except Exception:
        time.sleep(0.5)
else:
    sys.exit("chrome devtools not reachable")

ws = websocket.create_connection(page["webSocketDebuggerUrl"], suppress_origin=True)
seq = 0
def cdp(method, **params):
    global seq
    seq += 1
    ws.send(json.dumps({"id": seq, "method": method, "params": params}))
    while True:
        m = json.loads(ws.recv())
        if m.get("id") == seq:
            return m.get("result", m.get("error"))

cdp("Network.enable")
for name, value in cookies.items():
    cdp("Network.setCookie", name=name, value=value, domain=".netflix.com", path="/",
        secure=True, httpOnly=True)
cdp("Page.navigate", url=url)

js = """(() => { const v = document.querySelector('video');
  return v ? JSON.stringify({w: v.videoWidth, h: v.videoHeight, t: v.currentTime, paused: v.paused, muted: v.muted}) : 'no video'; })()"""
for _ in range(90):
    time.sleep(1)
    r = cdp("Runtime.evaluate", expression=js, returnByValue=True)
    val = r.get("result", {}).get("value") if isinstance(r, dict) else None
    if val and val != "no video":
        st = json.loads(val)
        if st["t"] > 2:
            print("playing:", val, flush=True)
            break
else:
    print("not playing after 90 s; last:", val, flush=True)
    sys.exit(1)

# Report resolution periodically (Netflix ABR ramps up over time).
for _ in range(int(os.environ.get("REPORT_SECS", "0")) // 10):
    time.sleep(10)
    r = cdp("Runtime.evaluate", expression=js, returnByValue=True)
    print("status:", r.get("result", {}).get("value"), flush=True)
