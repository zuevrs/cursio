//! Probe: the frames of the Thread when the foot changes, as a table in the message of the failure that ends each test.

use super::follow_and_line::{Boxes, hear, thread_at_work};
use super::follow_idle::{a_subagent, frames, moment, the_goal};
use super::jump_glide::Quiet;
use super::send_top::{paragraph, turns};
use super::*;
use crate::chat::{Event, How};

const HEADER: &str = "scene\tframe\tlaid\tshift\tpage_room\tcontent\theld\tfoot\toffset\ttranscript(top+h)\tfield(top+h)\task(top+h)\trows(top)";

/// One line of the table for the frame that was just drawn: the room that the last draw laid under the last row, how far the foot moved and has not been taken in, the room of the page,
/// how tall the rows are, whether a page is held, how tall the foot is (the window's height less the bottom of the list's box), how far the box is from the top of the rows, the
/// boxes of the list, the field and the card, and the top of every row that is drawn.
fn line(scene: &str, at: &str, boxes: &Boxes, height: f32, cx: &mut TestAppContext, view: &Entity<ChatView>) -> String {
    let (laid, shift, room, content, held, offset) = cx.update(|cx| {
        let this = view.read(cx);
        let list = this.list.read(cx);
        (this.rest.marks.room_laid(), this.rest.marks.foot_shift(), this.rest.top.shared.room(), list.extent().1, list.page_row().is_some(), list.offset())
    });
    let place = |name: &str| boxes.get(name).map_or_else(|| "-".to_string(), |one| format!("{:.1}+{:.1}", one.1, one.3));
    let foot = boxes.get("chat-transcript").map_or(f32::NAN, |list| height - (list.1 + list.3));
    let rows: Vec<String> = boxes
        .iter()
        .filter(|(name, _)| name.starts_with("msg-box-") || name.starts_with("chat-said-") || name.starts_with("chat-footer-") || name.starts_with("chat-prose-"))
        .map(|(name, one)| format!("{name}={:.1}", one.1))
        .collect();
    format!(
        "{scene}\t{at}\t{laid:.1}\t{shift:.1}\t{room:.1}\t{content:.1}\t{held}\t{foot:.1}\t{offset:.1}\t{}\t{}\t{}\t{}",
        place("chat-transcript"),
        place("chat-field"),
        place("chat-ask-7"),
        rows.join(" ")
    )
}

/// A frame with the probes forgotten first, so that a row that has gone over the top of the box is not named at the place where it was.
fn fresh(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |_, cx| cx.notify());
        crate::probe::forget();
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

fn a_question() -> Event {
    Event::Ask {
        id: 7,
        what: AskKind::Question,
        title: "Which parser?".into(),
        details: vec![],
        offers: vec!["Hand-written".into(), "nom".into()],
        shape: chat::Shape::default(),
    }
}

fn the_question_comes(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[a_question()], cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            view.ask_sync(window, cx);
        });
        crate::probe::forget();
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// The card that asks comes over the field of a tall pane at work: the frame before, the frame in which it comes, and a frame every 25 ms after it.
fn card_comes(cx: &mut TestAppContext, scene: &str, by_degrees: bool, less_motion: bool, as_main_had_it: bool) -> Vec<String> {
    let _clock = crate::widgets::step_clock_in_test();
    let _degrees = by_degrees.then(crate::chat_ui::motion::room_by_degrees_in_test);
    let _before = as_main_had_it.then(crate::chat_ui::rest::as_before);
    let (_guard, handle, terminal, view) = chat_window(cx, true, thread_at_work(10));
    effort_card_frames::bring_to_front(cx, handle);
    let _quiet = less_motion.then(|| Quiet::on(cx));
    frames(cx, handle, &view, 900.0);
    moment(cx, 300);
    frames(cx, handle, &view, 900.0);
    moment(cx, 700);
    let before = frames(cx, handle, &view, 900.0);
    let mut out = vec![line(scene, "before", &before, 900.0, cx, &view)];
    let first = the_question_comes(cx, handle, &terminal, &view);
    out.push(line(scene, "1", &first, 900.0, cx, &view));
    for at in 2..=18 {
        moment(cx, 25);
        let boxes = fresh(cx, handle, &view);
        out.push(line(scene, &at.to_string(), &boxes, 900.0, cx, &view));
    }
    out
}

#[gpui_kit::test]
fn zz_frames_a(cx: &mut TestAppContext) {
    let mut table = vec![HEADER.to_string()];
    table.extend(card_comes(cx, "a_by_degrees_as_main_had_it", true, false, true));
    table.extend(card_comes(cx, "a_by_degrees_mended", true, false, false));
    table.extend(card_comes(cx, "a_at_once_moves_on", false, false, false));
    table.extend(card_comes(cx, "a_less_motion", false, true, false));
    panic!("FRAMES\n{}", table.join("\n"));
}

/// A Thread at work with an answer under way: its last row is three paragraphs tall.
fn thread_writing() -> Vec<Event> {
    let mut told = thread_at_work(10);
    told.push(Event::Said {
        text: "the first paragraph of the answer that is being written, a line or two long when it is set in this pane\n\nthe second paragraph of it, as long as the first one is\n\nand the third".into(),
        fresh: true,
    });
    told
}

/// The chips over the field change: the frame before, the frame in which `bar` comes, and a frame every 25 ms after it.
fn chips_come(cx: &mut TestAppContext, scene: &str, less_motion: bool, height: f32, told: Vec<Event>, bar: Vec<Event>) -> Vec<String> {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, told);
    effort_card_frames::bring_to_front(cx, handle);
    let _quiet = less_motion.then(|| Quiet::on(cx));
    frames(cx, handle, &view, height);
    moment(cx, 300);
    frames(cx, handle, &view, height);
    moment(cx, 700);
    let before = frames(cx, handle, &view, height);
    let mut out = vec![line(scene, "before", &before, height, cx, &view)];
    let first = hear(cx, handle, &terminal, &view, bar);
    out.push(line(scene, "1", &first, height, cx, &view));
    for at in 2..=15 {
        moment(cx, 25);
        let boxes = fresh(cx, handle, &view);
        out.push(line(scene, &at.to_string(), &boxes, height, cx, &view));
    }
    out
}

#[gpui_kit::test]
fn zz_frames_b(cx: &mut TestAppContext) {
    let mut table = vec![HEADER.to_string()];
    table.extend(chips_come(cx, "b_roster_moves_on_560", false, 560.0, thread_writing(), vec![a_subagent()]));
    table.extend(chips_come(cx, "b_roster_less_motion_560", true, 560.0, thread_writing(), vec![a_subagent()]));
    table.extend(chips_come(cx, "b_goal_moves_on_900", false, 900.0, thread_at_work(10), vec![the_goal()]));
    table.extend(chips_come(cx, "b_goal_less_motion_900", true, 900.0, thread_at_work(10), vec![the_goal()]));
    panic!("FRAMES\n{}", table.join("\n"));
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

/// The agent tells, and the executor has its turn before a frame is drawn.
fn tell(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, events: &[Event]) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// A chunk of an answer is told, a paragraph at a time: the frame before it, and the frames after it, one every 25 ms.
fn chunks_come(cx: &mut TestAppContext, scene: &str, less_motion: bool) -> Vec<String> {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, turns());
    let _quiet = less_motion.then(|| Quiet::on(cx));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(640.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("go", window, cx));
            view.send(window, cx);
        });
    })
    .unwrap();
    tell(cx, &terminal, &view, &[Event::Started, Event::User { text: "go".into(), queued: false, files: Vec::new() }, Event::Said { text: paragraph(0), fresh: true }]);
    settle(cx, handle);
    let begun = fresh(cx, handle, &view);
    let mut out = vec![line(scene, "begun", &begun, 640.0, cx, &view)];
    for n in 1..=9usize {
        tell(cx, &terminal, &view, &[Event::Said { text: paragraph(n), fresh: false }]);
        for at in 0..5 {
            if at > 0 {
                moment(cx, 25);
            }
            let boxes = fresh(cx, handle, &view);
            out.push(line(scene, &format!("n{n}f{at}"), &boxes, 640.0, cx, &view));
        }
    }
    tell(cx, &terminal, &view, &[Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]);
    let ended = fresh(cx, handle, &view);
    out.push(line(scene, "done", &ended, 640.0, cx, &view));
    out
}

#[gpui_kit::test]
fn zz_frames_c(cx: &mut TestAppContext) {
    let mut table = vec![HEADER.to_string()];
    table.extend(chunks_come(cx, "c_chunk_less_motion", true));
    table.extend(chunks_come(cx, "c_chunk_moves_on", false));
    panic!("FRAMES\n{}", table.join("\n"));
}
