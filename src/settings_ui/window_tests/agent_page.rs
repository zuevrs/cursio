//! The page of one agent in Settings, Agents (`agent_page`): the one row of marks over the page, one for every agent, that stays while the page scrolls, the head over a column with its one button
//! only where the agent cannot be used as it is, the head that goes up with a narrow window's page, and the one door to Customize. Each window has the files of the agents in a home of the
//! test's own (`Places::under`) and a list that the test says (`catalogue_stand_in`): nothing of this computer's agents is read, written or run.

use super::agent_list::{back_to_the_list, entries_named, home_of, the_list, the_row_of};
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

/// A press on the row of an agent in the list, and the page drawn again. The list is drawn over the page of no agent only, so from the page of one the way to another is the line back to the
/// list first (`back_to_the_list`).
pub(super) fn pick(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str) -> Drawn {
    the_row_of(cx, handle, key);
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
    // Mended to the new fact (the calm Agents page): the page of an agent has the line back to the list over its head, and the list is drawn over the page of no agent only.
    assert!(boxes.has("agent-page-back") && boxes.has("agent-page-head") && boxes.has("agent-page-frame-cursio"), "{:?}", names(&boxes));
    assert!(!boxes.has("agent-page-list"), "the list is not drawn over the page of an agent: {:?}", names(&boxes));
    // The rows of the old list (a row, its state word, its one button, the chevron) and what opened under one (the groups, `Details`, the command) are gone.
    for old in ["agent-list", "catalogue-row-", "catalogue-state-", "catalogue-start", "catalogue-check-", "catalogue-all", "agent-group-", "agent-details", "agent-command", "agent-more-"] {
        assert!(boxes.0.keys().all(|name| !name.starts_with(old)), "{old} is drawn: {:?}", names(&boxes));
    }
    assert!(said(cx, &view).contains("agent page:"), "the dump has the page's line");
}

#[gpui_kit::test]
fn the_frames_of_the_page_of_an_agent_have_the_column_of_its_head_and_the_page_says_whose_it_is(cx: &mut TestAppContext) {
    // Mended to the new fact (the calm Agents page): the row of marks that stood over the head is gone, and so is what was said of where it stood. What holds is the column of the head and of the frames.
    let (_guard, handle, view, _home) = the_page(cx, "agent-page-widths", &[]);
    let boxes = narrow(cx, handle, 1000.0, 800.0);
    let seen = said(cx, &view);
    let (head, column) = (boxes.at("agent-page-head"), boxes.at("agent-page-column"));
    assert!(column.x >= head.x - 0.5, "the head's column is in the head: {head:?} {column:?}");
    // Mended to the new fact: the registry has every card there is (`Agent::all()`), the nine of the first screen and the cards of Droid, Hermes, Antigravity and Devin that landed after this page was
    // written, so it said nine and the registry says thirteen.
    let keys: Vec<&str> = Agent::all().iter().map(|agent| agent.spec().key).collect();
    assert_eq!(keys.len(), 13, "the first screen has thirteen agents");
    // The frames of the sections stand in the same column, and the page says whose it is.
    assert!(seen.contains("  agent page: ") && seen.contains(&format!("    picked: {} | ", keys[0])), "{seen}");
    // Mended to the new fact: the frame `What it has` stands behind the fold More now, so the frame that the page always draws, Cursio's own part, is the one that is measured.
    let frame = boxes.at("agent-page-frame-cursio");
    // Mended to the new fact: the head's words stand one step in from the edge of the frames, where the words of a row do, so its column is inside the frames' and no wider.
    assert!(column.x >= frame.x - 0.5 && column.right() <= frame.right() + 0.5, "the head's column is inside the frames': {column:?} {frame:?}");
}

#[gpui_kit::test]
fn the_list_has_a_line_for_every_agent_and_the_page_of_one_has_the_way_back_to_it_in_a_wide_window_and_in_a_narrow_one(cx: &mut TestAppContext) {
    // The list is the page for every agent and the page of an agent is under it: the one line over the head goes back. DELETED (rule 8, pins of look): the row of marks that stood over the page, the
    // order of its marks along one line, and the head and the row staying where they were while the page scrolled; none of them is drawn.
    let (_guard, handle, _view, _home) = the_page(cx, "agent-page-back", &[("codex", State::NeedsSignIn), ("gemini", State::NotFound)]);
    for (width, height) in [(1000.0, 800.0), (700.0, 800.0)] {
        let boxes = narrow(cx, handle, width, height);
        assert!(boxes.has("agent-page-back") && boxes.has("agent-page-head") && !boxes.has("agent-page-list"), "{width}: {:?}", names(&boxes));
        let boxes = back_to_the_list(cx, handle);
        assert!(boxes.has("agent-page-list") && !boxes.has("agent-page-head") && !boxes.has("agent-page-back"), "{width}: {:?}", names(&boxes));
        // A line for each agent that is here, and one that folds the agents that are not under a line of their own.
        for agent in Agent::all().iter().filter(|agent| agent.spec().key != "gemini") {
            assert!(boxes.has(&format!("agent-page-row-{}", agent.spec().key)), "{width}: {} has its line: {:?}", agent.spec().key, names(&boxes));
        }
        assert!(boxes.has("agent-list-not-installed") && !boxes.has("agent-page-row-gemini"), "{width}: what is not here is folded: {:?}", names(&boxes));
        let boxes = pick(cx, handle, "claude");
        assert!(boxes.has("agent-page-back") && boxes.has("agent-page-head"), "{width}: {:?}", names(&boxes));
    }
}

#[gpui_kit::test]
fn a_press_on_the_line_of_an_agent_makes_the_page_of_that_agent_from_its_top(cx: &mut TestAppContext) {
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
    // The line that is picked is the one the page is of; the way back and a press on it again make the same page.
    pick(cx, handle, "opencode");
    assert!(picked(cx).starts_with("picked: opencode |"));
    // In a narrow window a press on a line does the same.
    narrow(cx, handle, 700.0, 800.0);
    pick(cx, handle, "pi");
    assert!(picked(cx).starts_with("picked: pi |"), "{}", picked(cx));
}

#[gpui_kit::test]
fn the_door_to_customize_is_one_in_the_list_of_the_page_for_every_agent_in_each_shape_of_the_window_and_the_old_row_of_it_is_not_drawn(cx: &mut TestAppContext) {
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
    // Wide: the last line of the card of the list of the page for every agent, once. Mended to the new fact: the page for every agent has no head over its list, the door is the card's own.
    let wide = back_to_the_list(cx, handle);
    let (door, list) = (wide.at("agents-customize"), wide.at("agent-page-list"));
    assert!(door.x >= list.x && door.right() <= list.right() + 0.5 && door.y >= list.y - 0.5 && door.bottom() <= list.bottom() + 0.5, "{door:?} in {list:?}");
    assert!(!wide.has("settings-row-customize") && wide.0.keys().filter(|name| name.contains("customize")).count() == 1, "{:?}", names(&wide));
    click(cx, handle, "agents-customize");
    assert_eq!(*opened.borrow(), 1, "a press asks the window for the sheet of Customize");
    // Narrow: the card of the list is the first thing of the body there, with the door in it, once and in sight.
    let narrow_one = narrow(cx, handle, 700.0, 800.0);
    assert!(narrow_one.0.keys().filter(|name| name.contains("customize")).count() == 1, "{:?}", names(&narrow_one));
    // Mended to the new fact: the card of the list has one line more at its top (the one that sets every agent up), so in a window 800 high the door stands under the fold until the page is taken down
    // to it, and is in sight of the body then.
    let (door, body) = (narrow_one.at("agents-customize"), narrow_one.at("settings-body"));
    let down = (door.bottom() - body.bottom() + 8.0).max(0.0);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-down)));
            cx.notify();
        })
    })
    .expect("the window is open");
    let taken_down = drawn(cx, handle);
    let (door, body) = (taken_down.at("agents-customize"), taken_down.at("settings-body"));
    assert!(door.y >= body.y - 0.5 && door.bottom() <= body.bottom() + 0.5, "the door is in the body of the page, in sight once the page is taken down to it: {door:?} {body:?}");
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
