# Speech comparison tools

Compares speech recognizers on the same audio files, offline: what the operating system already has against a
local engine, for Russian, English and the mixed speech of a person who dictates to coding agents. It reads audio
files and writes JSON. It never opens a microphone, never asks for a permission, never downloads anything and
never uses the network. Nothing here is part of the app.

Standard library only (Python 3.9 or newer); the macOS helper is one Swift file.

```
python3 tools/speech_compare/test_speech_compare.py      the unit tests (a few seconds, no engine, no voice)
python3 tools/speech_compare/speech_compare.py --help    every command
```

## What is in the folder

| File | What it does |
|---|---|
| `corpus/phrases.json` | the phrases: what is said, with which voice, what must survive as text |
| `corpus/corpus.lock.json` | the SHA-256 of every audio file that the phrases made, and on which system |
| `corpus.py`, `wavtools.py` | make the audio with the system voices; check a copy against the lock |
| `pins.json` | the exact public engine commit, model file, size and digest |
| `stage.py` | looks at a folder: are the pinned files there, whole, with room on the disk |
| `measure.py` | runs an adapter and measures it from outside (the adapter protocol is in its header) |
| `adapters/transcribe_cli.py` | the local engine through its own upstream command line |
| `adapters/builtin_mac.swift` | the recognizers that ship with macOS, driven by files |
| `adapters/standin.py` | a stand-in for tests: plumbing only, never a result |
| `textnorm.py`, `report.py` | the scoring rules and the comparison text |

## The audio

No person is recorded. Every phrase is read by a system voice (`say` on macOS), 16 kHz mono, with a lead of
350 ms and a tail of 600 ms. There are 42 clips, 195 seconds: Russian, English and mixed (Russian with English
commands, paths and agent names), numbers, self-corrections, long pauses, two clips with noise under the speech
and three silent clips. `dev` phrases are for trying the tools. `heldout` phrases give the numbers that are
reported; an engine or an adapter is never tuned on them. The manifest that a runner reads has no expected text:
only the scorer reads `phrases.json`.

The audio is not committed (the voices are Apple's). The recipe and the lock are:

```
python3 tools/speech_compare/speech_compare.py corpus build --out DIR [--write-lock]   macOS only, about a minute
python3 tools/speech_compare/speech_compare.py corpus verify --dir DIR                 anywhere
```

On the same system the recipe makes byte-identical files. On another system version a voice can differ, so a copy
that is moved to another computer is checked with `corpus verify` and `run` refuses audio that is not the locked one.

## Scoring rules (`textnorm.py`, version 1)

- What was said is the words of the phrase. What came back is compared after both are made alike: case, `ё`, quotes
  and the punctuation at the edge of a word do not count; spoken symbols and written ones meet (`src slash main dot rs`
  is `src/main.rs`, `dash dash release` is `--release`); letters spelled one by one are the word (`R S` is `rs`); the
  numbers listed with a phrase are digits on both sides. A wrong, missing or added word is an error.
- WER is the micro-average over the clips that were answered, with a 95 percent interval from a seeded resampling
  of the clips. A clip that failed is counted as a failure, not as a score.
- Retention: every item in `keep` (a command, a path, a file, an agent name, a number, a version) is checked twice,
  exact (letter for letter, as a whole word) and loose (any case, any spelling of the symbols). A lost clip loses its items.
- Silent clips must come back empty; the report counts the clips that were answered with words and the words invented.
- Time: `final` is from the start of a clip to its text on a monotonic clock. An offline engine answers once, so its
  first partial is `n/a`. Warm times are from the second pass of one process; cold starts are new processes (the
  system file cache is not emptied, so the first start after a new file is the only truly cold read).
- Resources are read by the runner from outside: processor seconds and the most memory a process held. On Windows
  these use the system's process counters and were not tested where this was written.
- Every cell that was not measured says `unknown`. A report that holds a stand-in says `PLUMBING ONLY` on top.
  The result kind of an arm is `native` (a real recognizer on a real computer), `simulated` (a stand-in) or
  `no engine answered` (nothing ran; the locale lines say why).

## The two arms, and what decides whether they can run

`probe` only looks. It is the availability half of the comparison, kept apart from the quality half:

```
python3 tools/speech_compare/speech_compare.py build-mac --out DIR
python3 tools/speech_compare/speech_compare.py probe --adapter mac-analyzer --mac-bin DIR/builtin_mac
python3 tools/speech_compare/speech_compare.py probe --adapter mac-sfspeech --mac-bin DIR/builtin_mac
```

- `mac-analyzer` is the newer on-device recognizer (macOS 26). It runs only for a language whose asset is already
  installed, and it never installs one.
- `mac-sfspeech` is the older recognizer, forced to on-device. It needs system Dictation turned on: the helper reads
  that setting, never changes it, and with Dictation off the arm is reported with the gap `dictation_off` and has no
  numbers (`--adapter-args "--fixture-dictation off"` states the setting for a test of that path, and the report then
  says that a fixture said so). It also runs only for a program that was already allowed to use speech recognition;
  this helper never asks, so a fresh command line tool is reported as `not_authorized`.
- `transcribe-cli` is the local engine. It runs only when the program and the pinned model file are present.

An arm that cannot run is recorded with the reason and no quality numbers. It is never run anyway.

Every probe names its gap with a short code (the list is in the header of `measure.py`), and the report opens with an
Availability table: arm, locale, can it run, gap, reason. The arms are independent. An arm that cannot run is a gap,
not a score, and the others are scored on their own. Arms are set side by side only in the last section, on the clips
that both answered (a clip that only one answered is counted, never scored), with an interval of the difference
that resamples the clips together.

## The local engine: pin, stage, build

`pins.json` holds the engine commit, how to build its command line, and the model file with its size and SHA-256.
Staging is explicit and happens once, on a computer that may use the network:

```
python3 tools/speech_compare/speech_compare.py stage plan --dir STAGE          (add --windows for the Windows form)
python3 tools/speech_compare/speech_compare.py stage verify --dir STAGE        (no network; exit 1 unless every file is as pinned)
```

Build the engine's command line from its pinned commit in a folder of its own (the build commands are in
`pins.json`; a clean build took under two minutes on an Apple M4 and made the same bytes twice). Keep the build
folder and the model out of the repository. Then, on the Mac, all three arms on the same audio:

```
S="python3 tools/speech_compare/speech_compare.py"
$S run --audio CORPUS --adapter transcribe-cli --label mac-local-engine --out RESULTS/mac-local-engine.json \
    --adapter-args "--cli BUILD/bin/transcribe-cli --model STAGE/parakeet-tdt-0.6b-v3-Q8_0.gguf"
$S run --audio CORPUS --adapter transcribe-cli --label mac-local-engine-cpu --out RESULTS/mac-local-engine-cpu.json \
    --adapter-args "--cli BUILD/bin/transcribe-cli --model STAGE/parakeet-tdt-0.6b-v3-Q8_0.gguf --backend cpu"
$S run --audio CORPUS --adapter mac-analyzer --mac-bin HELPER/builtin_mac --label mac-analyzer --out RESULTS/mac-analyzer.json
$S run --audio CORPUS --adapter mac-sfspeech --mac-bin HELPER/builtin_mac --label mac-sfspeech --out RESULTS/mac-sfspeech.json
$S score --results RESULTS/*.json --split heldout --out RESULTS/comparison.md
```

## A computer with no network

Copy these into one folder: this `tools/speech_compare` folder, the audio folder made on the Mac (with its
`manifest.json`), the model file, and a command line built from the pinned commit (`transcribe-cli.exe` on Windows).
Then, in that folder:

```
python tools\speech_compare\speech_compare.py corpus verify --dir corpus
python tools\speech_compare\speech_compare.py stage verify --dir stage
python tools\speech_compare\speech_compare.py run --audio corpus --adapter transcribe-cli ^
    --adapter-args "--cli stage\transcribe-cli.exe --model stage\parakeet-tdt-0.6b-v3-Q8_0.gguf" ^
    --label windows-local-engine --out results\windows-local-engine.json
python tools\speech_compare\speech_compare.py score --results results\windows-local-engine.json --split heldout
```

An adapter of your own for the system recognizer of that computer is any program that speaks the protocol in
`measure.py`; run it with `--adapter cmd --adapter-args "PROGRAM ARGS"`.

## Limits that are not hidden

- The voices are synthetic, one per language for Russian, so a score says how an engine copes with clean text-to-speech,
  not how it copes with a person. The corpus can show a gap; it cannot show a win.
- Mixed clips switch voice inside a sentence, which a person does not.
- Timing is for files given at once. It is not the delay of live speech through a microphone.
- A comparison across computers is only as fair as their speed; each arm is labelled with its machine.
