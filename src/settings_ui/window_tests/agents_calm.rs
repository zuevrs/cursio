//! The calm Agents page (`build6_settings_agents`, the owner's way A) besides the page of one agent (`agent_page`, tested in `agent_page*`): `More` for everything that is not about one
//! agent, where a search and the doors that add or teach agents take a person, and the controls of the page that are a hit high. The list of one-line rows that the page had, and the
//! card that opened under a row, are gone: what they held is on the page of the agent. Each window has the files of the agents in a home of the test's own and a list that the test
//! says (`catalogue_stand_in`): nothing of this computer's agents is read, written or run.

use super::agent_list::{back_to_the_list, entries_named, found, home_of, scrolled_to, the_list, the_row_of};
use super::agent_page::open_agent_more;
use super::agents::NOT_PRESSED;
use super::*;
use crate::catalogue::State;
use agents_page::Places;

/// A press on a control whose name is made at run time, as `click` is for one that is written out.
pub(super) fn click_on(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    let (x, y) = (0..4)
        .find_map(|_| {
            crate::probe::centre(name).or_else(|| {
                drawn(cx, handle);
                crate::probe::centre(name)
            })
        })
        .unwrap_or_else(|| panic!("{name} is not drawn"));
    press(cx, handle, x, y);
}

/// A press on a control of the page that stands under the fold: the page is taken down to it first, as a script does (`ctlinto`), and the press lands on the middle of the box
/// drawn last.
pub(super) fn press_into(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    scrolled_to(cx, handle, view, name);
    click_on(cx, handle, name);
}

/// `More` opened as a script presses `settings-advanced-agents`: the page is taken down to its line first, as a script would scroll (a
/// press on a line that is below the window falls on nothing). Nothing is done when it is open already.
pub(super) fn open_more(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    if !cx.update(|cx| view.read(cx).expanded_advanced.contains(ADVANCED_AGENTS)) {
        scrolled_to(cx, handle, view, "settings-advanced-agents");
        click(cx, handle, "settings-advanced-agents");
    }
    drawn(cx, handle)
}

/// A tab of the Agents page pressed on the row of tabs as a person presses it, and drawn: the page is taken to its top first (the row goes up with the page). Nothing is done when the tab stands
/// already; the agent that was selected stays selected. The rows that used to stand behind `More` are on the tabs Thread and Workers & access now, each in view.
pub(super) fn open_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, tab: crate::settings_ui::agent_card::Tab) -> Drawn {
    if cx.update(|cx| view.read(cx).agent_page_selected().1) != tab {
        super::agent_list::at_the_top(cx, handle);
        click(cx, handle, &format!("agents-tab-{}", tab.word()));
    }
    drawn(cx, handle)
}

/// The page of this agent picked by a press on its row of the list, as a script does, and drawn: what the card that opened under a row held is on this page now. `id` is the catalogue's
/// id of the agent. The list is drawn over the page of no agent only, so from the page of another agent the line back to it is pressed first.
pub(super) fn open_panel(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, id: &str) -> Drawn {
    let key = cx
        .update(|cx| view.read(cx).catalogue_entries().iter().find(|entry| entry.id == id).and_then(agents_page::follows).map(|agent| agent.spec().key))
        .unwrap_or_else(|| panic!("{id} has a row in the list of the page"));
    the_row_of(cx, handle, key);
    scrolled_to(cx, handle, view, &format!("agent-page-row-{key}"));
    click(cx, handle, &format!("agent-page-row-{key}"));
    drawn(cx, handle)
}

/// A computer in the config, so that the page says where the agents on it are set up.
fn with_a_computer() -> Config {
    Config::parse("[[machine]]\nname = \"DevBox\"\nhost = \"me@devbox\"\n").unwrap()
}

/// The five agents of the mixed page: one part way set up (its skill is linked, its hooks are not), one that needs to sign in, three
/// that are ready (omp, and Aider and Crush, which have nothing of Cursio's to be set up), and one more that is not installed and is
/// hidden. Its files are in `home`.
fn mixed(cx: &mut TestAppContext, config: &Config, home: &std::path::Path) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let places = Places::under(home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    let skills = places.folders.skills_dir(crate::library::Agent::Claude).unwrap();
    std::fs::create_dir_all(&skills).unwrap();
    crate::testkit::library_skills::install(&places.library, crate::library::Agent::Claude, &places.folders, &["cursio".to_string()]);
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    // The three that are ready are set up whole: nothing is left for them.
    for agent in [welcome::Agent::Codex, welcome::Agent::Omp] {
        assert!(agents_page::change(&places, agent, false).is_empty(), "{}", agent.title());
    }
    let agents = entries_named(&["Claude Code", "Codex", "omp", "Aider", "Crush", "Goose"]);
    let states = [State::Ready, State::NeedsSignIn, State::Ready, State::Found, State::Found, State::NotFound];
    the_list(cx, config, agents.into_iter().zip(states).collect(), home)
}

/// What stands on the tab Connections above `More`, by the name each control has: the agent that a new Thread starts with.
const ON_CONNECTIONS: [&str; 1] = ["select-agents-default"];

/// What is behind the fold of the tab Connections, by the name each control has: an agent of your own, the programs that are followed and the ones the palette starts.
const IN_MORE: [&str; 6] = ["catalogue-add", "program-field", "add-program", "agent-name", "agent-command", "add-agent"];

/// What stands on the tab Workers & access, in view, by the name each control has: the note that agents are told, whether they may start helpers, the tab an agent brings forward, the caps and Undo's
/// checkpoints. Mended to the new fact: they hold for every agent, so they are on a tab of their own and not behind `More`.
const ON_WORKERS: [&str; 6] = ["tell-agents", "agents-may-start", "agents-may-focus", "agent-levels-up", "agent-each-up", "keep-checkpoints"];

/// What stands on the tab Thread, in view, by the name each control has: the thoughts and the restart.
const ON_THREAD: [&str; 2] = ["select-settings-thread-calls", "resume-agents"];

#[gpui_kit::test]
fn the_fold_of_the_connections_tab_is_shut_at_rest_holds_what_no_agent_owns_and_shuts_again(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("more");
    let (_guard, handle, view) = mixed(cx, &Config::default(), &home);
    let boxes = drawn(cx, handle);
    // One line, named for the scripts `settings-advanced-agents` (the fold's probe was this before the page was calmed, and still is), under what stands on the tab.
    let line = boxes.at("settings-advanced-agents");
    assert!(line.y > boxes.at("select-agents-default").y, "More is at the end of the tab: {line:?}");
    assert!(!said(cx, &view).contains("advanced open"), "{}", said(cx, &view));
    for name in ON_CONNECTIONS {
        assert!(boxes.has(name) && boxes.at(name).y < line.y, "{name} is above More");
    }
    for name in IN_MORE {
        assert!(!boxes.has(name), "{name} is behind More");
    }
    for name in ON_WORKERS.into_iter().chain(ON_THREAD) {
        assert!(!boxes.has(name), "{name} is on another tab, not on Connections");
    }
    let boxes = open_more(cx, handle, &view);
    assert!(said(cx, &view).contains("  advanced open: agents\n"), "{}", said(cx, &view));
    for name in IN_MORE {
        assert!(boxes.has(name), "{name} is in More: {:?}", boxes.0.keys().collect::<Vec<_>>());
        assert!(boxes.at(name).y > boxes.at("settings-advanced-agents").y, "{name} is under the line of More");
    }
    // A second press shuts it.
    click(cx, handle, "settings-advanced-agents");
    let boxes = drawn(cx, handle);
    for name in IN_MORE {
        assert!(!boxes.has(name), "{name} is behind More again");
    }
    let _ = std::fs::remove_dir_all(&home);
}

/// The choice of what an agent switch carries is whole in the page at every width of the window: a narrow window keeps its rows in a column.
#[gpui_kit::test]
fn the_carry_choice_is_whole_in_the_page_at_every_width(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Thread);
    for width in [900.0, 700.0, 640.0, 600.0, 520.0] {
        super::welcome_settings::narrow(cx, handle, width, 900.0);
        let boxes = scrolled_to(cx, handle, &view, "settings-switch-carries-plan");
        let (choice, body) = (boxes.at("settings-switch-carries-plan"), boxes.at("settings-body"));
        assert!(choice.x >= body.x - 0.5 && choice.right() <= body.right() + 0.5, "at {width} the choice is whole in the page: {choice:?} in {body:?}");
    }
}

/// Each row that stands on a tab of its own, by what a person types, the title it is listed under, the control it is drawn with and the tab that a hit goes to.
const SEARCHED_ON_A_TAB: [(&str, &str, &str, &str); 8] = [
    ("session note", "Start note", "tell-agents", "workers"),
    ("subagents", "Workers", "agents-may-start", "workers"),
    ("bring tab", "Bring tab forward", "agents-may-focus", "workers"),
    ("levels", "Worker depth", "agent-levels-up", "workers"),
    ("at once", "Workers per agent", "agent-each-up", "workers"),
    ("checkpoint", "Keep checkpoints", "keep-checkpoints", "workers"),
    ("thinking", "Thread detail", "select-settings-thread-calls", "thread"),
    ("carry on", "Resume agents", "resume-agents", "thread"),
];

/// Each row that stands behind the fold of the tab Connections, by what a person types and the title it is listed under.
const SEARCHED: [(&str, &str, &str); 3] =
    [("own agent", "Add an agent\u{2026}", "catalogue-add"), ("programs agents follow", "Extra agent programs", "program-field"), ("palette", "Agents in the palette", "agent-command")];

#[gpui_kit::test]
fn a_search_finds_each_row_of_a_tab_goes_to_that_tab_and_opens_no_fold_on_the_hit(cx: &mut TestAppContext) {
    for (typed, title, probe, tab) in SEARCHED_ON_A_TAB {
        // Mended to the new fact (the harness opens `More` of Terminal and Appearance for a test that starts there): the search starts on General, where no fold is open, so the fold that the hit opens is the only one.
        let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
        let rows = found(cx, handle, &view, typed);
        let wanted = format!("agents/{title}");
        let at = rows.iter().position(|row| *row == wanted).unwrap_or_else(|| panic!("{typed:?} finds {wanted}: {rows:?}"));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).unwrap();
        let boxes = drawn(cx, handle);
        let seen = said(cx, &view);
        assert!(seen.contains("page: agents\n") && seen.contains(&format!("agent tab: {tab} |")) && !seen.contains("advanced open"), "{typed:?}: {seen}");
        assert!(boxes.has(probe), "{typed:?}: {probe} is drawn on the tab {tab}");
    }
}

#[gpui_kit::test]
fn a_search_finds_each_row_behind_more_and_opens_the_fold_on_the_hit(cx: &mut TestAppContext) {
    for (typed, title, probe) in SEARCHED {
        // (One window at a time: the guard of this one is let go before the next is opened.)
        // Mended to the new fact (the harness opens `More` of Terminal and Appearance for a test that starts there): the search starts on General, where no fold is open, so the fold that the hit opens is the only one.
        let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
        let rows = found(cx, handle, &view, typed);
        let wanted = format!("agents/{title}");
        let at = rows.iter().position(|row| *row == wanted).unwrap_or_else(|| panic!("{typed:?} finds {wanted}: {rows:?}"));
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).unwrap();
        let boxes = drawn(cx, handle);
        assert!(said(cx, &view).contains("page: agents\n") && said(cx, &view).contains("  advanced open: agents\n"), "{typed:?}: {}", said(cx, &view));
        assert!(said(cx, &view).contains("agent tab: connections |"), "{typed:?}: the fold is on the tab Connections: {}", said(cx, &view));
        assert!(boxes.has(probe), "{typed:?}: {probe} is drawn after the hit opened More");
    }
}

#[gpui_kit::test]
fn more_is_open_when_the_page_is_opened_with_an_agent_of_your_own_or_a_program_set(cx: &mut TestAppContext) {
    // What a person set is never behind a line they have to find (`advanced_set`).
    for config in [Config::parse("agent_programs = [\"aider\"]\n").unwrap(), Config::parse("[[agents]]\nname = \"mine\"\ncommand = \"mine --acp\"\n").unwrap()] {
        let (_guard, handle, view) = settings_window(cx, Page::Agents, &config);
        let boxes = drawn(cx, handle);
        assert!(said(cx, &view).contains("  advanced open: agents\n"), "{}", said(cx, &view));
        assert!(boxes.has("program-field") && boxes.has("catalogue-add"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    }
}

#[gpui_kit::test]
fn the_door_that_adds_an_agent_and_the_door_that_teaches_agents_open_more(cx: &mut TestAppContext) {
    // Mended to the new fact (the harness opens `More` of Appearance for a test that starts there): the window starts on General, where no fold is open.
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    // The palette's Add an agent…: the form is in More, so More is open and the form is there.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_chat_agents(window, cx))).unwrap();
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("  advanced open: agents\n") && said(cx, &view).contains("catalogue form:"), "{}", said(cx, &view));
    assert!(boxes.has("catalogue-add-name"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // The door that teaches agents about Cursio takes the person to the frame of Cursio in an agent, on the page of that agent (mended to the new fact: the caps are the card of the page for every
    // agent now, and this door is not the one that points at them).
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Rail, window, cx))).unwrap();
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.expanded_advanced.clear())).unwrap();
    // The page of an agent that is here has the frame; Claude Code is put in the list as here, as the window would find it.
    let agents = entries_named(&["Claude Code"]).into_iter().map(|entry| (entry, State::Ready)).collect();
    super::agent_list::put_in(cx, handle, &view, agents, &home_of("door-teach"));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_teach(window, cx))).unwrap();
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("page: agents\n") && boxes.has("agent-page-frame-cursio"), "{}", said(cx, &view));
}

/// The words of the lines of the frames of the page of Claude Code: a line is the row that takes the press (or none), its value at the right and the quiet line under it are named for the
/// tests and the scripts that read them, and are not pressed.
const PAGE_WORDS: &[(&str, &str)] = &[
    // The tabs of the page: the line that says whom a tab is for, the line over the list and the word of a line of the card `Per agent` are words; the press is the line or the button beside them.
    ("agents-scope-*", "the quiet line under the row of tabs that says whom the rows of the tab are for: words, not a control"),
    ("agent-page-account-for", "the words before the choice of account in the head of the part Accounts: they say what the choice is for, not a control"),
    ("agents-summary", "the line over the list that holds the counts and the age of the look: words, and its one button is held to the rule"),
    ("agents-per-*-value", "the word at the right of the line of an agent in Workers & access: words, and the line takes the press"),
    ("card-usage-caption-*-words", "the name of a section of the Used card (Used, Models, Folders), in the heading that holds it: words, not a control"),
    ("agent-page-allowed-*-says", "the quiet line under the title of a line of what is allowed (the agent's own rules, what the Thread in front was told): words, not a control"),
    ("agent-page-allowed-*-value", "the count, or `Not read yet`, at the right of a line of what is allowed: words, not a control"),
    ("agent-page-effort-says", "the quiet line under a line of how it starts: words, not a control"),
    ("agent-page-file-says", "the quiet line under the line of the settings file: words, not a control"),
    ("agent-page-file-value", "the state of the settings file at the right of its line: words, not a control"),
    ("agent-page-has-nothing-says", "the kinds named under `Nothing yet`: words, and the row takes the press"),
    ("agent-page-program-says", "what starts the agent, under the fold row of its program: words, and the row takes the press"),
    ("agent-page-has-commands-says", "the names under a line of what it has: words, and the line takes the press"),
    ("agent-page-has-hooks-says", "the names under a line of what it has: words, and the line takes the press"),
    ("agent-page-has-plugins-says", "the names under a line of what it has: words, and the line takes the press"),
    ("agent-page-has-rules-says", "the names under a line of what it has: words, and the line takes the press"),
    ("agent-page-has-servers-says", "the names under a line of what it has: words, and the line takes the press"),
    ("agent-page-has-skills-says", "the names under a line of what it has: words, and the line takes the press"),
    ("agent-page-has-skills-value", "how many there are, at the right of a line of what it has: words, and the line takes the press"),
    ("agent-page-has-subagents-says", "the names under a line of what it has: words, and the line takes the press"),
    // MENDED to the new fact: the frames of an agent's own rows stand behind its fold at the width of the page, so the quiet line under the line of what a helper may do and the one under the line of
    // the place in the `+` menu are one line of 17 points where they were two in a column of 360; a line of words is no control, and it is named here as the others are.
    // MENDED to the new fact: Claude Code and Codex name the program of their own as what they need to be installed (an adapter that `npx` runs is no sign of them), which is not the first
    // word of their command, so the quiet block under the command says it in a line, and a line of words is no control.
    ("agent-page-command-needs", "the quiet line under the command that says which program it needs to be installed: words, not a control"),
    ("agent-page-helper-says", "the quiet line under the line of what a helper may do: words, not a control"),
    ("agent-page-helper-value", "the word at the right of the line of what a helper may do: words, and the line holds its own menu"),
    ("agent-page-place-line-says", "the quiet line under the line of the place in the + menu: words, not a control"),
    ("agent-page-hooks-says*", "the quiet words under the title of the line of hooks and skill, the first of them whether a pane of the agent was heard (b3985): words, not a control"),
    ("agent-page-hooks-value", "the word at the right of the line of hooks and skill: words, and the button of the line is held to the rule"),
    // MENDED to the new fact (his A1085j): the column of the page is wider, so the quiet line under the line of the menu and the one under the line of the tools are one line of 17 points
    // where they were two (34 in a column of 360), and a line of words is no control: it is named here as the others are.
    ("agent-page-menu-line-says", "the quiet line under the line of the menu: words, not a control"),
    ("agent-page-mode-says", "the quiet line under a line of how it starts: words, not a control"),
    ("agent-page-model-hint", "the line under the rows of how it starts, which says where a model is set: words, not a control"),
    ("agent-page-model-says", "the quiet line under a line of how it starts: words, not a control"),
    // MENDED to the new fact: the choice of how an agent opens (`Opens as`) has one quiet line under it that says where the choice is used, and a line of words is no control: it is named here as the others are.
    ("agent-page-opens-says", "the quiet line under the choice of how the agent opens: words, not a control"),
    ("agent-page-sessions-in-says", "the quiet line under the line of where the sessions are kept: words, not a control"),
    ("agent-page-sessions-says", "the quiet line under the line of the sessions of the project: words, not a control"),
    ("agent-page-status-says", "the quiet line under the line of status: words, not a control"),
    ("agent-page-status-value", "the word at the right of the line of status: words, not a control"),
    ("agent-page-thinking-line-says", "the quiet line under the line of the thinking summaries of Claude Code: words, not a control"),
    ("agent-page-tools-says", "the quiet line under the line of the tools: words, not a control"),
];

#[gpui_kit::test]
fn every_control_of_the_calm_page_is_a_hit_high_or_named_as_not_pressed(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("hit");
    let (_guard, handle, view) = mixed(cx, &with_a_computer(), &home);
    // The page of an agent as full as it gets: the page of Claude Code (every button of the head and the frames), its fold open and the command shown.
    open_panel(cx, handle, &view, "claude-code");
    open_agent_more(cx, handle, &view);
    scrolled_to(cx, handle, &view, "agent-page-command");
    click(cx, handle, "agent-page-command");
    let boxes = drawn(cx, handle);
    let named = boxes.0.len();
    assert!(named > 40, "the page is drawn whole before it is measured: {named}");
    let misses = crate::controls::under_hit(&[NOT_PRESSED, PAGE_WORDS].concat());
    assert!(misses.is_empty(), "controls of the calm Agents page that are under {} points a side:\n{}", crate::controls::HIT, misses.join("\n"));
    // And the tab Connections as full as it gets: More open, then the two tabs of what holds for every agent.
    back_to_the_list(cx, handle);
    open_more(cx, handle, &view);
    let named = drawn(cx, handle).0.len();
    assert!(named > 20, "the tab Connections is drawn whole before it is measured: {named}");
    let misses = crate::controls::under_hit(&[NOT_PRESSED, PAGE_WORDS].concat());
    assert!(misses.is_empty(), "controls of the tab Connections that are under {} points a side:\n{}", crate::controls::HIT, misses.join("\n"));
    for tab in [crate::settings_ui::agent_card::Tab::Thread, crate::settings_ui::agent_card::Tab::Workers] {
        open_tab(cx, handle, &view, tab);
        let named = drawn(cx, handle).0.len();
        assert!(named > 20, "the tab {} is drawn whole before it is measured: {named}", tab.word());
        let misses = crate::controls::under_hit(&[NOT_PRESSED, PAGE_WORDS].concat());
        assert!(misses.is_empty(), "controls of the tab {} that are under {} points a side:\n{}", tab.word(), crate::controls::HIT, misses.join("\n"));
    }
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn take_out_is_on_the_page_of_an_agent_that_cursio_is_in_and_only_there(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("takeout");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    // Claude has Cursio in it; Codex has not.
    assert!(agents_page::change(&places, welcome::Agent::Claude, false).is_empty());
    let agents = entries_named(&["Claude Code", "Codex"]);
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().map(|entry| (entry, State::Ready)).collect(), &home);
    let boxes = open_panel(cx, handle, &view, "claude-code");
    assert!(boxes.has("agent-page-hooks-take-out"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let boxes = open_panel(cx, handle, &view, "codex");
    assert!(!boxes.has("agent-page-hooks-take-out"), "nothing of Cursio's is in Codex to take out");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_line_about_other_computers_stands_once_on_the_page_for_every_agent_only_where_the_config_names_one_and_its_button_goes_to_computers(cx: &mut TestAppContext) {
    // Mended to the new fact: the line is the same for every agent, so it is said once, under the cards of the page for every agent, and it is no longer at the foot of the page of each agent.
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("foot");
    let (_guard, handle, view) = mixed(cx, &Config::default(), &home);
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("agents-other-computers") && !boxes.has("agents-open-computers"), "no computer, no line about one: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // With a computer in the config, the line is there, under the card, and its button goes to Computers.
    super::agent_list::open_again(cx, handle, &view, &with_a_computer());
    super::agent_list::put_in(cx, handle, &view, entries_named(&["Claude Code", "Goose"]).into_iter().zip([State::Ready, State::NotFound]).collect(), &home);
    // The line stands behind More (with the agents of the person's own), so More is opened.
    let boxes = open_more(cx, handle, &view);
    let (card, line) = (boxes.at("select-agents-default"), boxes.at("agents-other-computers"));
    assert!(line.y > card.bottom() - 1.0, "the line about computers is under the card: {card:?} {line:?}");
    assert!(same(line.middle(), boxes.at("agents-open-computers").middle()));
    // It is not on the page of an agent, whose fold is open.
    open_panel(cx, handle, &view, "claude-code");
    let boxes = open_agent_more(cx, handle, &view);
    assert!(!boxes.has("agents-other-computers") && !boxes.has("agents-open-computers"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    back_to_the_list(cx, handle);
    press_into(cx, handle, &view, "agents-open-computers");
    assert!(said(cx, &view).contains("page: computers\n"), "{}", said(cx, &view));
    let _ = std::fs::remove_dir_all(&home);
}
