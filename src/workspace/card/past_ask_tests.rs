//! The list of tabs asks the agents that keep no file of their sessions when a project comes up (his A1248f: «когда я запустил дсх тред - у меня подтянулись еще и все дсх сессии - не понятно
//! почему не сразу?»): each agent that is due is asked for the project in front, once, in the background and with no panel open; not again within ten minutes; Cursor Agent is left to the panel
//! and the click, for its program is the unified one and bills the person's account. While an agent is asked for a project for the first time a quiet line under the rows says so. No real
//! agent is run: a program that a test starts is refused (`asked::run_list`), and nothing here names one.

use super::past_rows_tests::{column, sessions_of};
use super::session_archive_tests::{ROOT, settle};
use super::*;
use crate::workspace::popover_kit::drawn;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// An agent of a person's own that is asked by itself: its program is not one that a package runner fetches.
fn by_itself(name: &str, program: &str) -> crate::agents::Agent {
    crate::agents::Agent { name: name.to_string(), command: format!("\"$CURSIO_BIN\" acp --name \"{name}\" -- {program}"), listed: true, twin: None }
}

/// Frames and reads until what the first frames started has ended: the first read of what the agents said ran before the agents were set by hand, and the list asks only after a read of the
/// ones that are there (`card_hear`), which the next frame starts.
fn rounds(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    for _ in 0..4 {
        settle(cx, handle);
        cx.run_until_parked();
    }
    settle(cx, handle);
}

/// A job that never ends, for the place of an agent that is still being asked.
fn pending(ws: &mut Workspace, name: &str, cx: &mut Context<Workspace>) {
    let task = cx.spawn(async move |_this, _cx| std::future::pending::<()>().await);
    ws.files.card.asking.push(Asking { name: name.to_string(), root: PathBuf::from(ROOT), _task: task });
}

#[test]
fn the_words_of_the_quiet_line_name_each_agent_that_is_asked() {
    assert_eq!(reading_words(&["dsh".to_string()]), "Reading dsh sessions\u{2026}");
    assert_eq!(reading_words(&["dsh".to_string(), "OpenCode".to_string()]), "Reading dsh, OpenCode sessions\u{2026}");
}

#[gpui_kit::test]
fn the_list_asks_each_agent_that_is_due_for_the_project_in_front_once_and_never_cursor_agent(cx: &mut TestAppContext) {
    assert!(!crate::widgets::deterministic_clock(), "this test needs a run whose clock is not the golden's: `card_ask_due` does nothing in one");
    let (_guard, handle, view) = column(cx, false, sessions_of("ask-list", 2));
    let root = PathBuf::from(ROOT);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.candidates = vec![by_itself("Alpha agent", "alpha-agent"), by_itself("Cursor Agent", "cursor-agent")];
            ws.found = ["alpha-agent", "cursor-agent"].iter().map(|program| program.to_string()).collect();
            // What an open panel heard is not here: no door was used.
            ws.files.card.heard = None;
            cx.notify();
        })
    });
    // The first frame starts the read of what was kept (`earlier_follow`, in the background); the asking follows it.
    rounds(cx, handle);
    assert!(!view.read_with(cx, |ws, _| ws.files.sessions.open), "no door to the sessions was used");
    let (alpha, cursor) = view.read_with(cx, |ws, _| {
        let tried = &ws.files.card.tried;
        (tried.get(&("Alpha agent".to_string(), root.clone())).copied(), tried.get(&("Cursor Agent".to_string(), root.clone())).copied())
    });
    let alpha = alpha.expect("the agent that keeps no file was asked for the project in front, with no panel open");
    assert!(cursor.is_none(), "Cursor Agent is not asked behind a person's back: the panel and a click ask it");
    // More frames, and more reads: it is not asked again within the ten minutes, whatever it said.
    for _ in 0..3 {
        cx.run_until_parked();
        settle(cx, handle);
    }
    let again = view.read_with(cx, |ws, _| ws.files.card.tried.get(&("Alpha agent".to_string(), root.clone())).copied());
    assert_eq!(again, Some(alpha), "one start, not one for each frame");
    // Cursor Agent is one the panel would ask by itself: it is the list alone that leaves it out.
    let asked_by_the_panel = view.read_with(cx, |ws, _| ws.card_askers().into_iter().any(|asker| asker.name == "Cursor Agent" && !asker.on_click));
    assert!(asked_by_the_panel, "the panel asks Cursor Agent by itself");
    cx.update(|cx| view.update(cx, |ws, cx| ws.card_ask_due(&root, Ask::Door, cx)));
    assert!(view.read_with(cx, |ws, _| ws.files.card.tried.contains_key(&("Cursor Agent".to_string(), root.clone()))), "and a door to the sessions still does");
}

#[gpui_kit::test]
fn the_list_asks_nobody_for_a_project_whose_answer_is_fresh_and_nobody_at_all_under_the_golden_clock(cx: &mut TestAppContext) {
    let told = asked::Said { agent: String::new(), id: "fresh-1".to_string(), cwd: ROOT.to_string(), title: Some("Said a moment ago".to_string()), at: Some(asked::unix_now() - 60) };
    let kept = asked::Cache { agent: "Fresh agent".to_string(), root: ROOT.to_string(), machine: None, when: asked::unix_now(), sessions: vec![told] };
    asked::save(&crate::config::data_dir(), &kept).expect("the answer is kept");
    let (_guard, handle, view) = column(cx, false, sessions_of("ask-fresh", 2));
    let root = PathBuf::from(ROOT);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.candidates = vec![by_itself("Fresh agent", "fresh-agent")];
            ws.found = ["fresh-agent".to_string()].into_iter().collect();
            ws.files.card.heard = None;
            cx.notify();
        })
    });
    rounds(cx, handle);
    view.read_with(cx, |ws, _| {
        assert!(ws.files.card.asking.is_empty(), "an answer that is ten minutes old at the most is believed: nothing starts");
        assert!(!ws.files.card.tried.contains_key(&("Fresh agent".to_string(), root.clone())), "and nothing was even tried");
    });
}

#[gpui_kit::test]
fn a_quiet_line_says_which_agents_are_asked_for_the_first_time_and_goes_when_they_have_answered(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, sessions_of("ask-line", 2));
    let root = PathBuf::from(ROOT);
    settle(cx, handle);
    assert!(drawn(cx, handle, "side-past-reading").is_empty(), "nobody is asked: no line");
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            pending(ws, "dsh", cx);
            cx.notify();
        })
    });
    settle(cx, handle);
    assert_eq!(drawn(cx, handle, "side-past-reading"), ["side-past-reading"], "dsh is asked for the first time: the line is under the rows");
    assert_eq!(view.read_with(cx, |ws, _| ws.reading_agents(&root)), ["dsh"]);
    // Its answer came: it is kept for the project, and the agent is no longer asked.
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.files.card.asking.clear();
            cx.notify();
        })
    });
    settle(cx, handle);
    assert!(drawn(cx, handle, "side-past-reading").is_empty(), "no line once it has answered");
}

#[gpui_kit::test]
fn the_line_stands_for_a_project_that_has_no_row_yet_and_not_for_an_agent_that_is_asked_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = column(cx, false, Vec::new());
    let root = PathBuf::from(ROOT);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            pending(ws, "OpenCode", cx);
            cx.notify();
        })
    });
    settle(cx, handle);
    assert_eq!(drawn(cx, handle, "side-past-reading"), ["side-past-reading"], "a project with no session of its own still says that its agents are being asked");
    // OpenCode said something for this project before: asked again, it is asked without a word.
    let kept = asked::Cache { agent: "OpenCode".to_string(), root: ROOT.to_string(), machine: None, when: asked::unix_now().saturating_sub(3600), sessions: Vec::new() };
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.files.card.heard = Some(Heard { id: 1, root: root.clone(), roots: Vec::new(), of: vec!["OpenCode".to_string()], caches: vec![kept], at: Instant::now() });
            cx.notify();
        })
    });
    settle(cx, handle);
    assert!(drawn(cx, handle, "side-past-reading").is_empty(), "its rows are there already: the new ones come in without a word");
    assert!(view.read_with(cx, |ws, _| ws.reading_agents(&root)).is_empty());
}
