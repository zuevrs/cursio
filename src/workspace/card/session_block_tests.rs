//! The Sessions panel after build164 (the owner's A608: "I do not understand why these buttons are in the Sessions block"): what the window
//! draws for the agents that it asks, and what it keeps and says of what they answered. The rules are with their code (`asked`,
//! `session_rows`, `session_tail`); these say what the window does.

use super::session_archive_tests::{ROOT, panel, past, settle};
use super::*;
use crate::workspace::popover_kit::{drawn, spots};
use gpui_kit::{Entity, TestAppContext};

/// An agent of a person's own that a package runner fetches: its line, `Load`, is asked only when it is pressed.
fn fetched() -> crate::agents::Agent {
    crate::agents::Agent { name: "Fetched".to_string(), command: "\"$CURSIO_BIN\" acp --name \"Fetched\" -- npx fetched-agent".to_string(), listed: true, twin: None }
}

/// The stops that a key walks to at the foot of the list.
fn stops(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Vec<Tail> {
    let root = PathBuf::from(ROOT);
    cx.update(|cx| view.update(cx, |ws, cx| ws.sessions_tail(&root, cx)))
}

#[gpui_kit::test]
fn the_panel_draws_no_load_row_for_the_agents_whose_sessions_are_files_and_keeps_the_row_of_a_persons_own_agent(cx: &mut TestAppContext) {
    let list = vec![past("block-1", "Fix the loader", 60), past("block-2", "Write the changelog", 120)];
    let (_guard, handle, view) = panel(cx, 380.0, list);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            // A computer with Node, and with the agents whose sessions are files (the adapters that Claude Code, Codex and pi run through
            // are fetched by `npx`), and a person's own agent that `npx` fetches.
            let mut candidates = crate::agents::candidates(&crate::config::Config::default());
            candidates.push(fetched());
            ws.candidates = candidates;
            ws.found = ["npx", "claude", "codex", "omp", "pi"].iter().map(|program| program.to_string()).collect();
            cx.notify();
        })
    });
    settle(cx, handle);
    let boxes = spots(cx, handle, "session-");
    let asks: Vec<&String> = boxes.keys().filter(|name| name.starts_with("session-ask")).collect();
    assert_eq!(asks, ["session-ask-0"], "ONE `Load` row, and it is the line of the person's own agent: {boxes:?}");
    assert_eq!(stops(cx, &view), [Tail::Ask("Fetched".to_string())], "and that is the one stop of a key under the last session");
    let others: Vec<String> = view.read_with(cx, |ws, _| ws.card_askers().into_iter().map(|asker| asker.name).collect());
    assert_eq!(others, ["Fetched"], "no other agent is asked on this computer, by itself or by a click");
    assert_eq!(drawn(cx, handle, "session-ask-").len(), 1);
}

// ---- s3
use gpui_kit::test::TestWindowExt as _;

/// `count` sessions of Claude Code, the newest first as a read gives them, each with an id of its own (the marks of a test run are one file
/// for the whole process).
fn many(tag: &str, count: usize) -> Vec<sessions::Past> {
    (0..count).map(|n| past(&format!("{tag}-{n}"), &format!("Session {tag} {n}"), 60 + n as u64)).collect()
}

/// How many sessions the panel lists under the days: the rows that are drawn, which `More sessions` has let through.
fn listed(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    let root = PathBuf::from(ROOT);
    cx.update(|cx| view.update(cx, |ws, cx| ws.shown_earlier_rows(&root, cx).len()))
}

#[gpui_kit::test]
fn a_panel_that_was_open_before_shows_its_last_list_in_the_first_frame(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 380.0, many("last", 4));
    settle(cx, handle);
    assert!(drawn(cx, handle, "state-sessions-loading").is_empty(), "the panel of the test has its list");
    // Shut, and open again as a press on the Sessions button does: the list that was read is in the first frame and not a block that says
    // that it is reading (it is read again behind it, and what that finds takes its place).
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.files.sessions.open = false;
            ws.card_open(View::Sessions, window, cx);
        })
    })
    .expect("the window is open");
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
    assert!(drawn(cx, handle, "state-sessions-loading").is_empty(), "no block of one word at the open");
    assert_eq!(listed(cx, &view), 4, "the list of the last read is what the panel draws");
}

// ---- s4
use super::session_archive_tests::read_again;
use crate::workspace::popover_kit::click;

/// What the harness's `describe` says of the panel at the left, after the frames of the list: the lines that scripts read.
fn card_says(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        let mut out = String::new();
        view.read(cx).card_describe(View::Sessions, &mut out, cx);
        out
    })
}

#[gpui_kit::test]
fn a_list_that_hit_its_bound_says_so(cx: &mut TestAppContext) {
    // A read of one project keeps the newest 200: when it kept as many as that, it stopped there, and older sessions are not in the list.
    let (_guard, handle, view) = panel(cx, 380.0, many("cut", session_rows::READ_PROJECT));
    settle(cx, handle);
    assert_eq!(drawn(cx, handle, "state-sessions-cut"), ["state-sessions-cut"], "the last row says that the read stopped");
    assert!(card_says(cx, &view).contains("sessions cut: Newest 200 shown\n"), "{}", card_says(cx, &view));
    // One fewer and the read did not stop at its bound: nothing to say.
    read_again(cx, &view, many("cut", session_rows::READ_PROJECT - 1));
    settle(cx, handle);
    assert!(drawn(cx, handle, "state-sessions-cut").is_empty(), "a list that ended by itself says nothing of its size");
    assert!(!card_says(cx, &view).contains("sessions cut:"), "{}", card_says(cx, &view));
}

#[gpui_kit::test]
fn show_fewer_folds_the_list_back(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 380.0, many("fold", 15));
    settle(cx, handle);
    assert_eq!(listed(cx, &view), 12, "twelve are listed and the rest wait behind `More sessions`");
    assert_eq!(drawn(cx, handle, "session-more"), ["session-more"]);
    assert!(drawn(cx, handle, "session-fewer").is_empty(), "there is nothing to fold back yet");
    click(cx, handle, "session-", "session-more");
    assert_eq!(listed(cx, &view), 15, "a press lists them all");
    assert!(drawn(cx, handle, "session-more").is_empty());
    assert_eq!(drawn(cx, handle, "session-fewer"), ["session-fewer"], "and the row that said more says `Show fewer`");
    click(cx, handle, "session-", "session-fewer");
    assert_eq!(listed(cx, &view), 12, "`Show fewer` folds the list back to its first twelve");
    assert_eq!(drawn(cx, handle, "session-more"), ["session-more"], "and `More sessions` is there again");
    assert!(drawn(cx, handle, "session-fewer").is_empty());
}

#[test]
fn the_words_of_the_cut_say_the_bound_and_nothing_of_how_many_there_are() {
    assert_eq!(cut_words(200), "Newest 200 shown");
    assert_eq!(cut_words(240), "Newest 240 shown");
}

/// A key pressed where the keyboard is, and the frames after it.
fn press_key(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, keystroke: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.press(keystroke, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
}

/// What the list has picked, as a place in the walk.
fn pick(cx: &mut TestAppContext, view: &Entity<Workspace>) -> usize {
    cx.update(|cx| view.read(cx).files.card.session_pick)
}

#[gpui_kit::test]
fn a_key_folds_the_list_back_with_show_fewer_and_the_ring_goes_to_more_sessions(cx: &mut TestAppContext) {
    // Fifteen sessions: twelve show, and `More sessions (3)` lists the rest.
    let (_guard, handle, view) = panel(cx, 244.0, many("keyfold", 15));
    spots(cx, handle, "session-");
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.focus_sessions_panel(window, cx))).expect("the window is open");
    cx.run_until_parked();
    // The walk: twelve sessions, then the one row that says More. Enter lists the rest.
    press_key(cx, handle, "end");
    assert_eq!(pick(cx, &view), 12, "End goes to the last stop, `More sessions`");
    press_key(cx, handle, "enter");
    assert_eq!(listed(cx, &view), 15, "Enter listed the rest");
    // The same stop is now `Show fewer`, under the fifteenth session: it is in the walk, and the ring can be on it.
    press_key(cx, handle, "end");
    assert_eq!(pick(cx, &view), 15, "End goes to `Show fewer`, which is under the last of the fifteen");
    let boxes = spots(cx, handle, "session-");
    let ring = boxes.get("session-ringed").copied().expect("the stop has the ring");
    assert_eq!(ring[1], boxes["session-fewer"][1], "the ring is on `Show fewer`: {boxes:?}");
    // Enter folds the list back, and the ring goes with the row: it is on `More sessions`, where the folded rows began.
    press_key(cx, handle, "enter");
    assert_eq!(listed(cx, &view), 12, "Enter folded the list back to its first twelve");
    assert_eq!(pick(cx, &view), 12, "the ring is on the place where the folded rows began");
    let boxes = spots(cx, handle, "session-");
    assert_eq!(boxes.get("session-ringed").map(|ring| ring[1]), Some(boxes["session-more"][1]), "and that is `More sessions`: {boxes:?}");
}

// ---- s6
/// An agent of a person's own that is asked by itself: its program is not one that a package runner fetches.
fn by_itself(name: &str, program: &str) -> crate::agents::Agent {
    crate::agents::Agent { name: name.to_string(), command: format!("\"$CURSIO_BIN\" acp --name \"{name}\" -- {program}"), listed: true, twin: None }
}

#[test]
fn the_words_of_the_failed_line_name_every_agent_that_did_not_tell() {
    assert_eq!(failed_words(&["Cursor Agent"]), "Couldn\u{2019}t load Cursor Agent sessions");
    assert_eq!(failed_words(&["Cursor Agent", "OpenCode"]), "Couldn\u{2019}t load Cursor Agent, OpenCode sessions");
}

#[gpui_kit::test]
fn two_failed_agents_are_one_line_and_are_not_asked_again_by_themselves(cx: &mut TestAppContext) {
    assert!(!crate::widgets::deterministic_clock(), "this test needs a run whose clock is not the golden's: `card_ask_due` does nothing in one");
    let (_guard, handle, view) = panel(cx, 380.0, many("failed", 3));
    let root = PathBuf::from(ROOT);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.candidates = vec![by_itself("Alpha agent", "alpha-agent"), by_itself("Beta agent", "beta-agent")];
            ws.found = ["alpha-agent", "beta-agent"].iter().map(|program| program.to_string()).collect();
            // Both were asked a long while ago (the ten minutes are over) and neither said anything.
            let long_ago = Instant::now().checked_sub(asked::EVERY + Duration::from_secs(60)).expect("the clock has run for ten minutes");
            for name in ["Alpha agent", "Beta agent"] {
                ws.files.card.tried.insert((name.to_string(), root.clone()), long_ago);
                ws.files.card.unsaid.insert((name.to_string(), root.clone()), "first try".to_string());
            }
            cx.notify();
        })
    });
    settle(cx, handle);
    // ONE line for both, and ONE Retry on it.
    assert_eq!(drawn(cx, handle, "state-sessions-ask-failed"), ["state-sessions-ask-failed"], "one line says that they did not tell");
    assert_eq!(drawn(cx, handle, "sessions-retry-failed"), ["sessions-retry-failed"], "and it has one Retry");
    let said = card_says(cx, &view);
    assert!(said.contains("sessions failed: Couldn\u{2019}t load Alpha agent, Beta agent sessions\n"), "{said}");
    // The ten minutes are over, and a failed agent is not asked again for that: nothing starts by itself.
    cx.update(|cx| view.update(cx, |ws, cx| ws.card_ask_due(&root, cx)));
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.asking.len()), 0, "an agent that did not tell is asked again by Retry or at an open, not by the clock");
    // Retry asks them both: each is being asked, or has said again (and then it is not what it said the first time).
    click(cx, handle, "sessions-retry", "sessions-retry-failed");
    view.read_with(cx, |ws, _| {
        for name in ["Alpha agent", "Beta agent"] {
            let asking = ws.files.card.asking.iter().any(|asking| asking.name == name);
            let again = ws.files.card.unsaid.get(&(name.to_string(), root.clone())).is_some_and(|why| why != "first try");
            assert!(asking || again, "{name} was asked again by Retry");
        }
    });
}

#[gpui_kit::test]
fn a_failed_agent_is_asked_again_when_the_panel_is_opened_again_though_the_answers_were_read_a_moment_ago(cx: &mut TestAppContext) {
    assert!(!crate::widgets::deterministic_clock(), "this test needs a run whose clock is not the golden's: `card_ask_due` does nothing in one");
    let (_guard, handle, view) = panel(cx, 380.0, many("reopen", 3));
    let root = PathBuf::from(ROOT);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.candidates = vec![by_itself("Alpha agent", "alpha-agent")];
            ws.found = ["alpha-agent".to_string()].into_iter().collect();
            ws.files.card.unsaid.insert(("Alpha agent".to_string(), root.clone()), "first try".to_string());
            // What the agents answered is read for this agent now, so that the answers are fresh when the panel is opened again.
            ws.card_follow(cx);
        })
    });
    cx.run_until_parked();
    settle(cx, handle);
    let heard_of = view.read_with(cx, |ws, _| ws.files.card.heard.as_ref().map(|heard| heard.of.clone()));
    assert_eq!(heard_of, Some(vec!["Alpha agent".to_string()]), "the answers were read for the agent that did not tell");
    assert_eq!(drawn(cx, handle, "state-sessions-ask-failed"), ["state-sessions-ask-failed"], "and the line says that it did not tell");
    assert_eq!(view.read_with(cx, |ws, _| ws.files.card.asking.len()), 0, "it is not asked again by the clock");
    // Shut, and open again at once: the answers that were read are believed, and the open asks the agent that did not tell all the same.
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.files.sessions.open = false;
            ws.card_open(View::Sessions, window, cx);
        })
    })
    .expect("the window is open");
    cx.run_until_parked();
    view.read_with(cx, |ws, _| {
        let asking = ws.files.card.asking.iter().any(|asking| asking.name == "Alpha agent");
        let again = ws.files.card.unsaid.get(&("Alpha agent".to_string(), root.clone())).is_some_and(|why| why != "first try");
        assert!(asking || again, "the agent that did not tell was asked again by the open");
    });
}

// ---- s8
#[test]
fn the_words_of_the_all_folders_line_name_one_two_or_three_agents_in_the_right_number() {
    let names = |list: &[&str]| list.iter().map(|name| name.to_string()).collect::<Vec<_>>();
    assert_eq!(scope_words(&names(&["dsh"])), "dsh shows only the folders you opened here");
    assert_eq!(scope_words(&names(&["Cursor Agent", "OpenCode"])), "Cursor Agent and OpenCode show only the folders you opened here");
    assert_eq!(scope_words(&names(&["Cursor Agent", "OpenCode", "dsh"])), "Cursor Agent, OpenCode and dsh show only the folders you opened here");
}

#[gpui_kit::test]
fn all_folders_names_the_agents_that_only_know_the_opened_folders(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 380.0, many("scope", 3));
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.candidates = vec![by_itself("Alpha agent", "alpha-agent"), by_itself("Beta agent", "beta-agent")];
            ws.found = ["alpha-agent", "beta-agent"].iter().map(|program| program.to_string()).collect();
            cx.notify();
        })
    });
    settle(cx, handle);
    // The project's own list has no such line: it is the folder that was asked about.
    assert!(drawn(cx, handle, "state-sessions-scope").is_empty(), "the project's list is the folder that the agents were asked about");
    // All folders: they cannot say more than the folders that were opened here, and the list says so.
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.files.card.all_folders = true;
            ws.files.card.set_test_earlier(PathBuf::from(ROOT), many("scope", 3));
            cx.notify();
        })
    });
    settle(cx, handle);
    assert_eq!(drawn(cx, handle, "state-sessions-scope"), ["state-sessions-scope"], "one quiet line under the list");
    let said = card_says(cx, &view);
    assert!(said.contains("sessions scope: Alpha agent and Beta agent show only the folders you opened here\n"), "{said}");
}
