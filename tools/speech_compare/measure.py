"""Runs one recognizer adapter over a list of audio files and measures it from the outside.

An adapter is any program that speaks this small protocol; the runner never loads an engine itself.

    ADAPTER... probe --lang ru
        prints one JSON line: {"type": "probe", "engine": str, "available": bool, "reason": str, "details": {}}
        and, when it cannot run, "gap": a short code of the first thing that is missing:
        dictation_off, not_authorized, recognizer_unavailable, no_on_device_model, device_unsupported,
        needs_newer_system, language_unsupported, asset_missing, engine_missing, engine_wrong_version,
        backend_missing, model_not_staged, model_wrong_size, model_unreadable.
        An adapter may use a short code of its own. The report calls a gap `unsupported` (nothing on this computer can
        close it) for language_unsupported, device_unsupported and needs_newer_system, or when the probe says
        "supported": false; any other gap is `unavailable` (something was not installed, allowed, staged or turned on).
        It only looks: it asks for no permission, downloads nothing, changes no setting and transcribes nothing.

    ADAPTER... run --lang ru --list FILE
        FILE holds one audio path per line. The adapter loads its engine, prints one header line, then one
        line per path in the order of the list, and exits with 0 even when a sample failed:
        {"type": "header", "engine": str, "version": str, "provenance": "native" | "simulated", "load_ms": float}
        {"type": "unavailable", "reason": str}                       (instead of the header, then exit)
        {"type": "sample", "index": int, "status": "ok" | "error", "text": str, "first_partial_ms": float | null,
         "final_ms": float, "partials": int, "error": str}
        {"type": "usage", "cpu_user_s": float, "cpu_sys_s": float, "peak_rss_mb": float}   (optional, last)

All times of an adapter are milliseconds on a monotonic clock that it keeps itself. The runner adds what only
an outside observer can say: when each line arrived, how long the process lived, how much processor it used
and the most memory it held. A sample that is not reported is `missing`. Nothing is retried.

An adapter that does the work in a program of its own (a helper that it starts and waits for) says what that program cost
with the `usage` line, because on Windows the numbers of a process leave out its children. The runner adds the processor
seconds to the adapter's and takes the larger of the two peaks, which is how the same numbers come out on macOS and Linux
for a child that was waited for. The helper's own figures stay in `started_programs`.
"""

import collections
import json
import os
import queue
import signal
import subprocess
import sys
import tempfile
import threading
import time

# The only variables an adapter sees. A third-party program is never handed the rest of the environment.
SAFE_ENV = ("PATH", "HOME", "TMPDIR", "TEMP", "TMP", "LANG", "LC_ALL", "SystemRoot", "USERPROFILE", "PROGRAMDATA", "LOCALAPPDATA")
STDERR_KEEP = 3000


def clean_env(extra=None):
    """The environment of an adapter: a few neutral variables and what the caller adds on purpose."""
    env = {key: os.environ[key] for key in SAFE_ENV if key in os.environ}
    env.update(extra or {})
    return env


def _pump(stream, tag, lines):
    for raw in iter(stream.readline, b""):
        lines.put((time.monotonic(), tag, raw))
    lines.put((time.monotonic(), tag, None))


def windows_usage(proc):
    """User and system seconds and the peak working set in MB of an exited child, where Windows says so."""
    try:
        import ctypes
        from ctypes import wintypes

        handle = wintypes.HANDLE(int(proc._handle))  # pylint: disable=protected-access
        created, exited, kernel, user = (wintypes.FILETIME() for _ in range(4))
        ok = ctypes.windll.kernel32.GetProcessTimes(handle, ctypes.byref(created), ctypes.byref(exited), ctypes.byref(kernel), ctypes.byref(user))
        if not ok:
            return None, None, None

        def seconds(filetime):
            return ((filetime.dwHighDateTime << 32) | filetime.dwLowDateTime) / 1e7

        class Counters(ctypes.Structure):
            _fields_ = [
                ("cb", wintypes.DWORD),
                ("PageFaultCount", wintypes.DWORD),
                ("PeakWorkingSetSize", ctypes.c_size_t),
                ("WorkingSetSize", ctypes.c_size_t),
                ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
                ("QuotaPagedPoolUsage", ctypes.c_size_t),
                ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
                ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
                ("PagefileUsage", ctypes.c_size_t),
                ("PeakPagefileUsage", ctypes.c_size_t),
            ]

        counters = Counters()
        counters.cb = ctypes.sizeof(Counters)
        peak = None
        if ctypes.windll.psapi.GetProcessMemoryInfo(handle, ctypes.byref(counters), counters.cb):
            peak = counters.PeakWorkingSetSize / (1024.0 * 1024.0)
        return seconds(user), seconds(kernel), peak
    except Exception:  # a number that cannot be read is unknown, never a guess
        return None, None, None


def _kill(proc):
    """Stops the child that this runner started, and the programs that it started in turn."""
    try:
        if hasattr(os, "killpg"):
            os.killpg(proc.pid, signal.SIGKILL)
        else:
            proc.kill()
    except (OSError, ProcessLookupError):
        pass


def _reap(proc, grace_s):
    """Waits for the child to exit and returns `(exit_code, signal, cpu_user_s, cpu_sys_s, peak_rss_mb)`."""
    if hasattr(os, "wait4"):
        deadline = time.monotonic() + grace_s
        while True:
            pid, status, usage = os.wait4(proc.pid, os.WNOHANG)
            if pid:
                break
            if time.monotonic() > deadline:
                _kill(proc)
                pid, status, usage = os.wait4(proc.pid, 0)
                break
            time.sleep(0.02)
        proc.returncode = os.waitstatus_to_exitcode(status)
        scale = 1024.0 * 1024.0 if sys.platform == "darwin" else 1024.0
        code = proc.returncode if proc.returncode >= 0 else None
        sig = -proc.returncode if proc.returncode < 0 else None
        return code, sig, usage.ru_utime, usage.ru_stime, usage.ru_maxrss / scale
    try:
        proc.wait(timeout=grace_s)
    except subprocess.TimeoutExpired:
        _kill(proc)
        proc.wait()
    user, kernel, peak = windows_usage(proc)
    return proc.returncode, None, user, kernel, peak


def probe(argv, lang, timeout_s=60, env=None):
    """Asks an adapter whether its engine can run here. The answer is one record, never an exception."""
    try:
        done = subprocess.run(
            list(argv) + ["probe", "--lang", lang],
            capture_output=True,
            timeout=timeout_s,
            env=clean_env(env),
        )
    except (OSError, subprocess.SubprocessError) as error:
        return {"type": "probe", "engine": os.path.basename(argv[0]), "available": False, "reason": "the adapter did not run: %s" % error, "details": {}}
    for raw in done.stdout.decode("utf-8", "replace").splitlines():
        try:
            record = json.loads(raw)
        except ValueError:
            continue
        if isinstance(record, dict) and record.get("type") == "probe":
            return record
    tail = done.stderr.decode("utf-8", "replace")[-300:].strip()
    return {"type": "probe", "engine": os.path.basename(argv[0]), "available": False, "reason": "the adapter said nothing (exit %s) %s" % (done.returncode, tail), "details": {}}


def run(argv, lang, paths, startup_s=300.0, idle_s=120.0, total_s=3600.0, env=None):
    """Runs an adapter over `paths` once and returns what happened, as one JSON-ready record.

    `startup_s` is how long the engine may take to get ready, `idle_s` how long it may be silent after that
    and `total_s` the longest the whole run may last. A child that goes past one of them is stopped and
    the samples that it did not report are `missing`."""
    record = {
        "lang": lang,
        "requested": len(paths),
        "header": None,
        "unavailable": None,
        "spawn_to_header_ms": None,
        "wall_ms": None,
        "exit_code": None,
        "signal": None,
        "timed_out": False,
        "cpu_user_s": None,
        "cpu_sys_s": None,
        "peak_rss_mb": None,
        "started_programs": None,
        "stray_lines": 0,
        "results": [],
        "stderr_tail": "",
    }
    with tempfile.TemporaryDirectory() as folder:
        listing = os.path.join(folder, "list.txt")
        with open(listing, "w", encoding="utf-8") as handle:
            handle.write("\n".join(os.path.abspath(path) for path in paths) + "\n")
        began = time.monotonic()
        try:
            proc = subprocess.Popen(
                list(argv) + ["run", "--lang", lang, "--list", listing],
                stdin=subprocess.DEVNULL,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                env=clean_env(env),
                start_new_session=(os.name == "posix"),
            )
        except OSError as error:
            record["unavailable"] = "the adapter did not start: %s" % error
            record["results"] = [_missing(i, "unavailable") for i in range(len(paths))]
            return record
        lines = queue.Queue()
        for stream, tag in ((proc.stdout, "out"), (proc.stderr, "err")):
            threading.Thread(target=_pump, args=(stream, tag, lines), daemon=True).start()
        open_streams = 2
        tail = collections.deque()
        tail_size = 0
        last = began
        seen = {}
        while open_streams:
            now = time.monotonic()
            budget = idle_s if record["header"] is not None else startup_s
            if now - last > budget or now - began > total_s:
                record["timed_out"] = True
                _kill(proc)
                break
            try:
                at, tag, raw = lines.get(timeout=0.25)
            except queue.Empty:
                continue
            if raw is None:
                open_streams -= 1
                continue
            if tag == "err":
                tail.append(raw)
                tail_size += len(raw)
                while tail_size > STDERR_KEEP and tail:
                    tail_size -= len(tail.popleft())
                continue
            last = at
            try:
                item = json.loads(raw.decode("utf-8", "replace"))
            except ValueError:
                item = None
            if not isinstance(item, dict):
                record["stray_lines"] += 1
                continue
            kind = item.get("type")
            if kind == "header" and record["header"] is None:
                record["header"] = item
                record["spawn_to_header_ms"] = round(1000.0 * (at - began), 1)
            elif kind == "unavailable" and record["header"] is None:
                record["unavailable"] = str(item.get("reason", "unavailable"))
            elif kind == "sample" and isinstance(item.get("index"), int) and 0 <= item["index"] < len(paths):
                item["arrival_ms"] = round(1000.0 * (at - began), 1)
                seen.setdefault(item["index"], item)
            elif kind == "usage" and record["started_programs"] is None:
                record["started_programs"] = {key: item.get(key) for key in ("cpu_user_s", "cpu_sys_s", "peak_rss_mb")}
        code, sig, user, kernel, peak = _reap(proc, grace_s=10.0)
        started = record["started_programs"]
        if started:
            user, kernel, peak = _plus(user, started["cpu_user_s"]), _plus(kernel, started["cpu_sys_s"]), _larger(peak, started["peak_rss_mb"])
        record["wall_ms"] = round(1000.0 * (time.monotonic() - began), 1)
        proc.stdout.close()
        proc.stderr.close()
    record["exit_code"], record["signal"] = code, sig
    record["cpu_user_s"] = None if user is None else round(user, 3)
    record["cpu_sys_s"] = None if kernel is None else round(kernel, 3)
    record["peak_rss_mb"] = None if peak is None else round(peak, 1)
    record["stderr_tail"] = b"".join(tail).decode("utf-8", "replace")[-STDERR_KEEP:]
    for index in range(len(paths)):
        item = seen.get(index)
        if item is None:
            why = "unavailable" if record["unavailable"] else "missing"
            item = _missing(index, why)
        item["path"] = os.path.basename(paths[index])
        record["results"].append(item)
    return record


def _number(value):
    return value if isinstance(value, (int, float)) and not isinstance(value, bool) and value >= 0 else None


def _plus(own, theirs):
    """A total that is unknown when either part is, never a guess."""
    own, theirs = _number(own), _number(theirs)
    return None if own is None or theirs is None else own + theirs


def _larger(own, theirs):
    own, theirs = _number(own), _number(theirs)
    return None if own is None or theirs is None else max(own, theirs)


def _missing(index, status):
    return {"type": "sample", "index": index, "status": status, "text": "", "first_partial_ms": None, "final_ms": None, "partials": 0}
