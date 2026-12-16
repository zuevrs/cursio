//! Every ask for a frame has a row (fix104 g2). A window is drawn when something asks for it, and what asks at every refresh of the display
//! is a redraw of a whole view 60 or 120 times a second: the word that shimmered while an agent worked did, the skeleton of a loading
//! Thread did, and nobody had a list of what else does (g1 found them one at a time). This is the list: one row for each group of calls
//! of `request_animation_frame`, `with_max_fps`, `.repeat()` / `.repeat_synced()` (GPUI's animation that never ends) and `on_next_frame`
//! in the program, with the file, how many calls, what moves, WHEN it asks (only while something is on its way, for as long as the thing
//! is on the screen, or once for a change) and HOW OFTEN (at every refresh, by a timer at so many a second, once), and why that is right.
//!
//! The test reads the sources, as `look_rules` does, and fails for a call that has no row (a new one) and for a row that says more calls than
//! its file has (the table only gets shorter: a call that went takes its row's count with it). It holds rules over the rows, which are
//! the rule of g1 written down: what asks for as long as a thing is on the screen (a loop, `When::Seen`) asks by a TIMER and never at the rate
//! of the display, and at no more than `MOST_FOR_A_LOOP` a second; and a loop that is at the rate of the display is only one that is in
//! `LOOPS_AT_THE_DISPLAY_RATE`, which only gets shorter. What asks while something moves (a tween, a fade, a glide) asks at every refresh
//! on purpose: it ends by itself, and a motion that is drawn at 24 a second would be a step that the eye sees.
//!
//! What the patterns do not see, and why it needs no row: a one-shot `with_animation` (it ends by itself, and GPUI asks at every refresh only
//! while it runs), and a timer of `cx.spawn` that notifies once (the glyph field's rhythm, the Roll's wake: one notify for each wait, named by the
//! code beside it). A loop is only ever `.repeat()` or `.repeat_synced()`, and those the patterns see.
//!
//! `idle_frames_tests` measures the loops on a window of GPUI's test platform and holds them to those numbers.

use super::{Motion, shimmer::SHIMMER_FPS};
use std::collections::BTreeMap;

/// When a call asks for its frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum When {
    /// Only while something is on its way (a tween, a fade, a glide, a flash, a wait that has an end): the asking ends by itself, in at most a
    /// few hundred milliseconds, and nothing asks while the thing is at rest.
    Moving,
    /// For as long as the thing is on the screen, with nothing on its way (a loop): the dot that breathes, the word that shimmers. It ends when
    /// the thing leaves the screen, and no sooner.
    Seen,
    /// Once, when something changed, and again only when it changes again.
    Change,
}

/// How often a call asks while it asks.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Rate {
    /// At every refresh of the display: 60 a second on a display of 60 hertz, 120 on one of 120.
    Refresh,
    /// By a timer (`with_max_fps`) at this many a second, whatever the display does.
    Timer(f32),
    /// One frame.
    Once,
}

/// A group of calls: where, how many, what moves, when it asks, how often, and why that is right.
struct Row {
    file: &'static str,
    calls: usize,
    what: &'static str,
    when: When,
    rate: Rate,
    reason: &'static str,
}

/// What a loop (`When::Seen`) may ask for at the most: the pace of film is 24; far under a display's 60.
const MOST_FOR_A_LOOP: f32 = 30.0;

/// The files whose loops are at the rate of the display (60 or 120 a second where the display has them): the table only gets shorter. None is in it now: the
/// cells of the effort slider, the last one, wait by a timer and are drawn at 30 a second at the most.
const LOOPS_AT_THE_DISPLAY_RATE: &[&str] = &[];

/// The patterns that ask for a frame, as they are written in code.
const PATTERNS: &[&str] = &["request_animation_frame(", ".with_max_fps(", ".repeat()", ".repeat_synced()", ".on_next_frame("];

/// The rows: one for each group of calls that asks for the same thing in the same way. The three marks of a row are WHEN it asks (`Moving`: only
/// while something is on its way; `Seen`: for as long as it is on the screen; `Change`: once for a change), HOW OFTEN (`Refresh`: at every
/// refresh of the display; `Timer`: by a timer at so many a second; `Once`) and why.
const ROWS: &[Row] = &[
    // The loops: they ask for as long as they are seen, and they are all by a timer.
    Row {
        file: "src/widgets.rs",
        calls: 2,
        what: "the pulse: a dot that breathes and a spinner that turns while something goes on",
        when: When::Seen,
        rate: Rate::Timer(Motion::PULSE_FPS),
        reason: "a breath is slow, and the pace of film shows no step in it; GPUI's `repeat` alone would redraw the view at every refresh",
    },
    // His A1065a (b3316): the sign of work (`work_motion::mark`), three dots that light one after the other, which is the one mark that tells work in every place of the window (his A1395).
    Row {
        file: "src/work_motion.rs",
        calls: 2,
        what: "the sign of three dots that light one after the other over an agent that is at work, a turn in 1.2 s",
        when: When::Seen,
        rate: Rate::Timer(Motion::PULSE_FPS),
        reason: "the light goes along three dots and the clearness of each dot changes in every frame of a 1.2 s turn, so the 12 a second of the grid would show it in steps and 24 does not; it asks \
                 only while the sign is drawn where it moves (`work_motion::moves_for`), where motion is wanted (`widgets::moves`) and the clock is not stepped by hand, and by a timer, never at the refresh of the display; \
                 the rail draws its own sign at the beats of its one timer instead and asks nothing here",
    },
    Row {
        file: "src/widgets/shimmer.rs",
        calls: 2,
        what: "the word that shimmers while an agent works (it takes the one `pace`; the bars of a loading Thread took it too, until the page had a spinner)",
        when: When::Seen,
        rate: Rate::Timer(SHIMMER_FPS),
        reason: "g1: the band moves over 900 ms of a 1 s cycle and 24 a second is a step of about a point; it was at every refresh before",
    },
    Row {
        file: "src/workspace/empty_window.rs",
        calls: 2,
        what: "the ripples of the ring in a window with no tab",
        when: When::Seen,
        rate: Rate::Timer(Motion::PULSE_FPS),
        reason: "g2: a ripple goes 28 points in 3 s, so 24 a second is under half a point a step; it was at every refresh of the display",
    },
    Row {
        file: "src/chat_ui/effort_card/rhythm.rs",
        calls: 1,
        what: "the cells of the effort slider at every level that is on (the one stop that turns thinking off has none and asks for nothing)",
        when: When::Seen,
        rate: Rate::Timer(30.0),
        reason: "a timer sleeps the wait (`rhythm::gap_at`: a whole number of refreshes of 60 hertz, two at the least, so 30 a second at the top level and 12 at the lowest that is on, less on \
                 the battery) and one frame of the window, asked for ten milliseconds before the wait ends, lands the draw on a refresh; one chain at a time, and only while the menu is open, \
                 the handle is at a level that is on, motion is wanted and the window is in front. The short moves of a choice (the handle's glide, the name coming out of its blur, \
                 the press settling) go through the same call at every refresh for half a second at most",
    },
    // What asks while something moves: at every refresh, and it ends by itself.
    Row {
        file: "src/widgets.rs",
        calls: 1,
        what: "`eased`: an element that fades or glides in once (the empty window's card, a wash over a row, the chip of the keys after a prefix, the page of a wait for a session as it arrives, the card that takes the front of a tab's stack)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "one tween of a few hundred milliseconds (the chip's is `CHIP_IN`); the frame is not asked for after `done` reaches 1, nor where the clock is stepped by hand, \
                 and each caller asks `widgets::moves()` first, so where motion is not wanted the thing is whole in its first frame",
    },
    Row {
        file: "src/widgets.rs",
        calls: 2,
        what: "a tooltip: the wait for its delay, and its fade in",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "the wait has an end (the tip's delay) and the fade is `TIP_IN` long; a tip that is shown and still asks nothing",
    },
    // A tip that comes into sight (`Tip::comes_into_sight`) draws the window once more, so that a layer that gives way to a tip in sight is asked again with the tip in it.
    Row {
        file: "src/widgets.rs",
        calls: 1,
        what: "a tooltip that comes into sight: one more frame, for the layers that give way to a tip in sight",
        when: When::Change,
        rate: Rate::Once,
        reason: "`note_in_sight` is true the first time a tip is drawn and false at every frame after it, so a tip that stands asks nothing",
    },
    // The panel of files that fills the window glides between its card and the room it fills (`render_files_fill`).
    Row {
        file: "src/workspace/files_fill.rs",
        calls: 1,
        what: "the panel of files on its way between its card and the room it fills: the next frame until it is at its box",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "the glide is a short spring that ends by itself, and nothing asks while the panel stands in either place; where motion is not wanted, or a script steps the clock, the panel is at its end at once and nothing asks",
    },
    Row {
        file: "src/widgets/tip_travel.rs",
        calls: 1,
        what: "a tooltip that follows another: the one card glides along the bar to the next control and takes the size of what it says there",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "one spring of about a third of a second (`springs::SOFT`), asked for from the card's first frame until it is at rest; a card at rest, one that came cold, \
                 a run under reduced motion and a stepped clock ask nothing",
    },
    Row {
        file: "src/controls/segment_glide.rs",
        calls: 1,
        what: "the raised fill of a row of choices (`segmented`) slides from the choice that was chosen to the one that is chosen now, in width and place together",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "one spring of about a third of a second (`springs::SOFT`), asked for from the frame in which another choice is chosen until the fill is on it; a row at rest, \
                 a run under reduced motion, a scripted run and a stepped clock ask nothing",
    },
    Row {
        file: "src/controls/hover_fade.rs",
        calls: 1,
        what: "the fill of a row, a choice or a popover's row comes up when the pointer arrives on it and goes down when the pointer leaves it (`fade_hover`)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "one spring that looks done in about a tenth of a second and is at rest in about a sixth (`springs::FADE`), asked for from the frame in which the pointer comes or goes until \
                 the fill is whole or clear; a row with the pointer at rest on it or away from it, a run under reduced motion, a scripted run and a stepped clock ask nothing, and where motion \
                 is not wanted the row has the plain hover style and no such child at all",
    },
    // New with the fade of a button, a chip or a tab that is read at the motion clock (b3826): it was GPUI's animation, which ran by the wall's clock and began again from the first frame when the pointer turned.
    Row {
        file: "src/controls.rs",
        calls: 1,
        what: "the fill of a button, a chip or a tab comes up when the pointer arrives on it and goes down when the pointer leaves it (`lit_on`, `lit_pressed_on`: the one helper `fading_wash`)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "one fade of `FADE_HOVER` (a tenth of a second), asked for from the frame in which the pointer comes or goes until the fade is over, and read at the motion clock for each frame so that a fade the \
                 pointer turns goes on from the colour it had; an element with the pointer at rest on it or away from it, a drag, a run under reduced motion, a scripted run and a stepped clock ask nothing, and \
                 where motion is not wanted the element has the plain hover style and no such child at all",
    },
    Row {
        file: "src/rail_ui.rs",
        calls: 1,
        what: "the lit square of the rail goes from the tile whose card was open to the one whose card is open now",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "one spring of about a quarter of a second (`springs::SETTLE`); `Glide::wants_frame` is false once the square is at rest, under reduced motion and where the \
                 clock is stepped by hand, so a pill at rest asks nothing",
    },
    // New with the card that goes from one agent's tile to the next as one card (his A899f, `rail::hand_over`): the two fades of its words, one call for each.
    Row {
        file: "src/rail_ui.rs",
        calls: 2,
        what: "the words of the rail's card fade out and the next agent's fade in when the card goes from one tile to another",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "two fades of half of `Motion::FAST` each (`hand_over::OUT`, `hand_over::IN`), asked for from the first frame of the hand-over until it is done; a card that stands, one that \
                 came cold, a run under reduced motion, a scripted run and a window that the system does not move ask nothing (`hand_over_to` needs `moves()`)",
    },
    Row {
        file: "src/element.rs",
        calls: 1,
        what: "the flash of the cells that were just copied",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "the flash fades in a fraction of a second; `left` is 0 after that and nothing asks while the selection only stays",
    },
    Row {
        file: "src/element.rs",
        calls: 1,
        what: "the letters that stand ahead of the host on a pane of another computer (`echo_ahead`, build82)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "they stand only until the host prints them: `echo_ahead` takes them back after twice the round trip (0.5 to 3 s) and the frame after is the host's own, so a pane that shows none asks nothing",
    },
    Row {
        file: "src/element.rs",
        calls: 1,
        what: "a pane whose size is being dragged: the lines that are paid back to their rows, a width that is held for a later frame and the dissolve of a re-wrap (`resize_glide`)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`Glide::active` is true for a drag that may go on (60 ms after the size last changed), for an offset that is not yet nothing, for a width held back (at most 140 ms) and for a dissolve (110 ms), \
                 so the asking ends by itself within about a third of a second after the last change of size; a pane at rest asks nothing, and under reduced motion, in a scripted run and with the three \
                 settings off none of it starts (`widgets::moves()`)",
    },
    Row {
        file: "src/view.rs",
        calls: 1,
        what: "the glide of a pane's scroll by the pixel (`smooth`, build82)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "the glide has an end: `smooth.active()` is false once the offset has come to rest (and at once for reduced motion, the alternate screen and a pane with a fold), and a pane at rest asks nothing",
    },
    Row {
        file: "src/chat_ui/glide.rs",
        calls: 1,
        what: "the end of the Thread glides while the reader follows it",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "asks while `height.see` says the move is not over; at rest it says it is, and a stepped clock asks for nothing",
    },
    // Added with the quiet line of tips under the field of the empty Thread (b3395): one call, in the line's own draw, and it asks only while the change from one tip to the next is on its way.
    Row {
        file: "src/chat_ui/tips.rs",
        calls: 1,
        what: "the quiet line of tips under the field of the empty Thread fades from one tip to the next (`tips::beat`)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "asks only while `shown` is under one, which is the fade of a change and ends by itself; between two changes the line is at rest and asks for nothing, a Thread with the setting off or with no room for the line does not draw it, and a stepped clock asks for nothing",
    },
    // Added with the glide of a mouse wheel (build308, F01): one call, in the frame of the list, and it asks only while a move of a notch is on its way. The same call asks for the half second in which a press
    // on a row holds the list where it is (b4816, `MessageScrollerState::press`).
    Row {
        file: "src/chat_ui/scroller.rs",
        calls: 1,
        what: "the rows glide to where a turn of a mouse wheel takes them (`scroller/wheel.rs`), and the list is held where it is for the half second after a press on a row (`MessageScrollerState::press`)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`MessageScrollerState::wheel_frame` says the move goes on only until its spring has settled, about 150 ms after the last notch, and `keep_held` says the hold goes on only until `SETTLE` after the press (a hand that moves the list ends it); none begins where motion is not wanted, and a stepped clock asks for nothing",
    },
    // Added with the settling of the rows when the pane's width changes (build310, F08): one call, in the frame of the row's box, and it asks only while a box is on its way.
    Row {
        file: "src/chat_ui/scroller/reflow.rs",
        calls: 1,
        what: "the rows settle to their new heights when the width of the pane changes (`scroller/reflow.rs`)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`Reflow::see` says yes while a box is on its way to the height of its row (a tenth of a second, a little more where it is more than a line) and once for a change of more than a screenful that is to be drawn whole; it says no at rest, none begins where motion is not wanted or the window is not in front, and a stepped clock asks for nothing",
    },
    // Added with the model list that opens at the model in use (b2259): one call, in the list's own draw, and it asks only while the list waits to be laid out.
    Row {
        file: "src/chat_ui/model_menu/tabs_view.rs",
        calls: 1,
        what: "the list of a model menu waits for its own layout, to be scrolled to the model in use (`AgentTabs::to_in_use`)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`to_in_use` counts down from `DRAWS_TO_IN_USE` (12) at each draw that finds the list not laid out, and is zero once the list is scrolled, once words are typed, and for a list that has no model in use; a menu at rest asks nothing",
    },
    Row {
        file: "src/chat_ui/history_rail.rs",
        calls: 2,
        what: "the wash over the row that a press on the history rail went to, and the ticks' glide to their lengths under the pointer",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`FLASH` (700 ms) after the press; `wash` clears the flash and asks nothing when `done` reaches 1 or motion is not wanted. The glide is 100 ms (`design::motion::FOLLOW`): `Growth::at` says it is on its way only until then, and with no motion or in a stepped run it snaps and asks nothing",
    },
    // His word of 2026-11-17 (A949h): the row of the corner creature's going out (b2019, F06) is gone with the creature, and its one call with it.
    Row {
        file: "src/chat_ui/motion.rs",
        calls: 1,
        what: "a line that rolls to its next words",
        when: When::Moving,
        rate: Rate::Refresh,
        // Mended to the new fact (`build120_thread_calm`, t1): the second call was the stage of the body of a thought that folds when it ends, and a
        // thought does not fold any more.
        reason: "`Frame::Rolling` is false at rest; a roll ends in `Tempo::ROLL`",
    },
    Row {
        file: "src/chat_ui/newroom/slide.rs",
        calls: 1,
        what: "the card of a new Thread slides to where the field is",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`state.moving()` is true only while the card is on its way to its place and false when it stands there",
    },
    // A NEW row (b3409): the sheet of a picture glides to a zoom that a button or a key set.
    Row {
        file: "src/chat_ui/picture_viewer.rs",
        calls: 1,
        what: "the glide of the picture to the zoom that a button or a key set, in 150 ms (b3409)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`render` asks only while `glide` is set: it is let go of when its time has come to 1, and it is never set with reduced motion, in a still picture or in a run that shows no motion (`widgets::moves`), and a stepped clock asks nothing, so a sheet at rest asks nothing",
    },
    Row {
        file: "src/chat_ui/prompt_walk.rs",
        calls: 1,
        what: "the glide of the Thread to the message that a key between a person's messages went to (build234)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`glide_walk` asks only while `walk.glide` is set: it is cleared when the time has come to 1, and with reduced motion or a stepped clock it is never set or asks for nothing, so a Thread at rest asks nothing",
    },
    Row {
        file: "src/chat_ui/render.rs",
        calls: 1,
        what: "the live line comes, changes its words or moves its room",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`laid.frames` is true for 300 ms of a coming or a change and while the room moves; the line itself stands without a frame",
    },
    // A NEW row (b2019, F05): a saved Thread whose session has just loaded comes in over 150 ms, the whole list at once.
    Row {
        file: "src/chat_ui/render.rs",
        calls: 1,
        what: "the list of a saved Thread that has just loaded fades in over 150 ms",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`ListFade::is_going` is true only for the 150 ms after the wait ends; at rest, in a still picture, with reduced motion or with a stepped clock it asks nothing, and a list that was in sight never begins one",
    },
    Row {
        file: "src/chat_ui/rest.rs",
        calls: 2,
        what: "the room that gives up the height of a bar that came over the field, and the room that the end of a turn keeps until the work of the turn has folded",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`room.owing(now)` and `keep_through_fold` are false when the room owes nothing to a bar and no turn has ended a moment ago with work to fold (`fold_time`); none asks while the clock is stepped by hand",
    },
    Row {
        file: "src/chat_ui/rows.rs",
        calls: 1,
        what: "a body that shrinks: one more frame when its own height is not the one that was kept",
        when: When::Change,
        rate: Rate::Once,
        reason: "`remember` is true once for a change of the height and false at the frame after, so a body that stands asks nothing",
    },
    Row {
        file: "src/chat_ui/side/card.rs",
        calls: 1,
        what: "the live line of the Ask on the side card comes, changes its words or moves its room (build245: the Thread's own working line, under the question, until the answer's first word)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`laid.frames` is true for 300 ms of a coming or a change and while the room moves, as in the Thread's own line (`render.rs`); the line itself stands without a frame, and a stepped clock asks nothing",
    },
    Row {
        file: "src/chat_ui/slots/row.rs",
        calls: 1,
        what: "the bar of the field: one more frame when what it measured (the widths of its chips, its text and its room) is not what the last frame measured, because the card decides its shape from the last frame's numbers",
        when: When::Change,
        rate: Rate::Once,
        reason: "`remember` is true once for a change of what is measured and false at the frame after, so a bar that stands asks nothing",
    },
    // Added with the bar over the selected words of the field (b3278): one call, in the frame that places the bar, and it asks only while what it measured is not what the frame before measured.
    Row {
        file: "src/chat_ui/view_format.rs",
        calls: 1,
        what: "the bar over the selected words of the field: one more frame where the place that the field gives for the words is not the one that the frame before gave, because the field says it by its last layout and a command or an undo leaves the bar one frame behind",
        when: When::Change,
        rate: Rate::Once,
        reason: "`format_wanted` asks only while the words of the field, or the place measured for the same selection, differ from what the frame before measured, and the frame after finds the same and asks nothing; a field that stands, or a bar that is not there, asks nothing",
    },
    Row {
        file: "src/frame_watch.rs",
        calls: 1,
        what: "a probe frame: the window asks whether the display link still draws it, after a wake, a display change or a change to visible (b945), and once more after a nudge",
        when: When::Change,
        rate: Rate::Once,
        reason: "one callback for each cause that may have left the link stopped, a few times a day at the most; it asks nothing while the window draws or stands still, there is no loop, and a scripted run has no watch",
    },
    // b5188: the folders that stick at the top of the Files tree are worked out from where the list stood before the frame, and a list can scroll itself while it is laid out.
    Row {
        file: "src/files_list.rs",
        calls: 1,
        what: "the Files tree: one more frame where the list scrolled itself as it was laid out (a row asked for with `scroll_to_item`, the first measure of the window), because the folders that stick were worked out for the place it had before",
        when: When::Change,
        rate: Rate::Once,
        reason: "`reading` says where the list stood and how tall it was when the folders were worked out, and the frame after finds the same and asks nothing; a list that stands, or is scrolled by the wheel or the bar (which draw a frame of their own), asks nothing",
    },
    // b3659: the commands of a key that runs several go out two frames apart (`keymap::run_commands::send`).
    Row {
        file: "src/keymap/run_commands.rs",
        calls: 2,
        what: "a key that runs several commands: before each command but the first, one frame to draw what the command before it changed (a tab put in front, a pane just split off) and one more to find it drawn",
        when: When::Change,
        rate: Rate::Once,
        reason: "the two calls, one inside the other, make the two frames, and only while a command of the entry is still to go: the last command asks for nothing, an entry of one command and a press that runs nothing ask nothing, and there is no loop",
    },
    // b3790: the next command waits for the pane that has the keyboard to be ready (`keymap::run_commands::go_on`), not for a count of frames.
    Row {
        file: "src/keymap/run_commands.rs",
        calls: 1,
        what: "a key that runs several commands, while the pane that has the keyboard is not up (a pane that was just made is told its size, and its program is asked for, some frames after the command that made it): one more frame, and the same asked of it again",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "it asks only while a command of the entry is still to go and the pane says that it is not ready, a frame at a time and at the most `WAIT_FRAMES` of them (some five seconds): a pane that is up asks nothing, it ends by itself, and there is no loop",
    },
    // A NEW row (b3308, his A1065a-b): the launch reveal, the film that the first window of a run plays over itself as it opens.
    Row {
        file: "src/launch_reveal.rs",
        calls: 1,
        what: "the launch reveal: the creature of the icon drops in, settles, blinks, draws back and opens until the window shows through it",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`step` gives no moment once the film's own clock has run its length (about 1.6 s, 0.6 s with reduced motion) or a click has ended it, and the frame is not asked for after that; \
                 it plays once for a run, in the first window only, and `wanted` keeps it out of a test, a scripted run and a stepped clock, so a window at rest asks nothing",
    },
    Row {
        file: "src/quick_entry_ui.rs",
        calls: 1,
        what: "the list of the quick-entry bar that was just opened: one more frame, because a box that is asked to scroll before its first frame drops the ask, so the lit row is brought into sight at the second frame",
        when: When::Change,
        rate: Rate::Once,
        reason: "`list_drawn` is set at the end of the same frame, so the frame after finds the list drawn, scrolls it and asks nothing; a list that stands, or a bar with no list, asks nothing",
    },
    Row {
        file: "src/workspace/browser_view/pane.rs",
        calls: 1,
        what: "the arrows of a Browser head fade in or out (0.12 s) while the pointer comes onto the head or leaves it",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`ArrowsFade::going` is false once the fade is over, so a head at rest asks nothing; where motion is not wanted the arrows are at the end of their move in the frame, and a stepped clock asks nothing",
    },
    // Added with the list of headings beside a long Markdown page (b3389): one call, in the frame that draws a page whose height has not been measured yet.
    Row {
        file: "src/workspace/card/preview.rs",
        calls: 1,
        what: "a Markdown page with headings that is drawn before it has a height: one more frame, because the list of its headings is asked of the height that the page was given, and the first frame has none",
        when: When::Change,
        rate: Rate::Once,
        reason: "a state kept for the page says that the frame was asked and is let go once the page has a height, so the frame after finds the height and asks nothing; a page that is never given one asks once, and a page of fewer than three headings, or in a card too narrow for a list, asks nothing",
    },
    // Added with the bar along the changed lines of a file in the viewer: one call, while the bars that are new come in.
    Row {
        file: "src/workspace/card/preview/changed.rs",
        calls: 1,
        what: "the bars along the lines of a file in the viewer that changed since the last commit come in over half a second, from the moment that git has said they are there",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`Bars::keep_coming` asks only while the shade of the new bars is under 1, which is for half a second after an answer that has bars that were not there before; a file at rest asks nothing, where motion is not wanted the shade is 1 in the first frame, and a stepped clock asks nothing",
    },
    Row {
        file: "src/workspace/browser_view/loading_bar.rs",
        calls: 2,
        what: "the line along the foot of a Browser's address, whose lit part crosses it in two seconds, again and again, while a page loads",
        when: When::Seen,
        rate: Rate::Timer(Motion::PULSE_FPS),
        reason: "b3420: the part crosses a line as wide as the address in two seconds, so 24 a second is a step of a few points; it asks only while the line is drawn (a page is loading), where motion is wanted \
                 (`widgets::moves`) and the clock is not stepped by hand, and a page at rest has no line",
    },
    Row {
        file: "src/workspace/chrome_pill.rs",
        calls: 1,
        what: "the pill over the top left corner (design40) comes in or goes out while the pointer reaches the strip or leaves it: a glide of a few tenths of a second (the title row of a shown list is never hidden any more, his A1283i)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "the glide is dropped at the frame that finds it over (`glide.over(now)`), so a pill that is up or away asks nothing; where motion is not wanted there is no glide, and a stepped clock asks nothing",
    },
    Row {
        file: "src/workspace/drop_preview.rs",
        calls: 1,
        what: "the box over the panes that says where a carried pane would land: it glides, fades in, and a body dims",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`drop_look.moving(now)` is false when the box stands and when nothing is carried, and it is not asked for with a stepped clock",
    },
    Row {
        file: "src/workspace/overview.rs",
        calls: 2,
        what: "a card of the Board that has just come in fades in where it stands",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`inbox.moving` is false when the cards stand and at the first opening, which draws every card whole (MENDED to the new fact, `fix303`: the Grid is gone, the Board alone asks)",
    },
    Row {
        file: "src/workspace/pane_fade.rs",
        calls: 1,
        what: "a pane that is not in front fades, or comes back, when the keyboard moves (about 0.2 s)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`fades.moving()` is false when every pane stands at its level, and where motion is not wanted a fade is one step that asks for nothing; with the setting at `none` nothing is looked at",
    },
    Row {
        file: "src/workspace/pane_ring.rs",
        calls: 1,
        what: "the ring of a pane whose agent finished out of sight (it comes, holds and goes)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`animating` is false when no ring is on its way, and a ring that holds still asks nothing; not with a stepped clock",
    },
    // MENDED to the new fact (`design44_park_calm`): the pocket that rose and swelled is a slot along the foot that lights and goes out, and the row of parked chips
    // glides one lane up or down to make room for it (or for the strip of the floats): the two calls, one for each, both over `glide::POCKET` and no longer.
    Row {
        file: "src/workspace/park/pile.rs",
        calls: 2,
        what: "the slot along the foot of the panes that lights and goes out while a pane is carried, and the row of parked chips that glides a lane to make room for it",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "only for `glide::POCKET` after the slot changed or the row's place did (`Memory::top_at` says whether a glide is on); a slot and a row that stand ask nothing, and not with a stepped clock",
    },
    Row {
        file: "src/workspace/sidebar_hide.rs",
        calls: 1,
        what: "the drawer of a hidden tab list slides out and back (the shared motion time) when the pointer reaches the left edge or leaves it, or a key or the list button asks (`tabs_hide = auto`, `never` to begin with)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "only while the drawer's glide is on its way and motion is wanted, never with a stepped clock; a drawer that stands up or down asks nothing, and with `tabs_hide = never` none of it runs",
    },
    // A NEW row (his A1039f), MENDED to the strip's own motion: the strip of the horizontal tabs that hides fades in and out over 120 ms (`design::motion::STRIP`) with a slide of eight points toward its own edge, at either edge.
    Row {
        file: "src/workspace/strip_hide.rs",
        calls: 1,
        what: "the hidden strip of the horizontal tabs fades and slides eight points (120 ms, ease-out coming and ease-in going) when the pointer reaches its row or goes past the margin, or a key asks (`tabs_hide = auto`, the strip along the top or at the foot)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "only while the strip's fade is on its way and motion is wanted, never with a stepped clock; a strip that stands up or down asks nothing, and with `tabs_hide = never` none of it runs",
    },
    // A NEW row (`build289_vertical_list_glide`): the fill of the tab in front of the vertical list is one plate that glides to the row picked, on the rail's spring.
    Row {
        file: "src/workspace/sidebar.rs",
        calls: 2,
        what: "the plate under the tab in front of the vertical list glides to the row of the tab picked (the rail's spring, at rest in about a quarter of a second), and the rows of a heading that is folded or unfolded glide away or back, and a row that gains or loses a line glides open or shut (b3336, one spring in about a quarter of a second and fades of 0.3 s at the longest), the list asking once for both",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`Plate::wants_frame` is false when the plate has come to its row, `shares` (`list_motion.rs`) is empty when no fold is on its way and `MorphMemory::wants_frame` (`row_morph.rs`) is false when no row is between its forms, with a stepped clock and where motion is not wanted; a list that stands asks nothing",
    },
    // A NEW row (b3313), added where the pack met the whole suite (its own gate did not run this lint): the pill of the tab in front of the horizontal strip is one plate that glides to the chip picked.
    Row {
        file: "src/workspace/strip_moves.rs",
        calls: 1,
        what: "the plate under the tab in front of the horizontal strip glides to the chip of the tab picked (the list's spring, at rest in about a quarter of a second)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`Plate::wants_frame` is false when the plate has come to its chip, with a stepped clock and where motion is not wanted; a strip that stands asks nothing",
    },
    Row {
        file: "src/workspace/foot_filter.rs",
        calls: 1,
        what: "the filter pill in the foot of the vertical list widens as it takes the keyboard or has words, and narrows as it lets them go",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "asked only while `foot_pill.wants_frame` says that the pill is on its way, which it is not at rest, with a stepped clock or where motion is not wanted; a pill that stands asks nothing",
    },
    // A NEW row (b3346): the hole that a carried tab leaves in the vertical list glides to the place a drop would put the tab, and the rows give way as it goes.
    Row {
        file: "src/workspace/sidebar.rs",
        calls: 1,
        what: "the hole of a carried tab in the vertical list moves from one place to the next over about a third of a second, and the rows beside it give way",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`Holes::sliding` is true only while the hole is on its way and motion is wanted (`ListGap::sliding`), never with a stepped clock; a carry that has come to rest, or no carry, asks nothing",
    },
    // A NEW row (b4260): the rows that come into the vertical list fade in together, on the one start of the change that brought them.
    Row {
        file: "src/workspace/sidebar.rs",
        calls: 1,
        what: "the rows that came into the vertical list (a tab opened, or several at once) fade in over 220 ms, every row of one change on the one start of that change",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`Arrivals::running` is true only while the newest change is inside its fade and motion is wanted, never with a stepped clock; a list whose rows have all come in asks nothing",
    },
    Row {
        file: "src/workspace/split_motion.rs",
        calls: 1,
        what: "a new pane comes in and the panes beside it glide on a spring, and a closed pane goes out while its neighbours glide into its room (about half a second)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`asks_for_frame` is false when no box is on its way and with a stepped clock; a window with panes that stand asks nothing",
    },
    Row {
        file: "src/workspace/tab_bounce.rs",
        calls: 1,
        what: "the icon of a tab behind hops (3 points, a beat of 0.7 s) when its agent ends its turn or asks, and again every 3 s while it asks (`tab_bounce`, off to begin with)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`busy` is false when no beat is on its way and a beat is over in 0.7 s: between two beats nothing asks for a frame and one timer (`cx.spawn`, a notify for each wait) wakes the window for the next; \
                 with the switch off, a stepped clock or no motion wanted no beat begins, so nothing asks",
    },
    // A NEW row (b3345): the tab, or the card of a row, that is carried down the list leans with the pointer's speed and swings back to level.
    Row {
        file: "src/tabs/lean.rs",
        calls: 1,
        what: "the pill that follows the pointer while a tab is carried down the list, and the card of a row carried to a pane, lean with the pointer's speed and swing back to level (a spring, at rest in about half a second)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`Swing::wants_frame` is false when the pointer is read as at rest and the angle has come to where it goes, with a stepped clock and where motion is not wanted; a pill that is carried and not moved asks nothing",
    },
    // A NEW row (b2341): the chip or the pill of a tab that is carried far from its row grows into the picture of the window it would become. Mended to the new fact (b4148): the morph is 0.1 s on a
    // smoothstep, as Rex's preview is, and it runs back where the pointer comes back, so it asks while it is on its way in either direction (it was 0.18667 s, forward only).
    Row {
        file: "src/tabs/tear.rs",
        calls: 1,
        what: "the chip of a tab on the strip, or its pill in the list, carried far from its row grows into the card of the window it would become, and shrinks back where the pointer comes back (0.1 s each way, a smoothstep)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`Torn::grown` asks only while the picture is on its way, 0.1 s after the tab got far enough or came back, and never with a stepped clock or where motion is not wanted (the picture is whole or gone at once); a tab that is carried near its row, or not carried, asks nothing",
    },
    // The sample under the Cursor rows of the Terminal page (b3458): a cursor on a few commands that plays a named look of the trail. Mended to the new fact: the sample is at the head of
    // the page, under its tabs, and its file is `terminal_sample.rs`; the one call is the same. Its blink is a timer of a task that notifies once for each wait, which no pattern here sees.
    Row {
        file: "src/settings_ui/terminal_sample.rs",
        calls: 1,
        what: "the trail of the cursor in the sample under the tabs of the Terminal page, for the life of the look that is chosen",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "a look lives 160 to 500 ms and `Demo::running` is none after that, so no frame is asked for again and a page at rest asks for nothing; where motion is not wanted nothing is drawn and nothing asks",
        },
    Row {
        file: "src/workspace/strip_landing.rs",
        calls: 1,
        what: "the plate of a pane's card comes down into the place of its new tab on the strip (0.3 s: 0.2 s down, 0.1 s to fill)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`landing_frame` asks only while a landing is on its way (it waits at most 0.4 s for the strip to say where the chip stands), never with a stepped clock or where motion is not wanted; a window with no landing asks nothing",
    },
    // A NEW row (b5227): a pane that comes out of its tile, folds into its chip or opens out of it is one card on its way, and takes the place of the chip's own short arrival.
    Row {
        file: "src/workspace/float/morph.rs",
        calls: 1,
        what: "the card of a pane that is popped out of its tile, put away into its chip or brought back from it moves from the one box to the other (0.4 s, one curve, the corner and the shadow of each end by the way)",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`float_morphs` asks only while a card is on its way, 0.4 s after the pane changed its place, and never with a stepped clock or where motion is not wanted (the pane is where it goes at once); a tab whose panes stand asks nothing",
    },
    // A NEW row (b3321, added where the pack met the whole suite: its own lane step does not run this lint): the tab that a carried pane rests on blinks twice before it opens.
    Row {
        file: "src/workspace/spring_load.rs",
        calls: 1,
        what: "the tab that a carried pane has rested on for a third of a second blinks twice (about 0.3 s) and then comes in front",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`Spring::blinking` is true only from the start of the blink until the pane leaves the tab, is let go or the tab opens, and the call is not made with a stepped clock or where motion is not wanted; a pane that is not carried, or has not rested, asks nothing",
    },
    // A NEW row (b3334, the same): a burst of changes of a tab's title is held back and the first real title of a tab fades in.
    Row {
        file: "src/workspace/title_hold.rs",
        calls: 1,
        what: "a title of a tab that changes in a burst waits (a burst is never held over eight tenths of a second) and the first real title of a tab fades in over a third of a second",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`Holds::busy` is true only while a title waits or the first real one is still coming in, and both end by themselves in under a second; tabs whose titles stand ask nothing",
    },
    // A NEW row (b3478, stacked): the strip of colour schemes on the Appearance page counts its pockets again and glides.
    Row { file: "src/settings_ui/theme_carousel.rs", calls: 2,
          what: "the strip of looks on the Appearance page: one more frame when the width of its window is not the one its pockets were counted by, and a frame at a time while a glide to another page is under way",
          when: When::Moving, rate: Rate::Refresh,
          reason: "the first call is made once for each change of the width of the strip's window and counts the pockets again, and the second only while a glide is under way (it ends with `under_way.over`, in under half a second); a strip at rest, or on a page that is not shown, asks nothing", },
    // A NEW row (b5189): a folder of the Files tree that opens or shuts takes 200 ms, and its rows are made again at every frame of it.
    Row {
        file: "src/workspace/files_view.rs",
        calls: 1,
        what: "a folder of the Files tree opening or shutting: its rows come in or go out over 200 ms",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`FilesPanel::moving` is some only from the click on the folder until the end of its 200 ms (`Unfold::ended`), and the call is not made with a stepped clock; `Unfold` is only begun where motion is wanted, so a scripted run, Reduce motion and a tree at rest ask nothing",
    },
    // A NEW row (the controls that wait): the arrow and the plus of a project's heading and the fill button of the Files panel's head fade in and out as the pointer or the keyboard comes and goes.
    Row {
        file: "src/workspace/quiet.rs",
        calls: 1,
        what: "a control that waits (the arrow and the plus of a project's heading in the list, the button of the Files panel's head that fills the window) fades in or out in about a tenth of a second when the pointer or the keyboard comes or goes",
        when: When::Moving,
        rate: Rate::Refresh,
        reason: "`Fade::glide` is some only from a change of what is wanted until its time is over (`Glide::over`), and the call is not made where motion is not wanted (`widgets::moves` is false: Reduce motion, a scripted run); a control that stands in or away asks nothing",
    },
];

/// The calls in the text of a file. A comment may name a call (the doc of `widgets/shimmer.rs` does); only a line of code asks.
fn count_calls(text: &str) -> usize {
    text.lines()
        .map(str::trim_start)
        .filter(|line| !line.starts_with("//"))
        .map(|line| {
            let code = line.split(" // ").next().unwrap_or(line);
            PATTERNS.iter().map(|pattern| code.matches(pattern).count()).sum::<usize>()
        })
        .sum()
}

/// The calls of each file of the program, by file.
fn calls() -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    for (path, text) in crate::look_rules::programs() {
        let count = count_calls(&text);
        if count > 0 {
            found.insert(path, count);
        }
    }
    found
}

/// What is wrong between the calls that were `found` and the `rows` that say them, one line for each fault; empty when they agree.
fn misses(found: &BTreeMap<String, usize>, rows: &[Row]) -> String {
    let mut said: BTreeMap<&str, usize> = BTreeMap::new();
    for row in rows {
        *said.entry(row.file).or_default() += row.calls;
    }
    let mut misses = String::new();
    for (path, count) in found {
        match said.get(path.as_str()) {
            None => misses.push_str(&format!(
                "{path} asks for a frame {count} time(s) and has no row: say what moves, when it asks and how often \
                 (a loop asks by a timer, `with_max_fps`, and never at every refresh)\n"
            )),
            Some(rows) if rows < count => {
                misses.push_str(&format!("{path} asks for a frame {count} time(s) and its rows say {rows}: a call needs a row\n"))
            }
            Some(rows) if rows > count => {
                misses.push_str(&format!("{path} asks for a frame {count} time(s) and its rows say {rows}: the table only gets shorter, mend the row\n"))
            }
            Some(_) => {}
        }
    }
    for (path, rows) in &said {
        if !found.contains_key(*path) {
            misses.push_str(&format!("{path} has {rows} call(s) in the table and none in the program: the table only gets shorter, take the row away\n"));
        }
    }
    misses
}

#[test]
fn every_call_that_asks_for_a_frame_has_a_row_and_no_row_says_more_calls_than_its_file_has() {
    let misses = misses(&calls(), ROWS);
    assert!(misses.is_empty(), "\n{misses}");
}

#[test]
fn the_lint_stops_a_new_call_and_a_row_that_says_too_much_and_a_row_of_a_call_that_is_gone() {
    let mut found = calls();
    assert_eq!(misses(&found, ROWS), "", "the table agrees with the program, or the other cases here prove nothing");
    // A new call in a file that has none, and one more in a file that has rows.
    found.insert("src/a_new_file.rs".to_string(), 1);
    *found.get_mut("src/widgets.rs").expect("widgets.rs asks") += 1;
    let said = misses(&found, ROWS);
    assert!(said.contains("src/a_new_file.rs asks for a frame 1 time(s) and has no row"), "{said}");
    // Mended to the new fact: the dot grid is gone from `widgets.rs` with its two calls and their two rows, and the tooltip that comes into sight has asked for a frame since, with its row, so the file asks 6
    // times and its rows say 6; one call more is 7 over 6.
    assert!(said.contains("src/widgets.rs asks for a frame 7 time(s) and its rows say 6: a call needs a row"), "{said}");
    // A call that went: the file is not in the program any more, or has fewer calls than its rows say.
    let mut found = calls();
    found.remove("src/element.rs");
    *found.get_mut("src/workspace/overview.rs").expect("overview.rs asks") -= 1;
    let said = misses(&found, ROWS);
    // Three calls since the resize frames of a pane were given their row (it said two before): the number of the table, not a loosening.
    assert!(said.contains("src/element.rs has 3 call(s) in the table and none in the program"), "{said}");
    assert!(said.contains("src/workspace/overview.rs asks for a frame 1 time(s) and its rows say 2: the table only gets shorter"), "{said}");
}

#[test]
fn a_call_is_counted_in_code_and_not_in_a_comment_or_a_word_that_is_like_it() {
    assert_eq!(count_calls("window.request_animation_frame();"), 1);
    assert_eq!(count_calls("    x.repeat().with_max_fps(24.0) // asks by a timer"), 2, "two patterns of one animation are two calls");
    assert_eq!(count_calls("window.on_next_frame(move |window, cx| {})"), 1);
    assert_eq!(count_calls("    // window.request_animation_frame();"), 0, "a comment");
    assert_eq!(count_calls("    /// asks with `request_animation_frame()` when it moves"), 0, "a doc comment");
    assert_eq!(count_calls("let line = \"ab\".repeat(3);"), 0, "`str::repeat` takes a number, the animation's takes none");
    assert_eq!(count_calls("let at = frame(); // a note about .repeat()"), 0, "a note at the end of a line");
}

#[test]
fn what_asks_for_as_long_as_it_is_on_the_screen_asks_by_a_timer_and_at_a_few_a_second() {
    for row in ROWS.iter().filter(|row| row.when == When::Seen) {
        match row.rate {
            Rate::Timer(per_second) => {
                assert!(per_second <= MOST_FOR_A_LOOP, "{}: {} asks {per_second} a second for as long as it is seen, and {MOST_FOR_A_LOOP} is the most", row.file, row.what)
            }
            _ => assert!(
                LOOPS_AT_THE_DISPLAY_RATE.contains(&row.file),
                "{}: {} asks {:?} for as long as it is seen: a loop asks by a timer (`with_max_fps`)",
                row.file,
                row.what,
                row.rate
            ),
        }
    }
    for file in LOOPS_AT_THE_DISPLAY_RATE {
        assert!(
            ROWS.iter().any(|row| row.file == *file && row.when == When::Seen && !matches!(row.rate, Rate::Timer(_))),
            "{file} is said to be a loop at the display's rate and has no such row: the table only gets shorter"
        );
    }
}

#[test]
fn what_asks_while_it_moves_or_for_a_change_does_not_say_that_it_asks_for_ever() {
    for row in ROWS.iter().filter(|row| row.when != When::Seen) {
        assert!(
            !matches!(row.rate, Rate::Timer(per_second) if per_second > 120.0),
            "{}: {} is a timer faster than any display",
            row.file,
            row.what
        );
        if row.when == When::Change {
            assert_eq!(row.rate, Rate::Once, "{}: {} asks for a change once", row.file, row.what);
        }
    }
}

#[test]
fn every_row_says_what_it_is_and_why_that_is_right() {
    for row in ROWS {
        assert!(row.calls > 0, "{}: a row says how many calls", row.file);
        assert!(row.what.len() > 8 && row.reason.len() > 40, "{}: a row says what moves, and why the asking is right ({})", row.file, row.what);
    }
}

#[test]
fn the_rows_of_the_timers_are_the_numbers_of_the_code() {
    let asked = |file: &str, what: &str| ROWS.iter().find(|row| row.file == file && row.what.starts_with(what)).map(|row| row.rate);
    assert_eq!(asked("src/widgets.rs", "the pulse"), Some(Rate::Timer(Motion::PULSE_FPS)));
    assert_eq!(asked("src/work_motion.rs", "the sign of three dots"), Some(Rate::Timer(Motion::PULSE_FPS)));
    assert_eq!(asked("src/widgets/shimmer.rs", "the word that shimmers"), Some(Rate::Timer(SHIMMER_FPS)));
    // The ripples of the window with no tab are pinned beside their own code (`empty_window_tests`): the pace of the pulse.
    assert_eq!(asked("src/workspace/empty_window.rs", "the ripples"), Some(Rate::Timer(Motion::PULSE_FPS)));
}

/// The chip of the keys after a prefix comes in by `eased`, which asks for its frames only while the fade is on its way: the row of `eased` says that the chip is one of what comes in
/// by it, and the chip asks whether motion is wanted before it asks `eased` for anything, so that where it is not wanted the chip is whole in its first frame.
#[test]
fn the_chip_of_the_keys_after_a_prefix_is_in_the_row_of_eased_and_asks_whether_motion_is_wanted_first() {
    let row = ROWS.iter().find(|row| row.file == "src/widgets.rs" && row.what.starts_with("`eased`")).expect("`eased` has a row");
    assert!(row.what.contains("the chip of the keys after a prefix"), "the row says what comes in by `eased`, and the chip is one of it: {}", row.what);
    assert_eq!((row.when, row.rate), (When::Moving, Rate::Refresh), "a fade is asked for while it is on its way, at every refresh");
    let (_, text) = crate::testkit::sources::by_path().iter().find(|(path, _)| *path == "src/workspace/chain_hint.rs").expect("the chip's file is in the program");
    let call = text.split("widgets::eased(").nth(1).expect("the chip comes in by `eased`");
    assert!(call.starts_with("widgets::moves(),"), "the first thing `eased` is told is whether motion is wanted: {call:.60}");
    assert_eq!(count_calls(text), 0, "the chip asks for no frame itself: `eased` does, and it has the row");
}
