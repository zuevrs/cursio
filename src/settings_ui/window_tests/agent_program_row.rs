//! The line `Program and flags` at the foot of the page of one agent (`agent_page::texts`): a field for the program that starts the agent and its flags (`[agent_program]`), `Use` and `Reset`, and
//! what starts the agent under them. It stands at the foot of the page of every agent, the one that is not here too, which is the agent that it is for, in the fold of the page (More), which these tests open. What a press picks is heard from the
//! window; nothing is written and no agent is run.

use super::agent_page::{open_agent_program, pick, pick_open, set_config, the_page};
use super::*;
use crate::catalogue::State;

fn names(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().collect()
}

/// What the field of the program holds.
fn typed(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> String {
    cx.update_window(handle, |_, _, cx| view.read(cx).catalogue.texts.program.read(cx).text().to_string()).expect("the window is open")
}

fn type_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_catalogue("agent-program", text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_line_stands_at_the_foot_of_the_page_of_an_agent_that_is_not_here_and_of_one_that_is(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-program-foot", &[("grok", State::NotFound)]);
    let boxes = pick_open(cx, handle, &view, "grok");
    assert!(boxes.has("agent-page-program") && boxes.has("agent-page-program-field") && boxes.has("agent-page-program-use"), "{:?}", names(&boxes));
    assert!(!boxes.has("agent-page-program-reset"), "nothing is saved, so there is nothing to take out: {:?}", names(&boxes));
    let (command, program) = (boxes.at("agent-page-command"), boxes.at("agent-page-program"));
    // Mended to the new fact: the program line is the first row of the group `Program and models`, and the row of the homepage and the command comes after it.
    assert!(command.y >= program.bottom() - 0.5, "the buttons of the foot are under the line: {command:?} {program:?}");
    assert!(said(cx, &view).contains("    program line: none\n"), "{}", said(cx, &view));
    // Mended to the new fact (the calm More): on the page of an agent that is here the field is behind a fold of its own, `Program and flags`, which says what starts the agent and is shut until a
    // press opens it; the page of an agent that is not here keeps the field in sight, for it is how a program that is off the PATH is told.
    let boxes = pick_open(cx, handle, &view, "codex");
    assert!(boxes.has("settings-advanced-agent-program") && !boxes.has("agent-page-program-field"), "{:?}", names(&boxes));
    let boxes = open_agent_program(cx, handle, &view);
    let (frame, program) = (boxes.at("agent-page-frame-cursio"), boxes.at("agent-page-program"));
    assert!(boxes.has("agent-page-program-field") && boxes.has("agent-page-program-use"), "{:?}", names(&boxes));
    assert!(program.y >= frame.bottom() - 0.5, "the foot is under the frames: {frame:?} {program:?}");
}

#[gpui_kit::test]
fn the_fold_of_the_program_of_an_agent_that_is_here_is_shut_until_a_press_and_open_where_a_line_is_saved(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-program-fold", &[]);
    let shut = pick_open(cx, handle, &view, "codex");
    assert!(shut.has("settings-advanced-agent-program") && !shut.has("agent-page-program-field") && !shut.has("agent-page-program-use"), "{:?}", names(&shut));
    // A press on its row opens it, and a second one shuts it again. The page is taken down to the row first, as a hand would.
    super::agent_list::scrolled_to(cx, handle, &view, "settings-advanced-agent-program");
    click(cx, handle, "settings-advanced-agent-program");
    assert!(drawn(cx, handle).has("agent-page-program-field"), "a press opens the field");
    super::agent_list::scrolled_to(cx, handle, &view, "settings-advanced-agent-program");
    click(cx, handle, "settings-advanced-agent-program");
    assert!(!drawn(cx, handle).has("agent-page-program-field"), "a second press shuts it");
    // A line that is saved is what the person set: the page of that agent opens with the fold open and `Reset` in it; the page of another agent opens it shut.
    set_config(cx, handle, &view, Config::parse("[agent_program]\ncodex = \"/opt/tools/codex --acp\"\n").unwrap());
    pick(cx, handle, "claude");
    let boxes = pick_open(cx, handle, &view, "codex");
    assert!(boxes.has("agent-page-program-field") && boxes.has("agent-page-program-reset"), "{:?}", names(&boxes));
    let boxes = pick_open(cx, handle, &view, "claude");
    assert!(boxes.has("settings-advanced-agent-program") && !boxes.has("agent-page-program-field"), "{:?}", names(&boxes));
}

#[gpui_kit::test]
fn use_picks_the_line_that_was_typed_trimmed_and_the_field_is_emptied_by_it_and_by_another_agent(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-program-use", &[("grok", State::NotFound)]);
    pick_open(cx, handle, &view, "grok");
    let (picked, _listening) = listen(cx, &view);
    // Nothing typed, nothing picked.
    click(cx, handle, "agent-page-program-use");
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
    type_in(cx, handle, &view, "  /opt/tools/grok --acp \"two words\" ");
    assert_eq!(typed(cx, handle, &view), "  /opt/tools/grok --acp \"two words\" ");
    click(cx, handle, "agent-page-program-use");
    assert_eq!(*picked.borrow(), [Pick::AgentProgram("grok", Some("/opt/tools/grok --acp \"two words\"".to_string()))], "trimmed, for the agent of the page");
    assert_eq!(typed(cx, handle, &view), "", "what was picked is no longer in the field");
    // What was typed for one agent is no line for the next.
    type_in(cx, handle, &view, "half-typed");
    pick_open(cx, handle, &view, "codex");
    assert_eq!(typed(cx, handle, &view), "", "the field is empty on the page of another agent");
}

#[gpui_kit::test]
fn a_line_that_is_saved_is_told_as_used_with_a_reset_and_one_that_is_no_program_is_told_as_refused(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-program-saved", &[("grok", State::NotFound)]);
    pick_open(cx, handle, &view, "grok");
    let (picked, _listening) = listen(cx, &view);
    set_config(cx, handle, &view, Config::parse("[agent_program]\ngrok = \"/opt/tools/grok --acp\"\n").unwrap());
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("    program line: used | /opt/tools/grok | /opt/tools/grok --acp\n"), "{}", said(cx, &view));
    assert!(boxes.has("agent-page-program-reset"), "{:?}", names(&boxes));
    click(cx, handle, "agent-page-program-reset");
    assert_eq!(*picked.borrow(), [Pick::AgentProgram("grok", None)]);
    // A line that is not a program is kept in the file, said as refused with why, and still taken out by Reset.
    set_config(cx, handle, &view, Config::parse("[agent_program]\ngrok = \"grok | tee log\"\n").unwrap());
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.lines().any(|line| line.starts_with("    program line: refused | That is a line for a shell")), "{seen}");
    assert!(boxes.has("agent-page-program-reset"), "{:?}", names(&boxes));
    // The line of one agent is not the line of another.
    pick_open(cx, handle, &view, "codex");
    assert!(said(cx, &view).contains("    program line: none\n"), "{}", said(cx, &view));
}
