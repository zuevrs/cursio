//! ONE turn that does thousands of things (b453, `pack_perf_watch`): what the next call of such a turn costs the window, when the turn already
//! holds `calls` of them. An agent on a large task is one turn of hundreds or thousands of edits, and each of them is two updates of the Thread
//! (what the call began, what it ended). The cost of an update must not depend on how many calls the turn has already, so the exponent of the
//! row is the one of a flat line (0), where a loop over the turn on each update would give 1 (a loop of the turn's calls in a loop of its
//! updates is the stream that took a window a second per update in another program, bb #6548).
//!
//! `scale_thread_view`'s `tool_events` row is the other end of it: twenty calls told to a Thread of thousands of EXCHANGES, whose turn is short.
//! Here the Thread is one turn. What each update reads is `ChatView::sync`: the list of rows, and the summary of the conversation, of which the
//! suggestions of the field look for the files that the calls named ON THE DISK (a call of an agent on another computer, or of a file that has
//! been taken away since, names a file that is not there, and a search that goes back over all of them asks the disk a question for each).
//! The sizes are of the log: the engine itself keeps the first 2,000 calls of a turn (`MOST_TOOLS`), and a Thread holds several turns.

use super::omp_field_stays::{Begins, omp_window};
use super::*;
use crate::chat::{Detail, Event};
use crate::scale_audit_tests::events::user;
use crate::testkit::scale::fixed;
use crate::testkit::scratch::Scratch;
use crate::widgets;

/// The paths that the calls edit: the files of a project, edited again and again as an agent does it in a turn of hours.
const FILES: usize = 400;

/// The exponent at which the cost is a flat line for the row: 0 is flat and 1 is a loop over the calls of the turn on each update. The
/// middle is 0.5, and the rows are given room under it for the work that does not depend on the size (the sizes are 16 times apart).
const FLAT: f64 = 0.5;

fn path_of(at: usize) -> String {
    format!("src/area_{}/module_{}.rs", at % 24, at % FILES)
}

/// One call of an agent that edits a file, as the engine tells it: what it began, and what it ended with the lines that it changed.
fn edit(at: usize, root: &str) -> [Event; 2] {
    let (id, path) = (format!("toolu_{at}"), path_of(at));
    let title = format!("Edit {path}");
    let began = Event::ToolBegan { id: id.clone(), title: title.clone(), kind: "edit".into(), parent: None, agent: None, args: None };
    let details = vec![
        Detail::File(format!("{root}/{path}")),
        Detail::Removed(format!("let old_{at} = {at};")),
        Detail::Added(format!("let new_{at} = {at};")),
        Detail::Added(format!("let more_{at} = {};", at + 1)),
    ];
    [began, Event::ToolEnded { id, title, ok: true, details, stopped: false }]
}

fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

/// The conversation is told by hand, and the view is told with it, as the window does it when the pane changes (the observer of `ChatView::new`).
fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, view: &Entity<ChatView>, told: Vec<Event>) {
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&told, cx));
        view.update(cx, |view, cx| {
            view.sync(cx);
            view.note_preview(cx);
            view.come_back_now(cx);
        });
    });
}

struct Pane {
    _guard: WindowGuard,
    _folder: Scratch,
}

/// A Thread that is in the middle of a turn that has `calls` calls, and the work of telling it `MORE` calls, one update at a time (no frame
/// between them: what a frame costs does not depend on the turn, and an update is what is asked here). With `here` the files that the calls edit
/// are in the folder that the Thread works in; without it they are not, as for an agent on another computer.
fn long_turn_work(cx: &TestAppContext, calls: usize, here: bool) -> impl FnOnce() -> Pane {
    const MORE: usize = 150;
    let mut cx = cx.clone();
    let folder = Scratch::new("long-turn-updates");
    let root = folder.path().to_string_lossy().into_owned();
    if here {
        for at in 0..FILES {
            let path = folder.path().join(path_of(at));
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, "fn main() {}\n").unwrap();
        }
    }
    let first = vec![
        Event::Hello { who: "Claude Code".into(), cwd: root.clone(), ready: true, session: Some("s-1".into()) },
        user("edit everything".to_string()),
        Event::Started,
    ];
    let (guard, handle, terminal, view) = omp_window(&mut cx, Begins::New, first);
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(1000.0), px(700.0)));
        window.bounds_changed(cx);
    })
    .unwrap();
    settle(&mut cx, handle);
    let told: Vec<Event> = (0..calls).flat_map(|at| edit(at, &root)).collect();
    hear(&mut cx, &terminal, &view, told);
    settle(&mut cx, handle);
    let more: Vec<[Event; 2]> = (calls..calls + MORE).map(|at| edit(at, &root)).collect();
    move || {
        for call in more {
            for event in call {
                hear(&mut cx, &terminal, &view, vec![event]);
            }
        }
        Pane { _guard: guard, _folder: folder }
    }
}

#[gpui_kit::test]
fn the_calls_of_one_long_turn_cost_the_same_at_its_end_as_at_its_start_where_their_files_are_not_here(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let calls = fixed("thread_view/long_turn_files_gone", 200).grow(|calls| long_turn_work(cx, calls, false));
    println!("{}", calls.line());
    assert!(calls.time < FLAT, "the next call of a turn costs more the longer the turn is (exponent {:.2}, a flat line is 0 and a loop is 1): {}", calls.time, calls.line());
}

#[gpui_kit::test]
fn the_calls_of_one_long_turn_cost_the_same_at_its_end_as_at_its_start_where_their_files_are_here(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let calls = fixed("thread_view/long_turn_files_here", 200).grow(|calls| long_turn_work(cx, calls, true));
    println!("{}", calls.line());
    assert!(calls.time < FLAT, "the next call of a turn costs more the longer the turn is (exponent {:.2}, a flat line is 0 and a loop is 1): {}", calls.time, calls.line());
}
