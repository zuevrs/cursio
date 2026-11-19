//! The air under the last row of a Thread, over the strip that is docked on the field (his A984f): the line `Finished 2 background tasks` stood about 4
//! points over the tab `Agents`, as if it touched it, where the last answer stands well clear. The strip is out of the list's flow on purpose (a chip that comes
//! or goes moves no row), 27 points high over the field's top edge (28 before A1013c), and the list keeps 24 points under its last row: a last row that has no room of its own under
//! it (a line of words) is 4 points inside the strip, and an answer is clear of it only by the copy line that stands under it in flow.
//! The rule: the last row of a Thread, whatever it is, has at least `BLOCK_GAP` of air over the top edge of the strip, or of the field where there is none; and a
//! last line has what the last answer has, which is the number that these tests read first (`PLAIN_AIR`). When a row comes after the line it gives its room up.

use super::follow_and_line::{drawn, hear, pass};
use super::*;
use crate::acp::plan::{AgentStatus, Subagent};
use crate::chat_ui::foot_chips;
use std::collections::BTreeMap;

type Placed = (f32, f32, f32, f32);

/// What a last answer has between its words and the top of the strip: its copy line (24, in flow), the list's room under it (24), less the 27 that the strip reaches (28 before A1013c)
/// over the list. Read from the code that draws them, so that the number says where it comes from.
const PLAIN_AIR: f32 = STRIP_HANG + S5 - foot_chips::STRIP;

fn message(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

/// Turns that are over, more than the pane shows: the Thread ends at the foot of the list, as every Thread that has been used for a while does.
fn history(turns: usize) -> Vec<Event> {
    let mut told = vec![Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) }];
    for n in 0..turns {
        told.push(message(&format!("question {n}")));
        told.push(Event::Started);
        told.push(Event::Said { text: format!("answer {n}\n\nthe second paragraph of answer {n}, which is a line or two long"), fresh: true });
        told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    told
}

/// A call that starts a background task, as the agent tells it, and the end of it that went well.
fn task(id: &str) -> [Event; 2] {
    let title = format!("Task {id}");
    [
        Event::ToolBegan { id: id.into(), title: title.clone(), kind: "subagent".into(), parent: None, agent: Some("explore".into()), args: None },
        Event::ToolEnded { id: id.into(), title, ok: true, details: Vec::new(), stopped: false },
    ]
}

/// A job of its own, which goes on after its turn: the chip `Agents` is over the field for as long as it runs, and the strip with it.
fn a_job() -> Event {
    let job = Subagent { id: "j-1".into(), agent: "explore".into(), description: "Watch the build".into(), task: "Watch the build".into(), status: AgentStatus::Running, detached: true, ..Subagent::default() };
    Event::Subagents { items: vec![job] }
}

/// The last turn: a question, `tasks` background tasks that ended well, an answer, and (when `job`) a job that still runs, so that the strip shows `Agents`.
fn last_turn(tasks: usize, job: bool) -> Vec<Event> {
    let mut told = vec![message("run the checks"), Event::Started];
    for n in 1..=tasks {
        told.extend(task(&format!("t{n}")));
    }
    told.push(Event::Said { text: "Both checks are done.".into(), fresh: true });
    if job {
        told.push(a_job());
    }
    told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 2 });
    told
}

/// The box of a name as the last frame drew it, to the fraction of a point (the table of `boxes_drawn` is whole points).
fn exact(name: &str) -> Placed {
    let (x, y, w, h, ..) = crate::probe::drawn_of(name).unwrap_or_else(|| panic!("{name} is drawn"));
    (x, y, w, h)
}

/// The name that ends in the highest number among those that begin with `prefix`: the row of the last turn.
fn last_named(boxes: &BTreeMap<String, Placed>, prefix: &str) -> Option<String> {
    let at = boxes.keys().filter_map(|name| name.strip_prefix(prefix)?.parse::<usize>().ok()).max()?;
    Some(format!("{prefix}{at}"))
}

/// A Thread told by hand, drawn until it has settled (the clock of the test is the caller's, `step_clock_in_test`).
fn settled(cx: &mut TestAppContext, told: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, BTreeMap<String, Placed>) {
    let (guard, handle, terminal, view) = chat_window(cx, true, told);
    drawn(cx, handle, &view);
    pass(600);
    let boxes = drawn(cx, handle, &view);
    (guard, handle, terminal, view, boxes)
}

#[gpui_kit::test]
fn the_line_of_finished_tasks_has_air_over_the_strip(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = history(8);
    told.extend(last_turn(2, true));
    let (_guard, _handle, _terminal, _view, boxes) = settled(cx, told);
    let name = last_named(&boxes, "chat-finished-tasks-").unwrap_or_else(|| panic!("the line of the tasks is drawn: {:?}", names_with(&boxes, "chat-")));
    let (line, strip) = (exact(&name), exact("chat-foot-row"));
    assert!(boxes.contains_key("chat-foot-chip-agents"), "the strip shows the tab `Agents`: {:?}", names_with(&boxes, "chat-foot-"));
    assert!(line.1 + line.3 <= strip.1 + strip.3, "the line is the end of the list, over the field: {line:?} {strip:?}");
    let air = strip.1 - (line.1 + line.3);
    assert!(air >= BLOCK_GAP - 0.5, "the line stands {air} points over the strip, where a last row has {BLOCK_GAP} at least: {line:?} over {strip:?}");
    assert!(air >= PLAIN_AIR - 0.5, "and it has the air that the last answer has ({PLAIN_AIR}), not less: {air} points");
}

#[gpui_kit::test]
fn the_last_answer_has_air_over_the_strip_and_it_is_the_number_that_the_line_matches(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = history(8);
    told.extend(last_turn(0, true));
    let (_guard, _handle, _terminal, _view, boxes) = settled(cx, told);
    assert!(last_named(&boxes, "chat-finished-tasks-").is_none(), "no task ended in this turn, so there is no line of them");
    let name = last_named(&boxes, "chat-said-").expect("the last answer is drawn");
    let (said, strip) = (exact(&name), exact("chat-foot-row"));
    assert!(boxes.contains_key("chat-foot-chip-agents"), "the strip shows the tab `Agents`: {:?}", names_with(&boxes, "chat-foot-"));
    let air = strip.1 - (said.1 + said.3);
    assert!(air >= BLOCK_GAP - 0.5, "the last answer stands {air} points over the strip: {said:?} over {strip:?}");
    assert!((air - PLAIN_AIR).abs() <= 1.0, "and what it has is its copy line and the room of the list less the strip: {air} points, {PLAIN_AIR} from the code");
}

#[gpui_kit::test]
fn the_line_of_finished_tasks_has_the_air_of_the_last_answer_over_the_field_where_there_is_no_strip(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let mut told = history(8);
    told.extend(last_turn(2, false));
    let (_guard, _handle, _terminal, _view, boxes) = settled(cx, told);
    let name = last_named(&boxes, "chat-finished-tasks-").unwrap_or_else(|| panic!("the line of the tasks is drawn: {:?}", names_with(&boxes, "chat-")));
    assert!(!boxes.contains_key("chat-foot-row"), "nothing is at work and nothing waits: no strip: {:?}", names_with(&boxes, "chat-foot-"));
    let (line, field) = (exact(&name), exact("chat-field"));
    let air = field.1 - (line.1 + line.3);
    assert!(air >= BLOCK_GAP - 0.5, "the line stands {air} points over the field: {line:?} over {field:?}");
    assert!(air >= STRIP_HANG + S5 - 0.5, "and it has what the last answer has over the field (its copy line and the list's room): {air} points");
}

#[gpui_kit::test]
fn the_line_gives_its_room_up_when_a_row_comes_after_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    // A short Thread, which fits in the pane: the rows stay in sight when the next message is sent and the list pages, so that the same row can be read before and after.
    let mut told = vec![Event::Hello { who: "omp".into(), cwd: "/tmp/proj".into(), ready: true, session: Some("s-omp".into()) }];
    told.extend(last_turn(2, false));
    let (_guard, handle, terminal, view, boxes) = settled(cx, told);
    let name = last_named(&boxes, "chat-finished-tasks-").unwrap_or_else(|| panic!("the line of the tasks is drawn: {:?}", names_with(&boxes, "chat-")));
    let footer = name.replace("chat-finished-tasks-", "chat-footer-");
    let (line, kept) = (exact(&name), exact(&footer));
    assert!(kept.1 + kept.3 >= line.1 + line.3 + STRIP_HANG - 1.0, "the last line keeps the room of a copy line under it: {line:?} in {kept:?}");
    hear(cx, handle, &terminal, &view, vec![message("and now the next thing"), Event::Started]);
    pass(600);
    let boxes = drawn(cx, handle, &view);
    assert!(boxes.contains_key(&name), "the line is still in sight: {:?}", names_with(&boxes, "chat-"));
    let (line, gone) = (exact(&name), exact(&footer));
    assert!(kept.3 - gone.3 >= STRIP_HANG - 1.0, "a row came after the line, and the row of the end of the turn is as high as its line again: {kept:?} was, {gone:?} is");
    let next = boxes.iter().filter(|(name, _)| name.starts_with("msg-box-")).map(|(_, placed)| *placed).max_by(|a, b| a.1.total_cmp(&b.1)).expect("the new question is drawn");
    assert!(next.1 >= line.1 + line.3 && next.1 - (line.1 + line.3) <= STEP + 2.0, "and the new question is a step under the line, not the line's room and a step: {next:?} under {line:?}");
}
