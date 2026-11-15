//! The third pass of the audit `night_wire_hostile_agent` (2026-11-15), the window side of the wire: what the window draws when an agent says a long list of
//! models, or a question whose TEXT is megabytes. The second pass bounded the ROWS of a question's card (`ask_long_list`); the model menu and the text of a
//! question were not looked at. Each cell is a frame time (the thread's CPU, in the test program, where this crate is not optimised) and the most memory that the
//! work held at once, and says what it holds to.
//!
//! A list of a hundred thousand models was not drawn at all in this program: every frame of the bar at rest looks at each value (`chat_options::windows_in`), and
//! the menu did not open in thirteen minutes. It is bounded where the list comes in, by the engine (`acp::engine::MOST_CHOICES`, its own tests: `acp::tests::
//! hostile_third_lists`), so what the window is given is the most that it is given: the cell here is that many.

use super::effort_card::without_motion;
use super::*;
use crate::chat::Detail;
use crate::testkit::alloc::peak_of;
use crate::testkit::mutate::thread_cpu_time;
use crate::testkit::slack_for;
use std::time::Duration;

/// What a frame may cost in CPU in the test program, and what the work of one may hold at once.
const FRAME: Duration = Duration::from_secs(2);
const MEMORY: usize = 256 << 20;

fn asked(title: String, details: Vec<Detail>, what: AskKind) -> Vec<Event> {
    vec![
        Event::User { text: "choose".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
        Event::Ask { id: 21, what, title, details, offers: vec!["Left".into(), "Right".into()], shape: chat::Shape::default() },
    ]
}

/// What drawing the card of `events` at 900 points costs: the CPU of the frame, and the most that the work held.
fn drawn_costing(cx: &mut TestAppContext, events: Vec<Event>) -> (Duration, usize, Boxes) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        let ((cpu, boxes), held) = peak_of(|| {
            let began = thread_cpu_time();
            let boxes = drawn_at(window, cx, 900.0);
            (thread_cpu_time().saturating_sub(began), boxes)
        });
        (cpu, held, boxes)
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_question_whose_text_is_megabytes_is_drawn_in_the_time_of_a_frame_and_holds_a_bounded_memory(cx: &mut TestAppContext) {
    let mb = |n: usize| "word ".repeat(n * (1 << 20) / 5);
    let many_lines: String = (0..100_000).map(|n| format!("line {n}\n")).collect();
    // A question is words and is cut (`question_of`); a permission's command is said whole, and so what it holds is the size of its lines: its figures are told
    // and its time is held to a frame, and no bound is put on its memory.
    let cases: Vec<(&str, String, Vec<Detail>, AskKind)> = vec![
        ("a question of one line of 5 MB", mb(5), vec![], AskKind::Question),
        ("a question of a first line and a 5 MB note", format!("Which one?\n{}", mb(5)), vec![], AskKind::Question),
        ("a question of 100,000 short lines", format!("Which one?\n{many_lines}"), vec![], AskKind::Question),
        ("a question of 100,000 paragraphs", (0..100_000).map(|n| format!("Note {n}\n\n")).collect::<String>(), vec![], AskKind::Question),
        ("a permission with a command of 5 MB", "Run it?".to_string(), vec![Detail::Output(format!("$ {}", mb(5)))], AskKind::Permission),
        ("a permission with 100,000 lines of output", "Run it?".to_string(), vec![Detail::Output(format!("$ cargo test\n{many_lines}"))], AskKind::Permission),
    ];
    let mut wrong = Vec::new();
    for (name, title, details, what) in cases {
        let size = title.len() + details.iter().map(|detail| format!("{detail:?}").len()).sum::<usize>();
        let (cpu, held, boxes) = drawn_costing(cx, asked(title, details, what));
        eprintln!("MEASURE ask text | {name} ({size} bytes) | {} ms of CPU, {} KiB at most", cpu.as_millis(), held >> 10);
        if !boxes.contains_key("chat-ask-21") {
            wrong.push(format!("{name}: the card is not drawn"));
        }
        if cpu > slack_for(FRAME) {
            wrong.push(format!("{name}: a frame took {cpu:?} of CPU"));
        }
        if held > MEMORY && what != AskKind::Permission {
            wrong.push(format!("{name}: the work held {} MiB at once for {} MiB of text", held >> 20, size >> 20));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[gpui_kit::test]
fn a_model_menu_of_the_most_models_that_a_window_is_given_opens_and_searches_in_the_time_of_a_frame_and_holds_a_bounded_memory(cx: &mut TestAppContext) {
    // `acp::engine::MOST_CHOICES`, the most values of a setting that the engine hands to a window (`hostile_third_lists` holds the engine to it).
    const MODELS: usize = 2_000;
    let names: Vec<(String, String)> = (0..MODELS).map(|n| (format!("vendor/model-{n}"), format!("Model number {n}"))).collect();
    let list: Vec<(&str, &str, &str, &str)> = names.iter().map(|(value, name)| ("", value.as_str(), name.as_str(), "")).collect();
    let items = vec![models_of(&list, "vendor/model-0"), levels_of("medium")];
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let mut wrong = Vec::new();
    without_motion(cx, |cx| {
        let ((boxes, opened), held) = peak_of(|| {
            let began = thread_cpu_time();
            let boxes = menu_boxes(cx, handle, &terminal, &view, "Claude", &items, chip_of(&items, "model"));
            (boxes, thread_cpu_time().saturating_sub(began))
        });
        eprintln!("MEASURE model menu | {MODELS} models, opening the list | {} ms of CPU, {} KiB at most", opened.as_millis(), held >> 10);
        let rows = names_with(&boxes, "chat-setting-model-").len();
        if rows == 0 || rows > 2_000 {
            wrong.push(format!("the list draws {rows} rows of {MODELS}"));
        }
        if opened > slack_for(FRAME * 2) {
            wrong.push(format!("opening the list took {opened:?} of CPU"));
        }
        if held > MEMORY {
            wrong.push(format!("opening the list held {} MiB at once", held >> 20));
        }
        // A key typed in the list's field: what is searched is all of them, and the list is made again.
        let ((typed, searched), held) = peak_of(|| {
            let began = thread_cpu_time();
            let typed = cx
                .update_window(handle, |_, window, cx| {
                    window.input("1999", cx);
                    drawn_again(window, cx)
                })
                .unwrap();
            (typed, thread_cpu_time().saturating_sub(began))
        });
        eprintln!("MEASURE model menu | {MODELS} models, a search of four digits | {} ms of CPU, {} KiB at most", searched.as_millis(), held >> 10);
        let left = names_with(&typed, "chat-setting-model-").len();
        if left == 0 || left > 2_000 {
            wrong.push(format!("the search draws {left} rows"));
        }
        if searched > slack_for(FRAME * 2) {
            wrong.push(format!("the search took {searched:?} of CPU"));
        }
        if held > MEMORY {
            wrong.push(format!("the search held {} MiB at once", held >> 20));
        }
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
