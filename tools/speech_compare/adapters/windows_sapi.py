#!/usr/bin/env python3
"""The recognizers that Windows itself has for free speech with no network, driven by audio files: the system arm on Windows.

    windows_sapi.py probe --lang ru [--fixture FILE]
    windows_sapi.py run --lang ru --list FILE [--fixture FILE] [--helper COMMAND...]

It asks the same question as the app's own Windows path (`src/speech/windows/sapi.rs`) and follows its rule: a recognizer
counts as free speech only when Windows lists it as a desktop recognizer (its id ends in `-DESK`), and one that only follows
phrases it is given is never taken for it. The microphone is never opened: the audio comes from the files of the list,
through the recognizer's own file input (`windows_sapi.ps1`, which uses `System.Speech`, the managed face of the same SAPI
recognizers). Windows' online dictation is not used and not looked at: there is no fallback, so a language that only the online
service has is a gap here, never a result.

`probe` reads the registry only (HKEY_LOCAL_MACHINE, no COM, no WMI, nothing under the user's own keys) and names the gap of a
language, so that a report can tell the two kinds apart:
  language_unsupported   the language is not among the speech languages that Windows lists (`Speech_OneCore\\ServiceLanguages`), so Windows
                         itself offers no recognizer for it; that is read from the list, not checked against a catalogue of Microsoft's
  asset_missing          Windows lists the language, but no desktop recognizer for it is installed here (and this tool installs none)
  recognizer_unavailable only a recognizer that follows given phrases is installed for the language, which is not free speech
`run` starts the helper once for the whole list and turns what it prints into the protocol of `measure.py`. Nothing is
retried, installed, downloaded or changed; the helper is tied to this process by a job object, so that a runner that stops the
adapter stops the helper with it.

`--fixture FILE` replaces the registry with a JSON file (`{"tokens": [{"id", "name", "languages"}], "windows_languages": [...]}`) and
`--helper` replaces the PowerShell helper with a program that prints the same lines: both are for tests of this path on a computer
that has no such recognizer. A run with a `--helper` says `simulated` in its header, and a probe with a `--fixture` says so in its details.
"""

import argparse
import json
import os
import shlex
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
HELPER = os.path.join(HERE, "windows_sapi.ps1")

# The primary language of the locale numbers that SAPI writes in a recognizer's `Language` attribute (`409;9` is US English).
PRIMARY = {"en": 0x09, "ru": 0x19}
SAPI_TOKENS = r"SOFTWARE\Microsoft\Speech\Recognizers\Tokens"
SPEECH_LANGUAGES = r"SOFTWARE\Microsoft\Speech_OneCore\ServiceLanguages"


def emit(item):
    sys.stdout.write(json.dumps(item, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def first_line(text, size=300):
    lines = str(text).strip().splitlines()
    return (lines[0] if lines else "")[:size]


def _subkeys(winreg, key):
    index = 0
    while True:
        try:
            yield winreg.EnumKey(key, index)
        except OSError:
            return
        index += 1


def read_registry():
    """`(tokens, windows_languages, problem)` as Windows keeps them for every user of this computer; `problem` names a key that could not be read."""
    import winreg  # pylint: disable=import-outside-toplevel

    tokens, languages, problem = [], [], None
    view = winreg.KEY_READ | winreg.KEY_WOW64_64KEY  # the view that the 64-bit app lists with SAPI
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, SAPI_TOKENS, 0, view) as base:
            for name in _subkeys(winreg, base):
                row = {"id": name, "name": name, "languages": ""}
                with winreg.OpenKey(base, name) as key:
                    try:
                        row["name"] = str(winreg.QueryValueEx(key, "")[0]) or name
                    except OSError:
                        pass
                    try:
                        with winreg.OpenKey(key, "Attributes") as attributes:
                            row["languages"] = str(winreg.QueryValueEx(attributes, "Language")[0])
                    except OSError:
                        pass
                tokens.append(row)
    except OSError as error:
        problem = "the list of SAPI recognizers could not be read: %s" % first_line(error)
    try:
        with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, SPEECH_LANGUAGES, 0, view) as base:
            languages = sorted(_subkeys(winreg, base))
    except OSError:
        pass  # no list is no claim that a language is there, which is what makes it `unsupported`
    return tokens, languages, problem


def read_fixture(path):
    with open(path, encoding="utf-8") as handle:
        doc = json.load(handle)
    return list(doc.get("tokens", [])), list(doc.get("windows_languages", [])), None


def speaks(languages_text, lang):
    """Whether a recognizer's `Language` attribute (`409;9`) names a locale of the language `lang`."""
    wanted = PRIMARY.get(lang)
    for part in str(languages_text).split(";"):
        try:
            if wanted is not None and (int(part.strip().removeprefix("0x"), 16) & 0x3FF) == wanted:
                return True
        except ValueError:
            continue
    return False


def is_dictation(token):
    """The app's rule: a desktop recognizer is the engine of Windows' own dictation; any other follows phrases only."""
    return str(token["id"]).upper().endswith("-DESK")


def verdict(lang, tokens, windows_languages, problem=None):
    """`(available, reason, gap, supported, chosen, details)` for one language, from what Windows lists."""
    listed = [token for token in tokens if speaks(token.get("languages", ""), lang)]
    dictation = [token for token in listed if is_dictation(token)]
    details = {
        "recognizers_listed": len(tokens),  # the ones installed: Windows lists a recognizer once it is
        "recognizers_for_language": [token["id"] for token in listed],
        "dictation_recognizers_for_language": [token["id"] for token in dictation],
        "windows_speech_languages": list(windows_languages),
        "registry": "HKLM\\" + SAPI_TOKENS,
        "language_list": "HKLM\\" + SPEECH_LANGUAGES,
    }
    if problem:
        details["problem"] = problem
    if lang not in PRIMARY:
        return False, "this comparison is for ru and en only", "language_unsupported", False, None, details
    if dictation:
        chosen = dictation[0]
        return True, "Windows lists the desktop recognizer %s for this language" % chosen["id"], None, True, chosen, details
    if listed:
        why = "only a recognizer that follows phrases it is given is installed for this language (%s), and that is not free speech" % ", ".join(token["id"] for token in listed)
        return False, why, "recognizer_unavailable", True, None, details
    if any(tag == lang or tag.lower().startswith(lang + "-") for tag in windows_languages):
        why = "Windows lists %s among its speech languages, but no desktop recognizer for it is installed on this computer (%d recognizers are installed); nothing is installed here" % (lang, len(tokens))
        return False, why, "asset_missing", True, None, details
    why = "%s is not among the %d speech languages that Windows lists, so Windows itself offers no recognizer for it (%d recognizers are installed)" % (lang, len(windows_languages), len(tokens))
    return False, why, "language_unsupported", False, None, details


def decide(args):
    if args.fixture:
        found = verdict(args.lang, *read_fixture(args.fixture))
        found[5]["fixture"] = "a fixture file stands in for the registry; nothing was read from this computer"
        return found
    if os.name != "nt":
        return False, "this adapter reads Windows, and this computer is not Windows", "device_unsupported", False, None, {}
    return verdict(args.lang, *read_registry())


def probe(args):
    available, reason, gap, supported, _chosen, details = decide(args)
    record = {"type": "probe", "engine": "windows desktop recognizers (SAPI), file input", "available": available, "reason": reason, "details": details}
    if gap:
        record["gap"] = gap
    if not supported:
        record["supported"] = False
    emit(record)
    return 0


class Job:
    """A Windows job object that ends what is put in it when this process ends, however it ends. Does nothing where Windows says no."""

    def __init__(self, proc):
        self.handle = None
        self.kernel32 = None
        if os.name != "nt":
            return
        try:
            import ctypes  # pylint: disable=import-outside-toplevel
            from ctypes import wintypes  # pylint: disable=import-outside-toplevel

            class Basic(ctypes.Structure):
                _fields_ = [
                    ("PerProcessUserTimeLimit", ctypes.c_int64), ("PerJobUserTimeLimit", ctypes.c_int64), ("LimitFlags", wintypes.DWORD),
                    ("MinimumWorkingSetSize", ctypes.c_size_t), ("MaximumWorkingSetSize", ctypes.c_size_t), ("ActiveProcessLimit", wintypes.DWORD),
                    ("Affinity", ctypes.c_size_t), ("PriorityClass", wintypes.DWORD), ("SchedulingClass", wintypes.DWORD),
                ]

            class Counters(ctypes.Structure):
                _fields_ = [(name, ctypes.c_uint64) for name in ("Read", "Write", "Other", "ReadBytes", "WriteBytes", "OtherBytes")]

            class Extended(ctypes.Structure):
                _fields_ = [("Basic", Basic), ("Io", Counters), ("ProcessMemoryLimit", ctypes.c_size_t), ("JobMemoryLimit", ctypes.c_size_t), ("PeakProcessMemoryUsed", ctypes.c_size_t), ("PeakJobMemoryUsed", ctypes.c_size_t)]

            kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
            kernel32.CreateJobObjectW.restype = wintypes.HANDLE
            kernel32.CreateJobObjectW.argtypes = [ctypes.c_void_p, wintypes.LPCWSTR]
            kernel32.SetInformationJobObject.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD]
            kernel32.AssignProcessToJobObject.argtypes = [wintypes.HANDLE, wintypes.HANDLE]
            kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
            job = kernel32.CreateJobObjectW(None, None)
            if not job:
                return
            info = Extended()
            info.Basic.LimitFlags = 0x2000  # JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            if kernel32.SetInformationJobObject(job, 9, ctypes.byref(info), ctypes.sizeof(info)) and kernel32.AssignProcessToJobObject(job, wintypes.HANDLE(int(proc._handle))):  # pylint: disable=protected-access
                self.handle, self.kernel32 = job, kernel32
            else:
                kernel32.CloseHandle(job)
        except Exception:  # a guard that cannot be set is a guard that is missing, not a reason to fail the run
            self.handle = None

    @property
    def tied(self):
        return self.handle is not None

    def close(self):
        """Closing the job ends the helper if it is still there."""
        if self.handle is not None:
            self.kernel32.CloseHandle(self.handle)
            self.handle = None


def _milliseconds(value):
    return value if isinstance(value, (int, float)) and not isinstance(value, bool) and value >= 0 else None


def clean_sample(item):
    """What the runner may take from a line of the helper: the fields of the protocol, trimmed, and nothing else."""
    ok = item.get("status") == "ok"
    sample = {
        "type": "sample",
        "index": item.get("index"),
        "status": "ok" if ok else "error",
        "text": str(item.get("text") or "").strip() if ok else "",
        "first_partial_ms": _milliseconds(item.get("first_partial_ms")),
        "final_ms": _milliseconds(item.get("final_ms")),
        "partials": item["partials"] if isinstance(item.get("partials"), int) and item["partials"] >= 0 else 0,
    }
    if not ok:
        sample["error"] = first_line(item.get("error") or "the recognizer gave no reason")
    return sample


def helper_command(args):
    if args.helper:
        words = shlex.split(args.helper, posix=(os.name != "nt"))
        return [word[1:-1] if len(word) > 1 and word[0] == word[-1] == '"' else word for word in words], True  # the quotes of a Windows path are not part of it
    shell = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), "System32", "WindowsPowerShell", "v1.0", "powershell.exe")
    return [shell, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", HELPER], False


def run(args):
    available, reason, _gap, _supported, chosen, _details = decide(args)
    if not available:
        emit({"type": "unavailable", "reason": reason})
        return 0
    command, simulated = helper_command(args)
    command = command + ["-Recognizer", chosen["id"], "-List", args.list]
    errors = tempfile.TemporaryFile()
    began = time.monotonic()
    try:
        proc = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=errors)
    except OSError as error:
        emit({"type": "unavailable", "reason": "the recognizer's helper did not start: %s" % first_line(error)})
        return 0
    job = Job(proc)
    said = ready = False
    try:
        for raw in iter(proc.stdout.readline, b""):
            try:
                item = json.loads(raw.decode("utf-8", "replace"))
            except ValueError:
                continue
            if not isinstance(item, dict):
                continue
            kind = item.get("type")
            if kind == "ready" and not ready:
                ready = said = True
                emit(
                    {
                        "type": "header",
                        "engine": "Windows %s (%s), file input%s" % (item.get("name") or chosen["name"], chosen["id"], " [stand-in helper]" if simulated else ""),
                        "version": str(item.get("version") or chosen["id"]),
                        "provenance": "simulated" if simulated else "native",
                        "load_ms": item.get("load_ms"),
                        "details": dict({key: item[key] for key in ("culture", "assembly", "recognizer") if key in item}, helper_tied_to_adapter=job.tied),
                    }
                )
            elif kind == "unavailable" and not ready:
                said = True
                emit({"type": "unavailable", "reason": first_line(item.get("reason", "the helper said no"))})
                break
            elif kind == "sample" and ready:
                emit(clean_sample(item))
        proc.wait(timeout=30)
    except subprocess.TimeoutExpired:
        proc.kill()
    finally:
        if proc.poll() is None:
            proc.kill()
        proc.wait()
        proc.stdout.close()
        job.close()
    if os.name == "nt":
        # The recognizer works inside the helper, and Windows leaves the children out of the adapter's own numbers: say what it cost.
        sys.path.insert(0, os.path.dirname(HERE))
        import measure  # pylint: disable=import-outside-toplevel

        user, kernel, peak = measure.windows_usage(proc)
        emit({"type": "usage", "cpu_user_s": user, "cpu_sys_s": kernel, "peak_rss_mb": peak})
    if not said:
        errors.seek(0)
        tail = first_line(errors.read().decode("utf-8", "replace"))
        emit({"type": "unavailable", "reason": "the recognizer's helper gave no answer (exit %s) %s after %.1f s" % (proc.returncode, tail, time.monotonic() - began)})
    return 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["probe", "run"])
    parser.add_argument("--lang", required=True)
    parser.add_argument("--list")
    parser.add_argument("--fixture")
    parser.add_argument("--helper")
    args = parser.parse_args()
    return probe(args) if args.command == "probe" else run(args)


if __name__ == "__main__":
    sys.exit(main())
