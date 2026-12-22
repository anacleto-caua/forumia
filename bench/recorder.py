"""Runs in the container beside Claude Code: takes its telemetry and samples
the container's load once a second. Writes plain files under the given folder."""

import gzip
import json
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


def sample():
    while True:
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


threading.Thread(target=sample, daemon=True).start()
ThreadingHTTPServer(("127.0.0.1", 4318), Collector).serve_forever()
