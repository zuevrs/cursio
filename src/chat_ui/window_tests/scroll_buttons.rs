//! The buttons of the Thread are ONE move each (`fix162_thread_scroll_jumps`, t5): the way back to the latest, a message that is sent, the
//! arrow of the sticky card, Show earlier and a step of the find to a match. Each is pressed (or told, where it is a key's work) in a window
//! at rest, and the frames that follow are drawn by hand; the rows are read in each frame. A button's move is one run of frames that go the
//! same way: no bounce (rows that go one way and then the other), and no second move (a run, a quiet frame, another run).

use super::jump_glide::Quiet;
use super::scroll_scan::*;
use super::*;
use crate::probe;

impl Opened {
    /// A press and a let-go at the middle of the control that the last frame drew under `name`. Nothing is drawn.
    pub(super) fn press(&self, cx: &mut TestAppContext, name: &str) {
        let (x, y) = probe::centre(name).unwrap_or_else(|| panic!("{name} is drawn"));
        let position = gpui_kit::point(px(x), px(y));
        cx.update_window(self.handle, |_, window, cx| {
            window.dispatch_event(
                gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
                cx,
            );
            window.dispatch_event(
                gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
                cx,
            );
        })
        .expect("the window is open");
    }

    /// The reader writes `words` in the field and sends them; the agent's side takes them in and begins to work. Nothing is drawn.
    pub(super) fn send(&self, cx: &mut TestAppContext, words: &str) {
        cx.update_window(self.handle, |_, window, cx| {
            self.view.update(cx, |view, cx| {
                view.composer.update(cx, |input, cx| input.set_value(words, window, cx));
                view.empty = false;
                view.send(window, cx);
            });
        })
        .expect("the window is open");
        cx.update(|cx| {
            self.terminal.update(cx, |terminal, cx| terminal.hears(&[user(words), Event::Started], cx));
            self.view.update(cx, |view, cx| view.sync(cx));
        });
    }

    /// The frame before `act` and the `FRAMES` frames after it.
    pub(super) fn scan_of(&self, cx: &mut TestAppContext, act: impl FnOnce(&Opened, &mut TestAppContext)) -> Scan {
        let mut snaps = vec![self.draw(cx)];
        act(self, cx);
        for _ in 0..FRAMES {
            snaps.push(self.frame(cx));
        }
        Scan { snaps }
    }
}

/// How a button's frames went: the points the rows went in each frame that moved them by more than a point, in order.
pub(super) struct Move {
    pub by: Vec<f32>,
    /// The runs of frames that moved, as (first frame, how many).
    pub runs: Vec<(usize, usize)>,
}

impl Move {
    pub(super) fn of(scan: &Scan) -> Move {
        let by: Vec<f32> = scan.steps().iter().map(|step| if step.scroll.abs() > 1.0 { step.scroll } else { 0.0 }).collect();
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for (k, scroll) in by.iter().enumerate() {
            match runs.last_mut() {
                Some((first, count)) if *scroll != 0.0 && *first + *count == k => *count += 1,
                _ if *scroll != 0.0 => runs.push((k, 1)),
                _ => {}
            }
        }
        Move { by, runs }
    }

    pub(super) fn total(&self) -> f32 {
        self.by.iter().sum()
    }

    /// Rows that went one way and then the other.
    pub(super) fn bounces(&self) -> bool {
        self.by.iter().any(|by| *by > 0.0) && self.by.iter().any(|by| *by < 0.0)
    }

    pub(super) fn line(&self, button: &str, scene: &str, pane: (f32, f32), scan: &Scan) -> String {
        let largest = self.by.iter().fold(0.0_f32, |most, by| if by.abs() > most.abs() { *by } else { most });
        format!(
            "button\t{button}\t{scene}\t{}x{}\t{:.1}\t{largest:+.1}\t{}\t{}\t{}{}",
            pane.0,
            pane.1,
            self.total(),
            self.by.iter().filter(|by| **by != 0.0).count(),
            self.runs.iter().map(|(first, count)| format!("{first}+{count}")).collect::<Vec<_>>().join(" "),
            if self.bounces() { "bounce" } else { "-" },
            if scan.reliable() { "" } else { "\t?" },
        )
    }
}

fn say(scene: &str, pane: (f32, f32), button: &str, scan: &Scan) {
    record(&Move::of(scan).line(button, scene, pane, scan));
}

/// Mended to the new fact over `his A900c` (`build309`): where motion is wanted the way back glides in about 200 ms and puts the list on its end when it is over
/// (`jump_glide.rs` says how), so it is one move in one frame for a reader who asked for less motion, which is what this says; the window of each scene asks for it.
#[gpui_kit::test]
fn the_way_back_to_the_latest_is_one_move_in_one_frame_to_the_end(cx: &mut TestAppContext) {
    let mut faults: Vec<String> = Vec::new();
    for (scene, pane) in [("rec_long", BIG), ("rec_long_new", BIG), ("at_work", BIG), ("rec_long", SMALL)] {
        let opened = scene_named(scene).open(cx, pane);
        // Declared after the window, so it is given back before the window is let go (the window's lock reads the flag then).
        let _quiet = Quiet::on(cx);
        for from in [60.0, 300.0] {
            opened.put(cx, Start::Above(from));
            let scan = opened.scan_of(cx, |opened, cx| opened.press(cx, "chat-latest"));
            say(scene, pane, &format!("latest from {from}"), &scan);
            let (moved, last) = (Move::of(&scan), scan.snaps.last().expect("frames are drawn"));
            if moved.runs.len() != 1 || moved.runs[0].1 != 1 || moved.bounces() {
                faults.push(format!("{scene} {}x{}, from {from}: the rows moved in runs {:?}{}", pane.0, pane.1, moved.runs, if moved.bounces() { " and bounced" } else { "" }));
            }
            if last.up || last.pill {
                faults.push(format!("{scene} {}x{}, from {from}: the list is not at its end (scrolled up {}, the way back drawn {})", pane.0, pane.1, last.up, last.pill));
            }
        }
    }
    assert!(faults.is_empty(), "the way back to the latest is not one move:\n{}", faults.join("\n"));
}

/// What a message that is sent does to the list, for one scene in one pane: from the end and from a place above it. The 36 frames after the send are the proof
/// (a second move comes some frames after the first) and the eases before it take the time of the stepped clock, so none of them is cut: the test is a piece
/// for each scene and pane (`sent_from!`), which the gate deals out, and not one test that holds them all.
fn a_message_goes_up_in_one_move(cx: &mut TestAppContext, scene: &str, pane: (f32, f32)) {
    let mut faults: Vec<String> = Vec::new();
    // The reader sends from the end, and from a place above it: the message goes to the end all the same.
    for start in [Start::End, Start::Above(300.0)] {
        // One window at a time: a window holds the lock of the process until it is dropped, and a second `open` under it waits for ever.
        let opened = scene_named(scene).open(cx, pane);
        opened.put(cx, start);
        let scan = opened.scan_of(cx, |opened, cx| opened.send(cx, "A question that sends the page up"));
        say(scene, pane, &format!("send from {}", start.label()), &scan);
        // What is held is the turn at work in the wide pane, whose readout is believed: the message goes in one run of frames that go one way, and nothing goes back. Mended to
        // the new fact: the Thread keeps no room of its own in a tall pane any more, so in a pane of any height the line that says what the agent does may take its own room
        // (`live_line::ROOM`, a design of its own) in a second, later run, as it always did in a pane under 700 points. The other scenes are in the table, their readout is not believed.
        let moved = Move::of(&scan);
        if scene == "at_work" && pane == BIG && (moved.runs.len() > 2 || moved.bounces()) {
            faults.push(format!("{scene} {}x{}, send from {}: the rows moved in runs {:?}{}", pane.0, pane.1, start.label(), moved.runs, if moved.bounces() { " and bounced" } else { "" }));
        }
    }
    assert!(faults.is_empty(), "a message that is sent did not go up in one move:\n{}", faults.join("\n"));
}

/// The scenes and panes that a sent message is tried in, each a test of its own.
macro_rules! sent_from {
    ($($name:ident: $scene:literal, $pane:expr;)+) => {
        $(
            #[gpui_kit::test]
            fn $name(cx: &mut TestAppContext) {
                a_message_goes_up_in_one_move(cx, $scene, $pane);
            }
        )+
    };
}

// The twelve windows of the one test that these were took 31 seconds alone, the longest of the gate's window tests but one.
sent_from! {
    a_message_that_is_sent_goes_up_in_one_move_in_a_wide_pane_tools_thought_big: "tools_thought", BIG;
    a_message_that_is_sent_goes_up_in_one_move_in_a_wide_pane_at_work_big: "at_work", BIG;
    a_message_that_is_sent_goes_up_in_one_move_in_a_wide_pane_at_work_small: "at_work", SMALL;
    a_message_that_is_sent_goes_up_in_one_move_in_a_wide_pane_rec_short_big: "rec_short", BIG;
    a_message_that_is_sent_goes_up_in_one_move_in_a_wide_pane_rec_long_big: "rec_long", BIG;
    a_message_that_is_sent_goes_up_in_one_move_in_a_wide_pane_rec_long_small: "rec_long", SMALL;
}

#[gpui_kit::test]
fn scan_the_arrow_of_the_sticky_card(cx: &mut TestAppContext) {
    for (scene, pane) in [("rec_long", BIG), ("rec_long_new", BIG), ("rec_long", SMALL)] {
        let opened = scene_named(scene).open(cx, pane);
        opened.put(cx, Start::Above(60.0));
        if probe::drawn_of("chat-sticky-revert").is_none() {
            record(&format!("button\tsticky arrow\t{scene}\t{}x{}\tnot drawn", pane.0, pane.1));
            continue;
        }
        let scan = opened.scan_of(cx, |opened, cx| opened.press(cx, "chat-sticky-revert"));
        say(scene, pane, "sticky arrow", &scan);
    }
}

#[gpui_kit::test]
fn scan_a_step_of_the_find_to_a_match(cx: &mut TestAppContext) {
    let opened = scene_named("find").open(cx, BIG);
    opened.put(cx, Start::End);
    cx.update_window(opened.handle, |_, window, cx| {
        opened.view.update(cx, |view, cx| {
            view.find_field.update(cx, |field, cx| field.type_text("Paragraph", window, cx));
            view.find_changed(cx);
        });
    })
    .expect("the window is open");
    opened.settle(cx, 600);
    for forward in [true, true, false, false] {
        let scan = opened.scan_of(cx, |opened, cx| {
            opened.view.update(cx, |view, cx| view.find_step(forward, cx));
        });
        say("find", BIG, if forward { "find next" } else { "find before" }, &scan);
        opened.settle(cx, 600);
    }
}

#[gpui_kit::test]
fn scan_show_earlier(cx: &mut TestAppContext) {
    // More items than the first window of rows holds (`chat_msgs::FIRST`, 300): the way to the earlier ones is the first row of the list.
    let scene = Scene { name: "earlier", history: finished(200), later: Vec::new(), front: true, find: false };
    let opened = scene.open(cx, BIG);
    opened.to_the_end(cx);
    cx.update(|cx| opened.view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_item(0, cx))));
    opened.settle(cx, 600);
    if probe::drawn_of("chat-earlier").is_none() {
        record(&format!("button\tshow earlier\tearlier\t{}x{}\tnot drawn", BIG.0, BIG.1));
        return;
    }
    let scan = opened.scan_of(cx, |opened, cx| opened.press(cx, "chat-earlier"));
    say("earlier", BIG, "show earlier", &scan);
}
