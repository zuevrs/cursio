"""What the two adapters of the local engine share: the pins, a file digest and the check of the model file.

Nothing here downloads anything. A model that is not staged, or has another size than the pinned one, is a
gap with a code, never something to fetch or to run anyway.
"""

import hashlib
import json
import os

HERE = os.path.dirname(os.path.abspath(__file__))
SUPPORTED = ("ru", "en")


def pins():
    with open(os.path.join(os.path.dirname(HERE), "pins.json"), encoding="utf-8") as handle:
        return json.load(handle)


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def first_line(error):
    """One short line that says what went wrong; an empty message falls back to the kind of error."""
    lines = str(error).strip().splitlines()
    return (lines[0] if lines else type(error).__name__)[:300]


def language_gap(lang):
    """`(reason, gap)` when the pinned model was not set up for this language, else None."""
    if lang in SUPPORTED:
        return None
    return "the pinned model is tested for %s only" % "/".join(SUPPORTED), "language_unsupported"


def model_gap(model, expect_size, details):
    """`(reason, gap)` when the model file is missing or is not the pinned size, else None; fills `details`."""
    if not model or not os.path.isfile(model):
        return "the model file is not staged here", "model_not_staged"
    want = expect_size or pins()["model"]["size"]
    got = os.path.getsize(model)
    details["model_bytes"] = got
    if got != want:
        return "the model file has %d bytes; the pinned one has %d" % (got, want), "model_wrong_size"
    return None
