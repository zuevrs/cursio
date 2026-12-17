//! The ways a reader goes over a Thread that is LONGER than the rows its list is built from (`chat_msgs::FIRST`): the page keys, `Home` and `End`, the keys between the messages of the person and
//! the way back to the latest. A Thread of more than 300 items is built from its last ones, with a row of its own over the first message of them, and the rows before it are built as a reader comes
//! to them (`cursor::recorded_part`, `ChatView::widen_to`). Every other test of these keys reads a Thread that is built whole; here the rows come over the reader while the key is going, and no row
//! in sight goes against the key, apart from the rest, or back to the place where it was.

use super::follow_and_line::hear;
use super::jump_glide::{goes, measured, page_of, top_of};
use super::mentions_and_drafts::click_on;
use super::prompt_walk::{landed, messages};
use super::scroll_scan::*;
use super::scroll_scan::Step;
use super::*;
use crate::actions::{ThreadEnd, ThreadPageUp, ThreadStart};
use crate::chat_ui::Toward;

/// The turns of the Thread: `finished` tells three items of each, so this is more than the 300 that are built, and the first ten turns are not.
const TURNS: usize = 110;

/// The clock goes on by each of these (milliseconds) before a frame is drawn: a glide of the list (about 150 ms) and the frames after it.
const GLIDE: [u64; 8] = [17, 16, 17, 17, 33, 50, 50, 100];

fn keyboard_in_the_field(opened: &Opened, cx: &mut TestAppContext) {
    cx.update_window(opened.handle, |_, window, cx| {
        let focus = opened.view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .expect("the window is open");
    opened.draw(cx);
}

/// The Thread, open, with the reader `above` points above its end and the keyboard in the field.
fn reader(cx: &mut TestAppContext, above: f32) -> Opened {
    let opened = Scene { name: "long_keys", history: finished(TURNS), later: Vec::new(), front: true, find: false }.open(cx, BIG);
    assert!(built_from(&opened, cx) > 0, "a Thread of {TURNS} turns is built from its last items, and not whole");
    if above > 0.0 {
        let gone = opened.put(cx, Start::Above(above));
        assert!(gone >= above, "the reader is {above} points over the end: {gone}");
    } else {
        opened.to_the_end(cx);
    }
    keyboard_in_the_field(&opened, cx);
    opened
}

/// The first item that is built.
fn built_from(opened: &Opened, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| opened.view.read(cx).from)
}

/// A key as the window hears it.
fn press(opened: &Opened, cx: &mut TestAppContext, action: Box<dyn gpui_kit::Action>) {
    dispatch_action(cx, opened.handle, action);
}

/// What each of the frames drawn after the clock went on by each of `steps` did to the rows, compared with the frame before it; `seen` is the last frame when this returns.
fn after(opened: &Opened, cx: &mut TestAppContext, seen: &mut Snap, steps: &[u64]) -> Vec<Step> {
    steps
        .iter()
        .map(|ms| {
            opened.pass(cx, Duration::from_millis(*ms));
            let now = opened.draw(cx);
            let step = seen.step_to(&now);
            *seen = now;
            step
        })
        .collect()
}

/// What the frames of a move came to: the farthest that a row went against the way of the move (`way` is the sign of the scroll that the move gives: 1 for a move up the Thread, which has
/// the rows go down), the rows that went otherwise than the rest, and how many frames could be compared.
#[derive(Default, Debug)]
struct Frames {
    against: f32,
    strays: usize,
    compared: usize,
}

impl Frames {
    fn read(&mut self, steps: &[Step], way: f32) {
        for step in steps.iter().filter(|step| step.reliable) {
            self.compared += 1;
            self.against = self.against.max(-step.scroll * way);
            self.strays += step.strays;
        }
    }

    fn faults(&self, name: &str) -> Vec<String> {
        let mut faults = Vec::new();
        if self.against > 0.5 {
            faults.push(format!("{name}: a frame took the rows {:.1} points against the way of the key", self.against));
        }
        if self.strays > 0 {
            faults.push(format!("{name}: {} rows moved otherwise than the rest", self.strays));
        }
        faults
    }
}

#[gpui_kit::test]
fn page_up_goes_on_through_the_first_rows_of_a_long_thread_and_the_earlier_ones_come_over_the_reader_without_a_jump(cx: &mut TestAppContext) {
    let opened = reader(cx, 0.0);
    let held = built_from(&opened, cx);
    let page = page_of(&opened, cx);
    let mut seen = opened.draw(cx);
    let mut frames = Frames::default();
    let mut widened = None;
    let mut presses = 0;
    for press_at in 0..150 {
        press(&opened, cx, Box::new(ThreadPageUp));
        let steps = after(&opened, cx, &mut seen, &GLIDE);
        frames.read(&steps, 1.0);
        presses += 1;
        if widened.is_none() && built_from(&opened, cx) < held {
            widened = Some(press_at);
        }
        if widened.is_some_and(|at| press_at >= at + 3) {
            break;
        }
    }
    record(&format!(
        "pagekeys\tup\t{presses} presses of {page:.0}\tbuilt from {held} to {}\tcompared {}\tagainst {:.1}\tstrays {}",
        built_from(&opened, cx),
        frames.compared,
        frames.against,
        frames.strays
    ));
    assert!(widened.is_some(), "{presses} page ups from the end did not come to the rows before the first that was built: the reader has no way up but the line that offers them");
    assert!(frames.compared > 20, "the frames of the keys could be compared: {frames:?}");
    let faults = frames.faults("page up");
    assert!(faults.is_empty(), "the Thread did not keep the rows of the page key in one piece:\n{}", faults.join("\n"));
}

/// `Home` takes the list to its first row, and in a Thread that is built from its last items the first row is the line that offers the earlier ones: the rows before the first message are built
/// as it comes in sight, and the key goes on to the first of them when it is pressed again.
#[gpui_kit::test]
fn home_takes_a_reader_of_a_long_thread_to_its_first_rows_and_end_takes_him_back_to_the_end(cx: &mut TestAppContext) {
    for warm in [false, true] {
        let opened = reader(cx, 0.0);
        if warm {
            measured(&opened, cx);
            keyboard_in_the_field(&opened, cx);
        }
        let held = built_from(&opened, cx);
        let name = if warm { "home_warm" } else { "home_cold" };
        let mut seen = opened.draw(cx);
        press(&opened, cx, Box::new(ThreadStart));
        assert!(goes(&opened, cx) || !warm, "{name}: the key begins a move");
        let mut frames = Frames::default();
        frames.read(&after(&opened, cx, &mut seen, &GLIDE), 1.0);
        frames.read(&after(&opened, cx, &mut seen, &[100, 100, 100, 100, 100, 100]), 1.0);
        let first = built_from(&opened, cx);
        let (row, into) = top_of(&opened, cx);
        let up = opened.read(cx);
        record(&format!("home\t{name}\tbuilt from {held} to {first}\tthe list stands on row {row} at {into:.1}\tagainst {:.1}\tstrays {}", frames.against, frames.strays));
        assert!(up.up && !up.follows, "{name}: the reader is at the top of the Thread, away from its end");
        assert!(frames.faults(name).is_empty(), "{:?}", frames.faults(name));
        // The key again: the list goes on to the first message, whose rows are built now.
        press(&opened, cx, Box::new(ThreadStart));
        let mut again = Frames::default();
        again.read(&after(&opened, cx, &mut seen, &GLIDE), 1.0);
        again.read(&after(&opened, cx, &mut seen, &[100, 100, 100, 100, 100, 100]), 1.0);
        let (row, into) = top_of(&opened, cx);
        record(&format!("home\t{name} again\tthe list stands on row {row} at {into:.1}\tagainst {:.1}\tstrays {}", again.against, again.strays));
        assert!(row == 0 && into.abs() <= 1.5, "{name}: the second press takes the list to the first message: row {row} at {into:.1}");
        assert!(again.faults(name).is_empty(), "{:?}", again.faults(name));
        // Back to the end by the key, and the list follows it again.
        press(&opened, cx, Box::new(ThreadEnd));
        let mut seen = opened.draw(cx);
        let mut back = Frames::default();
        back.read(&after(&opened, cx, &mut seen, &GLIDE), -1.0);
        back.read(&after(&opened, cx, &mut seen, &[100, 100, 100, 100, 100, 100]), -1.0);
        let end = opened.read(cx);
        assert!(end.follows && !end.up && !end.pill, "{name}: End takes the list to the end and it follows it: follows {} up {} pill {}", end.follows, end.up, end.pill);
        assert!(back.faults(name).is_empty(), "{:?}", back.faults(name));
    }
}

/// `⌘↑` takes the reader to the message of the person above the place he reads, one at a time, to the first of them, whether the rows of the message are built or not: a message before the first
/// that is built brings the rows before it. Each key lands the very message before the one that the last key landed, and `⌘↓` goes forward the same way, to the end of the Thread.
#[gpui_kit::test]
fn the_keys_between_messages_walk_a_long_thread_from_its_end_to_its_first_message_and_back(cx: &mut TestAppContext) {
    let opened = reader(cx, 0.0);
    let ours = messages(cx, &opened.view);
    assert_eq!(ours.len(), TURNS, "a message for each turn");
    let held = built_from(&opened, cx);
    assert!(ours.iter().any(|item| *item < held), "some of the messages are before the first row that is built: {held}");
    let go = |cx: &mut TestAppContext, way: Toward, seen: &mut Snap| -> Vec<Step> {
        opened.view.update(cx, |view, cx| view.walk_prompts(way, cx));
        after(&opened, cx, seen, &[17, 33, 50, 100, 100, 100])
    };
    let mut seen = opened.draw(cx);
    // The last messages are in sight at the end of the Thread, and the first key goes to the message over them.
    let in_sight = ours.iter().filter(|item| seen.seen().any(|(at, ..)| at == *item)).count();
    let mut lands = Vec::new();
    let mut back = Frames::default();
    // Back, from the end, to the first message: each key lands a message of the person, the message before the one that the key before it landed.
    for _ in 0..ours.len() + 2 {
        back.read(&go(cx, Toward::Previous, &mut seen), 1.0);
        let at = landed(cx, &opened.view);
        let Some(&item) = at.first() else {
            panic!("no message stands at the landing after {} keys: {at:?}", lands.len());
        };
        let at = ours.iter().position(|ours| *ours == item).expect("a message of the person");
        lands.push(at);
        if at == 0 {
            break;
        }
    }
    record(&format!(
        "prompts\tback\t{} keys\tlanded {:?}..{:?}\tbuilt from {held} to {}\tagainst {:.1}\tstrays {}",
        lands.len(),
        lands.first(),
        lands.last(),
        built_from(&opened, cx),
        back.against,
        back.strays
    ));
    assert_eq!(lands.last(), Some(&0), "the keys went back to the first message: {lands:?}");
    assert!(lands[0] + in_sight + 1 >= ours.len(), "the first key lands the message over those that are in sight at the end ({in_sight}): {} of {}", lands[0], ours.len());
    assert!(back.against <= 4.0, "a frame of the keys took the rows {:.1} points against their way", back.against);
    let skipped: Vec<&[usize]> = lands.windows(2).filter(|pair| pair[0] != pair[1] + 1).collect();
    assert!(skipped.is_empty(), "a key skipped a message or stayed on one: {skipped:?} of {lands:?}");
    assert!(built_from(&opened, cx) <= ours[0], "the first message has its rows: built from {}", built_from(&opened, cx));
    // One more key: there is nothing before the first message, and the list stays.
    go(cx, Toward::Previous, &mut seen);
    assert_eq!(landed(cx, &opened.view), vec![ours[0]], "the first message stays where it is");
    // Forward again, one message at a time, and on to the end. The last messages are in the page of the end, where the list cannot put a message at the top: they are not asked to land.
    let mut forward = Frames::default();
    for expected in &ours[1..=6] {
        forward.read(&go(cx, Toward::Next, &mut seen), -1.0);
        assert_eq!(landed(cx, &opened.view), vec![*expected], "forward lands the message {expected}");
    }
    let mut keys = 6;
    while !opened.read(cx).follows && keys < ours.len() + 2 {
        forward.read(&go(cx, Toward::Next, &mut seen), -1.0);
        keys += 1;
    }
    let end = opened.read(cx);
    record(&format!("prompts\tforward\t{keys} keys\tagainst {:.1}\tstrays {}\tfollows {} up {}", forward.against, forward.strays, end.follows, end.up));
    assert!(end.follows && !end.up, "the keys forward took the list to the end and it follows it: {keys} keys, follows {} up {}", end.follows, end.up);
    assert!(forward.against <= 4.0, "a frame of the keys took the rows {:.1} points against their way", forward.against);
}

/// The way back to the latest, pressed by a reader who is far over the end of a long Thread, takes the list to the end, and it follows the end again: what the agent writes there is read as it comes.
#[gpui_kit::test]
fn the_way_back_to_the_latest_takes_a_reader_of_a_long_thread_to_its_end_and_the_list_follows_what_comes(cx: &mut TestAppContext) {
    let opened = reader(cx, 3000.0);
    let far = opened.read(cx);
    assert!(far.pill && far.up, "a reader far over the end is offered the way back to the latest: pill {} up {}", far.pill, far.up);
    cx.update_window(opened.handle, |_, window, cx| click_on(window, cx, "chat-latest")).expect("the window is open");
    let mut seen = opened.draw(cx);
    let mut frames = Frames::default();
    frames.read(&after(&opened, cx, &mut seen, &GLIDE), -1.0);
    frames.read(&after(&opened, cx, &mut seen, &[100, 100, 100, 100, 100, 100]), -1.0);
    let end = opened.read(cx);
    record(&format!("latest\tthe way back\tcompared {}\tagainst {:.1}\tstrays {}\tfollows {} up {} pill {}", frames.compared, frames.against, frames.strays, end.follows, end.up, end.pill));
    assert!(end.follows && !end.up && !end.pill, "the list follows the end after the way back: follows {} up {} pill {}", end.follows, end.up, end.pill);
    let faults = frames.faults("the way back to the latest");
    assert!(faults.is_empty(), "the way back moved rows against its way:\n{}", faults.join("\n"));
    // The agent writes under him, and the end stays where he is in every frame.
    hear(cx, opened.handle, &opened.terminal, &opened.view, vec![user("Go on"), Event::Started, said(answer(2, 40), true)]);
    opened.settle(cx, 300);
    let mut lost = Vec::new();
    for k in 0..40 {
        hear(cx, opened.handle, &opened.terminal, &opened.view, vec![said(format!(" And {k} more: {}", "word ".repeat(12)), false)]);
        let now = opened.frame(cx);
        if !now.follows || now.up || now.pill {
            lost.push(format!("frame {k}: follows {} up {} pill {}", now.follows, now.up, now.pill));
        }
    }
    assert!(lost.is_empty(), "the list let go of the end while the agent wrote:\n{}", lost.join("\n"));
}
