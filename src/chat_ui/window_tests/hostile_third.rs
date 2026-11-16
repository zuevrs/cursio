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

/// What drawing the card of `events` at 900 points costs: the CPU of the frame, the most that the work held, and how many lines and bytes of text the card's block was
/// given to lay out (the count of what a frame costs, which is the same on every machine where the CPU of it is not).
fn drawn_costing(cx: &mut TestAppContext, events: Vec<Event>) -> (Duration, usize, Boxes, (usize, usize)) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, events);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask_sync(window, cx));
        let laid_before = crate::chat_ui::ask_card::block_text_laid_out();
        let ((cpu, boxes), held) = peak_of(|| {
            let began = thread_cpu_time();
            let boxes = drawn_at(window, cx, 900.0);
            (thread_cpu_time().saturating_sub(began), boxes)
        });
        let laid = crate::chat_ui::ask_card::block_text_laid_out();
        (cpu, held, boxes, (laid.0 - laid_before.0, laid.1 - laid_before.1))
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_question_whose_text_is_megabytes_is_drawn_in_the_time_of_a_frame_and_holds_a_bounded_memory(cx: &mut TestAppContext) {
    let mb = |n: usize| "word ".repeat(n * (1 << 20) / 5);
    let many_lines: String = (0..100_000).map(|n| format!("line {n}\n")).collect();
    // A question is words and is cut (`question_of`); a permission's command is said whole by its question, and the block that shows its lines draws a line to no more than
    // `MOST_BLOCK_LINE` chars and an ellipsis (`drawn_line`): what the block is given to lay out is COUNTED here, for a frame costs that (five megabytes of it were three
    // seconds of CPU), and the CPU is held to a frame as it was. What a permission holds is the size of its lines, and no bound is put on its memory.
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
        let (cpu, held, boxes, laid) = drawn_costing(cx, asked(title, details, what));
        eprintln!("MEASURE ask text | {name} ({size} bytes) | {} ms of CPU, {} KiB at most, {} bytes of the block laid out in {} lines", cpu.as_millis(), held >> 10, laid.1, laid.0);
        if !boxes.contains_key("chat-ask-21") {
            wrong.push(format!("{name}: the card is not drawn"));
        }
        // Each line of the block is given to lay out as its most and the ellipsis (three bytes), whatever the text was.
        if laid.1 > laid.0 * (crate::chat_ui::ask_card::MOST_BLOCK_LINE + 3) {
            wrong.push(format!("{name}: the block was given {} bytes to lay out in {} lines, of a text of {size}", laid.1, laid.0));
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

/// What the model menu costs over `count` models in a window that has drawn a menu before: the CPU and the most held to open it, the rows it draws, one frame
/// of it as it stands, and a key typed in its field.
struct MenuCosts {
    rows: usize,
    open: Duration,
    open_held: usize,
    frame: Duration,
    found: usize,
    search: Duration,
    search_held: usize,
}

fn menu_costing(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, count: usize) -> MenuCosts {
    let names: Vec<(String, String)> = (0..count).map(|n| (format!("vendor/model-{n}"), format!("Model number {n}"))).collect();
    let list: Vec<(&str, &str, &str, &str)> = names.iter().map(|(value, name)| ("", value.as_str(), name.as_str(), "")).collect();
    let items = vec![models_of(&list, "vendor/model-0"), levels_of("medium")];
    let ((boxes, open), open_held) = peak_of(|| {
        let began = thread_cpu_time();
        let boxes = menu_boxes(cx, handle, terminal, view, "Claude", &items, chip_of(&items, "model"));
        (boxes, thread_cpu_time().saturating_sub(began))
    });
    // One frame of the menu as it stands (`drawn_again` draws two).
    let frame = cx
        .update_window(handle, |_, window, cx| {
            let began = thread_cpu_time();
            drawn_again(window, cx);
            thread_cpu_time().saturating_sub(began) / 2
        })
        .unwrap();
    // A key typed in the list's field: what is searched is all of them, and the list is made again.
    let ((typed, search), search_held) = peak_of(|| {
        let began = thread_cpu_time();
        let typed = cx
            .update_window(handle, |_, window, cx| {
                window.input("1999", cx);
                drawn_again(window, cx)
            })
            .unwrap();
        (typed, thread_cpu_time().saturating_sub(began))
    });
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    MenuCosts { rows: names_with(&boxes, "chat-setting-model-").len(), open, open_held, frame, found: names_with(&typed, "chat-setting-model-").len(), search, search_held }
}

#[gpui_kit::test]
fn a_model_menu_of_the_most_models_that_a_window_is_given_costs_a_bounded_time_and_memory_to_open_and_to_search(cx: &mut TestAppContext) {
    // `acp::engine::MOST_CHOICES`, the most values of a setting that the engine hands to a window (`hostile_third_lists` holds the engine to it). Every frame
    // of the bar at rest and of the menu asks `chat_options::windows_in` for the models that are listed twice, which makes the same look at the value of a
    // choice again for every other choice (it was most of the CPU in a profile of this cell): the square of the list in this program, where this crate is not
    // optimised and a list ten times as long is a hundred times the time. The shipped build takes the repeated look out of the loop (a copy of the function took
    // 110 ms for 2,040 values at opt-level 0 and 68 us at opt-level 3), so what a person meets there is not measured here; the menu draws every row either way.
    // What is held to is the cost that a list of this many adds to a menu of a few, in a window that has drawn one before (the first menu of a window makes what
    // a window has once): the bounds are three times the worst of the runs, and a cap that is raised shows here. The measured cost is in the report.
    const MODELS: usize = 2_000;
    const FEW: usize = 20;
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let mut wrong = Vec::new();
    without_motion(cx, |cx| {
        menu_costing(cx, handle, &terminal, &view, FEW);
        let few = menu_costing(cx, handle, &terminal, &view, FEW);
        let most = menu_costing(cx, handle, &terminal, &view, MODELS);
        for (count, costs) in [(FEW, &few), (MODELS, &most)] {
            eprintln!(
                "MEASURE model menu | {count} models | opening the list {} ms of CPU and {} KiB at most, a frame of it {} ms, a search of four digits {} ms of CPU and {} KiB at most, {} rows drawn and {} after the search",
                costs.open.as_millis(),
                costs.open_held >> 10,
                costs.frame.as_millis(),
                costs.search.as_millis(),
                costs.search_held >> 10,
                costs.rows,
                costs.found
            );
        }
        if most.rows == 0 || most.rows > MODELS || most.found == 0 || most.found > MODELS {
            wrong.push(format!("the list draws {} rows of {MODELS} and {} after the search", most.rows, most.found));
        }
        let (open, search) = (most.open.saturating_sub(few.open), most.search.saturating_sub(few.search));
        if open > slack_for(Duration::from_secs(30)) {
            wrong.push(format!("{MODELS} models added {open:?} of CPU to opening the list"));
        }
        if search > slack_for(Duration::from_secs(30)) {
            wrong.push(format!("{MODELS} models added {search:?} of CPU to a search"));
        }
        if most.open_held > few.open_held + (512 << 20) {
            wrong.push(format!("opening the list held {} MiB at once", most.open_held >> 20));
        }
        if most.search_held > few.search_held + (128 << 20) {
            wrong.push(format!("the search held {} MiB at once", most.search_held >> 20));
        }
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
