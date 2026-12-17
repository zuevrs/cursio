"""The synthetic speech corpus: the phrases, how they are rendered and how a copy is checked.

The phrases live in `corpus/phrases.json`. Audio is made on a Mac with the system voices (`say`)
and is never committed: a voice is Apple's, and the same phrase can sound a little different on
another system version. What is committed is the recipe and `corpus/corpus.lock.json`, the digest of
every file that the recipe made on the system that it names. A copy of the audio that is moved to
another computer is checked against the lock before it is used.

The audio files carry opaque ids. The folder that a runner is given holds the audio and a manifest
without any expected text, so no engine and no adapter can see an answer.
"""

import hashlib
import json
import os
import platform
import subprocess
import sys
import tempfile

import hostinfo
import wavtools

HERE = os.path.dirname(os.path.abspath(__file__))
PHRASES = os.path.join(HERE, "corpus", "phrases.json")
LOCK = os.path.join(HERE, "corpus", "corpus.lock.json")

# What a voice does at the joint of two of its segments when the phrase asks for no pause.
JOIN_MS = 80
# Speech at a level below this is not speech: the voice gave nothing.
MIN_SPEECH_DBFS = -45.0
KINDS = {"plain", "pause", "numbers", "correction", "command", "agent", "noisy", "silence"}
BUCKETS = {"ru", "en", "mix", "any"}
SPLITS = {"dev", "heldout"}
KEEP_KINDS = {"command", "path", "file", "agent", "number", "version"}


def load(path=PHRASES):
    """The phrase file as a dict, checked: a fault is a `ValueError` that lists every problem."""
    with open(path, encoding="utf-8") as handle:
        doc = json.load(handle)
    problems = check(doc)
    if problems:
        raise ValueError("phrases are not valid:\n" + "\n".join(problems))
    return doc


def check(doc):
    """The problems of a phrase document, as sentences; an empty list is a valid one."""
    problems = []
    voices = doc.get("voices", {})
    seen = set()
    for phrase in doc.get("phrases", []):
        pid = phrase.get("id", "?")
        if pid in seen:
            problems.append("%s: the id is used twice" % pid)
        seen.add(pid)
        if phrase.get("split") not in SPLITS:
            problems.append("%s: split must be one of %s" % (pid, sorted(SPLITS)))
        if phrase.get("lang") not in BUCKETS:
            problems.append("%s: lang must be one of %s" % (pid, sorted(BUCKETS)))
        if phrase.get("kind") not in KINDS:
            problems.append("%s: kind must be one of %s" % (pid, sorted(KINDS)))
        if "silence_ms" in phrase:
            if phrase.get("say"):
                problems.append("%s: a silence has no words" % pid)
        else:
            say = phrase.get("say") or []
            if not any(tag != "pause" for tag, _ in say):
                problems.append("%s: nothing is said" % pid)
            for tag, value in say:
                if tag == "pause":
                    if not isinstance(value, int) or not 0 < value <= 5000:
                        problems.append("%s: a pause is 1 to 5000 ms" % pid)
                elif tag not in voices:
                    problems.append("%s: no voice tagged %s" % (pid, tag))
                elif not isinstance(value, str) or not value.strip():
                    problems.append("%s: an empty segment" % pid)
        for kind, written in phrase.get("keep", []):
            if kind not in KEEP_KINDS or not written:
                problems.append("%s: a bad item to keep: %s" % (pid, [kind, written]))
        for pair in phrase.get("numbers", []):
            if len(pair) != 2 or not all(isinstance(part, str) and part for part in pair):
                problems.append("%s: a number is [spoken, digits]" % pid)
    return problems


def system_say(voice, text, say="say"):
    """The samples of `text` spoken by `voice`, from the system's own `say`."""
    with tempfile.TemporaryDirectory() as folder:
        out = os.path.join(folder, "segment.wav")
        subprocess.run(
            [say, "-v", voice, "--file-format=WAVE", "--data-format=LEI16@16000", "-o", out, "-f", "-"],
            input=text.encode("utf-8"),
            check=True,
            capture_output=True,
            timeout=120,
        )
        samples, rate = wavtools.read(out)
    if rate != wavtools.RATE:
        raise ValueError("the voice %s gave %d Hz, not %d" % (voice, rate, wavtools.RATE))
    return samples


def render(phrase, doc, speak=system_say):
    """The samples of one phrase: a lead, its words and pauses, a tail, and the noise it asks for."""
    pid = phrase["id"]
    samples = wavtools.silence(0)
    if "silence_ms" in phrase:
        samples.extend(wavtools.silence(phrase["silence_ms"]))
    else:
        samples.extend(wavtools.silence(doc.get("lead_ms", 350)))
        previous_was_voice = False
        for tag, value in phrase["say"]:
            if tag == "pause":
                samples.extend(wavtools.silence(value))
                previous_was_voice = False
                continue
            if previous_was_voice:
                samples.extend(wavtools.silence(JOIN_MS))
            segment = speak(doc["voices"][tag], value)
            if wavtools.rms_dbfs(segment) < MIN_SPEECH_DBFS:
                raise ValueError("%s: the voice %s gave no speech for %r" % (pid, doc["voices"][tag], value))
            samples.extend(segment)
            previous_was_voice = True
        samples.extend(wavtools.silence(doc.get("tail_ms", 600)))
    if "noise_dbfs" in phrase:
        seed = int(hashlib.sha256(pid.encode("utf-8")).hexdigest()[:8], 16)
        samples = wavtools.mix(samples, wavtools.noise(len(samples), phrase["noise_dbfs"], seed))
    return samples


def build(out_dir, doc=None, speak=system_say, only=None):
    """Renders the corpus into `out_dir/audio` and writes `out_dir/manifest.json`. Returns the manifest.

    The manifest says nothing about what was spoken: an id, a file, the bucket, the kind, the split,
    the length and the digest."""
    doc = doc or load()
    audio = os.path.join(out_dir, "audio")
    os.makedirs(audio, exist_ok=True)
    samples = []
    for phrase in doc["phrases"]:
        if only and phrase["id"] not in only:
            continue
        path = os.path.join(audio, phrase["id"] + ".wav")
        wavtools.write(path, render(phrase, doc, speak))
        samples.append(
            {
                "id": phrase["id"],
                "file": "audio/%s.wav" % phrase["id"],
                "lang": phrase["lang"],
                "kind": phrase["kind"],
                "split": phrase["split"],
                "duration_ms": round(wavtools.duration_ms(path), 1),
                "sha256": wavtools.sha256(path),
            }
        )
    manifest = {"version": 1, "rate": wavtools.RATE, "samples": samples}
    with open(os.path.join(out_dir, "manifest.json"), "w", encoding="utf-8") as handle:
        json.dump(manifest, handle, ensure_ascii=False, indent=1)
        handle.write("\n")
    return manifest


def system_name():
    """The system that made a corpus, for the lock: its name, version and build."""
    if sys.platform == "win32":
        return hostinfo.windows_name()  # `platform.platform()` asks WMI on Windows, which can hang
    build_number = ""
    try:
        build_number = subprocess.run(["sw_vers", "-buildVersion"], capture_output=True, text=True, timeout=10).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        pass
    version = platform.mac_ver()[0] or platform.platform()
    return ("macOS %s (%s)" % (version, build_number)) if build_number else "macOS %s" % version


def lock_for(manifest, phrases_path=None):
    """The lock of a manifest: the system, the voices, the digest of the phrases and of each file."""
    phrases_path = phrases_path or PHRASES
    with open(phrases_path, "rb") as handle:
        phrases_digest = hashlib.sha256(handle.read()).hexdigest()
    doc = load(phrases_path)
    return {
        "version": 1,
        "made_on": system_name(),
        "voices": doc["voices"],
        "phrases_sha256": phrases_digest,
        "files": {sample["id"]: sample["sha256"] for sample in manifest["samples"]},
    }


def verify(folder, lock_path=None, phrases_path=None):
    """The problems of a folder of audio against the lock: a missing file, a changed file, a changed phrase file.

    The folder holds `manifest.json` and `audio/`. An empty list means that every file is the one that was locked."""
    lock_path = lock_path or LOCK
    phrases_path = phrases_path or PHRASES
    if not os.path.isfile(lock_path):
        return ["there is no lock file yet; make one with `corpus build --write-lock`"]
    with open(lock_path, encoding="utf-8") as handle:
        lock = json.load(handle)
    problems = []
    with open(phrases_path, "rb") as handle:
        if hashlib.sha256(handle.read()).hexdigest() != lock["phrases_sha256"]:
            problems.append("the phrase file changed after the lock was made")
    for pid, digest in sorted(lock["files"].items()):
        path = os.path.join(folder, "audio", pid + ".wav")
        if not os.path.isfile(path):
            problems.append("%s: the file is missing" % pid)
        elif wavtools.sha256(path) != digest:
            problems.append("%s: the file is not the one that was locked" % pid)
    return problems
