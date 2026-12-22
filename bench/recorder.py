"""Runs in the container beside Claude Code: takes its telemetry, samples the
container's load once a second, and saves the log of each `forum` call (see
base/forumlog.c). Writes plain files under the given folder."""

import gzip
import json
import signal
import struct
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

out = Path(sys.argv[1])
lock = threading.Lock()


class Collector(BaseHTTPRequestHandler):
    def do_POST(self):
        if "chunked" in self.headers.get("Transfer-Encoding", ""):
            body = b""
            while size := int(self.rfile.readline().split(b";")[0], 16):
                body += self.rfile.read(size)
                self.rfile.readline()
            self.rfile.readline()
        else:
            body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
        if self.headers.get("Content-Encoding") == "gzip":
            body = gzip.decompress(body)
        name = self.path.rsplit("/", 1)[-1]  # traces, metrics, logs
        with lock, open(out / "otel" / f"{name}.jsonl", "ab") as f:
            f.write(body.replace(b"\n", b" ") + b"\n")
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", "2")
        self.end_headers()
        self.wfile.write(b"{}")

    def log_message(self, *args):
        pass


def read(path):
    try:
        return Path(path).read_text()
    except OSError:
        return None


CALLS = Path("/dev/shm/bench-calls")
copied = {}


def save_calls():
    """The logs are in memory, 16 MB each and mostly empty: save the used part."""
    for f in CALLS.iterdir():
        with open(f, "rb") as log:
            head = log.read(16)
            used = struct.unpack("=Q", head[8:])[0] if len(head) == 16 else 0
            if copied.get(f.name) != used:
                log.seek(0)
                (out / "usage" / "calls" / f.name).write_bytes(log.read(used))
                copied[f.name] = used


def stop(*_):
    raise SystemExit


def sample():
    while True:
        with lock:
            save_calls()
        cg = "/sys/fs/cgroup/"
        cpu = read(cg + "cpu.stat")
        mem = read(cg + "memory.current")
        row = {
            "time": time.time(),
            "cpu_usec": int(cpu.split()[1]) if cpu else None,
            "memory": int(mem) if mem else None,
            "io": read(cg + "io.stat"),
            "net": read("/proc/net/dev"),
            "host_load": read("/proc/loadavg"),
        }
        with open(out / "load.jsonl", "a") as f:
            f.write(json.dumps(row) + "\n")
        time.sleep(1)


(out / "usage" / "calls").mkdir(parents=True, exist_ok=True)
CALLS.mkdir(exist_ok=True)  # from here on each call of `forum` is logged
signal.signal(signal.SIGTERM, stop)
threading.Thread(target=sample, daemon=True).start()
try:
    ThreadingHTTPServer(("127.0.0.1", 4318), Collector).serve_forever()
finally:
    with lock:
        save_calls()
    print("calls saved", flush=True)
