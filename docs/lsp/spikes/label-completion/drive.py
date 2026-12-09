#!/usr/bin/env python3
"""Label-completion probe. Usage: drive.py <project_root> <main.typ> <file> <logname> [--pos L:C ...] [--find 'text' ...] [--wait S]
Framing/reader loop adapted from ../dedicates/drive.py. Pins <main> via tinymist.pinMain,
opens <file> from disk, waits for diagnostics, then requests completion/definition."""
import json, os, queue, subprocess, sys, threading, time, argparse

def uri(p): return "file://" + p

class C:
    def __init__(s, proc, log):
        s.p, s.id, s.resp, s.notes, s.lk, s.log = proc, 1, {}, queue.Queue(), threading.Lock(), log
        threading.Thread(target=s.rd, daemon=True).start()
    def rd(s):
        o = s.p.stdout
        while True:
            h = b""
            while not h.endswith(b"\r\n\r\n"):
                c = o.read(1)
                if not c: return
                h += c
            n = int([l for l in h.split(b"\r\n") if l.lower().startswith(b"content-length")][0].split(b":")[1])
            b = b""
            while len(b) < n:
                c = o.read(n - len(b))
                if not c: return
                b += c
            m = json.loads(b)
            if "id" in m and "method" not in m:
                with s.lk: s.resp[m["id"]] = m
            elif "id" in m: s.w({"jsonrpc": "2.0", "id": m["id"], "result": None})
            else: s.notes.put(m)
    def w(s, m):
        b = json.dumps(m).encode()
        s.p.stdin.write(b"Content-Length: %d\r\n\r\n" % len(b) + b); s.p.stdin.flush()
    def req(s, meth, par, to=120):
        i = s.id; s.id += 1
        s.w({"jsonrpc": "2.0", "id": i, "method": meth, "params": par})
        t = time.time() + to
        while time.time() < t:
            with s.lk:
                if i in s.resp: return s.resp.pop(i)
            time.sleep(0.02)
        return {"error": "timeout"}
    def note(s, meth, par): s.w({"jsonrpc": "2.0", "method": meth, "params": par})
    def drain(s, secs):
        out = []; t = time.time() + secs
        while time.time() < t:
            try: out.append(s.notes.get(timeout=0.2))
            except queue.Empty: pass
        return out

ap = argparse.ArgumentParser()
ap.add_argument("root"); ap.add_argument("main"); ap.add_argument("file"); ap.add_argument("log")
ap.add_argument("--probe", action="append", default=[], help="didChange: append this text to the valid file, then complete at its end (compile of the edited text may fail; tinymist keeps the last good document)")
ap.add_argument("--def", dest="defs", action="append", default=[], help="definition at the middle of this text")
ap.add_argument("--trigger", action="store_true", help="send triggerKind 2 with the typed @ or <")
ap.add_argument("--settle", type=float, default=2)
ap.add_argument("--nopin", action="store_true")
ap.add_argument("--wait", type=float, default=8)
ap.add_argument("--max-items", type=int, default=40)
a = ap.parse_args()
env = dict(os.environ)
proc = subprocess.Popen(["tinymist", "lsp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=env)
log = open(a.log, "w")
def P(*x):
    print(*x, file=log); log.flush()
c = C(proc, log)
r = c.req("initialize", {"processId": os.getpid(), "rootUri": uri(a.root), "capabilities": {"textDocument": {"completion": {"completionItem": {"snippetSupport": False}}}}, "workspaceFolders": [{"uri": uri(a.root), "name": "w"}]})
P("# tinymist initialize ok:", "result" in r)
c.note("initialized", {})
text = open(a.file).read()
c.note("textDocument/didOpen", {"textDocument": {"uri": uri(a.file), "languageId": "typst", "version": 1, "text": text}})
pr = {} if a.nopin else c.req("workspace/executeCommand", {"command": "tinymist.pinMain", "arguments": [a.main]})
P("# pinMain ->", json.dumps(pr.get("result", pr.get("error"))))
notes = c.drain(a.wait)
diags = {}
for m in notes:
    if m.get("method") == "textDocument/publishDiagnostics":
        diags[os.path.basename(m["params"]["uri"])] = [d["message"][:160] for d in m["params"]["diagnostics"]]
P("# diagnostics (last per file):", json.dumps(diags, indent=1)[:3000])
def pos(find, off):
    i = text.index(find) + off
    l = text.count("\n", 0, i); ch = i - (text.rfind("\n", 0, i) + 1)
    return {"line": l, "character": ch}
ver = 1
for f in a.probe:
    ver += 1
    edited = text + "\n\n" + f
    c.note("textDocument/didChange", {"textDocument": {"uri": uri(a.file), "version": ver}, "contentChanges": [{"text": edited}]})
    time.sleep(a.settle)
    i = len(edited)
    p = {"line": edited.count("\n"), "character": len(edited) - edited.rfind("\n") - 1}
    res = c.req("textDocument/completion", {"textDocument": {"uri": uri(a.file)}, "position": p, "context": ({"triggerKind": 2, "triggerCharacter": f[-1]} if a.trigger and f[-1] in "@<" else {"triggerKind": 1})})
    r = res.get("result")
    items = r.get("items", []) if isinstance(r, dict) else (r or [])
    P(f"\n## completion after {f!r} at {p}: {len(items)} items; error={res.get('error')}")
    P("kinds:", json.dumps({str(k): sum(1 for i in items if i.get("kind") == k) for k in {i.get("kind") for i in items}}))
    for i in items[:a.max_items]:
        i = dict(i); i["detail"] = (i.get("detail") or "")[:100]; i.pop("documentation", None); P(json.dumps(i))
c.note("textDocument/didChange", {"textDocument": {"uri": uri(a.file), "version": ver + 1}, "contentChanges": [{"text": text}]})
time.sleep(a.settle)
for d in a.defs:
    p = pos(d, len(d) // 2)
    res = c.req("textDocument/definition", {"textDocument": {"uri": uri(a.file)}, "position": p})
    P(f"\n## definition at {d!r} {p}: {[(os.path.basename(x.get("targetUri", "")), x.get("targetSelectionRange", {}).get("start")) for x in (res.get("result") or [])]} error={res.get('error')}")
proc.kill()
