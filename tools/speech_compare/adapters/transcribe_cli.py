#!/usr/bin/env python3
"""The local engine, driven through its own upstream command line in batch mode.

    transcribe_cli.py probe --lang ru --cli PATH --model PATH
    transcribe_cli.py run --lang ru --list FILE --cli PATH --model PATH [--backend auto|cpu|metal] [--threads N]

The command line is the one that the engine's own source builds (`pins.json` says which commit and how). It
loads the model once, transcribes every file of the list in order and prints one JSON line per file. The
adapter turns that into the protocol of `measure.py` and times each file from the outside: from the line
before it to its own line. It never downloads anything: a missing program or a model of another size is
reported as unavailable.
"""

import argparse
import json
import os
import subprocess
import sys
import time

import _pinned
from _pinned import pins


def emit(item):
    sys.stdout.write(json.dumps(item, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def verdict(args):
    """`(available, reason, details, gap)`: whether the program, the model and the language are all there.

    `gap` is the short code of what is missing (`measure.py` lists the codes) and None when nothing is."""
    details = {"backend": args.backend}
    missing = _pinned.language_gap(args.lang)
    if missing:
        return False, missing[0], details, missing[1]
    if not args.cli or not os.path.isfile(args.cli) or not os.access(args.cli, os.X_OK):
        return False, "the engine's command line is not built here (see the build recipe in pins.json)", details, "engine_missing"
    details["cli_bytes"] = os.path.getsize(args.cli)
    details["cli_sha256"] = _pinned.sha256(args.cli)
    missing = _pinned.model_gap(args.model, args.expect_size, details)
    if missing:
        return False, missing[0], details, missing[1]
    return True, "program and model are present", details, None


def probe(args):
    available, reason, details, gap = verdict(args)
    record = {"type": "probe", "engine": "transcribe.cpp+parakeet-v3", "available": available, "reason": reason, "details": details}
    if gap:
        record["gap"] = gap
    emit(record)
    return 0


def run(args):
    available, reason, details, _gap = verdict(args)
    if not available:
        emit({"type": "unavailable", "reason": reason})
        return 0
    command = [args.cli, "-q", "--batch", args.list, "--batch-jsonl", "-m", args.model, "-l", args.lang, "--backend", args.backend]
    if args.threads:
        command += ["--threads", str(args.threads)]
    proc = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE)
    index = 0
    mark = time.monotonic()
    ready = False
    for raw in iter(proc.stdout.readline, b""):
        now = time.monotonic()
        try:
            item = json.loads(raw.decode("utf-8", "replace"))
        except ValueError:
            continue
        if not isinstance(item, dict):
            continue
        if item.get("type") == "batch_header":
            ready = True
            mark = now
            commit = pins()["engine"]["commit"][:7]
            emit(
                {
                    "type": "header",
                    "engine": "transcribe.cpp %s + parakeet-tdt-0.6b-v3 %s (%s)" % (commit, pins()["model"]["quant"], args.backend),
                    "version": commit,
                    "provenance": "native",
                    "load_ms": item.get("load_ms"),
                    "details": details,
                }
            )
        elif "file" in item and ready:
            engine_ms = sum(item.get(key) or 0.0 for key in ("mel_ms", "encode_ms", "decode_ms"))
            error = item.get("error")
            sample = {
                "type": "sample",
                "index": index,
                "status": "error" if error else "ok",
                "text": "" if error else (item.get("text") or "").strip(),
                "first_partial_ms": None,
                "final_ms": round(1000.0 * (now - mark), 1),
                "engine_ms": round(engine_ms, 1),
                "partials": 0,
            }
            if error:
                sample["error"] = error
            emit(sample)
            index += 1
            mark = now
    proc.wait()
    if not ready:
        emit({"type": "unavailable", "reason": "the engine did not get ready (exit %s)" % proc.returncode})
    return 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["probe", "run"])
    parser.add_argument("--lang", required=True)
    parser.add_argument("--list")
    parser.add_argument("--cli")
    parser.add_argument("--model")
    parser.add_argument("--backend", default="auto", choices=["auto", "cpu", "cpu_accel", "metal", "vulkan", "cuda"])
    parser.add_argument("--threads", type=int)
    parser.add_argument("--expect-size", type=int, help="size of the model file in bytes; the pinned size when not given")
    args = parser.parse_args()
    return probe(args) if args.command == "probe" else run(args)


if __name__ == "__main__":
    sys.exit(main())
