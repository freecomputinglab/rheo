#!/usr/bin/env python3
"""Spike driver: follow-up to spikes/overlay-main/drive.py, isolating why
pinning an overlay-only main put tinymist into a continuous recompile loop.

This is its own copy (spikes/overlay-main/ is left untouched), extended with
two independent axes so each can be toggled without touching the other:

    --disk-main   write main.typ to disk before didOpen'ing it (default:
                   main.typ is never written, exactly like the original spike)
    --clean       use include files with no error in them (default: each
                   include has one deliberate `#undefined_variable_in_*`)

Every outbound LSP message the driver itself sends is appended to
`traffic.log` in this directory (one line per send, with a timestamp), so a
run's own behaviour during the 10s collection window can be inspected
afterward without guessing at it.

Usage:
    python3 drive.py                          # overlay-only main, erroring includes (repro)
    python3 drive.py --disk-main              # disk-backed main, erroring includes
    python3 drive.py --clean                  # overlay-only main, clean includes
    python3 drive.py --disk-main --clean      # disk-backed main, clean includes

LSP framing is `Content-Length: <n>\\r\\n\\r\\n<json>`.
"""
import json
import subprocess
import sys
import threading
import time
import queue
import os
import datetime

SPIKE_DIR = os.path.dirname(os.path.abspath(__file__))
MAIN_PATH = os.path.join(SPIKE_DIR, "main.typ")
A_PATH = os.path.join(SPIKE_DIR, "a.typ")
B_PATH = os.path.join(SPIKE_DIR, "b.typ")
TRAFFIC_LOG = os.path.join(SPIKE_DIR, "traffic.log")

MAIN_CONTENT = '#include "a.typ"\n#include "b.typ"\n'

A_CONTENT_ERROR = (
    "// a.typ: real on-disk file, deliberately references an undefined variable\n"
    "// on the line below (line 3).\n"
    "= Section A\n"
    "#undefined_variable_in_a\n"
)
B_CONTENT_ERROR = (
    "// b.typ: real on-disk file, deliberately references an undefined variable\n"
    "// on the line below (line 3).\n"
    "= Section B\n"
    "#undefined_variable_in_b\n"
)
A_CONTENT_CLEAN = (
    "// a.typ: real on-disk file, no errors.\n"
    "// on the line below (line 3).\n"
    "= Section A\n"
    "Some clean prose in a.\n"
)
B_CONTENT_CLEAN = (
    "// b.typ: real on-disk file, no errors.\n"
    "// on the line below (line 3).\n"
    "= Section B\n"
    "Some clean prose in b.\n"
)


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
            {
                "textDocument": {
                    "uri": uri(path),
                    "languageId": language_id,
                    "version": version,
                    "text": text,
                }
            },
        )

    def drain_notifications(self, seconds):
        collected = []
        deadline = time.time() + seconds
        while time.time() < deadline:
            try:
                msg = self.notifications.get(timeout=0.2)
                collected.append(msg)
            except queue.Empty:
                continue
        return collected


def main():
    disk_main = "--disk-main" in sys.argv
    clean = "--clean" in sys.argv

    a_content = A_CONTENT_CLEAN if clean else A_CONTENT_ERROR
    b_content = B_CONTENT_CLEAN if clean else B_CONTENT_ERROR
    with open(A_PATH, "w") as f:
        f.write(a_content)
    with open(B_PATH, "w") as f:
        f.write(b_content)

    if disk_main:
        with open(MAIN_PATH, "w") as f:
            f.write(MAIN_CONTENT)
    else:
        # Mirror the original spike: main.typ must NOT exist on disk.
        if os.path.exists(MAIN_PATH):
            os.remove(MAIN_PATH)

    with open(TRAFFIC_LOG, "w") as traffic_fh:
        traffic_fh.write(
            f"=== run: disk_main={disk_main} clean={clean} started {datetime.datetime.now().isoformat()} ===\n"
        )

        proc = subprocess.Popen(
            ["tinymist", "lsp"],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            cwd=SPIKE_DIR,
        )
        client = LspClient(proc, traffic_fh)

        try:
            init_result = client.request(
                "initialize",
                {
                    "processId": os.getpid(),
                    "rootUri": uri(SPIKE_DIR),
                    "capabilities": {
                        "textDocument": {
                            "publishDiagnostics": {"relatedInformation": True},
                            "synchronization": {"didSave": True},
                        },
                        "workspace": {"executeCommand": {"dynamicRegistration": False}},
                    },
                    "workspaceFolders": [{"uri": uri(SPIKE_DIR), "name": "recompile-loop"}],
                },
            )
            print("=== initialize result (capabilities.executeCommandProvider) ===")
            caps = init_result.get("result", {}).get("capabilities", {})
            print(json.dumps(caps.get("executeCommandProvider"), indent=2))

            client.notify("initialized", {})

            print(
                f"\n=== didOpen main.typ (disk_main={disk_main}, path={MAIN_PATH}) ==="
            )
            client.did_open(MAIN_PATH, MAIN_CONTENT)

            print(f"\n=== workspace/executeCommand tinymist.pinMain [{MAIN_PATH}] ===")
            pin_result = client.request(
                "workspace/executeCommand",
                {"command": "tinymist.pinMain", "arguments": [MAIN_PATH]},
            )
            print(json.dumps(pin_result, indent=2))

            print("\n=== collecting notifications for 10s ===")
            notifications = client.drain_notifications(10)
            diag_count = 0
            other_count = 0
            for msg in notifications:
                method = msg.get("method")
                if method == "textDocument/publishDiagnostics":
                    diag_count += 1
                else:
                    other_count += 1
                    print(f"--- notification: {method} ---")

            print(f"\n=== RESULT disk_main={disk_main} clean={clean} ===")
            print(f"publishDiagnostics count over 10s window: {diag_count}")
            print(f"other notification count over 10s window: {other_count}")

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
            stderr_full = proc.stderr.read().decode("utf-8", errors="replace") if proc.stderr else ""
            if stderr_full.strip():
                full_path = os.path.join(SPIKE_DIR, "stderr_full.log")
                with open(full_path, "w") as f:
                    f.write(stderr_full)
                print(f"\n=== tinymist stderr: full capture written to {full_path} ({len(stderr_full)} bytes) ===")
                print("\n=== tinymist stderr (tail) ===")
                print(stderr_full[-6000:])


if __name__ == "__main__":
    main()
