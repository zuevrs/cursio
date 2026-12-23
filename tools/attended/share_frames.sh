#!/bin/bash
# Frames of the screen share's whole way, from the button of a Thread to Pause, Resume, Stop, a window that is gone and the Voice screen that a share has in a Thread (its head before a
# conversation, and the picture, the ring and the step that the agent took in one), taken by the app's own window and panels on a mini.
# Everything outside the app is a stand-in: the agent (a script of python3 that speaks the protocol; no real agent is ever started), the sample windows that a scripted run is told
# of, and the controller of the run (`share on`), which answers as the station does. The system's input, the screen's contents and a person's files are not touched, and the production
# station is not started: what this shows is the window's side of the share, drawn natively, on events that the script says. The script is share_frames.txt beside this file.
#
# Usage: FAKE=/path/to/fake_acp.py bash tools/attended/share_frames.sh OFFSCREEN_BINARY [OUTDIR]
#   OFFSCREEN_BINARY is a build with `--features offscreen`. The frames, the app's output and `asked.txt` (what the presses asked of the controller) are put in OUTDIR.
# The `*_native.png` frames are the compositor's own pictures of the screen and need a display and the leave to record it; the others are drawn by the app's renderer and need neither.
set -u
B="${1:-${B:-}}"
if [ -z "$B" ] || [ ! -x "$B" ]; then
  echo "usage: FAKE=/path/to/fake_acp.py bash tools/attended/share_frames.sh OFFSCREEN_BINARY [OUTDIR]" >&2
  exit 2
fi
FAKE="${FAKE:-}"
if [ -z "$FAKE" ] || [ ! -f "$FAKE" ]; then
  echo "share_frames: FAKE has to name a stand-in agent, a python3 file that speaks the agent protocol (the fake_acp.py of the e2e kit)" >&2
  exit 2
fi
here=$(cd "$(dirname "$0")" && pwd)
OUT="${2:-$(mktemp -d /tmp/cursio-share-frames.XXXXXX)}"
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd -P)
T=$(mktemp -d /tmp/cursio-share.XXXXXX)
T=$(cd "$T" && pwd -P)
mkdir -p "$T/.local/bin" "$T/home"
: > "$T/.profile"
pass=0
fail=0
ok() { echo "ok   - $1"; pass=$((pass + 1)); }
no() { echo "FAIL - $1"; fail=$((fail + 1)); }

sed -e "s#@OUT@#$OUT#g" -e "s#@B@#$B#g" -e "s#@FAKE@#$FAKE#g" "$here/share_frames.txt" > "$T/run.script"
timeout 170 env -u CLAUDE_CONFIG_DIR -u CODEX_HOME -u CURSIO_PANE -u CURSIO_SOCK -u CURSIO_BIN \
  HOME="$T" PATH="$T/.local/bin:/usr/bin:/bin" SHELL=/bin/sh CURSIO_HOME="$T/home" CURSIO_CONFIG=/dev/null CURSIO_PERSIST=0 CURSIO_THEME=dark \
  CURSIO_SCRIPT="$T/run.script" "$B" > "$OUT/run.out" 2>&1
code=$?
env CURSIO_HOME="$T/home" CURSIO_CONFIG=/dev/null HOME="$T" "$B" --kill-server > /dev/null 2>&1

if [ "$code" = 0 ]; then ok "the run ended by itself"; else no "the run ended with $code (see $OUT/run.out)"; fi
if grep -E '^cursio: (share|shareevent|sharepress|sharepanel)' "$OUT/run.out" > /dev/null; then
  no "a step of the share was refused"
  grep -E '^cursio: (share|shareevent|sharepress|sharepanel)' "$OUT/run.out" | head -n 8 | sed 's/^/      | /'
else
  ok "no step of the share was refused"
fi

# What the presses asked of the controller: a Go, a Pause, a Resume, the yes to the question, then a second Go and a Stop, then one handoff scoped to a call.
if [ -f "$OUT/asked.txt" ]; then
  got=$(sed -E 's/^(grant|pause|resume|answer|stop|work|listen).*/\1/' "$OUT/asked.txt" | tr '\n' ' ')
  if [ "$got" = "grant pause resume answer grant stop grant work stop " ]; then ok "the presses reached the controller in order"; else no "the presses asked: $got"; fi
  if grep -q '^work and front ' "$OUT/asked.txt"; then ok "the call asked to work and switch together"; else no "the handoff was missing"; fi
  if grep -q '^answer 7 allow$' "$OUT/asked.txt" && grep -q '^stop Person$' "$OUT/asked.txt"; then ok "the yes to the one question and the Stop are the person's"; else no "the answer or the Stop is missing in asked.txt"; fi
else
  no "the run left no asked.txt"
fi

for frame in 01_thread_button 02_list 03_card 03_cancelled 04_thread_sharing 04_strip_looking 05_strip_hands_on 06_strip_paused 07_strip_marking 07_marks 08_strip_asking 08_thread_asking \
  09_strip_answered 10_thread_ended 11_thread_dismissed 12_thread_stopped 13_voice_head_before_a_conversation 14_voice_waiting 15_voice_seen 16_voice_pointed 17_voice_clicked \
  18_voice_next_picture 19_voice_access_list 20_call_handoff 21_call_control; do
  if [ -s "$OUT/$frame.png" ]; then ok "frame $frame"; else no "frame $frame was not drawn"; fi
done
native=0
for frame in 01_thread_button 04_sharing 08_asking 10_ended; do
  [ -s "$OUT/${frame}_native.png" ] && native=$((native + 1))
done
echo "info - compositor frames taken: $native of 4 (none where no display or no leave to record it)"
echo "frames: $OUT"
echo "$pass passed, $fail failed"
[ "$fail" = 0 ]
