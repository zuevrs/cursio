"""Small helpers for 16-bit mono WAV files at 16 kHz, standard library only."""

import array
import hashlib
import math
import random
import sys
import wave

RATE = 16000


def read(path):
    """The samples of a 16-bit mono WAV file as an `array('h')`, and its sample rate."""
    with wave.open(str(path), "rb") as handle:
        if handle.getsampwidth() != 2 or handle.getnchannels() != 1:
            raise ValueError("%s is not 16-bit mono" % path)
        rate = handle.getframerate()
        samples = array.array("h")
        samples.frombytes(handle.readframes(handle.getnframes()))
    if sys.byteorder == "big":
        samples.byteswap()
    return samples, rate


def write(path, samples):
    """Writes `samples` as a 16 kHz mono WAV file with a plain 44-byte header."""
    data = array.array("h", samples)
    if sys.byteorder == "big":
        data.byteswap()
    with wave.open(str(path), "wb") as handle:
        handle.setnchannels(1)
        handle.setsampwidth(2)
        handle.setframerate(RATE)
        handle.writeframes(data.tobytes())


def silence(ms):
    """`ms` milliseconds of digital silence."""
    return array.array("h", bytes(2 * (ms * RATE // 1000)))


def noise(count, dbfs, seed):
    """`count` samples of white noise at `dbfs` (RMS, 0 is full scale), the same for the same `seed`."""
    rng = random.Random(seed)
    sigma = 32768.0 * 10 ** (dbfs / 20.0)
    return array.array("h", (max(-32768, min(32767, int(rng.gauss(0.0, sigma)))) for _ in range(count)))


def mix(first, second):
    """The sum of two equally long sample runs, kept inside the range of 16 bits."""
    if len(first) != len(second):
        raise ValueError("runs of different length")
    return array.array("h", (max(-32768, min(32767, a + b)) for a, b in zip(first, second)))


def rms_dbfs(samples):
    """The level of `samples` in dB below full scale; `-inf` for silence."""
    if not len(samples):
        return float("-inf")
    power = sum(s * s for s in samples) / len(samples)
    if power == 0:
        return float("-inf")
    return 10.0 * math.log10(power / (32768.0 * 32768.0))


def duration_ms(path):
    """The length of a WAV file in milliseconds, from its header."""
    with wave.open(str(path), "rb") as handle:
        return 1000.0 * handle.getnframes() / handle.getframerate()


def sha256(path):
    """The SHA-256 of a file, as hex."""
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()
