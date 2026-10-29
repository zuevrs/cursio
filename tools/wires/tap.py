#!/usr/bin/env python3
"""A tap on an agent's standard streams: `tap.py LOGFILE COMMAND [ARG...]`.

It runs COMMAND with its standard input, output and error passed through unchanged and writes every line, both ways, to LOGFILE as one JSON
object a line: {"t": seconds since the start, "d": ">" (to the agent) | "<" (from the agent) | "!" (the agent's standard error), "line": text}.
The same shape as the one `acp_probe.py` keeps with CANARY_WIRE, so one scrub and one replay read both.

It is a tool for RECORDING and the product never runs it (`fix128_recorded_wires`, 2026-10-29): the harness of the person who records puts it in front of
the agent's command (`LIVE_TAP=FOLDER`), so a REAL turn is written down as the engine saw it, with no change to the product.
The log is RAW: home paths, an account name, a model's name may be in it, so it stays outside the repository until `scrub.py` has been over it
and `src/acp/tests/wires_guard.rs` is content with the result (`src/acp/tests/wires/README.md` says how).
"""
import json
import os
import signal
import subprocess
import sys
import threading
import time


def main():
    if len(sys.argv) < 3:
        sys.stderr.write("usage: tap.py LOGFILE COMMAND [ARG...]\n")
        return 2
    log_path, command = sys.argv[1], sys.argv[2:]
    os.makedirs(os.path.dirname(os.path.abspath(log_path)), exist_ok=True)
    log = open(log_path, "a", encoding="utf-8")
    lock = threading.Lock()
    t0 = time.time()

    def note(direction, data):
        text = data.decode("utf-8", "replace").rstrip("\n")
        with lock:
            log.write(json.dumps({"t": round(time.time() - t0, 3), "d": direction, "line": text}, ensure_ascii=False) + "\n")
            log.flush()

    child = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, bufsize=0)

    def forward(signum, _frame):
        try:
            child.send_signal(signum)
        except OSError:
            pass

    for signum in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        signal.signal(signum, forward)

    def feed():
        try:
            for line in iter(sys.stdin.buffer.readline, b""):
                note(">", line)
                child.stdin.write(line)
                child.stdin.flush()
        except (OSError, ValueError):
            pass
        try:
            child.stdin.close()
        except OSError:
            pass

    def drain(stream, sink, direction):
        try:
            for line in iter(stream.readline, b""):
                note(direction, line)
                sink.write(line)
                sink.flush()
        except (OSError, ValueError):
            pass

    threads = [
        threading.Thread(target=feed, daemon=True),
        threading.Thread(target=drain, args=(child.stdout, sys.stdout.buffer, "<"), daemon=True),
        threading.Thread(target=drain, args=(child.stderr, sys.stderr.buffer, "!"), daemon=True),
    ]
    for thread in threads:
        thread.start()
    code = child.wait()
    for thread in threads[1:]:
        thread.join(timeout=2)
    with lock:
        log.write(json.dumps({"t": round(time.time() - t0, 3), "d": "x", "line": "exit %s" % code}) + "\n")
        log.flush()
    return code if code >= 0 else 128 - code


if __name__ == "__main__":
    sys.exit(main())
