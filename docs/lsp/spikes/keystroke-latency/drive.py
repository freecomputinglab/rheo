#!/usr/bin/env python3
"""Keystroke-latency driver: one tinymist child, one pinned main, N edits.

Copied from docs/lsp/spikes/dedicates/drive.py (framing, server-request
answering), which is left untouched. Extended with:

  * a pinned main that must already exist on disk (refuses otherwise), so
    the overlay-only recompile loop from tinymist-recompile-loop.md cannot
    run during a measurement;
  * --overlays DIR: every file under DIR is didOpen'ed at ROOT/<same rel>,
    which is how a page child gets its synthesized text and how a bundle
    child gets every page's synthesized text;
  * N simulated keystrokes on --edit, each a full-text didChange inserting
    one character after --anchor, timed to the next tinymist/compileStatus
    and the next publishDiagnostics;
  * initializationOptions: exportTarget html, compileStatus enable, and
    --package-path / --font-path passed through typstExtraArgs.

Output: one JSON summary line on stdout; per-keystroke lines in --log.
"""
import argparse
import datetime
import json
import os
import queue
import statistics
import subprocess
import threading
import time


def uri(path):
    return "file://" + path


class LspClient:
    def __init__(self, proc, traffic_fh, settings):
        self.proc = proc
        self.next_id = 1
        self.responses = {}
        self.notifications = queue.Queue()
        self.lock = threading.Lock()
        self.traffic_fh = traffic_fh
        self.settings = settings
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
            now = time.perf_counter()
            msg = json.loads(body.decode("utf-8"))
            if "id" in msg and ("result" in msg or "error" in msg) and "method" not in msg:
                with self.lock:
                    self.responses[msg["id"]] = msg
            elif "id" in msg and "method" in msg:
                result = None
                if msg["method"] == "workspace/configuration":
                    result = [self.settings for _ in msg["params"]["items"]]
                self._write({"jsonrpc": "2.0", "id": msg["id"], "result": result})
            else:
                self.notifications.put((now, msg))

    def _write(self, msg):
        body = json.dumps(msg).encode("utf-8")
        header = f"Content-Length: {len(body)}\r\n\r\n".encode("utf-8")
        self.proc.stdin.write(header + body)
        self.proc.stdin.flush()
        ts = datetime.datetime.now().isoformat(timespec="milliseconds")
        # Bodies are page-sized; log the method and size only.
        self.traffic_fh.write(f"{ts} SEND {msg.get('method', '<response>')} {len(body)}B\n")

    def request(self, method, params, timeout=60):
        msg_id = self.next_id
        self.next_id += 1
        self._write({"jsonrpc": "2.0", "id": msg_id, "method": method, "params": params})
        deadline = time.time() + timeout
        while time.time() < deadline:
            with self.lock:
                if msg_id in self.responses:
                    return self.responses.pop(msg_id)
            time.sleep(0.005)
        raise TimeoutError(f"no response to {method} (id={msg_id})")

    def notify(self, method, params):
        self._write({"jsonrpc": "2.0", "method": method, "params": params})

    def drain(self):
        """Discard pending notifications; return how many were compiles, so
        a recompile loop running while idle shows up in the log."""
        n = 0
        while True:
            try:
                _, msg = self.notifications.get_nowait()
            except queue.Empty:
                return n
            if msg.get("method") == "tinymist/compileStatus" and \
                    msg["params"].get("status") == "compiling":
                n += 1

    def wait_compiled(self, since, timeout, main_rel):
        """Time from `since` to the first terminal compileStatus for
        `main_rel`, its status, and the publishDiagnostics around it: tinymist
        sends one per URI just after the status, so collection runs 0.25s
        past it. Returns (status_s, status, first_diag_s or None, errors),
        errors being the latest severity-1 messages per URI."""
        first_diag = None
        per_uri = {}
        done = None
        deadline = time.time() + timeout
        statuses = []
        while time.time() < deadline:
            if done and time.perf_counter() - since > done[0] + 0.25:
                errors = [f"{os.path.basename(u)}: {m}" for u, ms in per_uri.items() for m in ms]
                return done[0], done[1], first_diag, errors
            try:
                t, msg = self.notifications.get(timeout=0.02)
            except queue.Empty:
                continue
            method = msg.get("method")
            if os.environ.get("DRIVE_DEBUG"):
                print(f"[{t - since:7.3f}] {method} {json.dumps(msg.get('params'))[:300]}", flush=True)
            if method == "textDocument/publishDiagnostics":
                if first_diag is None:
                    first_diag = t - since
                p = msg["params"]
                per_uri[p["uri"]] = [d["message"].split("\n")[0][:100]
                                     for d in p["diagnostics"] if d.get("severity") == 1]
            if method == "tinymist/compileStatus" and msg["params"].get("path") == main_rel:
                kind = msg["params"].get("status")
                statuses.append(kind)
                if kind in ("compileSuccess", "compileError") and not done:
                    done = (t - since, kind)
        raise TimeoutError(f"no terminal compileStatus; saw {statuses[:20]}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", required=True)
    ap.add_argument("--main", required=True, help="pinned main; must exist on disk")
    ap.add_argument("--overlays", help="dir of synthesized texts, opened at ROOT/<rel>")
    ap.add_argument("--edit", required=True, help="file the keystrokes go to")
    ap.add_argument("--anchor", required=True, help="insert each keystroke after this text")
    ap.add_argument("--n", type=int, default=20)
    ap.add_argument("--settle", type=float, default=0.3, help="idle seconds between keystrokes")
    ap.add_argument("--export-target", default="html")
    ap.add_argument("--features", default="html")
    ap.add_argument("--key", default="x", help="text each keystroke inserts")
    ap.add_argument("--touch-main", action="store_true",
                    help="after each edit, also change the main (a trailing comment): tinymist "
                         "skips a bundle recompile for most page edits otherwise")
    ap.add_argument("--input", action="append", default=[],
                    help="KEY=VALUE for sys.inputs (a project's rheo.toml [inputs])")
    ap.add_argument("--package-path")
    ap.add_argument("--font-path")
    ap.add_argument("--timeout", type=float, default=300)
    ap.add_argument("--label", required=True)
    ap.add_argument("--log", required=True)
    args = ap.parse_args()

    root = os.path.abspath(args.root)
    main_path = os.path.abspath(args.main)
    edit_path = os.path.abspath(args.edit)
    main_rel = "/" + os.path.relpath(main_path, root)
    if not os.path.isfile(main_path):
        raise SystemExit(f"pinned main {main_path} is not on disk; refusing (recompile loop)")

    texts = {}
    if args.overlays:
        for dirpath, _, files in os.walk(args.overlays):
            for f in files:
                src = os.path.join(dirpath, f)
                rel = os.path.relpath(src, args.overlays)
                texts[os.path.join(root, rel)] = open(src).read()
    edit_text = texts.get(edit_path) or open(edit_path).read()
    main_text = texts.get(main_path) or open(main_path).read()
    at = edit_text.find(args.anchor)
    if at < 0:
        raise SystemExit(f"anchor {args.anchor!r} not in {edit_path}")
    at += len(args.anchor)

    extra = [a for f in args.features.split(",") for a in ("--features", f)]
    for kv in args.input:
        extra += ["--input", kv]
    if args.package_path:
        extra += ["--package-path", args.package_path]
    settings = {
        "exportTarget": args.export_target,
        "compileStatus": "enable",
        "rootPath": root,
        "typstExtraArgs": extra,
        "fontPaths": [args.font_path] if args.font_path else [],
    }

    log = open(args.log, "w")
    log.write(f"=== {args.label} started {datetime.datetime.now().isoformat()} "
              f"main={main_path} edit={edit_path} overlays={len(texts)} ===\n")
    log.flush()
    proc = subprocess.Popen(["tinymist", "lsp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=open(os.environ["DRIVE_STDERR"], "w") if os.environ.get("DRIVE_STDERR")
                            else subprocess.DEVNULL, cwd=root, env=dict(os.environ))
    traffic = open(os.devnull, "w")
    client = LspClient(proc, traffic, settings)
    summary = {"label": args.label, "overlays": len(texts)}
    try:
        client.request("initialize", {
            "processId": os.getpid(), "rootUri": uri(root),
            "initializationOptions": settings,
            "capabilities": {
                "textDocument": {"publishDiagnostics": {"relatedInformation": True}},
                "workspace": {"executeCommand": {"dynamicRegistration": False},
                              "configuration": True},
            },
            "workspaceFolders": [{"uri": uri(root), "name": "keystroke"}],
        })
        client.notify("initialized", {})
        # Open every overlay BEFORE pinning. tinymist drops a shadow update
        # for a file outside the last compile's dependencies ("memory update:
        # changed false"), so an overlay opened after a failing raw-disk
        # compile is never seen. Opening first can let tinymist focus and
        # compile the main before pinMain, after which the pin compiles
        # nothing, so a trailing-comment change to the main forces one.
        t0 = time.perf_counter()
        for path in {**texts, edit_path: edit_text, main_path: main_text}:
            text = texts.get(path) or (edit_text if path == edit_path else main_text)
            client.notify("textDocument/didOpen", {"textDocument": {
                "uri": uri(path), "languageId": "typst", "version": 1, "text": text}})
        summary["open_ms"] = round((time.perf_counter() - t0) * 1e3, 1)
        client.request("workspace/executeCommand",
                       {"command": "tinymist.pinMain", "arguments": [main_path]})
        client.drain()
        t0 = time.perf_counter()
        client.notify("textDocument/didChange", {
            "textDocument": {"uri": uri(main_path), "version": 2},
            "contentChanges": [{"text": main_text + "// warm-up\n"}]})
        # Warm-up: every compile that change triggers, until 3s quiet.
        first, kind, _, errors = client.wait_compiled(t0, args.timeout, main_rel)
        for _ in range(20):  # a recompile loop never goes quiet
            try:
                first, kind, _, errors = client.wait_compiled(t0, 3, main_rel)
            except TimeoutError:
                break
        summary["first_compile_ms"] = round(first * 1e3, 1)
        summary["first_status"] = kind
        summary["first_errors"] = len(errors)
        log.write(f"first compile {first*1e3:.1f}ms {kind}; {len(errors)} errors\n")
        for e in sorted(set(errors))[:10]:
            log.write(f"  error {e}\n")
        time.sleep(args.settle)
        log.write(f"idle compiles after first: {client.drain()}\n")

        lat, diag_lat, kinds, idle = [], [], [], []
        text = edit_text
        for i in range(args.n):
            text = text[:at] + args.key + text[at:]
            t0 = time.perf_counter()
            client.notify("textDocument/didChange", {
                "textDocument": {"uri": uri(edit_path), "version": i + 10},
                "contentChanges": [{"text": text}]})
            if args.touch_main:
                client.notify("textDocument/didChange", {
                    "textDocument": {"uri": uri(main_path), "version": i + 10},
                    "contentChanges": [{"text": main_text + f"// keystroke {i}\n"}]})
            took, kind, diag, errors = client.wait_compiled(t0, args.timeout, main_rel)
            lat.append(took * 1e3)
            kinds.append(kind)
            if diag is not None:
                diag_lat.append(diag * 1e3)
            log.write(f"key {i:02d} status {took*1e3:8.1f}ms {kind} "
                      f"diag {'-' if diag is None else f'{diag*1e3:.1f}ms'} errors={len(errors)}\n")
            if i == 0:
                for e in sorted(set(errors))[:10]:
                    log.write(f"  error {e}\n")
            log.flush()
            time.sleep(args.settle)
            idle.append(client.drain())

        summary.update({
            "n": len(lat),
            "median_ms": round(statistics.median(lat), 1),
            "worst_ms": round(max(lat), 1),
            "best_ms": round(min(lat), 1),
            "diag_n": len(diag_lat),
            "diag_median_ms": round(statistics.median(diag_lat), 1) if diag_lat else None,
            "statuses": sorted(set(kinds)),
            "idle_compiles": sum(idle),
        })
    finally:
        try:
            client.request("shutdown", None, timeout=10)
            client.notify("exit", None)
        except Exception:
            pass
        time.sleep(0.2)
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except Exception:
            proc.kill()
        log.write(json.dumps(summary) + "\n")
        log.close()
    print(json.dumps(summary))


if __name__ == "__main__":
    main()
