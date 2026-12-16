#!/usr/bin/env python3
"""A stand-in recognizer that speaks the adapter protocol of `measure.py`.

It exists to prove that the runner and the scorer work end to end and to make them meet failures on
demand: a sample that errors, a program that dies half way, one that hangs, one that prints stray lines.
It says `simulated` in its header, and a report that holds it says `PLUMBING ONLY`. Its numbers are
never a result.

    standin.py probe --lang ru
    standin.py run --lang ru --list FILE [--script FILE] [--partials] [--delay-ms N]
               [--fail ID ...] [--crash-after N] [--hang-after N] [--stray] [--unavailable WHY [--gap CODE]]

`--script` is a JSON object from sample id (the file name without `.wav`) to the text to answer with;
an id that is not in it is answered with empty text.
"""

import argparse
import json
import os
import sys
import time


def emit(item):
    sys.stdout.write(json.dumps(item, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["probe", "run"])
    parser.add_argument("--lang", required=True)
    parser.add_argument("--list")
    parser.add_argument("--script")
    parser.add_argument("--partials", action="store_true")
    parser.add_argument("--delay-ms", type=int, default=0)
    parser.add_argument("--fail", action="append", default=[])
    parser.add_argument("--crash-after", type=int)
    parser.add_argument("--hang-after", type=int)
    parser.add_argument("--stray", action="store_true")
    parser.add_argument("--unavailable")
    parser.add_argument("--gap", default="recognizer_unavailable", help="the gap code that an unavailable stand-in names")
    args = parser.parse_args()
    if args.command == "probe":
        record = {
            "type": "probe",
            "engine": "standin",
            "available": not args.unavailable,
            "reason": args.unavailable or "a stand-in is always here and recognizes nothing",
            "details": {"provenance": "simulated"},
        }
        if args.unavailable:
            record["gap"] = args.gap
        emit(record)
        return 0
    if args.unavailable:
        emit({"type": "unavailable", "reason": args.unavailable})
        return 0
    script = {}
    if args.script:
        with open(args.script, encoding="utf-8") as handle:
            script = json.load(handle)
    with open(args.list, encoding="utf-8") as handle:
        paths = [line.strip() for line in handle if line.strip()]
    began = time.monotonic()
    emit({"type": "header", "engine": "standin", "version": "1", "provenance": "simulated", "load_ms": round(1000 * (time.monotonic() - began), 1)})
    if args.stray:
        sys.stdout.write("this line is not JSON\n")
        sys.stdout.flush()
    for index, path in enumerate(paths):
        if args.crash_after is not None and index >= args.crash_after:
            os._exit(3)
        if args.hang_after is not None and index >= args.hang_after:
            time.sleep(3600)
        started = time.monotonic()
        if args.delay_ms:
            time.sleep(args.delay_ms / 1000.0)
        sample_id = os.path.splitext(os.path.basename(path))[0]
        item = {"type": "sample", "index": index, "partials": 0, "first_partial_ms": None}
        if sample_id in args.fail:
            item.update({"status": "error", "text": "", "error": "asked to fail"})
        else:
            text = script.get(sample_id, "")
            item.update({"status": "ok", "text": text})
            if args.partials and text:
                item["first_partial_ms"] = round(1000 * (time.monotonic() - started) / 2, 1)
                item["partials"] = 2
        item["final_ms"] = round(1000 * (time.monotonic() - started), 1)
        emit(item)
    return 0


if __name__ == "__main__":
    sys.exit(main())
