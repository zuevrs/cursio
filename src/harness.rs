//! Scripted runs: type into the focused pane, press keys through GPUI's real
//! input path, dump the screen, take screenshots. Lets the app be driven and
//! looked at without a person at the keyboard.
//!
//! `CURSIO_SCRIPT=/path/to/file` runs the file, one step per line:
//!
//! ```text
//! wait 800            sleep, in milliseconds
//! type ls -la\n       text as typed, with \n \t \e \\ escapes
//! key ctrl-c          a keystroke through the key handlers (the key goes down and stays down)
//! press enter         the same, and the key comes up: what Enter or Space does on a focused button, which is a click as the key comes up
//! click 400 300       a left click at window coordinates (points); add
//!                     `cmd` to hold ⌘
//! tap 400 300 [first] a realistic left click (pointer move, frames, press,
//!                     frames, release); `first` sends an activation click
//!                     (`first_mouse: true`) on an inactive window
//! rclick 400 300      a right click at window coordinates (points)
//! drag 100 200 300 200   a drag with the left button; add `alt` to hold ⌥ (it takes a rectangle), or `shift`
//! hold 100 200 300 200   the same drag, not let go: it is held there (`key escape` lets go, `click` drops it); in a run with `CURSIO_MOTION=1` a frame is drawn after each move
//! drop 400 300 /a/x.txt "/b c/y"   files let go at a point of the window as a file manager lets them go (they come in over the point, move on it and are let go): what is
//!                     under the point takes them as it takes a hand's drop, a pane, a Thread's field, the strip of tabs. Paths split at blanks, a name in double quotes keeps its own
//! ctlcarry tab-1 /a/x.txt   files carried over the middle of the control that has this name, as a file manager carries them: with paths they come in over it, without them the
//!                     files that are carried move on over it. They rest there, and what would take them lights (a tab, a row, a card of a stack or a fan, a target of the tray)
//! ctldrop tab-1 [/a/x.txt]   the same, and the files are let go there, as `drop` lets them go at a point
//! carryleave          the files that are carried go out of the window with no drop, as a drag does that is cancelled
//! dclick 100 200 [triple] [drag 300 220]   a double click, or a triple one; with `drag` the last press is taken to the second point before
//!                     it is let go (a selection that goes on by words, or by paragraphs)
//! scroll 400 300 -5   wheel at a point; positive is up; add `alt`, `shift`, `ctrl` or `cmd` to hold that key
//! scrollpx 400 300 7  a trackpad's own points at a point (not notches); the same keys, and `begin` or `end` for the phase of the hand
//! swipepx 6 300 40    a trackpad's points ACROSS at a point (positive: the fingers go right); a swipe is `begin`, some steps and `end`, with `alt` held for all
//! scrollbench 120 60 7 400 300 /tmp/b.txt   COUNT frames, HZ a second, a trackpad of DY points before each: what a frame costs while a pane
//!                     scrolls by the pixel (the figures of `bench`, with the median of the thread's CPU time too)
//! settingsfield port-here 3000   type in a field under a computer in the settings (replacing what was in it); `name` and `host` are the
//!                     two of the form that adds a computer, `plugin` the field of the Plugins page that takes a link
//! sshanswer hunter2   type in the card of a question that ssh asks while a computer is reached (`ssh_ask_ui`; a yes or a no has its buttons)
//! recall /tmp/n.json  the notes that a switch of agent is told were written down for the work are the JSON list in the file (an offscreen build; `recall_file.rs` has its
//!                     shape), read again at each look at them, so that the file may change between the card and the press; `recall off` is no notes
//! callgear [PHASE] [nogear]   the strip of a spoken conversation put into the Thread in front, with the gear that a conversation gives it (or without, `nogear`), for a script cannot hold
//!                     the conversation, which needs a microphone (an offscreen build): PHASE is `ready`, `speaking` or `paused`, or `off`, which puts the strip away as the end of a conversation does.
//!                     The rows of the gear's menu then ask a window that has no conversation, which does nothing; `ctl call-settings` opens the menu and `key escape` puts it away. The transcript
//!                     of the conversation (`ctl call-text`) opens under the head and shuts again with a second press; it holds what the conversation itself said after the last row that the Thread
//!                     had when the strip was first put, and `ctl call-text-show` (offered while it is open) takes the Thread to the first of it; a script cannot say one by voice, so there the
//!                     transcript says that nothing was said (`chat-call-empty`) and `call-text-show` is not offered
//! callend 192 3 5     the line that a spoken conversation leaves in the Thread in front when it ends (3:12, three messages said in it, the first of them the fifth message of the person's
//!                     in the Thread), put as its end puts it, for a script cannot hold the conversation, which needs a microphone (an offscreen build); `callend 65 0` is one that said
//!                     nothing, and `callend 192 3` one that has no message to go back to (the button of its words is not there, as where a Thread was told again)
//! wake Mira [BRIEF]   one trigger for the assistant called Mira (every hour, switched off, reading only) made in her Thread that is open, as nothing in the product makes one yet, so that
//!                     the card of her background work has something to try and turn on (an offscreen build; `wake_seed.rs`); where it was not made `cursio: wake:` says why
//! share on|off        a controller of the run's own is connected to the screen share (an offscreen build; no station stands in a scripted run), so that the screen button of a
//!                     Thread's bar is drawn and a Go is answered as the station answers it; `share_stand_in.rs` has the rest of what follows
//! shareevent paused typing   what the lease would say, one event to a line: `granted [X Y W H]`, `moved X Y W H`, `paused person|typing|speaking|away|changed|agent`, `resumed`,
//!                     `reach look|work`, `marked X Y W H LABEL SAYS [doing]`, `unmarked`, `asks ID KIND LABEL ACTION X Y W H`, `unasked ID`, `listening yes|no`, `ended window_gone`,
//!                     and for the Voice screen `seen ID [X Y W H]`, `pointed ID X Y W H LABEL SAYS [doing]`, `worked LABEL ACTION [changed|unchanged|gone|unseen]`
//! sharepress pause    a press of the strip, as its own button makes it: `pause`, `resume`, `stop`, `escape`, `allow ID`, `refuse ID`, `listen yes|no`
//! sharepanel strip /tmp/s.png [backdrop]   a picture of the panel of the strip, or of the marks (`marks`), while a share goes on, drawn as `qtermshot` draws the quick terminal's
//! sharelog /tmp/l.txt   what the person's presses asked of the controller of the run, a line to a request, oldest first
//! ctl theme-1 [first] tap the control that has this name (an offscreen build;
//!                     `controls /tmp/c.txt` lists them, with where they are;
//!                     `CURSIO_PLAIN_CLICK=1` uses a plain press-release). A name that is not drawn is told on stderr, and where the harness knows
//!                     why it says so after the name (fix117 h5, `why_not.rs`): `history-file-field` is behind `settings-advanced-terminal-history`, which
//!                     is shut; `chat-model-row-opus` is a row of the model menu, which is not open; `ctlinto` says when its holder does not scroll
//! tapctl theme-1 [first]   always use the realistic tap sequence on the named control
//!                     (the control's box is looked at again once the pointer has hovered, and the press goes where the control stands then: a row whose
//!                     parts arrive late moves it, and the press no longer lands on whatever took its place; a control that has not moved costs no frame)
//! ctld tab-1          the same pressed twice, as a double click is
//! ctlr tab-disc-0-0   the same with the right button
//! ctlm overview-card-2   and with the middle one
//! ctldrag tab-0 tab-3   take one control to another by hand (from the middle of the first to the middle of the second)
//! ctlhold theme-1 [first]   press the control that has this name and keep the button down (`ctl` is this and the button let go), so that a picture of the control
//!                     PRESSED needs no point read from a dump, as `hold` does (it takes the points of a drag, and moves); like `ctl`, for an offscreen build
//! ctlup [NAME]        let go of the button that `ctlhold` kept down: where the pointer stands (a click on the control that was held), or over the control NAME, which
//!                     the pointer is taken to first with the button down, as a hand does that takes a press back (no click on either). Without it a press stays down
//!                     until some click lets go of it
//! ctlfocus NAME       the keyboard brought to the stop of the Tab key that is called NAME (`keyboard /tmp/k.txt` says where it stands now): Tab is pressed and a frame is
//!                     drawn after each press, until it is there, so that the picture that follows shows the control FOCUSED, with the ring that a key gives. It starts
//!                     from where the keyboard is, and gives up when the first Tab leaves it nowhere, when Tab comes round to a stop that it was at, or after 64
//!                     presses, and says so on stderr with the stops that it passed
//! ctlscroll body -5   the wheel on a control, as `scroll` is at a point
//! ctlinto settings-body NAME   the control NAME brought to the middle of the panel HOLDER by its wheel, looked at again after each frame
//!                     (a page stops at its ends): a script no longer counts the notches that a new row above or below the control moves,
//!                     and `ctl NAME` after it taps where the box is now
//! waitctl NAME [MS]   wait until a frame has drawn the control NAME, and no longer than MS (10000 when left out): it looks every 50 ms and draws a
//!                     frame between the looks, so a control that comes only after something has started (a Thread's chip, after its agent is up)
//!                     is pressed in the look that has it, on a quiet machine and on a busy one, and no `wait` has to guess the time. When the time
//!                     is out it says `cursio: gave up waiting for the control NAME` on stderr, adds a line to the census of
//!                     `CURSIO_SCRIPT_WAITS_LOG` and goes on, as `wait_for` does (`CURSIO_SCRIPT_STRICT` ends the run there).
//!                     DRAWN is not WORKING: a Thread's chips are drawn before its agent is ready and a press then does nothing, so a scene
//!                     that starts a Thread first waits for the state (`wait_for chat 20000 ready: yes`) and then for the control that follows it
//! waitfile PATH [MS]  wait until the file PATH is there and has something in it, and no longer than MS (10000 when left out): it looks every 50 ms and draws a
//!                     frame between the looks, so a script that has the app start a program (a setup that writes its process number) goes on in the look that
//!                     finds what the program wrote, on a quiet machine and on a busy one, and no `wait` has to guess the time. A file that is there and empty
//!                     is not found yet (the program opens it before it writes into it). When the time is out it says `cursio: gave up waiting for the file PATH`
//!                     on stderr, adds a line to the census of `CURSIO_SCRIPT_WAITS_LOG` and goes on, as `waitctl` and `wait_for` do (`CURSIO_SCRIPT_STRICT` ends
//!                     the run there). PATH is one word: a path with a space in it cannot be waited for
//! windows /tmp/w.txt   one line for each window that is open: `main X Y W H`, `settings X Y W H` and `agent PANE X Y W H` (the window of an agent that was moved out, with the pane it holds), in the
//!                     order they were opened; with no file the lines go to stdout. A script that moves a Thread out and back over and over counts what a cycle leaves open
//! waitwindow agent 0 [MS]   wait until that many windows of the kind (`agent` or `settings`) are open, and no longer than MS (10000 when left out): `waitwindow agent 1` after `Move to window`,
//!                     `waitwindow agent 0` after the way back. It looks every 50 ms and draws a frame between the looks; when the time is out it says `cursio: gave up waiting for ...` on stderr,
//!                     adds a line to the census of `CURSIO_SCRIPT_WAITS_LOG` and goes on, as `waitctl` and `waitfile` do (`CURSIO_SCRIPT_STRICT` ends the run there)
//! closewindow agent   the red button of the newest window of an agent: the agent goes back to the window it came from, as a tab at the place its tab stood, with the words in its field, and the window goes
//! controls /tmp/c.txt [fresh] [agent|main]   the controls that the last frame of the window drew, each with where; `agent` or `main` as the last word is only what the window of an
//!                     agent that was moved out, or the first window, drew (the two draw names alike). A control that is gone (the rows of a list that was
//!                     put away, a card that was closed, the Thread that a Terminal took the place of) is not in the file once a frame without it has been
//!                     drawn, and `ctl NAME` finds no box for it either: a frame forgets the names of its window that it did not paint. Every step starts
//!                     with a frame, so the file is what the window showed when the step began; `fresh` draws a few frames first and forgets what was
//!                     known, for a state that is only now being drawn (a change that the step itself just asked for)
//! keyboard /tmp/k.txt    where the Tab key has the keyboard: the name of the control that holds it (the name `controls` lists), or `none`,
//!                     and a line of the key contexts along the focused path
//! opened /tmp/o.txt   what `open` was asked to do with a file (an offscreen build opens nothing)
//! answer_paths PATH...   answer the oldest dialog for a folder or files that the app asked for (Open Folder..., the chooser of a
//!                     message's attachments) with these paths, as the person would choose them; with none, the dialog is cancelled.
//!                     A scripted run never opens a native dialog, so the dialog waits for this step (a script says it after the click
//!                     that asked, then waits for what the answer does)
//! answer_save [PATH]   answer the oldest dialog for a new file that the app asked for (Export Thread..., Save on a card that shows a picture
//!                     or a table) with where to keep it: a folder keeps the name that the app suggested, any other path is the file itself;
//!                     with none, the dialog is cancelled. A scripted run never opens the system's panel for it either, so it waits for this step
//! settingsagentfolders   gives Settings, Agents the folders under this run's home as the person's own, so that the sheet that sets up every agent and the one that takes Cursio out open
//!                     and write there as in a window that is not a trial (a scripted run keeps its data apart, and they refuse); only a home that a scripted run made is taken; offscreen runs only
//! shortcutchange      stages the ask about default keys that an update changed: the data folder is given a record of an older version in which `find`, `hide` and `quit-and-end-sessions`
//!                     had other keys, and the window reads it as it does at a start, so the line at the foot asks (`Keep previous`, `Use new`) and the Keyboard page keeps its strip; a
//!                     config with `[keys]` that gives another command the key `cmd-f` makes the list mark that the new key is shared; offscreen runs only
//! imagelaunch DIR     puts up the card of a Cursio that runs from a disk image, made from folders of the script's own: DIR holds `Volumes/Cursio/Cursio.app` (the app that runs), `Applications` and
//!                     `home/Applications` (the folders that installed apps are looked for in); the look is the one a start makes, nothing outside DIR is looked at, and `describe` says what it found
//!                     and offers (`image launch ...` lines); offscreen runs only
//! diagevent KIND WORDS   puts one event into the stream of the Diagnostics page's Events card, as an event of that kind that happens now (`window`, `link`, `agent` or `call`;
//!                     WORDS is the rest of the line); offscreen runs only
//! diaggpu BUSY NAME:PART...   says what the GPU does, so that the page's GPU card shows the same on every Mac: BUSY is the whole percent the device is busy (or `none`), and each
//!                     NAME:PART is a program (`_` is a space in its name) with its part of every second, from 0 to 1; offscreen runs only
//! diagconsole REQUEST   puts REQUEST in the line of the Diagnostics page's Server console, instead of what was there (`ctl diagnostics-console-send` sends it); offscreen runs only
//! browserstart WORDS   says to the start page of an empty Browser what its sources are, so that the same servers and pages stand there on every Mac: `project NAME` (or `none`) is the Project
//!                     of the tab (left unsaid, it is the tab's own), `mine PORT...` the ports that its panes found, `others PORT...` the ones that other panes found, `visit URL TITLE...` a page seen there (it is kept as any
//!                     visit is, and refused where any would be), and `off` gives the real sources back; offscreen runs only. No port is looked at and nothing is opened by it
//! services_ask WORDS   what the Services menu hands over when a person selects WORDS in another program and chooses Ask the agent in Cursio: they are read as
//!                     the system's answer reads them (`deeplink::selection`) and go the road that the system's hand-over goes, so a Thread of its own opens with them on its line
//!                     (`\n` and `\t` are escapes of WORDS; no words at all is a selection of blanks, which the window refuses in a sentence)
//! services_attach PATH...   the same for the files that a person picks and sends with Attach to a Cursio Thread: a Thread of its own opens, and they go along with its next message
//! settingslibrary name fix   type into the form of Settings -> Library (`name`, `first` or `second` is the field)
//! themeeditor background #102030   type into a field of the sheet that edits a colour scheme (`name`, or the word of a well: `background`, `text`,
//!                     `accent`, `cursor`, `selection`, or of one of the sixteen colours of the terminal: `red`, `bright_red`, as the file of a look says them),
//!                     in place of what was there (`ctl theme-editor-save` is Save, `ctl theme-editor-revert` Revert)
//! settingscatalogue line x   type into the form of an agent of your own, Settings -> Agents (`name`, `line` or `env`), or into the search of
//!                     `Find an agent` (`find`)
//! settingsterminalcommand fish -l   type in the field of the Terminal command block, Settings -> Terminal (in place of what was there; `ctl terminal-command-use` is Use)
//! settingsautomation agent claudee   type into the form of an Automation, Settings -> Automations (`name`, `about`, `when`, `project`, `agent`, `prompt`, `command` or `check` is the field), in place of what was there; with no text the field is emptied
//! settingstyping -x   type into whichever field of the settings has the keyboard, in place of what was there: any one-line field and the text areas (`Custom instructions`, the two asks).
//!                     Press the field first (`ctl branch-prefix-field`, `ctl custom-instructions-field`, `ctl this-mac-name-field`); no field with the keyboard is said on stderr
//! dump /tmp/s.txt     the visible screen as text
//! history /tmp/h.txt  how many lines of history each terminal holds (a tab in the background lets go of most)
//! selection /tmp/s.txt   the selected text
//! clipboard /tmp/c.txt   the text on the clipboard (a picture reads as its kind and size,
//!                     `<image png 69 bytes>`); `clipboard set TEXT` puts
//!                     some there, `clipboard file /tmp/t.txt` puts the text of a file there
//!                     as it is (its line breaks stay), and `clipboard image /tmp/p.png` puts a
//!                     picture there, as a screenshot is (an offscreen build
//!                     only: the real clipboard is the user's)
//! describe /tmp/s.txt    the tabs and panes, which one is focused
//! remark TEXT         type TEXT in the sheet of the remark key (a trial window has it: `key alt-cmd-shift-r` opens it, `key enter` keeps what was typed,
//!                     `key escape` leaves it); `describe` says `remark: writing "..."`, then `remark: kept 001` while the line is at the foot
//! tabnames /tmp/s.txt    what each tab says of itself, as the strip, the sidebar and the lists draw it
//! facts /tmp/s.txt       what each tab knows about itself: its branch, its ports, the last thing its agent said
//! chat /tmp/s.txt     the conversation of the agent in the pane in front, when it tells one
//! card_first_frame /tmp/s.txt   a line for each card of a head that is drawn (its card, its programs, its menu, the list of what is going on, the door of a hand-off): the size it
//!                     had in the first frame that drew it, the size it has now, and `same` or `differs`: a card opens at the size it keeps
//! window /tmp/w.txt      where the window is: x y width height
//! inwindow settings   the settings are a window of their own: the steps after this one are for that window (`agent` is the same for the window of an agent that was
//!                     moved out of the first (`Move to window`), while no settings window is open; `resize agent W H` sizes it; `main`: the first window; `auto`: each step
//!                     finds its own, as it does until the script says: a `ctl` goes to the window that drew the control, a key and a `render` to the window that the last `ctl`,
//!                     `click` or `scroll` was for, and to the settings window while none has been since it opened; a scene that wants the first window while the settings
//!                     window is open and the hand is in it says `inwindow main` before the `render`)
//! settingsshot /tmp/s.png [backdrop]   a picture of the settings window whichever window the hand is in, as `render` takes one of the window that the hand is in
//! scale /tmp/s.txt       the window's scale: how many pixels a point is (2 on a Retina Mac, 1.25 on a PC at 125 per cent), as a number on a line
//! pictures /tmp/p.txt [all]   what the bounded cache of pictures holds now (an offscreen build): a line of totals (pictures held, the bytes its bound counts, the decoded pixels, how many
//!                     are reading, shrinking, held small, held whole or refused) and, with `all`, a line for each picture, the one drawn longest ago first
//! dpi 150             on Windows, tell the window that it is on a screen of 150 per cent, as it is when it is moved to one: the pictures that follow are
//!                     drawn at that scale (`start@1.5x.png`) and the window keeps its size in points. Nothing of the display is set. A Mac says it has no such step
//! resize 900 600      resize the window (points); `resize settings 900 600` is the settings window
//! hover 400 300       move the pointer without pressing (also takes `cmd`)
//! mods cmd            press or release modifier keys: cmd, shift, alt, ctrl, none
//! shot /tmp/s.png     a screenshot of the window. On a Mac, a capture of the screen where the window is (the compositor's own picture); on Windows the
//!                     window drawn into a picture by the offscreen build, as `render` does it (an app that is not an offscreen build says so on stderr
//!                     and writes nothing): no screen is ever captured, so nothing of a person's desktop is in a picture
//! shotr 40 80 900 600 /tmp/r.png   a screen region (points). On Windows a region of the window's own picture, in the window's points
//!                     (the same offscreen build, the same file name as `render`'s)
//! frame               lay out and paint now (every step starts with one)
//!                     `ctl NAME` clicks the middle of the box where the control was last drawn: `frame` twice after a `render` or a layout shift;
//!                     `agent start` prints its pane's id before the window has placed the pane: wait for `describe` to show `pane <id>:` first
//! bench 120 /tmp/b.txt   lay out and paint 120 frames, a sixtieth of a second apart, and write how long each took (mean, median,
//!                     95th percentile and worst, in milliseconds, by the clock on the wall and by the CPU time of the thread, which a
//!                     busy machine does not stretch; `busy_ms` is all the CPU time that thread used for a frame, with what it was
//!                     told in between): what a window costs while a program streams into it
//! strip /tmp/s 0 75 150 300   pictures of the window taken that many milliseconds after the step began: kept in memory
//!                     and written as /tmp/s-<ms>.png afterwards (on Windows /tmp/s-<ms>@<scale>x.png, as `render` names its picture), so that
//!                     writing one does not slow the next, and /tmp/s.txt says
//!                     when each was really taken (a picture of a move; needs the `offscreen` feature; `CURSIO_MOTION=1` for a move;
//!                     `CURSIO_STRIP_BACKDROP=0f1014` lays them over that colour and not the light one, for a dark window)
//! frametimes 20 /tmp/f.txt   draw a frame every 16 ms for 20 seconds, as a window that is looked at does, and write how long
//!                     the frames took: `frames=N p50=.. p95=.. max=.. mean=..` in milliseconds (what a stream costs a frame)
//! stamp /tmp/t.txt    write the time of this step to the file, in seconds since 1970 with six decimals (the wall clock): a script that
//!                     measures how long a key takes to reach a far computer (`heavy_output_gui.sh`) puts it beside the time that a
//!                     stand-in ssh saw the key go by. The frame that every step begins with is drawn first, and so is the one of the
//!                     step after, so the time between the stamp and the key is the longer by about a frame: an upper bound
//! render /tmp/s.png [backdrop]   draw a frame to a file, over a colour such
//!                     as d7dae0, without showing the window (needs the
//!                     `offscreen` feature). The picture is the window's size in points times its scale. On Windows the scale is in the
//!                     file's name (`/tmp/s.png` is written as `/tmp/s@1.25x.png`; a name that already ends in `@<scale>x` is kept), and the
//!                     picture is drawn by Direct3D 11 and DirectWrite, the renderer of the real window, into a texture that is read back:
//!                     not by Metal and CoreText, so the face, the smoothing of its edges and the scale are not the Mac's. While the settings window
//!                     is open the picture is of the window that the hand is in (`inwindow`, above; `settingsshot` takes the settings window)
//!                     `CURSIO_QUADS=1` writes a table of what the frame painted beside the picture (`s.quads.tsv`: one line for each quad with its place, its four
//!                     corners, its four border widths and its fills, in points; `harness/quads.rs`) and the names of the controls drawn so far with their boxes
//!                     (`s.controls.tsv`, what `controls` writes), for counting shapes from what was drawn
//! theme               switch between light and dark
//! system dark|light|auto   what the Mac says its look is (a scripted run has no system to turn): the window that follows it between two
//!                     looks of its own (`theme_light`, `theme_dark`) puts on that side's, as it does when the real system turns; `auto` gives
//!                     the platform's own answer back (light in a test)
//! bell                ring the bell in the focused pane, as a program would
//! notice LEVEL WORDS  the window says WORDS in the line at its foot, as its own code says them; `note LEVEL WORDS` says them in the corner of the pane in front and
//!                     `toast LEVEL TITLE | MORE` as the message of a plugin called Stand. LEVEL is info, ok, warn or error; `\n` in the words is a line break
//! chatstart CMD       start a chat as the window does: a new pane, in the place of the one in front, whose shell is given CMD
//!                     (`cursio acp ... -- agent`). The pane has a key of its own, which the conversation is heard by; a
//!                     `cursio acp` that `type` puts into a plain pane has none and is no chat
//! plugindraft ID LINE [selection]   the line LINE of the plugin ID in the menu of the field of the Thread in front, pressed as a person presses it (an offscreen build; the menu is
//!                     the system's and no script can press a line of it); `selection` is for the words that are selected in the field, else it is for all of the draft. The line is looked
//!                     for among those that plugins offer now, so a plugin that is not on, or has no such line, is told as one quiet line in the Thread
//! startpage [split [down]]   a new tab that is the page of tiles, as the plus makes it where a new tab is a Thread (a scripted run's new tab is a Terminal
//!                     unless the config says `new_tab = "thread"`, so a script that wants the page for the first frame says this instead); with
//!                     `split` the Thread in front is split to the right and the new pane is the page, as Split right does where a new tab is a Thread,
//!                     and with `split down` it is split down, as Split down does (the page is a Thread that has said nothing, so a second one splits
//!                     it again: three pages one over the other, a half and two quarters of the height; the key Equalize panes, `ctrl-cmd-=`, makes them
//!                     thirds, as a config with `autobalance_panes = true` does when a pane opens, and it used to give every split a half)
//! sever               cut the connection to the session server
//! lose                the pane in front is told that the session server is gone for good, as it is when the server does not come back (an offscreen
//!                     build: `sever` mends itself in a moment, so only this holds the lost state still for a picture)
//! procs COMMAND | MEMORY [| FOLDER] ; ...   what the pane in front runs, GIVEN (an offscreen build; `procs none` is nothing): under the golden
//!                     check the window never looks at the machine for a pane's programs, and a look at a real one gives a memory word that moves
//!                     between two draws of one scene (`4 MB`, then `13 MB`). Each program is a command as it is typed, its memory (`528K`, `13M`,
//!                     `1.5G`) and the folder it works in; the card, the head's word and the tab's card read the sample as they read a real one, and
//!                     it is never looked at again (`workspace/proc_seed.rs`). It is given to the pane in front, so a Thread's is given after its
//!                     `wait_for chat 30000 ready: yes`, and the next step draws it
//! machine devbox      bring a machine of the config to the front
//! letgo devbox        let go of a machine, as its chip's close button does
//! machines /tmp/m.txt    the machines, which one is in front
//! hotkey              what the global shortcut does: show, or hide
//! show, hide          bring the window, or send it away
//! style dropdown      the window that drops down, or `window`
//! fullscreen on       the window that comes over full-screen apps, or `off`
//! close               what the red button does
//! active no           pretend the window is in front (`yes`), away (`no`),
//!                     or leave it to the system (`auto`)
//! warm yes            let the window hold an adapter ahead of a switch to a Thread (`yes`), as a person's window does, or not (`no`, what a
//!                     scripted run does unless it says): a script that measures a switch says it first, and gives the screen two quiet seconds.
//!                     An adapter is started only while the window is in front (`workspace/warm.rs`), which a scripted window is not unless
//!                     it says `active yes` too: `warm yes` alone starts none
//! notified /tmp/n.txt    what was said to the system, and what waits for a look
//! reveal              click the last notification
//! banner allow        press a button of the last banner that was told with buttons (an ask's, or a limit's reset): `allow`, `deny`,
//!                     `continue` or `open` (`click` is the banner's own body). A script cannot press a banner of the system, so this
//!                     calls the function that the system's callback calls (`Shell::banner_pressed`); a banner that is no longer on
//!                     show is dead to it, as to a hand
//! rail /tmp/r.txt     what the rail shows: the agents, the card, the windows
//! railpick 2          click the second mark of the pill
//! railclick card 200 40   click in a window of the rail (`pill` or `card`)
//! railkey card enter  press a key in a window of the rail
//! gallery            the design gallery over the window (`gallery off` puts it away; an offscreen or scripted run only)
//! railhover pill 34 36   move the pointer to a point of a window of the rail, without pressing (a picture of a hovered item)
//! railtype hello      type in the card's reply
//! railshot card /tmp/c.png [backdrop]   a picture of a window of the rail (on Windows the scale is in the file's name, as `render`'s is)
//! railmove 0.2 left   put the rail 0.2 of the way down the edge (0 top, 1 bottom, 0.5
//!                     the middle), at the left edge or the `right` one
//! railpointer 1400 450 down   put the pointer there with its button down, as
//!                     a drag by hand would (`up` lets go; `off` takes it away)
//! raildo grab         the button went down on the rail: it follows the pointer
//! raildo stop         what a click in the card does, without the click: pick N,
//!                     close, reveal, reply TEXT, choose N, stop, seen, flip,
//!                     dismiss; and `next`, the key that goes to the agent that has
//!                     waited longest (the pill says which; `describe` has it as `voice:`)
//! raildo tile 2       the key of the second tile (Ctrl-Opt-2); `raildo drop 2 /a/x.png /b`: files let go on it (paths split at
//!                     blanks); `raildo keys on`: the bubbles show the keys of the tiles as if the system had given them (a
//!                     scripted run asks it for none; `off` takes them away)
//! rail on|off         the menu bar menu's Agent Rail item
//! point open          the key for pointing at the screen: the frame comes up, or goes
//! point access yes    pretend macOS lets Cursio see the screen (`no`: it does not;
//!                     `ask`: it is asked, which a scripted run answers with no)
//! point drag 100 80 400 300   draw a frame, as a person would with the mouse (`hold`:
//!                     without letting go, for a picture of it)
//! point click 50 50   a click in the frame (it frames nothing, and cancels)
//! point key escape    press a key in the frame
//! point allow         the button that has macOS be asked (`notnow` is the other)
//! point report /tmp/p.txt   what there is of the frame and the picture
//! pointshot /tmp/p.png [backdrop]   a picture of the frame (an offscreen build; on Windows the scale is in the file's name)
//! quick open          the command of the quick-entry bar: it comes up over the window, or goes away when it is up
//! quick type TEXT     type in the bar's field (`\n` is a new line)
//! quick key enter     press a key in the bar (`cmd-enter`, `escape`, `tab`, `down`, `1`)
//! quick click X Y     press at a place of the bar's window (the room round the card is clear: a click there is outside the bar)
//! quick attach PATH...   put files on the bar, as the chooser of its `+` and a paste of files do (a script cannot answer the chooser)
//! quick ctl NAME      click the control of the bar that is called NAME (`quick-entry-send`, `quick-entry-target`,
//!                     `quick-entry-target-N`, `quick-entry-choice-N`, `quick-entry-chip-remove-N`, `quick-entry-attach`,
//!                     `quick-entry-frame`, `quick-entry-voice`; an offscreen build)
//! quick report /tmp/q.txt   what the bar shows (target, waiting, choices, placeholder, text, list, note) and what the shell keeps
//!                     of it (draft, whether the window is shown, who was sent to last)
//! quickshot /tmp/q.png [backdrop] [all]   a picture of the bar: the card and the list under it, or the whole window with `all` (on Windows the
//!                     scale is in the file's name)
//! qterm open          the command of the quick terminal: its panel comes up over everything, or goes away when it is up (the shell in it lives on)
//! qterm type TEXT     type into the quick terminal's shell (`\n` is Return)
//! qterm key enter     press a key in the panel (`cmd-w` puts it away, `ctrl-c`, `up`)
//! qterm blur          the keyboard left the panel, as a click on another window takes it (it goes when `hide_on_blur` is on and 300 ms have gone)
//! qterm drag GRIP [done]   a side of the panel (`top`, `bottom`, `left`, `right`) is dragged to where `railpointer X Y up` put the pointer; `done` is the button coming up
//! qterm report /tmp/t.txt  what the panel shows and keeps (up or away, its frame and shares, the shell and its screen, the switches)
//! qtermshot /tmp/t.png [backdrop]   a picture of the panel's own window over a backdrop (an offscreen build; on Windows the scale is in the file's name)
//! if TEXT => STEP    the step only when TEXT is on the screen of the pane in front (what a real agent
//!                     asks, a key is not to answer blind: `if Update available => key esc`)
//! ime TEXT [CURSOR]   what an input method does while a word is made up: TEXT is shown at the cursor of the
//!                     pane in front, underlined (nothing is typed yet); a last word that is a number is where
//!                     the caret is in it, in UTF-16 units. `describe` lists it as `[composing: ...]`
//! commit TEXT         what it does when the word is chosen: TEXT is typed into the program, once
//! quit
//! wait_for dump 20000 TEXT   wait until TEXT is in what `dump` writes (or `describe`, `rail`, `tabnames`, `facts`, `chat`,
//!                     `history`, `notified`, `clipboard`), for at most that many milliseconds, looking every 50: a step that needs something to
//!                     have happened waits for it and not for a guess. When the time is out it says what it saw, on
//!                     stderr, and goes on (the check that follows then fails with the file it reads). The one who RUNS
//!                     a script may set `CURSIO_SCRIPT_STRICT=1`: the run then ends at the first wait that gives up
//!                     (or that cannot be read) with a `cursio: FAIL - ...` line and exit code 3; and
//!                     `CURSIO_SCRIPT_WAITS_LOG=FILE` adds a line to FILE for each give-up (the census of a suite). `clipboard` is what the step of
//!                     that name writes (`<none>` when nothing is on it): a press on a Copy button is followed by `wait_for clipboard 5000 THE-TEXT`
//!                     that it copies, and not by a `wait` that guesses how long the copy takes
//! bench start ...     the long chat's frame-time and resident-memory measurement, a word after `bench` instead of a count
//!                     (`start`, `draw`, `wait_ready`, `scroll`, `scroll_while_working`, `hover`, `resize`, `fold`, `report LABEL FILE`)
//!                     `bench keys SECONDS GAP_MIN GAP_MAX FILE [OPTION ...]` types into the Thread in front at random gaps while frames are drawn at 60 Hz, and times each key from the
//!                     moment it was due to the end of the frame that shows it (the options put a long message in the field first, say where the caret is and what is typed,
//!                     and the summary counts the lines that the text engine laid out for each key and frame); `bench open LIMIT_MS FILE [chatstart LINE]` times a Thread that
//!                     is started until it is ready (`harness/bench_keys.rs`)
//! serve DIR [IDLE_MS]   the last step of a script that is FED while it runs (the monkey): when the steps in hand are done, the run waits for the
//!                     file DIR/chunk-0001.txt, runs its lines, writes DIR/chunk-0001.done, waits for chunk-0002.txt and so on, so that the one who
//!                     feeds it reads what the window shows (`describe`, `controls ... fresh`) before it writes the next chunk. No chunk for
//!                     IDLE_MS (60000 when left out) and the app ends. `serve.rs`
//! tick 50             step the virtual motion clock (`widgets::advance_clock`) by 50 ms and draw one frame (`CURSIO_MOTION=step`); a wait for the next chord of a key sequence
//!                     whose 1.5 s are over is settled here (the chords go back to the window), as a timer does it in a real run
//! motionstrip /tmp/m 0 50 100 150   step the virtual clock through non-decreasing offsets from its start, render
//!                     `/tmp/m-<t>.png` at each offset, stitch `/tmp/m.png` with 2 px `#2a2d36` separators, and write
//!                     `/tmp/m.txt` (`t=<t>ms clock=<clock>ms`)
//! track /tmp/t.tsv ctl-name 0 50 100 150   step the virtual clock through non-decreasing offsets and write a TSV
//!                     `t_ms\tx\ty\tw\th\topacity\tdx\tdy` of the named control's drawn bounds, opacity, and offset
//! flashes start [png DIR]   write down every frame that is drawn from here on (the places of the Thread's rows, field, pill, line, cards and scroll thumb, and the list's
//!                     numbers: `chat_ui/flash_frames.rs`); with `png` a picture of the two frames of each flash, jump, blink or reflow goes into DIR
//! flashes stop OUT [frames FILE]   end it, write the findings to OUT as lines (`frame`, `element`, `kind`, `why`) and the frames to FILE, and say the counts on stderr
//! ```
//!
//! In `CURSIO_MOTION=step`, `wait` is wall time (use `wait_for` for agent/PTY readiness) and only `tick`, `motionstrip`,
//! and `track` advance `widgets::now()`. GPUI's `with_animation` renders its steady end state
//! (`cx.reduce_motion() == true` is set by `follow_the_system` in `step` mode so GPUI never samples wall-clock
//! `Instant::now()`), while Cursio's `Eased`, `Rolling`, `MotionReveal`, `Shimmer` (the band is where the stepped clock says), and
//! workspace transitions step deterministically with `widgets::now()`.

use crate::config::SummonStyle;
// The CPU time of a thread, which each system counts its own way.
use crate::os_time::thread_cpu_ms;
use crate::shell::Shell;
use crate::summon::Command;
use crate::workspace::Workspace;
use gpui_kit::{
    AnyWindowHandle, App, Capslock, Entity, ExternalPaths, FileDropEvent, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers,
    ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput,
    Point, ScrollDelta, ScrollEvent, ScrollSource, TouchPhase, WeakEntity, point, px,
};
use std::time::Duration;

/// Where a command of a script writes when the script names no file: a file of this name in `os_paths::script_dir`.
fn script_file(name: &str) -> String {
    crate::os_paths::script_dir().join(name).display().to_string()
}

/// The keystroke that the words of a script name (`cmd-shift-p`, `escape`). The words come from a file, so they are never a static string:
/// they are read with this host's own spelling of the keys (`Keystroke::parse_with_os`), as the kit's keymap loader reads a binding.
fn keystroke_of_words(words: &str, cx: &gpui_kit::AsyncApp) -> Result<Keystroke, gpui_kit::InvalidKeystrokeError> {
    let (os, mapper) = cx.update(|cx| (cx.platform_info().os, cx.keyboard_mapper().clone()));
    let keystroke = Keystroke::parse_with_os(&host_keys_of(words), os)?;
    Ok(as_pressed(keystroke, |chord| gpui_kit::KeybindingKeystroke::new_with_mapper(chord, false, mapper.as_ref()).inner().clone()))
}

/// A keystroke of a script as the window of a PC is given it when a hand presses the same keys. The system names a press by the character that the key types, and Shift is spent on
/// turning a sign or a digit into its shifted sign: Control, Shift and the backslash arrive as `ctrl-|`, never as `ctrl-shift-\`. The window's keymap is made the same way (the
/// platform's keyboard mapper turns `ctrl-shift-\` into `ctrl-|` when it is bound), so a keystroke that is dispatched as the words say it matches no binding that holds Shift and a
/// sign, and the key reaches the program in the pane as the byte that it types (`^\`) instead of opening what it is bound to. `read` is the mapper's own reading of a chord. It is
/// asked for a chord that holds Control or Alt (a typed sign is no chord, and a script that presses one has always pressed it as written), and only on a PC: a Mac reads its keys as they are.
fn as_pressed(keystroke: Keystroke, read: impl FnOnce(Keystroke) -> Keystroke) -> Keystroke {
    if !crate::keymap::windows::windows_keys() || !(keystroke.modifiers.control || keystroke.modifiers.alt) {
        return keystroke;
    }
    read(keystroke)
}

/// The words of a key as this host says them. A script is written once for every host and says `cmd` for the key that a Mac calls Command, which is the key that
/// the window reads as its secondary one (`keymap::windows::secondary`): Control on a PC. Left as it is, `cmd-t` is the Windows key and `t` there, which nothing
/// binds. Swapping the word for `ctrl` is no better for a command of the window: it takes Control WITH Shift (or Alt with Shift) on a PC and never Control and a letter alone, which a
/// shell reads (`keymap::windows`, rules 1 and 2), so `ctrl-p` binds nothing and the palette stayed shut. A chord that a command of the table has on a Mac is therefore answered with the
/// chord that the same command has on a PC, at the same place of its list (the PC's list keeps the Mac's order; where it is shorter, as for the palette's second key, the first one is
/// taken), whatever order the script writes its modifiers in. A command that has no key on a PC leaves the words as they are: the press does nothing, and is never a Control chord that
/// a program in a pane would read. A chord that no command holds takes the swap, and so do the six that a command has in a pane or in the main window and that a field, a pane's
/// Control-C and Control-V, the browser, the Settings page's search, the palette's split, a Thread's send (Command-Return, which a terminal pane's `Split pane best fit` has too)
/// and the Undo of a field (Command-Z, which the table gave `Undo the last archive` in the window) read by hand with the secondary key: a script says the same words for both places, and those are the by-hand readings that it most often means. Words that name no `cmd` and every word on a Mac or in the window's own tests (they press the Mac's keys and pin what the table says of them)
/// stay as they are. Where two commands hold one chord on a Mac, the one that has a chord of its own at that place on a PC is the one the script means.
fn host_keys_of(words: &str) -> String {
    use crate::keymap::chord::Chord;
    const READ_BY_HAND: [&str; 6] = ["cmd-a", "cmd-c", "cmd-enter", "cmd-f", "cmd-v", "cmd-z"];
    if !crate::keymap::windows::windows_keys() {
        return words.to_string();
    }
    let swapped = words.split('-').map(|part| if part.eq_ignore_ascii_case("cmd") { "ctrl" } else { part }).collect::<Vec<_>>().join("-");
    // No `cmd` in the words, or words that are not one chord: nothing to look up.
    let Some(chord) = Chord::parse(words).filter(|_| swapped != words) else { return swapped };
    if READ_BY_HAND.iter().any(|by_hand| Chord::parse(by_hand).as_ref() == Some(&chord)) {
        return swapped;
    }
    let mut held = false;
    // A chord that two commands hold on a Mac (the start of a Thread and a pane's last output have Shift-Command-Up) means the one that has a chord of its own at that place on a PC: the first
    // holder's first chord answers only when no holder has one.
    let mut fallback: Option<String> = None;
    for row in crate::keymap::table::ROWS {
        for bind in row.binds {
            let Some(place) = bind.chords.iter().position(|mac| Chord::parse(mac).as_ref() == Some(&chord)) else { continue };
            held = true;
            let pc = crate::keymap::windows::defaults(row, bind.context);
            if let Some(answer) = pc.get(place) {
                return answer.clone();
            }
            if fallback.is_none() {
                fallback = pc.first().cloned();
            }
        }
    }
    if let Some(answer) = fallback {
        return answer;
    }
    if held { words.to_string() } else { swapped }
}

/// What a script gives the Thread in front for the strip of a conversation that it cannot hold (`callgear`): the model that the strip is drawn from, in the phase asked for, and the gear that a
/// conversation gives it, with the names and the voices that the script makes up.
#[cfg(feature = "offscreen")]
fn call_gear_seed(phase: &str, with_gear: bool) -> (crate::call_panel::Model, Option<crate::call_panel::Gear>) {
    use crate::call_panel::{Gear, Model, What};
    use crate::voice::turns::{Agent, Binding, Call, CutIn, Mode, Pause, Phase, Snapshot};
    #[cfg(target_os = "macos")]
    if let Some(stage) = match phase {
        "device-lost" => Some(crate::codex_bridge::subscription::Stage::DeviceUnavailable),
        "direct-live" => Some(crate::codex_bridge::subscription::Stage::Listening),
        _ => None,
    } {
        let (mut model, _) = call_gear_seed("ready", false);
        model.what = What::Direct { scoped: false, call: 1, stage, mic: Default::default(), history: false, window: false };
        return (model, None)
    }
    let phase = match phase {
        "speaking" => Phase::Speaking,
        "paused" => Phase::Paused(Pause::Person),
        "input-lost" => Phase::Paused(Pause::Device),
        _ => Phase::Idle,
    };
    let snapshot = Snapshot {
        call: Call(1),
        binding: Binding { thread: 1, host: String::new(), agent: Agent::Codex, account: String::new(), generation: 0 },
        phase,
        mode: if phase == Phase::Paused(Pause::Device) { Mode::HandsFree } else { Mode::PushToTalk },
        armed: false,
        muted: false,
        listening: false,
        words: String::new(),
        saying: None,
        grace_left: None,
        levels: Vec::new(),
        notice: None,
        kept: None,
        ask_waits: false,
        reply_held: false,
        cut_in: CutIn::Off,
        kept_ways: Default::default(),
        message: None,
        message_caret: 0,
        message_blocked: None,
        last: None,
    };
    let model = Model {
        agent: "Codex".into(),
        thread: "fix-parser".into(),
        computer: String::new(),
        key: String::new(),
        toggles: false,
        what: What::Call { snapshot: Box::new(snapshot) },
        elapsed: Some(std::time::Duration::from_secs(15)),
    };
    let gear = with_gear.then(|| Gear {
        language: "en-US".into(),
        languages: vec![("English".into(), "en-US".into()), ("Russian".into(), "ru-RU".into()), ("German".into(), "de-DE".into())],
        voice: String::new(),
        voices: vec![("System".into(), String::new()), ("Samantha".into(), "Samantha".into()), ("Daniel".into(), "Daniel".into())],
        speed: crate::config::SpeechRate::Normal,
        can_hear: true,
    });
    (model, gear)
}

/// The workspace of the machine in front, if it is connected.
fn front(shell: &WeakEntity<Shell>, cx: &App) -> Option<Entity<Workspace>> {
    shell.read_with(cx, |shell, _| shell.workspace()).ok().flatten()
}

/// Applies any pending terminal, notice, or chat events in the panes of the front workspace before a script step reads
/// what is shown.
fn flush_terminals(shell: &WeakEntity<Shell>, cx: &mut gpui_kit::AsyncApp) {
    cx.update(|cx| {
        if let Some(workspace) = front(shell, cx) {
            workspace.update(cx, |workspace, cx| workspace.flush_terminals(cx));
        }
    });
}

/// Builds the GPUI application: in a scripted run (`CURSIO_SCRIPT`), wraps the platform so clipboard reads and writes
/// stay in process-local memory and never contend on the shared macOS system pasteboard (`NSPasteboard.generalPasteboard`).
/// On the Mac a window that a person uses is wrapped too, for the sake of its text system (`text_of`); the wrapper of a run that no script
/// drives hands every call on to the platform as it is made.
pub fn application(scripted: bool) -> gpui_kit::Application {
    let platform = gpui_kit::platform::current_platform(false);
    let platform: std::rc::Rc<dyn gpui_kit::Platform> =
        if scripted || cfg!(target_os = "macos") { std::rc::Rc::new(ScriptedPlatform::new(platform, scripted)) } else { platform };
    gpui_kit::Application::with_platform(platform)
}

/// The text engine of the Mac with a memory in front of it (`text_memo`). The offscreen build can take the memory away (`CURSIO_TEXT_MEMO=0`), to see what a key costs
/// without it, or have every answer from it asked of the engine too (`CURSIO_TEXT_MEMO=check`), to see that the two say the same.
#[cfg(target_os = "macos")]
fn remembered(engine: std::sync::Arc<dyn gpui_kit::PlatformTextSystem>) -> std::sync::Arc<dyn gpui_kit::PlatformTextSystem> {
    #[cfg(feature = "offscreen")]
    {
        match std::env::var("CURSIO_TEXT_MEMO").as_deref() {
            Ok("0") => return engine,
            Ok("check") => return std::sync::Arc::new(crate::text_memo::Remembering::checking(engine)),
            _ => {}
        }
    }
    std::sync::Arc::new(crate::text_memo::Remembering::new(engine))
}

/// The text system that a window draws with: the platform's own, on the Mac behind the memory above, and in the offscreen build behind the count of the lines laid out
/// (`text_count`) as well.
fn text_of(platform: &dyn gpui_kit::Platform) -> std::sync::Arc<dyn gpui_kit::PlatformTextSystem> {
    let engine = platform.text_system();
    #[cfg(target_os = "macos")]
    let engine = remembered(engine);
    #[cfg(feature = "offscreen")]
    let engine: std::sync::Arc<dyn gpui_kit::PlatformTextSystem> = std::sync::Arc::new(text_count::Counting(engine));
    engine
}

/// What the dialogs for paths that a scripted run asked for wait on, the oldest first: each is answered by a step `answer_paths`.
type PathAnswer = futures::channel::oneshot::Sender<gpui_kit::Result<Option<Vec<std::path::PathBuf>>>>;
static PATH_PROMPTS: std::sync::Mutex<std::collections::VecDeque<PathAnswer>> = std::sync::Mutex::new(std::collections::VecDeque::new());

/// What a scripted run says the Mac's look is, by the step `system`: none until it is said, and then the platform answers with this one.
static SYSTEM_LOOK: std::sync::Mutex<Option<gpui_kit::WindowAppearance>> = std::sync::Mutex::new(None);

/// The word of the step `system` as what the platform is to answer: `dark` and `light` are a look, `auto` is none (the platform's own),
/// and a word that is none of the three is no answer at all.
fn system_look_word(word: &str) -> Option<Option<gpui_kit::WindowAppearance>> {
    match word {
        "dark" => Some(Some(gpui_kit::WindowAppearance::Dark)),
        "light" => Some(Some(gpui_kit::WindowAppearance::Light)),
        "auto" => Some(None),
        _ => None,
    }
}

/// The oldest dialog for paths that is waiting is answered with `paths`; with none, as if the person had pressed Cancel. Whether there
/// was one waiting is the answer.
fn answer_path_prompt(paths: Vec<std::path::PathBuf>) -> bool {
    let waiting = PATH_PROMPTS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).pop_front();
    waiting.is_some_and(|asked| asked.send(Ok((!paths.is_empty()).then_some(paths))).is_ok())
}

/// A dialog for a new file that a scripted run asked for, and the name that the app suggested in it, which an answer that is a folder keeps.
struct SaveAsked {
    answer: futures::channel::oneshot::Sender<gpui_kit::Result<Option<std::path::PathBuf>>>,
    suggested: Option<String>,
}

/// What the dialogs for a new file that a scripted run asked for wait on, the oldest first: each is answered by a step `answer_save`.
static SAVE_PROMPTS: std::sync::Mutex<std::collections::VecDeque<SaveAsked>> = std::sync::Mutex::new(std::collections::VecDeque::new());

/// The dialog for a new file that the app asks for in a scripted run: it joins the queue of the step `answer_save`, and the system's panel is never opened.
fn ask_for_a_new_path(suggested: Option<&str>) -> futures::channel::oneshot::Receiver<gpui_kit::Result<Option<std::path::PathBuf>>> {
    let (answer, asked) = futures::channel::oneshot::channel();
    SAVE_PROMPTS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push_back(SaveAsked { answer, suggested: suggested.map(str::to_string) });
    asked
}

/// Where the file goes for the path that a script gave the dialog: a folder keeps the name that the app suggested, as a person does who picks a folder in the panel and leaves the
/// name, and any other path is the file's own.
fn saved_at(chosen: &std::path::Path, suggested: Option<&str>) -> std::path::PathBuf {
    match suggested {
        Some(name) if chosen.is_dir() => chosen.join(name),
        _ => chosen.to_path_buf(),
    }
}

/// The oldest dialog for a new file that is waiting is answered with where to keep it; with none, as if the person had pressed Cancel. Whether there was one waiting is the answer.
fn answer_save_prompt(chosen: Option<std::path::PathBuf>) -> bool {
    let waiting = SAVE_PROMPTS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).pop_front();
    waiting.is_some_and(|asked| {
        let at = chosen.map(|chosen| saved_at(&chosen, asked.suggested.as_deref()));
        asked.answer.send(Ok(at)).is_ok()
    })
}

#[derive(Default)]
struct ScriptedClipboard {
    clipboard: std::sync::Mutex<Option<gpui_kit::ClipboardItem>>,
    #[cfg(target_os = "macos")]
    find_pasteboard: std::sync::Mutex<Option<gpui_kit::ClipboardItem>>,
}

impl ScriptedClipboard {
    fn read(&self) -> Option<gpui_kit::ClipboardItem> {
        self.clipboard.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    fn write(&self, item: gpui_kit::ClipboardItem) {
        *self.clipboard.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(item);
    }

    #[cfg(target_os = "macos")]
    fn read_find(&self) -> Option<gpui_kit::ClipboardItem> {
        self.find_pasteboard.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
    }

    #[cfg(target_os = "macos")]
    fn write_find(&self, item: gpui_kit::ClipboardItem) {
        *self.find_pasteboard.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(item);
    }
}

struct ScriptedPlatform {
    inner: std::rc::Rc<dyn gpui_kit::Platform>,
    /// Whether a script drives the run. If it does, the clipboard, the dialogs for paths and the guard against idle sleep are the script's own; if it does not (a window that a
    /// person uses, on the Mac), each of them is the platform's, and the only thing that differs from the platform is the text system.
    scripted: bool,
    clipboard: ScriptedClipboard,
    /// The text system that the window draws with (`text_of`).
    text: std::sync::Arc<dyn gpui_kit::PlatformTextSystem>,
}

/// What a scripted run answers when anything asks the platform to keep the Mac awake: a guard, given at once, that does nothing. The real
/// platform's guard is a real assertion, and a scripted run (a test, the e2e suite, the golden check) must never hold the Mac awake.
fn no_idle_sleep_guard() -> gpui_kit::Task<gpui_kit::Result<gpui_kit::ActivityGuard>> {
    gpui_kit::Task::ready(Ok(gpui_kit::ActivityGuard::noop()))
}

impl ScriptedPlatform {
    fn new(inner: std::rc::Rc<dyn gpui_kit::Platform>, scripted: bool) -> Self {
        Self { text: text_of(&*inner), inner, scripted, clipboard: ScriptedClipboard::default() }
    }
}

impl gpui_kit::Platform for ScriptedPlatform {
    fn background_executor(&self) -> gpui_kit::BackgroundExecutor {
        self.inner.background_executor()
    }

    fn foreground_executor(&self) -> gpui_kit::ForegroundExecutor {
        self.inner.foreground_executor()
    }

    fn text_system(&self) -> std::sync::Arc<dyn gpui_kit::PlatformTextSystem> {
        self.text.clone()
    }

    fn platform_info(&self) -> gpui_kit::PlatformInfo {
        self.inner.platform_info()
    }

    fn run(&self, on_finish_launching: Box<dyn 'static + FnOnce()>) {
        self.inner.run(on_finish_launching)
    }

    fn quit(&self) {
        self.inner.quit()
    }

    fn set_initial_windowing(&self, request: gpui_kit::WindowingRequest) {
        self.inner.set_initial_windowing(request)
    }

    fn request_windowing(&self, request: gpui_kit::WindowingRequest) -> gpui_kit::Task<gpui_kit::Result<()>> {
        self.inner.request_windowing(request)
    }

    fn restart(&self, binary_path: Option<std::path::PathBuf>, arguments: Vec<std::ffi::OsString>) {
        self.inner.restart(binary_path, arguments)
    }

    fn activate(&self, ignoring_other_apps: bool) {
        self.inner.activate(ignoring_other_apps)
    }

    fn set_activation_policy(&self, policy: gpui_kit::ActivationPolicy) {
        self.inner.set_activation_policy(policy)
    }

    fn hide(&self) {
        self.inner.hide()
    }

    fn hide_other_apps(&self) {
        self.inner.hide_other_apps()
    }

    fn unhide_other_apps(&self) {
        self.inner.unhide_other_apps()
    }

    fn displays(&self) -> Vec<std::rc::Rc<dyn gpui_kit::PlatformDisplay>> {
        self.inner.displays()
    }

    fn primary_display(&self) -> Option<std::rc::Rc<dyn gpui_kit::PlatformDisplay>> {
        self.inner.primary_display()
    }

    fn on_displays_changed(&self, callback: Box<dyn FnMut()>) {
        self.inner.on_displays_changed(callback)
    }

    fn active_window(&self) -> Option<AnyWindowHandle> {
        self.inner.active_window()
    }

    fn window_stack(&self) -> Option<Vec<AnyWindowHandle>> {
        self.inner.window_stack()
    }

    fn is_screen_capture_supported(&self) -> bool {
        self.inner.is_screen_capture_supported()
    }

    fn screen_capture_sources(
        &self,
    ) -> futures::channel::oneshot::Receiver<gpui_kit::Result<Vec<std::rc::Rc<dyn gpui_kit::ScreenCaptureSource>>>> {
        self.inner.screen_capture_sources()
    }

    fn open_window(
        &self,
        handle: AnyWindowHandle,
        options: gpui_kit::WindowParams,
    ) -> gpui_kit::Result<Box<dyn gpui_kit::PlatformWindow>> {
        self.inner.open_window(handle, options)
    }

    fn window_appearance(&self) -> gpui_kit::WindowAppearance {
        let said = *SYSTEM_LOOK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        said.unwrap_or_else(|| self.inner.window_appearance())
    }

    fn set_window_appearance(&self, appearance: Option<gpui_kit::WindowAppearance>) {
        self.inner.set_window_appearance(appearance)
    }

    fn button_layout(&self) -> Option<gpui_kit::WindowButtonLayout> {
        self.inner.button_layout()
    }

    fn open_url(&self, url: &str) {
        self.inner.open_url(url)
    }

    fn on_open_urls(&self, callback: Box<dyn FnMut(Vec<String>)>) {
        self.inner.on_open_urls(callback)
    }

    fn register_url_scheme(&self, url: &str) -> gpui_kit::Task<gpui_kit::Result<()>> {
        self.inner.register_url_scheme(url)
    }

    // A script cannot answer a native dialog, and one that opened would stay there: it waits for the step `answer_paths` instead.
    fn prompt_for_paths(
        &self,
        options: gpui_kit::PathPromptOptions,
    ) -> futures::channel::oneshot::Receiver<gpui_kit::Result<Option<Vec<std::path::PathBuf>>>> {
        if !self.scripted {
            return self.inner.prompt_for_paths(options);
        }
        let (asked, answer) = futures::channel::oneshot::channel();
        PATH_PROMPTS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push_back(asked);
        answer
    }

    // The panel for a new file would stay on the screen as well: it waits for the step `answer_save`.
    fn prompt_for_new_path(
        &self,
        directory: &std::path::Path,
        suggested_name: Option<&str>,
    ) -> futures::channel::oneshot::Receiver<gpui_kit::Result<Option<std::path::PathBuf>>> {
        if !self.scripted {
            return self.inner.prompt_for_new_path(directory, suggested_name);
        }
        ask_for_a_new_path(suggested_name)
    }

    fn can_select_mixed_files_and_dirs(&self) -> bool {
        self.inner.can_select_mixed_files_and_dirs()
    }

    fn reveal_path(&self, path: &std::path::Path) {
        self.inner.reveal_path(path)
    }

    fn open_with_system(&self, path: &std::path::Path) {
        self.inner.open_with_system(path)
    }

    fn on_quit(&self, callback: Box<dyn FnMut() -> bool>) {
        self.inner.on_quit(callback)
    }

    fn on_reopen(&self, callback: Box<dyn FnMut()>) {
        self.inner.on_reopen(callback)
    }

    fn on_system_sleep(&self, callback: Box<dyn FnMut()>) {
        self.inner.on_system_sleep(callback)
    }

    fn on_system_wake(&self, callback: Box<dyn FnMut()>) {
        self.inner.on_system_wake(callback)
    }

    fn set_menus(&self, menus: Vec<gpui_kit::Menu>, keymap: &gpui_kit::Keymap) {
        self.inner.set_menus(menus, keymap)
    }

    fn get_menus(&self) -> Option<Vec<gpui_kit::OwnedMenu>> {
        self.inner.get_menus()
    }

    fn set_dock_menu(&self, menu: Vec<gpui_kit::MenuItem>, keymap: &gpui_kit::Keymap) {
        self.inner.set_dock_menu(menu, keymap)
    }

    fn perform_dock_menu_action(&self, action: usize) {
        self.inner.perform_dock_menu_action(action)
    }

    fn add_recent_document(&self, path: &std::path::Path) {
        self.inner.add_recent_document(path)
    }

    fn on_app_menu_action(&self, callback: Box<dyn FnMut(&dyn gpui_kit::Action)>) {
        self.inner.on_app_menu_action(callback)
    }

    fn on_will_open_app_menu(&self, callback: Box<dyn FnMut()>) {
        self.inner.on_will_open_app_menu(callback)
    }

    fn on_validate_app_menu_command(&self, callback: Box<dyn FnMut(&dyn gpui_kit::Action) -> bool>) {
        self.inner.on_validate_app_menu_command(callback)
    }

    fn thermal_state(&self) -> gpui_kit::ThermalState {
        self.inner.thermal_state()
    }

    fn on_thermal_state_change(&self, callback: Box<dyn FnMut()>) {
        self.inner.on_thermal_state_change(callback)
    }

    fn prevent_idle_sleep(&self, reason: &str) -> gpui_kit::Task<gpui_kit::Result<gpui_kit::ActivityGuard>> {
        if !self.scripted {
            return self.inner.prevent_idle_sleep(reason);
        }
        no_idle_sleep_guard()
    }

    fn set_app_identity(&self, identifier: &str, name: &str) {
        self.inner.set_app_identity(identifier, name)
    }

    fn show_system_notification(&self, notification: gpui_kit::SystemNotification) {
        self.inner.show_system_notification(notification)
    }

    fn dismiss_system_notification(&self, tag: &str) {
        self.inner.dismiss_system_notification(tag)
    }

    fn on_system_notification_response(&self, callback: Box<dyn FnMut(gpui_kit::SystemNotificationResponse)>) {
        self.inner.on_system_notification_response(callback)
    }

    fn compositor_name(&self) -> &'static str {
        self.inner.compositor_name()
    }

    fn graphical_environment(&self) -> Option<gpui_kit::GraphicalEnvironment> {
        self.inner.graphical_environment()
    }

    fn app_path(&self) -> gpui_kit::Result<std::path::PathBuf> {
        self.inner.app_path()
    }

    fn path_for_auxiliary_executable(&self, name: &str) -> gpui_kit::Result<std::path::PathBuf> {
        self.inner.path_for_auxiliary_executable(name)
    }

    fn set_cursor_style(&self, style: gpui_kit::CursorStyle) {
        self.inner.set_cursor_style(style)
    }

    fn hide_cursor_until_mouse_moves(&self) {
        self.inner.hide_cursor_until_mouse_moves()
    }

    fn is_cursor_visible(&self) -> bool {
        self.inner.is_cursor_visible()
    }

    fn should_auto_hide_scrollbars(&self) -> bool {
        self.inner.should_auto_hide_scrollbars()
    }

    fn read_from_clipboard(&self) -> Option<gpui_kit::ClipboardItem> {
        if !self.scripted {
            return self.inner.read_from_clipboard();
        }
        self.clipboard.read()
    }

    fn write_to_clipboard(&self, item: gpui_kit::ClipboardItem) {
        if !self.scripted {
            return self.inner.write_to_clipboard(item);
        }
        self.clipboard.write(item);
    }

    #[cfg(target_os = "macos")]
    fn read_from_find_pasteboard(&self) -> Option<gpui_kit::ClipboardItem> {
        if !self.scripted {
            return self.inner.read_from_find_pasteboard();
        }
        self.clipboard.read_find()
    }

    #[cfg(target_os = "macos")]
    fn write_to_find_pasteboard(&self, item: gpui_kit::ClipboardItem) {
        if !self.scripted {
            return self.inner.write_to_find_pasteboard(item);
        }
        self.clipboard.write_find(item);
    }

    fn write_credentials(&self, url: &str, username: &str, password: &[u8]) -> gpui_kit::Task<gpui_kit::Result<()>> {
        self.inner.write_credentials(url, username, password)
    }

    fn read_credentials(&self, url: &str) -> gpui_kit::Task<gpui_kit::Result<Option<(String, Vec<u8>)>>> {
        self.inner.read_credentials(url)
    }

    fn delete_credentials(&self, url: &str) -> gpui_kit::Task<gpui_kit::Result<()>> {
        self.inner.delete_credentials(url)
    }

    /// The Mac's own answer, not the trait's refusal, for the call that writes only where nothing is kept yet.
    #[cfg(target_os = "macos")]
    fn write_credentials_if_not_exists(
        &self,
        url: &str,
        username: &str,
        password: &[u8],
    ) -> gpui_kit::Task<gpui_kit::Result<bool>> {
        self.inner.write_credentials_if_not_exists(url, username, password)
    }

    fn keyboard_layout(&self) -> Box<dyn gpui_kit::PlatformKeyboardLayout> {
        self.inner.keyboard_layout()
    }

    fn keyboard_mapper(&self) -> std::rc::Rc<dyn gpui_kit::PlatformKeyboardMapper> {
        self.inner.keyboard_mapper()
    }

    fn on_keyboard_layout_change(&self, callback: Box<dyn FnMut()>) {
        self.inner.on_keyboard_layout_change(callback)
    }
}

pub fn run(path: String, shell: Entity<Shell>, window: AnyWindowHandle, cx: &mut App) {
    FIRST_WINDOW.with(|first| first.set(Some(window)));
    let script = match std::fs::read_to_string(&path) {
        Ok(script) => script,
        Err(error) => {
            eprintln!("cursio: cannot read script {path}: {}", crate::io_words::why_at(std::path::Path::new(&path), &error));
            return;
        }
    };
    let shell = shell.downgrade();

    cx.spawn(async move |cx| {
        // The window that the script began with: the first window. A step may be for the settings window, which is a window of its own (`step_window`); `window` below is the one it is for.
        let first = window;
        // `inwindow settings` pins the steps after it to the settings window, `inwindow main` to the first, `inwindow auto` lets each step choose (`window FILE` is the step that writes where the first window is).
        let mut pinned: Option<bool> = None;
        let mut feed = serve::Feed::new(&script);
        // A golden run has a pointer of its own, where the script put it, and asks for no window the old screen could not give (`golden_run`, b625).
        let golden = golden_run::golden_run();
        let mut pointer = golden_run::Pointer::new(golden_run::pointer_start());
        #[cfg(all(feature = "offscreen", target_os = "macos"))]
        let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        while let Some(line) = feed.next(cx).await {
            let line = line.trim_end();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            // `if TEXT => STEP`: a step for what is on the screen, and not for what is not.
            let line = match line.strip_prefix("if ") {
                Some(conditional) => match conditional.split_once(" => ") {
                    Some((wanted, step)) => {
                        draw_now(&window, cx);
                        let screen = shell
                            .read_with(cx, |shell, cx| {
                                shell.workspace().map(|workspace| workspace.read(cx).screen_text(cx))
                            })
                            .ok()
                            .flatten()
                            .unwrap_or_default();
                        if screen.contains(wanted.trim()) {
                            step.trim()
                        } else {
                            continue;
                        }
                    }
                    None => {
                        eprintln!("cursio: an `if` wants `if TEXT => STEP`: {line:?}");
                        continue;
                    }
                },
                None => line,
            };
            let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
            if command == "inwindow" {
                pinned = match rest.trim() {
                    "settings" | "agent" => Some(true),
                    "main" => Some(false),
                    _ => None,
                };
                continue;
            }
            let window = step_window(first, pinned, command, rest, cx);
            // A window that nobody can see (the display is asleep, the screen
            // is locked) is not asked for frames, and without one nothing is
            // laid out: no pane learns its size, no key finds its target.
            // So every step starts from a frame that is drawn on demand.
            if golden {
                keep_the_pointer(&mut pointer, command, &window, cx);
            }
            if command != "bench" && !bench_active() {
                flush_terminals(&shell, cx);
                draw_now(&window, cx);
            }
            match command {
                "wait" => {
                    let ms = rest.trim().parse().unwrap_or(100);
                    cx.background_executor()
                        .timer(Duration::from_millis(ms))
                        .await;
                    flush_terminals(&shell, cx);
                    settle(&window, cx).await;
                }
                "frame" => settle(&window, cx).await,
                // `bench COUNT FILE` times COUNT frames; a word after it (`start`, `scroll` ...) is the long chat's bench (`run_bench`, below).
                "bench" if rest.split_whitespace().next().is_none_or(|first| first.parse::<usize>().is_ok()) => {
                    let mut parts = rest.split_whitespace();
                    let count: usize = parts.next().and_then(|count| count.parse().ok()).unwrap_or(60).clamp(1, 10_000);
                    let path = parts.next().map_or_else(|| script_file("cursio-bench.txt"), str::to_string);
                    let (mut took, mut cpu) = (Vec::with_capacity(count), Vec::with_capacity(count));
                    let busy_from = thread_cpu_ms();
                    for _ in 0..count {
                        let (began, cpu_began) = (std::time::Instant::now(), thread_cpu_ms());
                        draw_now(&window, cx);
                        took.push(began.elapsed().as_secs_f64() * 1000.0);
                        cpu.push(thread_cpu_ms() - cpu_began);
                        cx.background_executor().timer(Duration::from_millis(16)).await;
                    }
                    let busy = (thread_cpu_ms() - busy_from) / count as f64;
                    let late = late_lines(&took);
                    let (wall, cpu) = (Spread::of(took), Spread::of(cpu));
                    let report = format!(
                        "frames {count}\nmean_ms {:.2}\np50_ms {:.2}\np95_ms {:.2}\nmax_ms {:.2}\ncpu_mean_ms {:.2}\ncpu_p95_ms {:.2}\ncpu_max_ms {:.2}\nbusy_ms {busy:.2}\n{late}",
                        wall.mean, wall.at(0.5), wall.at(0.95), wall.at(1.0), cpu.mean, cpu.at(0.95), cpu.at(1.0)
                    );
                    let _ = std::fs::write(&path, report);
                }
                "frametimes" => {
                    let mut parts = rest.split_whitespace();
                    let seconds = parts.next().and_then(|seconds| seconds.parse::<f64>().ok()).unwrap_or(5.0).clamp(0.1, 120.0);
                    let path = parts.next().map_or_else(|| script_file("cursio-frametimes.txt"), str::to_string);
                    let times = frame_times(&window, cx, Duration::from_secs_f64(seconds)).await;
                    if let Err(error) = std::fs::write(&path, format!("{}\n{}\n", frame_summary(&times), late_words(&times, " "))) {
                        eprintln!("cursio: cannot write {path}: {}", crate::io_words::why_at(std::path::Path::new(&path), &error));
                    }
                }
                "stamp" => {
                    let path = rest.trim();
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64());
                    if let Err(error) = std::fs::write(path, format!("{now:.6}\n")) {
                        eprintln!("cursio: cannot write {path}: {}", crate::io_words::why_at(std::path::Path::new(path), &error));
                    }
                }
                #[cfg(feature = "offscreen")]
                "render" => {
                    let mut parts = rest.split_whitespace();
                    let path = parts.next().map_or_else(|| script_file("cursio-render.png"), str::to_string);
                    let backdrop = parts
                        .next()
                        .and_then(|hex| u32::from_str_radix(hex.trim_start_matches('#'), 16).ok())
                        .unwrap_or(0xd7dae0);
                    take_picture(&window, cx, &path, backdrop, None).await;
                }
                // A picture of the settings window (`settingsshot PATH [BACKDROP]`), as `render` takes one of the first: the window is a window of its own.
                #[cfg(feature = "offscreen")]
                "settingsshot" => {
                    let mut parts = rest.split_whitespace();
                    let path = parts.next().map_or_else(|| script_file("cursio-settings.png"), str::to_string);
                    let backdrop = parts
                        .next()
                        .and_then(|hex| u32::from_str_radix(hex.trim_start_matches('#'), 16).ok())
                        .unwrap_or(0xd7dae0);
                    match cx.update(|cx| crate::shell::settings_window::open_handle(cx)) {
                        Some(handle) => take_picture(&handle, cx, &path, backdrop, None).await,
                        None => eprintln!("cursio: settingsshot: the settings window is not open"),
                    }
                }
                #[cfg(feature = "offscreen")]
                "strip" => {
                    let mut parts = rest.split_whitespace();
                    let prefix = parts.next().map_or_else(|| script_file("cursio-strip"), str::to_string);
                    let moments: Vec<u64> = parts.filter_map(|moment| moment.parse().ok()).collect();
                    let began = std::time::Instant::now();
                    let mut taken = Vec::new();
                    for moment in moments {
                        if let Some(wait) = Duration::from_millis(moment).checked_sub(began.elapsed()) {
                            cx.background_executor().timer(wait).await;
                        }
                        // The picture is of the last frame drawn, so a frame is drawn for the moment first.
                        draw_now(&window, cx);
                        let at = began.elapsed();
                        match window.update(cx, |_, window, _| (window.render_to_image(), window.scale_factor())) {
                            Ok((Ok(image), scale)) => taken.push((moment, at, image, scale)),
                            Ok((Err(error), _)) => eprintln!("cursio: cannot render: {error}"),
                            Err(error) => eprintln!("cursio: cannot render: {error}"),
                        }
                    }
                    let mut said = String::new();
                    for (moment, at, mut image, scale) in taken {
                        over_glass(&mut image, strip_backdrop(std::env::var("CURSIO_STRIP_BACKDROP").ok().as_deref()));
                        // On Windows the scale is in the name, as `render` puts it (`picture::picture_path`).
                        let name = picture::picture_path(&format!("{prefix}-{moment}.png"), scale);
                        if let Err(error) = image.save(&name) {
                            eprintln!("cursio: cannot write {name}: {error}");
                        }
                        said.push_str(&format!("{moment} taken at {} ms\n", at.as_millis()));
                    }
                    if let Err(error) = std::fs::write(format!("{prefix}.txt"), said) {
                        eprintln!("cursio: cannot write {prefix}.txt: {}", crate::io_words::why(&error));
                    }
                }
                "type" => {
                    let text = unescape(rest);
                    let _ = window.update(cx, |_, window, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, cx| workspace.type_text(&text, window, cx));
                        }
                    });
                }
                // The notes that a switch of agent is told were written down for the work: a file of the script's own (`recall_file.rs`), or none.
                #[cfg(feature = "offscreen")]
                "recall" => {
                    let _ = window.update(cx, |_, _, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, _| workspace.keep_notes_with(recall_file::keeper(rest.trim())));
                        }
                    });
                }
                // Observe the actual ChatView -> Workspace dispatch on a seeded strip.
                #[cfg(all(feature = "offscreen", target_os = "macos"))]
                "callwatch" => {
                    let seen = calls.clone();
                    let _ = window.update(cx, |_, _, cx| {
                        let space = front(&shell, cx).expect("callwatch needs a workspace");
                        cx.subscribe(&space, move |_, event: &crate::workspace::WorkspaceEvent, _| {
                            if let crate::workspace::WorkspaceEvent::Call { event, .. } = event {
                                seen.borrow_mut().push(event.clone());
                            }
                        }).detach();
                    });
                }
                #[cfg(all(feature = "offscreen", target_os = "macos"))]
                "callexpect" => {
                    use crate::call_panel::CallPanelEvent as Event;
                    let events = std::mem::take(&mut *calls.borrow_mut());
                    let actual: Vec<_> = events.iter().map(|event| match event {
                        Event::Direct => "audio",
                        Event::DirectTask => "task",
                        Event::DirectWindow => "window",
                        Event::DirectMute { muted: true, .. } => "mute",
                        Event::DirectMute { muted: false, .. } => "unmute",
                        Event::End => "end",
                        Event::Retry => "retry",
                        _ => "other",
                    }).collect();
                    assert_eq!(actual, rest.split_whitespace().collect::<Vec<_>>());
                }
                // The strip of a spoken conversation with its gear, where a script cannot hold the conversation: `callgear [ready|speaking|paused|off] [nogear]`.
                #[cfg(feature = "offscreen")]
                "callgear" => {
                    let words: Vec<&str> = rest.split_whitespace().collect();
                    let phase = words.iter().copied().find(|word| *word != "nogear").unwrap_or("ready");
                    let off = phase == "off";
                    let (model, gear) = call_gear_seed(phase, !words.contains(&"nogear"));
                    // Render the subscription strip with no microphone, account or backend.
                    #[cfg(target_os = "macos")]
                    let model = {
                        use crate::codex_bridge::subscription::{Mic, Stage};
                        let mut shown = model;
                        let stage = match phase {
                            "offer" | "window-offer" => Some(Stage::Offer),
                            "connecting" => Some(Stage::Connecting),
                            "audio" | "muted" => Some(Stage::Listening),
                            "failed" => Some(Stage::Failed),
                            "lost" => Some(Stage::WindowLost),
                            "ended" => Some(Stage::Ended),
                            _ => None,
                        };
                        if let Some(stage) = stage {
                            let muted = phase == "muted";
                            shown.what = crate::call_panel::What::Direct { scoped: false,
                                call: 71, stage, mic: Mic { requested: muted, applied: muted, ..Mic::default() },
                                history: false, window: phase == "window-offer",
                            };
                            shown.elapsed = matches!(stage, Stage::Listening | Stage::Ended).then_some(std::time::Duration::from_secs(15));
                        }
                        shown
                    };
                    let _ = window.update(cx, |_, _, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, cx| {
                                if off {
                                    workspace.put_call_strip_away(cx);
                                } else {
                                    workspace.put_call_strip(model, gear, cx);
                                }
                            });
                        }
                    });
                }
                // The line that a spoken conversation leaves in the Thread in front when it ends, where a script cannot hold the conversation: `callend SECS MESSAGES [FIRST]`.
                #[cfg(feature = "offscreen")]
                "callend" => {
                    let mut numbers = rest.split_whitespace().map(|word| word.parse::<u64>().unwrap_or(0));
                    let (secs, messages, first) = (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0) as usize, numbers.next().unwrap_or(0) as usize);
                    let _ = window.update(cx, |_, _, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, cx| workspace.put_call_end(secs, messages, first, cx));
                        }
                    });
                }
                // One trigger for an assistant, where nothing in the product makes one yet: `wake NAME [BRIEF]` (`wake_seed.rs`).
                #[cfg(feature = "offscreen")]
                "wake" => {
                    let (who, brief) = rest.trim().split_once(' ').map_or((rest.trim(), wake_seed::BRIEF), |(who, brief)| (who, brief.trim()));
                    let _ = window.update(cx, |_, _, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            match wake_seed::make(workspace.read(cx), who, brief, cx) {
                                Ok(id) => eprintln!("cursio: wake: made {id} for {who}"),
                                Err(why) => eprintln!("cursio: wake: {why}"),
                            }
                        }
                    });
                }
                // The screen share where no station stands: a controller of the run's own, what the lease would say, and the strip's presses (`share_stand_in.rs`).
                #[cfg(feature = "offscreen")]
                "share" => {
                    match rest.trim() {
                        "on" => cx.update(|cx| share_stand_in::on(cx)),
                        "off" => cx.update(|cx| share_stand_in::off(cx)),
                        other => eprintln!("cursio: share: `on` or `off`, not `{other}`"),
                    }
                    settle(&window, cx).await;
                }
                #[cfg(feature = "offscreen")]
                "shareevent" | "sharepress" => {
                    let words = split_words(rest);
                    let said = cx.update(|cx| match command {
                        "shareevent" => share_stand_in::say(&words, cx),
                        _ => share_stand_in::press(&words, cx),
                    });
                    if let Err(why) = said {
                        eprintln!("cursio: {command}: {why}");
                    }
                    settle(&window, cx).await;
                }
                #[cfg(feature = "offscreen")]
                "sharepanel" => {
                    let mut parts = rest.split_whitespace();
                    let which = parts.next().unwrap_or("").to_string();
                    let path = parts.next().map_or_else(|| script_file("cursio-share-panel.png"), str::to_string);
                    let backdrop = parts.next().and_then(|hex| u32::from_str_radix(hex.trim_start_matches('#'), 16).ok()).unwrap_or(0xd7dae0);
                    match cx.update(|cx| share_stand_in::panel(&which, cx)) {
                        Some(handle) => take_picture(&handle, cx, &path, backdrop, None).await,
                        None => eprintln!("cursio: sharepanel: no `{which}` panel is open (`strip` or `marks`, while a share goes on)"),
                    }
                }
                #[cfg(feature = "offscreen")]
                "sharelog" => {
                    let path = rest.trim();
                    if let Err(error) = std::fs::write(path, share_stand_in::log()) {
                        eprintln!("cursio: cannot write {path}: {}", crate::io_words::why(&error));
                    }
                }
                // Files put on the message being written to the agent in front, as if they were dropped there.
                "attach" => {
                    let paths: Vec<std::path::PathBuf> = split_words(rest).into_iter().map(std::path::PathBuf::from).collect();
                    let _ = window.update(cx, |_, _, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, cx| workspace.attach_files(&paths, cx));
                        }
                    });
                }
                // A line that a plugin added to the menu of the field, pressed by name: the field's menu is the system's, which no script can press a line of.
                #[cfg(feature = "offscreen")]
                "plugindraft" => {
                    let words = split_words(rest);
                    let _ = window.update(cx, |_, _, cx| {
                        // The Thread is pressed outside the window's own update: the press asks the window which plugins offer a line.
                        let chat = front(&shell, cx).and_then(|workspace| workspace.read(cx).chat_in_front());
                        if let (Some(chat), Some(plugin), Some(line)) = (chat, words.first(), words.get(1)) {
                            let selection = words.get(2).is_some_and(|word| word == "selection");
                            chat.update(cx, |chat, cx| chat.press_draft_transform(plugin, line, selection, cx));
                        }
                    });
                }
                // Files let go at a point as a file manager lets them go: what is under the point takes them as it takes a hand's drop.
                "drop" => match drop_request(rest) {
                    Ok((at, paths)) => {
                        for event in drop_events(at, paths) {
                            let _ = window.update(cx, |_, window, cx| {
                                window.dispatch_event(PlatformInput::FileDrop(event), cx);
                            });
                            draw_now(&window, cx);
                        }
                    }
                    Err(why) => eprintln!("cursio: {why}"),
                },
                // Files carried over the middle of a control by name, as `drop` carries them over a point: they come in over it and rest there (`ctlcarry`), or are let go there
                // as well (`ctldrop`). Without paths the files that are being carried move on to this control.
                #[cfg(feature = "offscreen")]
                "ctlcarry" | "ctldrop" => {
                    let words = split_words(rest);
                    let name = words.first().map(String::as_str).unwrap_or("");
                    let paths: Vec<std::path::PathBuf> = words.iter().skip(1).map(std::path::PathBuf::from).collect();
                    match crate::probe::centre(name) {
                        Some((x, y)) => {
                            let at = point(px(x), px(y));
                            let mut events = Vec::new();
                            if !paths.is_empty() {
                                events.push(FileDropEvent::Entered { position: at, paths: ExternalPaths(paths.into()) });
                            }
                            events.push(FileDropEvent::Pending { position: at });
                            if command == "ctldrop" {
                                events.push(FileDropEvent::Submit { position: at });
                            }
                            for event in events {
                                let _ = window.update(cx, |_, window, cx| {
                                    window.dispatch_event(PlatformInput::FileDrop(event), cx);
                                });
                                draw_now(&window, cx);
                            }
                        }
                        None => eprintln!("{}", no_control(name)),
                    }
                }
                // The files that are carried leave the window without being let go: a drag that was cancelled.
                #[cfg(feature = "offscreen")]
                "carryleave" => {
                    let _ = window.update(cx, |_, window, cx| {
                        window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Exited), cx);
                    });
                    draw_now(&window, cx);
                }
                // What the person would choose in the dialog the app is waiting on (Open Folder...): the paths, or none for Cancel.
                "answer_paths" => {
                    let paths: Vec<std::path::PathBuf> = split_words(rest).into_iter().map(std::path::PathBuf::from).collect();
                    if !answer_path_prompt(paths) {
                        eprintln!("cursio: answer_paths: no dialog for paths is waiting");
                    }
                }
                // What the Services menu hands over from another program: selected words, or picked files.
                "services_ask" => crate::open_paths::hand_over_links([crate::deeplink::selection(&unescape(rest))]),
                "services_attach" => {
                    let urls: Vec<String> = split_words(rest).into_iter().map(|path| format!("file://{path}")).collect();
                    crate::open_paths::hand_over_links([crate::deeplink::files(&urls)]);
                }
                // What the Diagnostics page's live cards are given in a picture: an event, and what the GPU does.
                #[cfg(feature = "offscreen")]
                "diagevent" => {
                    let (kind, words) = rest.split_once(' ').unwrap_or((rest, ""));
                    match crate::diag_live::events::Kind::of(kind) {
                        Some(kind) => crate::diag_live::events::record(kind, words),
                        None => eprintln!("cursio: diagevent: {kind} is no kind of event"),
                    }
                }
                #[cfg(feature = "offscreen")]
                "browserstart" => {
                    let words = rest.to_string();
                    if let Ok(Some(workspace)) = shell.read_with(cx, |shell, _| shell.workspace()) {
                        match workspace.update(cx, |workspace, cx| workspace.browser_start_stand_in(&words, cx)) {
                            Ok(Some(kept)) => eprintln!("cursio: browserstart: visit kept={kept}"),
                            Ok(None) => {}
                            Err(word) => eprintln!("cursio: browserstart: {word} is none of its words"),
                        }
                    }
                }
                #[cfg(feature = "offscreen")]
                "diaggpu" => {
                    let mut words = split_words(rest).into_iter();
                    let busy = words.next().and_then(|word| word.parse::<u32>().ok());
                    let parts: Vec<(String, f32)> = words
                        .filter_map(|word| {
                            let (name, part) = word.rsplit_once(':')?;
                            Some((name.replace('_', " "), part.parse().ok()?))
                        })
                        .collect();
                    crate::diag_live::gpu::stand_in(busy, parts);
                }
                #[cfg(feature = "offscreen")]
                "diagconsole" => {
                    let text = unescape(rest);
                    if let Ok(Some((target, view))) = shell.read_with(cx, |shell, _| shell.settings_target(first)) {
                        let _ = target.update(cx, |_, window, cx| view.update(cx, |view, cx| view.console_put(&text, window, cx)));
                    } else {
                        eprintln!("cursio: no settings to type in");
                    }
                }
                // Where the person would keep the file in the dialog for a new file (Export Thread...): the path, or none for Cancel.
                "answer_save" => {
                    let chosen = split_words(rest).into_iter().next().map(std::path::PathBuf::from);
                    if !answer_save_prompt(chosen) {
                        eprintln!("cursio: answer_save: no dialog for a new file is waiting");
                    }
                }
                "key" => match keystroke_of_words(rest.trim(), cx) {
                    Ok(keystroke) => {
                        let _ = window.update(cx, |_, window, cx| {
                            window.dispatch_event(
                                PlatformInput::KeyDown(KeyDownEvent {
                                    keystroke,
                                    is_held: false,
                                    prefer_character_input: false,
                                }),
                                cx,
                            );
                        });
                    }
                    Err(_) => eprintln!("cursio: bad keystroke {rest:?}"),
                },
                // A key pressed and let go: Enter or Space on a focused button is a click when the key comes up, as it is for a hand.
                "press" => match keystroke_of_words(rest.trim(), cx) {
                    Ok(keystroke) => {
                        let _ = window.update(cx, |_, window, cx| {
                            window.dispatch_event(
                                PlatformInput::KeyDown(KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false }),
                                cx,
                            );
                            window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
                        });
                    }
                    Err(_) => eprintln!("cursio: bad keystroke {rest:?}"),
                },
                "click" => {
                    let at = numbers(rest);
                    if at.len() >= 2 {
                        let held = held_keys(rest);
                        mouse_press_release(&window, cx, point(px(at[0]), px(at[1])), 1, held).await;
                    }
                }
                "tap" => {
                    let at = numbers(rest);
                    if at.len() >= 2 {
                        let held = held_keys(rest);
                        let first = is_first_mouse(rest);
                        // A point names no control, so there is nothing to look for again after the hover.
                        mouse_tap(&window, &shell, cx, point(px(at[0]), px(at[1])), held, first, &|| None).await;
                    }
                }
                "rclick" => {
                    let at = numbers(rest);
                    if at.len() >= 2 {
                        mouse_click(&window, cx, point(px(at[0]), px(at[1])), MouseButton::Right, 1, Modifiers::none()).await;
                    }
                }
                "dclick" => {
                    let at = numbers(rest);
                    if at.len() >= 2 {
                        let p = point(px(at[0]), px(at[1]));
                        let last = if rest.split_whitespace().any(|word| word == "triple") { 3 } else { 2 };
                        // `drag X2 Y2`: the last press is taken to that point before it is let go, as a hand does that goes on selecting
                        // after a double or a triple click (the kit extends the selection by words, or by paragraphs).
                        let to = (at.len() >= 4 && rest.split_whitespace().any(|word| word == "drag")).then(|| point(px(at[2]), px(at[3])));
                        for count in 1..=last {
                            match to {
                                Some(to) if count == last => mouse_drag_counted(&window, cx, p, to, count).await,
                                _ => mouse_press_release(&window, cx, p, count, Modifiers::none()).await,
                            }
                        }
                    }
                }
                "mods" => {
                    let modifiers = held_keys(rest);
                    let _ = window.update(cx, |_, window, cx| {
                        window.dispatch_event(
                            PlatformInput::ModifiersChanged(ModifiersChangedEvent {
                                modifiers,
                                capslock: Capslock::default(),
                            }),
                            cx,
                        );
                    });
                }
                "drag" => {
                    let at = numbers(rest);
                    if at.len() >= 4 {
                        let held = held_keys(rest);
                        let from = point(px(at[0]), px(at[1]));
                        let to = point(px(at[2]), px(at[3]));
                        let _ = window.update(cx, |_, window, cx| {
                            window.dispatch_event(
                                PlatformInput::MouseDown(MouseDownEvent {
                                    button: MouseButton::Left,
                                    position: from,
                                    modifiers: held,
                                    click_count: 1,
                                    first_mouse: false,
                                }),
                                cx,
                            );
                        });
                        for step in 1..=8 {
                            let t = step as f32 / 8.0;
                            let position = point(
                                from.x + (to.x - from.x) * t,
                                from.y + (to.y - from.y) * t,
                            );
                            let _ = window.update(cx, |_, window, cx| {
                                window.dispatch_event(
                                    PlatformInput::MouseMove(MouseMoveEvent {
                                        position,
                                        pressed_button: Some(MouseButton::Left),
                                        modifiers: held,
                                    }),
                                    cx,
                                );
                            });
                            cx.background_executor().timer(Duration::from_millis(16)).await;
                        }
                        let _ = window.update(cx, |_, window, cx| {
                            window.dispatch_event(
                                PlatformInput::MouseUp(MouseUpEvent {
                                    button: MouseButton::Left,
                                    position: to,
                                    modifiers: held,
                                    click_count: 1,
                                }),
                                cx,
                            );
                        });
                    }
                }
                "scroll" => {
                    let at = numbers(rest);
                    if at.len() >= 3 {
                        let position = point(px(at[0]), px(at[1]));
                        let lines = at[2];
                        let held = held_keys(rest);
                        let _ = window.update(cx, |_, window, cx| {
                            window.dispatch_event(
                                PlatformInput::Scroll(ScrollEvent {
                                    position,
                                    delta: ScrollDelta::Lines(Point { x: 0.0, y: lines }),
                                    modifiers: held,
                                    touch_phase: TouchPhase::Moved,
                                    source: ScrollSource::Pointer,
                                }),
                                cx,
                            );
                        });
                    }
                }
                // The wheel of a trackpad: the hand's own points, not notches (`scrollpx 400 220 7 [alt] [begin|end]`; positive is up).
                "scrollpx" => {
                    let at = numbers(rest);
                    if at.len() >= 3 {
                        let position = point(px(at[0]), px(at[1]));
                        let (held, phase) = (held_keys(rest), touch_phase_of(rest));
                        let _ = window.update(cx, |_, window, cx| {
                            window.dispatch_event(
                                PlatformInput::Scroll(ScrollEvent {
                                    position,
                                    delta: ScrollDelta::Pixels(Point { x: px(0.0), y: px(at[2]) }),
                                    modifiers: held,
                                    touch_phase: phase,
                                    source: ScrollSource::Pointer,
                                }),
                                cx,
                            );
                        });
                    }
                }
                // The hand of a swipe: points across, not up and down (`swipepx 6 300 40 [alt] [begin|end]`; positive is the fingers going right).
                "swipepx" => {
                    let at = numbers(rest);
                    if at.len() >= 3 {
                        let position = point(px(at[0]), px(at[1]));
                        let (held, phase) = (held_keys(rest), touch_phase_of(rest));
                        let _ = window.update(cx, |_, window, cx| {
                            window.dispatch_event(
                                PlatformInput::Scroll(ScrollEvent {
                                    position,
                                    delta: ScrollDelta::Pixels(Point { x: px(swipe_across(at[2], crate::scroll_direction::natural())), y: px(0.0) }),
                                    modifiers: held,
                                    touch_phase: phase,
                                    source: ScrollSource::Pointer,
                                }),
                                cx,
                            );
                        });
                    }
                }
                // `scrollbench COUNT HZ DY X Y FILE`: what a frame costs while a trackpad moves a pane (COUNT frames, HZ a second, DY points before each).
                "scrollbench" => {
                    let mut words = rest.split_whitespace();
                    let mut next = || words.next().and_then(|word| word.parse::<f32>().ok());
                    let (count, hz, dy) = (next().unwrap_or(120.0).clamp(1.0, 10_000.0) as usize, next().unwrap_or(60.0).clamp(1.0, 480.0), next().unwrap_or(7.0));
                    let position = point(px(next().unwrap_or(400.0)), px(next().unwrap_or(220.0)));
                    let path = rest.split_whitespace().nth(5).map_or_else(|| script_file("cursio-scrollbench.txt"), str::to_string);
                    let (mut took, mut cpu) = (Vec::with_capacity(count), Vec::with_capacity(count));
                    for _ in 0..count {
                        let _ = window.update(cx, |_, window, cx| {
                            window.dispatch_event(
                                PlatformInput::Scroll(ScrollEvent {
                                    position,
                                    delta: ScrollDelta::Pixels(Point { x: px(0.0), y: px(dy) }),
                                    modifiers: Modifiers::none(),
                                    touch_phase: TouchPhase::Moved,
                                    source: ScrollSource::Pointer,
                                }),
                                cx,
                            );
                        });
                        let (began, cpu_began) = (std::time::Instant::now(), thread_cpu_ms());
                        draw_now(&window, cx);
                        took.push(began.elapsed().as_secs_f64() * 1000.0);
                        cpu.push(thread_cpu_ms() - cpu_began);
                        cx.background_executor().timer(Duration::from_secs_f64(1.0 / f64::from(hz))).await;
                    }
                    let late = late_lines(&took);
                    let (wall, cpu) = (Spread::of(took), Spread::of(cpu));
                    let report = format!(
                        "frames {count}\nhz {hz}\nmean_ms {:.2}\np50_ms {:.2}\np95_ms {:.2}\nmax_ms {:.2}\ncpu_mean_ms {:.2}\ncpu_p50_ms {:.2}\ncpu_p95_ms {:.2}\ncpu_max_ms {:.2}\n{late}",
                        wall.mean, wall.at(0.5), wall.at(0.95), wall.at(1.0), cpu.mean, cpu.at(0.5), cpu.at(0.95), cpu.at(1.0)
                    );
                    let _ = std::fs::write(&path, report);
                }
                // A control that has a name, where it was drawn (an offscreen build).
                #[cfg(feature = "offscreen")]
                "ctl" | "tapctl" => {
                    // `ctl NAME [NAME ...] [first] [cmd] [shift] [alt] [ctrl]`: the first of the names that is drawn is tapped.
                    let (first, held) = (is_first_mouse(rest), held_keys(rest));
                    let names = named_controls(rest);
                    match names.iter().find_map(|name| crate::probe::centre(name)) {
                        Some((x, y)) => {
                            let at = point(px(x), px(y));
                            if command == "ctl" && (plain_click() || bench_active()) && !first {
                                mouse_press_release(&window, cx, at, 1, held).await;
                            } else {
                                // The box of the first of the names that is drawn, as the last frame has it: where the tap looks again once the pointer has hovered.
                                let aim = || names.iter().find_map(|name| crate::probe::drawn_of(name)).map(|(x, y, width, height, ..)| [x, y, width, height]);
                                mouse_tap(&window, &shell, cx, at, held, first, &aim).await;
                            }
                        }
                        None => {
                            let name = rest.split_whitespace().next().unwrap_or("");
                            eprintln!("{}", no_control(name));
                        }
                    }
                }
                // A control pressed by its name and not let go (`ctlhold NAME [first] [cmd] [shift] [alt] [ctrl]`): the hover and the press of `ctl`, and the button stays down, so that the
                // picture that follows shows the control pressed and no point is read from a dump. `ctlup` lets go of it.
                #[cfg(feature = "offscreen")]
                "ctlhold" => {
                    if let Err(why) = hold_control(&window, &shell, cx, rest).await {
                        eprintln!("{why}");
                    }
                }
                // The button that `ctlhold` kept down, let go where the pointer stands, or over the control that is named (`ctlup [NAME] [cmd] [shift] [alt] [ctrl]`).
                #[cfg(feature = "offscreen")]
                "ctlup" => {
                    if let Err(why) = let_go_control(&window, cx, rest).await {
                        eprintln!("{why}");
                    }
                }
                // The keyboard brought to a stop of the Tab key by its name (`ctlfocus NAME`): Tab is pressed until the stop has it, and the picture that follows shows the ring that a key gives.
                #[cfg(feature = "offscreen")]
                "ctlfocus" => {
                    if let Err(why) = focus_control(&window, cx, rest).await {
                        eprintln!("cursio: ctlfocus: {why}");
                    }
                }
                #[cfg(feature = "offscreen")]
                "ctlhover" => {
                    let mut words = rest.split_whitespace().peekable();
                    let target = match words.peek().copied() {
                        Some("pill" | "card") => {
                            let which = words.next().unwrap_or("pill");
                            let panels = shell.read_with(cx, |shell, _| shell.rail_windows());
                            match (which, panels) {
                                ("pill", Ok((Some(pill), _))) => pill,
                                ("card", Ok((_, Some(card)))) => card,
                                _ => window,
                            }
                        }
                        _ => window,
                    };
                    draw_now(&target, cx);
                    let found = words.find_map(|name| crate::probe::centre(name).map(|at| (name, at)));
                    match found {
                        Some((_, (x, y))) => {
                            let position = point(px(x), px(y));
                            let _ = target.update(cx, |_, window, cx| {
                                window.dispatch_event(
                                    PlatformInput::MouseMove(MouseMoveEvent {
                                        position,
                                        pressed_button: None,
                                        modifiers: Modifiers::none(),
                                    }),
                                    cx,
                                );
                            });
                            settle(&target, cx).await;
                        }
                        None => {
                            let name = rest.split_whitespace().last().unwrap_or("");
                            eprintln!("{}", no_control(name));
                        }
                    }
                }
                // One control taken by hand to another: pressed at the middle of the first, moved to the middle of the
                // second, let go there.
                #[cfg(feature = "offscreen")]
                "ctldrag" => {
                    let mut names = rest.split_whitespace();
                    let (from, to) = (names.next().unwrap_or(""), names.next().unwrap_or(""));
                    match (crate::probe::centre(from), crate::probe::centre(to)) {
                        (Some(from), Some(to)) => mouse_drag(&window, cx, from, to, true).await,
                        _ => eprintln!("cursio: there is no control called {rest:?}"),
                    }
                }
                #[cfg(feature = "offscreen")]
                "ctld" => {
                    let name = rest.split_whitespace().next().unwrap_or("");
                    match crate::probe::centre(name) {
                        Some((x, y)) => {
                            let at = point(px(x), px(y));
                            mouse_press_release(&window, cx, at, 1, Modifiers::none()).await;
                            mouse_press_release(&window, cx, at, 2, Modifiers::none()).await;
                        }
                        None => eprintln!("{}", no_control(name)),
                    }
                }
                #[cfg(feature = "offscreen")]
                "ctlr" => {
                    let name = rest.split_whitespace().next().unwrap_or("");
                    match crate::probe::centre(name) {
                        Some((x, y)) => {
                            mouse_click(&window, cx, point(px(x), px(y)), MouseButton::Right, 1, Modifiers::none()).await;
                        }
                        None => eprintln!("{}", no_control(name)),
                    }
                }
                #[cfg(feature = "offscreen")]
                "ctlm" => {
                    let name = rest.split_whitespace().next().unwrap_or("");
                    match crate::probe::centre(name) {
                        Some((x, y)) => {
                            mouse_click(&window, cx, point(px(x), px(y)), MouseButton::Middle, 1, Modifiers::none()).await;
                        }
                        None => eprintln!("{}", no_control(name)),
                    }
                }
                #[cfg(feature = "offscreen")]
                "ctlscroll" => {
                    let mut words = rest.split_whitespace();
                    let name = words.next().unwrap_or("");
                    let lines: f32 = words.next().and_then(|number| number.parse().ok()).unwrap_or(0.0);
                    match crate::probe::centre(name) {
                        Some((x, y)) => {
                            let _ = window.update(cx, |_, window, cx| {
                                window.dispatch_event(
                                    PlatformInput::Scroll(ScrollEvent {
                                        position: point(px(x), px(y)),
                                        delta: ScrollDelta::Lines(Point { x: 0.0, y: lines }),
                                        modifiers: Modifiers::none(),
                                        touch_phase: TouchPhase::Moved,
                                        source: ScrollSource::Pointer,
                                    }),
                                    cx,
                                );
                            });
                        }
                        None => eprintln!("{}", no_control(name)),
                    }
                }
                // A control brought to the middle of the panel that holds it (`ctlinto settings-body NAME`). The wheel turns over the holder by
                // what is lacking and the box is looked at again after a frame, because a page stops at its ends and a notch is not the same
                // in every panel; it ends when the control is within 20 points of the middle, or the page did not move.
                #[cfg(feature = "offscreen")]
                "ctlinto" => {
                    let mut words = rest.split_whitespace();
                    let (holder, name) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
                    let mut last = f32::MAX;
                    for _ in 0..6 {
                        settle(&window, cx).await;
                        let (Some((hx, hy, hw, hh, ..)), Some((_, y))) = (crate::probe::drawn_of(holder), crate::probe::centre(name)) else {
                            let missing = if crate::probe::drawn_of(holder).is_none() { holder } else { name };
                            eprintln!("{}", no_control(missing));
                            break;
                        };
                        let lacking = hy + hh / 2.0 - y;
                        if lacking.abs() < 20.0 {
                            break;
                        }
                        // The page did not move: at its end (the control is in view, which is no fault) or it is not a page that scrolls (the control is outside it).
                        if (last - lacking).abs() < 1.0 {
                            if let Some(why) = why_not::holder_still((hx, hy, hw, hh), y, last, lacking) {
                                eprintln!("cursio: ctlinto {holder:?} {name:?}: {}", why.words());
                            }
                            break;
                        }
                        last = lacking;
                        let _ = window.update(cx, |_, window, cx| {
                            window.dispatch_event(
                                PlatformInput::Scroll(ScrollEvent {
                                    position: point(px(hx + hw / 2.0), px(hy + hh / 2.0)),
                                    delta: ScrollDelta::Lines(Point { x: 0.0, y: lacking / 26.0 }),
                                    modifiers: Modifiers::none(),
                                    touch_phase: TouchPhase::Moved,
                                    source: ScrollSource::Pointer,
                                }),
                                cx,
                            );
                        });
                    }
                    settle(&window, cx).await;
                }
                // `waitctl NAME [MS]`: until a frame has drawn the control, looking every 50 ms and drawing a frame between the looks (`waitctl.rs`).
                // The give-up is one line on stderr and a line of the census, and the script goes on, as it does after a `wait_for` that gave up.
                #[cfg(feature = "offscreen")]
                "waitctl" => match waitctl::parse(rest) {
                    Ok((name, limit)) => {
                        let began = std::time::Instant::now();
                        loop {
                            draw_now(&window, cx);
                            match waitctl::verdict(waitctl::is_drawn(&name), began.elapsed(), limit) {
                                Waited::Found => break,
                                Waited::Out => {
                                    eprintln!("{}", waitctl::gave_up(&name, limit, &waitctl::drawn_names()));
                                    strict::note_give_up(&path, &Wait { kind: "control".to_string(), limit, text: name.clone() }, began.elapsed());
                                    if strict::is_strict() {
                                        strict::end_the_run(&path, &format!("control gave up after {} ms: {name:?}", limit.as_millis()));
                                    }
                                    break;
                                }
                                Waited::Keep => cx.background_executor().timer(waitctl::LOOK_EVERY).await,
                            }
                        }
                        settle(&window, cx).await;
                    }
                    Err(why) => {
                        eprintln!("cursio: waitctl: {why}");
                        if strict::is_strict() {
                            strict::end_the_run(&path, &format!("a waitctl that cannot be read: {why}"));
                        }
                    }
                },
                // `waitfile PATH [MS]`: until the file is there with something in it, looking every 50 ms and drawing a frame between the looks (`waitfile.rs`). The give-up is
                // one line on stderr and a line of the census, and the script goes on, as it does after a `wait_for` that gave up.
                "waitfile" => match waitfile::parse(rest) {
                    Ok((file, limit)) => {
                        let began = std::time::Instant::now();
                        loop {
                            draw_now(&window, cx);
                            let lacking = waitfile::lacking(&file);
                            match waitfile::verdict(lacking.is_none(), began.elapsed(), limit) {
                                Waited::Found => break,
                                Waited::Out => {
                                    eprintln!("{}", waitfile::gave_up(&file, limit, lacking.as_deref().unwrap_or_default()));
                                    strict::note_give_up(&path, &Wait { kind: "file".to_string(), limit, text: file.clone() }, began.elapsed());
                                    if strict::is_strict() {
                                        strict::end_the_run(&path, &format!("file gave up after {} ms: {file:?}", limit.as_millis()));
                                    }
                                    break;
                                }
                                Waited::Keep => cx.background_executor().timer(waitfile::LOOK_EVERY).await,
                            }
                        }
                    }
                    Err(why) => {
                        eprintln!("cursio: waitfile: {why}");
                        if strict::is_strict() {
                            strict::end_the_run(&path, &format!("a waitfile that cannot be read: {why}"));
                        }
                    }
                },
                // `windows FILE`: one line for each window that is open (`windows_step.rs`), so that a script can count what a cycle of `Move to window` leaves behind.
                "windows" => {
                    let first_window = FIRST_WINDOW.with(std::cell::Cell::get);
                    let (settings, agents) = cx.update(|cx| (crate::shell::settings_window::open_handle(cx), crate::workspace::agent_window::open_ones(cx)));
                    let mut rows = Vec::new();
                    if let Some(handle) = first_window {
                        rows.push(windows_step::Row { kind: "main", pane: None, bounds: windows_step::bounds_of(&handle, cx) });
                    }
                    if let Some(handle) = settings {
                        rows.push(windows_step::Row { kind: "settings", pane: None, bounds: windows_step::bounds_of(&handle, cx) });
                    }
                    for (handle, pane) in agents {
                        rows.push(windows_step::Row { kind: "agent", pane: Some(pane), bounds: windows_step::bounds_of(&handle, cx) });
                    }
                    let text = windows_step::describe(&rows);
                    let to = rest.trim();
                    if to.is_empty() {
                        print!("{text}");
                    } else if let Err(error) = std::fs::write(to, text) {
                        eprintln!("cursio: cannot write {to}: {}", crate::io_words::why_at(std::path::Path::new(to), &error));
                    }
                }
                // `waitwindow KIND N [MS]`: until N windows of the kind are open, looking every 50 ms and drawing a frame between the looks (`windows_step.rs`). The give-up is one line on
                // stderr and a line of the census, and the script goes on, as it does after a `waitfile` that gave up.
                "waitwindow" => match windows_step::parse_wait(rest) {
                    Ok((kind, wanted, limit)) => {
                        let began = std::time::Instant::now();
                        loop {
                            draw_now(&window, cx);
                            let open = windows_step::count(kind, cx);
                            match waitfile::verdict(open == wanted, began.elapsed(), limit) {
                                Waited::Found => break,
                                Waited::Out => {
                                    eprintln!("{}", windows_step::gave_up(kind, wanted, open, limit));
                                    strict::note_give_up(&path, &Wait { kind: "window".to_string(), limit, text: format!("{} {wanted}", kind.word()) }, began.elapsed());
                                    if strict::is_strict() {
                                        strict::end_the_run(&path, &format!("window gave up after {} ms: {} {wanted}", limit.as_millis(), kind.word()));
                                    }
                                    break;
                                }
                                Waited::Keep => cx.background_executor().timer(waitfile::LOOK_EVERY).await,
                            }
                        }
                        settle(&window, cx).await;
                    }
                    Err(why) => {
                        eprintln!("cursio: waitwindow: {why}");
                        if strict::is_strict() {
                            strict::end_the_run(&path, &format!("a waitwindow that cannot be read: {why}"));
                        }
                    }
                },
                // `closewindow agent`: the red button of the newest window of an agent (`agent_window::give_back_newest`): the agent goes back to the window it came from and the window goes.
                "closewindow" => {
                    match rest.trim() {
                        "agent" | "" => {
                            if !cx.update(crate::workspace::agent_window::give_back_newest) {
                                eprintln!("cursio: closewindow: no window of an agent is open");
                            }
                        }
                        other => eprintln!("cursio: closewindow: the window to close is `agent`, not {other:?}"),
                    }
                    if let Some(first_window) = FIRST_WINDOW.with(std::cell::Cell::get) {
                        settle(&first_window, cx).await;
                    }
                }
                #[cfg(feature = "offscreen")]
                "controls" => {
                    let (path, fresh) = controls_request(rest);
                    if fresh {
                        crate::probe::forget();
                        settle(&window, cx).await;
                    }
                    // Two windows draw names alike (the list's `new-tab`, the bar's `files`): a script that asks for the window of an agent or for the first one reads only what that one drew,
                    // and that window is drawn once more first, so that the names the two paint alike are its own (the registry keeps the one that painted a name last).
                    let text = match controls_scope(rest) {
                        Some(which) => {
                            let handle = if which == "agent" { cx.update(|cx| crate::workspace::agent_window::newest_handle(cx)) } else { FIRST_WINDOW.with(std::cell::Cell::get) };
                            if let Some(handle) = &handle {
                                draw_one(handle, cx);
                            }
                            handle.map(|handle| crate::probe::all_in(handle.window_id().as_u64())).unwrap_or_default()
                        }
                        None => crate::probe::all(),
                    };
                    let _ = std::fs::write(path, text);
                }
                // Where the Tab key has the keyboard: the name of the stop that holds it, or `none` (a field, the terminal, a menu).
                // The line after it names the key contexts along the focused path, from the window down, for reading what has the keys.
                "keyboard" => {
                    let (here, contexts) = window
                        .update(cx, |_, window, _| {
                            (crate::controls::stop_here(window), window.context_stack().iter().map(|context| format!("{context:?}")).collect::<Vec<_>>().join(" "))
                        })
                        .unwrap_or_default();
                    let _ = std::fs::write(rest.trim(), format!("{}\ncontexts: {contexts}\n", here.unwrap_or_else(|| "none".to_string())));
                }
                // What `open` was asked to do, a line each: a build that is looked at opens nothing.
                #[cfg(feature = "offscreen")]
                "opened" => {
                    let _ = std::fs::write(rest.trim(), crate::files::opened().join("\n"));
                }
                // The size that each card of a head had in the first frame it was drawn in and the size it has now, a line each (`probe::card_sizes`).
                #[cfg(feature = "offscreen")]
                "card_first_frame" => {
                    let _ = std::fs::write(rest.trim(), crate::probe::card_sizes());
                }
                "dump" => {
                    flush_terminals(&shell, cx);
                    if let Ok(Some(text)) = shell.read_with(cx, |shell, cx| {
                        shell.workspace().map(|workspace| workspace.read(cx).screen_text(cx))
                    }) {
                        let _ = std::fs::write(rest.trim(), text);
                    }
                }
                // How much history each terminal holds (a tab in the background lets go of most of it).
                "history" => {
                    flush_terminals(&shell, cx);
                    if let Ok(Some(text)) = shell.read_with(cx, |shell, cx| {
                        shell.workspace().map(|workspace| workspace.read(cx).history_report(cx))
                    }) {
                        let _ = std::fs::write(rest.trim(), text);
                    }
                }
                "describe" => {
                    flush_terminals(&shell, cx);
                    if let Ok(text) = shell.read_with(cx, |shell, cx| shell.describe(cx)) {
                        let _ = std::fs::write(rest.trim(), text);
                    }
                }
                // What each tab says of itself.
                "tabnames" => {
                    flush_terminals(&shell, cx);
                    if let Ok(Some(text)) = shell.read_with(cx, |shell, cx| {
                        shell.workspace().map(|workspace| workspace.read(cx).tab_names_report(cx))
                    }) {
                        let _ = std::fs::write(rest.trim(), text);
                    }
                }
                // What each tab knows about itself.
                "facts" => {
                    flush_terminals(&shell, cx);
                    if let Ok(Some(text)) =
                        shell.read_with(cx, |shell, cx| shell.workspace().map(|workspace| workspace.read(cx).facts_report(cx)))
                    {
                        let _ = std::fs::write(rest.trim(), text);
                    }
                }
                // The conversation of the pane in front, when the agent in it tells one.
                "chat" => {
                    flush_terminals(&shell, cx);
                    if let Ok(Some(text)) = shell.read_with(cx, |shell, cx| {
                        shell.workspace().map(|workspace| workspace.read(cx).chat_report(cx))
                    }) {
                        let _ = std::fs::write(rest.trim(), text);
                    }
                }
                "cli" => {
                    // `cli OUTFILE words...`: this program's own command line,
                    // run as another process would run it, and what it said.
                    let (out, words) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
                    let out = out.to_string();
                    let args = split_words(words);
                    let ran = cx
                        .background_executor()
                        .spawn(async move {
                            std::env::current_exe().and_then(|exe| crate::os_exec::command(exe).args(args).output())
                        })
                        .await;
                    let text = match ran {
                        Ok(output) => format!(
                            "exit {}\n--- stdout\n{}--- stderr\n{}",
                            output.status.code().unwrap_or(-1),
                            String::from_utf8_lossy(&output.stdout),
                            String::from_utf8_lossy(&output.stderr),
                        ),
                        Err(error) => format!("cannot run: {error}\n"),
                    };
                    let _ = std::fs::write(out, text);
                }
                "machines" => {
                    if let Ok(text) = shell.read_with(cx, |shell, cx| shell.machines().read(cx).describe()) {
                        let _ = std::fs::write(rest.trim(), text);
                    }
                }
                "machine" => {
                    let name = rest.trim().to_string();
                    let _ = window.update(cx, |_, window, cx| {
                        shell.update(cx, |shell, cx| shell.open_machine(&name, true, window, cx))
                    });
                }
                "letgo" => {
                    let name = rest.trim().to_string();
                    let _ = window.update(cx, |_, window, cx| {
                        shell.update(cx, |shell, cx| shell.let_go(&name, window, cx))
                    });
                }
                "hotkey" | "show" | "hide" | "style" | "fullscreen" | "close" => {
                    let _ = window.update(cx, |_, window, cx| {
                        let _ = shell.update(cx, |shell, cx| match command {
                            "hotkey" => shell.command(Command::Toggle, window, cx),
                            "show" => shell.show(window, cx),
                            "hide" => shell.hide(window, cx),
                            "fullscreen" => {
                                shell.set_over_fullscreen(rest.trim() == "on", window, cx);
                            }
                            "close" => {
                                // As the window's own close button: a resident
                                // window only goes away.
                                if shell.closing(window, cx) {
                                    cx.quit();
                                }
                            }
                            _ => {
                                let style = match rest.trim() {
                                    "dropdown" => SummonStyle::Dropdown,
                                    _ => SummonStyle::Window,
                                };
                                shell.set_style(style, window, cx);
                            }
                        });
                    });
                }
                // The dictation key, and what the recognizer would say.
                "voice" => {
                    let (what, words) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
                    let words = words.trim().to_string();
                    let _ = window.update(cx, |_, window, cx| {
                        let _ = shell.update(cx, |shell, cx| match what {
                            "down" => shell.voice_key(true, window, cx),
                            "up" => shell.voice_key(false, window, cx),
                            "tap" => {
                                shell.voice_key(true, window, cx);
                                shell.voice_key(false, window, cx);
                            }
                            "words" => shell.voice_hears(crate::speech::Heard::Words(words), window, cx),
                            "said" => shell.voice_hears(crate::speech::Heard::Said(words), window, cx),
                            "fail" => shell.voice_hears(crate::speech::Heard::Failed(words), window, cx),
                            _ => eprintln!("cursio: unknown voice command `{what}`"),
                        });
                    });
                }
                "active" => {
                    crate::notify::pretend_active(match rest.trim() {
                        "yes" => Some(true),
                        "no" => Some(false),
                        _ => None,
                    });
                    // The window would have said so itself.
                    let _ = window.update(cx, |_, window, cx| {
                        let _ = shell.update(cx, |shell, cx| shell.activation_changed(window, cx));
                    });
                }
                "warm" => {
                    let yes = rest.trim() == "yes";
                    let _ = window.update(cx, |_, _, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, _| workspace.ask_for_warm_adapters(yes));
                        }
                    });
                }
                "notified" => {
                    flush_terminals(&shell, cx);
                    if let Ok(text) = shell.read_with(cx, |shell, cx| shell.report(cx)) {
                        let _ = std::fs::write(rest.trim(), text);
                    }
                }
                "reveal" => {
                    let _ = window.update(cx, |_, window, cx| {
                        let _ = shell.update(cx, |shell, cx| {
                            if let Some(tag) = shell.last_note_tag() {
                                shell.reveal(&tag, window, cx);
                            }
                        });
                    });
                }
                "banner" => {
                    let _ = window.update(cx, |_, window, cx| {
                        let _ = shell.update(cx, |shell, cx| {
                            if !shell.press_banner(rest.trim(), window, cx) {
                                eprintln!("cursio: no banner of an ask to press");
                            }
                        });
                    });
                }
                "rail" if rest.trim() == "on" || rest.trim() == "off" => {
                    let _ = window.update(cx, |_, window, cx| {
                        let _ = shell.update(cx, |shell, cx| {
                            // The item is a switch: this asks for what it is not.
                            if shell.rail_enabled() != (rest.trim() == "on") {
                                shell.command(Command::ToggleRail, window, cx);
                            }
                        });
                    });
                }
                "rail" => {
                    // Whatever is moving settles first.
                    cx.background_executor().timer(Duration::from_millis(250)).await;
                    if let Ok(text) = shell.read_with(cx, |shell, cx| shell.rail_report(cx)) {
                        let _ = std::fs::write(rest.trim(), text);
                    }
                }
                "railmove" => {
                    let mut words = rest.split_whitespace();
                    let at = words.next().and_then(|at| at.parse::<f64>().ok()).unwrap_or(0.5);
                    let side = match words.next() {
                        Some("left") => Some(crate::rail::Side::Left),
                        Some("right") => Some(crate::rail::Side::Right),
                        _ => None,
                    };
                    let _ = window.update(cx, |_, window, cx| {
                        let _ = shell.update(cx, |shell, cx| shell.move_rail(at, side, window, cx));
                    });
                }
                "railpointer" => {
                    #[cfg(feature = "offscreen")]
                    {
                        let words: Vec<&str> = rest.split_whitespace().collect();
                        let pointer = match words.as_slice() {
                            ["off"] => None,
                            [x, y, button] => x
                                .parse::<f64>()
                                .ok()
                                .zip(y.parse::<f64>().ok())
                                .map(|at| (at, *button == "down")),
                            _ => None,
                        };
                        crate::panel::pretend_pointer(pointer);
                    }
                    #[cfg(not(feature = "offscreen"))]
                    eprintln!("cursio: railpointer needs an offscreen build");
                }
                "raildo" => {
                    let (what, text) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
                    let (what, text) = (what.to_string(), text.to_string());
                    let _ = window.update(cx, |_, window, cx| {
                        let _ = shell.update(cx, |shell, cx| shell.rail_do(&what, &text, window, cx));
                    });
                }
                "railpick" => {
                    let n = rest.trim().parse::<usize>().unwrap_or(1).max(1);
                    // The column of tiles is where the plate says it is: with a card open the window is the card's too, and the column is not at its corner.
                    let (left, top) = shell
                        .read_with(cx, |shell, _| shell.rail_column())
                        .ok()
                        .flatten()
                        .unwrap_or((crate::rail::PAD, crate::rail::PAD));
                    let at = point(
                        px((left + crate::rail::PILL_WIDTH / 2.0) as f32),
                        px((top
                            + crate::rail::PILL_PAD
                            + (n - 1) as f64 * (crate::rail::DOT + crate::rail::DOT_GAP)
                            + crate::rail::DOT / 2.0) as f32),
                    );
                    if let Ok((Some(pill), _)) = shell.read_with(cx, |shell, _| shell.rail_windows()) {
                        draw_now(&pill, cx);
                        mouse_press_release(&pill, cx, at, 1, Modifiers::none()).await;
                    } else {
                        eprintln!("cursio: no pill to click");
                    }
                }
                "railclick" | "railkey" => {
                    let (which, rest) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
                    let panels = shell.read_with(cx, |shell, _| shell.rail_windows());
                    let target = match (which, panels) {
                        ("pill", Ok((Some(pill), _))) => Some(pill),
                        ("card", Ok((_, Some(card)))) => Some(card),
                        _ => None,
                    };
                    let Some(target) = target else {
                        eprintln!("cursio: no {which} to use");
                        continue;
                    };
                    draw_now(&target, cx);
                    if command == "railclick" {
                        let at = numbers(rest);
                        if at.len() >= 2 {
                            mouse_press_release(&target, cx, point(px(at[0]), px(at[1])), 1, Modifiers::none()).await;
                        }
                    } else if let Ok(keystroke) = keystroke_of_words(rest.trim(), cx) {
                        let _ = target.update(cx, |_, window, cx| {
                            window.dispatch_event(
                                PlatformInput::KeyDown(KeyDownEvent {
                                    keystroke,
                                    is_held: false,
                                    prefer_character_input: false,
                                }),
                                cx,
                            );
                        });
                    } else {
                        eprintln!("cursio: bad keystroke {rest:?}");
                    }
                }
                "railhover" => {
                    let (which, rest) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
                    let panels = shell.read_with(cx, |shell, _| shell.rail_windows());
                    let target = match (which, panels) {
                        ("pill", Ok((Some(pill), _))) => Some(pill),
                        ("card", Ok((_, Some(card)))) => Some(card),
                        _ => None,
                    };
                    let at = numbers(rest);
                    let Some(target) = target.filter(|_| at.len() >= 2) else {
                        eprintln!("cursio: railhover wants a window of the rail (pill or card) and a point");
                        continue;
                    };
                    draw_now(&target, cx);
                    let _ = target.update(cx, |_, window, cx| {
                        window.dispatch_event(
                            PlatformInput::MouseMove(MouseMoveEvent {
                                position: point(px(at[0]), px(at[1])),
                                pressed_button: None,
                                modifiers: Modifiers::none(),
                            }),
                            cx,
                        );
                    });
                    draw_now(&target, cx);
                }
                "railtype" => {
                    let text = unescape(rest);
                    // The card is a window of its own.
                    let card = shell.read_with(cx, |shell, _| (shell.rail_windows().1, shell.rail_card_view()));
                    if let Ok((Some(card), Some(view))) = card {
                        let _ = card.update(cx, |_, window, cx| view.update(cx, |view, cx| view.type_text(&text, window, cx)));
                    } else {
                        eprintln!("cursio: no card to type in");
                    }
                }
                "writeconfig" => {
                    // `writeconfig FILE`: the config file is replaced by this one, as an
                    // editor would write it (the window is to take it up by itself).
                    let from = rest.trim();
                    let to = crate::config::config_path();
                    if let Err(error) = std::fs::copy(from, &to) {
                        eprintln!("cursio: cannot write the config from {from}: {}", crate::io_words::why(&error));
                    }
                }
                "firstrun" => {
                    // What opening Cursio does the first time: the welcome comes by itself
                    // if it was never shown here (a scripted window does not do it alone).
                    let _ = window.update(cx, |_, window, cx| {
                        let _ = shell.update(cx, |shell, cx| shell.show_welcome_once(window, cx));
                    });
                }
                "settingstype" => {
                    let text = unescape(rest);
                    if let Ok(Some((target, view))) = shell.read_with(cx, |shell, _| shell.settings_target(first)) {
                        let _ = target.update(cx, |_, window, cx| view.update(cx, |view, cx| view.type_text(&text, window, cx)));
                    } else {
                        eprintln!("cursio: no settings to type in");
                    }
                }
                "settingssearch" => {
                    let text = unescape(rest);
                    if let Ok(Some((target, view))) = shell.read_with(cx, |shell, _| shell.settings_target(first)) {
                        let _ = target.update(cx, |_, window, cx| view.update(cx, |view, cx| view.type_search(&text, window, cx)));
                    } else {
                        eprintln!("cursio: no settings to search in");
                    }
                }
                "settingsagent" => {
                    // `settingsagent name TEXT` or `settingsagent command TEXT`.
                    let (which, text) = rest.split_once(' ').unwrap_or((rest, ""));
                    let (command, text) = (which == "command", unescape(text));
                    if let Ok(Some((target, view))) = shell.read_with(cx, |shell, _| shell.settings_target(first)) {
                        let _ = target.update(cx, |_, window, cx| view.update(cx, |view, cx| view.type_agent(command, &text, window, cx)));
                    } else {
                        eprintln!("cursio: no settings to type in");
                    }
                }
                "settingshistory" => {
                    let text = unescape(rest);
                    if let Ok(Some((target, view))) = shell.read_with(cx, |shell, _| shell.settings_target(first)) {
                        let _ = target.update(cx, |_, window, cx| view.update(cx, |view, cx| view.type_history(&text, window, cx)));
                    } else {
                        eprintln!("cursio: no settings to type in");
                    }
                }
                "settingsterminalcommand" => {
                    // `settingsterminalcommand fish -l`: what is typed in the field of the Terminal command block, instead of what was in it.
                    let text = unescape(rest);
                    if let Ok(Some((target, view))) = shell.read_with(cx, |shell, _| shell.settings_target(first)) {
                        let _ = target.update(cx, |_, window, cx| view.update(cx, |view, cx| view.type_terminal_command(&text, window, cx)));
                    } else {
                        eprintln!("cursio: no settings to type in");
                    }
                }
                "settingsroot" => {
                    let text = unescape(rest);
                    if let Ok(Some((target, view))) = shell.read_with(cx, |shell, _| shell.settings_target(first)) {
                        let _ = target.update(cx, |_, window, cx| view.update(cx, |view, cx| view.type_root(&text, window, cx)));
                    } else {
                        eprintln!("cursio: no settings to type in");
                    }
                }
                "settingsmachine" => {
                    // `settingsmachine name TEXT` or `settingsmachine host TEXT`.
                    let (which, text) = rest.split_once(' ').unwrap_or((rest, ""));
                    let (host, text) = (which == "host", unescape(text));
                    if let Ok(Some((target, view))) = shell.read_with(cx, |shell, _| shell.settings_target(first)) {
                        let _ = target.update(cx, |_, window, cx| view.update(cx, |view, cx| view.type_machine(host, &text, window, cx)));
                    } else {
                        eprintln!("cursio: no settings to type in");
                    }
                }
                "settingsfield" => {
                    // `settingsfield port-here 3000`: what is typed in a field under a computer (port-here, port-there,
                    // port-label, path-here, path-there, rename, work-folder, name, host, plugin), instead of what was in it.
                    let (which, text) = rest.split_once(' ').unwrap_or((rest, ""));
                    let (which, text) = (which.to_string(), unescape(text));
                    if let Ok(Some((target, view))) = shell.read_with(cx, |shell, _| shell.settings_target(first)) {
                        let _ = target.update(cx, |_, window, cx| view.update(cx, |view, cx| view.type_field(&which, &text, window, cx)));
                    } else {
                        eprintln!("cursio: no settings to type in");
                    }
                }
                "sshanswer" => {
                    let text = unescape(rest);
                    let mut typed = false;
                    let _ = window.update(cx, |_, window, cx| {
                        if let Some(shell) = shell.upgrade() {
                            typed = shell.update(cx, |shell, cx| shell.type_into_question(&text, window, cx));
                        }
                    });
                    if !typed {
                        eprintln!("cursio: no card of a question of ssh to type in");
                    }
                }
                "remark" => {
                    // `remark TEXT`: what is typed in the sheet of the remark key of a trial window (`key alt-cmd-shift-r` opens it, `key enter` keeps, `key escape` leaves).
                    let text = unescape(rest);
                    let mut typed = false;
                    let _ = window.update(cx, |_, window, cx| {
                        if let Some(shell) = shell.upgrade() {
                            typed = shell.update(cx, |shell, cx| shell.type_into_remark(&text, window, cx));
                        }
                    });
                    if !typed {
                        eprintln!("cursio: no sheet of the remark key to type in");
                    }
                }
                "settingslibrary" => {
                    // `settingslibrary name TEXT`, `first TEXT` or `second TEXT`: the fields of the Library page's form.
                    let (which, text) = rest.split_once(' ').unwrap_or((rest, ""));
                    let (which, text) = (which.to_string(), unescape(text));
                    if let Ok(Some((target, view))) = shell.read_with(cx, |shell, _| shell.settings_target(first)) {
                        let _ = target.update(cx, |_, window, cx| view.update(cx, |view, cx| view.type_library(&which, &text, window, cx)));
                    } else {
                        eprintln!("cursio: no settings to type in");
                    }
                }
                "themeeditor" => {
                    // `themeeditor name TEXT`, or `themeeditor background #102030` (the word of a well: background, text, accent, cursor, selection; or of a colour of the
                    // terminal: red, bright_red): what is typed in a field of the sheet that edits a colour scheme, instead of what was in it. A word that is no field is said
                    // on stderr.
                    let (which, text) = rest.split_once(' ').unwrap_or((rest, ""));
                    let (which, text) = (which.to_string(), unescape(text));
                    if let Ok(Some(view)) = shell.read_with(cx, |shell, _| shell.theme_editor_view()) {
                        let _ = window.update(cx, |_, window, cx| {
                            view.update(cx, |view, cx| {
                                if !view.type_field(&which, &text, window, cx) {
                                    eprintln!("cursio: the sheet that edits a colour scheme has no field called {which:?}");
                                }
                            })
                        });
                    } else {
                        eprintln!("cursio: no sheet that edits a colour scheme to type in");
                    }
                }
                "settingscatalogue" => {
                    // `settingscatalogue name TEXT`, `line TEXT` or `env TEXT`: the fields of the form of an agent of your own; `find TEXT`: the search
                    // of `Find an agent`.
                    let (which, text) = rest.split_once(' ').unwrap_or((rest, ""));
                    let (which, text) = (which.to_string(), unescape(text));
                    if let Ok(Some((target, view))) = shell.read_with(cx, |shell, _| shell.settings_target(first)) {
                        let _ = target.update(cx, |_, window, cx| view.update(cx, |view, cx| view.type_catalogue(&which, &text, window, cx)));
                    } else {
                        eprintln!("cursio: no settings to type in");
                    }
                }
                "settingsautomation" => {
                    // `settingsautomation agent claudee`: what is typed in a field of the form of an Automation (`name`, `about`, `when`, `project`, `agent`, `prompt`, `command`, `check`),
                    // instead of what was in it; with no text the field is emptied. A word that is no field of the form is said on stderr (b893).
                    let (which, text) = rest.split_once(' ').unwrap_or((rest, ""));
                    let (which, text) = (which.to_string(), unescape(text));
                    if let Ok(Some((target, view))) = shell.read_with(cx, |shell, _| shell.settings_target(first)) {
                        let _ = target.update(cx, |_, window, cx| {
                            view.update(cx, |view, cx| {
                                if !view.type_schedule(&which, &text, window, cx) {
                                    eprintln!("cursio: the form of an Automation has no field called {which:?}");
                                }
                            })
                        });
                    } else {
                        eprintln!("cursio: no settings to type in");
                    }
                }
                "settingstyping" => {
                    // `settingstyping TEXT`: what is typed in the field of the settings that has the keyboard (a press on the field puts it there), instead of what was in it.
                    let text = unescape(rest);
                    if let Ok(Some((target, view))) = shell.read_with(cx, |shell, _| shell.settings_target(first)) {
                        let _ = target.update(cx, |_, window, cx| {
                            view.update(cx, |view, cx| {
                                if !view.type_in_focus(&text, window, cx) {
                                    eprintln!("cursio: no field of the settings has the keyboard (press one first with ctl)");
                                }
                            })
                        });
                    } else {
                        eprintln!("cursio: no settings to type in");
                    }
                }
                "settingsplugininstall" => {
                    let text = unescape(rest);
                    if let Ok(Some((target, view))) = shell.read_with(cx, |shell, _| shell.settings_target(first)) {
                        let _ = target.update(cx, |_, window, cx| view.update(cx, |view, cx| view.type_plugin_install(&text, window, cx)));
                    } else {
                        eprintln!("cursio: no settings to type in");
                    }
                }
                "railshot" => {
                    let mut parts = rest.split_whitespace();
                    let which = parts.next().unwrap_or("pill").to_string();
                    let path = parts.next().map_or_else(|| script_file("cursio-rail.png"), str::to_string);
                    #[cfg(feature = "offscreen")]
                    {
                        let backdrop = parts
                            .next()
                            .and_then(|hex| u32::from_str_radix(hex.trim_start_matches('#'), 16).ok())
                            .unwrap_or(0xd7dae0);
                        let panels = shell.read_with(cx, |shell, _| shell.rail_windows());
                        let target = match (which.as_str(), panels) {
                            ("pill", Ok((Some(pill), _))) => Some(pill),
                            ("card", Ok((_, Some(card)))) => Some(card),
                            // The bubble that comes when the pointer rests on a circle.
                            ("tip", _) => shell.read_with(cx, |shell, _| shell.rail_tip_window()).ok().flatten(),
                            _ => None,
                        };
                        match target {
                            Some(target) => {
                                settle_for_picture(&target, cx).await;
                                match target.update(cx, |_, window, _| (window.render_to_image(), window.scale_factor(), quads::of(window))) {
                                    Ok((Ok(mut image), scale, table)) => {
                                        over_backdrop(&mut image, backdrop);
                                        let path = picture::picture_path(&path, scale);
                                        if let Err(error) = image.save(&path) {
                                            eprintln!("cursio: cannot write {path}: {error}");
                                        }
                                        quads::write_beside(&path, table);
                                    }
                                    _ => eprintln!("cursio: cannot render the {which}"),
                                }
                            }
                            None => eprintln!("cursio: no {which} to draw"),
                        }
                    }
                    #[cfg(not(feature = "offscreen"))]
                    {
                        let _ = parts;
                        let numbers = shell.read_with(cx, |shell, _| shell.rail_numbers());
                        let number = match (which.as_str(), numbers) {
                            ("pill", Ok((Some(number), _))) => Some(number),
                            ("card", Ok((_, Some(number)))) => Some(number),
                            _ => None,
                        };
                        match number {
                            Some(number) => {
                                let _ = std::process::Command::new("/usr/sbin/screencapture")
                                    .args(["-x", "-o", "-l", &number.to_string(), &path])
                                    .status();
                            }
                            None => eprintln!("cursio: no {which} to capture"),
                        }
                    }
                }
                "point" => {
                    let mut words = rest.split_whitespace();
                    let what = words.next().unwrap_or("").to_string();
                    let words: Vec<String> = words.map(str::to_string).collect();
                    let at: Vec<f32> = words.iter().filter_map(|word| word.parse().ok()).collect();
                    match what.as_str() {
                        "open" => {
                            let _ = window.update(cx, |_, window, cx| {
                                let _ = shell.update(cx, |shell, cx| shell.command(Command::PointAtScreen, window, cx));
                            });
                        }
                        "access" => crate::region::pretend_access(match words.first().map(String::as_str) {
                            Some("yes") => Some(true),
                            Some("no" | "ask") => Some(false),
                            _ => None,
                        }),
                        "report" => {
                            if let (Ok(text), Some(path)) =
                                (shell.read_with(cx, |shell, cx| shell.region_report(cx)), words.first())
                            {
                                let _ = std::fs::write(path, text);
                            }
                        }
                        "allow" | "notnow" => {
                            if let Ok(Some(view)) = shell.read_with(cx, |shell, _| shell.region_view()) {
                                cx.update(|cx| {
                                    view.update(cx, |_, cx| {
                                        cx.emit(if what == "allow" {
                                            crate::region_ui::RegionEvent::Allow
                                        } else {
                                            crate::region_ui::RegionEvent::Cancelled
                                        })
                                    })
                                });
                            } else {
                                eprintln!("cursio: no frame to answer in");
                            }
                        }
                        "drag" | "hold" | "click" | "key" => {
                            let Ok(Some(target)) = shell.read_with(cx, |shell, _| shell.region_window()) else {
                                eprintln!("cursio: no frame to use");
                                continue;
                            };
                            draw_now(&target, cx);
                            match what.as_str() {
                                "drag" | "hold" if at.len() >= 4 => {
                                    mouse_drag(&target, cx, (at[0], at[1]), (at[2], at[3]), what == "drag").await;
                                }
                                "click" if at.len() >= 2 => {
                                    mouse_press_release(&target, cx, point(px(at[0]), px(at[1])), 1, Modifiers::none())
                                        .await;
                                }
                                "key" => match keystroke_of_words(words.join(" ").trim(), cx) {
                                    Ok(keystroke) => {
                                        let _ = target.update(cx, |_, window, cx| {
                                            window.dispatch_event(
                                                PlatformInput::KeyDown(KeyDownEvent {
                                                    keystroke,
                                                    is_held: false,
                                                    prefer_character_input: false,
                                                }),
                                                cx,
                                            );
                                        });
                                    }
                                    Err(_) => eprintln!("cursio: bad keystroke {words:?}"),
                                },
                                _ => eprintln!("cursio: bad point command {rest:?}"),
                            }
                        }
                        _ => eprintln!("cursio: unknown point command `{what}`"),
                    }
                }
                "pointshot" => {
                    #[cfg(feature = "offscreen")]
                    {
                        let mut parts = rest.split_whitespace();
                        let path = parts.next().map_or_else(|| script_file("cursio-point.png"), str::to_string);
                        let backdrop = parts
                            .next()
                            .and_then(|hex| u32::from_str_radix(hex.trim_start_matches('#'), 16).ok())
                            .unwrap_or(0xd7dae0);
                        match shell.read_with(cx, |shell, _| shell.region_window()) {
                            Ok(Some(target)) => {
                                draw_now(&target, cx);
                                match target.update(cx, |_, window, _| (window.render_to_image(), window.scale_factor())) {
                                    Ok((Ok(mut image), scale)) => {
                                        over_backdrop(&mut image, backdrop);
                                        let path = picture::picture_path(&path, scale);
                                        if let Err(error) = image.save(&path) {
                                            eprintln!("cursio: cannot write {path}: {error}");
                                        }
                                    }
                                    _ => eprintln!("cursio: cannot render the frame"),
                                }
                            }
                            _ => eprintln!("cursio: no frame to draw"),
                        }
                    }
                    #[cfg(not(feature = "offscreen"))]
                    eprintln!("cursio: pointshot needs the offscreen build: {rest}");
                }
                // The quick-entry bar: it is a window of its own, so what is done in it is done there and not in the main one.
                "quick" => {
                    let (what, tail) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
                    match what {
                        "open" => {
                            let _ = window.update(cx, |_, window, cx| {
                                let _ = shell.update(cx, |shell, cx| shell.command(Command::QuickEntry, window, cx));
                            });
                        }
                        "report" => {
                            if let Ok(text) = shell.read_with(cx, |shell, cx| shell.quick_report(cx)) {
                                let _ = std::fs::write(tail.trim(), text);
                            }
                        }
                        "type" | "key" | "ctl" | "click" | "attach" => {
                            let Ok(Some(target)) = shell.read_with(cx, |shell, _| shell.quick_window()) else {
                                eprintln!("cursio: no bar to use");
                                continue;
                            };
                            draw_now(&target, cx);
                            match what {
                                // Files, as the chooser of the `+` and a paste put them on the bar (a script cannot answer the chooser).
                                "attach" => {
                                    if let Ok(Some(view)) = shell.read_with(cx, |shell, _| shell.quick_view()) {
                                        let paths: Vec<std::path::PathBuf> = tail.split_whitespace().map(std::path::PathBuf::from).collect();
                                        let _ = target.update(cx, |_, window, cx| {
                                            view.update(cx, |view, cx| view.add_files(&paths, window, cx))
                                        });
                                    }
                                }
                                "type" => {
                                    if let Ok(Some(view)) = shell.read_with(cx, |shell, _| shell.quick_view()) {
                                        let text = unescape(tail).replace('\r', "\n");
                                        let _ = target.update(cx, |_, window, cx| {
                                            view.update(cx, |view, cx| view.type_text(&text, window, cx))
                                        });
                                    }
                                }
                                "key" => match keystroke_of_words(tail.trim(), cx) {
                                    Ok(keystroke) => {
                                        let _ = target.update(cx, |_, window, cx| {
                                            window.dispatch_event(
                                                PlatformInput::KeyDown(KeyDownEvent {
                                                    keystroke,
                                                    is_held: false,
                                                    prefer_character_input: false,
                                                }),
                                                cx,
                                            );
                                        });
                                    }
                                    Err(_) => eprintln!("cursio: bad keystroke {tail:?}"),
                                },
                                "click" => {
                                    // A place in the bar's window, as a hand would press it (the room round the card is clear).
                                    if let [x, y, ..] = numbers(tail)[..] {
                                        mouse_press_release(&target, cx, point(px(x), px(y)), 1, Modifiers::none()).await;
                                    } else {
                                        eprintln!("cursio: quick click wants X Y: {tail}");
                                    }
                                }
                                _ => {
                                    #[cfg(feature = "offscreen")]
                                    match crate::probe::centre(tail.trim()) {
                                        Some((x, y)) => {
                                            mouse_press_release(&target, cx, point(px(x), px(y)), 1, Modifiers::none()).await;
                                        }
                                        None => eprintln!("cursio: there is no control called {:?} in the bar", tail.trim()),
                                    }
                                    #[cfg(not(feature = "offscreen"))]
                                    eprintln!("cursio: quick ctl needs the offscreen build: {tail}");
                                }
                            }
                            // What was done is drawn, as a hand would see it.
                            draw_now(&target, cx);
                        }
                        _ => eprintln!("cursio: unknown quick command `{what}`"),
                    }
                }
                // The quick terminal's panel: a window of its own, so what is done in it is done there and not in the main one.
                "qterm" => {
                    let (what, tail) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
                    match what {
                        "open" => {
                            // The command is not there on a PC (`summon::Command::ToggleQuickTerminal` is `any(not(windows), test)`).
                            #[cfg(any(not(windows), test))]
                            let _ = window.update(cx, |_, window, cx| {
                                let _ = shell.update(cx, |shell, cx| shell.command(Command::ToggleQuickTerminal, window, cx));
                            });
                        }
                        "blur" | "hide" | "drag" => {
                            let mut words = tail.split_whitespace();
                            let event = match what {
                                "blur" => Some(crate::quick_terminal::host::QuickEvent::KeyboardLeft),
                                "hide" => Some(crate::quick_terminal::host::QuickEvent::Hide),
                                _ => {
                                    let grip = match words.next() {
                                        Some("top") => Some(crate::quick_terminal::Grip::Top),
                                        Some("bottom") => Some(crate::quick_terminal::Grip::Bottom),
                                        Some("left") => Some(crate::quick_terminal::Grip::Left),
                                        Some("right") => Some(crate::quick_terminal::Grip::Right),
                                        _ => None,
                                    };
                                    grip.map(|grip| crate::quick_terminal::host::QuickEvent::Drag { grip, done: words.next() == Some("done") })
                                }
                            };
                            match event {
                                Some(event) => {
                                    let _ = window.update(cx, |_, window, cx| {
                                        let _ = shell.update(cx, |shell, cx| shell.quick_terminal_hears(&event, window, cx));
                                    });
                                }
                                None => eprintln!("cursio: qterm {what} wants a side: top, bottom, left or right: {tail}"),
                            }
                        }
                        "report" => {
                            if let Ok(text) = shell.read_with(cx, |shell, cx| shell.quick_terminal_report(cx)) {
                                let _ = std::fs::write(tail.trim(), text);
                            }
                        }
                        "type" => {
                            let text = unescape(tail).replace('\n', "\r");
                            if let Ok(Some(terminal)) = shell.read_with(cx, |shell, _| shell.quick_terminal_shell()) {
                                let _ = terminal.read_with(cx, |terminal, _| terminal.input(text.into_bytes()));
                            } else {
                                eprintln!("cursio: no quick terminal to type in");
                            }
                        }
                        "key" => {
                            let Ok(Some(target)) = shell.read_with(cx, |shell, _| shell.quick_terminal_window()) else {
                                eprintln!("cursio: no quick terminal panel to use");
                                continue;
                            };
                            draw_now(&target, cx);
                            match keystroke_of_words(tail.trim(), cx) {
                                Ok(keystroke) => {
                                    let _ = target.update(cx, |_, window, cx| {
                                        window.dispatch_event(PlatformInput::KeyDown(KeyDownEvent { keystroke, is_held: false, prefer_character_input: false }), cx);
                                    });
                                }
                                Err(_) => eprintln!("cursio: bad keystroke {tail:?}"),
                            }
                            draw_now(&target, cx);
                        }
                        _ => eprintln!("cursio: unknown qterm command `{what}`"),
                    }
                }
                "qtermshot" => {
                    #[cfg(feature = "offscreen")]
                    {
                        let mut parts = rest.split_whitespace();
                        let path = parts.next().map_or_else(|| script_file("cursio-quick-terminal.png"), str::to_string);
                        let backdrop = parts.next().and_then(|hex| u32::from_str_radix(hex.trim_start_matches('#'), 16).ok()).unwrap_or(0xd7dae0);
                        match shell.read_with(cx, |shell, _| shell.quick_terminal_window()) {
                            Ok(Some(target)) => {
                                settle_for_picture(&target, cx).await;
                                match target.update(cx, |_, window, _| (window.render_to_image(), window.scale_factor())) {
                                    Ok((Ok(mut image), scale)) => {
                                        over_backdrop(&mut image, backdrop);
                                        let path = picture::picture_path(&path, scale);
                                        if let Err(error) = image.save(&path) {
                                            eprintln!("cursio: cannot write {path}: {error}");
                                        }
                                    }
                                    _ => eprintln!("cursio: cannot render the quick terminal"),
                                }
                            }
                            _ => eprintln!("cursio: no quick terminal to draw"),
                        }
                    }
                    #[cfg(not(feature = "offscreen"))]
                    eprintln!("cursio: qtermshot needs the offscreen build: {rest}");
                }
                "quickshot" => {
                    #[cfg(feature = "offscreen")]
                    {
                        let mut parts = rest.split_whitespace();
                        let path = parts.next().map_or_else(|| script_file("cursio-quick.png"), str::to_string);
                        let backdrop = parts
                            .next()
                            .and_then(|hex| u32::from_str_radix(hex.trim_start_matches('#'), 16).ok())
                            .unwrap_or(0xd7dae0);
                        let whole = parts.next() == Some("all");
                        match shell.read_with(cx, |shell, _| shell.quick_window()) {
                            Ok(Some(target)) => {
                                settle_for_picture(&target, cx).await;
                                match target.update(cx, |_, window, _| (window.render_to_image(), window.scale_factor(), quads::of(window))) {
                                    Ok((Ok(mut image), scale, table)) => {
                                        over_backdrop(&mut image, backdrop);
                                        let image = if whole { image } else { crop_to_bar(image) };
                                        let path = picture::picture_path(&path, scale);
                                        if let Err(error) = image.save(&path) {
                                            eprintln!("cursio: cannot write {path}: {error}");
                                        }
                                        quads::write_beside(&path, table);
                                    }
                                    _ => eprintln!("cursio: cannot render the bar"),
                                }
                            }
                            _ => eprintln!("cursio: no bar to draw"),
                        }
                    }
                    #[cfg(not(feature = "offscreen"))]
                    eprintln!("cursio: quickshot needs the offscreen build: {rest}");
                }
                // The design gallery over the window (`gallery`), or put away (`gallery off`).
                "gallery" => {
                    let on = rest.trim() != "off";
                    let _ = window.update(cx, |_, _, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, cx| workspace.show_gallery(on, cx));
                        }
                    });
                }
                "bell" => {
                    let _ = window.update(cx, |_, window, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, cx| workspace.ring(window, cx));
                        }
                    });
                }
                // The sheets of Settings, Agents that write in the folders of the agents: this run's home is given to the page as the person's (it keeps its data apart, and they refuse there).
                #[cfg(feature = "offscreen")]
                "settingsagentfolders" => {
                    if let Ok(Some((target, view))) = shell.read_with(cx, |shell, _| shell.settings_target(first)) {
                        let _ = target.update(cx, |_, _, cx| {
                            view.update(cx, |view, cx| {
                                if !view.stage_agent_folders() {
                                    eprintln!("cursio: the home of this run was not made by a scripted run, so the folders of the agents are left alone");
                                }
                                cx.notify();
                            })
                        });
                    } else {
                        eprintln!("cursio: no settings to stage the folders of the agents in");
                    }
                }
                // The line at the foot about default keys that an update changed, and the strip of the Keyboard page: the data folder of the run is given a record of an older version, as
                // the start after such an update finds it.
                #[cfg(feature = "offscreen")]
                "shortcutchange" => {
                    let _ = window.update(cx, |_, _, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, cx| workspace.stage_shortcut_change(cx));
                        }
                    });
                }
                // The card of a Cursio that runs from a disk image, from the folders that the script made.
                #[cfg(feature = "offscreen")]
                "imagelaunch" => {
                    let dir = std::path::PathBuf::from(rest.trim());
                    let _ = window.update(cx, |_, _, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, cx| workspace.stage_image_launch(&dir, cx));
                        }
                    });
                }
                "chatstart" => {
                    let line = rest.trim().to_string();
                    let _ = window.update(cx, |_, window, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, cx| workspace.start_chat_here(&line, window, cx));
                        }
                    });
                }
                "startpage" => {
                    let mut words = rest.split_whitespace();
                    let split = words.next() == Some("split");
                    let axis = if words.next() == Some("down") { crate::layout::Axis::Rows } else { crate::layout::Axis::Columns };
                    let _ = window.update(cx, |_, window, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, cx| {
                                if split {
                                    workspace.start_page_split_here(axis, window, cx)
                                } else {
                                    workspace.start_page_here(window, cx)
                                }
                            });
                        }
                    });
                }
                "chatfind" => {
                    let text = unescape(rest);
                    let _ = window.update(cx, |_, window, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, cx| workspace.chat_find_type(&text, window, cx));
                        }
                    });
                }
                "sever" => {
                    let _ = shell.read_with(cx, |shell, cx| {
                        if let Some(workspace) = shell.workspace() {
                            workspace.read(cx).sever();
                        }
                    });
                }
                #[cfg(feature = "offscreen")]
                "lose" => {
                    let _ = window.update(cx, |_, _, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, cx| workspace.seed_lost(cx));
                        }
                    });
                }
                #[cfg(feature = "offscreen")]
                "procs" => {
                    let words = rest.trim().to_string();
                    let seeded = window.update(cx, |_, _, cx| {
                        front(&shell, cx).map(|workspace| workspace.update(cx, |workspace, cx| workspace.seed_procs(&words, cx)))
                    });
                    if let Ok(Some(Err(why))) = seeded {
                        eprintln!("cursio: procs: {why}");
                    }
                }
                "window" => {
                    if let Ok(area) =
                        window.update(cx, |_, window, _| window.window_bounds().get_bounds())
                    {
                        let _ = std::fs::write(
                            rest.trim(),
                            format!(
                                "{} {} {} {}\n",
                                f32::from(area.origin.x),
                                f32::from(area.origin.y),
                                f32::from(area.size.width),
                                f32::from(area.size.height)
                            ),
                        );
                    }
                }
                #[cfg(feature = "offscreen")]
                "pictures" => {
                    let mut parts = rest.split_whitespace();
                    let path = parts.next().map_or_else(|| script_file("cursio-pictures.txt"), str::to_string);
                    let text = cx.update(|cx| crate::picture_cache::readout(cx, parts.next() == Some("all")));
                    if let Err(error) = std::fs::write(&path, text) {
                        eprintln!("cursio: cannot write {path}: {}", crate::io_words::why_at(std::path::Path::new(&path), &error));
                    }
                }
                "scale" => {
                    let path = rest.trim();
                    match window.update(cx, |_, window, _| window.scale_factor()) {
                        Ok(scale) if path.is_empty() => println!("{scale}"),
                        Ok(scale) => {
                            if let Err(error) = std::fs::write(path, format!("{scale}\n")) {
                                eprintln!("cursio: cannot write {path}: {}", crate::io_words::why_at(std::path::Path::new(path), &error));
                            }
                        }
                        Err(error) => eprintln!("cursio: cannot read the scale: {error}"),
                    }
                }
                "dpi" => {
                    let percent = rest.trim().trim_end_matches('%').parse::<f32>().unwrap_or(0.0);
                    #[cfg(windows)]
                    match (dpi::dpi_of(percent), window.update(cx, |_, window, _| (dpi::handle_of(window), window.scale_factor(), window.viewport_size()))) {
                        (Some(dots), Ok((Some(handle), scale, size))) => match dpi::tell(handle, scale, dots) {
                            Ok(()) => {
                                settle(&window, cx).await;
                                // The window is drawn at the new scale and is the same window: its size in points is the one it had.
                                let _ = window.update(cx, |_, window, _| window.resize(size));
                                settle(&window, cx).await;
                            }
                            Err(error) => eprintln!("cursio: dpi {percent}: {error}"),
                        },
                        (None, _) => eprintln!("cursio: dpi wants a number of per cent from 25 to 500, not {rest:?}"),
                        _ => eprintln!("cursio: dpi: the window has no handle of Windows to tell"),
                    }
                    #[cfg(not(windows))]
                    eprintln!("cursio: dpi is a step of Windows, where a window may be told its scale; a Mac's is its screen's ({percent})");
                }
                "resize" => {
                    let at = numbers(rest);
                    if at.len() >= 2 {
                        // In a golden run no taller than the old screen's visible height: see `golden_run`.
                        let (width, height) = golden_run::golden_size(golden, at[0], at[1]);
                        let _ = window.update(cx, |_, window, _| {
                            window.resize(gpui_kit::size(px(width), px(height)));
                        });
                    }
                }
                "hover" => {
                    let at = numbers(rest);
                    if at.len() >= 2 {
                        let position = point(px(at[0]), px(at[1]));
                        let _ = window.update(cx, |_, window, cx| {
                            window.dispatch_event(
                                PlatformInput::MouseMove(MouseMoveEvent {
                                    position,
                                    pressed_button: None,
                                    modifiers: held_keys(rest),
                                }),
                                cx,
                            );
                        });
                        settle(&window, cx).await;
                    }
                }
                "clipboard" => {
                    let rest = rest.trim();
                    // The text of a file as it is, with its line breaks (`set` has no escape for one and a script line is one line): a
                    // paste of megabytes, for the audit of what a very large input does to the window.
                    #[cfg(feature = "offscreen")]
                    if let Some(path) = rest.strip_prefix("file ") {
                        match std::fs::read_to_string(path.trim()) {
                            Ok(text) => cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text))),
                            Err(error) => eprintln!("cursio: cannot read the text {}: {}", path.trim(), crate::io_words::why_at(std::path::Path::new(path.trim()), &error)),
                        }
                        continue;
                    }
                    #[cfg(feature = "offscreen")]
                    if let Some(text) = rest.strip_prefix("set ") {
                        let text = unescape(text);
                        cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text)));
                        continue;
                    }
                    // A picture on the clipboard, as a screenshot is: the file is read, and its extension says what it is.
                    #[cfg(feature = "offscreen")]
                    if let Some(path) = rest.strip_prefix("image ") {
                        let path = path.trim();
                        match std::fs::read(path) {
                            Ok(bytes) => {
                                let format = match std::path::Path::new(path).extension().and_then(|extension| extension.to_str()) {
                                    Some("jpg" | "jpeg") => gpui_kit::ImageFormat::Jpeg,
                                    Some("gif") => gpui_kit::ImageFormat::Gif,
                                    Some("webp") => gpui_kit::ImageFormat::Webp,
                                    _ => gpui_kit::ImageFormat::Png,
                                };
                                let picture = gpui_kit::Image::from_bytes(format, bytes);
                                cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_image(&picture)));
                            }
                            Err(error) => eprintln!("cursio: cannot read the picture {path}: {}", crate::io_words::why_at(std::path::Path::new(path), &error)),
                        }
                        continue;
                    }
                    let _ = std::fs::write(rest, clipboard_report(cx));
                }
                "selection" => {
                    let text = shell
                        .read_with(cx, |shell, cx| {
                            shell
                                .workspace()
                                .and_then(|workspace| workspace.read(cx).selection_text(cx))
                        })
                        .ok()
                        .flatten()
                        .unwrap_or_else(|| "<none>".to_string());
                    let _ = std::fs::write(rest.trim(), text);
                }
                #[cfg(not(windows))]
                "shot" => {
                    let number = shell
                        .read_with(cx, |shell, _| shell.window_number)
                        .ok()
                        .flatten();
                    if let Some(number) = number {
                        let _ = std::process::Command::new("/usr/sbin/screencapture")
                            .args(["-x", "-o", "-l", &number.to_string(), rest.trim()])
                            .status();
                    }
                }
                #[cfg(not(windows))]
                "shotr" => {
                    let mut parts = rest.split_whitespace();
                    let region: Vec<&str> = parts.by_ref().take(4).collect();
                    let named_nothing = script_file("cursio-region.png");
                    let target = parts.next().unwrap_or(&named_nothing);
                    if region.len() == 4 {
                        let _ = std::process::Command::new("/usr/sbin/screencapture")
                            .args(["-x", &format!("-R{}", region.join(",")), target])
                            .status();
                    }
                }
                // Windows has no program that takes the picture of one window and never of the screen round it: `shot` and `shotr` are the offscreen
                // build's own picture (`render`), as a whole or as a part of the window in points.
                #[cfg(all(windows, feature = "offscreen"))]
                "shot" => {
                    let path = rest.split_whitespace().next().map_or_else(|| script_file("cursio-shot.png"), str::to_string);
                    take_picture(&window, cx, &path, 0xd7dae0, None).await;
                }
                #[cfg(all(windows, feature = "offscreen"))]
                "shotr" => {
                    let mut parts = rest.split_whitespace();
                    let region: Vec<f32> = parts.by_ref().take(4).filter_map(|word| word.parse().ok()).collect();
                    let target = parts.next().map_or_else(|| script_file("cursio-region.png"), str::to_string);
                    match <[f32; 4]>::try_from(region) {
                        Ok(region) => take_picture(&window, cx, &target, 0xd7dae0, Some(region)).await,
                        Err(_) => eprintln!("cursio: shotr takes X Y WIDTH HEIGHT and then a file"),
                    }
                }
                #[cfg(all(windows, not(feature = "offscreen")))]
                "shot" | "shotr" => eprintln!("cursio: {command} writes nothing in a build that is not an offscreen build (Windows has no picture of one window but the one the offscreen build draws)"),
                "theme" | "action" => {
                    #[cfg(feature = "offscreen")]
                    if command == "theme" && !rest.trim().is_empty() {
                        let word = rest.trim();
                        let id = match word {
                            "dark" => crate::theme::schemes::CURSIO_DARK,
                            "light" => crate::theme::schemes::CURSIO_LIGHT,
                            other => other,
                        };
                        if let Some(scheme) = crate::theme::schemes::find(id) {
                            let _ = window.update(cx, |_, window, cx| {
                                if let Some(workspace) = front(&shell, cx) {
                                    workspace.update(cx, |workspace, cx| workspace.keep_scheme(scheme.id, window, cx));
                                }
                            });
                            settle(&window, cx).await;
                        } else {
                            eprintln!("cursio: no scheme {word}");
                        }
                        continue;
                    }
                    let name = if command == "theme" {
                        "cursio::ToggleAppearance"
                    } else {
                        rest.trim()
                    };
                    let _ = window.update(cx, |_, window, cx| match cx.build_action(name, None) {
                        Ok(action) => window.dispatch_action(action, cx),
                        Err(error) => eprintln!("cursio: no action {name}: {error}"),
                    });
                }
                // `system dark|light|auto`: the Mac turned; the shell is told as the watcher tells it (`system_look.rs`, which a scripted run
                // never starts).
                "system" => match system_look_word(rest.trim()) {
                    Some(look) => {
                        *SYSTEM_LOOK.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = look;
                        let _ = window.update(cx, |_, window, cx| {
                            if let Some(shell) = shell.upgrade() {
                                shell.update(cx, |shell, cx| shell.system_look_changed(window, cx));
                            }
                        });
                        settle(&window, cx).await;
                    }
                    None => eprintln!("cursio: system takes dark, light or auto, not {:?}", rest.trim()),
                },
                "ime" => {
                    let (text, caret) = match rest.rsplit_once(' ') {
                        Some((text, caret)) if !text.trim().is_empty() && caret.parse::<usize>().is_ok() => {
                            (unescape(text), caret.parse::<usize>().ok())
                        }
                        _ => (unescape(rest), None),
                    };
                    let _ = window.update(cx, |_, window, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, cx| workspace.compose_text(&text, caret, window, cx));
                        }
                    });
                }
                "commit" => {
                    let text = unescape(rest);
                    let _ = window.update(cx, |_, window, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, cx| workspace.commit_text(&text, window, cx));
                        }
                    });
                }
                // `notice LEVEL WORDS`, `note LEVEL WORDS`, `toast LEVEL TITLE | MORE`: the window says WORDS as its own code says them, in the line at its foot, in the corner of the pane in front, or as the
                // message of a plugin called Stand (a picture of each state of a notice without a real failure to raise it). LEVEL is info, ok, warn or error; `\n` in the words is a line break.
                "notice" | "note" | "toast" => {
                    let rest = rest.trim().replace("\\n", "\n");
                    let (level, words) = rest.split_once(' ').unwrap_or((rest.as_str(), ""));
                    let _ = window.update(cx, |_, window, cx| {
                        if let Some(workspace) = front(&shell, cx) {
                            workspace.update(cx, |workspace, cx| workspace.say_by_script(command, level, words, ("stand", "Stand"), window, cx));
                        }
                    });
                }
                "quit" => {
                    cx.update(|cx| cx.quit());
                    return;
                }
                // `wait_for KIND MILLISECONDS TEXT`: until that report says TEXT, and no longer than that.
                "wait_for" => match parse_wait(rest) {
                    Ok(wait) => {
                        let began = std::time::Instant::now();
                        loop {
                            draw_now(&window, cx);
                            let seen = report_of(&wait.kind, &shell, cx);
                            match verdict(seen.as_deref(), &wait.text, began.elapsed(), wait.limit) {
                                Waited::Found => break,
                                Waited::Out => {
                                    eprintln!("{}", gave_up(&wait, seen.as_deref().unwrap_or_default()));
                                    strict::note_give_up(&path, &wait, began.elapsed());
                                    if strict::is_strict() {
                                        strict::end_the_run(&path, &format!("{} gave up after {} ms: {:?}", wait.kind, wait.limit.as_millis(), wait.text));
                                    }
                                    break;
                                }
                                Waited::Keep => cx.background_executor().timer(Duration::from_millis(50)).await,
                            }
                        }
                    }
                    Err(why) => {
                        eprintln!("cursio: wait_for: {why}");
                        if strict::is_strict() {
                            strict::end_the_run(&path, &format!("a wait_for that cannot be read: {why}"));
                        }
                    }
                },
                // A drag that is not let go: pressed at the first point and moved to the second, where it is held while the
                // steps that follow look at what is shown for something that is carried. `key escape` lets go of it
                // (nothing moves), and a `click` at a point drops it there.
                "hold" => {
                    let at = numbers(rest);
                    if at.len() >= 4 {
                        mouse_drag(&window, cx, (at[0], at[1]), (at[2], at[3]), false).await;
                    }
                }
                #[cfg(feature = "offscreen")]
                "bench" => {
                    run_bench(rest, &window, &shell, cx).await;
                }
                "tick" => match parse_tick(rest) {
                    Ok(ms) => {
                        crate::widgets::advance_clock(Duration::from_millis(ms));
                        // The wait for the next chord of a key sequence that has run out is settled here: a real run has a timer for it, a stepped clock has none.
                        cx.update(crate::keymap::listen::settle);
                        draw_now(&window, cx);
                    }
                    Err(why) => eprintln!("cursio: tick: {why}"),
                },
                #[cfg(feature = "offscreen")]
                "motionstrip" => match parse_motionstrip(rest) {
                    Ok((prefix, moments)) => {
                        let backdrop = strip_backdrop(std::env::var("CURSIO_STRIP_BACKDROP").ok().as_deref());
                        let mut prev_t = 0u64;
                        let mut frames = Vec::with_capacity(moments.len());
                        let mut said = String::new();
                        let mut scale_of_frames = 1.0f32;
                        for moment in moments {
                            let delta = moment.saturating_sub(prev_t);
                            prev_t = moment;
                            let clock_ms = if delta == 0 {
                                crate::widgets::clock_ms()
                            } else {
                                crate::widgets::advance_clock(Duration::from_millis(delta))
                            };
                            draw_now(&window, cx);
                            match window.update(cx, |_, window, _| (window.render_to_image(), window.scale_factor())) {
                                Ok((Ok(mut image), scale)) => {
                                    over_glass(&mut image, backdrop);
                                    let name = picture::picture_path(&format!("{prefix}-{moment}.png"), scale);
                                    if let Err(error) = image.save(&name) {
                                        eprintln!("cursio: cannot write {name}: {error}");
                                    }
                                    frames.push(image);
                                    said.push_str(&format!("t={moment}ms clock={clock_ms}ms\n"));
                                    scale_of_frames = scale;
                                }
                                Ok((Err(error), _)) => eprintln!("cursio: cannot render: {error}"),
                                Err(error) => eprintln!("cursio: cannot render: {error}"),
                            }
                        }
                        let name = picture::picture_path(&format!("{prefix}.png"), scale_of_frames);
                        if let Some(strip) = stitch_motionstrip(&frames)
                            && let Err(error) = strip.save(&name)
                        {
                            eprintln!("cursio: cannot write {name}: {error}");
                        }
                        if let Err(error) = std::fs::write(format!("{prefix}.txt"), said) {
                            eprintln!("cursio: cannot write {prefix}.txt: {}", crate::io_words::why(&error));
                        }
                    }
                    Err(why) => eprintln!("cursio: motionstrip: {why}"),
                },
                "track" => match parse_track(rest) {
                    Ok((out, ctl, moments)) => {
                        let mut prev_t = 0u64;
                        let mut tsv = String::from("t_ms\tx\ty\tw\th\topacity\tdx\tdy\n");
                        for moment in moments {
                            let delta = moment.saturating_sub(prev_t);
                            prev_t = moment;
                            crate::widgets::advance_clock(Duration::from_millis(delta));
                            draw_now(&window, cx);
                            let drawn = crate::probe::drawn_of(&ctl);
                            tsv.push_str(&format_track_row(moment, drawn));
                            tsv.push('\n');
                        }
                        if let Err(error) = std::fs::write(&out, tsv) {
                            eprintln!("cursio: cannot write {out}: {}", crate::io_words::why_at(std::path::Path::new(&out), &error));
                        }
                    }
                    Err(why) => eprintln!("cursio: track: {why}"),
                },
                // What comes after the steps in hand is read from the files of a folder (`serve.rs`).
                "serve" => {
                    if let Err(why) = feed.serve(rest) {
                        eprintln!("cursio: serve: {why}");
                    }
                }
                #[cfg(feature = "offscreen")]
                "flashes" => {
                    crate::chat_ui::flash_frames::step(rest);
                    // While a recording is on a frame is drawn every 16 ms of itself, as a window at work draws them: the steps between `start` and `stop` (a wait, a press, a
                    // line typed) draw none of their own, and what they leave out is what a flash is made of.
                    if rest.split_whitespace().next() == Some("start") && crate::chat_ui::flash_frames::recording() {
                        cx.spawn(async move |cx| {
                            while crate::chat_ui::flash_frames::recording() {
                                cx.background_executor().timer(Duration::from_millis(16)).await;
                                draw_now(&window, cx);
                            }
                        })
                        .detach();
                    }
                }
                other => eprintln!("cursio: unknown script step {other:?}"),
            }
        }
    })
    .detach();
}

/// What the pictures of a `strip` are laid over: the light backdrop that `render` takes unless it is told another, or the colour that
/// `CURSIO_STRIP_BACKDROP` names (hex, as `render` takes it). The pane card is not opaque, so a dark window over the light backdrop
/// washes out the first frames of a move, which is where a card that comes in is looked at.
#[cfg(feature = "offscreen")]
fn strip_backdrop(named: Option<&str>) -> u32 {
    named.and_then(|hex| u32::from_str_radix(hex.trim().trim_start_matches('#'), 16).ok()).unwrap_or(0xd7dae0)
}

/// The window is see-through where the glass would be; for a picture, that is
/// put over a plain colour.
#[cfg(feature = "offscreen")]
fn over_backdrop(image: &mut image::RgbaImage, backdrop: u32) {
    let back = [(backdrop >> 16) as u8, (backdrop >> 8) as u8, backdrop as u8];
    for pixel in image.pixels_mut() {
        // The renderer's colours are already multiplied by their alpha.
        let alpha = f32::from(pixel[3]) / 255.0;
        for channel in 0..3 {
            let over = f32::from(pixel[channel]) + f32::from(back[channel]) * (1.0 - alpha);
            pixel[channel] = over.round().clamp(0.0, 255.0) as u8;
        }
        pixel[3] = 255;
    }
}

/// A picture of the MAIN window: its glass is the desktop with the look's tint over it (`glass_style::tinted`, the one number of `glass_style.rs`), so that
/// is what the panes are laid over, as they are on a Mac; a window that is not Glass has no tint (`glass_style::picture_tint`). The other windows (the
/// rail's cards, the bar, the region) have glass of their own and take `over_backdrop`.
#[cfg(feature = "offscreen")]
fn over_glass(image: &mut image::RgbaImage, backdrop: u32) {
    let back = [(backdrop >> 16) as u8, (backdrop >> 8) as u8, backdrop as u8];
    let back = match crate::glass_style::picture_tint() {
        Some(tint) => crate::glass_style::tinted(back, tint),
        None => back,
    };
    over_backdrop(image, u32::from(back[0]) << 16 | u32::from(back[1]) << 8 | u32::from(back[2]));
}

/// The card of the quick-entry bar, and the list under it when it is open, with the room round them for the shadow: what a picture of the
/// bar is of (the window is as tall as the card and the list can be together, and see-through where there is nothing).
#[cfg(feature = "offscreen")]
fn crop_to_bar(image: image::RgbaImage) -> image::RgbaImage {
    let rect_of = |name: &str| {
        crate::probe::all().lines().find_map(|line| {
            let (label, numbers) = line.split_once(": ")?;
            if label != name {
                return None;
            }
            let parts: Vec<f32> = numbers.split_whitespace().filter_map(|part| part.parse().ok()).collect();
            (parts.len() == 4).then(|| (parts[0], parts[1], parts[2], parts[3]))
        })
    };
    let Some((x, y, w, h)) = rect_of("quick-entry-card") else {
        return image;
    };
    let bottom = rect_of("quick-entry-list").map_or(y + h, |(_, list_y, _, list_h)| list_y + list_h);
    let across = image.width() as f32 / (crate::quick_entry::WIDTH + 2.0 * crate::quick_entry::MARGIN) as f32;
    let room = crate::quick_entry::MARGIN as f32;
    let left = ((x - room) * across).max(0.0) as u32;
    let top = ((y - room) * across).max(0.0) as u32;
    let right = (((x + w + room) * across) as u32).min(image.width());
    let end = (((bottom + room) * across) as u32).min(image.height());
    if right <= left || end <= top {
        return image;
    }
    image::imageops::crop_imm(&image, left, top, right - left, end - top).to_image()
}

/// Draws a few frames, one after another, as a window that is looked at does
/// until it is still: a frame can ask for one more (the strip of tabs is laid
/// out by the room that the last frame found for it).
async fn settle(window: &AnyWindowHandle, cx: &mut gpui_kit::AsyncApp) {
    for _ in 0..4 {
        draw_now(window, cx);
        cx.background_executor().timer(Duration::from_millis(8)).await;
    }
    draw_now(window, cx);
}

/// Draws a frame every 16 ms for `span` and says how long each took, in milliseconds: the cost of a frame while something goes on
/// (a stream of words, a move), which a frame drawn once to look at does not show.
async fn frame_times(window: &AnyWindowHandle, cx: &mut gpui_kit::AsyncApp, span: Duration) -> Vec<f64> {
    let (start, mut times) = (std::time::Instant::now(), Vec::new());
    while start.elapsed() < span {
        cx.background_executor().timer(Duration::from_millis(16)).await;
        let began = std::time::Instant::now();
        draw_now(window, cx);
        times.push(began.elapsed().as_secs_f64() * 1000.0);
    }
    times
}

/// The time at the given share (0 to 100) of the frames, the nearest one of them: 95 is the time that nineteen frames in twenty beat.
fn percentile(times: &[f64], share: f64) -> f64 {
    let mut sorted = times.to_vec();
    sorted.sort_by(f64::total_cmp);
    match sorted.len() {
        0 => 0.0,
        n => sorted[((share / 100.0) * (n - 1) as f64).round() as usize],
    }
}

/// How many frames, and their median, 95th percentile, slowest and mean time in milliseconds, as one line; and the medians of the first
/// and of the last tenth of them, which tell whether the cost of a frame grows as a stream goes on.
fn frame_summary(times: &[f64]) -> String {
    let mean = if times.is_empty() { 0.0 } else { times.iter().sum::<f64>() / times.len() as f64 };
    let max = times.iter().copied().fold(0.0, f64::max);
    let tenth = (times.len() / 10).max(1).min(times.len());
    let (head, tail) = (percentile(&times[..tenth], 50.0), percentile(&times[times.len() - tenth..], 50.0));
    format!(
        "frames={} p50={:.2} p95={:.2} max={:.2} mean={:.2} first_tenth_p50={head:.2} last_tenth_p50={tail:.2}",
        times.len(),
        percentile(times, 50.0),
        percentile(times, 95.0),
        max,
        mean
    )
}

/// How many frames took longer than each beat of a screen, as `(name, count)`: over 8.3 ms is a frame that a 120 Hz screen waited for, over 16.7 ms one
/// that a 60 Hz screen waited for (a dropped frame), over 33.3 ms two beats missed in a row. The time is the one that the window takes to lay out and
/// paint a frame; what the system then does with it is not in it.
fn late_counts(times: &[f64]) -> [(&'static str, usize); 3] {
    [("over_8", 1000.0 / 120.0), ("over_16", 1000.0 / 60.0), ("over_33", 1000.0 / 30.0)].map(|(name, beat)| (name, times.iter().filter(|took| **took > beat).count()))
}

/// The same counts as lines of `name count`, for the files that `bench COUNT` and `scrollbench` write.
fn late_lines(times: &[f64]) -> String {
    late_counts(times).iter().map(|(name, count)| format!("{name} {count}\n")).collect()
}

/// The same counts as the words `name=count` of one line, for the file of `frametimes` and the line of `bench report`.
fn late_words(times: &[f64], between: &str) -> String {
    late_counts(times).iter().map(|(name, count)| format!("{name}={count}")).collect::<Vec<_>>().join(between)
}

/// What a picture is taken after (`render`, `railshot`): the frames that let the window come to rest. A run that asked for its
/// motion (`CURSIO_MOTION`) wants the picture of a moment in the middle of a move, which those frames would let finish, so it
/// gets only the frame that every step starts with.
#[cfg(feature = "offscreen")]
async fn settle_for_picture(window: &AnyWindowHandle, cx: &mut gpui_kit::AsyncApp) {
    if !crate::widgets::moves() {
        // A hoverable tooltip (such as `facts_card` on a tab) waits 500 ms (`HOVERABLE_TOOLTIP_HIDE_DELAY`) after the
        // pointer moves away before it disappears; waiting a little over 120 ms here on top of a `wait 400` step lets
        // that timer finish before the picture is taken.
        cx.background_executor().timer(Duration::from_millis(120)).await;
        settle(window, cx).await;
    }
}

/// A picture of the window, written to `path` (`render`; on Windows `shot` and `shotr` too, which have no program to take it). It is the window's size
/// in points times its scale, over `backdrop` where the window lets the desktop through, and on Windows the scale is put in the file's name
/// (`picture::picture_path`). `region` is `[x, y, width, height]` in the window's points when only a part is kept.
#[cfg(feature = "offscreen")]
async fn take_picture(window: &AnyWindowHandle, cx: &mut gpui_kit::AsyncApp, path: &str, backdrop: u32, region: Option<[f32; 4]>) {
    settle_for_picture(window, cx).await;
    let began = std::time::Instant::now();
    let with_quads = quads::wanted();
    let drawn = window.update(cx, |_, window, _| {
        let table = with_quads.then(|| {
            let size = window.viewport_size();
            quads::table(&window.painted_quads(), window.scale_factor(), (f32::from(size.width), f32::from(size.height)))
        });
        (window.render_to_image(), window.scale_factor(), table)
    });
    match drawn {
        Ok((Ok(mut image), scale, table)) => {
            over_glass(&mut image, backdrop);
            let image = match region {
                None => Some(image),
                Some(region) => picture::region_pixels(region, scale, image.width(), image.height())
                    .map(|(left, top, width, height)| image::imageops::crop_imm(&image, left, top, width, height).to_image()),
            };
            match image {
                Some(image) => {
                    let path = picture::picture_path(path, scale);
                    if let Err(error) = image.save(&path) {
                        eprintln!("cursio: cannot write {path}: {error}");
                    }
                    if let Some(table) = table {
                        let beside = quads::table_path(&path);
                        if let Err(error) = std::fs::write(&beside, table) {
                            eprintln!("cursio: cannot write {beside}: {}", crate::io_words::why(&error));
                        }
                        let named = quads::controls_path(&path);
                        if let Err(error) = std::fs::write(&named, crate::probe::all()) {
                            eprintln!("cursio: cannot write {named}: {}", crate::io_words::why(&error));
                        }
                    }
                }
                None => eprintln!("cursio: the region {region:?} has nothing of the window in it"),
            }
        }
        Ok((Err(error), _, _)) => eprintln!("cursio: cannot render: {error}"),
        Err(error) => eprintln!("cursio: cannot render: {error}"),
    }
    pace_after_picture(began.elapsed(), cx).await;
}

/// Minimum wall-clock duration for a `render` step's capture and PNG encode when motion is off.
///
/// `gpui-kit`'s `Scrollbar::prepaint` (gpui-base 0.8.1 `scrollbar.rs:1290-1372`, `DEFAULT_IDLE` at 38) holds a scrollbar thumb for `idle = 2 s` on the real
/// wall clock (`Instant::now()`). A scene that waits `1500 ms`, takes its dark picture, runs `theme light`, and takes
/// its light picture sleeps `1900 ms` in fixed timers before the light picture; pacing the first picture's capture and
/// PNG write to at least `160 ms` guarantees the light picture is drawn after `>= 2060 ms` even when a flat dark PNG
/// compresses in `< 50 ms`, while leaving the first picture (`1684 ms < 2000 ms`) untouched.
#[cfg(any(feature = "offscreen", test))]
const PICTURE_SAVE_FLOOR: Duration = Duration::from_millis(160);

#[cfg(any(feature = "offscreen", test))]
fn picture_save_wait(elapsed: Duration) -> Option<Duration> {
    PICTURE_SAVE_FLOOR.checked_sub(elapsed).filter(|left| !left.is_zero())
}

#[cfg(feature = "offscreen")]
async fn pace_after_picture(elapsed: Duration, cx: &mut gpui_kit::AsyncApp) {
    if !crate::widgets::moves()
        && let Some(left) = picture_save_wait(elapsed)
    {
        cx.background_executor().timer(left).await;
    }
}

/// A run of readings, sorted, with their mean.
struct Spread {
    sorted: Vec<f64>,
    mean: f64,
}

impl Spread {
    fn of(mut readings: Vec<f64>) -> Self {
        readings.sort_by(f64::total_cmp);
        let mean = readings.iter().sum::<f64>() / readings.len().max(1) as f64;
        Spread { sorted: readings, mean }
    }

    /// The reading that `share` of the run is at or under (0.5 the median, 1.0 the worst).
    fn at(&self, share: f64) -> f64 {
        self.sorted[((self.sorted.len() as f64 * share) as usize).min(self.sorted.len() - 1)]
    }
}

std::thread_local! {
    /// The window that the script runs began with (`run`), so that a frame is drawn for it whichever window a step is for.
    static FIRST_WINDOW: std::cell::Cell<Option<AnyWindowHandle>> = const { std::cell::Cell::new(None) };
    /// Where the script's hand was last, with the number of the settings window it was in front of: whether the last step that pointed at something (`ctl`, `click`, `scroll` ...) was for
    /// the settings window. A key goes where the hand is, and to the settings window while the hand has not been anywhere since that window opened: it opens with the keyboard in it,
    /// as the card that it was did. (The scripted window has no operating system to say which window is key: `Platform::active_window` names the first window all the time.)
    static HAND: std::cell::Cell<Option<(u64, bool)>> = const { std::cell::Cell::new(None) };
}

/// The second window of a run, the one that a step may be for besides the first: the settings window while it is open, else the window of an agent that was taken out
/// of the first (`workspace::agent_window`), the newest of them. Its steps are routed as the settings window's are (`route`, `inwindow agent`, `resize agent W H`).
fn other_window(cx: &mut gpui_kit::AsyncApp) -> Option<AnyWindowHandle> {
    cx.update(|cx| crate::shell::settings_window::open_handle(cx).or_else(|| crate::workspace::agent_window::newest_handle(cx)))
}

/// Which window a step is for. The settings are a window of their own: a step that names a control goes to the window that drew it, a key and a picture (`render`) go to the window that
/// the hand was last in (`HAND`), and a place (`click X Y`, `scroll X Y N`) is a place of the first window, unless `inwindow settings` pinned the steps after it to the settings window
/// (`pinned` says which window the script asked for; none lets each step choose).
fn step_window(first: AnyWindowHandle, pinned: Option<bool>, command: &str, rest: &str, cx: &mut gpui_kit::AsyncApp) -> AnyWindowHandle {
    let Some(settings) = other_window(cx) else { return first };
    if settings == first {
        return first;
    }
    let number = settings.window_id().as_u64();
    #[cfg(feature = "offscreen")]
    let drawn_by = rest.split_whitespace().find_map(crate::probe::window_of);
    #[cfg(not(feature = "offscreen"))]
    let drawn_by = None;
    let resize_settings = command == "resize" && ["settings", "agent"].iter().any(|word| rest.trim_start().starts_with(word));
    let (to_settings, hand_now) = route(command, pinned, HAND.with(std::cell::Cell::get), number, drawn_by, resize_settings);
    if let Some(hand_now) = hand_now {
        HAND.with(|last| last.set(Some((number, hand_now))));
    }
    if to_settings { settings } else { first }
}

/// What `step_window` decides, apart from the windows: whether a step is for the settings window `number`, and where the hand is after it (none: the step does not move the hand).
/// `drawn_by` is the window that drew the control a `ctl` step names, `hand` is where the hand was last (the number of the settings window it was in front of, and whether it was in it).
/// A key, and the picture `render` takes, go where the hand is, and to the settings window while the hand has not been anywhere since that window opened: it opens with the
/// keyboard in it, as the card that it was did, and a scene that opened the page to look at it takes a picture of the page. A scene that wants the first window beside it says
/// `inwindow main` (`settingsshot` is the settings window whatever the hand did).
fn route(command: &str, pinned: Option<bool>, hand: Option<(u64, bool)>, number: u64, drawn_by: Option<u64>, resize_settings: bool) -> (bool, Option<bool>) {
    match command {
        // The button that `ctlhold` kept down comes up in the window where the hand is, as a key goes there, unless the step names a control that a window drew.
        "ctlup" if drawn_by.is_none() => {
            (pinned.unwrap_or_else(|| hand.filter(|(was, _)| *was == number).is_none_or(|(_, to_settings)| to_settings)), None)
        }
        "ctl" | "tapctl" | "ctlhover" | "ctlscroll" | "ctlinto" | "ctlhold" | "ctlup" | "ctlfocus" => {
            let to_settings = pinned == Some(true) || drawn_by == Some(number);
            (to_settings, Some(to_settings))
        }
        "click" | "tap" | "rclick" | "dclick" | "drag" | "hold" | "scroll" | "scrollpx" | "hover" => (pinned == Some(true), Some(pinned == Some(true))),
        "key" | "press" | "type" | "mods" | "render" => {
            (pinned.unwrap_or_else(|| hand.filter(|(was, _)| *was == number).is_none_or(|(_, to_settings)| to_settings)), None)
        }
        "resize" if resize_settings => (true, None),
        _ => (pinned == Some(true), None),
    }
}

/// Lays out and paints the window now, whether or not anyone is looking, and the other window of the run that a step may be for (the first window, and the settings window while it is
/// open), so that what a step for one of them did is drawn in the other too.
fn draw_now(window: &AnyWindowHandle, cx: &mut gpui_kit::AsyncApp) {
    // The window of an agent that was moved out draws names that the first window draws too (the list's `new-tab`, the bar's `files`) and the registry keeps the last painter's, so a step
    // for that window is drawn after the others: `ctl new-tab` presses the plus of the window that the script is in.
    let agent = cx.update(|cx| crate::workspace::agent_window::newest_handle(cx)) == Some(*window);
    if !agent {
        draw_one(window, cx);
    }
    let others = [FIRST_WINDOW.with(std::cell::Cell::get), other_window(cx)];
    for other in others.into_iter().flatten().filter(|other| other != window) {
        draw_one(&other, cx);
    }
    if agent {
        draw_one(window, cx);
    }
    // A script that records the frames (`flashes start`) writes this one down.
    #[cfg(feature = "offscreen")]
    crate::chat_ui::flash_frames::after_frame(window, cx);
}

/// Lays out and paints one window now.
fn draw_one(window: &AnyWindowHandle, cx: &mut gpui_kit::AsyncApp) {
    #[cfg(feature = "offscreen")]
    let number = window.window_id().as_u64();
    let _ = window.update(cx, |_, window, cx| {
        // A picture has no scroll thumb that a move of a list of its own left behind, unless its scene is about the thumb (fix158 t5; `harness/thumb.rs`).
        #[cfg(feature = "offscreen")]
        thumb::keep_away(cx);
        #[cfg(feature = "offscreen")]
        let (began, cpu_began) = (std::time::Instant::now(), thread_cpu_ms());
        // What the frame paints is what the window shows now: the controls that it leaves out are gone from the registry when it ends (b1070, `probe::end_frame`).
        #[cfg(feature = "offscreen")]
        crate::probe::begin_frame(number);
        let needed = window.draw(cx);
        #[cfg(feature = "offscreen")]
        crate::probe::end_frame();
        needed.clear(cx);
        #[cfg(feature = "offscreen")]
        record_bench_frame(began.elapsed(), thread_cpu_ms() - cpu_began);
    });
}

/// Before a golden run's step runs: the pointer is put back where the run means it to be when GPUI has it elsewhere (`golden_run::Pointer`, b625). `command` is the step about to run.
/// `CURSIO_GOLDEN_TRACE=FILE` appends a line for each step: who moved the pointer, when a picture shows a hover that nobody said.
fn keep_the_pointer(pointer: &mut golden_run::Pointer, command: &str, window: &AnyWindowHandle, cx: &mut gpui_kit::AsyncApp) {
    let _ = window.update(cx, |_, window, cx| {
        let (now, size) = (window.mouse_position(), window.viewport_size());
        let (now, size) = ((f32::from(now.x), f32::from(now.y)), (f32::from(size.width), f32::from(size.height)));
        let back = pointer.begin(command, now, size);
        let (keyboard, dragging) = (window.last_input_was_keyboard(), cx.has_active_drag());
        if let Some(path) = std::env::var_os("CURSIO_GOLDEN_TRACE") {
            use std::io::Write;
            if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                let _ = writeln!(
                    file,
                    "{command:<10} now=({:.0},{:.0}) win={:.0}x{:.0} run=({:.0},{:.0}) back={back:?} keyboard={keyboard} drag={dragging}",
                    now.0, now.1, size.0, size.1, pointer.place().0, pointer.place().1,
                );
            }
        }
        if let Some((x, y)) = golden_run::sends(back, keyboard, dragging) {
            let modifiers = window.modifiers();
            window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: point(px(x), px(y)), pressed_button: None, modifiers }), cx);
        }
    });
}

#[cfg(feature = "offscreen")]
struct BenchState {
    active: bool,
    began: std::time::Instant,
    cpu_began: f64,
    rss_before: u64,
    frames_ms: Vec<f64>,
    cpu_frames_ms: Vec<f64>,
    /// When the last frame of the bench ended (its start until a frame is drawn), and the longest time between two of them: a stall
    /// of the main thread outside any frame (a step that works for seconds, an event that is read slowly) is not a long frame, and
    /// it is what makes a window look hung.
    last_end: std::time::Instant,
    max_gap_ms: f64,
    /// When the longest gap ended, counted from the start of the bench, and how many frames had been drawn by then: where in a run to look for what
    /// stopped the window (a send, a turn that ends, the first picture).
    max_gap_at_ms: f64,
    max_gap_after_frames: usize,
}

#[cfg(feature = "offscreen")]
static BENCH: std::sync::Mutex<Option<BenchState>> = std::sync::Mutex::new(None);

#[cfg(feature = "offscreen")]
fn bench_active() -> bool {
    BENCH.lock().ok().and_then(|guard| guard.as_ref().map(|state| state.active)).unwrap_or(false)
}

#[cfg(not(feature = "offscreen"))]
fn bench_active() -> bool {
    false
}

#[cfg(feature = "offscreen")]
fn current_rss_bytes() -> u64 {
    crate::project::proc_stat_of(std::process::id(), 0)
        .map(|stat| stat.rss_bytes)
        .unwrap_or(0)
}

#[cfg(feature = "offscreen")]
fn record_bench_frame(elapsed: Duration, cpu_ms: f64) {
    if let Ok(mut guard) = BENCH.lock()
        && let Some(state) = guard.as_mut()
        && state.active
    {
        state.frames_ms.push(elapsed.as_secs_f64() * 1000.0);
        state.cpu_frames_ms.push(cpu_ms);
        let now = std::time::Instant::now();
        let gap_ms = now.duration_since(state.last_end).as_secs_f64() * 1000.0;
        if gap_ms > state.max_gap_ms {
            state.max_gap_ms = gap_ms;
            state.max_gap_at_ms = now.duration_since(state.began).as_secs_f64() * 1000.0;
            state.max_gap_after_frames = state.frames_ms.len();
        }
        state.last_end = now;
    }
}

#[cfg(feature = "offscreen")]
fn percentile_ms(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let ix = ((sorted.len() as f64 - 1.0) * q).round() as usize;
    sorted[ix.min(sorted.len() - 1)]
}

#[cfg(feature = "offscreen")]
async fn run_bench(
    rest: &str,
    window: &AnyWindowHandle,
    shell: &WeakEntity<Shell>,
    cx: &mut gpui_kit::AsyncApp,
) {
    let (sub, args) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
    let args = args.trim();
    match sub {
        "start" => {
            if let Ok(mut guard) = BENCH.lock() {
                *guard = None;
            }
            flush_terminals(shell, cx);
            draw_now(window, cx);
            if let Ok(mut guard) = BENCH.lock() {
                *guard = Some(BenchState {
                    active: true,
                    began: std::time::Instant::now(),
                    cpu_began: thread_cpu_ms(),
                    rss_before: current_rss_bytes(),
                    frames_ms: Vec::with_capacity(256),
                    cpu_frames_ms: Vec::with_capacity(256),
                    last_end: std::time::Instant::now(),
                    max_gap_ms: 0.0,
                    max_gap_at_ms: 0.0,
                    max_gap_after_frames: 0,
                });
            }
        }
        "draw" => {
            let count: usize = args.parse().unwrap_or(1).max(1);
            for _ in 0..count {
                draw_now(window, cx);
            }
        }
        "wait_probe" => {
            let mut parts = args.split_whitespace();
            let target = parts.next().unwrap_or("");
            let limit_ms: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(10_000);
            let began = std::time::Instant::now();
            loop {
                flush_terminals(shell, cx);
                draw_now(window, cx);
                if !target.is_empty()
                    && (crate::probe::centre(target).is_some()
                        || crate::probe::lowest_with_prefix(target, 0.0, 10_000.0).is_some())
                {
                    break;
                }
                if began.elapsed() >= Duration::from_millis(limit_ms) {
                    eprintln!("cursio: bench wait_probe {target:?} timed out after {limit_ms}ms");
                    break;
                }
                cx.background_executor().timer(Duration::from_millis(16)).await;
            }
        }
        "wait_describe" => {
            let (target, limit_ms) = match args.rsplit_once(' ') {
                Some((head, tail)) if tail.parse::<u64>().is_ok() => (head.trim(), tail.parse::<u64>().unwrap_or(10_000)),
                _ => (args, 10_000),
            };
            let began = std::time::Instant::now();
            loop {
                flush_terminals(shell, cx);
                draw_now(window, cx);
                if !target.is_empty()
                    && shell.read_with(cx, |shell, cx| shell.describe(cx)).is_ok_and(|text| text.contains(target))
                {
                    break;
                }
                if began.elapsed() >= Duration::from_millis(limit_ms) {
                    eprintln!("cursio: bench wait_describe {target:?} timed out after {limit_ms}ms");
                    break;
                }
                cx.background_executor().timer(Duration::from_millis(16)).await;
            }
        }
        "wait_not_describe" => {
            let (target, limit_ms) = match args.rsplit_once(' ') {
                Some((head, tail)) if tail.parse::<u64>().is_ok() => (head.trim(), tail.parse::<u64>().unwrap_or(10_000)),
                _ => (args, 10_000),
            };
            let began = std::time::Instant::now();
            loop {
                flush_terminals(shell, cx);
                draw_now(window, cx);
                if !target.is_empty()
                    && shell.read_with(cx, |shell, cx| shell.describe(cx)).is_ok_and(|text| !text.contains(target))
                {
                    break;
                }
                if began.elapsed() >= Duration::from_millis(limit_ms) {
                    eprintln!("cursio: bench wait_not_describe {target:?} timed out after {limit_ms}ms");
                    break;
                }
                cx.background_executor().timer(Duration::from_millis(16)).await;
            }
        }
        "wait_ready" => {
            let mut parts = args.split_whitespace();
            let limit_ms: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(60_000);
            let states_file = parts.next().map(str::to_string);
            let began = std::time::Instant::now();
            let mut last_state = String::new();
            let mut states_log = String::new();
            loop {
                draw_now(window, cx);
                let status = shell
                    .read_with(cx, |shell, cx| {
                        shell.workspace().and_then(|ws| ws.read(cx).chat_bench_state(cx))
                    })
                    .ok()
                    .flatten();
                if let Some((ready, working, items, state)) = status {
                    if state != last_state {
                        states_log.push_str(&format!("items={items}\t{state}\n"));
                        last_state = state;
                    }
                    if ready && !working && items > 0 {
                        break;
                    }
                }
                if began.elapsed() >= Duration::from_millis(limit_ms) {
                    eprintln!("cursio: bench wait_ready timed out after {limit_ms}ms");
                    break;
                }
                cx.background_executor().timer(Duration::from_millis(16)).await;
            }
            if let Some(path) = states_file {
                let _ = std::fs::write(path, states_log);
            }
        }
        "scroll" => {
            let at = numbers(args);
            if at.len() >= 4 {
                let position = point(px(at[0]), px(at[1]));
                let lines = at[2];
                let steps = (at[3] as usize).max(1);
                let wait_ms = at.get(4).map(|v| *v as u64).unwrap_or(0);
                for _ in 0..steps {
                    if wait_ms > 0 {
                        cx.background_executor().timer(Duration::from_millis(wait_ms)).await;
                    }
                    // If scrolling up on the old fixed window where `chat-earlier` is drawn at the top, click it so scrolling continues.
                    if lines > 0.0
                        && let Some((ex, ey)) = crate::probe::centre("chat-earlier")
                        && (60.0..=260.0).contains(&ey)
                    {
                        let p = point(px(ex), px(ey));
                        let _ = window.update(cx, |_, window, cx| {
                            window.dispatch_event(
                                PlatformInput::MouseDown(MouseDownEvent {
                                    button: MouseButton::Left,
                                    position: p,
                                    modifiers: Modifiers::none(),
                                    click_count: 1,
                                    first_mouse: false,
                                }),
                                cx,
                            );
                            window.dispatch_event(
                                PlatformInput::MouseUp(MouseUpEvent {
                                    button: MouseButton::Left,
                                    position: p,
                                    modifiers: Modifiers::none(),
                                    click_count: 1,
                                }),
                                cx,
                            );
                        });
                    }
                    let _ = window.update(cx, |_, window, cx| {
                        window.dispatch_event(
                            PlatformInput::Scroll(ScrollEvent {
                                position,
                                delta: ScrollDelta::Lines(Point { x: 0.0, y: lines }),
                                modifiers: Modifiers::none(),
                                touch_phase: TouchPhase::Moved,
                                source: ScrollSource::Pointer,
                            }),
                            cx,
                        );
                    });
                    draw_now(window, cx);
                }
            }
        }
        "scroll_while_working" => {
            let at = numbers(args);
            if at.len() >= 3 {
                let position = point(px(at[0]), px(at[1]));
                let delta = at[2];
                let limit_ms = at.get(3).map(|v| *v as u64).unwrap_or(30_000);
                let began = std::time::Instant::now();
                // Wait up to 2s for the turn to begin streaming.
                while began.elapsed() < Duration::from_millis(2_000) {
                    draw_now(window, cx);
                    let working = shell
                        .read_with(cx, |shell, cx| {
                            shell.workspace().and_then(|ws| ws.read(cx).chat_bench_state(cx))
                        })
                        .ok()
                        .flatten()
                        .is_some_and(|(_, working, _, _)| working);
                    if working {
                        break;
                    }
                    cx.background_executor().timer(Duration::from_millis(10)).await;
                }
                let mut step = 0usize;
                loop {
                    let dir = if (step / 12).is_multiple_of(2) { delta } else { -delta };
                    let _ = window.update(cx, |_, window, cx| {
                        window.dispatch_event(
                            PlatformInput::Scroll(ScrollEvent {
                                position,
                                delta: ScrollDelta::Lines(Point { x: 0.0, y: dir }),
                                modifiers: Modifiers::none(),
                                touch_phase: TouchPhase::Moved,
                                source: ScrollSource::Pointer,
                            }),
                            cx,
                        );
                    });
                    draw_now(window, cx);
                    step += 1;
                    let working = shell
                        .read_with(cx, |shell, cx| {
                            shell.workspace().and_then(|ws| ws.read(cx).chat_bench_state(cx))
                        })
                        .ok()
                        .flatten()
                        .is_some_and(|(ready, working, _, _)| !ready || working);
                    if !working && step >= 24 {
                        break;
                    }
                    if began.elapsed() >= Duration::from_millis(limit_ms) {
                        eprintln!("cursio: bench scroll_while_working timed out after {limit_ms}ms");
                        break;
                    }
                    cx.background_executor().timer(Duration::from_millis(16)).await;
                }
                draw_now(window, cx);
            }
        }
        "hover" => {
            let at = numbers(args);
            if at.len() >= 5 {
                let (x0, y0, dx, dy) = (at[0], at[1], at[2], at[3]);
                let steps = (at[4] as usize).max(1);
                for i in 0..steps {
                    let position = point(px(x0 + dx * i as f32), px(y0 + dy * i as f32));
                    let _ = window.update(cx, |_, window, cx| {
                        window.dispatch_event(
                            PlatformInput::MouseMove(MouseMoveEvent {
                                position,
                                pressed_button: None,
                                modifiers: Modifiers::none(),
                            }),
                            cx,
                        );
                    });
                    draw_now(window, cx);
                }
            }
        }
        "resize" => {
            let at = numbers(args);
            if at.len() >= 5 {
                let (w1, h1, w2, h2) = (at[0], at[1], at[2], at[3]);
                let steps = (at[4] as usize).max(1);
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    let w = w1 + (w2 - w1) * t;
                    let h = h1 + (h2 - h1) * t;
                    let _ = window.update(cx, |_, window, _| {
                        window.resize(gpui_kit::size(px(w), px(h)));
                    });
                    draw_now(window, cx);
                }
            }
        }
        "fold" => {
            let steps: usize = args.parse().unwrap_or(10).max(1);
            draw_now(window, cx);
            let target = crate::probe::lowest_with_prefix("chat-fold-", 80.0, 680.0).map(|(name, _)| name);
            if let Some(name) = target {
                for _ in 0..steps {
                    if let Some((x, y)) = crate::probe::centre(&name) {
                        let p = point(px(x), px(y));
                        let _ = window.update(cx, |_, window, cx| {
                            window.dispatch_event(
                                PlatformInput::MouseDown(MouseDownEvent {
                                    button: MouseButton::Left,
                                    position: p,
                                    modifiers: Modifiers::none(),
                                    click_count: 1,
                                    first_mouse: false,
                                }),
                                cx,
                            );
                            window.dispatch_event(
                                PlatformInput::MouseUp(MouseUpEvent {
                                    button: MouseButton::Left,
                                    position: p,
                                    modifiers: Modifiers::none(),
                                    click_count: 1,
                                }),
                                cx,
                            );
                        });
                    }
                    draw_now(window, cx);
                }
            } else {
                eprintln!("cursio: bench fold found no visible chat-fold-* control");
            }
        }
        "report" => {
            let named_nothing = script_file("cursio-bench.txt");
            let (label, file) = args.split_once(' ').unwrap_or((args, named_nothing.as_str()));
            let file = file.trim();
            let items = shell
                .read_with(cx, |shell, cx| {
                    shell.workspace().and_then(|ws| ws.read(cx).chat_bench_state(cx))
                })
                .ok()
                .flatten()
                .map(|(_, _, items, _)| items)
                .unwrap_or(0);
            if let Ok(mut guard) = BENCH.lock()
                && let Some(mut state) = guard.take()
            {
                state.active = false;
                let wall_ms = state.began.elapsed().as_secs_f64() * 1000.0;
                let busy_ms = (thread_cpu_ms() - state.cpu_began).max(0.0);
                let rss_after = current_rss_bytes();
                state.frames_ms.sort_by(|a, b| a.total_cmp(b));
                state.cpu_frames_ms.sort_by(|a, b| a.total_cmp(b));
                let frames = state.frames_ms.len();
                let p50 = percentile_ms(&state.frames_ms, 0.50);
                let p95 = percentile_ms(&state.frames_ms, 0.95);
                let p99 = percentile_ms(&state.frames_ms, 0.99);
                let max = state.frames_ms.last().copied().unwrap_or(0.0);
                let cpu_p50 = percentile_ms(&state.cpu_frames_ms, 0.50);
                let cpu_p95 = percentile_ms(&state.cpu_frames_ms, 0.95);
                let cpu_max = state.cpu_frames_ms.last().copied().unwrap_or(0.0);
                let rss_mb = rss_after as f64 / (1024.0 * 1024.0);
                let rss_delta_mb = (rss_after as f64 - state.rss_before as f64) / (1024.0 * 1024.0);
                // The wait between the last frame and this report is a gap too (a step that works and draws nothing after it).
                let tail_gap_ms = state.last_end.elapsed().as_secs_f64() * 1000.0;
                let (max_gap_ms, max_gap_at_ms, max_gap_after_frames) = if tail_gap_ms > state.max_gap_ms {
                    (tail_gap_ms, wall_ms, frames)
                } else {
                    (state.max_gap_ms, state.max_gap_at_ms, state.max_gap_after_frames)
                };
                let late = late_words(&state.frames_ms, "\t");
                let line = format!(
                    "{label}\titems={items}\tframes={frames}\twall_ms={wall_ms:.2}\tp50_ms={p50:.2}\tp95_ms={p95:.2}\tp99_ms={p99:.2}\tmax_ms={max:.2}\tcpu_p50_ms={cpu_p50:.2}\tcpu_p95_ms={cpu_p95:.2}\tcpu_max_ms={cpu_max:.2}\tbusy_ms={busy_ms:.2}\trss_mb={rss_mb:.2}\trss_delta_mb={rss_delta_mb:.2}\tmax_gap_ms={max_gap_ms:.2}\tmax_gap_at_ms={max_gap_at_ms:.0}\tmax_gap_after_frames={max_gap_after_frames}\t{late}\n"
                );
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
                    use std::io::Write;
                    let _ = f.write_all(line.as_bytes());
                }
            }
        }
        "keys" => bench_keys::keys(args, window, shell, cx).await,
        "open" => bench_keys::open(args, window, shell, cx).await,
        other => eprintln!("cursio: unknown bench command {other:?}"),
    }
}

/// Presses at one place, moves to another in a few steps with the button
/// down, and lets go: as a hand does.
async fn mouse_drag(
    window: &AnyWindowHandle,
    cx: &mut gpui_kit::AsyncApp,
    from: (f32, f32),
    to: (f32, f32),
    let_go: bool,
) {
    let place = |at: (f32, f32)| point(px(at.0), px(at.1));
    let _ = window.update(cx, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position: place(from),
                modifiers: Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            }),
            cx,
        );
    });
    const STEPS: u32 = 5;
    for step in 1..=STEPS {
        let t = step as f32 / STEPS as f32;
        let here = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        cx.background_executor().timer(Duration::from_millis(20)).await;
        let _ = window.update(cx, |_, window, cx| {
            window.dispatch_event(
                PlatformInput::MouseMove(MouseMoveEvent {
                    position: place(here),
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Modifiers::none(),
                }),
                cx,
            );
        });
        // A carried card leans with the pointer's speed between two frames that were drawn (`tabs::lean`), and a script draws none between two moves. Where the run is asked to show motion on the
        // wall clock (`CURSIO_MOTION=1`) a frame is drawn after each move, as a window that is looked at draws them; every other run, which takes its pictures of how things end, is as it was.
        if crate::widgets::moves() && !crate::widgets::step_mode() {
            draw_now(window, cx);
        }
    }
    if !let_go {
        return;
    }
    let _ = window.update(cx, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position: place(to),
                modifiers: Modifiers::none(),
                click_count: 1,
            }),
            cx,
        );
    });
}

/// How many times a tap takes the pointer again to a control that has moved away from it before it presses where the control stands: a row whose parts come one after the
/// other moves the controls under it once for each part, and a control that never keeps still is pressed where it was last seen.
const AIM_TRIES: usize = 4;

/// Where the pointer is to be taken when the control it was taken to has moved away from it: the middle of the control's box (`x, y, width, height`) as the last frame drew it.
/// `None` when the pointer is still on the control (the press lands on it as it is) or the control is not drawn at all (nothing says where it went, and the press goes where the
/// pointer is, as it always did).
fn aim_again(pointer: (f32, f32), now: Option<[f32; 4]>) -> Option<(f32, f32)> {
    let [x, y, width, height] = now?;
    let on_it = (x..=x + width).contains(&pointer.0) && (y..=y + height).contains(&pointer.1);
    (!on_it).then_some((x + width / 2.0, y + height / 2.0))
}

/// A realistic click: move the pointer in, draw frames while hovering, press the
/// left button, draw frames while held, release, and draw a frame. When `first_mouse`
/// is true, the window starts inactive and the click activates it (`first_mouse: true`).
/// `aim` is the box of the control that the click is meant for, as the last frame drew it
/// (`None` for a click at a point): a row whose parts arrive while the pointer hovers moves
/// the control away, and the pointer is then taken to where the control stands, before the
/// button goes down. A control that has not moved costs no frame and no wait.
async fn mouse_tap(
    window: &AnyWindowHandle,
    shell: &WeakEntity<Shell>,
    cx: &mut gpui_kit::AsyncApp,
    position: Point<gpui_kit::Pixels>,
    modifiers: Modifiers,
    first_mouse: bool,
    aim: &dyn Fn() -> Option<[f32; 4]>,
) {
    let position = mouse_hold(window, shell, cx, position, modifiers, first_mouse, aim).await;
    mouse_let_go(window, cx, position, modifiers).await;
}

/// The first half of a tap, and all of `ctlhold`: the pointer comes in, hovers, is taken to where the control stands when that is not where it was, and the left button goes down and
/// stays down for three frames. It says where the button went down. A press that is not let go draws the control pressed (GPUI keeps the look until some button comes up), which is
/// what a picture of the pressed state is taken of; `mouse_let_go` is the other half.
async fn mouse_hold(
    window: &AnyWindowHandle,
    shell: &WeakEntity<Shell>,
    cx: &mut gpui_kit::AsyncApp,
    position: Point<gpui_kit::Pixels>,
    modifiers: Modifiers,
    first_mouse: bool,
    aim: &dyn Fn() -> Option<[f32; 4]>,
) -> Point<gpui_kit::Pixels> {
    if first_mouse {
        crate::notify::pretend_active(Some(false));
        let _ = window.update(cx, |_, window, cx| {
            let _ = shell.update(cx, |shell, cx| shell.activation_changed(window, cx));
        });
        draw_now(window, cx);
    }
    let _ = window.update(cx, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseMove(MouseMoveEvent {
                position,
                pressed_button: None,
                modifiers,
            }),
            cx,
        );
    });
    draw_now(window, cx);
    for _ in 0..4 {
        cx.background_executor().timer(Duration::from_millis(20)).await;
        draw_now(window, cx);
    }
    // GPUI hits a press against the last frame that was drawn, and nothing is awaited between this look and the press: the box that the frame has now is the one the press meets.
    let mut position = position;
    for _ in 0..AIM_TRIES {
        let Some((x, y)) = aim_again((f32::from(position.x), f32::from(position.y)), aim()) else { break };
        position = point(px(x), px(y));
        let _ = window.update(cx, |_, window, cx| {
            window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers }), cx);
        });
        draw_now(window, cx);
        cx.background_executor().timer(Duration::from_millis(20)).await;
        draw_now(window, cx);
    }
    let _ = window.update(cx, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers,
                click_count: 1,
                first_mouse,
            }),
            cx,
        );
    });
    if first_mouse {
        crate::notify::pretend_active(Some(true));
        let _ = window.update(cx, |_, window, cx| {
            let _ = shell.update(cx, |shell, cx| shell.activation_changed(window, cx));
        });
    }
    draw_now(window, cx);
    for _ in 0..3 {
        cx.background_executor().timer(Duration::from_millis(20)).await;
        draw_now(window, cx);
    }
    position
}

/// The second half of a tap, and all of `ctlup`: the left button goes up at `position` and a frame is drawn. Over the control that it went down on that is the click; anywhere else the
/// press is taken back and nothing is clicked.
async fn mouse_let_go(window: &AnyWindowHandle, cx: &mut gpui_kit::AsyncApp, position: Point<gpui_kit::Pixels>, modifiers: Modifiers) {
    let _ = window.update(cx, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position,
                modifiers,
                click_count: 1,
            }),
            cx,
        );
    });
    draw_now(window, cx);
}

/// What `ctl` and the steps like it say for a name that is not drawn: the old line, and the reason after it where the harness knows one (`why_not`).
#[cfg(feature = "offscreen")]
fn no_control(name: &str) -> String {
    why_not::no_control(name, &waitctl::is_drawn)
}

/// The names of controls in the words of a step, in order: every word that is not one of the keys that the step holds (`first`, `cmd`, `shift`, `alt`, `ctrl`).
#[cfg(feature = "offscreen")]
fn named_controls(rest: &str) -> Vec<&str> {
    rest.split_whitespace().filter(|word| !matches!(*word, "first" | "cmd" | "shift" | "alt" | "ctrl")).collect()
}

/// `ctlhold NAME [NAME ...] [first] [cmd] [shift] [alt] [ctrl]`: the first of the names that is drawn is pressed as `ctl` presses it, and the button is not let go. The error is the line that
/// the step says on stderr.
#[cfg(feature = "offscreen")]
async fn hold_control(window: &AnyWindowHandle, shell: &WeakEntity<Shell>, cx: &mut gpui_kit::AsyncApp, rest: &str) -> Result<(), String> {
    let (first, held) = (is_first_mouse(rest), held_keys(rest));
    let names = named_controls(rest);
    let Some((x, y)) = names.iter().find_map(|name| crate::probe::centre(name)) else {
        return Err(no_control(rest.split_whitespace().next().unwrap_or("")));
    };
    // The box of the first of the names that is drawn, as the last frame has it: where the press looks again once the pointer has hovered, as `ctl` does.
    let aim = || names.iter().find_map(|name| crate::probe::drawn_of(name)).map(|(x, y, width, height, ..)| [x, y, width, height]);
    mouse_hold(window, shell, cx, point(px(x), px(y)), held, first, &aim).await;
    Ok(())
}

/// `ctlup [NAME ...] [cmd] [shift] [alt] [ctrl]`: the left button goes up where the pointer stands, or, when a control is named, over the first of the names that is drawn, which the pointer
/// is taken to first with the button down (a control other than the held one gets no click out of that, and the held one none either). The error is the line for stderr.
#[cfg(feature = "offscreen")]
async fn let_go_control(window: &AnyWindowHandle, cx: &mut gpui_kit::AsyncApp, rest: &str) -> Result<(), String> {
    let held = held_keys(rest);
    let names = named_controls(rest);
    let over = match names.iter().find_map(|name| crate::probe::centre(name)) {
        Some((x, y)) => Some(point(px(x), px(y))),
        None if names.is_empty() => None,
        None => return Err(no_control(names[0])),
    };
    let position = match over {
        Some(over) => {
            let _ = window.update(cx, |_, window, cx| {
                window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position: over, pressed_button: Some(MouseButton::Left), modifiers: held }), cx);
            });
            draw_now(window, cx);
            cx.background_executor().timer(Duration::from_millis(20)).await;
            draw_now(window, cx);
            over
        }
        // Where the last press or move of the script left the pointer.
        None => window.update(cx, |_, window, _| window.mouse_position()).unwrap_or_else(|_| point(px(0.0), px(0.0))),
    };
    mouse_let_go(window, cx, position, held).await;
    Ok(())
}

/// How many times `ctlfocus` presses Tab before it gives up: a window has a dozen stops of the Tab key, or a few dozen, and a keyboard that has not come to the one named after this many
/// is not coming.
#[cfg(feature = "offscreen")]
const FOCUS_TABS: usize = 64;

/// `ctlfocus NAME`: Tab is pressed until the stop called NAME has the keyboard (`controls::stop_here` names it), and a frame is drawn after each press, as a hand brings the keyboard to a
/// button, so that the last input is a key and the ring that a key gives is drawn. It says how many presses that took (none when the keyboard was there already). It gives up, and says
/// why, when Tab comes round to a stop that it had been at, when the first press leaves the keyboard nowhere (a window with nothing focused may have no handler on the path of the key),
/// or when the presses run out, naming the stops it passed. Start it with the keyboard on a control or a field of the window: a terminal or a field that takes Tab as a key of its own
/// keeps the keyboard.
#[cfg(feature = "offscreen")]
async fn focus_control(window: &AnyWindowHandle, cx: &mut gpui_kit::AsyncApp, rest: &str) -> Result<usize, String> {
    let Some(name) = rest.split_whitespace().next() else { return Err("it wants the name of a stop of the Tab key".to_string()) };
    let tab = keystroke_of_words("tab", cx).map_err(|_| "Tab is no key here".to_string())?;
    let stop_now = |cx: &mut gpui_kit::AsyncApp| window.update(cx, |_, window, _| crate::controls::stop_here(window)).ok().flatten();
    let anything_has_it = |cx: &mut gpui_kit::AsyncApp| window.update(cx, |_, window, cx| window.focused(cx).is_some()).unwrap_or(false);
    draw_now(window, cx);
    let mut passed: Vec<String> = Vec::new();
    for pressed in 0..=FOCUS_TABS {
        let here = stop_now(cx);
        if here.as_deref() == Some(name) {
            return Ok(pressed);
        }
        if let Some(here) = here {
            if passed.contains(&here) {
                return Err(format!("Tab came round without the keyboard reaching {name}; the stops that it passed are {}", passed.join(", ")));
            }
            passed.push(here);
        }
        if pressed == FOCUS_TABS {
            break;
        }
        let _ = window.update(cx, |_, window, cx| {
            window.dispatch_event(PlatformInput::KeyDown(KeyDownEvent { keystroke: tab.clone(), is_held: false, prefer_character_input: false }), cx);
        });
        draw_now(window, cx);
        if pressed == 0 && !anything_has_it(cx) {
            return Err(format!("the first Tab left the keyboard nowhere, so {name} is not reached by Tab from here; put the keyboard on a control or a field of the window first"));
        }
    }
    let passed = if passed.is_empty() { "none".to_string() } else { passed.join(", ") };
    Err(format!("Tab was pressed {FOCUS_TABS} times and {name} never had the keyboard; the stops that it passed are {passed}"))
}

fn is_first_mouse(text: &str) -> bool {
    text.split_whitespace().any(|word| word == "first")
}

#[cfg(feature = "offscreen")]
fn plain_click() -> bool {
    std::env::var("CURSIO_PLAIN_CLICK").is_ok_and(|value| value == "1")
}

async fn mouse_press_release(
    window: &AnyWindowHandle,
    cx: &mut gpui_kit::AsyncApp,
    position: Point<gpui_kit::Pixels>,
    click_count: usize,
    modifiers: Modifiers,
) {
    mouse_click(window, cx, position, MouseButton::Left, click_count, modifiers).await;
}

/// The left button goes down at `from` as the `click_count`th press of a run, is taken to `to` in eight moves and goes up there.
async fn mouse_drag_counted(
    window: &AnyWindowHandle,
    cx: &mut gpui_kit::AsyncApp,
    from: Point<gpui_kit::Pixels>,
    to: Point<gpui_kit::Pixels>,
    click_count: usize,
) {
    let modifiers = Modifiers::none();
    let _ = window.update(cx, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position: from, modifiers, click_count, first_mouse: false }),
            cx,
        );
    });
    for step in 1..=8 {
        let t = step as f32 / 8.0;
        let position = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        let _ = window.update(cx, |_, window, cx| {
            window.dispatch_event(
                PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: Some(MouseButton::Left), modifiers }),
                cx,
            );
        });
        cx.background_executor().timer(Duration::from_millis(16)).await;
    }
    let _ = window.update(cx, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: to, modifiers, click_count }),
            cx,
        );
    });
}

/// A press and a release of one button of the mouse.
async fn mouse_click(
    window: &AnyWindowHandle,
    cx: &mut gpui_kit::AsyncApp,
    position: Point<gpui_kit::Pixels>,
    button: MouseButton,
    click_count: usize,
    modifiers: Modifiers,
) {
    let _ = window.update(cx, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button,
                position,
                modifiers,
                click_count,
                first_mouse: false,
            }),
            cx,
        );
    });
    if !bench_active() {
        cx.background_executor().timer(Duration::from_millis(30)).await;
    }
    let _ = window.update(cx, |_, window, cx| {
        window.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button,
                position,
                modifiers,
                click_count,
            }),
            cx,
        );
    });
    if bench_active() {
        draw_now(window, cx);
    }
}

/// The modifier keys named among the words of a step.
fn held_keys(text: &str) -> Modifiers {
    let mut modifiers = Modifiers::none();
    for word in text.split_whitespace() {
        match word {
            // `cmd` is the host's secondary key, as `host_keys_of` says for a key: Control on a PC.
            "cmd" if crate::keymap::windows::windows_keys() => modifiers.control = true,
            "cmd" => modifiers.platform = true,
            "shift" => modifiers.shift = true,
            "alt" => modifiers.alt = true,
            "ctrl" => modifiers.control = true,
            _ => {}
        }
    }
    modifiers
}

/// The points across that a `swipepx` step hands the window. The step says where the FINGERS go (positive: right), as its header says, but a window is handed the way of the CONTENT, which is the
/// fingers' way only where the system has natural scrolling on; the window turns it back (`scroll_direction`, `sidebar::swipe::fingers_dx`, fix434, 2026-11-16 16:05). So the step turns the sign as
/// the system would, and the window reads again what the script said on a Mac that has natural scrolling off (the Mac mini of the suite has it off: every swipe of every script was read backwards
/// there from fix434 on, `tabs_hide_gui`, `schemes_swipe_walk_gui` and `tabs_side_gui`).
fn swipe_across(fingers: f32, natural: bool) -> f32 {
    crate::sidebar::swipe::fingers_dx(fingers, natural)
}

/// The phase of a hand that a step names (`begin`, `end`): a move when it names neither.
fn touch_phase_of(text: &str) -> TouchPhase {
    text.split_whitespace()
        .find_map(|word| match word {
            "begin" => Some(TouchPhase::Started),
            "end" => Some(TouchPhase::Ended),
            _ => None,
        })
        .unwrap_or(TouchPhase::Moved)
}

fn numbers(text: &str) -> Vec<f32> {
    text.split_whitespace()
        .filter_map(|part| part.parse().ok())
        .collect()
}

/// What a `drop` step asks for: the point, and the paths that are let go there.
fn drop_request(rest: &str) -> Result<(Point<gpui_kit::Pixels>, Vec<std::path::PathBuf>), String> {
    let words = split_words(rest);
    let [x, y, paths @ ..] = words.as_slice() else { return Err("drop wants X Y and a path".to_string()) };
    let (Ok(x), Ok(y)) = (x.parse::<f32>(), y.parse::<f32>()) else { return Err(format!("drop wants numbers for X and Y, not {x:?} {y:?}")) };
    if paths.is_empty() {
        return Err("drop wants a path to let go".to_string());
    }
    Ok((point(px(x), px(y)), paths.iter().map(std::path::PathBuf::from).collect()))
}

/// The three events of a drop from a file manager as the system tells them to GPUI: the paths come in over the point, the pointer moves on it, and they are let go.
fn drop_events(at: Point<gpui_kit::Pixels>, paths: Vec<std::path::PathBuf>) -> [FileDropEvent; 3] {
    [FileDropEvent::Entered { position: at, paths: ExternalPaths(paths.into()) }, FileDropEvent::Pending { position: at }, FileDropEvent::Submit { position: at }]
}

/// Words separated by spaces; a word in double quotes may have some in it.
fn split_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut started = false;
    for ch in text.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            ' ' if !quoted => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            other => {
                word.push(other);
                started = true;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}

fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('e') => out.push('\x1b'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// The reports that a `wait_for` may look at: what the step of the same name writes to a file.
const REPORTS: &[&str] = &["dump", "describe", "rail", "tabnames", "facts", "chat", "history", "notified", "clipboard"];

/// What a `wait_for` step asks for.
#[derive(Debug, PartialEq, Eq)]
struct Wait {
    kind: String,
    limit: Duration,
    text: String,
}

/// `KIND MILLISECONDS TEXT`; the text is the rest of the line as it is, and may have spaces in it.
fn parse_wait(rest: &str) -> Result<Wait, String> {
    let mut words = rest.trim_start().splitn(3, ' ');
    let kind = words.next().unwrap_or("");
    if !REPORTS.contains(&kind) {
        return Err(format!("{kind:?} is not a report to look at (one of {})", REPORTS.join(", ")));
    }
    let limit = words.next().and_then(|ms| ms.parse::<u64>().ok()).ok_or("the time to wait is a number of milliseconds")?;
    let text = words.next().map(str::trim_end).filter(|text| !text.is_empty()).ok_or("there is no text to wait for")?;
    Ok(Wait { kind: kind.to_string(), limit: Duration::from_millis(limit), text: text.to_string() })
}

/// Where a `wait_for` stands after a look.
#[derive(Debug, PartialEq, Eq)]
enum Waited {
    Found,
    Keep,
    Out,
}

fn verdict(seen: Option<&str>, wanted: &str, waited: Duration, limit: Duration) -> Waited {
    if seen.is_some_and(|seen| seen.contains(wanted)) {
        Waited::Found
    } else if waited >= limit {
        Waited::Out
    } else {
        Waited::Keep
    }
}

/// What a `wait_for` says when its time is out: what it waited for and what was there instead, the end of it, on one line.
fn gave_up(wait: &Wait, seen: &str) -> String {
    let mut tail: Vec<&str> = seen.lines().rev().filter(|line| !line.trim().is_empty()).take(12).collect();
    tail.reverse();
    format!(
        "cursio: wait_for {} gave up after {} ms: {:?} is not in it; it ends with: {}",
        wait.kind,
        wait.limit.as_millis(),
        wait.text,
        if tail.is_empty() { "(nothing)".to_string() } else { tail.join(" | ") }
    )
}

/// The text of a report, as the step of its name would write it.
fn report_of(kind: &str, shell: &WeakEntity<Shell>, cx: &mut gpui_kit::AsyncApp) -> Option<String> {
    flush_terminals(shell, cx);
    match kind {
        "dump" => shell.read_with(cx, |shell, cx| shell.workspace().map(|workspace| workspace.read(cx).screen_text(cx))).ok().flatten(),
        "describe" => shell.read_with(cx, |shell, cx| shell.describe(cx)).ok(),
        "rail" => shell.read_with(cx, |shell, cx| shell.rail_report(cx)).ok(),
        "tabnames" => shell.read_with(cx, |shell, cx| shell.workspace().map(|workspace| workspace.read(cx).tab_names_report(cx))).ok().flatten(),
        "facts" => shell.read_with(cx, |shell, cx| shell.workspace().map(|workspace| workspace.read(cx).facts_report(cx))).ok().flatten(),
        "chat" => shell.read_with(cx, |shell, cx| shell.workspace().map(|workspace| workspace.read(cx).chat_report(cx))).ok().flatten(),
        "history" => shell.read_with(cx, |shell, cx| shell.workspace().map(|workspace| workspace.read(cx).history_report(cx))).ok().flatten(),
        "notified" => shell.read_with(cx, |shell, cx| shell.report(cx)).ok(),
        "clipboard" => Some(clipboard_report(cx)),
        _ => None,
    }
}

/// What the clipboard holds, as the `clipboard` step writes it and as a `wait_for clipboard` reads it: the text. A picture has no text, so it reads as its kind and its size
/// (`<image png 69 bytes>`), so that a script can tell that `Copy image` put one there. `<none>` when nothing is on it.
fn clipboard_report(cx: &mut gpui_kit::AsyncApp) -> String {
    cx.update(|cx| {
        let item = cx.read_from_clipboard()?;
        item.text().or_else(|| {
            item.entries().iter().find_map(|entry| match entry {
                gpui_kit::ClipboardEntry::Image(image) => Some(format!("<image {} {} bytes>", image.format.extension(), image.bytes.len())),
                _ => None,
            })
        })
    })
    .unwrap_or_else(|| "<none>".to_string())
}

fn parse_tick(rest: &str) -> Result<u64, String> {
    let mut words = rest.split_whitespace();
    let ms = words
        .next()
        .and_then(|word| word.parse::<u64>().ok())
        .ok_or_else(|| "tick wants a non-negative number of milliseconds".to_string())?;
    if words.next().is_some() {
        return Err("tick takes only one millisecond count".to_string());
    }
    Ok(ms)
}

fn parse_moments<'a>(words: impl Iterator<Item = &'a str>, step: &str) -> Result<Vec<u64>, String> {
    let mut moments = Vec::new();
    for word in words {
        let ms = word
            .parse::<u64>()
            .map_err(|_| format!("{step} timestamps must be non-negative milliseconds, got {word:?}"))?;
        if let Some(&prev) = moments.last()
            && ms < prev
        {
            return Err(format!("{step} timestamps must be non-decreasing ({ms} < {prev})"));
        }
        moments.push(ms);
    }
    if moments.is_empty() {
        return Err(format!("{step} wants at least one timestamp in milliseconds"));
    }
    Ok(moments)
}

#[cfg(any(feature = "offscreen", test))]
fn parse_motionstrip(rest: &str) -> Result<(String, Vec<u64>), String> {
    let mut words = rest.split_whitespace();
    let prefix = words
        .next()
        .filter(|word| !word.is_empty())
        .ok_or_else(|| "motionstrip wants a path prefix and timestamps".to_string())?
        .to_string();
    let moments = parse_moments(words, "motionstrip")?;
    Ok((prefix, moments))
}

fn parse_track(rest: &str) -> Result<(String, String, Vec<u64>), String> {
    let mut words = rest.split_whitespace();
    let out = words
        .next()
        .filter(|word| !word.is_empty())
        .ok_or_else(|| "track wants an output path, a control name, and timestamps".to_string())?
        .to_string();
    let ctl = words
        .next()
        .filter(|word| !word.is_empty())
        .ok_or_else(|| "track wants a control name and timestamps".to_string())?
        .to_string();
    let moments = parse_moments(words, "track")?;
    Ok((out, ctl, moments))
}

fn format_track_row(t_ms: u64, drawn: Option<(f32, f32, f32, f32, f32, f32, f32)>) -> String {
    match drawn {
        Some((x, y, w, h, opacity, dx, dy)) => {
            format!("{t_ms}\t{x:.1}\t{y:.1}\t{w:.1}\t{h:.1}\t{opacity:.3}\t{dx:.1}\t{dy:.1}")
        }
        None => format!("{t_ms}\t-\t-\t-\t-\t0.000\t0.0\t0.0"),
    }
}

#[cfg(feature = "offscreen")]
fn stitch_motionstrip(frames: &[image::RgbaImage]) -> Option<image::RgbaImage> {
    let first = frames.first()?;
    let (w, h) = first.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let sep = 2u32;
    let count = frames.len() as u32;
    let total_w = count * w + (count - 1) * sep;
    let mut strip = image::RgbaImage::from_pixel(total_w, h, image::Rgba([0x2a, 0x2d, 0x36, 0xff]));
    for (ix, frame) in frames.iter().enumerate() {
        let x = ix as u32 * (w + sep);
        image::imageops::replace(&mut strip, frame, i64::from(x), 0);
    }
    Some(strip)
}

/// What a `controls` step asks for: the file to write the dump to, and whether it is `fresh`, which is a dump of what the window draws now
/// (the registry forgets what it knew and a few frames are drawn first). Without the word the dump is what the last frame of the window drew: a
/// frame forgets the names that it did not paint (`probe::end_frame`), so the names of a list that was put away are not in it.
#[cfg(any(feature = "offscreen", test))]
fn controls_request(rest: &str) -> (&str, bool) {
    let mut words = rest.split_whitespace();
    (words.next().unwrap_or(""), words.next() == Some("fresh"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_times_of_frames_are_summed_up_by_the_nearest_frame_at_each_share() {
        let times: Vec<f64> = (1..=100).map(f64::from).collect();
        assert_eq!(percentile(&times, 50.0), 51.0, "the median of one to a hundred, the nearest frame");
        assert_eq!(percentile(&times, 95.0), 95.0);
        assert_eq!(percentile(&times, 100.0), 100.0);
        assert_eq!(percentile(&[], 95.0), 0.0, "no frames, no time");
        assert_eq!(frame_summary(&[2.0, 4.0]), "frames=2 p50=4.00 p95=4.00 max=4.00 mean=3.00 first_tenth_p50=2.00 last_tenth_p50=4.00");
        assert_eq!(frame_summary(&[]), "frames=0 p50=0.00 p95=0.00 max=0.00 mean=0.00 first_tenth_p50=0.00 last_tenth_p50=0.00");
        let growing: Vec<f64> = (1..=100).map(f64::from).collect();
        assert!(frame_summary(&growing).ends_with("first_tenth_p50=6.00 last_tenth_p50=96.00"), "{}", frame_summary(&growing));
    }

    #[test]
    fn frames_over_a_beat_of_the_screen_are_counted_for_each_beat() {
        // 8.3 ms is a beat of a 120 Hz screen, 16.7 ms of a 60 Hz one, 33.3 ms two of them: a frame is counted for every beat it is over.
        let times = [2.0, 8.0, 8.4, 16.6, 16.8, 33.0, 33.4, 90.0];
        assert_eq!(late_counts(&times), [("over_8", 6), ("over_16", 4), ("over_33", 2)]);
        assert_eq!(late_lines(&times), "over_8 6\nover_16 4\nover_33 2\n");
        assert_eq!(late_words(&times, " "), "over_8=6 over_16=4 over_33=2");
        assert_eq!(late_words(&[], "\t"), "over_8=0\tover_16=0\tover_33=0", "no frames, no late frames");
    }

    #[test]
    fn a_wait_names_a_report_a_time_and_the_text_with_its_spaces() {
        assert_eq!(
            parse_wait("describe 20000 [tab menu: 2 words after \"\"").unwrap(),
            Wait { kind: "describe".into(), limit: Duration::from_millis(20_000), text: "[tab menu: 2 words after \"\"".into() }
        );
        assert_eq!(parse_wait("  dump 5 x ").unwrap().text, "x");
        for (bad, says) in [
            ("", "not a report"),
            ("screen 100 x", "not a report"),
            ("dump", "number of milliseconds"),
            ("dump soon x", "number of milliseconds"),
            ("dump -5 x", "number of milliseconds"),
            ("dump 100", "no text"),
            ("dump 100   ", "no text"),
        ] {
            let why = parse_wait(bad).unwrap_err();
            assert!(why.contains(says), "{bad:?}: {why}");
        }
    }

    #[test]
    fn it_goes_on_the_moment_the_text_is_there_and_not_before_the_time_is_out() {
        let limit = Duration::from_secs(10);
        let at = |seen, secs| verdict(seen, "menu: List", Duration::from_secs(secs), limit);
        assert_eq!(at(Some("card: x\nmenu: List\n"), 0), Waited::Found);
        // What is there at the last moment counts: a report that came in just in time is not a failure.
        assert_eq!(at(Some("menu: List"), 10), Waited::Found);
        assert_eq!(at(Some("card: none"), 3), Waited::Keep);
        assert_eq!(at(None, 3), Waited::Keep, "a window that has nothing to say yet is waited for");
        assert_eq!(at(Some("card: none"), 10), Waited::Out);
        assert_eq!(at(None, 11), Waited::Out);
    }

    #[test]
    fn what_it_saw_is_said_when_it_gives_up_and_only_the_end_of_it() {
        let wait = parse_wait("dump 1500 chose option 2").unwrap();
        let screen: String = (1..=30).map(|n| format!("row {n}\n\n")).collect();
        let said = gave_up(&wait, &screen);
        assert!(said.contains("dump") && said.contains("1500 ms") && said.contains("\"chose option 2\""), "{said}");
        assert!(said.ends_with("row 30") && said.contains("row 19 | row 20") && !said.contains("row 18"), "{said}");
        assert!(gave_up(&wait, "").ends_with("(nothing)"));
        assert!(!said.contains('\n'), "one line");
    }

    #[cfg(feature = "offscreen")]
    #[test]
    fn a_strip_is_laid_over_the_light_backdrop_unless_a_colour_is_named() {
        assert_eq!(strip_backdrop(None), 0xd7dae0);
        assert_eq!(strip_backdrop(Some("0f1014")), 0x0f1014);
        assert_eq!(strip_backdrop(Some(" #0F1014 ")), 0x0f1014);
        assert_eq!(strip_backdrop(Some("dark")), 0xd7dae0, "a word that is no colour is the default, not black");
        assert_eq!(strip_backdrop(Some("")), 0xd7dae0);
    }

    #[test]
    fn a_drop_names_the_point_and_the_paths_and_comes_in_moves_on_and_is_let_go_there() {
        let (at, paths) = drop_request(r#"400 300.5 /a/x.txt "/b c/y.txt""#).unwrap();
        assert_eq!((f32::from(at.x), f32::from(at.y)), (400.0, 300.5));
        assert_eq!(paths, [std::path::PathBuf::from("/a/x.txt"), std::path::PathBuf::from("/b c/y.txt")], "a name in quotes keeps its blank");
        for bad in ["", "400", "400 300", "x 300 /a", "400 y /a"] {
            assert!(drop_request(bad).is_err(), "{bad:?} is no drop");
        }
        let events = drop_events(at, paths.clone());
        match &events {
            [FileDropEvent::Entered { position: came, paths: carried }, FileDropEvent::Pending { position: over }, FileDropEvent::Submit { position: let_go }] => {
                assert!(*came == at && *over == at && *let_go == at, "all three are at the point");
                assert_eq!(carried.paths(), paths.as_slice(), "the paths that come in are the paths that are let go");
            }
            other => panic!("a drop is three events, in that order: {other:?}"),
        }
    }

    #[test]
    fn tap_options_parse_first_mouse_and_modifiers() {
        assert!(!is_first_mouse("400 300"));
        assert!(is_first_mouse("400 300 first"));
        assert!(is_first_mouse("chat-send first cmd"));
        assert!(!is_first_mouse("first-item"));
        assert_eq!(numbers("400 300 first cmd"), vec![400.0, 300.0]);
        assert!(held_keys("400 300 first cmd").platform);
    }

    #[test]
    fn motion_steps_parse_tick_motionstrip_track_and_format_rows() {
        assert_eq!(parse_tick("50").unwrap(), 50);
        assert_eq!(parse_tick(" 0 ").unwrap(), 0);
        assert!(parse_tick("").is_err());
        assert!(parse_tick("-5").is_err());
        assert!(parse_tick("10 20").is_err());

        assert_eq!(
            parse_motionstrip("/tmp/m 0 40 80 120").unwrap(),
            ("/tmp/m".to_string(), vec![0, 40, 80, 120])
        );
        assert_eq!(
            parse_motionstrip("/tmp/m 50 50 100").unwrap(),
            ("/tmp/m".to_string(), vec![50, 50, 100])
        );
        assert!(parse_motionstrip("").is_err());
        assert!(parse_motionstrip("/tmp/m").is_err());
        assert!(parse_motionstrip("/tmp/m 100 50").is_err());

        assert_eq!(
            parse_track("/tmp/out.tsv chat-todos-drawer 0 50 100 150").unwrap(),
            ("/tmp/out.tsv".to_string(), "chat-todos-drawer".to_string(), vec![0, 50, 100, 150])
        );
        assert!(parse_track("/tmp/out.tsv chat-todos-drawer").is_err());
        assert!(parse_track("/tmp/out.tsv chat-todos-drawer 80 40").is_err());

        assert_eq!(
            format_track_row(50, Some((12.34, 56.78, 200.0, 48.5, 0.625, 0.0, -4.5))),
            "50\t12.3\t56.8\t200.0\t48.5\t0.625\t0.0\t-4.5"
        );
        assert_eq!(
            format_track_row(120, None),
            "120\t-\t-\t-\t-\t0.000\t0.0\t0.0"
        );
    }

    #[cfg(feature = "offscreen")]
    #[test]
    fn stitch_motionstrip_concatenates_frames_with_2px_separator() {
        assert!(stitch_motionstrip(&[]).is_none());
        let f0 = image::RgbaImage::from_pixel(4, 3, image::Rgba([0x10, 0x20, 0x30, 0xff]));
        let f1 = image::RgbaImage::from_pixel(4, 3, image::Rgba([0x40, 0x50, 0x60, 0xff]));
        let f2 = image::RgbaImage::from_pixel(4, 3, image::Rgba([0x70, 0x80, 0x90, 0xff]));
        let strip = stitch_motionstrip(&[f0, f1, f2]).expect("stitched");
        assert_eq!(strip.dimensions(), (3 * 4 + 2 * 2, 3));
        assert_eq!(*strip.get_pixel(0, 1), image::Rgba([0x10, 0x20, 0x30, 0xff]));
        assert_eq!(*strip.get_pixel(3, 1), image::Rgba([0x10, 0x20, 0x30, 0xff]));
        assert_eq!(*strip.get_pixel(4, 1), image::Rgba([0x2a, 0x2d, 0x36, 0xff]));
        assert_eq!(*strip.get_pixel(5, 1), image::Rgba([0x2a, 0x2d, 0x36, 0xff]));
        assert_eq!(*strip.get_pixel(6, 1), image::Rgba([0x40, 0x50, 0x60, 0xff]));
        assert_eq!(*strip.get_pixel(9, 1), image::Rgba([0x40, 0x50, 0x60, 0xff]));
        assert_eq!(*strip.get_pixel(10, 1), image::Rgba([0x2a, 0x2d, 0x36, 0xff]));
        assert_eq!(*strip.get_pixel(11, 1), image::Rgba([0x2a, 0x2d, 0x36, 0xff]));
        assert_eq!(*strip.get_pixel(12, 1), image::Rgba([0x70, 0x80, 0x90, 0xff]));
        assert_eq!(*strip.get_pixel(15, 1), image::Rgba([0x70, 0x80, 0x90, 0xff]));
    }

    #[test]
    fn scripted_clipboard_is_process_local_and_never_touches_another_instance() {
        let first = ScriptedClipboard::default();
        let second = ScriptedClipboard::default();

        assert!(first.read().is_none());
        first.write(gpui_kit::ClipboardItem::new_string("only in first".to_string()));
        second.write(gpui_kit::ClipboardItem::new_string("only in second".to_string()));

        assert_eq!(first.read().and_then(|item| item.text()).as_deref(), Some("only in first"));
        assert_eq!(second.read().and_then(|item| item.text()).as_deref(), Some("only in second"));
    }

    #[test]
    fn picture_save_wait_paces_fast_saves_to_the_floor() {
        assert_eq!(picture_save_wait(Duration::from_millis(38)), Some(Duration::from_millis(122)));
        assert_eq!(picture_save_wait(Duration::from_millis(160)), None);
        assert_eq!(picture_save_wait(Duration::from_millis(240)), None);
    }

    #[test]
    fn the_word_of_the_system_step_is_a_look_or_the_platforms_own_and_nothing_else() {
        assert_eq!(system_look_word("dark"), Some(Some(gpui_kit::WindowAppearance::Dark)));
        assert_eq!(system_look_word("light"), Some(Some(gpui_kit::WindowAppearance::Light)));
        assert_eq!(system_look_word("auto"), Some(None), "auto gives the platform's own answer back");
        for word in ["", "Dark", "dark ", "vibrant", "\u{1f319}"] {
            assert_eq!(system_look_word(word), None, "{word:?} is no word of the step");
        }
    }
}

#[cfg(test)]
mod waits_tests;

#[cfg(any(feature = "offscreen", test))]
mod thumb;
mod strict;
/// The window that a `controls` step is for, when it names one after the file: `agent` is the window that `Move to window` made, `main` the first window. None is every control that is known.
#[cfg(any(feature = "offscreen", test))]
fn controls_scope(rest: &str) -> Option<&str> {
    rest.split_whitespace().skip(1).find(|word| matches!(*word, "agent" | "main"))
}

#[cfg(test)]
mod controls_tests;
#[cfg(test)]
mod controls_scope_tests;
#[cfg(feature = "offscreen")]
mod waitctl;
#[cfg(feature = "offscreen")]
mod recall_file;
#[cfg(feature = "offscreen")]
mod wake_seed;
#[cfg(feature = "offscreen")]
mod share_stand_in;
mod waitfile;
mod windows_step;
#[cfg(test)]
mod idle_sleep_tests;
#[cfg(feature = "offscreen")]
mod why_not;
mod serve;
mod golden_run;
#[cfg(test)]
mod automation_step_tests;
mod picture;
#[cfg(any(feature = "offscreen", test))]
mod quads;
mod dpi;
#[cfg(test)]
mod win_steps_tests;
#[cfg(test)]
mod win_stand_in_tests;
#[cfg(test)]
mod win_pager_tests;
#[cfg(test)]
mod pc_keys_tests;
#[cfg(test)]
mod swipe_step_tests;
#[cfg(test)]
mod tap_tests;
#[cfg(test)]
mod save_prompt_tests;
#[cfg(test)]
mod route_tests;
#[cfg(all(test, feature = "offscreen"))]
mod hold_step_tests;
#[cfg(feature = "offscreen")]
mod bench_keys;
#[cfg(feature = "offscreen")]
mod text_count;
#[cfg(test)]
mod plain_platform_tests;
