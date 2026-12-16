//! Diagnostics, `Needs attention`, when Cursio's integration with an agent is out of date or not set up (`diagnostics_attention.rs`): ONE finding for each such agent, and the way to mend it that suits the
//! window. A window of the person's own opens the sheet of that ONE agent over the page (what it would write and where, and nothing is written until it is pressed); a window that keeps its data apart
//! writes nothing in the folders of an agent, so it says where to do it and draws no button. Hermes with the block of an older Cursio and Codex with no hooks stand together all through, and the homes
//! are the test's own: nothing here touches a real agent's file, and what the look found is what a test says.

use super::agent_list::{home_of, put_in};
use super::diagnostics::{found, home};
use super::*;
use crate::agents_health::Found;
use crate::doctor::standing::{AgentStanding, Look};
use crate::server::Probe;
use crate::settings_ui::leave::stand_in_tests::tree;
use crate::testkit::doctor::standing::sample_look_at;
use crate::vendors::VendorId;
use crate::welcome::Standing as Is;
use agents_page::Places;
use std::path::{Path, PathBuf};

/// A look at a computer whose session server is fine and where only these agents are, each with its hooks as given (every other agent is away).
fn look_of(agents: &[(VendorId, Is)]) -> Look {
    let mut look = sample_look_at(&home());
    look.server = Probe::Running(0);
    look.agents = VendorId::ALL
        .iter()
        .map(|id| {
            let found = agents
                .iter()
                .find(|(own, _)| own == id)
                .map(|(_, hooks)| Found { here: true, version: Some("1.0.0".to_string()), hooks: Some(hooks.clone()), ..Found::default() })
                .unwrap_or_default();
            AgentStanding::of(id.spec(), &found, false)
        })
        .collect();
    look
}

/// Hermes with the block of an older Cursio and Codex with no hooks at all.
fn both() -> Look {
    look_of(&[(VendorId::Hermes, Is::Old), (VendorId::Codex, Is::Open)])
}

/// Whether Cursio offers the hooks of Hermes on this system: not on a Windows, where Hermes was never run to see how it reads them, and there its sheet has nothing to write.
fn hermes_is_offered() -> bool {
    crate::vendors::hermes_hooks::refusal_on(cfg!(windows)).is_none()
}

/// A home of the test's own where both agents are here and nothing of Cursio's is in either: Hermes has the `config.yaml` that its own first run makes (Cursio never makes it), and Codex its folder.
fn the_home(name: &str) -> PathBuf {
    let home = home_of(name);
    Places::under(&home).library.ensure_builtin_skill("cursio").expect("the built-in skill");
    let hermes = VendorId::Hermes.spec().default_home_in(&home);
    std::fs::create_dir_all(&hermes).unwrap();
    std::fs::write(hermes.join("config.yaml"), "model:\n  default: glm-5.3-flash\n").unwrap();
    std::fs::create_dir_all(home.join(".codex")).unwrap();
    home
}

/// The Diagnostics page of a window of the person's own (`Places::under` is not a trial), told what `look` found.
fn the_page(cx: &mut TestAppContext, name: &str, look: Look) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>, PathBuf) {
    let home = the_home(name);
    let (guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    put_in(cx, handle, &view, Vec::new(), &home);
    found(cx, handle, &view, look);
    drawn(cx, handle);
    (guard, handle, view, home)
}

/// The line that the dump has for the finding of an agent: `word; says; button`.
fn finding(seen: &str, key: &str) -> Vec<String> {
    let line = seen.lines().find_map(|line| line.strip_prefix(&format!("  diagnostics attention {key}: "))).unwrap_or_else(|| panic!("{key} is a finding: {seen}"));
    line.split("; ").map(str::to_string).collect()
}

/// The press on the button of a finding, as a hand does it: the page is taken to it first.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    super::cursor_rows::into_view(cx, handle, view, name);
    press_in_sheet(cx, handle, name);
}

/// The press on a button of the sheet, and what it does run to its end.
fn press_in_sheet(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    click(cx, handle, name);
    cx.run_until_parked();
    drawn(cx, handle);
}

fn page_of(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Page {
    cx.update(|cx| view.read(cx).page)
}

fn sheet_is_open(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> bool {
    cx.update(|cx| view.read(cx).bring_in.is_open())
}

/// What a tree has that another has not: the lines of what was written.
fn written(before: &[String], after: &[String]) -> Vec<String> {
    after.iter().filter(|line| !before.contains(line)).cloned().collect()
}

/// The path that a line of `tree` is about (`file .codex/hooks.json: text`, `folder .codex`, `link a -> b`).
fn path_of(line: &str) -> &str {
    let rest = line.split_once(' ').map_or(line, |(_, rest)| rest);
    rest.split(": ").next().and_then(|path| path.split(" -> ").next()).unwrap_or(rest)
}

/// Where an agent keeps its files in this home, as a path under it.
fn folder_of(id: VendorId, home: &Path) -> String {
    id.spec().default_home_in(home).strip_prefix(home).map(|rel| rel.display().to_string()).unwrap_or_default()
}

#[gpui_kit::test]
fn an_agent_whose_integration_is_old_and_one_that_has_none_each_make_one_finding_and_name_cursios_integration(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "integration-findings", both());
    let seen = said(cx, &view);
    let (hermes, codex) = (finding(&seen, "hermes"), finding(&seen, "codex"));
    for (key, line) in [("hermes", &hermes), ("codex", &codex)] {
        assert_eq!(line[1], "-", "{key}: the word says it all and no second sentence says it again: {line:?}");
        assert_eq!(line[2], "button set-up", "{key}: the sheet that sets it up is the way: {line:?}");
        assert!(line[0].contains("Cursio"), "{key}: what is found is Cursio's integration with the agent, and not the agent's own version: {line:?}");
    }
    assert_ne!(hermes[0], codex[0], "out of date and not set up are two findings");
    assert!(!seen.contains("older Cursio's extension"), "the sentence that said it a second time is gone: {seen}");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("diagnostics-fault-hermes") && boxes.has("diagnostics-fix-hermes"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("diagnostics-")).collect::<Vec<_>>());
    assert!(boxes.has("diagnostics-fault-codex") && boxes.has("diagnostics-fix-codex"));
}

#[gpui_kit::test]
fn the_button_of_a_finding_opens_the_sheet_of_that_one_agent_over_the_page_and_cancel_writes_nothing(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let (_guard, handle, view, home) = the_page(cx, "integration-sheet", both());
    let before = tree(&home);
    let agents = [("hermes", hermes_is_offered()), ("codex", true)];
    for (key, offered) in agents {
        press(cx, handle, &view, &format!("diagnostics-fix-{key}"));
        assert_eq!(page_of(cx, &view), Page::Diagnostics, "{key}: the sheet stands over the page that the press was made on, and the Agents page is not opened");
        assert!(sheet_is_open(cx, &view), "{key}");
        let seen = said(cx, &view);
        assert!(seen.contains("bring-in sheet: asking") && seen.contains(&format!("only: {key}\n")), "{key}: the sheet is for this agent alone: {seen}");
        let listed: Vec<&str> = seen.lines().filter(|line| line.starts_with("    ") && line.contains(": ticked;")).collect();
        if offered {
            assert_eq!(listed.len(), 1, "{key}: one agent is listed, with what would be written and where: {seen}");
            assert!(listed[0].trim_start().starts_with(&format!("{key}: ticked; ")), "{key}: {listed:?}");
            assert!(listed[0].contains(".codex") || listed[0].contains(".hermes"), "{key}: the place of each file is named: {listed:?}");
        } else {
            assert!(listed.is_empty(), "{key}: where its hooks are not offered the sheet writes nothing: {seen}");
        }
        assert_eq!(tree(&home), before, "{key}: nothing is written while the sheet only asks");
        press_in_sheet(cx, handle, "bring-in-cancel");
        assert!(!sheet_is_open(cx, &view), "{key}: Cancel puts it away");
        assert_eq!((page_of(cx, &view), tree(&home)), (Page::Diagnostics, before.clone()), "{key}: the page is where it was, and nothing was written");
        let boxes = drawn(cx, handle);
        assert!(boxes.has("diagnostics-fix-hermes") && boxes.has("diagnostics-fix-codex"), "{key}: both findings still stand, for nothing was done");
    }
}

#[gpui_kit::test]
fn the_press_on_set_up_writes_for_that_one_agent_only_and_the_page_looks_again(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() {
        return;
    }
    let (_guard, handle, view, home) = the_page(cx, "integration-writes", both());
    // Hermes where it is offered, and Codex where it is not: the other one is the neighbour that must stay as it was.
    let (mended, other) = if hermes_is_offered() { (VendorId::Hermes, VendorId::Codex) } else { (VendorId::Codex, VendorId::Hermes) };
    let (key, neighbour) = (mended.spec().key, other.spec().key);
    let before = tree(&home);
    let looks = cx.update(|cx| view.read(cx).diagnostics.looks);
    press(cx, handle, &view, &format!("diagnostics-fix-{key}"));
    assert!(sheet_is_open(cx, &view));
    press_in_sheet(cx, handle, "bring-in-go");
    let seen = said(cx, &view);
    assert!(seen.contains("bring-in sheet: done") && seen.contains(&format!("    {key}: in\n")), "{seen}");
    assert_eq!(Places::under(&home).look(crate::welcome::Agent::from(mended)).hooks, Some(Is::Done), "{key}: its hooks are in");
    let new = written(&before, &tree(&home));
    let (own, next_door) = (folder_of(mended, &home), folder_of(other, &home));
    assert!(!own.is_empty() && !next_door.is_empty() && own != next_door, "two agents, two folders: {own:?} {next_door:?}");
    assert!(new.iter().any(|line| path_of(line).starts_with(&own)), "{key}: something was written in its folder: {new:?}");
    for line in &new {
        let path = path_of(line);
        assert!(path.starts_with(&own) || path.starts_with("library"), "{key}: only its own folder and Cursio's library are written to, and this is neither: {line}");
        assert!(!path.starts_with(&next_door), "{neighbour}: the other agent was left as it was: {line}");
    }
    assert!(cx.update(|cx| view.read(cx).diagnostics.looks) > looks, "the page looks at the computer again once the files are written, so that the finding stands or is gone");
    assert_eq!(page_of(cx, &view), Page::Diagnostics);
    // The look that follows finds this agent in place and the other as it was: one finding is gone, and the other stays.
    press_in_sheet(cx, handle, "bring-in-close");
    found(cx, handle, &view, look_of(&[(mended, Is::Done), (other, Is::Open)]));
    let boxes = drawn(cx, handle);
    assert!(!boxes.has(&format!("diagnostics-fix-{key}")), "{key}: mended, so its finding is gone");
    assert!(boxes.has(&format!("diagnostics-fix-{neighbour}")), "{neighbour}: nothing was done for it, so its finding stays");
}

#[gpui_kit::test]
fn a_window_that_keeps_its_data_apart_says_where_to_set_up_and_has_no_button_and_no_sheet(cx: &mut TestAppContext) {
    let home = the_home("integration-apart");
    let data = home_of("integration-apart-data");
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    put_in(cx, handle, &view, Vec::new(), &home);
    cx.update(|cx| view.update(cx, |view, _| view.setup.places = Some(Places::trial_under(&data, &home))));
    found(cx, handle, &view, both());
    let before = tree(&home);
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    for key in ["hermes", "codex"] {
        let line = finding(&seen, key);
        assert!(boxes.has(&format!("diagnostics-fault-{key}")), "{key}: the finding is told: {:?}", boxes.0.keys().filter(|name| name.starts_with("diagnostics-")).collect::<Vec<_>>());
        assert!(!boxes.has(&format!("diagnostics-fix-{key}")), "{key}: a button that this window would only refuse is not drawn");
        assert_eq!(line[2], "button none", "{key}: {line:?}");
        assert!(line[1].contains("regular Cursio"), "{key}: it says where to do it, inline: {line:?}");
        assert!(line[0].contains("Cursio"), "{key}: and the finding is the same one: {line:?}");
    }
    assert!(!sheet_is_open(cx, &view) && page_of(cx, &view) == Page::Diagnostics, "no sheet and no other page was opened");
    assert_eq!(tree(&home), before, "and nothing was written: the window keeps its data apart");
}

#[gpui_kit::test]
fn a_window_that_keeps_its_data_apart_keeps_the_buttons_that_only_open_a_page(cx: &mut TestAppContext) {
    let home = the_home("integration-apart-open");
    let data = home_of("integration-apart-open-data");
    let (_guard, handle, view) = settings_window(cx, Page::Diagnostics, &Config::default());
    put_in(cx, handle, &view, Vec::new(), &home);
    cx.update(|cx| view.update(cx, |view, _| view.setup.places = Some(Places::trial_under(&data, &home))));
    // Hooks that are in and not trusted yet are the agent's own to trust: the button goes to its page, which writes nothing.
    found(cx, handle, &view, look_of(&[(VendorId::Codex, Is::Untrusted)]));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("diagnostics-fix-codex"), "{:?}", boxes.0.keys().filter(|name| name.starts_with("diagnostics-")).collect::<Vec<_>>());
    assert!(finding(&said(cx, &view), "codex")[2] == "button open-agent");
}
