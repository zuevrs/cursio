#!/usr/bin/env python3
"""The local engine through its own upstream Python binding: the route for a computer that has no compiler.

    transcribe_py.py probe --lang ru --model PATH [--site DIR] [--library PATH]
    transcribe_py.py run --lang ru --list FILE --model PATH [--site DIR] [--library PATH]
                         [--backend auto|cpu|metal|vulkan|cuda] [--threads N]

The binding is the upstream `transcribe-cpp` package together with its native provider
`transcribe-cpp-native`, both of the pinned release. `--site` is a folder that holds them (made once, where the
network is allowed, with `pip install --no-index --find-links WHEELS --target DIR transcribe-cpp`; nothing is
installed on the computer). `--library` names a shared library of the engine directly, for a build of your own.

The adapter loads the model once, reads every file of the list with the standard `wave` module, transcribes it
and turns that into the protocol of `measure.py`. Each sample is timed from before the file is read to after the
text is back, which is the same span that the command-line route measures. It never downloads anything and
changes no setting: a missing package, a model of another size or a release that is not the pinned one is
reported as unavailable, with a gap code.
"""

import argparse
import array
import json
import os
import sys
import time
import wave

import _pinned


def emit(item):
    sys.stdout.write(json.dumps(item, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def load_binding(args):
    """`(module, None)`, or `(None, reason)` when upstream's package cannot be imported with its library."""
    if args.site:
        if not os.path.isdir(args.site):
            return None, "the folder given as --site is not here"
        sys.path.insert(0, args.site)
    if args.library:
        os.environ["TRANSCRIBE_LIBRARY"] = args.library
    try:
        import transcribe_cpp  # pylint: disable=import-outside-toplevel
    except Exception as error:  # the package, its provider and the library each fail in their own way
        return None, "the upstream Python binding or its native library cannot be loaded: %s" % _pinned.first_line(error)
    return transcribe_cpp, None


def verdict(args):
    """`(available, reason, details, gap, binding)`: the language, the binding, the release, the model, the backend."""
    details = {"backend": args.backend}
    missing = _pinned.language_gap(args.lang)
    if missing:
        return False, missing[0], details, missing[1], None
    binding, why = load_binding(args)
    if binding is None:
        return False, why, details, "engine_missing", None
    engine = _pinned.pins()["engine"]
    native_commit = str(binding.native_commit())
    details.update(
        {
            "binding_version": str(binding.__version__),
            "native_version": str(binding.native_version()),
            "native_commit": native_commit,
            "commit_matches_pin": bool(native_commit) and engine["commit"].startswith(native_commit[:7]),
            "library": str(binding.library_path()),
        }
    )
    try:
        details["library_sha256"] = _pinned.sha256(details["library"])
    except OSError:
        pass
    if not str(binding.native_version()).startswith(engine["release"]):
        return False, "the engine is release %s; the pinned one is %s" % (binding.native_version(), engine["release"]), details, "engine_wrong_version", binding
    missing = _pinned.model_gap(args.model, args.expect_size, details)
    if missing:
        return False, missing[0], details, missing[1], binding
    if args.backend != "auto" and not binding.backend_available(args.backend):
        return False, "this computer has no %s device for the engine" % args.backend, details, "backend_missing", binding
    try:
        with binding.Model(args.model, backend=args.backend, metadata_only=True) as model:
            details.update({"arch": str(model.arch), "variant": str(model.variant), "model_languages": list(model.capabilities.languages)})
    except Exception as error:
        return False, "the model file cannot be read as a model: %s" % _pinned.first_line(error), details, "model_unreadable", binding
    if args.lang not in details["model_languages"]:
        return False, "the model does not list %s among its languages" % args.lang, details, "language_unsupported", binding
    return True, "binding, model and backend are present", details, None, binding


def probe(args):
    available, reason, details, gap, _binding = verdict(args)
    record = {"type": "probe", "engine": "transcribe.cpp python binding + parakeet-v3", "available": available, "reason": reason, "details": details}
    if gap:
        record["gap"] = gap
    emit(record)
    return 0


def read_wav(path):
    """The samples of a 16 kHz mono 16-bit file as floats in [-1, 1], the form the engine takes."""
    with wave.open(path, "rb") as handle:
        if (handle.getnchannels(), handle.getsampwidth(), handle.getframerate()) != (1, 2, 16000):
            raise ValueError("not 16 kHz mono 16-bit audio")
        raw = handle.readframes(handle.getnframes())
    pcm = array.array("h")
    pcm.frombytes(raw)
    if sys.byteorder == "big":
        pcm.byteswap()
    return array.array("f", (value / 32768.0 for value in pcm))


def run(args):
    available, reason, details, _gap, binding = verdict(args)
    if not available:
        emit({"type": "unavailable", "reason": reason})
        return 0
    with open(args.list, encoding="utf-8") as handle:
        paths = [line.strip() for line in handle if line.strip()]
    began = time.monotonic()
    model = session = None
    try:
        model = binding.Model(args.model, backend=args.backend)
        session = model.session(n_threads=args.threads or 0)
        language = args.lang if args.lang in tuple(model.capabilities.languages) else None
    except Exception as error:
        emit({"type": "unavailable", "reason": "the engine did not get ready: %s" % _pinned.first_line(error)})
        if model is not None:
            model.close()
        return 0
    commit = details["native_commit"]
    emit(
        {
            "type": "header",
            "engine": "transcribe.cpp %s (python binding) + parakeet-tdt-0.6b-v3 %s (%s)" % (commit, _pinned.pins()["model"]["quant"], args.backend),
            "version": commit,
            "provenance": "native",
            "load_ms": round(1000.0 * (time.monotonic() - began), 1),
            "details": details,
        }
    )
    try:
        for index, path in enumerate(paths):
            started = time.monotonic()
            line = {"type": "sample", "index": index, "first_partial_ms": None, "partials": 0}
            try:
                result = session.run(read_wav(path), language=language, timestamps="none")
                timings = result.timings
                line.update(
                    {
                        "status": "ok",
                        "text": (result.text or "").strip(),
                        "engine_ms": round(timings.mel_ms + timings.encode_ms + timings.decode_ms, 1),
                    }
                )
            except Exception as error:
                line.update({"status": "error", "text": "", "error": _pinned.first_line(error)})
            line["final_ms"] = round(1000.0 * (time.monotonic() - started), 1)
            emit(line)
    finally:
        session.close()
        model.close()
    return 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["probe", "run"])
    parser.add_argument("--lang", required=True)
    parser.add_argument("--list")
    parser.add_argument("--model")
    parser.add_argument("--site")
    parser.add_argument("--library")
    parser.add_argument("--backend", default="auto", choices=["auto", "cpu", "cpu_accel", "metal", "vulkan", "cuda"])
    parser.add_argument("--threads", type=int)
    parser.add_argument("--expect-size", type=int, help="size of the model file in bytes; the pinned size when not given")
    args = parser.parse_args()
    return probe(args) if args.command == "probe" else run(args)


if __name__ == "__main__":
    sys.exit(main())
