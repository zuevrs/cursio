//! The page of one agent in Settings, Agents (`agent_page`): the one row of marks over the page, one for every agent, that stays while the page scrolls, the head over a column with its one button
//! only where the agent cannot be used as it is, the head that goes up with a narrow window's page, and the one door to Customize. Each window has the files of the agents in a home of the
//! test's own (`Places::under`) and a list that the test says (`catalogue_stand_in`): nothing of this computer's agents is read, written or run.

use super::agent_list::{entries_named, home_of, the_list};
use super::agents_health::{fine, told};
use super::agents_update::tabs_asked;
use super::welcome_settings::narrow;
use super::*;
use crate::agent_page::Source;
use crate::catalogue::{Entry, State};
use crate::vendors::VendorId;
use crate::welcome::Agent;
use std::path::PathBuf;

/// The nine agents of the first screen as the catalogue has them, each in the state that the test names (by its key) and Ready where it names none.
pub(super) fn nine(states: &[(&str, State)]) -> Vec<(Entry, State)> {
    let titles: Vec<&str> = Agent::all().iter().map(|agent| agent.title()).collect();
    entries_named(&titles)
        .into_iter()
        .zip(Agent::all())
        .map(|(entry, agent)| (entry, states.iter().find(|(key, _)| *key == agent.spec().key).map_or(State::Ready, |(_, state)| state.clone())))
        .collect()
}

/// The page of one agent: the nine agents in these states, what the look at the computer finds of each fine, and their files in a home and a project
/// of the test's own. The page is of the first agent of the list until a test presses another.
pub(super) fn the_page(cx: &mut TestAppContext, name: &str, states: &[(&str, State)]) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>, PathBuf) {
    the_page_with(cx, name, states, Config::default())
}

/// The same with a config that the test says: what a person's own table holds for the agents, say.
pub(super) fn the_page_with(cx: &mut TestAppContext, name: &str, states: &[(&str, State)], config: Config) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>, PathBuf) {
    let home = home_of(name);
    let project = home.join("project");
    std::fs::create_dir_all(&project).unwrap();
    let (guard, handle, view) = the_page_at(cx, &home, states, config);
    (guard, handle, view, home)
}

/// The page over a home that the test made itself, with its project folder in it (`agent_sheet::test_home::TestHome`): the files of the agents are the ones that it laid.
pub(super) fn the_page_at(cx: &mut TestAppContext, home: &std::path::Path, states: &[(&str, State)], config: Config) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let project = home.join("project");
    let (guard, handle, view) = the_list(cx, &config, nine(states), home);
    told(cx, &view, Agent::all().iter().map(|agent| (agent.id(), fine("/stand-in"))).collect());
    cx.update(|cx| view.update(cx, |view, cx| view.agent_page_in(Source::under(home, &project), cx)));
    // The window opens on the page for every agent; what these tests look at is the page of one agent, the first of the list, until one presses another (or the first row, the page for every agent).
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.agent_page_pick_first(window, cx))).expect("the window is open");
    (guard, handle, view)
}

/// The page in this window with another config, and the agents as the test gave them: `open_again` reads the agents from the computer in place of them, which these rows must not
/// depend on. What the rows say of the table, the tools and the helper is read from the config at each draw.
pub(super) fn set_config(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: Config) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.config = config;
            cx.notify();
        })
    })
    .expect("the window is open");
}

/// A press on the row of an agent in the list, and the page drawn again.
pub(super) fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str) -> Drawn {
    click(cx, handle, &format!("agent-page-row-{key}"));
    drawn(cx, handle)
}

/// The fold More of the page of the picked agent, open and drawn: the lines of what it has and may do, its sessions, its files and the rest that is rarely changed stand behind it, and it shuts
/// again when another agent is picked.
pub(super) fn open_agent_more(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.expanded_advanced.insert(ADVANCED_AGENT);
            cx.notify();
        })
    })
    .expect("the window is open");
    drawn(cx, handle)
}

/// The fold of the models inside More, open and drawn (More is open already): the typed model id and a chip for each model of the agent's list. It is shut whenever another agent is picked,
/// and open for one whose lists leave a model out.
pub(super) fn open_agent_models(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.expanded_advanced.insert(ADVANCED_AGENT_MODELS);
            cx.notify();
        })
    })
    .expect("the window is open");
    drawn(cx, handle)
}

/// The fold of the program line inside More, open and drawn (More is open already). It is shut whenever another agent is picked, and open for one that has a line saved.
pub(super) fn open_agent_program(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.expanded_advanced.insert(ADVANCED_AGENT_PROGRAM);
            cx.notify();
        })
    })
    .expect("the window is open");
    drawn(cx, handle)
}

/// A press on the row of an agent in the list, and then its fold More open.
pub(super) fn pick_open(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, key: &str) -> Drawn {
    pick(cx, handle, key);
    open_agent_more(cx, handle, view)
}

fn names(boxes: &Drawn) -> Vec<&String> {
    boxes.0.keys().collect()
}

#[gpui_kit::test]
fn the_agents_page_is_the_page_of_one_agent_with_no_key_to_turn_it_on_and_nothing_of_the_old_list_or_its_open_card_is_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-only", &[]);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-page-strip") && boxes.has("agent-page-head") && boxes.has("agent-page-frame-cursio"), "{:?}", names(&boxes));
    assert!(!boxes.has("agent-page-list"), "the list at the left is gone: {:?}", names(&boxes));
    // The rows of the old list (a row, its state word, its one button, the chevron) and what opened under one (the groups, `Details`, the command) are gone.
    for old in ["agent-list", "catalogue-row-", "catalogue-state-", "catalogue-start", "catalogue-check-", "catalogue-all", "agent-group-", "agent-details", "agent-command", "agent-more-"] {
        assert!(boxes.0.keys().all(|name| !name.starts_with(old)), "{old} is drawn: {:?}", names(&boxes));
    }
    assert!(said(cx, &view).contains("agent page:"), "the dump has the page's line");
}

#[gpui_kit::test]
fn the_marks_stand_in_one_row_over_the_head_and_the_frames_have_the_column_of_the_head(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-widths", &[]);
    let boxes = narrow(cx, handle, 1000.0, 800.0);
    let seen = said(cx, &view);
    let (strip, head, column) = (boxes.at("agent-page-strip"), boxes.at("agent-page-head"), boxes.at("agent-page-column"));
    // Nothing stands at the left of the page: the row of marks is over the head, and the head begins where the card's page does.
    assert!(strip.bottom() <= head.y + 0.5 && strip.x >= head.x - 0.5, "the row of marks is over the head, not beside it: {strip:?} {head:?}");
    assert!(column.x >= head.x - 0.5, "the head's column is in the head: {head:?} {column:?}");
    // The marks are one row, one for each of the thirteen agents after the one for every agent, each after the one before it and none over another. Mended to the new fact: the row has every card
    // there is (`Agent::all()`), the nine of the first screen and the cards of Droid, Hermes, Antigravity and Devin that landed after this page was written, so it said nine and the registry says thirteen.
    let keys: Vec<&str> = Agent::all().iter().map(|agent| agent.spec().key).collect();
    assert_eq!(keys.len(), 13, "the first screen has thirteen agents");
    let first = boxes.at("agent-page-row-everyone");
    let mut after = first.right();
    for key in &keys {
        let mark = boxes.at(&format!("agent-page-row-{key}"));
        assert!(same(mark.y, first.y) && mark.x >= after - 0.5 && mark.x >= strip.x - 0.5 && mark.right() <= strip.right() + 0.5, "{key}: {mark:?} in {strip:?} after {after}");
        after = mark.right();
    }
    // The frames of the sections stand in the same column, and the page says whose it is.
    assert!(seen.contains("  agent page: ") && seen.contains(&format!("    picked: {} | ", keys[0])), "{seen}");
    // Mended to the new fact: the frame `What it has` stands behind the fold More now, so the frame that the page always draws, Cursio's own part, is the one that is measured.
    let frame = boxes.at("agent-page-frame-cursio");
    assert!(same(frame.w, column.w) && same(frame.x, column.x), "the frames have the column of the head: {column:?} {frame:?}");
}

#[gpui_kit::test]
fn the_row_of_marks_and_the_head_stay_where_they_are_while_the_page_scrolls(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-pinned", &[]);
    // Mended to the new fact: the page of an agent is as long as its main part and its fold More is shut, so the fold is opened to have a page that is longer than the window.
    open_agent_more(cx, handle, &view);
    let before = narrow(cx, handle, 1000.0, 640.0);
    let body = before.at("settings-body");
    let long = page_length(cx, &view, body);
    assert!(long > body.h + 150.0, "the page is longer than the window it is seen through, or this proves nothing: {long} in {body:?}");
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-150.0)));
            cx.notify();
        })
    })
    .expect("the window is open");
    let after = drawn(cx, handle);
    for name in ["agent-page-strip", "agent-page-head", "agent-page-column", "settings-body", "agent-page-row-codex"] {
        let (was, is) = (before.at(name), after.at(name));
        assert!(same(was.x, is.x) && same(was.y, is.y), "{name} stays: {was:?} then {is:?}");
    }
    let (was, is) = (before.at("agent-page-frame-has"), after.at("agent-page-frame-has"));
    assert!(is.y <= was.y - 100.0, "what is in the body goes up with it: {was:?} then {is:?}");
}

#[gpui_kit::test]
fn in_a_window_narrower_than_760_the_row_of_marks_stays_over_the_page_and_the_head_goes_up_with_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-strip", &[("codex", State::NeedsSignIn), ("gemini", State::NotFound)]);
    let boxes = narrow(cx, handle, 700.0, 800.0);
    assert!(!boxes.has("agent-page-list"), "{:?}", names(&boxes));
    let (strip, head) = (boxes.at("agent-page-strip"), boxes.at("agent-page-head"));
    assert!(strip.bottom() <= head.y + 0.5, "the row is over the head: {strip:?} {head:?}");
    for agent in Agent::all() {
        let mark = boxes.at(&format!("agent-page-row-{}", agent.spec().key));
        assert!(mark.x >= strip.x - 0.5 && mark.right() <= strip.right() + 0.5 && mark.y >= strip.y - 0.5 && mark.bottom() <= strip.bottom() + 0.5, "{}: {mark:?} in {strip:?}", agent.spec().key);
    }
    // The head and the frames keep their column, and where the window is narrower than that they are as wide as it leaves.
    let column = boxes.at("agent-page-column");
    assert!(column.w <= crate::settings_ui::catalogue_page::agent_page::COLUMN_MOST + 0.5 && column.right() <= 700.0, "{column:?}");
    // A wide window has the same row; its head is pinned under it, where a narrow window's goes up with the page and the row stays.
    let wide = narrow(cx, handle, 1000.0, 800.0);
    assert!(wide.has("agent-page-strip") && !wide.has("agent-page-list"), "{:?}", names(&wide));
    open_agent_more(cx, handle, &view);
    let before = narrow(cx, handle, 700.0, 640.0);
    let body = before.at("settings-body");
    assert!(page_length(cx, &view, body) > body.h + 150.0, "the page is longer than the window it is seen through, or this proves nothing");
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-150.0)));
            cx.notify();
        })
    })
    .expect("the window is open");
    let after = drawn(cx, handle);
    assert!(same(before.at("agent-page-strip").y, after.at("agent-page-strip").y), "the row stays: {:?} then {:?}", before.at("agent-page-strip"), after.at("agent-page-strip"));
    assert!(after.at("agent-page-head").y <= before.at("agent-page-head").y - 100.0, "the head goes up with the page: {:?} then {:?}", before.at("agent-page-head"), after.at("agent-page-head"));
}

#[gpui_kit::test]
fn a_press_on_a_mark_of_the_row_makes_the_page_that_agents_from_its_top(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-pick", &[]);
    let picked = |cx: &mut TestAppContext| said(cx, &view).lines().find(|line| line.trim_start().starts_with("picked: ")).map(|line| line.trim().to_string()).unwrap_or_default();
    narrow(cx, handle, 1000.0, 640.0);
    assert!(picked(cx).starts_with("picked: claude |"), "the first agent of the list until one is pressed: {}", picked(cx));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-120.0)));
            cx.notify();
        })
    })
    .expect("the window is open");
    pick(cx, handle, "opencode");
    assert!(picked(cx).starts_with("picked: opencode |"), "{}", picked(cx));
    assert_eq!(cx.update(|cx| f32::from(view.read(cx).scroll.offset().y)), 0.0, "the page of another agent starts at its top");
    // The mark that is picked is the one the page is of; a press on the one that is picked again changes nothing.
    pick(cx, handle, "opencode");
    assert!(picked(cx).starts_with("picked: opencode |"));
    // In a narrow window a press on a mark does the same.
    narrow(cx, handle, 700.0, 800.0);
    pick(cx, handle, "pi");
    assert!(picked(cx).starts_with("picked: pi |"), "{}", picked(cx));
}

#[gpui_kit::test]
fn the_door_to_customize_is_one_in_the_head_of_the_page_for_every_agent_in_each_shape_of_the_window_and_the_old_row_of_it_is_not_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-door", &[]);
    let opened = Rc::new(RefCell::new(0usize));
    let heard = opened.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::OpenCustomize) {
                *heard.borrow_mut() += 1;
            }
        })
    });
    // The page of one agent has none: the door is for what holds for every agent.
    let one = narrow(cx, handle, 1000.0, 800.0);
    assert!(!one.has("agents-customize") && !one.has("settings-row-customize"), "{:?}", names(&one));
    // Wide: in the head of the page for every agent, once.
    click(cx, handle, "agent-page-row-everyone");
    let wide = drawn(cx, handle);
    let (door, head) = (wide.at("agents-customize"), wide.at("agent-page-head"));
    assert!(door.x >= head.x && door.right() <= head.right() + 0.5 && door.y >= head.y - 0.5 && door.bottom() <= head.bottom() + 0.5, "{door:?} in {head:?}");
    assert!(!wide.has("settings-row-customize") && wide.0.keys().filter(|name| name.contains("customize")).count() == 1, "{:?}", names(&wide));
    click(cx, handle, "agents-customize");
    assert_eq!(*opened.borrow(), 1, "a press asks the window for the sheet of Customize");
    // Narrow: the head is the first thing of the body there, with the door in it, once and in sight.
    let narrow_one = narrow(cx, handle, 700.0, 800.0);
    assert!(narrow_one.0.keys().filter(|name| name.contains("customize")).count() == 1, "{:?}", names(&narrow_one));
    let (door, body) = (narrow_one.at("agents-customize"), narrow_one.at("settings-body"));
    assert!(door.y >= body.y - 0.5 && door.bottom() <= body.bottom() + 0.5, "the door is in the body of the page, in sight: {door:?} {body:?}");
    click(cx, handle, "agents-customize");
    assert_eq!(*opened.borrow(), 2, "the door of the narrow window asks for the sheet too");
}

/// The buttons that the head of this agent has, and what a press on each of them but Check asks the window for (Check asks the agent itself: a test never does that).
fn head_action(cx: &mut TestAppContext, name: &str, states: &[(&str, State)], key: &str) -> (Vec<String>, Vec<(String, bool)>) {
    let (_guard, handle, view, _home) = the_page(cx, name, states);
    let (tabs, _listening) = tabs_asked(cx, &view);
    let boxes = pick(cx, handle, key);
    let buttons: Vec<String> = boxes.0.keys().filter(|name| name.starts_with("agent-page-action-")).cloned().collect();
    for button in buttons.iter().filter(|button| *button != "agent-page-action-check") {
        click(cx, handle, button);
    }
    let asked = tabs.borrow().clone();
    (buttons, asked)
}

#[gpui_kit::test]
fn an_agent_that_is_ready_has_no_button_in_its_head(cx: &mut TestAppContext) {
    let (buttons, asked) = head_action(cx, "agent-page-head-ready", &[], "claude");
    assert!(buttons.is_empty() && asked.is_empty(), "{buttons:?} {asked:?}");
}

#[gpui_kit::test]
fn an_agent_that_is_not_signed_in_has_one_button_that_opens_its_own_screen_in_a_tab(cx: &mut TestAppContext) {
    let (buttons, asked) = head_action(cx, "agent-page-head-sign-in", &[("codex", State::NeedsSignIn)], "codex");
    assert_eq!(buttons, ["agent-page-action-sign-in"]);
    // The press does what the row of the old list did: the agent's own screen is started in a tab, and the window is asked for the line that signs in.
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(asked[0].1, "the agent's own screen is started: {asked:?}");
}

#[gpui_kit::test]
fn an_agent_that_is_not_installed_has_one_button_that_types_its_first_line_in_a_new_tab_and_never_runs_it(cx: &mut TestAppContext) {
    let (buttons, asked) = head_action(cx, "agent-page-head-install", &[("gemini", State::NotFound)], "gemini");
    assert_eq!(buttons, ["agent-page-action-install"]);
    let line = &entries_named(&[Agent::Gemini.title()])[0].how_to_install[0].command;
    assert_eq!(asked, [(line.clone(), false)], "the first line of its card, typed and not run");
}

#[gpui_kit::test]
fn an_agent_that_did_not_answer_has_one_button_that_asks_it_again(cx: &mut TestAppContext) {
    let (buttons, asked) = head_action(cx, "agent-page-head-check", &[("opencode", State::Failed("it did not answer".into()))], "opencode");
    assert_eq!(buttons, ["agent-page-action-check"]);
    assert!(asked.is_empty(), "Check is not pressed by a test: it would ask the agent");
}

#[gpui_kit::test]
fn an_agent_with_a_known_bad_version_has_the_one_button_that_types_the_fix_and_says_it_needs_an_update(cx: &mut TestAppContext) {
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-head-update", &[]);
    let (tabs, _listening) = tabs_asked(cx, &view);
    let bad = VendorId::Pi.spec().known_bad[0].words;
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.catalogue_told_bad(vec![("pi".to_string(), bad)]);
            view.agent_page_ask(cx);
            cx.notify();
        })
    });
    let boxes = pick(cx, handle, "pi");
    let seen = said(cx, &view);
    assert!(seen.contains("    picked: pi | Needs an update | "), "{seen}");
    let fix = VendorId::Pi.spec().known_bad[0].fix_line;
    if fix.is_empty() {
        assert!(!boxes.has("agent-page-action-update"), "an agent whose card has no line to mend it by has no button: {:?}", names(&boxes));
    } else {
        click(cx, handle, "agent-page-action-update");
        assert_eq!(*tabs.borrow(), [(fix.to_string(), false)], "the card's line is typed and not run");
    }
}
