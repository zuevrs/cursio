//! What the settings sheet of the agents other than omp must NEVER do, said as tests that fail the day it does (the owner chose the way that
//! only reads, 2026-10-21): write a byte of any agent's files or make a folder for it, put a control on the page that sets something or
//! offers a way to ask nothing (`bypassPermissions`), tell a running agent that it has what the file says, or start an agent. Each is
//! checked on every one of the seven, in a throwaway home (`agent_sheet::test_home`): no test reads the home of whoever runs it.
//! MENDED to the new fact (the owner's word that Codex's settings are to be set from the window, one agent at a time, Codex first): Codex's page has a
//! control for each key that its card writes, and a press on one writes that key; the other six stay as they were said, and the tests of Codex's
//! controls (that they write that key and no other, and tell nobody) are `agent_sheet_codex`.

use super::agent_sheet::{asked_of_the_mac, boxed, is_open, names, open, resize, said, thread_of};
use super::omp_sheet_kit::click;
use super::*;
use crate::agent_sheet::test_home::TestHome;
use std::path::Path;

/// The seven agents that have a sheet, by the name that their Threads call themselves.
const SEVEN: [&str; 7] = ["Claude Code", "Codex", "Cursor Agent", "OpenCode", "pi", "Gemini CLI", "dsh"];

#[gpui_kit::test]
fn opening_pressing_and_closing_the_sheet_of_each_of_the_seven_writes_no_byte_and_makes_no_file_or_folder(cx: &mut TestAppContext) {
    let home = TestHome::of_all_seven("never");
    let before = home.snapshot();
    assert!(before.len() > 20 && before.values().all(|line| line.contains("changed 1000000000000000000")), "the fixture is as old as it was made: {before:#?}");
    for who in SEVEN {
        let (_guard, handle, _terminal, view) = thread_of(cx, who, &home);
        forget_told();
        resize(cx, handle, 990.0, 900.0);
        open(cx, handle, &view);
        // Each of the two buttons, a press on every line of the page that is in sight (a line is text, and a press on it is nothing), Esc,
        // the close button and the sheet again.
        let (page_x, page_y, page_w, page_h) = boxed(cx, handle, "agent-page");
        for name in names(cx, handle) {
            // The middle of a row of Codex's page is a control that writes (a press on it is `agent_sheet_codex`'s), so its lines of text are pressed
            // by their own names, `agent-value-` and the rest; every other agent's row is a line of text, and is pressed as it was.
            let pressed: &[&str] = if who == "Codex" {
                &["agent-value-", "agent-server-", "agent-rule-", "agent-head-", "agent-file-state", "agent-note", "agent-foot", "agent-title"]
            } else {
                &["agent-row-", "agent-value-", "agent-server-", "agent-rule-", "agent-head-", "agent-file-state", "agent-note", "agent-foot", "agent-title"]
            };
            if !pressed.iter().any(|prefix| name.starts_with(prefix)) {
                continue;
            }
            let (x, y, w, h) = boxed(cx, handle, &name);
            if x < page_x || y < page_y || x + w > page_x + page_w || y + h > page_y + page_h {
                continue;
            }
            click(cx, handle, &name);
            assert!(is_open(cx, handle, &view), "{who}: a press on {name} left the sheet where it was");
        }
        click(cx, handle, "agent-open-folder");
        assert!(is_open(cx, handle, &view), "{who}: the folder is shown by the Finder and the sheet stays");
        if names(cx, handle).iter().any(|name| name == "agent-open-file") {
            click(cx, handle, "agent-open-file");
            assert!(!is_open(cx, handle, &view), "{who}: the file is opened by the Mac and the sheet goes");
            open(cx, handle, &view);
        }
        cx.update_window(handle, |_, window, cx| {
            use gpui_kit::test::TestWindowExt as _;
            window.press("escape", cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        assert!(!is_open(cx, handle, &view), "{who}: Esc puts the sheet away");
        open(cx, handle, &view);
        click(cx, handle, "agent-close");
        assert!(!is_open(cx, handle, &view), "{who}: the close button puts it away");

        assert!(said_so().is_empty(), "{who}: not a word was said to the agent: {:?}", said_so());
        assert_eq!(home.snapshot(), before, "{who}: a file or a folder of the home was written, made or taken away");
    }
    // What the Mac was asked to open is the files and the folders that were read, and nothing made for the purpose: the file in the editor
    // for text (`-t`), the folder in the Finder.
    let asked = asked_of_the_mac(&home);
    assert!(!asked.is_empty());
    for line in &asked {
        let path = line.strip_prefix("-t ").unwrap_or(line);
        assert!(Path::new(path).exists(), "the Mac was asked to open {line}, which is not there");
    }
}

#[gpui_kit::test]
fn the_sheet_of_an_agent_that_has_left_nothing_on_this_computer_makes_nothing_for_it(cx: &mut TestAppContext) {
    for who in SEVEN {
        let home = TestHome::new("never-bare");
        let before = home.snapshot();
        assert_eq!(before.keys().collect::<Vec<_>>(), ["project"], "the home has the project folder and nothing else");
        let (_guard, handle, _terminal, view) = thread_of(cx, who, &home);
        resize(cx, handle, 990.0, 700.0);
        open(cx, handle, &view);
        let report = said(cx, handle, &view);
        assert!(report.contains("settings [") && report.contains("servers []") && report.contains("rules []"), "{who}: a calm sheet that says there is nothing:\n{report}");
        // The buttons are put by where there is nothing to open, and a press on one is not a thing that happens.
        click(cx, handle, "agent-open-folder");
        if names(cx, handle).iter().any(|name| name == "agent-open-file") {
            click(cx, handle, "agent-open-file");
        }
        assert!(is_open(cx, handle, &view), "{who}: a press on a button that is put by leaves the sheet where it is");
        assert_eq!(asked_of_the_mac(&home), Vec::<String>::new(), "{who}: the Mac was asked to open nothing");
        assert_eq!(home.snapshot(), before, "{who}: no folder of the agent was made, and no file");
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_settings(window, cx))).unwrap();
    }
}

/// Every name that the sheet draws, and what each is: the controls that are pressed are `PRESSED`, and the rest are text to read.
const READ_ONLY_NAMES: &[&str] = &[
    "agent-sheet", "agent-page", "agent-title", "agent-head-", "agent-file", "agent-file-state", "agent-file-note", "agent-row-", "agent-value-", "agent-unset",
    "agent-unreadable", "agent-note", "agent-no-servers", "agent-server-", "agent-servers-note", "agent-no-rules", "agent-rule-", "agent-foot",
];
// MENDED to the new fact (build172, C6): the head has a fourth button, `Customize...`, a door to the one place that shows what the agents can
// use (it sets nothing, and a card that is wide enough has it). It was three: the cross and the two doors of the foot.
const PRESSED: &[&str] = &["agent-close", "agent-customize", "agent-open-file", "agent-open-folder"];
/// What only Codex's page has, besides those: the control of each key that its card writes, and `Undo` where there is a change to put back.
const CODEX_WRITES: &str = "agent-sheet-codex-";

#[gpui_kit::test]
fn the_page_has_four_buttons_and_text_and_no_control_that_sets_anything_and_no_way_to_ask_for_no_questions(cx: &mut TestAppContext) {
    let home = TestHome::new("never-controls");
    // A file that says the loosest thing that an agent's file can say. The sheet is to say what the file says, and to offer nothing.
    home.write(".claude/settings.json", "{\"permissions\": {\"defaultMode\": \"bypassPermissions\"}, \"model\": \"opus\"}");
    home.write(".codex/config.toml", "approval_policy = \"never\"\nsandbox_mode = \"danger-full-access\"\n");
    let dangerous = ["bypassPermissions", "bypass", "danger-full-access", "dangerously", "--yolo", "yolo", "skip-permissions", "skip_permissions"];
    for who in SEVEN {
        let (_guard, handle, _terminal, view) = thread_of(cx, who, &home);
        resize(cx, handle, 990.0, 900.0);
        open(cx, handle, &view);
        let drawn = names(cx, handle);
        for name in &drawn {
            let known = PRESSED.contains(&name.as_str())
                || READ_ONLY_NAMES.iter().any(|known| name == known || (known.ends_with('-') && name.starts_with(known)))
                || (who == "Codex" && name.starts_with(CODEX_WRITES));
            assert!(known, "{who}: {name} is a control that the sheet is not to have (it has four buttons and text, and Codex's controls): {drawn:?}");
        }
        for pressed in PRESSED {
            assert!(!drawn.iter().any(|name| name.starts_with(&format!("{pressed}-"))), "{who}: {pressed} is one button: {drawn:?}");
        }
        // What a file says is said as it says it (a person who has set it wants to see that it is set); the sheet has no word of the way to
        // set it for an agent whose file says nothing loose.
        let report = said(cx, handle, &view).to_lowercase();
        if who != "Claude Code" && who != "Codex" {
            for word in dangerous {
                assert!(!report.contains(&word.to_lowercase()), "{who}: its file says nothing loose, and the sheet has the word {word:?}:\n{report}");
            }
        }
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_settings(window, cx))).unwrap();
    }
}

#[gpui_kit::test]
fn a_sheet_over_a_thread_at_work_says_the_next_thread_and_not_that_the_turn_that_runs_has_what_the_file_says(cx: &mut TestAppContext) {
    let home = TestHome::of_all_seven("never");
    let (_guard, handle, terminal, view) = thread_of(cx, "Claude Code", &home);
    // A turn is going on: the message is sent, the agent has begun and is editing.
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: Some("Editing".into()), secs: 2 }], cx)
        });
    })
    .unwrap();
    assert!(cx.update(|cx| terminal.read(cx).chat().is_some_and(|log| log.working.is_some())), "a turn is going on");
    resize(cx, handle, 990.0, 700.0);
    open(cx, handle, &view);
    let report = said(cx, handle, &view);
    assert!(report.ends_with("Cursio changes nothing here: edit a file, and the next Thread has it."), "the foot is the foot, while a turn runs too:\n{report}");
    let tokens: Vec<String> = report.to_lowercase().split(|c: char| !c.is_alphanumeric()).map(str::to_string).collect();
    for claim in ["now", "already", "applied", "immediately", "live", "instantly", "running"] {
        assert!(!tokens.iter().any(|token| token == claim), "the sheet over a Thread at work says {claim:?}: a running agent has what it started with:\n{report}");
    }
    for claim in ["at once", "right away", "takes effect", "is running with", "picks up"] {
        assert!(!report.to_lowercase().contains(claim), "the sheet over a Thread at work says {claim:?}:\n{report}");
    }
}
