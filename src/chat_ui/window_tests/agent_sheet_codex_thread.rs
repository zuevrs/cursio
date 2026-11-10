//! Codex's page over a Thread that has chips of its own: a control whose key the Thread's Mode or level of reasoning stands against says what the Thread
//! uses, a press writes the file and tells the Thread nothing, and a Thread that is at work keeps what it began with. The Thread's options are what the
//! agent sends, in the categories that Codex's card names (`mode`, `thought_level`); the files are a throwaway home's and no Codex runs.

use super::agent_sheet::{boxed, names, open, resize, said, thread_of};
use super::omp_sheet_kit::click;
use super::*;
use crate::agent_sheet::test_home::TestHome;

const FILE: &str = ".codex/config.toml";

/// A file as a person keeps one: the approval and the sandbox set, the network off, a comment.
const KEPT: &str = "# my Codex\napproval_policy = \"on-request\"\nsandbox_mode = \"workspace-write\"\n\n[sandbox_workspace_write]\nnetwork_access = false\n";

fn text_of(home: &TestHome) -> String {
    std::fs::read_to_string(home.path(FILE)).unwrap()
}

fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> bool {
    names(cx, handle).iter().any(|drawn| drawn == name)
}

/// The agent tells its options: its Mode and its level of reasoning, as the chips over the field show them.
fn the_agent_tells_its_options(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>) {
    let items = vec![setting("mode", "Mode", "mode", "acceptEdits", "Accept Edits"), setting("reasoning_effort", "Reasoning", "thought_level", "high", "High")];
    cx.update_window(handle, |_, _, cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items }], cx))).unwrap();
}

/// What the Thread holds for an option, by its id.
fn held(cx: &mut TestAppContext, terminal: &Entity<Terminal>, id: &str) -> String {
    cx.update(|cx| terminal.read(cx).chat().and_then(|log| log.settings.iter().find(|option| option.id == id).map(|option| option.current.clone())).unwrap_or_default())
}

#[gpui_kit::test]
fn a_control_whose_key_a_chip_of_the_thread_stands_against_says_what_the_thread_uses_beside_it(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-thread-uses");
    home.write(FILE, KEPT);
    let (_guard, handle, terminal, view) = thread_of(cx, "Codex", &home);
    the_agent_tells_its_options(cx, handle, &terminal);
    resize(cx, handle, 990.0, 900.0);
    open(cx, handle, &view);
    let report = said(cx, handle, &view);
    // The Mode chip stands against the approval and the sandbox, the level of reasoning against the effort; the network and the model have no chip.
    assert!(
        report.contains("says [approval: This Thread uses Accept Edits; sandbox: This Thread uses Accept Edits; effort: This Thread uses High]"),
        "{report}"
    );
    for name in ["agent-sheet-codex-approval-thread", "agent-sheet-codex-sandbox-thread", "agent-sheet-codex-effort-thread"] {
        assert!(drawn(cx, handle, name), "{name}: {:?}", names(cx, handle));
    }
    for name in ["agent-sheet-codex-network-thread", "agent-sheet-codex-model-thread"] {
        assert!(!drawn(cx, handle, name), "{name} has no chip of the Thread against it");
    }
    // The words stand with the control and never over it: beside it where there is room, under it where there is not, inside the page at 990 and at 330.
    for width in [990.0_f32, 330.0] {
        resize(cx, handle, width, 900.0);
        let page = boxed(cx, handle, "agent-page");
        for key in ["approval", "sandbox", "effort"] {
            let track = boxed(cx, handle, &format!("agent-sheet-codex-{key}"));
            let uses = boxed(cx, handle, &format!("agent-sheet-codex-{key}-thread"));
            let (across, down) = shared(track, uses);
            assert!(across <= 0.5 || down <= 0.5, "{key} at {width}: the words do not lie over the choices: {uses:?} and {track:?}");
            assert!(uses.0 >= page.0 - 0.5 && uses.0 + uses.2 <= page.0 + page.2 + 0.5, "{key} at {width}: the words are inside the page: {uses:?} in {page:?}");
        }
    }
}

#[gpui_kit::test]
fn a_thread_with_no_chip_for_a_key_and_a_sheet_over_no_thread_say_nothing_of_what_a_thread_uses(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-thread-none");
    home.write(FILE, KEPT);
    // The agent has sent no options at all.
    let (_guard, handle, terminal, view) = thread_of(cx, "Codex", &home);
    resize(cx, handle, 990.0, 900.0);
    open(cx, handle, &view);
    assert!(!said(cx, handle, &view).contains("This Thread uses"), "{}", said(cx, handle, &view));
    assert!(names(cx, handle).iter().all(|name| !name.ends_with("-thread")), "{:?}", names(cx, handle));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_settings(window, cx))).unwrap();
    // It sends options that stand against none of the card's keys: a model and a mode of another sort of word, in categories that the card does not name.
    let items = vec![setting("model", "Model", "model", "gpt-5", "GPT-5"), setting("verbosity", "Verbosity", "verbosity", "low", "Low")];
    cx.update_window(handle, |_, _, cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items }], cx))).unwrap();
    open(cx, handle, &view);
    assert!(!said(cx, handle, &view).contains("This Thread uses"), "{}", said(cx, handle, &view));
}

#[gpui_kit::test]
fn a_press_over_a_thread_at_work_writes_the_file_and_tells_the_thread_nothing_and_the_thread_keeps_what_it_began_with(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-thread-works");
    home.write(FILE, KEPT);
    let (_guard, handle, terminal, view) = thread_of(cx, "Codex", &home);
    the_agent_tells_its_options(cx, handle, &terminal);
    // A turn is going on: the message is sent, the agent has begun and is editing.
    cx.update_window(handle, |_, _, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::User { text: "go on".into(), queued: false, files: Vec::new() }, Event::Started, Event::Working { doing: Some("Editing".into()), secs: 2 }], cx)
        });
    })
    .unwrap();
    assert!(cx.update(|cx| terminal.read(cx).chat().is_some_and(|log| log.working.is_some())), "a turn is going on");
    forget_told();
    resize(cx, handle, 990.0, 900.0);
    open(cx, handle, &view);
    click(cx, handle, "agent-sheet-codex-approval-never");
    click(cx, handle, "agent-sheet-codex-sandbox-read-only");
    click(cx, handle, "agent-sheet-codex-effort-xhigh");
    let file = text_of(&home);
    assert!(file.contains("approval_policy = \"never\"") && file.contains("sandbox_mode = \"read-only\"") && file.contains("model_reasoning_effort = \"xhigh\""), "{file}");
    assert!(file.contains("# my Codex"), "{file}");

    // Nobody was told: not the agent, and not the Thread's own options. The turn goes on.
    assert!(said_so().is_empty(), "the page writes the file and tells nobody: {:?}", said_so());
    assert_eq!((held(cx, &terminal, "mode"), held(cx, &terminal, "reasoning_effort")), ("acceptEdits".to_string(), "high".to_string()));
    assert!(cx.update(|cx| terminal.read(cx).chat().is_some_and(|log| log.working.is_some())), "the turn goes on");

    // The sheet says what the Thread has and what the file now says, and which of them a Thread that runs does not take.
    let report = said(cx, handle, &view);
    for says in ["approval=Never", "sandbox=Read only", "effort=Extra high"] {
        assert!(report.contains(says), "{says}:\n{report}");
    }
    assert!(report.contains("approval: This Thread uses Accept Edits \u{b7} Applies to the next Thread"), "{report}");
    assert!(report.contains("effort: This Thread uses High \u{b7} Applies to the next Thread"), "{report}");
    assert!(report.ends_with("foot: Changes here are saved in the file. A Thread that is running keeps what it began with; the next Thread has them."), "{report}");
    // The chips of the Thread are what they were: the sheet is a page over the Thread, and the Thread did not hear it.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_settings(window, cx))).unwrap();
    assert_eq!((held(cx, &terminal, "mode"), held(cx, &terminal, "reasoning_effort")), ("acceptEdits".to_string(), "high".to_string()));
    assert!(said_so().is_empty(), "closing the page tells nobody either: {:?}", said_so());
}

#[gpui_kit::test]
fn what_the_thread_uses_is_read_when_the_sheet_opens_and_a_new_sheet_reads_it_again(cx: &mut TestAppContext) {
    let home = TestHome::new("codex-thread-again");
    home.write(FILE, KEPT);
    let (_guard, handle, terminal, view) = thread_of(cx, "Codex", &home);
    the_agent_tells_its_options(cx, handle, &terminal);
    resize(cx, handle, 990.0, 900.0);
    open(cx, handle, &view);
    assert!(said(cx, handle, &view).contains("effort: This Thread uses High"));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_settings(window, cx))).unwrap();
    // The person picks another level with the chip, the Thread has it, and the sheet that opens next says so.
    let items = vec![setting("mode", "Mode", "mode", "acceptEdits", "Accept Edits"), setting("reasoning_effort", "Reasoning", "thought_level", "low", "Low")];
    cx.update_window(handle, |_, _, cx| terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Settings { items }], cx))).unwrap();
    open(cx, handle, &view);
    assert!(said(cx, handle, &view).contains("effort: This Thread uses Low"), "{}", said(cx, handle, &view));
    assert_eq!(text_of(&home), KEPT, "and the file is as it was: only a press on the page writes it");
}
