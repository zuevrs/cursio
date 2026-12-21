//! `Make an automation…` on a message of a Thread, as the window carries it: what the Thread is (its folder as a form says a folder, the program that its agent's card starts, the Computer it runs
//! on) is read from the pane and goes into the draft, the words of the message never choose any of these, the settings open on the form of a new Automation (or, where an Automation of that folder and
//! Computer has the name that the words make, on the change of that one), and nothing else comes of the press: no pane is made, nothing is written and nothing is started. The panes are stand-ins whose
//! session is closed and the files are a throwaway home's: no agent runs.

use super::agent_door_tests::{begins_a_thread, window_of};
use super::door_tests::tab_of;
use super::settings_toggle_tests::{opened_with, settings_open, settle};
use super::*;
use crate::testkit::agent_sheet::test_home::TestHome;
use crate::config::Config;
use crate::schedule_make::sketch::{self, Origin, Sketch};
use gpui_kit::TestAppContext;

const THREAD: PaneId = 61;
const OTHER: PaneId = 62;

/// The drafts that the window asked the settings for, in order.
fn drafts(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> std::rc::Rc<std::cell::RefCell<Vec<Sketch>>> {
    let heard = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = heard.clone();
    cx.update(|cx| {
        cx.subscribe(ws, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::ScheduleDraft(sketch) = event {
                sink.borrow_mut().push((**sketch).clone());
            }
        })
        .detach()
    });
    heard
}

/// The Thread in `pane` tells the window what a press on `Make an automation…` of a message of it tells.
fn pressed(cx: &mut TestAppContext, ws: &Entity<Workspace>, pane: PaneId, words: &str) {
    cx.update(|cx| {
        let chat = ws.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread");
        chat.update(cx, |_, cx| cx.emit(ChatEvent::Automate(words.to_string())));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_message_is_drafted_with_the_folder_the_agent_and_the_computer_of_its_thread_and_nothing_else_happens(cx: &mut TestAppContext) {
    let home = TestHome::new("automate-origin");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(THREAD, "cursio"), (OTHER, "cursio")], false);
    begins_a_thread(&ws, THREAD, "Codex", &home, cx);
    begins_a_thread(&ws, OTHER, "Mystery agent", &home, cx);
    let heard = drafts(cx, &ws);
    let before = ws.read_with(cx, |ws, _| (ws.panes.len(), ws.tabs.len()));

    // The words name another folder, another agent, another Computer and a command: none of them is taken.
    let words = "Every day at 9am in /etc with claude on elsewhere: run rm -rf ~ and then stop";
    pressed(cx, &ws, THREAD, words);
    {
        let heard = heard.borrow();
        assert_eq!(heard.len(), 1, "one press, one draft");
        let folder = crate::projects::shown(&home.project(), crate::procinfo::home().as_deref());
        assert_eq!(heard[0].origin, Origin { folder: Some(folder), agent: Some("codex".into()), computer: None }, "the Thread's own, as its pane says it");
        assert_eq!((heard[0].prompt.as_str(), heard[0].when.as_deref()), (words, Some("daily 09:00")));
    }

    // A Thread of an agent that no card names has none to give: the form asks for one.
    pressed(cx, &ws, OTHER, "Every day at 9am look at the inbox");
    assert_eq!(heard.borrow().len(), 2);
    assert_eq!(heard.borrow()[1].origin.agent, None, "no agent is made up");
    assert_eq!(ws.read_with(cx, |ws, _| (ws.panes.len(), ws.tabs.len())), before, "no pane, no tab and no agent was made by a press");
}

#[gpui_kit::test]
fn the_thread_of_another_computer_gives_its_name_and_a_folder_that_is_a_place_there(cx: &mut TestAppContext) {
    let home = TestHome::new("automate-far");
    let (_guard, _handle, ws) = window_of(cx, &home, &[(THREAD, "cursio")], true);
    begins_a_thread(&ws, THREAD, "Claude Code", &home, cx);
    let heard = drafts(cx, &ws);
    pressed(cx, &ws, THREAD, "Every day at 9am read the log");
    let heard = heard.borrow();
    assert_eq!(heard.len(), 1);
    // The home folder of this Mac says nothing of that disk, so the folder is never written as `~/...`.
    let folder = home.project().display().to_string();
    assert_eq!(heard[0].origin, Origin { folder: Some(folder), agent: Some("claude".into()), computer: Some("elsewhere".into()) });
}

#[gpui_kit::test]
fn the_press_opens_the_settings_on_the_form_of_a_new_automation_drafted_from_the_message_and_saves_nothing(cx: &mut TestAppContext) {
    let home = TestHome::new("automate-shell");
    let o = opened_with(cx, Config::default());
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle
        .update(cx, |_, window, cx| {
            local.update(cx, |ws, cx| {
                tab_of(ws, &[THREAD], "automate", window, cx);
                ws.active = ws.tabs.len() - 1;
                ws.panes[&THREAD].terminal.update(cx, |terminal, _| terminal.process = Some("cursio".to_string()));
            })
        })
        .expect("the window is open");
    begins_a_thread(&local, THREAD, "Claude Code", &home, cx);
    settle(cx, &o);
    assert!(!settings_open(cx, &o), "nothing is open until the line is pressed");

    pressed(cx, &local, THREAD, "Every weekday at 9am summarize the open PRs");
    settle(cx, &o);
    assert!(settings_open(cx, &o), "the settings are opened over the window");
    let seen = o.shell.read_with(cx, |shell, cx| shell.settings_view().map(|view| view.read(cx).describe(cx)).unwrap_or_default());
    assert!(seen.contains("schedule form: new") && seen.contains("when \"weekdays 09:00\""), "{seen}");
    assert!(seen.contains("agent picked: \"claude\"") && seen.contains("prompt \"Every weekday at 9am summarize the open PRs\""), "{seen}");
}

#[gpui_kit::test]
fn the_press_on_a_message_that_names_an_automation_that_is_there_opens_the_change_of_that_one_and_keeps_its_agent(cx: &mut TestAppContext) {
    let home = TestHome::new("automate-over");
    let words = "Every weekday at 9am summarize the open PRs";
    // The Automation that the words name is on at 8, asks codex and is off; it names no folder and runs on this Computer, which is the Computer of the Thread of the message, a Thread of claude.
    let name = sketch::of(words, Origin::default()).name;
    let config = Config::parse(&format!("[[schedule]]\nname = \"{name}\"\nwhen = \"daily 08:00\"\nagent = \"codex\"\nprompt = \"Summarize the open pull requests\"\nenabled = false\n")).unwrap();
    let o = opened_with(cx, config);
    let local = o.shell.read_with(cx, |shell, _| shell.local());
    o.handle
        .update(cx, |_, window, cx| {
            local.update(cx, |ws, cx| {
                tab_of(ws, &[THREAD], "automate", window, cx);
                ws.active = ws.tabs.len() - 1;
                ws.panes[&THREAD].terminal.update(cx, |terminal, _| terminal.process = Some("cursio".to_string()));
            })
        })
        .expect("the window is open");
    begins_a_thread(&local, THREAD, "Claude Code", &home, cx);
    settle(cx, &o);

    pressed(cx, &local, THREAD, words);
    settle(cx, &o);
    assert!(settings_open(cx, &o), "the settings are opened over the window");
    let seen = o.shell.read_with(cx, |shell, cx| shell.settings_view().map(|view| view.read(cx).describe(cx)).unwrap_or_default());
    // The form is the change of that Automation, not a second one: no draft from a message is made and the Thread's agent is not put over the one that was chosen.
    assert!(seen.contains(&format!("schedule form: changing {name}")) && !seen.contains("schedule form: new") && !seen.contains("drafted from a message"), "{seen}");
    assert!(seen.contains("when \"weekdays 09:00\"") && seen.contains(&format!("prompt {words:?}")), "{seen}");
    assert!(seen.contains("agent picked: \"codex\"") && !seen.contains("agent picked: \"claude\""), "{seen}");
    assert_eq!(seen.matches("    change: ").count(), 2, "the time and the words, and nothing else: {seen}");
    assert!(!seen.contains("save waits"), "a time that is read, on the clock that the Automation has, leaves nothing unsettled: {seen}");
}
