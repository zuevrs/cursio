#!/usr/bin/env python3
"""Unit tests of the speech comparison tools. Run: python3 tools/speech_compare/test_speech_compare.py

They use no real recognizer and no system voice: audio is a made-up tone, engines are stand-ins, and the
adapter of the local engine is run against a stand-in program that prints what the real one prints.
"""

import array
import contextlib
import io
import json
import math
import os
import platform
import re
import stat
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import corpus  # noqa: E402
import hostinfo  # noqa: E402
import measure  # noqa: E402
import report  # noqa: E402
import speech_compare  # noqa: E402
import stage  # noqa: E402
import textnorm  # noqa: E402
import wavtools  # noqa: E402

STANDIN = [sys.executable, "-B", os.path.join(HERE, "adapters", "standin.py")]
POSIX = os.name == "posix"


def tone(voice, text):
    """A made-up voice: 120 ms of tone for each word, loud enough to count as speech."""
    count = max(1, len(text.split())) * 1920
    return array.array("h", (int(8000 * math.sin(i * 0.2)) for i in range(count)))


def read_text(path):
    with open(path, encoding="utf-8") as handle:
        return handle.read()


def wav(path, seconds=0.2):
    wavtools.write(path, array.array("h", [1000] * int(16000 * seconds)))


class Normalization(unittest.TestCase):
    def same(self, spoken, written, numbers=None):
        self.assertEqual(textnorm.canon(spoken, numbers), textnorm.canon(written, numbers), (spoken, written))

    def test_spoken_symbols_meet_written_ones(self):
        self.same("Open the file S R C slash main dot R S now", "Open the file src/main.rs now.")
        self.same("readme dot M D", "README.md")
        self.same("cargo check dash dash release first", "cargo check --release first")
        self.same("git commit dash m", "git commit -m")
        self.same("Прочитай файл main точка rs", "Прочитай файл main.rs")

    def test_case_edges_and_the_letter_yo_do_not_count(self):
        self.same("Что ещё нужно?", "что еще нужно")
        self.same("«Запусти» тесты!", "запусти тесты")

    def test_numbers_of_a_phrase_are_digits_on_both_sides(self):
        numbers = [["восемь тысяч восемьдесят", "8080"], ["тридцать", "30"]]
        self.same("порт восемь тысяч восемьдесят и тридцать секунд", "порт 8080 и 30 секунд", numbers)
        version = [["ноль", "0"], ["один", "1"]]
        self.same("версия ноль точка один точка ноль", "Версия 0.1.0", version)

    def test_a_wrong_word_is_still_wrong(self):
        self.assertNotEqual(textnorm.canon("cargo test"), textnorm.canon("cargo tests"))
        self.assertNotEqual(textnorm.canon("src slash main dot rs"), textnorm.canon("src slash lib dot rs"))

    def test_the_paired_interval_is_the_gap_between_two_arms_on_the_same_clips(self):
        self.assertEqual(textnorm.paired_bootstrap([(2, 0, 5)] * 10), (0.4, 0.4))
        self.assertEqual(textnorm.paired_bootstrap([(1, 1, 5)] * 10), (0.0, 0.0))
        self.assertIsNone(textnorm.paired_bootstrap([]))
        clips = [(1, 0, 4), (0, 1, 4), (1, 0, 4), (0, 1, 4), (0, 0, 4), (0, 0, 4)]
        low, high = textnorm.paired_bootstrap(clips)
        self.assertLess(low, 0.0)
        self.assertGreater(high, 0.0)
        self.assertEqual(textnorm.paired_bootstrap(clips), textnorm.paired_bootstrap(clips))

    def test_edit_counts(self):
        self.assertEqual(textnorm.edit_counts(list("abc"), list("abc")), (0, 0, 0))
        self.assertEqual(textnorm.edit_counts(list("abc"), list("abd")), (1, 0, 0))
        self.assertEqual(textnorm.edit_counts(list("abc"), list("ac")), (0, 1, 0))
        self.assertEqual(textnorm.edit_counts(list("ac"), list("abc")), (0, 0, 1))
        self.assertEqual(textnorm.edit_counts([], list("ab")), (0, 0, 2))
        got = textnorm.score("open the file now", "open a file")
        self.assertEqual((got["words"], got["sub"], got["del"], got["ins"]), (4, 1, 1, 0))

    def test_keeping_is_exact_or_loose(self):
        self.assertTrue(textnorm.kept_exactly("cargo test", "Please run cargo test, then stop."))
        self.assertFalse(textnorm.kept_exactly("cargo test", "Please run cargo tests"))
        self.assertFalse(textnorm.kept_exactly("README.md", "open readme.md"))
        self.assertTrue(textnorm.kept_loosely("README.md", "open readme dot m d please"))
        self.assertFalse(textnorm.kept_loosely("README.md", "open the readme"))
        self.assertTrue(textnorm.kept_exactly("30", "в 30 секунд"))
        self.assertFalse(textnorm.kept_exactly("30", "в 300 секунд"))

    def test_statistics(self):
        self.assertEqual(textnorm.percentile([5, 1, 3, 2, 4], 0.5), 3)
        self.assertEqual(textnorm.percentile([1, 2, 3, 4], 0.95), 4)
        self.assertIsNone(textnorm.percentile([], 0.5))
        self.assertAlmostEqual(textnorm.error_rate([(1, 10), (3, 10)]), 0.2)
        self.assertIsNone(textnorm.error_rate([]))
        pairs = [(0, 10), (2, 10), (1, 10), (4, 10), (0, 10)]
        first = textnorm.bootstrap(pairs)
        self.assertEqual(first, textnorm.bootstrap(pairs))
        self.assertLessEqual(first[0], textnorm.error_rate(pairs))
        self.assertGreaterEqual(first[1], textnorm.error_rate(pairs))


class Phrases(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.doc = corpus.load()
        cls.phrases = cls.doc["phrases"]

    def test_the_committed_file_is_valid(self):
        self.assertEqual(corpus.check(self.doc), [])

    def test_what_must_survive_was_spoken(self):
        """A `keep` item that the voice never says could never be kept: a typo in the table would pass silently."""
        for phrase in self.phrases:
            for kind, written in phrase.get("keep", []):
                self.assertTrue(textnorm.kept_loosely(written, report.said(phrase), phrase.get("numbers")), "%s: %s is not in what is said" % (phrase["id"], written))

    def test_every_group_has_phrases_to_try_and_phrases_to_report(self):
        for bucket in ("ru", "en", "mix"):
            for split in ("dev", "heldout"):
                self.assertTrue([p for p in self.phrases if p["lang"] == bucket and p["split"] == split], (bucket, split))
        self.assertTrue([p for p in self.phrases if p["kind"] == "silence"])

    def test_no_phrase_is_in_both_splits(self):
        texts = {}
        for phrase in self.phrases:
            if "say" in phrase:
                texts.setdefault(report.said(phrase), set()).add(phrase["split"])
        self.assertTrue(all(len(splits) == 1 for splits in texts.values()))

    def test_russian_phrases_are_russian_and_english_ones_are_not(self):
        for phrase in self.phrases:
            if phrase["lang"] == "ru":
                self.assertTrue(re.search("[а-яё]", report.said(phrase), re.I), phrase["id"])
            if phrase["lang"] == "en":
                self.assertIsNone(re.search("[а-яё]", report.said(phrase), re.I), phrase["id"])

    def test_check_names_each_fault(self):
        bad = {"voices": {"ru": "X"}, "phrases": [{"id": "a", "split": "x", "lang": "ru", "kind": "plain", "say": [["fr", "bonjour"]]}, {"id": "a", "split": "dev", "lang": "ru", "kind": "plain", "say": [["pause", 100]]}]}
        problems = " ".join(corpus.check(bad))
        for part in ("used twice", "split must be", "no voice tagged fr", "nothing is said"):
            self.assertIn(part, problems)


class Audio(unittest.TestCase):
    def test_build_makes_files_a_manifest_without_words_and_a_lock_that_catches_a_change(self):
        with tempfile.TemporaryDirectory() as folder:
            doc = corpus.load()
            manifest = corpus.build(folder, doc, speak=tone, only={"ru_d1", "en_d2", "any_s1", "ru_n1"})
            self.assertEqual(len(manifest["samples"]), 4)
            raw = read_text(os.path.join(folder, "manifest.json"))
            self.assertNotIn("cargo", raw)
            self.assertNotIn("Добавь", raw)
            lock = os.path.join(folder, "lock.json")
            with open(lock, "w", encoding="utf-8") as handle:
                json.dump(corpus.lock_for(manifest), handle)
            full = corpus.verify(folder, lock_path=lock)
            self.assertEqual([line for line in full if "missing" not in line], [])
            with open(os.path.join(folder, "audio", "ru_d1.wav"), "ab") as handle:
                handle.write(b"\0\0")
            self.assertTrue(any("ru_d1" in line and "not the one" in line for line in corpus.verify(folder, lock_path=lock)))
            self.assertTrue(corpus.verify(folder, lock_path=os.path.join(folder, "none.json")))

    def test_the_same_phrase_makes_the_same_audio(self):
        doc = corpus.load()
        phrase = [p for p in doc["phrases"] if p["id"] == "en_n1"][0]
        first = corpus.render(phrase, doc, speak=tone)
        self.assertEqual(first, corpus.render(phrase, doc, speak=tone))

    def test_silence_is_silent_noise_is_at_its_level_and_speech_has_a_lead_and_a_tail(self):
        doc = corpus.load()
        by_id = {p["id"]: p for p in doc["phrases"]}
        quiet = corpus.render(by_id["any_s1"], doc, speak=tone)
        self.assertEqual(wavtools.rms_dbfs(quiet), float("-inf"))
        self.assertEqual(len(quiet), 3 * 16000)
        hiss = corpus.render(by_id["any_s3"], doc, speak=tone)
        self.assertAlmostEqual(wavtools.rms_dbfs(hiss), -40.0, delta=1.0)
        speech = corpus.render(by_id["ru_d2"], doc, speak=tone)
        lead = wavtools.rms_dbfs(speech[: 16000 * 3 // 10])
        self.assertEqual(lead, float("-inf"))
        pause_ms = by_id["ru_d2"]["say"][1][1]
        self.assertGreater(len(speech), 16 * (350 + pause_ms + 600))

    def test_a_voice_that_gives_nothing_is_an_error_not_a_quiet_file(self):
        doc = corpus.load()
        phrase = [p for p in doc["phrases"] if p["id"] == "ru_d1"][0]
        with self.assertRaises(ValueError):
            corpus.render(phrase, doc, speak=lambda voice, text: array.array("h", [0] * 16000))


class Runner(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.paths = []
        for name in ("a", "b", "c"):
            path = os.path.join(self.folder.name, name + ".wav")
            wav(path)
            self.paths.append(path)
        self.script = os.path.join(self.folder.name, "script.json")
        with open(self.script, "w", encoding="utf-8") as handle:
            json.dump({"a": "text a", "b": "text b", "c": "text c"}, handle)

    def run_standin(self, *extra, **limits):
        return measure.run(STANDIN + ["--script", self.script] + list(extra), "en", self.paths, **limits)

    def test_a_good_run_reports_every_sample_and_what_only_an_observer_can_say(self):
        record = self.run_standin("--partials")
        self.assertEqual([item["status"] for item in record["results"]], ["ok"] * 3)
        self.assertEqual([item["text"] for item in record["results"]], ["text a", "text b", "text c"])
        self.assertEqual(record["header"]["provenance"], "simulated")
        self.assertEqual(record["exit_code"], 0)
        self.assertFalse(record["timed_out"])
        self.assertIsNotNone(record["spawn_to_header_ms"])
        arrivals = [item["arrival_ms"] for item in record["results"]]
        self.assertEqual(arrivals, sorted(arrivals))
        self.assertIsNotNone(record["results"][0]["first_partial_ms"])
        if POSIX:
            self.assertGreater(record["peak_rss_mb"], 1.0)
            self.assertGreaterEqual(record["cpu_user_s"], 0.0)

    def test_a_failed_sample_is_a_failure_and_the_run_goes_on(self):
        record = self.run_standin("--fail", "b")
        self.assertEqual([item["status"] for item in record["results"]], ["ok", "error", "ok"])
        self.assertEqual(record["results"][1]["error"], "asked to fail")

    def test_a_program_that_dies_leaves_the_rest_missing_and_is_not_retried(self):
        record = self.run_standin("--crash-after", "1")
        self.assertEqual([item["status"] for item in record["results"]], ["ok", "missing", "missing"])
        self.assertEqual(record["exit_code"], 3)

    def test_a_program_that_hangs_is_stopped_and_says_so(self):
        record = self.run_standin("--hang-after", "1", idle_s=1.5)
        self.assertTrue(record["timed_out"])
        self.assertEqual([item["status"] for item in record["results"]], ["ok", "missing", "missing"])
        self.assertLess(record["wall_ms"], 15000)

    def test_an_engine_that_is_not_here_makes_every_sample_unavailable(self):
        record = self.run_standin("--unavailable", "no model")
        self.assertEqual(record["unavailable"], "no model")
        self.assertEqual({item["status"] for item in record["results"]}, {"unavailable"})
        found = measure.probe(STANDIN + ["--unavailable", "no model"], "en")
        self.assertFalse(found["available"])

    def test_a_program_that_does_not_exist_is_unavailable_not_a_crash(self):
        record = measure.run([os.path.join(self.folder.name, "nothing-here")], "en", self.paths)
        self.assertIn("did not start", record["unavailable"])
        found = measure.probe([os.path.join(self.folder.name, "nothing-here")], "en")
        self.assertFalse(found["available"])

    def test_lines_that_are_not_protocol_are_counted_and_ignored(self):
        record = self.run_standin("--stray")
        self.assertEqual(record["stray_lines"], 1)
        self.assertEqual([item["status"] for item in record["results"]], ["ok"] * 3)

    def test_an_adapter_sees_only_a_few_neutral_variables(self):
        os.environ["SPEECH_COMPARE_TEST_SECRET"] = "x"
        self.addCleanup(os.environ.pop, "SPEECH_COMPARE_TEST_SECRET", None)
        env = measure.clean_env({"ONE": "1"})
        self.assertNotIn("SPEECH_COMPARE_TEST_SECRET", env)
        self.assertEqual(env["ONE"], "1")
        self.assertTrue(set(env) <= set(measure.SAFE_ENV) | {"ONE"})


class Stage(unittest.TestCase):
    def pins(self, size, digest, factor=2.0):
        return {"stage": {"assets": [{"id": "model", "path": "m.gguf", "size": size, "sha256": digest}], "free_space_factor": factor}}

    def test_a_pinned_file_is_checked_for_presence_size_and_digest(self):
        with tempfile.TemporaryDirectory() as folder:
            path = os.path.join(folder, "m.gguf")
            self.assertEqual(stage.verify(folder, self.pins(4, "0" * 64))["rows"][0]["status"], "missing")
            with open(path, "wb") as handle:
                handle.write(b"data")
            digest = wavtools.sha256(path)
            self.assertEqual(stage.verify(folder, self.pins(4, digest))["rows"][0]["status"], "ok")
            self.assertEqual(stage.verify(folder, self.pins(5, digest))["rows"][0]["status"], "wrong size")
            self.assertEqual(stage.verify(folder, self.pins(4, "0" * 64))["rows"][0]["status"], "wrong digest")

    def test_room_is_checked_for_what_is_missing(self):
        with tempfile.TemporaryDirectory() as folder:
            self.assertTrue(stage.verify(folder, self.pins(10, "0" * 64))["room"])
            self.assertFalse(stage.verify(folder, self.pins(10**18, "0" * 64))["room"])
            self.assertTrue(stage.verify(os.path.join(folder, "not", "yet"), self.pins(10, "0" * 64))["room"])

    def test_the_pins_agree_with_themselves(self):
        pins = stage.load_pins()
        model = pins["model"]
        self.assertRegex(model["sha256"], r"^[0-9a-f]{64}$")
        self.assertRegex(pins["engine"]["commit"], r"^[0-9a-f]{40}$")
        self.assertIn(model["revision"], model["url"])
        self.assertTrue(model["url"].endswith(model["file"]))
        asset = pins["stage"]["assets"][0]
        self.assertEqual((asset["size"], asset["sha256"], asset["path"]), (model["size"], model["sha256"], model["file"]))
        self.assertTrue({"ru", "en"} <= set(model["languages"]))
        text = "\n".join(stage.plan("/x", pins))
        self.assertIn(model["sha256"], text)
        self.assertIn("curl", text)
        for package in pins["engine"]["python_route"]["packages"]:
            self.assertIn(package, text)
        self.assertIn("--no-index", text)
        self.assertNotIn("--no-index", "\n".join(stage.plan("/x", pins)).split("pip download")[0])


@unittest.skipUnless(POSIX, "the stand-in program is a script")
class LocalEngineAdapter(unittest.TestCase):
    """The adapter of the local engine, against a program that prints what the real command line prints."""

    FAKE = (
        "#!%s\n"
        "import json, sys\n"
        "args = sys.argv[1:]\n"
        "paths = [l.strip() for l in open(args[args.index('--batch') + 1]) if l.strip()]\n"
        "print(json.dumps({'type': 'batch_header', 'load_ms': 12.5}), flush=True)\n"
        "for p in paths:\n"
        "    if p.endswith('bad.wav'):\n"
        "        print(json.dumps({'file': p, 'text': '', 'error': 'wav: not 16 kHz'}), flush=True)\n"
        "    else:\n"
        "        print(json.dumps({'file': p, 'text': ' heard ' + p.split('/')[-1] + ' ', 'mel_ms': 1.0, 'encode_ms': 2.0, 'decode_ms': 3.0}), flush=True)\n"
    ) % sys.executable

    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.cli = os.path.join(self.folder.name, "fake-cli")
        with open(self.cli, "w", encoding="utf-8") as handle:
            handle.write(self.FAKE)
        os.chmod(self.cli, os.stat(self.cli).st_mode | stat.S_IXUSR)
        self.model = os.path.join(self.folder.name, "m.gguf")
        with open(self.model, "wb") as handle:
            handle.write(b"12345")
        self.paths = []
        for name in ("one.wav", "bad.wav"):
            path = os.path.join(self.folder.name, name)
            wav(path)
            self.paths.append(path)

    def argv(self, model=None, size=5):
        return [sys.executable, "-B", os.path.join(HERE, "adapters", "transcribe_cli.py"), "--cli", self.cli, "--model", model or self.model, "--expect-size", str(size)]

    def test_samples_texts_errors_and_load_time_come_through(self):
        record = measure.run(self.argv(), "ru", self.paths)
        self.assertEqual(record["header"]["provenance"], "native")
        self.assertEqual(record["header"]["load_ms"], 12.5)
        self.assertEqual([item["status"] for item in record["results"]], ["ok", "error"])
        self.assertEqual(record["results"][0]["text"], "heard one.wav")
        self.assertEqual(record["results"][0]["engine_ms"], 6.0)
        self.assertIn("not 16 kHz", record["results"][1]["error"])
        self.assertIsNone(record["results"][0]["first_partial_ms"])

    def test_a_missing_model_or_a_model_of_another_size_is_not_run(self):
        absent = measure.probe(self.argv(model=os.path.join(self.folder.name, "none.gguf")), "ru")
        self.assertFalse(absent["available"])
        self.assertIn("not staged", absent["reason"])
        wrong = measure.probe(self.argv(size=6), "ru")
        self.assertFalse(wrong["available"])
        self.assertIn("5 bytes", wrong["reason"])
        record = measure.run(self.argv(size=6), "ru", self.paths)
        self.assertEqual({item["status"] for item in record["results"]}, {"unavailable"})

    def test_a_language_the_model_was_not_pinned_for_is_not_run(self):
        self.assertFalse(measure.probe(self.argv(), "de")["available"])

    def test_the_probe_names_the_program_by_digest(self):
        found = measure.probe(self.argv(), "en")
        self.assertTrue(found["available"])
        self.assertRegex(found["details"]["cli_sha256"], r"^[0-9a-f]{64}$")


FAKE_BINDING = '''\
import json, os
_set = json.load(open(os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "fake.json")))
__version__ = "0.6.0"
def native_version(): return _set["version"]
def native_commit(): return _set["commit"]
def library_path(): return os.path.abspath(__file__)
def backend_available(name): return name in ("auto", "cpu")
class _Timings:
    mel_ms, encode_ms, decode_ms, load_ms = 1.0, 2.0, 3.0, 0.0
class _Result:
    def __init__(self, text): self.text, self.timings = text, _Timings()
class _Caps:
    languages = tuple(_set["languages"])
class _Session:
    def run(self, pcm, language=None, timestamps="auto"):
        if len(pcm) == _set["bad_len"]:
            raise RuntimeError("the engine said no\\nand more words")
        return _Result(" heard %d samples in %s " % (len(pcm), language))
    def close(self): pass
class Model:
    arch, variant, capabilities = "parakeet", "tdt", _Caps()
    def __init__(self, path, backend="auto", metadata_only=False):
        if open(path, "rb").read(4) != b"GGUF":
            raise ValueError("gguf load error (status 4)")
    def session(self, n_threads=0): return _Session()
    def close(self): pass
    def __enter__(self): return self
    def __exit__(self, *exc): self.close()
'''


class PythonBindingAdapter(unittest.TestCase):
    """The adapter of the engine's Python binding, against a package that has the shape of the real one."""

    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.site = os.path.join(self.folder.name, "site")
        os.makedirs(os.path.join(self.site, "transcribe_cpp"))
        with open(os.path.join(self.site, "transcribe_cpp", "__init__.py"), "w", encoding="utf-8") as handle:
            handle.write(FAKE_BINDING)
        self.settings(version="0.6.0", commit="fcdf11c", languages=["en", "ru"], bad_len=1600)
        self.model = os.path.join(self.folder.name, "m.gguf")
        with open(self.model, "wb") as handle:
            handle.write(b"GGUF" + bytes(8))
        self.paths = []
        for name, seconds in (("one.wav", 0.2), ("bad.wav", 0.1)):
            path = os.path.join(self.folder.name, name)
            wav(path, seconds)
            self.paths.append(path)

    def settings(self, **values):
        with open(os.path.join(self.site, "fake.json"), "w", encoding="utf-8") as handle:
            json.dump(values, handle)

    def argv(self, site=None, model=None):
        return [sys.executable, "-B", os.path.join(HERE, "adapters", "transcribe_py.py"), "--site", site or self.site, "--model", model or self.model, "--expect-size", "12"]

    def test_samples_texts_errors_and_the_engine_commit_come_through(self):
        record = measure.run(self.argv(), "en", self.paths)
        self.assertEqual(record["header"]["provenance"], "native")
        self.assertIn("fcdf11c", record["header"]["engine"])
        self.assertTrue(record["header"]["details"]["commit_matches_pin"])
        self.assertEqual([item["status"] for item in record["results"]], ["ok", "error"])
        self.assertEqual(record["results"][0]["text"], "heard 3200 samples in en")
        self.assertEqual(record["results"][0]["engine_ms"], 6.0)
        self.assertEqual(record["results"][1]["error"], "the engine said no")
        self.assertIsNone(record["results"][0]["first_partial_ms"])

    def test_the_probe_names_the_library_by_digest_and_reads_the_model_header(self):
        found = measure.probe(self.argv(), "ru")
        self.assertTrue(found["available"], found)
        self.assertRegex(found["details"]["library_sha256"], r"^[0-9a-f]{64}$")
        self.assertEqual((found["details"]["arch"], found["details"]["native_version"]), ("parakeet", "0.6.0"))

    def test_each_thing_that_is_missing_is_a_gap_with_its_own_code(self):
        self.assertEqual(measure.probe(self.argv(site=os.path.join(self.folder.name, "nowhere")), "en")["gap"], "engine_missing")
        self.assertEqual(measure.probe(self.argv(), "de")["gap"], "language_unsupported")
        absent = measure.probe(self.argv(model=os.path.join(self.folder.name, "none.gguf")), "en")
        self.assertEqual(absent["gap"], "model_not_staged")
        self.settings(version="0.5.9", commit="fcdf11c", languages=["en", "ru"], bad_len=0)
        self.assertEqual(measure.probe(self.argv(), "en")["gap"], "engine_wrong_version")
        self.settings(version="0.6.0", commit="fcdf11c", languages=["en"], bad_len=0)
        self.assertEqual(measure.probe(self.argv(), "ru")["gap"], "language_unsupported")
        self.settings(version="0.6.0", commit="fcdf11c", languages=["en", "ru"], bad_len=0)
        broken = os.path.join(self.folder.name, "broken.gguf")
        with open(broken, "wb") as handle:
            handle.write(bytes(12))
        self.assertEqual(measure.probe(self.argv(model=broken), "en")["gap"], "model_unreadable")
        record = measure.run(self.argv(model=broken), "en", self.paths)
        self.assertEqual({item["status"] for item in record["results"]}, {"unavailable"})

    def test_a_commit_that_is_not_the_pinned_one_is_flagged_not_hidden(self):
        self.settings(version="0.6.0", commit="1234567", languages=["en", "ru"], bad_len=0)
        found = measure.probe(self.argv(), "en")
        self.assertTrue(found["available"])
        self.assertFalse(found["details"]["commit_matches_pin"])
        self.assertEqual(found["details"]["native_commit"], "1234567")

    def test_the_adapter_is_one_of_the_named_presets(self):
        argv = speech_compare.adapter_argv("transcribe-py", ["--model", "x"], None)
        self.assertTrue(argv[2].endswith("transcribe_py.py"))
        self.assertEqual(argv[-2:], ["--model", "x"])


class EndToEnd(unittest.TestCase):
    """The whole path with stand-ins: audio, a run, a results file, a score."""

    def test_perfect_answers_score_zero_errors_and_the_report_says_plumbing_only(self):
        with tempfile.TemporaryDirectory() as folder:
            doc = corpus.load()
            manifest = corpus.build(folder, doc, speak=tone)
            lock = os.path.join(folder, "lock.json")
            with open(lock, "w", encoding="utf-8") as handle:
                json.dump(corpus.lock_for(manifest), handle)
            script = os.path.join(folder, "script.json")
            with open(script, "w", encoding="utf-8") as handle:
                json.dump({p["id"]: report.said(p) for p in doc["phrases"]}, handle, ensure_ascii=False)
            out = os.path.join(folder, "results.json")
            saved = corpus.LOCK
            corpus.LOCK = lock
            self.addCleanup(setattr, corpus, "LOCK", saved)
            code = speech_compare.main(
                ["run", "--audio", folder, "--adapter", "standin", "--adapter-args", "--partials --script " + script, "--label", "stand-in", "--out", out, "--cold", "1", "--passes", "2"]
            )
            self.assertEqual(code, 0)
            results = json.loads(read_text(out))
            arm = results["arms"]["stand-in"]
            self.assertEqual(arm["provenance"], "simulated")
            self.assertEqual({run["mode"] for run in arm["runs"]}, {"cold", "warm"})
            self.assertEqual(arm["probes"]["ru"]["available"], True)
            phrases = {p["id"]: p for p in doc["phrases"]}
            summary = report.summarize_arm(arm, phrases)
            for key, cell in summary["scores"].items():
                if cell["samples"]:
                    self.assertEqual(cell["wer"], 0.0, key)
                    self.assertEqual(cell["failed"], 0, key)
                    for kind, (exact, loose, total) in cell["keep"].items():
                        self.assertEqual(loose, total, (key, kind))
                else:
                    self.assertEqual(cell["silence_nonempty"], 0, key)
            self.assertEqual(summary["drift"]["ru"][0], 0)
            text = report.render(results, phrases, split="heldout")
            self.assertIn("PLUMBING ONLY", text)
            self.assertIn("| ru | ru | heldout |", text)
            self.assertIn("0.0%", text)

    def test_wrong_and_lost_answers_are_counted_and_a_missing_engine_is_unknown_not_zero(self):
        doc = corpus.load()
        phrases = {p["id"]: p for p in doc["phrases"]}
        said = report.said(phrases["en_h1"])
        good = {"index": 0, "id": "en_h1", "pass": 1, "status": "ok", "text": said, "final_ms": 10.0, "audio_ms": 5000.0}
        wrong = dict(good, id="en_h1", index=1, text="run get rebase main and then push the branch")
        lost = dict(good, id="en_h2", index=2, status="missing", text="")
        silent = {"index": 3, "id": "any_s2", "pass": 1, "status": "ok", "text": "thank you", "final_ms": 5.0, "audio_ms": 3000.0}
        record = {"mode": "warm", "lang": "en", "results": [good, wrong, lost, silent], "wall_ms": 1.0, "spawn_to_header_ms": 1.0, "header": {"provenance": "native"}, "cpu_user_s": 0.1, "cpu_sys_s": 0.0, "peak_rss_mb": 10.0, "timed_out": False, "exit_code": 0, "unavailable": None}
        summary = report.summarize_arm({"runs": [record]}, phrases)
        cell = summary["scores"][("en", "en", "heldout")]
        self.assertEqual((cell["samples"], cell["failed"], cell["ok"]), (3, 1, 2))
        self.assertGreater(cell["wer"], 0.0)
        self.assertEqual(cell["keep"]["command"], (1, 1, 2))
        self.assertEqual(cell["keep"]["file"], (0, 0, 1))
        quiet = summary["scores"][("en", "any", "heldout")]
        self.assertEqual((quiet["silence_nonempty"], quiet["silence_words"]), (1, 2))
        text = report.render({"meta": {}, "arms": {"nothing": {"adapter": "x", "probes": {"ru": {"available": False, "reason": "not here"}}, "runs": []}}}, phrases)
        self.assertIn("NOT available", text)
        self.assertIn("Nothing was run.", text)
        self.assertNotIn("PLUMBING ONLY", text)

    def test_a_recognizer_that_cannot_run_is_a_gap_and_the_others_are_scored_alone_then_side_by_side(self):
        """A built-in arm held back by system Dictation (a fixture says so; no setting is read or changed)."""
        doc = corpus.load()
        phrases = {p["id"]: p for p in doc["phrases"]}
        with tempfile.TemporaryDirectory() as folder:
            manifest = corpus.build(folder, doc, speak=tone)
            lock = os.path.join(folder, "lock.json")
            with open(lock, "w", encoding="utf-8") as handle:
                json.dump(corpus.lock_for(manifest), handle)
            saved = corpus.LOCK
            corpus.LOCK = lock
            self.addCleanup(setattr, corpus, "LOCK", saved)
            perfect = os.path.join(folder, "perfect.json")
            with open(perfect, "w", encoding="utf-8") as handle:
                json.dump({p["id"]: report.said(p) for p in doc["phrases"]}, handle, ensure_ascii=False)
            slipped = os.path.join(folder, "slipped.json")
            with open(slipped, "w", encoding="utf-8") as handle:
                answers = {p["id"]: report.said(p) for p in doc["phrases"]}
                answers["en_h1"] = "run get rebase main and then push the branch"
                json.dump(answers, handle, ensure_ascii=False)
            made = {}
            for label, script, more in (("local", perfect, ""), ("other", slipped, " --fail en_h2")):
                made[label] = os.path.join(folder, label + ".json")
                with contextlib.redirect_stdout(io.StringIO()):
                    code = speech_compare.main(
                        ["run", "--audio", folder, "--adapter", "standin", "--adapter-args", "--script " + script + more, "--label", label, "--out", made[label], "--cold", "0", "--passes", "1"]
                    )
                self.assertEqual(code, 0)
            arms = {label: json.loads(read_text(path))["arms"][label] for label, path in made.items()}
        reason = "system Dictation is turned off, so this recognizer cannot run; no setting is changed here"
        gap = {"available": False, "gap": "dictation_off", "reason": reason, "details": {"dictation": "off", "dictation_source": "fixture"}}
        arms["built-in"] = {"adapter": "mac-sfspeech", "provenance": "none", "probes": {"ru": gap, "en": gap}, "runs": []}
        text = report.render({"meta": {}, "arms": arms}, phrases, split="heldout")
        self.assertRegex(text, r"\| built-in \| en \| no \| unavailable \| dictation_off \|")
        self.assertIn("System Dictation is OFF (a test fixture said so", text)
        self.assertRegex(text, r"\| built-in \| ru \| no \| unavailable \| dictation_off \|")
        for label in ("local", "other"):
            self.assertRegex(text, r"\| %s \| en \| yes \| - \| - \|" % label)
        section = text.split("## Same clips")[1]
        self.assertNotIn("built-in", section)
        row = re.search(r"\| en \| local \| other \| (\d+) \| 1 \| 0\.0% \| ([0-9.]+)% \| ([+-][0-9.]+) to ([+-][0-9.]+) points \|", section)
        self.assertIsNotNone(row, section)
        self.assertGreater(float(row.group(2)), 0.0)
        self.assertLessEqual(float(row.group(3)), float(row.group(4)))

    def test_with_no_two_arms_on_the_same_clips_nothing_is_set_side_by_side(self):
        phrases = {p["id"]: p for p in corpus.load()["phrases"]}
        nothing = {"adapter": "x", "provenance": "none", "probes": {"en": {"available": False, "gap": "model_not_staged", "reason": "no model"}}, "runs": []}
        text = report.render({"meta": {}, "arms": {"a": nothing, "b": nothing}}, phrases)
        self.assertIn("model_not_staged", text)
        self.assertIn("Unknown: no two arms answered the same clips", text)

    def test_a_gap_is_unsupported_when_nothing_here_can_close_it_and_unavailable_otherwise(self):
        phrases = {p["id"]: p for p in corpus.load()["phrases"]}

        def probe(gap, **more):
            return dict({"available": False, "gap": gap, "reason": "why"}, **more)

        probes = {"ru": probe("language_unsupported"), "en": probe("asset_missing"), "de": probe("a_code_of_its_own", supported=False)}
        text = report.render({"meta": {}, "arms": {"x": {"adapter": "x", "probes": probes, "runs": []}}}, phrases)
        self.assertRegex(text, r"\| x \| ru \| no \| unsupported \| language_unsupported \|")
        self.assertRegex(text, r"\| x \| en \| no \| unavailable \| asset_missing \|")
        self.assertRegex(text, r"\| x \| de \| no \| unsupported \| a_code_of_its_own \|")

    def test_the_report_names_the_engine_and_flags_a_commit_that_is_not_the_pinned_one(self):
        phrases = {p["id"]: p for p in corpus.load()["phrases"]}

        def arm(matches):
            header = {"engine": "an engine at 1234567", "details": {"commit_matches_pin": matches, "native_commit": "1234567"}}
            run = {"mode": "warm", "lang": "en", "results": [], "header": header, "wall_ms": 1.0, "spawn_to_header_ms": 1.0, "cpu_user_s": 0.1, "cpu_sys_s": 0.0, "peak_rss_mb": 1.0, "timed_out": False, "exit_code": 0, "unavailable": None}
            return {"adapter": "x", "provenance": "native", "probes": {}, "runs": [run]}

        plain = report.render({"meta": {}, "arms": {"a": arm(True)}}, phrases)
        self.assertIn("Engine: an engine at 1234567.", plain)
        self.assertNotIn("NOTE: the engine's commit", plain)
        flagged = report.render({"meta": {}, "arms": {"a": arm(False)}}, phrases)
        self.assertIn("NOTE: the engine's commit is 1234567, which is not the pinned one.", flagged)

    def test_the_computer_is_named_once_when_it_is_the_same_and_under_each_arm_when_not(self):
        phrases = {p["id"]: p for p in corpus.load()["phrases"]}

        def arm(computer):
            return {"adapter": "x", "provenance": "native", "machine": computer, "probes": {}, "runs": []}

        same = report.render({"meta": {}, "arms": {"a": arm("Apple M4, macOS"), "b": arm("Apple M4, macOS")}}, phrases)
        self.assertEqual(same.count("Apple M4, macOS"), 1)
        apart = report.render({"meta": {}, "arms": {"a": arm("Apple M4, macOS"), "b": arm("Core i7, Windows")}}, phrases)
        self.assertEqual((apart.count("Apple M4, macOS"), apart.count("Core i7, Windows")), (1, 1))
        unnamed = report.render({"meta": {}, "arms": {"a": {"adapter": "x", "probes": {}, "runs": []}}}, phrases)
        self.assertIn("unknown", unnamed)


FAKE_SYSTEM_HELPER = '''\
import argparse, json, os, sys
parser = argparse.ArgumentParser()
parser.add_argument("-Recognizer")
parser.add_argument("-List")
args = parser.parse_args()
if os.environ.get("FAKE_HELPER_MODE") == "refuse":
    print(json.dumps({"type": "unavailable", "reason": "Windows does not list the recognizer " + args.Recognizer}), flush=True)
    sys.exit(0)
print(json.dumps({"type": "ready", "recognizer": args.Recognizer, "name": "Stand-in Recognizer", "culture": "en-US", "load_ms": 5.0}), flush=True)
if os.environ.get("FAKE_HELPER_MODE") == "heavy":
    import time
    block = bytearray(60 * 1024 * 1024)
    for offset in range(0, len(block), 4096):
        block[offset] = 1
    end = time.process_time() + 0.3
    while time.process_time() < end:
        pass
for index, path in enumerate(l.strip() for l in open(args.List, encoding="utf-8") if l.strip()):
    line = {"type": "sample", "index": index, "first_partial_ms": None, "partials": 0, "final_ms": 3.0}
    if os.path.basename(path).startswith("bad"):
        line.update({"status": "error", "text": "", "error": "the file would not play"})
    else:
        line.update({"status": "ok", "text": " heard " + os.path.basename(path) + " "})
    print(json.dumps(line), flush=True)
'''

WINDOWS_SPEECH_LANGUAGES = ["de-DE", "en-GB", "en-US", "fr-FR", "ja-JP"]  # a list of the shape of the real one: no Russian

SAYS_ITS_USAGE = '''\
import json, sys
if sys.argv[1] == "probe":
    print(json.dumps({"type": "probe", "engine": "usage", "available": True, "reason": "ok", "details": {}}))
else:
    print(json.dumps({"type": "header", "engine": "usage", "version": "1", "provenance": "simulated", "load_ms": 1.0}), flush=True)
    print(json.dumps({"type": "sample", "index": 0, "status": "ok", "text": "x", "first_partial_ms": None, "final_ms": 1.0, "partials": 0}), flush=True)
    print(json.dumps({"type": "usage", "cpu_user_s": %(user)s, "cpu_sys_s": 0.5, "peak_rss_mb": %(peak)s}), flush=True)
'''


class WindowsSystemAdapter(unittest.TestCase):
    """The system arm on Windows, against a fixture that stands in for the registry and a helper that prints what the real one prints."""

    ADAPTER = os.path.join(HERE, "adapters", "windows_sapi.py")

    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.helper = os.path.join(self.folder.name, "helper.py")
        with open(self.helper, "w", encoding="utf-8") as handle:
            handle.write(FAKE_SYSTEM_HELPER)
        self.paths = []
        for name in ("one.wav", "bad.wav"):
            path = os.path.join(self.folder.name, name)
            wav(path)
            self.paths.append(path)

    def fixture(self, tokens, languages=None):
        path = os.path.join(self.folder.name, "fixture.json")
        with open(path, "w", encoding="utf-8") as handle:
            json.dump({"tokens": tokens, "windows_languages": WINDOWS_SPEECH_LANGUAGES if languages is None else languages}, handle)
        return path

    def argv(self, fixture, helper=True):
        extra = ["--helper", '%s "%s"' % (sys.executable, self.helper)] if helper else []
        return [sys.executable, "-B", self.ADAPTER, "--fixture", fixture] + extra

    def test_a_language_that_no_list_of_windows_has_is_unsupported_and_one_that_is_listed_but_not_installed_is_unavailable(self):
        nothing = self.argv(self.fixture([]), helper=False)
        russian = measure.probe(nothing, "ru")
        english = measure.probe(nothing, "en")
        self.assertEqual((russian["available"], russian["gap"], russian.get("supported")), (False, "language_unsupported", False))
        self.assertEqual((english["available"], english["gap"], english.get("supported")), (False, "asset_missing", None))
        self.assertEqual(english["details"]["recognizers_listed"], 0)
        self.assertIn("fixture", english["details"])

    def test_only_a_desktop_recognizer_is_free_speech_and_a_recognizer_for_phrases_never_stands_in_for_it(self):
        phrases_only = [{"id": "MS-1033-80-TELE", "name": "Telephony", "languages": "409;9"}]
        found = measure.probe(self.argv(self.fixture(phrases_only), helper=False), "en")
        self.assertEqual((found["available"], found["gap"]), (False, "recognizer_unavailable"))
        self.assertIn("not free speech", found["reason"])
        desktop = [{"id": "MS-1033-80-DESK", "name": "Microsoft Speech Recognizer 8.0 for Windows (English - US)", "languages": "409;9"}]
        found = measure.probe(self.argv(self.fixture(desktop), helper=False), "en")
        self.assertTrue(found["available"], found)
        self.assertEqual(found["details"]["dictation_recognizers_for_language"], ["MS-1033-80-DESK"])
        # An English recognizer is not one for Russian, whatever the lists say.
        self.assertEqual(measure.probe(self.argv(self.fixture(desktop), helper=False), "ru")["gap"], "language_unsupported")

    def test_a_listed_russian_desktop_recognizer_would_be_taken_and_the_locale_numbers_are_read_as_hex(self):
        russian = [{"id": "MS-1049-80-DESK", "name": "Russian", "languages": "419;19"}]
        found = measure.probe(self.argv(self.fixture(russian, languages=WINDOWS_SPEECH_LANGUAGES + ["ru-RU"]), helper=False), "ru")
        self.assertTrue(found["available"], found)

    def test_the_samples_of_a_desktop_recognizer_come_through_and_a_stand_in_helper_is_called_simulated(self):
        desktop = [{"id": "MS-1033-80-DESK", "name": "US English", "languages": "409;9"}]
        record = measure.run(self.argv(self.fixture(desktop)), "en", self.paths)
        self.assertEqual(record["header"]["provenance"], "simulated")
        self.assertIn("MS-1033-80-DESK", record["header"]["engine"])
        self.assertIn("stand-in helper", record["header"]["engine"])
        self.assertEqual([item["status"] for item in record["results"]], ["ok", "error"])
        self.assertEqual(record["results"][0]["text"], "heard one.wav")
        self.assertEqual(record["results"][1]["error"], "the file would not play")
        self.assertEqual(record["exit_code"], 0)

    def test_what_a_program_that_an_adapter_started_cost_is_added_to_the_adapters_own_numbers_and_unknown_stays_unknown(self):
        def run_with(user, peak):
            script = os.path.join(self.folder.name, "usage_adapter.py")
            with open(script, "w", encoding="utf-8") as handle:
                handle.write(SAYS_ITS_USAGE % {"user": user, "peak": peak})
            return measure.run([sys.executable, "-B", script], "en", self.paths[:1])

        known = run_with("1.5", "4000.0")
        self.assertEqual(known["started_programs"], {"cpu_user_s": 1.5, "cpu_sys_s": 0.5, "peak_rss_mb": 4000.0})
        self.assertGreaterEqual(known["cpu_user_s"], 1.5)  # the adapter's own seconds are on top
        self.assertEqual(known["peak_rss_mb"], 4000.0)  # the larger of the two peaks
        unknown = run_with("None", "None")  # the script is Python: None is what it prints as null
        self.assertIsNone(unknown["cpu_user_s"])
        self.assertIsNone(unknown["peak_rss_mb"])
        self.assertEqual(unknown["started_programs"]["cpu_user_s"], None)

    @unittest.skipUnless(sys.platform == "win32", "Windows leaves the children out of the numbers of a process")
    def test_what_the_helper_really_cost_is_counted_and_not_lost_with_its_process(self):
        desktop = [{"id": "MS-1033-80-DESK", "name": "US English", "languages": "409;9"}]
        record = measure.run(self.argv(self.fixture(desktop)), "en", self.paths, env={"FAKE_HELPER_MODE": "heavy"})
        started = record["started_programs"]
        self.assertIsNotNone(started, record["stderr_tail"])
        self.assertGreaterEqual(started["peak_rss_mb"], 55.0)  # the helper holds 60 MB, the adapter itself far less
        self.assertGreaterEqual(started["cpu_user_s"] + started["cpu_sys_s"], 0.25)
        self.assertGreaterEqual(record["peak_rss_mb"], 55.0)
        self.assertGreaterEqual(record["cpu_user_s"] + record["cpu_sys_s"], 0.25)

    def test_a_language_without_a_recognizer_makes_every_sample_unavailable_and_no_helper_is_started(self):
        record = measure.run(self.argv(self.fixture([])), "ru", self.paths)
        self.assertEqual({item["status"] for item in record["results"]}, {"unavailable"})
        self.assertIn("ru is not among the 5 speech languages that Windows lists", record["unavailable"])
        self.assertIsNone(record["header"])

    def test_a_helper_that_refuses_or_does_not_exist_is_unavailable_not_a_crash(self):
        desktop = [{"id": "MS-1033-80-DESK", "name": "US English", "languages": "409;9"}]
        env = {"FAKE_HELPER_MODE": "refuse"}
        record = measure.run(self.argv(self.fixture(desktop)), "en", self.paths, env=env)
        self.assertIn("does not list the recognizer MS-1033-80-DESK", record["unavailable"])
        self.assertEqual({item["status"] for item in record["results"]}, {"unavailable"})
        missing = [sys.executable, "-B", self.ADAPTER, "--fixture", self.fixture(desktop), "--helper", os.path.join(self.folder.name, "nothing-here.exe")]
        record = measure.run(missing, "en", self.paths)
        self.assertIn("did not start", record["unavailable"])

    def test_the_report_tells_the_two_gaps_apart_and_scores_nothing_for_an_arm_that_cannot_run(self):
        phrases = {p["id"]: p for p in corpus.load()["phrases"]}
        argv = self.argv(self.fixture([]), helper=False)
        probes = {lang: measure.probe(argv, lang) for lang in ("ru", "en")}
        text = report.render({"meta": {}, "arms": {"windows-system": {"adapter": "windows-sapi", "provenance": "none", "probes": probes, "runs": []}}}, phrases, split="heldout")
        self.assertRegex(text, r"\| windows-system \| ru \| no \| unsupported \| language_unsupported \|")
        self.assertRegex(text, r"\| windows-system \| en \| no \| unavailable \| asset_missing \|")
        self.assertIn("Nothing was run.", text)

    def test_the_adapter_is_one_of_the_named_presets(self):
        argv = speech_compare.adapter_argv("windows-sapi", ["--fixture", "x"], None)
        self.assertTrue(argv[2].endswith("windows_sapi.py"))
        self.assertEqual(argv[-2:], ["--fixture", "x"])

    def test_the_system_arm_never_listens_goes_online_installs_or_writes(self):
        def code(path, comment):
            text = read_text(path)
            text = re.sub(r'""".*?"""', "", text, flags=re.S)
            return "\n".join(line for line in text.splitlines() if not line.strip().startswith(comment))

        helper = code(os.path.join(HERE, "adapters", "windows_sapi.ps1"), "#")
        self.assertIn("SetInputToWaveFile", helper)
        for word in ("SetInputToDefaultAudioDevice", "SetInputToAudioStream", "Windows.Media.SpeechRecognition", "Invoke-WebRequest", "Invoke-RestMethod", "Start-Process", "Add-WindowsCapability",
                     "Install-", "Set-ItemProperty", "New-Item", "Out-File", "Set-Content", "Add-Content", "Remove-Item", "Register-", "schtasks"):
            self.assertNotIn(word, helper)
        adapter = code(self.ADAPTER, "#")
        for word in ("HKEY_CURRENT_USER", "SetValueEx", "CreateKey", "DeleteKey", "KEY_WRITE", "KEY_SET_VALUE", "KEY_ALL_ACCESS", "Windows.Media.SpeechRecognition", "WIN32_", "wmic", "CIM"):
            self.assertNotIn(word, adapter)
        # The list of tokens, one token, its attributes and the list of languages: each opened for reading (KEY_READ, which is also the default).
        self.assertEqual(adapter.count("winreg.OpenKey("), 4)

    @unittest.skipUnless(sys.platform == "win32", "reads the registry of Windows")
    def test_this_computer_is_asked_through_the_registry_alone_and_answers_with_a_known_gap(self):
        began = time.monotonic()
        found = {lang: measure.probe([sys.executable, "-B", self.ADAPTER], lang) for lang in ("ru", "en")}
        self.assertLess(time.monotonic() - began, 30.0)  # a question that went through WMI could take minutes
        for record in found.values():
            self.assertIsInstance(record["details"]["recognizers_listed"], int, record)
            self.assertNotIn("fixture", record["details"])
            if record["available"]:
                self.assertTrue(record["details"]["dictation_recognizers_for_language"], record)
            else:
                self.assertIn(record["gap"], {"language_unsupported", "asset_missing", "recognizer_unavailable"}, record)

    @unittest.skipUnless(sys.platform == "win32", "the helper is PowerShell with System.Speech")
    def test_the_real_helper_says_unavailable_for_a_recognizer_that_windows_does_not_list(self):
        made_up = [{"id": "MS-9999-80-DESK", "name": "Made up", "languages": "409;9"}]
        record = measure.run(self.argv(self.fixture(made_up), helper=False), "en", self.paths, startup_s=120.0)
        self.assertIn("Windows does not list the recognizer MS-9999-80-DESK", record["unavailable"] or "", record["stderr_tail"])
        self.assertIsNone(record["header"])
        self.assertEqual({item["status"] for item in record["results"]}, {"unavailable"})

    @unittest.skipUnless(sys.platform == "win32", "the helper is PowerShell")
    def test_the_helper_reads_a_whole_file_phrase_by_phrase_against_an_engine_made_up_for_the_test(self):
        """No recognizer is needed: `ClipText` is given an object that answers the way System.Speech documents (a phrase, null for a rejected stretch, null at the end)."""
        script = os.path.join(self.folder.name, "made_up_engine.ps1")
        with open(script, "w", encoding="utf-8") as handle:
            handle.write(
                "param([string]$Helper, [string]$Clip)\n"
                ". $Helper -FunctionsOnly\n"
                "function Engine($steps) {\n"
                "    $engine = [pscustomobject]@{ Steps = (New-Object System.Collections.Queue); AudioPosition = [TimeSpan]::Zero; Opened = '' }\n"
                "    foreach ($step in $steps) { $engine.Steps.Enqueue($step) }\n"
                "    $engine | Add-Member -MemberType ScriptMethod -Name SetInputToWaveFile -Value { param($path) $this.Opened = $path }\n"
                "    $engine | Add-Member -MemberType ScriptMethod -Name Recognize -Value {\n"
                "        if ($this.Steps.Count -eq 0) { return $null }\n"
                "        $step = $this.Steps.Dequeue()\n"
                "        $this.AudioPosition = [TimeSpan]::FromSeconds($step.At)\n"
                "        if ($step.Fail) { throw 'the file would not play' }\n"
                "        if ($null -eq $step.Text) { return $null }\n"
                "        return [pscustomobject]@{ Text = $step.Text }\n"
                "    }\n"
                "    return $engine\n"
                "}\n"
                "function Case($name, $steps) {\n"
                "    try { Write-Output ('{0}=[{1}]' -f $name, (ClipText (Engine $steps) $Clip)) } catch { Write-Output ('{0}=error:{1}' -f $name, (FirstLine $_)) }\n"
                "}\n"
                # The file is 0.2 s long: a position of 0.2 is its end.
                "Case 'two_phrases' @(@{ At = 0.1; Text = 'hello' }, @{ At = 0.2; Text = 'world' })\n"
                "Case 'rejected_stretch_in_the_middle' @(@{ At = 0.05; Text = 'one' }, @{ At = 0.1; Text = $null }, @{ At = 0.2; Text = 'two' })\n"
                "Case 'null_at_the_end' @(@{ At = 0.1; Text = 'a' }, @{ At = 0.1; Text = $null })\n"
                "Case 'nothing_heard' @(@{ At = 0.2; Text = $null })\n"
                "Case 'stuck_on_nulls' @(1..10 | ForEach-Object { @{ At = 0.0; Text = $null } })\n"
                "Case 'first_call_fails' @(@{ At = 0.0; Fail = $true })\n"
                "Case 'later_call_fails' @(@{ At = 0.1; Text = 'kept' }, @{ At = 0.1; Fail = $true })\n"
            )
        shell = os.path.join(os.environ.get("SystemRoot", r"C:\Windows"), "System32", "WindowsPowerShell", "v1.0", "powershell.exe")
        done = subprocess.run(
            [shell, "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", script, "-Helper", os.path.join(HERE, "adapters", "windows_sapi.ps1"), "-Clip", self.paths[0]],
            capture_output=True, timeout=120, env=measure.clean_env(),
        )
        said = dict(line.split("=", 1) for line in done.stdout.decode("utf-8", "replace").splitlines() if "=" in line)
        self.assertEqual(
            said,
            {
                "two_phrases": "[hello world]",
                "rejected_stretch_in_the_middle": "[one two]",
                "null_at_the_end": "[a]",
                "nothing_heard": "[]",
                "stuck_on_nulls": "[]",
                "first_call_fails": "error:the file would not play",
                "later_call_fails": "[kept]",
            },
            done.stderr.decode("utf-8", "replace")[-600:],
        )

    @unittest.skipUnless(sys.platform == "win32", "a job object is a Windows thing")
    def test_a_helper_ends_with_the_adapter_that_started_it(self):
        import ctypes  # pylint: disable=import-outside-toplevel
        from ctypes import wintypes  # pylint: disable=import-outside-toplevel

        kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
        kernel32.OpenProcess.restype = wintypes.HANDLE
        kernel32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
        kernel32.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
        kernel32.TerminateProcess.argtypes = [wintypes.HANDLE, wintypes.UINT]
        kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
        parent_code = (
            "import subprocess, sys, time\n"
            "sys.path.insert(0, %r)\n"
            "import windows_sapi\n"
            "child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(120)'])\n"
            "job = windows_sapi.Job(child)\n"
            "print(child.pid, job.tied, flush=True)\n"
            "time.sleep(120)\n"
        ) % os.path.join(HERE, "adapters")
        parent = subprocess.Popen([sys.executable, "-B", "-c", parent_code], stdout=subprocess.PIPE)
        held = []  # a handle to the helper keeps its number ours, so that nothing else can be stopped by mistake

        def clean_up():
            parent.kill()
            parent.wait()
            parent.stdout.close()
            for handle in held:
                kernel32.TerminateProcess(handle, 1)  # only if the helper is still there, which is what the test is about
                kernel32.CloseHandle(handle)

        self.addCleanup(clean_up)
        pid, tied = parent.stdout.readline().decode().split()
        handle = kernel32.OpenProcess(0x00100001, False, int(pid))  # SYNCHRONIZE | PROCESS_TERMINATE
        self.assertTrue(handle, "the helper could not be opened")
        held.append(handle)
        self.assertEqual(tied, "True")
        self.assertNotEqual(kernel32.WaitForSingleObject(handle, 0), 0, "the helper runs as long as its adapter does")
        parent.kill()
        parent.wait()
        self.assertEqual(kernel32.WaitForSingleObject(handle, 10000), 0, "the helper was still running ten seconds after its adapter was stopped")


class NamingTheComputer(unittest.TestCase):
    """A run names its computer, and on Windows that must never wait for Windows Management (WMI), which can hang."""

    def test_the_build_decides_between_windows_10_and_11_and_the_update_revision_is_kept(self):
        values = {"DisplayVersion": "25H2", "UBR": 8457}
        for build, product in ((26200, "Windows 11"), (22000, "Windows 11"), (19045, "Windows 10")):
            version = mock.Mock(major=10, build=build)
            with mock.patch.object(sys, "getwindowsversion", create=True, return_value=version):
                with mock.patch.object(hostinfo, "_registry_value", side_effect=lambda path, name, view=0: values.get(name)):
                    self.assertEqual(hostinfo.windows_name(), "%s 25H2 build %d.8457" % (product, build))

    def test_a_registry_that_has_nothing_leaves_the_name_short_and_never_raises(self):
        with mock.patch.object(sys, "getwindowsversion", create=True, return_value=mock.Mock(major=10, build=26200)):
            with mock.patch.object(hostinfo, "_registry_value", return_value=None):
                self.assertEqual(hostinfo.windows_name(), "Windows 11 build 26200")

    @unittest.skipUnless(sys.platform == "win32", "Windows only")
    def test_the_computer_is_described_without_asking_windows_management(self):
        refused = {name: mock.Mock(side_effect=AssertionError("platform.%s asks WMI on Windows" % name)) for name in ("platform", "machine", "uname", "win32_ver", "system", "release", "version", "processor")}
        with mock.patch.multiple(platform, **refused):
            info = speech_compare.machine_info()
            line = speech_compare.machine_line(info)
            made_on = corpus.system_name()
        self.assertTrue(info["os"].startswith("Windows "), info)
        self.assertIn("build", info["os"])
        self.assertTrue(info["machine"] and info["chip"] and info["memory_gb"] > 0, info)
        self.assertNotIn("None", line)
        self.assertTrue(made_on.startswith("Windows "), made_on)


class Safety(unittest.TestCase):
    """What the tools must never do, read from their own text."""

    def test_the_built_in_helper_never_asks_downloads_or_listens(self):
        source = read_text(os.path.join(HERE, "adapters", "builtin_mac.swift"))
        code = "\n".join(line for line in source.splitlines() if not line.strip().startswith("//"))
        for word in ("requestAuthorization", "assetInstallationRequest", "downloadAndInstall", "AVAudioEngine", "AVCaptureDevice", "URLSession", "reserve(locale"):
            self.assertNotIn(word, code)
        self.assertIn("requiresOnDeviceRecognition = true", code)

    def test_the_built_in_helper_reads_system_dictation_and_never_changes_a_setting(self):
        source = read_text(os.path.join(HERE, "adapters", "builtin_mac.swift"))
        code = "\n".join(line for line in source.splitlines() if not line.strip().startswith("//"))
        for word in ("CFPreferencesSet", "CFPreferencesSynchronize", "UserDefaults", "Process(", "NSTask", "NSAppleScript", "/usr/bin/defaults"):
            self.assertNotIn(word, code)
        self.assertEqual(code.count("CFPreferencesCopyAppValue"), 1)

    def test_no_tool_touches_the_network(self):
        banned = re.compile(r"^\s*(import|from)\s+(socket|ssl|urllib|http|ftplib|smtplib|requests|xmlrpc)\b", re.M)
        for root, _, files in os.walk(HERE):
            for name in files:
                if name.endswith(".py") and name != os.path.basename(__file__):
                    text = read_text(os.path.join(root, name))
                    self.assertIsNone(banned.search(text), name)


if __name__ == "__main__":
    unittest.main()
