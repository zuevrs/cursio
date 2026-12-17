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
| `adapters/transcribe_py.py` | the same engine through its own Python binding: the route for a computer with no compiler |
| `adapters/_pinned.py` | what those two adapters share: the pins and the check of the model file |
| `adapters/builtin_mac.swift` | the recognizers that ship with macOS, driven by files |
| `adapters/windows_sapi.py`, `.ps1` | the desktop recognizers that Windows lists, driven by files (reads the registry to probe; the helper is PowerShell with `System.Speech`) |
| `hostinfo.py` | names a Windows computer from the registry, never through WMI (which can hang) |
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
  these use the system's process counters (run on a Windows 11 computer; the memory is the peak working set).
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
- `windows-sapi` is the system arm on Windows: the desktop recognizers (ids ending `-DESK`, the rule of the app's own
  `src/speech/windows/sapi.rs`) that Windows lists under `HKLM\SOFTWARE\Microsoft\Speech\Recognizers\Tokens`, driven by
  files and never by the microphone. `probe` reads the registry only (no COM, no WMI, nothing under the user's keys) and
  tells three gaps apart: `language_unsupported` (the language is not among the speech languages that Windows lists in
  `Speech_OneCore\ServiceLanguages`, so Windows itself offers no recognizer for it: `unsupported`; this is read from that
  list, not checked against Microsoft's catalogue), `asset_missing` (Windows lists the language but no desktop recognizer
  is installed) and `recognizer_unavailable` (only a recognizer that follows given phrases is there, which is not free
  speech): both of the last two are `unavailable`.
  Windows' online dictation is never used, and nothing is installed or changed. The helper starts only for a recognizer
  that is listed, is tied to the adapter by a job object (it ends when the adapter does) and reports what it cost in a
  `usage` line, because Windows leaves a child out of the adapter's own numbers. `--adapter-args "--fixture FILE"` stands
  in for the registry and `"--helper COMMAND"` for the PowerShell helper, for tests on a computer that has no recognizer;
  a run with a helper of that kind says `simulated`.

An arm that cannot run is recorded with the reason and no quality numbers. It is never run anyway.

Every probe names its gap with a short code (the list is in the header of `measure.py`), and the report opens with an
Availability table: arm, locale, can it run, kind, gap, reason. The kind tells `unsupported` (nothing on this computer
can close the gap: a language the recognizer does not have, a device or system that is too old) from `unavailable`
(something was not installed, allowed, staged or turned on). The arms are independent. An arm that cannot run is a gap,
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

A computer without a compiler can use the engine's own wheels instead of a build (`stage plan` prints the commands:
a download on a computer with the network, an install into a folder of its own on the one without). The adapter is
`transcribe-py`, and its probe names the library it loaded by SHA-256 and says whether the commit is the pinned one;
upstream's release workflow also builds a macOS arm64 wheel, which was not checked here. Which route a number came from is in its results file.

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
`manifest.json`), the model file, and the engine in one of two forms: a command line built from the pinned commit
(`transcribe-cli.exe` on Windows), or a `site` folder made from the engine's own wheels (the second needs no
compiler; `stage plan --windows` prints how, and what to write down). Then, in that folder:

```
python tools\speech_compare\speech_compare.py corpus verify --dir corpus
python tools\speech_compare\speech_compare.py stage verify --dir stage
python tools\speech_compare\speech_compare.py run --audio corpus --adapter transcribe-cli ^
    --adapter-args "--cli stage\transcribe-cli.exe --model stage\parakeet-tdt-0.6b-v3-Q8_0.gguf" ^
    --label windows-local-engine --out results\windows-local-engine.json
python tools\speech_compare\speech_compare.py score --results results\windows-local-engine.json --split heldout
```

With the wheels instead of the command line, the `run` step is:

```
python tools\speech_compare\speech_compare.py probe --adapter transcribe-py ^
    --adapter-args "--site stage\site --model stage\parakeet-tdt-0.6b-v3-Q8_0.gguf"
python tools\speech_compare\speech_compare.py run --audio corpus --adapter transcribe-py ^
    --adapter-args "--site stage\site --model stage\parakeet-tdt-0.6b-v3-Q8_0.gguf" ^
    --label windows-local-engine --out results\windows-local-engine.json
```

The probe says which library it loaded (by SHA-256) and which commit it is; a commit that is not the pinned one is
flagged in the report, not hidden. Add `--backend cpu` to the adapter arguments for the processor-only run.

The system arm of the same computer, on the same audio (it needs no file of its own; it only says what Windows has):

```
python tools\speech_compare\speech_compare.py probe --adapter windows-sapi
python tools\speech_compare\speech_compare.py run --audio corpus --adapter windows-sapi ^
    --label windows-system --out results\windows-system.json --passes 1 --cold 0
python tools\speech_compare\speech_compare.py score --results results\windows-system.json results\windows-local-engine.json --split heldout
```

An adapter of your own for the system recognizer of that computer is any program that speaks the protocol in
`measure.py`; run it with `--adapter cmd --adapter-args "PROGRAM ARGS"`.

## Limits that are not hidden

- The voices are synthetic, one per language for Russian, so a score says how an engine copes with clean text-to-speech,
  not how it copes with a person. The corpus can show a gap; it cannot show a win.
- Mixed clips switch voice inside a sentence, which a person does not.
- Timing is for files given at once. It is not the delay of live speech through a microphone.
- A comparison across computers is only as fair as their speed; each arm is labelled with its machine.
- On macOS and Linux the runner counts the processor time and the most memory of the adapter and of the programs it
  waited for. On Windows it reads the counters of the adapter process only, so the command-line route (the engine is
  a child there) under-reports; use `transcribe-py` (the engine runs inside the adapter) when those numbers matter.
  An adapter that works in a child of its own can say what the child cost with a `usage` line (see `measure.py`), which
  the runner adds; `windows-sapi` does, and `transcribe-cli` does not.
- On Windows a computer is named from the registry and the process counters, never from WMI (`platform.platform()` asks
  it on Python 3.12 and later, and on some computers the answer never comes).
- The first start of a freshly built engine with embedded GPU shaders compiles them once (about 5 seconds on an Apple
  M4, measured with the Rust binding probe; later starts take tens of milliseconds). That cost shows in the first cold
  run only, which is why the report names the first-ever start apart from the median.
