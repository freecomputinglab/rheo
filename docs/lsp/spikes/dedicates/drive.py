#!/usr/bin/env python3
"""Spike driver: can one tinymist process hold two addressable entrypoints?

Copied from docs/lsp/spikes/drive.py (left untouched) and extended. The
LspClient framing class is unchanged; main() is replaced by scenarios.

Fixture (fixture/, every file real on disk, so the overlay-only recompile
loop from tinymist-recompile-loop.md cannot trigger):

    bundle.typ   #include "ch-a.typ" / #include "ch-b.typ"   (bundle root)
    ch-a.typ     heading <ch-a-sec>, then `See @ch-b-sec.`    (a vertebra)
    ch-b.typ     heading <ch-b-sec>, then `Back to @ch-a-sec.`

The probe is textDocument/definition on `@ch-b-sec` in ch-a.typ. The label
only exists when ch-b.typ is in the same compile, so the answer says which
entrypoint served the query: a Location in ch-b.typ means the bundle, null
means ch-a.typ alone. Diagnostics say the same for the primary compile:
`label <ch-b-sec> does not exist` on ch-a.typ means ch-a.typ was the entry.

Scenarios (one fresh tinymist process each):

    pin-bundle      pinMain bundle.typ
    pin-page        pinMain ch-a.typ
    unpinned        no pin; didOpen ch-a.typ only (implicit focus)
    lock-unpinned   projectResolution=lockDatabase, lock routes ch-a -> bundle
    lock-pin-page   as lock-unpinned, then pinMain ch-a.typ
    lock-two        lock holds bundle.typ AND bundle2.typ, both covering ch-a.typ
    lock-late       lockDatabase; lock written only AFTER the first query
    lock-split      lock routes ch-a -> bundle, but the primary is manually
                    focused (tinymist.focusMain) on other.typ, which no lock
                    document covers, so didOpen ch-a.typ cannot refocus it

Lock scenarios build tinymist.lock with tinymist's own CLI
(`tinymist compile --save-lock`), which also writes the per-document
path-material.json the route table is built from. Both live under
XDG_CACHE_HOME, which this driver points at a throwaway temp dir so the
machine's real ~/.cache is never touched. tinymist.lock is deleted after
each run.

Usage:  python3 drive.py <scenario>      (or `all`)
"""
import datetime
import json
import os
import queue
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time

SPIKE_DIR = os.path.dirname(os.path.abspath(__file__))
FIX = os.path.join(SPIKE_DIR, "fixture")
BUNDLE = os.path.join(FIX, "bundle.typ")
BUNDLE2 = os.path.join(FIX, "bundle2.typ")
OTHER = os.path.join(FIX, "other.typ")
CH_A = os.path.join(FIX, "ch-a.typ")
LOCK = os.path.join(FIX, "tinymist.lock")
# `See @ch-b-sec.` is line 2 of ch-a.typ; character 6 is inside the label.
PROBE = {"line": 2, "character": 6}


def uri(path):
    return "file://" + path


class LspClient:
    def __init__(self, proc, traffic_fh):
        self.proc = proc
        self.next_id = 1
        self.responses = {}
        self.notifications = queue.Queue()
        self.lock = threading.Lock()
        self.traffic_fh = traffic_fh
        self.reader = threading.Thread(target=self._read_loop, daemon=True)
        self.reader.start()

    def _read_loop(self):
        stdout = self.proc.stdout
        while True:
            header = b""
            while not header.endswith(b"\r\n\r\n"):
                chunk = stdout.read(1)
                if not chunk:
                    return
                header += chunk
            length = None
            for line in header.split(b"\r\n"):
                if line.lower().startswith(b"content-length:"):
                    length = int(line.split(b":")[1].strip())
            if length is None:
                continue
            body = b""
            while len(body) < length:
                chunk = stdout.read(length - len(body))
                if not chunk:
                    return
                body += chunk
            msg = json.loads(body.decode("utf-8"))
            if "id" in msg and ("result" in msg or "error" in msg) and "method" not in msg:
                with self.lock:
                    self.responses[msg["id"]] = msg
            elif "id" in msg and "method" in msg:
                # Server->client request (e.g. workspace/configuration): answer null.
                self._write({"jsonrpc": "2.0", "id": msg["id"], "result": None})
            else:
                self.notifications.put(msg)

    def _write(self, msg):
        body = json.dumps(msg).encode("utf-8")
        header = f"Content-Length: {len(body)}\r\n\r\n".encode("utf-8")
        self.proc.stdin.write(header + body)
        self.proc.stdin.flush()
        ts = datetime.datetime.now().isoformat(timespec="milliseconds")
        self.traffic_fh.write(f"{ts} SEND {msg.get('method', '<response>')} {json.dumps(msg)}\n")
        self.traffic_fh.flush()

    def request(self, method, params):
        msg_id = self.next_id
        self.next_id += 1
        self._write({"jsonrpc": "2.0", "id": msg_id, "method": method, "params": params})
        deadline = time.time() + 20
        while time.time() < deadline:
            with self.lock:
                if msg_id in self.responses:
                    return self.responses.pop(msg_id)
            time.sleep(0.02)
        raise TimeoutError(f"no response to {method} (id={msg_id})")

    def notify(self, method, params):
        self._write({"jsonrpc": "2.0", "method": method, "params": params})

    def did_open(self, path, text, language_id="typst", version=1):
        self.notify(
            "textDocument/didOpen",
            {"textDocument": {"uri": uri(path), "languageId": language_id, "version": version, "text": text}},
        )

    def drain_notifications(self, seconds):
        collected = []
        deadline = time.time() + seconds
        while time.time() < deadline:
            try:
                collected.append(self.notifications.get(timeout=0.2))
            except queue.Empty:
                continue
        return collected


def save_lock(entry, env):
    out = os.path.join(env["XDG_CACHE_HOME"], os.path.basename(entry) + ".pdf")
    r = subprocess.run(
        ["tinymist", "compile", "--save-lock", os.path.basename(entry), out],
        cwd=FIX, env=env, capture_output=True, text=True,
    )
    print(f"[cli] tinymist compile --save-lock {os.path.basename(entry)} -> exit {r.returncode}")


def show_lock():
    if not os.path.exists(LOCK):
        print("[lock] (no tinymist.lock)")
        return
    keep = [l for l in open(LOCK) if l.startswith(("[[", "id ", "main ", "priority "))]
    print("[lock] " + " | ".join(l.strip() for l in keep))


def stamp():
    return datetime.datetime.now(datetime.timezone.utc).strftime("%H:%M:%S.%f")[:-3]


def definition(client, label):
    res = client.request(
        "textDocument/definition",
        {"textDocument": {"uri": uri(CH_A)}, "position": PROBE},
    ).get("result")
    if not res:
        print(f"[{stamp()}] [{label}] definition(@ch-b-sec in ch-a.typ) -> null")
        return
    locs = res if isinstance(res, list) else [res]
    for loc in locs:
        u = loc.get("uri") or loc.get("targetUri")
        r = loc.get("range") or loc.get("targetSelectionRange")
        print(f"[{stamp()}] [{label}] definition(@ch-b-sec in ch-a.typ) -> {os.path.basename(u)} line {r['start']['line']}")


def summarize_diags(notes):
    last = {}
    for m in notes:
        if m.get("method") == "textDocument/publishDiagnostics":
            p = m["params"]
            last[os.path.basename(p["uri"])] = [d["message"] for d in p["diagnostics"]]
    n = sum(1 for m in notes if m.get("method") == "textDocument/publishDiagnostics")
    print(f"[diag] {n} publishDiagnostics; last per file: {json.dumps(last)}")


STDERR_KEEP = re.compile(
    r"task of the primary is changing|resolved task with state|loaded routes at|loaded lock at"
    r"|file pinned|file focused"
)


def run(scenario):
    print(f"\n===== scenario: {scenario} =====")
    lock_mode = scenario.startswith("lock")
    cache = tempfile.mkdtemp(prefix="tinymist-xdg-")
    env = dict(os.environ, XDG_CACHE_HOME=cache, RUST_LOG="info")
    if os.path.exists(LOCK):
        os.remove(LOCK)
    if lock_mode and scenario != "lock-late":
        save_lock(BUNDLE, env)
        if scenario == "lock-two":
            save_lock(BUNDLE2, env)
        show_lock()

    init_opts = {"projectResolution": "lockDatabase"} if lock_mode else {}
    traffic = open(os.path.join(SPIKE_DIR, "logs", f"{scenario}.traffic.log"), "w")
    proc = subprocess.Popen(
        ["tinymist", "lsp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        stderr=subprocess.PIPE, cwd=FIX, env=env,
    )
    client = LspClient(proc, traffic)
    try:
        init = client.request("initialize", {
            "processId": os.getpid(), "rootUri": uri(FIX),
            "initializationOptions": init_opts,
            "capabilities": {
                "textDocument": {"publishDiagnostics": {"relatedInformation": True}},
                "workspace": {"executeCommand": {"dynamicRegistration": False}},
            },
            "workspaceFolders": [{"uri": uri(FIX), "name": "dedicates"}],
        })
        cmds = init["result"]["capabilities"]["executeCommandProvider"]["commands"]
        print(f"[init] {len(cmds)} commands; doStartPreview advertised: {'tinymist.doStartPreview' in cmds}")
        client.notify("initialized", {})
        if scenario == "lock-split":
            client.did_open(OTHER, open(OTHER).read())
            r = client.request("workspace/executeCommand",
                               {"command": "tinymist.focusMain", "arguments": [OTHER]})
            print(f"[focus] focusMain other.typ -> {json.dumps(r.get('result', r.get('error')))}")
            time.sleep(1.0)
        client.did_open(CH_A, open(CH_A).read())

        pin = {"pin-bundle": BUNDLE, "pin-page": CH_A, "lock-pin-page": CH_A}.get(scenario)
        if pin:
            r = client.request("workspace/executeCommand",
                               {"command": "tinymist.pinMain", "arguments": [pin]})
            print(f"[pin] pinMain {os.path.basename(pin)} -> {json.dumps(r.get('result', r.get('error')))}")

        time.sleep(1.5)
        definition(client, "q1")
        if scenario == "lock-late":
            save_lock(BUNDLE, env)
            show_lock()
            time.sleep(1.0)
            definition(client, "q2 after lock written")
        summarize_diags(client.drain_notifications(2))
    finally:
        try:
            client.request("shutdown", None)
            client.notify("exit", None)
        except Exception:
            pass
        time.sleep(0.3)
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except Exception:
            proc.kill()
        err = proc.stderr.read().decode("utf-8", errors="replace")
        for line in err.splitlines():
            if STDERR_KEEP.search(line) and not line.endswith(", {}"):
                line = re.sub(r"^\[?(\d{4}-\d\d-\d\dT)?([\d:.]{12})\S*\s*", r"\2 ", line).replace(FIX, "<fix>")
                print("[stderr] " + line[:300])
        traffic.close()
        shutil.rmtree(cache, ignore_errors=True)
        if os.path.exists(LOCK):
            os.remove(LOCK)


SCENARIOS = ["pin-bundle", "pin-page", "unpinned", "lock-unpinned", "lock-pin-page", "lock-two", "lock-late", "lock-split"]

if __name__ == "__main__":
    os.makedirs(os.path.join(SPIKE_DIR, "logs"), exist_ok=True)
    arg = sys.argv[1] if len(sys.argv) > 1 else "all"
    for s in SCENARIOS if arg == "all" else [arg]:
        run(s)
