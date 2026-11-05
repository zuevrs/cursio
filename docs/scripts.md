# Driving the app from a script

`CURSIO_SCRIPT=file` runs a file of steps, one per line, through GPUI's real input path: it types, presses keys, clicks, takes
pictures and writes what the window says of itself to files. It is how the interface is tested, how the pictures of these documents
are drawn, and a way to look at the app without a person at the keyboard. The step list below is most of the header of `src/harness.rs`, which has all of the steps.

Scripts run on the offscreen build, which has the window and the PNG rendering:

```sh
cargo build --locked --release --features offscreen
```

(Give each shape its own `--target-dir` when you alternate them, and say where the binary is with `OFF=` below.)

## A first script

Always give a script a home of its own, so that it never touches your real settings, sessions or agents. The variables are
the ones that move everything Cursio reads or writes:

```sh
OFF=${OFF:-target/release/cursio}
S=$(mktemp -d /tmp/cursio-demo.XXXXXX)
mkdir -p "$S/home/.config" "$S/data"
printf 'wait 1500\ntype echo hello\\n\nwait 600\ndump %s/screen.txt\nrender %s/window.png d7dae0\nquit\n' "$S" "$S" > "$S/run.script"
env HOME="$S/home" XDG_CONFIG_HOME="$S/home/.config" CURSIO_HOME="$S/data" CURSIO_CONFIG="$S/config.toml" \
    CURSIO_PATH_ONLY=1 CURSIO_PERSIST=1 CURSIO_THEME=dark SHELL=/bin/sh CURSIO_SCRIPT="$S/run.script" "$OFF"
grep hello "$S/screen.txt"
env HOME="$S/home" CURSIO_HOME="$S/data" CURSIO_CONFIG=/dev/null "$OFF" --kill-server
```

- `CURSIO_HOME` is where the session server, its socket and the app's memory live; `CURSIO_CONFIG` is the config file (the looks
  that `cursio import` makes are a folder `schemes` beside it).
- `CURSIO_PERSIST=1` says that the session server is a process of its own and not inside the window; a script that leaves it
  running ends it with `cursio --kill-server`, with the same `CURSIO_HOME`.
- `CURSIO_PATH_ONLY=1` has the app run nothing that is not on `PATH`, so that a stand-in agent in a folder of the script's own is
  all there is.
- `CURSIO_THEME` is the look the window opens in (`dark`, `light`, or the id of a scheme).
- A script never starts a real agent: stand-ins are shell scripts named after the agent, in a folder that is the only thing on `PATH`.

## Clicking a control by name

Give every control that a script must click a name with `probe::named(element, || "name".into())` (`probe::slug` makes names
from labels), and click it with `ctl name`. `controls /tmp/c.txt` lists the controls with where they are drawn. `ctl` clicks the
middle of the control's last drawn box, also when that box is under something else or scrolled out of view: scroll it into view
first (`scroll X Y N`, then two `render` steps, since a scrolled body knows its length one frame late).

## The steps

```text
wait 800            sleep, in milliseconds
type ls -la\n       text as typed, with \n \t \e \\ escapes
key ctrl-c          a keystroke through the key handlers
click 400 300       a left click at window coordinates (points); add
                    `cmd` to hold ⌘
rclick 400 300      a right click at window coordinates (points)
drag 100 200 300 200   a drag with the left button; add `alt` to hold ⌥ (it takes a rectangle), or `shift`
dclick 100 200 [triple]   a double click, or a triple one
scroll 400 300 -5   wheel at a point; positive is up
settingsfield port-here 3000   type in a field under a computer in the settings (replacing what was in it)
ctl theme-1         click the control that has this name (an offscreen build;
                    `controls /tmp/c.txt` lists them, with where they are)
ctld tab-1          the same pressed twice, as a double click is
ctlr tab-disc-0-0   the same with the right button
ctlm overview-card-2   and with the middle one
ctldrag tab-0 tab-3   take one control to another by hand (from the middle of the first to the middle of the second)
ctlscroll body -5   the wheel on a control, as `scroll` is at a point
opened /tmp/o.txt   what `open` was asked to do with a file (an offscreen build opens nothing)
settingslibrary name fix   type into the form of Settings -> Library (`name`, `first` or `second` is the field)
dump /tmp/s.txt     the visible screen as text
history /tmp/h.txt  how many lines of history each terminal holds (a tab in the background lets go of most)
selection /tmp/s.txt   the selected text
clipboard /tmp/c.txt   the text on the clipboard (a picture reads as its kind and
                    size, `<image png 69 bytes>`); `clipboard set TEXT` puts
                    some there, and `clipboard image /tmp/p.png` puts a
                    picture there, as a screenshot is (an offscreen build
                    only: the real clipboard is the user's)
describe /tmp/s.txt    the tabs and panes, which one is focused
tabnames /tmp/s.txt    what each tab says of itself, as the strip, the sidebar and the lists draw it
facts /tmp/s.txt       what each tab knows about itself: its branch, its ports, the last thing its agent said
chat /tmp/s.txt     the thread of the agent in the pane in front, when it tells one
window /tmp/w.txt      where the window is: x y width height
resize 900 600      resize the window (points)
hover 400 300       move the pointer without pressing (also takes `cmd`)
mods cmd            press or release modifier keys: cmd, shift, alt, ctrl, none
shot /tmp/s.png     a screenshot of the window
shotr 40 80 900 600 /tmp/r.png   a screen region (points)
frame               lay out and paint now (every step starts with one)
render /tmp/s.png [backdrop]   draw a frame to a file, over a colour such
                    as d7dae0, without showing the window (needs the
                    `offscreen` feature)
theme               switch between light and dark
bell                ring the bell in the focused pane, as a program would
sever               cut the connection to the session server
machine devbox      bring a computer of the config to the front
letgo devbox        let go of a computer, as its chip's close button does
machines /tmp/m.txt    the computers, which one is in front
hotkey              what the global shortcut does: show, or hide
show, hide          bring the window, or send it away
style dropdown      the window that drops down, or `window`
fullscreen on       the window that comes over full-screen apps, or `off`
close               what the red button does
active no           pretend the window is in front (`yes`), away (`no`),
                    or leave it to the system (`auto`)
notified /tmp/n.txt    what was said to the system, and what waits for a look
reveal              click the last notification
rail /tmp/r.txt     what the rail shows: the agents, the card, the windows
railpick 2          click the second circle of the pill
railclick card 200 40   click in a window of the rail (`pill` or `card`)
railkey card enter  press a key in a window of the rail
railtype hello      type in the card's reply
railshot card /tmp/c.png [backdrop]   a picture of a window of the rail
railmove 0.2 left   put the rail 0.2 of the way down the edge (0 top, 1 bottom, 0.5
                    the middle), at the left edge or the `right` one
railpointer 1400 450 down   put the pointer there with its button down, as
                    a drag by hand would (`up` lets go; `off` takes it away)
raildo grab         the button went down on the rail: it follows the pointer
raildo stop         what a click in the card does, without the click: pick N,
                    close, reveal, reply TEXT, choose N, stop, seen, flip,
                    dismiss; and `next`, the key that goes to the agent that has
                    waited longest (the pill says which; `describe` has it as `voice:`)
rail on|off         the menu bar menu's Agent Rail item
point open          the key for pointing at the screen: the frame comes up, or goes
point access yes    pretend macOS lets Cursio see the screen (`no`: it does not;
                    `ask`: it is asked, which a scripted run answers with no)
point drag 100 80 400 300   draw a frame, as a person would with the mouse (`hold`:
                    without letting go, for a picture of it)
point click 50 50   a click in the frame (it frames nothing, and cancels)
point key escape    press a key in the frame
point allow         the button that has macOS be asked (`notnow` is the other)
point report /tmp/p.txt   what there is of the frame and the picture
pointshot /tmp/p.png [backdrop]   a picture of the frame (an offscreen build)
if TEXT => STEP    the step only when TEXT is on the screen of the pane in front (what a real agent
                    asks, a key is not to answer blind: `if Update available => key esc`)
ime TEXT [CURSOR]   what an input method does while a word is made up: TEXT is shown at the cursor of the
                    pane in front, underlined (nothing is typed yet); a last word that is a number is where
                    the caret is in it, in UTF-16 units. `describe` lists it as `[composing: ...]`
commit TEXT         what it does when the word is chosen: TEXT is typed into the program, once
quit
wait_for dump 20000 TEXT   wait until TEXT is in what `dump` writes (or `describe`, `rail`, `tabnames`, `facts`,
                    `chat`, `history`, `notified`), for at most that many milliseconds, looking every 50: a step that needs something to
                    have happened waits for it and not for a guess. When the time is out it says what it saw, on
                    stderr, and goes on (the check that follows then fails with the file it reads)
```

## Looking at the result

`describe FILE` writes the tabs and panes and, when they are open, the settings, the welcome and the import dialog as lines of
text, which is what the scripts of the test suite check. `render FILE [backdrop]` draws a frame to a PNG without showing the
window. A script that checks a colour reads the PNG; one that checks behaviour reads `describe`.

## Running a command and reading what it wrote

A shell script, or an agent's tool, that wants one command run and what came of it, can ask the session server with `cursio run`. It starts
the command in a pane of its own, waits for it to end, prints what it wrote and ends with the command's own exit code, so `if` and `&&` work
on it as on the command:

```sh
cursio run --timeout 120 -- npm test                      # what the tests wrote, then npm's code
cursio run --json -- sh -c 'echo built; exit 3'           # {"exit":3,"output":"built\n","truncated":false,"timed_out":false}
```

What comes back is what the pane showed: no colours, a line longer than the pane is wide (110 columns for a pane that no window has looked at)
broken at it, no spaces at the end of a row, and the last 64 KB of it when there is more (`truncated` says so, and so does a line on standard error
without `--json`). When `--timeout` runs out the command is ended with its pane and the code is 124. The start is judged as `cursio spawn --run` is:
a command that asks for more power than the Manager that ran this has is refused with exit 5, and `--machine NAME` runs it on another computer.
The MCP tool `run` is the same for an agent.
