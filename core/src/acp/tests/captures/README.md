# Recorded tool calls

Each `*.jsonl` file here is a piece of a real run: what an agent's own program said to the Thread, and what the Thread said to it, while the agent ran tools in a scratch folder.
The test `src/acp/tests/capture_rows.rs` plays every file through the engine that the Thread lives on, folds what the window is told into a chat log as the window does, and holds the rows
against what the wire itself says of each call: a row for every call that a person reads as work, ended as the wire ends it, saying what was run or read, showing what the call printed
and the change it made, and no row twice. It plays the same frames again as a session that is loaded, and the rows must be the same.

## The format

The same as the files of `src/acp/tests/wires/`: one JSON object a line, `{"t": 0.5, "d": "<", "line": "..."}`.

* `t` is the seconds since the first line.
* `d` is the way: `>` what the window said to the agent, `<` what the agent said.
* `line` is the text as it went over the pipe, one JSON-RPC message.

A recording is cut to the turns that hold the calls it is for: the lines of the setup that the engine needs (`initialize`, `session/new`) stay, and so does every line that is about a call.

## The names

`AGENT-VERSION-WHAT`: the agent, the version of its program as it said it (a date where it says none), and what the recording holds.
`capture_rows.rs` has a line for each file, with what its wire cannot say of itself (a call that the agent never ends, and a fault of the rows that is still to be mended).

A file named `NAME-reopen.jsonl` is the second start of `NAME.jsonl`: the same session opened again in a new program (`initialize`, then `session/load` or `session/resume`, and what the agent tells of the past).
It has no line of its own in `CASES`: the case of `NAME` runs both, the first as the live Thread and the second as a Thread that goes back to its session (`capture_rows/reopen.rs` says what it holds it to).

## What was taken out

Every file was written by `tools/wires/scrub.py`, and `capture_rows.rs` runs `scrub.py --check` over this folder and the checks of `wires_guard.rs`: no folder of a person's home, no name, no e-mail address, no key and no token, ids
renamed in order of first appearance (`S1`, `T1`), the working folder of the run as `/tmp/work`, times as seconds from the first line. The words of the agent and of its tools are kept.
Before a file is added, run `python3 tools/wires/scrub.py --check FILE`: it fails and says the first line that the scrub would still change.

## Adding one

Record the run in a scratch folder with a private home, scrub it, copy it here, add its line to `CASES` in `capture_rows.rs`, and run `cargo test capture_rows`. A test of the folder fails for a file with no line
and for a line with no file.
