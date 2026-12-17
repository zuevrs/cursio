#!/usr/bin/env python3
"""Compare speech recognizers on the same audio files, offline, and say what each one got right.

    speech_compare.py corpus check                      the phrase file is valid (runs anywhere)
    speech_compare.py corpus build --out DIR            make the audio with the system voices (macOS only)
    speech_compare.py corpus verify --dir DIR           a copy of the audio is the one that was locked
    speech_compare.py stage plan --dir DIR              what to fetch for the local engine, and from where
    speech_compare.py stage verify --dir DIR            the fetched files are whole and as pinned
    speech_compare.py build-mac --out DIR               compile the macOS built-in recognizer helper
    speech_compare.py probe --adapter NAME ...          can this engine run here? (looks only)
    speech_compare.py run --audio DIR --adapter NAME --label L --out FILE.json ...
    speech_compare.py score --results FILE.json [FILE.json ...] [--split heldout] [--out FILE.md]
    speech_compare.py selftest                          the unit tests of these tools

Adapters: `standin` (plumbing only), `transcribe-cli` (the local engine through its command line; `--adapter-args
"--cli PATH --model PATH"`), `transcribe-py` (the same engine through its Python binding, for a computer without a
compiler; `--adapter-args "--site DIR --model PATH"`), `mac-analyzer` and `mac-sfspeech` (the macOS recognizers;
`--mac-bin PATH` from `build-mac`), `windows-sapi` (the desktop recognizers that Windows lists, driven by files; Windows
only), or `cmd` with the whole command in `--adapter-args` for an adapter of your own (see `measure.py` for the protocol).

Nothing here uses the network, asks for a permission, opens a microphone or starts an agent. A run reads audio
files and writes one JSON file.
"""

import argparse
import datetime
import json
import os
import platform
import shlex
import subprocess
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import corpus  # noqa: E402
import hostinfo  # noqa: E402
import measure  # noqa: E402
import report  # noqa: E402
import stage  # noqa: E402
import textnorm  # noqa: E402

ADAPTERS = os.path.join(HERE, "adapters")
LOCALES = ("ru", "en")


def split_args(text):
    return shlex.split(text or "", posix=(os.name != "nt"))


def adapter_argv(name, extra, mac_bin=None):
    """The command that starts an adapter, from its name and the arguments that belong to it."""
    if name == "standin":
        return [sys.executable, "-B", os.path.join(ADAPTERS, "standin.py")] + extra
    if name == "transcribe-cli":
        return [sys.executable, "-B", os.path.join(ADAPTERS, "transcribe_cli.py")] + extra
    if name == "transcribe-py":
        return [sys.executable, "-B", os.path.join(ADAPTERS, "transcribe_py.py")] + extra
    if name == "windows-sapi":
        return [sys.executable, "-B", os.path.join(ADAPTERS, "windows_sapi.py")] + extra
    if name in ("mac-analyzer", "mac-sfspeech"):
        if not mac_bin:
            raise SystemExit("--mac-bin is needed: build the helper with `build-mac`")
        return [mac_bin, "--api", "analyzer" if name == "mac-analyzer" else "sfspeech"] + extra
    if name == "cmd":
        if not extra:
            raise SystemExit("--adapter-args must hold the command")
        return extra
    raise SystemExit("unknown adapter %s" % name)


def machine_info():
    """What a reader needs to know about the computer, and nothing that names its owner."""
    info = {
        "os": None,
        "machine": None,
        "cpus": os.cpu_count(),
        "python": platform.python_version(),
        "chip": None,
        "memory_gb": None,
    }
    if sys.platform == "win32":
        # Not `platform.platform()`: on Windows that asks WMI, which can hang a run before it begins (see hostinfo.py).
        info.update(hostinfo.windows_machine())
    else:
        info.update({"os": platform.platform(), "machine": platform.machine()})
    if sys.platform == "darwin":
        for key, command in (("chip", ["sysctl", "-n", "machdep.cpu.brand_string"]), ("memory_gb", ["sysctl", "-n", "hw.memsize"])):
            try:
                value = subprocess.run(command, capture_output=True, text=True, timeout=10).stdout.strip()
            except (OSError, subprocess.SubprocessError):
                continue
            if key == "memory_gb" and value.isdigit():
                info[key] = round(int(value) / 2**30, 1)
            elif key == "chip" and value:
                info[key] = value
    return info


def machine_line(info):
    """The computer in one line, the way a results file and the report name it."""
    return "%s, %s, %s CPUs, %s GB" % (info.get("chip") or info.get("machine"), info.get("os"), info.get("cpus"), info.get("memory_gb"))


def cmd_corpus(args):
    if args.action == "check":
        doc = corpus.load()
        speech = [p for p in doc["phrases"] if "say" in p]
        print("%d phrases (%d spoken, %d silent); valid." % (len(doc["phrases"]), len(speech), len(doc["phrases"]) - len(speech)))
        return 0
    if args.action == "build":
        manifest = corpus.build(args.out, only=set(args.only.split(",")) if args.only else None)
        total = sum(sample["duration_ms"] for sample in manifest["samples"]) / 1000.0
        print("made %d files, %.1f seconds of audio, in %s" % (len(manifest["samples"]), total, args.out))
        if args.write_lock:
            with open(corpus.LOCK, "w", encoding="utf-8") as handle:
                json.dump(corpus.lock_for(manifest), handle, ensure_ascii=False, indent=1, sort_keys=True)
                handle.write("\n")
            print("wrote the lock: %s" % corpus.LOCK)
        else:
            problems = corpus.verify(args.out)
            print("against the lock: %s" % ("every file is the one that was locked" if not problems else "; ".join(problems)))
        return 0
    problems = corpus.verify(args.dir)
    for line in problems:
        print("PROBLEM: " + line)
    print("audio matches the lock" if not problems else "audio does NOT match the lock")
    return 1 if problems else 0


def cmd_stage(args):
    if args.action == "plan":
        for line in stage.plan(args.dir, windows=args.windows):
            print(line)
        return 0
    result = stage.verify(args.dir)
    bad = 0
    for row in result["rows"]:
        print("%-14s %s: %s" % (row["status"].upper(), row["id"], row["detail"]))
        bad += 0 if row["status"] == "ok" or (args.allow_missing and row["status"] == "missing") else 1
    print("free space: %.1f GB; needed for what is missing (with margin): %.1f GB; %s" % (result["free_bytes"] / 1e9, result["need_bytes"] / 1e9, "enough room" if result["room"] else "NOT ENOUGH ROOM"))
    if not result["room"]:
        bad += 1
    return 1 if bad else 0


def cmd_build_mac(args):
    os.makedirs(args.out, exist_ok=True)
    arch = "arm64" if platform.machine() in ("arm64", "aarch64") else "x86_64"
    target = os.path.join(args.out, "builtin_mac")
    command = [
        "swiftc", "-O", "-swift-version", "5", "-parse-as-library", "-target", "%s-apple-macos15.0" % arch,
        "-module-cache-path", os.path.join(args.out, "modules"), os.path.join(ADAPTERS, "builtin_mac.swift"), "-o", target,
    ]
    done = subprocess.run(command, capture_output=True, text=True)
    if done.returncode != 0:
        print(done.stderr[-2000:])
        return 1
    print(target)
    return 0


def cmd_probe(args):
    argv = adapter_argv(args.adapter, split_args(args.adapter_args), args.mac_bin)
    for lang in args.lang or LOCALES:
        print(json.dumps(measure.probe(argv, lang), ensure_ascii=False, sort_keys=True))
    return 0


def _annotate(record, ids, passes, audio_ms):
    for item in record["results"]:
        item["id"] = ids[item["index"]]
        item["pass"] = passes[item["index"]]
        item["audio_ms"] = audio_ms[item["index"]]


def cmd_run(args):
    audio = os.path.abspath(args.audio)
    with open(os.path.join(audio, "manifest.json"), encoding="utf-8") as handle:
        manifest = json.load(handle)
    if not args.skip_verify:
        problems = corpus.verify(audio)
        if problems:
            print("The audio is not the locked audio; refusing to run:\n  " + "\n  ".join(problems[:10]))
            return 2
    argv = adapter_argv(args.adapter, split_args(args.adapter_args), args.mac_bin)
    wanted = {"dev", "heldout"} if args.split == "all" else {args.split}
    label = args.label or args.adapter
    machine = machine_info()
    arm = {"adapter": args.adapter, "provenance": "none", "machine": machine_line(machine), "probes": {}, "runs": []}
    provenance = set()
    for lang in args.lang or LOCALES:
        probe = measure.probe(argv, lang)
        arm["probes"][lang] = probe
        print("%s %s: %s" % (label, lang, "available" if probe.get("available") else "not available: %s" % probe.get("reason")))
        if not probe.get("available"):
            continue
        buckets = {lang, "mix", "any"}
        chosen = [s for s in manifest["samples"] if s["split"] in wanted and s["lang"] in buckets]
        paths = [os.path.join(audio, s["file"]) for s in chosen]
        starter = next((s for s in manifest["samples"] if s["lang"] == lang and s["kind"] == "plain"), None)
        for _ in range(args.cold if starter else 0):
            first = [os.path.join(audio, starter["file"])]
            record = measure.run(argv, lang, first, args.startup_s, args.idle_s, args.total_s)
            record["mode"] = "cold"
            _annotate(record, [starter["id"]], [1], [starter["duration_ms"]])
            arm["runs"].append(record)
            provenance.add((record["header"] or {}).get("provenance"))
        ids = [s["id"] for _ in range(args.passes) for s in chosen]
        passes = [number + 1 for number in range(args.passes) for _ in chosen]
        lengths = [s["duration_ms"] for _ in range(args.passes) for s in chosen]
        record = measure.run(argv, lang, paths * args.passes, args.startup_s, args.idle_s, args.total_s)
        record["mode"] = "warm"
        _annotate(record, ids, passes, lengths)
        arm["runs"].append(record)
        provenance.add((record["header"] or {}).get("provenance"))
        ok = sum(1 for item in record["results"] if item["status"] == "ok")
        print("%s %s: %d of %d samples ok in %.1f s" % (label, lang, ok, len(record["results"]), (record["wall_ms"] or 0) / 1000.0))
    provenance.discard(None)
    if "simulated" in provenance:
        arm["provenance"] = "simulated"
    elif "native" in provenance:
        arm["provenance"] = "native"
    made_on = None
    try:
        with open(corpus.LOCK, encoding="utf-8") as handle:
            made_on = json.load(handle).get("made_on")
    except (OSError, ValueError):
        pass
    results = {
        "meta": {
            "tool": "speech_compare",
            "rules_version": textnorm.RULES_VERSION,
            "machine": machine,
            "when": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "corpus": "made on %s; %d files" % (made_on or "unknown system", len(manifest["samples"])),
            "split": args.split,
            "passes": args.passes,
            "cold_runs": args.cold,
        },
        "arms": {label: arm},
    }
    with open(args.out, "w", encoding="utf-8") as handle:
        json.dump(results, handle, ensure_ascii=False, indent=1)
        handle.write("\n")
    print("wrote %s" % args.out)
    return 0


def cmd_score(args):
    merged = {"meta": {}, "arms": {}}
    for path in args.results:
        with open(path, encoding="utf-8") as handle:
            doc = json.load(handle)
        for label, arm in doc["arms"].items():
            if label in merged["arms"]:
                raise SystemExit("two results files hold an arm called %s" % label)
            merged["arms"][label] = arm
        if not merged["meta"]:
            merged["meta"] = dict(doc.get("meta", {}))
    phrases = {phrase["id"]: phrase for phrase in corpus.load()["phrases"]}
    text = report.render(merged, phrases, split=args.split)
    if args.out:
        with open(args.out, "w", encoding="utf-8") as handle:
            handle.write(text)
        print("wrote %s" % args.out)
    else:
        sys.stdout.write(text)
    return 0


def cmd_selftest(_args):
    suite = unittest.defaultTestLoader.loadTestsFromName("test_speech_compare")
    result = unittest.TextTestRunner(verbosity=1).run(suite)
    return 0 if result.wasSuccessful() else 1


def parser():
    top = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = top.add_subparsers(dest="command", required=True)

    one = sub.add_parser("corpus")
    one.add_argument("action", choices=["check", "build", "verify"])
    one.add_argument("--out")
    one.add_argument("--dir")
    one.add_argument("--only")
    one.add_argument("--write-lock", action="store_true")
    one.set_defaults(func=cmd_corpus)

    two = sub.add_parser("stage")
    two.add_argument("action", choices=["plan", "verify"])
    two.add_argument("--dir", required=True)
    two.add_argument("--allow-missing", action="store_true")
    two.add_argument("--windows", action="store_true")
    two.set_defaults(func=cmd_stage)

    three = sub.add_parser("build-mac")
    three.add_argument("--out", required=True)
    three.set_defaults(func=cmd_build_mac)

    def adapter_options(p):
        p.add_argument("--adapter", required=True, choices=["standin", "transcribe-cli", "transcribe-py", "mac-analyzer", "mac-sfspeech", "windows-sapi", "cmd"])
        p.add_argument("--adapter-args", default="")
        p.add_argument("--mac-bin")
        p.add_argument("--lang", action="append", choices=LOCALES)

    four = sub.add_parser("probe")
    adapter_options(four)
    four.set_defaults(func=cmd_probe)

    five = sub.add_parser("run")
    adapter_options(five)
    five.add_argument("--audio", required=True)
    five.add_argument("--out", required=True)
    five.add_argument("--label")
    five.add_argument("--split", choices=["dev", "heldout", "all"], default="all")
    five.add_argument("--passes", type=int, default=2)
    five.add_argument("--cold", type=int, default=3)
    five.add_argument("--startup-s", type=float, default=300.0)
    five.add_argument("--idle-s", type=float, default=120.0)
    five.add_argument("--total-s", type=float, default=3600.0)
    five.add_argument("--skip-verify", action="store_true")
    five.set_defaults(func=cmd_run)

    six = sub.add_parser("score")
    six.add_argument("--results", nargs="+", required=True)
    six.add_argument("--split", choices=["dev", "heldout"])
    six.add_argument("--out")
    six.set_defaults(func=cmd_score)

    seven = sub.add_parser("selftest")
    seven.set_defaults(func=cmd_selftest)
    return top


def main(argv=None):
    args = parser().parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
