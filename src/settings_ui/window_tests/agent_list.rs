//! The Agents page as one list: a row for each agent that is here, with how it stands in a word and the one button that goes with it, and
//! in its panel how it opens and Take Cursio out of it; the four places that spoke of agents gone; the rail on a page of its own. Each window
//! has the files of the agents in a home of the test's own (`Places::under`), and a list that the test says (`catalogue_stand_in`): nothing
//! of this computer's agents is read, written or run.

use super::agents_calm::{open_panel, open_tab, press_into};
use super::cursor_rows::into_view;
use super::*;
use crate::catalogue::{self, Entry, State};
use crate::config_edit::Change;
use agents_page::Places;

/// The catalogue's own entries for these names.
pub(super) fn entries_named(names: &[&str]) -> Vec<Entry> {
    let all = catalogue::merged(&Config::default()).entries;
    names.iter().map(|name| all.iter().find(|entry| entry.name == *name).cloned().unwrap_or_else(|| panic!("{name} is in the catalogue"))).collect()
}

/// A home that is the test's own, with nothing in it.
pub(super) fn home_of(name: &str) -> std::path::PathBuf {
    crate::testkit::scratch::fresh(&format!("agent-list-window-{name}"))
}

/// The Agents page with these agents in its list, each in the state given, and their files in `home`.
pub(super) fn the_list(cx: &mut TestAppContext, config: &Config, agents: Vec<(Entry, State)>, home: &std::path::Path) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::Agents, config);
    put_in(cx, handle, &view, agents, home);
    (guard, handle, view)
}

/// The page of the first agent of the list: the window opens on the page for every agent, so a test of one agent's page picks that agent first.
pub(super) fn first_agent(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.agent_page_pick_first(window, cx))).expect("the window is open");
}

/// The page taken to its top, as a person's scroll does, so that what stands first on it (the line back to the list, on the page of an agent) is in sight. The window's root is the base `Root`
/// that `gpui_kit::open_window` puts round the settings, so the view is read out of it: a root that was taken for the view itself left the page where it was, and every press on the line back
/// from a page that had been scrolled fell on nothing.
pub(super) fn at_the_top(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |root, _, cx| {
        let view = root
            .downcast::<gpui_kit::base::Root>()
            .ok()
            .and_then(|root| root.read(cx).view().clone().downcast::<SettingsView>().ok())
            .expect("the root of the window holds the settings");
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(0.0)));
            cx.notify();
        });
    })
    .expect("the window is open");
}

/// Back to the list of the agents from the page of one, where one is open: a press on the line over its head, from the top of the page. Nothing is done where the list stands already. The
/// list is drawn over the page of no agent only, so this is the way from one agent's page to another's.
pub(super) fn back_to_the_list(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Drawn {
    // The top first: the line goes up with the page, so on a page that was taken down it is out of sight and a look for it would find the list's own page and press nothing.
    at_the_top(cx, handle);
    if drawn(cx, handle).has("agent-page-back") {
        click(cx, handle, "agent-page-back");
    }
    // The list is the tab Connections: from the tabs Thread and Workers & access, which have no line back, it is one press on its word in the row of tabs.
    let boxes = drawn(cx, handle);
    if !boxes.has("agent-page-list") && boxes.has("agents-tab-connections") {
        click(cx, handle, "agents-tab-connections");
    }
    drawn(cx, handle)
}

/// The list of the agents with the row of this one in it: the way back from the page of one, and where the agent is not installed and another is here, the line that holds the agents
/// that are not installed pressed open first (they stand folded under it).
pub(super) fn the_row_of(cx: &mut TestAppContext, handle: AnyWindowHandle, key: &str) -> Drawn {
    let boxes = back_to_the_list(cx, handle);
    if !boxes.has(&format!("agent-page-row-{key}")) && boxes.has("agents-missing-toggle") {
        click(cx, handle, "agents-missing-toggle");
    }
    drawn(cx, handle)
}

/// The agents put in the page, with their files in `home`. The page of the picked agent is read from the same home (and its project folder) with what a look at the
/// computer would have found of every agent: all in place, so that a test that wants a fault tells the page its own look (`agents_health::told`).
pub(super) fn put_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, agents: Vec<(Entry, State)>, home: &std::path::Path) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            put_in_view(view, agents, home, cx);
            cx.notify();
        })
    })
    .expect("the window is open");
}

/// `put_in` for a caller that holds the view already (a door of the window, called inside an update).
pub(super) fn put_in_view(view: &mut SettingsView, agents: Vec<(Entry, State)>, home: &std::path::Path, cx: &mut Context<SettingsView>) {
    // The project is the one the page is read for below: the files of both are the test's own, so the list and the page say one thing of how an agent is heard (`agent_page::hearing`).
    view.setup.places = Some(Places::under(home).beside(Some(home.join("project"))));
    view.catalogue_stand_in(agents);
    view.agent_page_in(crate::agent_page::Source::under(home, &home.join("project")), cx);
    view.catalogue_told_health(crate::welcome::Agent::all().iter().map(|agent| (agent.id(), super::agents_health::fine("/stand-in"))).collect(), cx);
}

/// The page taken down so that this control is in the body, as a script would scroll, and drawn again. The box of `settings-body` is
/// the window the page is seen through and it does not move, so the control's place in the page is its distance from the top of that
/// box and what the page is already taken down by.
pub(super) fn scrolled_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn_to(cx, handle, view, name);
    let (body, at) = (first.at("settings-body"), first.at(name));
    let gone = cx.update(|cx| -f32::from(view.read(cx).scroll.offset().y));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            let top = (at.y - body.y + gone - 150.0).max(0.0);
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-top)));
            cx.notify();
        })
    })
    .expect("the window is open");
    drawn(cx, handle)
}

pub(super) fn open_again(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
}

/// What is found for `text`: the rows, as `page/title`, the best first.
pub(super) fn found(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) -> Vec<String> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(text, window, cx);
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
    let seen = said(cx, view);
    let results = seen.lines().find_map(|line| line.trim_start().strip_prefix("results: ")).unwrap_or_default();
    let results = results.rsplit_once(" (the keyboard is on").map_or(results, |(rows, _)| rows);
    results.split("; ").filter(|row| !row.is_empty()).map(str::to_string).collect()
}

// Mended to the NEW fact (the calm shape, `calm.rs`): the Rail page is two cards, five rows and the fold `More` with the other three, and the names are of three words at most:
// `Undo an answer` was `Take an answer back for`, `Outside agents` was `Show agents that run outside Cursio`, `Tile keys` was `Keys for the tiles` and `Trackpad taps` was `Taps for the pull`.
const RAIL_ROWS: [&str; 8] = ["Show", "Side", "Position", "Undo an answer", "Outside agents", "Tile keys", "Trackpad taps", "Peeks"];
/// Opens the fold `More` of the Rail page, as a press on its line does.
fn open_rail_more(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.expanded_advanced.insert(rail_page::MORE_ID);
            cx.notify();
        })
    });
}

/// The controls in the order the page draws them: the three of the card, then the five behind the fold (`RAIL_IN_THE_CARD`).
const RAIL_CONTROLS: [&str; 8] = [
    "rail-show-smart",
    "rail-side-left",
    "rail-outside",
    "rail-position-middle",
    "undo-up",
    "rail-tile-keys",
    "rail-haptics",
    "rail-peeks-briefly",
];

/// How many of `RAIL_CONTROLS` are in the first card.
const RAIL_IN_THE_CARD: usize = 3;

/// MENDED to the NEW fact: the card has three rows and the fold `Advanced (5)` the other five (`Position` and `Undo an answer` went behind it, with the rows that are set once).
#[gpui_kit::test]
fn the_rail_has_a_page_of_its_own_under_agents_with_three_rows_and_a_fold_of_five(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Rail, &Config::default());
    // The fold is shut at first: the page draws its three rows, and the line `Advanced (5)`.
    let boxes = drawn(cx, handle);
    assert!(
        boxes.has("settings-advanced-rail-more") && !boxes.has("rail-tile-keys") && !boxes.has("rail-haptics") && !boxes.has("rail-peeks-briefly") && !boxes.has("undo-up"),
        "the five rows are behind Advanced"
    );
    open_rail_more(cx, &view);
    let boxes = drawn(cx, handle);
    // In the list of pages it comes right after Agents, and has the same left edge.
    // MENDED to the new fact (build172, C6): Customize is a sheet of its own and has no row in the list, so Tools follows Rail (it was Library, then Customize).
    let (agents, rail, tools) = (boxes.at("page-agents"), boxes.at("page-rail"), boxes.at("page-tools"));
    assert!(agents.bottom() <= rail.y + 1.0 && rail.bottom() <= tools.y + 1.0, "Agents, Rail, Tools in that order: {agents:?} {rail:?} {tools:?}");
    assert!(same(agents.x, rail.x), "{agents:?} {rail:?}");
    assert!(said(cx, &view).contains("page: rail\n"));
    // The eight rows are on it, each with the control it had on the Agents page (a script presses them by these names): five in the first card, three in the card of `More`.
    let card = boxes.at("settings-card-0");
    // MENDED to the NEW fact (his A1163d, "the same thing twice", group G5): the rows of the vertical tabs' list stood under a heading of their own in a second card, and the rows of the tabs
    // (the strip's fill, the numbers, the hop of the icon) in a third (build117, t1 and t4). The rows about tabs are on the Appearance page now, with the other rows about tabs, so the
    // Rail page is ONE card, the eight rows of the rail, and nothing else (`rex_rail.rs`).
    // MENDED to the NEW fact (the calm shape): two cards, the rail's five rows and the fold's, and nothing else.
    assert!(
        boxes.has("settings-card-0") && boxes.has("settings-card-1") && !boxes.has("settings-card-2"),
        "two cards, the rail's and the fold's: {:?}",
        boxes.0.keys().filter(|name| name.starts_with("settings-card-")).collect::<Vec<_>>()
    );
    let fold = boxes.at("settings-card-1");
    for (at, control) in RAIL_CONTROLS.iter().enumerate() {
        let (at, card) = (boxes.at(control), if at < RAIL_IN_THE_CARD { card } else { fold });
        assert!(at.x >= card.x && at.right() <= card.right() + 1.0 && at.y >= card.y && at.bottom() <= card.bottom() + 1.0, "{control} is in its card: {at:?} {card:?}");
    }
    for title in RAIL_ROWS {
        let row = format!("settings-row-{}", crate::probe::slug(title, || title.to_string()));
        assert!(boxes.has(&row), "{title}: {row} is drawn");
    }
    // None of them is left on the Agents page, which has no section of that name either.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Agents, window, cx))).unwrap();
    let boxes = drawn(cx, handle);
    for control in RAIL_CONTROLS {
        assert!(!boxes.has(control), "{control} is on the Rail page, and not on Agents too");
    }
    assert!(!boxes.has("settings-header-the-rail"));
}

#[gpui_kit::test]
fn the_controls_of_the_rail_page_write_the_keys_that_they_wrote_on_the_agents_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Rail, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    open_rail_more(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "rail-side-left");
    click(cx, handle, "rail-show-off");
    click(cx, handle, "undo-up");
    // Mended to the NEW fact (his A1107a): the switch of the agents that run outside Cursio is OFF from the start, so its press turns them on.
    click(cx, handle, "rail-outside");
    // The switch of the keys of the tiles is on from the start, so its press turns them off, and writes the key of its own and not the one beside it.
    click(cx, handle, "rail-tile-keys");
    // The taps for the pull are on from the start too: a press turns them off, and writes the key of their own.
    click(cx, handle, "rail-haptics");
    // The peeks are `Briefly` from the start: a press on `Never` writes the key of their own. The eighth row is under the fold of this window, so it is brought into view first,
    // as a script does with `ctlinto`.
    into_view(cx, handle, &view, "rail-peeks-never");
    click(cx, handle, "rail-peeks-never");
    assert_eq!(
        *picked.borrow(),
        [
            Pick::RailSide(config::RailSide::Left),
            Pick::RailShow(config::RailShow::Never),
            Pick::RailUndo(2.5),
            Pick::RailOutside(true),
            Pick::RailTileKeys(false),
            Pick::RailHaptics(false),
            Pick::RailPeeks(config::RailPeeks::Never)
        ],
        "the same picks as the page of the agents gave, and the ones of the new rows"
    );
}

#[gpui_kit::test]
fn a_search_for_a_rail_word_opens_the_rail_page_and_one_for_an_agent_word_the_agents_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for (typed, row) in [
        ("rail", "rail/Show"),
        ("notch", "rail/Show"),
        ("undo", "rail/Undo an answer"),
        ("iterm", "rail/Outside agents"),
        ("middle", "rail/Position"),
        ("tiles", "rail/Tile keys"),
        ("trackpad", "rail/Trackpad taps"),
        ("peeks", "rail/Peeks"),
    ] {
        let rows = found(cx, handle, &view, typed);
        assert!(rows.contains(&row.to_string()), "{typed:?} finds {row}: {rows:?}");
        assert!(rows.iter().all(|found| !found.starts_with("agents/Rail")), "{typed:?}: the rail is not a section of Agents: {rows:?}");
    }
    // The first result of a rail word is on the Rail page, and a press on it opens that page.
    let rows = found(cx, handle, &view, "notch");
    assert_eq!(rows.first().map(String::as_str), Some("rail/Show"), "{rows:?}");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(0, window, cx))).unwrap();
    assert!(said(cx, &view).contains("page: rail\n"), "{}", said(cx, &view));
    // The words that the four places spoke with find the one list now.
    for typed in ["hooks", "skill", "set up", "teach my agents", "set up your agents", "thread", "terminal", "welcome", "opens as"] {
        let rows = found(cx, handle, &view, typed);
        let list = rows.iter().position(|row| row == "agents/Agents on this computer");
        assert!(list.is_some(), "{typed:?} finds the list: {rows:?}");
        // A row of the rail may speak of setting up too ("once set up"), and then it comes after the list, never before it.
        assert!(rows.iter().position(|row| row.starts_with("rail/")).is_none_or(|rail| list < Some(rail)), "{typed:?}: the list comes first: {rows:?}");
    }
    // What is gone is not found under its old name, as a row or as a section.
    for old in ["Set up your agents", "Teach my agents about Cursio", "Thread agents", "How they start"] {
        let rows = found(cx, handle, &view, old);
        assert!(rows.iter().all(|row| !row.ends_with(&format!("/{old}"))), "{old:?} is no title any more: {rows:?}");
    }
}

/// The probe of the row in the list of the page for the agent called `name`.
pub(super) fn row_of(name: &str) -> String {
    format!("agent-page-row-{}", crate::vendors::by_name(name).unwrap_or_else(|| panic!("{name} has a card")).spec().key)
}

#[gpui_kit::test]
fn the_page_has_one_list_with_a_line_for_each_agent_that_is_here_and_no_other_place_that_speaks_of_agents(cx: &mut TestAppContext) {
    // the Agents page: one list, a line for each agent (the mark with its ring, the name, one word of how it stands), and the page of the picked one behind a press on its line; what a row
    // used to carry is on that page, and the note, the caps and the checkpoints are behind More. Mended to the new fact (the calm list): the lines follow one another down the list.
    let home = home_of("three");
    let config = Config::parse("acp_agents = [\"Claude Code\"]\n").unwrap();
    let agents = entries_named(&["Claude Code", "Codex", "Aider"]);
    let states = [State::Ready, State::NeedsSignIn, State::Found];
    let (_guard, handle, view) = the_list(cx, &config, agents.into_iter().zip(states).collect(), &home);
    let boxes = drawn(cx, handle);
    // One line for each agent that has a card, one under another, in the order of the first screen. Aider is no agent of the nine: it has no line and its facts are in the dump.
    let rows: Vec<Spot> = ["Claude Code", "Codex"].iter().map(|name| boxes.at(&row_of(name))).collect();
    assert!(rows.windows(2).all(|pair| pair[0].bottom() <= pair[1].y + 1.0), "the lines follow one another down the list: {rows:?}");
    assert!(!boxes.0.keys().any(|name| name.starts_with("agent-page-row-aider")), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let seen = said(cx, &view);
    assert!(seen.contains("agent claude-code: ready; opens as a thread; set up off\n"), "{seen}");
    // MENDED to the new fact (`open_in`): an agent opens as a Thread where nothing says otherwise, so Codex, which no list names, is a Thread as Claude Code is.
    assert!(seen.contains("agent codex: needs sign-in; opens as a thread; set up off\n"), "{seen}");
    assert!(seen.contains("agent aider: found; opens as one way; set up nothing to set up\n"), "{seen}");
    // The word of each is one of the five, and the one button it has at rest goes with it: a step that is left, a sign-in, none. An agent that is only found is not
    // called ready (`welcome::stand::Stand::Found`: nothing says it is signed in), and has no button on this page.
    assert!(seen.contains("  stand claude-code: Needs setup [Set up]\n"), "{seen}");
    assert!(seen.contains("  stand codex: Needs sign-in [Sign in]\n"), "{seen}");
    // The word of an agent that is only found is no concern of this test (it said `Found` and says `Installed` now): what it holds is that the agent has a line of its stand and no button.
    assert!(seen.lines().any(|line| line.starts_with("  stand aider: ") && line.ends_with("[no button]")), "{seen}");
    // What a row used to carry is not on the list: the old names of its buttons are not drawn anywhere.
    for name in [
        "catalogue-start-claude-code",
        "catalogue-check-claude-code",
        "setup-out-claude-code",
        "catalogue-start-aider",
        "setup-aider",
        "catalogue-signin-aider",
        "catalogue-install-aider",
        "catalogue-row-claude-code",
        "catalogue-state-claude-code",
        "agent-more-claude-code",
    ] {
        assert!(!boxes.has(name), "{name}: not on the page");
    }
    // The four places that spoke of agents are not on the page.
    for name in ["teach-run", "teach-remove", "open-welcome", "acp-claude-code", "teach-tick-claude", "state-teach-none"] {
        assert!(!boxes.has(name), "{name} is gone");
    }
    for name in ["settings-header-thread-agents", "settings-header-teach-my-agents-about-cursio", "settings-header-how-they-start", "settings-header-setting-up", "settings-row-set-up-your-agents"] {
        assert!(!boxes.has(name), "{name} is gone");
    }
    // Mended to the new fact (the tabs): the note, the helpers, the tab that an agent brings forward, the levels, the number of agents each and the checkpoints are rows of the tab Workers & access,
    // in view at once, and none of them is on the tab that has the list.
    let boxes = drawn(cx, handle);
    let on_workers = ["tell-agents", "agents-may-start", "agents-may-focus", "agent-levels-up", "agent-each-up", "keep-checkpoints"];
    for name in on_workers {
        assert!(!boxes.has(name), "{name} is on the tab Workers & access and not on the tab with the list");
    }
    let boxes = open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    for name in on_workers {
        assert!(boxes.has(name), "{name} is on the tab Workers & access");
    }
    // DELETED (rule 8, a pin of look): the note stood under `agent-page-head` here. The head is pinned over the body now (`agent_page_around`) and opening More has scrolled the body under it, so the
    // order of their two boxes says nothing of the page.
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_list_has_a_line_for_each_agent_of_the_catalogue_with_three_agents_and_with_nine_one_under_another(cx: &mut TestAppContext) {
    // MENDED to the new fact (the calm list): the row of marks was one line tall whatever the number of agents; the list has a line for each agent that is here, so it is longer for nine than for
    // three. DELETED (rule 8, a pin of look): that the row was as tall with three agents as with nine.
    // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
    let names = ["Claude Code", "Codex", "Gemini CLI", "Cursor Agent", "Grok Build", "pi", "OpenCode", "omp", "dsh"];
    let home = home_of("nine");
    let mut length = Vec::new();
    for count in [3, 9] {
        let agents: Vec<(Entry, State)> = entries_named(&names[..count]).into_iter().map(|entry| (entry, State::Ready)).collect();
        let (_guard, handle, view) = the_list(cx, &Config::default(), agents, &home);
        let boxes = drawn(cx, handle);
        length.push(boxes.at("agent-page-list").h);
        // Every agent of the catalogue has a line, one under another, and the lines do not lie over one another.
        let keys: Vec<&'static str> = cx.update(|cx| view.read(cx).catalogue_entries().iter().filter_map(agents_page::follows).map(|agent| agent.spec().key).collect());
        assert_eq!(keys.len(), count, "a key for each agent that was given: {keys:?}");
        let mut last = f32::MIN;
        for key in keys {
            let at = boxes.at(&format!("agent-page-row-{key}"));
            assert!(at.y >= last - 1.0, "{key}: the lines go down the list, one under another ({} after {last})", at.y);
            last = at.bottom();
        }
    }
    assert!(length[1] > length[0], "the list has more lines with nine agents in the catalogue than with three: {length:?}");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_set_up_button_writes_the_skill_and_the_hooks_and_turns_the_note_on_and_taking_cursio_out_takes_only_cursios_away(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    // the page of an agent: the `Set up` of its line of hooks and skill is the button of a step that is left, and what turning it off did is `Take out` in the same line;
    // the note's own switch is behind More.
    let home = home_of("switch");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    std::fs::create_dir_all(home.join(".omp/agent")).unwrap();
    std::fs::write(home.join(".claude/settings.json"), r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"my-own-hook"}]}]}}"#).unwrap();
    let agents = || entries_named(&["Claude Code", "omp"]).into_iter().map(|entry| (entry, State::Ready)).collect::<Vec<_>>();
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents(), &home);
    let (picked, _listening) = listen(cx, &view);
    let seen = said(cx, &view);
    // MENDED to the new fact (`open_in`): a Thread is what Claude Code opens as where nothing says otherwise.
    assert!(seen.contains("agent claude-code: ready; opens as a thread; set up off\n") && seen.contains("agent omp: ready;") && seen.contains("; set up off\n"), "{seen}");
    assert!(seen.contains("  stand claude-code: Needs setup [Set up]\n") && seen.contains("  stand omp: Needs setup [Set up]\n"), "{seen}");

    // The button of Claude Code puts the skill and the hooks in, and turns on the note that a session is told at its start.
    open_panel(cx, handle, &view, "claude-code");
    press_into(cx, handle, &view, "agent-page-hooks-set-up");
    cx.run_until_parked();
    assert_eq!(*picked.borrow(), [Pick::TellAgents(true)]);
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("agent claude-code: ready; opens as a thread; set up on\n"), "{}", said(cx, &view));
    assert!(said(cx, &view).contains("  stand claude-code: Ready [no button]\n"), "{}", said(cx, &view));
    assert!(!boxes.has("agent-page-hooks-set-up") && boxes.has("agent-page-hooks-take-out"), "a page that is done has no Set up, and has the way out: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(home.join(".claude/skills/cursio/SKILL.md").exists());
    let claude = std::fs::read_to_string(home.join(".claude/settings.json")).unwrap();
    assert!(claude.contains("SessionStart") && claude.contains("my-own-hook"), "{claude}");
    // omp has a skill and no hooks: its button links the skill and says that it is all there is, and asks no note of a session.
    assert!(!home.join(".omp/agent/skills/cursio").exists());
    let boxes = open_panel(cx, handle, &view, "omp");
    assert!(boxes.has("agent-page-hooks-set-up"), "the other agent still has its own: {:?}", boxes.0.keys().collect::<Vec<_>>());
    press_into(cx, handle, &view, "agent-page-hooks-set-up");
    cx.run_until_parked();
    drawn(cx, handle);
    assert!(home.join(".omp/agent/skills/cursio/SKILL.md").exists());
    assert_eq!(*picked.borrow(), [Pick::TellAgents(true)], "omp takes no hint: the note is not asked for again");
    assert!(said(cx, &view).contains("agent omp: ready; opens as a thread; set up on\n"), "{}", said(cx, &view));

    // The note has its own switch, on the tab Workers & access, which leaves the skill and the hooks where they are.
    let on = Config { tell_agents: true, ..Config::default() };
    open_again(cx, handle, &view, &on);
    put_in(cx, handle, &view, agents(), &home);
    // The window keeps the agent that was picked: the note's switch is a row of the tab Workers & access, which is pressed first.
    open_tab(cx, handle, &view, crate::settings_ui::agent_card::Tab::Workers);
    // The page has one line more at its head since build172 (C6): the switch is taken down to, as a script would scroll.
    scrolled_to(cx, handle, &view, "tell-agents");
    click(cx, handle, "tell-agents");
    assert_eq!(picked.borrow().last(), Some(&Pick::TellAgents(false)));
    assert!(home.join(".claude/skills/cursio/SKILL.md").exists());
    assert!(std::fs::read_to_string(home.join(".claude/settings.json")).unwrap().contains("SessionStart"));

    // Taking Cursio out is in the line of the page. Mended to the new fact: the first press only says what it would change, with the paths, and writes nothing; Cancel lets the look go;
    // the press after the look takes Cursio's skill and hooks away and leaves the person's own hook.
    open_panel(cx, handle, &view, "claude-code");
    assert!(drawn(cx, handle).has("agent-page-hooks-take-out"), "Take out is on the page of an agent that Cursio is in");
    let settings_before = std::fs::read_to_string(home.join(".claude/settings.json")).unwrap();
    press_into(cx, handle, &view, "agent-page-hooks-take-out");
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("cursio take out would: ") && seen.contains(".claude/skills/cursio") && seen.contains(".claude/settings.json"), "the paths first: {seen}");
    assert!(boxes.has("agent-page-hooks-take-out-sure") && boxes.has("agent-page-hooks-take-out-cancel") && !boxes.has("agent-page-hooks-take-out"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(home.join(".claude/skills/cursio/SKILL.md").exists(), "a look changed nothing");
    assert_eq!(std::fs::read_to_string(home.join(".claude/settings.json")).unwrap(), settings_before, "a look changed nothing");
    press_into(cx, handle, &view, "agent-page-hooks-take-out-cancel");
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-page-hooks-take-out") && !boxes.has("agent-page-hooks-take-out-sure") && !said(cx, &view).contains("cursio take out would: "), "Cancel lets the look go");
    assert!(home.join(".claude/skills/cursio/SKILL.md").exists());
    press_into(cx, handle, &view, "agent-page-hooks-take-out");
    cx.run_until_parked();
    drawn(cx, handle);
    press_into(cx, handle, &view, "agent-page-hooks-take-out-sure");
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    // MENDED to the new fact (`open_in`): nothing was said of how Claude Code opens, so it opens as a thread.
    assert!(said(cx, &view).contains("agent claude-code: ready; opens as a thread; set up off\n"), "{}", said(cx, &view));
    assert!(!boxes.has("agent-page-hooks-take-out") && boxes.has("agent-page-hooks-set-up"), "taken out: the page has its Set up again");
    assert!(!home.join(".claude/skills/cursio").exists());
    let cleaned = std::fs::read_to_string(home.join(".claude/settings.json")).unwrap();
    assert!(cleaned.contains("my-own-hook") && !cleaned.contains("SessionStart"), "{cleaned}");
    assert!(home.join(".omp/agent/skills/cursio/SKILL.md").exists(), "omp's is not touched by Claude's take-out");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn a_part_set_up_agent_says_what_is_missing_and_a_press_on_its_set_up_finishes_it(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    let home = home_of("part");
    let places = Places::under(&home);
    places.library.ensure_builtin_skill("cursio").expect("the built-in skill");
    // The skill is linked and the hooks are not.
    let skills = places.folders.skills_dir(crate::library::Agent::Claude).unwrap();
    std::fs::create_dir_all(&skills).unwrap();
    crate::testkit::library_skills::install(&places.library, crate::library::Agent::Claude, &places.folders, &["cursio".to_string()]);
    let agents = || entries_named(&["Claude Code"]).into_iter().map(|entry| (entry, State::Ready)).collect::<Vec<_>>();
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents(), &home);
    let seen = said(cx, &view);
    assert!(seen.contains("agent claude-code: ready; opens as a thread; set up partly, missing status\n"), "{seen}");
    // the calm Agents page (build6_settings_agents): a part way set up agent needs setup, and its button finishes it.
    assert!(seen.contains("  stand claude-code: Needs setup [Set up]\n"), "{seen}");
    open_panel(cx, handle, &view, "claude-code");
    press_into(cx, handle, &view, "agent-page-hooks-set-up");
    cx.run_until_parked();
    drawn(cx, handle);
    assert!(said(cx, &view).contains("; set up on\n"), "{}", said(cx, &view));
    assert!(said(cx, &view).contains("  stand claude-code: Ready [no button]\n"), "{}", said(cx, &view));
    assert!(std::fs::read_to_string(home.join(".claude/settings.json")).unwrap().contains("SessionStart"));
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_choice_of_how_an_agent_opens_picks_the_same_thing_the_switch_of_how_they_start_picked(cx: &mut TestAppContext) {
    // MENDED to the new fact (`open_in`): a Thread is what an agent opens as where nothing is said, so the press that does nothing is Thread and the first change is the Terminal; the choice
    // writes the keys of the old switch and, for an agent that has a card, the word that every door reads (`[agent_start.KEY] open_in`).
    let home = home_of("opens");
    let agents = || entries_named(&["Claude Code", "pi"]).into_iter().map(|entry| (entry, State::Ready)).collect::<Vec<_>>();
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents(), &home);
    let (picked, _listening) = listen(cx, &view);
    // the page of an agent: the choice is in its frame `Cursio in`.
    open_panel(cx, handle, &view, "claude-code");
    // It opens as a thread to begin with: a press on the one it is does nothing, and a press on Terminal asks for the Terminal.
    press_into(cx, handle, &view, "opens-claude-code-thread");
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
    press_into(cx, handle, &view, "opens-claude-code-terminal");
    assert_eq!(*picked.borrow(), [Pick::AcpAgent("Claude Code".to_string(), false)]);
    let changes = picked.borrow()[0].changes();
    let word = Change::SetForAgent { agent: "claude", key: "open_in", value: crate::config_edit::Setting::Text("terminal".to_string()) };
    assert_eq!(changes, [Change::RemoveAcp("Claude Code".to_string()), word]);
    let written = Config::parse(&crate::config_edit::apply("", &changes).unwrap()).unwrap();
    assert_eq!(written.open_in_of(crate::vendors::VendorId::Claude), Some(crate::config::OpenIn::Terminal));
    // With the file saying so, the choice shows the Terminal and the way back is Thread.
    open_again(cx, handle, &view, &written);
    put_in(cx, handle, &view, agents(), &home);
    open_panel(cx, handle, &view, "claude-code");
    assert!(said(cx, &view).contains("agent claude-code: ready; opens as the terminal;"), "{}", said(cx, &view));
    press_into(cx, handle, &view, "opens-claude-code-thread");
    assert_eq!(picked.borrow().last(), Some(&Pick::AcpAgent("Claude Code".to_string(), true)));
    let back = Change::ResetForAgent { agent: "claude", key: "open_in" };
    assert_eq!(picked.borrow().last().unwrap().changes(), [Change::AddAcp("Claude Code".to_string()), Change::RemoveOwnScreen("Claude Code".to_string()), back]);
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn a_thread_that_is_asked_for_and_is_not_on_this_computer_stays_in_the_list_and_says_so(cx: &mut TestAppContext) {
    let home = home_of("missing");
    let config = Config::parse("acp_agents = [\"Gemini CLI\"]\n").unwrap();
    let agents = entries_named(&["Claude Code", "Gemini CLI", "Codex"]);
    let states = [State::Ready, State::NotFound, State::NotFound];
    let (_guard, handle, view) = the_list(cx, &config, agents.into_iter().zip(states).collect(), &home);
    let boxes = drawn(cx, handle);
    // Gemini was switched on and is not here: it is in the list, and its page has no button to set it up. Codex is not asked for and is not here: it is folded under the line that counts the agents
    // that are not installed (MENDED to the new fact: the list is what the person has or asked for).
    assert!(boxes.has(&row_of("Gemini CLI")) && !boxes.has(&row_of("Codex")) && boxes.has("agent-list-not-installed"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let boxes = open_panel(cx, handle, &view, "gemini-cli");
    assert!(!boxes.has("agent-page-hooks-set-up"), "no step to take for an agent that is not here: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let seen = said(cx, &view);
    assert!(seen.contains("agent gemini-cli: not found; opens as a thread; set up nothing to set up\n"), "{seen}");
    assert!(seen.contains("  stand gemini-cli: Not installed ["), "{seen}");
    // MENDED to the new fact (`agent_page_retire`): the card that opened under the row had `Opens as` with the way to get the agent; the page of an agent that is not here has the frame
    // that gets it (the head's Install, the commands to copy, the homepage) in the place of the frame `Cursio in`, where the way an agent opens is set.
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-page-frame-get") && boxes.has("agent-page-action-install") && boxes.has("agent-page-homepage"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("agent-page-frame-cursio") && !boxes.has("opens-gemini-cli-thread"), "Cursio is not in an agent that is not here: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn a_person_with_no_agent_yet_sees_one_line_that_counts_the_agents_and_opens_them_and_not_a_line_for_each(cx: &mut TestAppContext) {
    let home = home_of("newcomer");
    let names = ["Claude Code", "Gemini CLI", "Codex"];
    let (_guard, handle, _view) = the_list(cx, &Config::default(), entries_named(&names).into_iter().zip([State::NotFound, State::NotFound, State::NotFound]).collect(), &home);
    let boxes = drawn(cx, handle);
    // Nothing is here and nothing was asked for: the list is the one line that says how many can be had, with the way to open them, and no line of an agent with a button of its own.
    assert!(boxes.has("agent-list-not-installed") && boxes.has("agents-missing-toggle"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(names.iter().all(|name| !boxes.has(&row_of(name))), "no line for an agent that is not here: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // Pressed, the line opens the agents, each with the way to get it.
    click(cx, handle, "agents-missing-toggle");
    let boxes = drawn(cx, handle);
    assert!(names.iter().all(|name| boxes.has(&row_of(name))), "the line opens every agent: {:?}", boxes.0.keys().collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&home);
}
