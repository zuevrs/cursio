//! The Agents page as one list: a row for each agent that is here, with how it stands in a word and the one button that goes with it, and
//! in its panel how it opens and Take Cursio out of it; the four places that spoke of agents gone; the rail on a page of its own. Each window
//! has the files of the agents in a home of the test's own (`Places::under`), and a list that the test says (`catalogue_stand_in`): nothing
//! of this computer's agents is read, written or run.

use super::agents_calm::{open_more, open_panel};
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

pub(super) fn put_in(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, agents: Vec<(Entry, State)>, home: &std::path::Path) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.setup.places = Some(Places::under(home));
            view.catalogue_stand_in(agents);
            cx.notify();
        })
    })
    .expect("the window is open");
}

/// The page taken down so that this control is in the body, as a script would scroll, and drawn again. The box of `settings-body` is
/// the window the page is seen through and it does not move, so the control's place in the page is its distance from the top of that
/// box and what the page is already taken down by.
pub(super) fn scrolled_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn(cx, handle);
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

// Mended to the NEW fact (build274, the keys of the tiles; build275, the pull of the rail; build276, the peeks): the card of the rail has a sixth row, `Keys for the tiles`, after
// the one for the agents started outside Cursio, a seventh, `Taps for the pull`, after it, and an eighth, `Peeks`, the last.
const RAIL_ROWS: [&str; 8] = [
    "Show",
    "Side",
    "Position",
    "Take an answer back for",
    "Show agents started outside Cursio",
    "Keys for the tiles",
    "Taps for the pull",
    "Peeks",
];
const RAIL_CONTROLS: [&str; 8] = [
    "rail-show-smart",
    "rail-side-left",
    "rail-position-middle",
    "undo-up",
    "rail-outside",
    "rail-tile-keys",
    "rail-haptics",
    "rail-peeks-briefly",
];

#[gpui_kit::test]
fn the_rail_has_a_page_of_its_own_under_agents_with_its_eight_rows_in_one_card(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Rail, &Config::default());
    let boxes = drawn(cx, handle);
    // In the list of pages it comes right after Agents, and has the same left edge.
    // MENDED to the new fact (build172, C6): Customize is a sheet of its own and has no row in the list, so Tools follows Rail (it was Library, then Customize).
    let (agents, rail, tools) = (boxes.at("page-agents"), boxes.at("page-rail"), boxes.at("page-tools"));
    assert!(agents.bottom() <= rail.y + 1.0 && rail.bottom() <= tools.y + 1.0, "Agents, Rail, Tools in that order: {agents:?} {rail:?} {tools:?}");
    assert!(same(agents.x, rail.x), "{agents:?} {rail:?}");
    assert!(said(cx, &view).contains("page: rail\n"));
    // The six rows are on it, each with the control it had on the Agents page (a script presses them by these names; the sixth is new), in a card, and in no other.
    let card = boxes.at("settings-card-0");
    // Mended to the NEW fact (build117, t1 and t4): the rows of the vertical tabs' list stand under a heading of their own, in a second card, and
    // the rows of the tabs (the strip's fill, the numbers, the hop of the icon) under another, in a third; the six rows of the rail are all still
    // in the first one and nothing else is in it (`rex_rail.rs`).
    assert!(
        boxes.has("settings-card-2") && !boxes.has("settings-card-3"),
        "three cards, the rail's, the vertical tabs' and the tabs': {:?}",
        boxes.0.keys().filter(|name| name.starts_with("settings-card-")).collect::<Vec<_>>()
    );
    for control in RAIL_CONTROLS {
        let at = boxes.at(control);
        assert!(at.x >= card.x && at.right() <= card.right() + 1.0 && at.y >= card.y && at.bottom() <= card.bottom() + 1.0, "{control} is in the card: {at:?} {card:?}");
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
    click(cx, handle, "rail-side-left");
    click(cx, handle, "rail-show-off");
    click(cx, handle, "undo-up");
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
            Pick::RailOutside(false),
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
        ("undo", "rail/Take an answer back for"),
        ("iterm", "rail/Show agents started outside Cursio"),
        ("middle", "rail/Position"),
        ("tiles", "rail/Keys for the tiles"),
        ("trackpad", "rail/Taps for the pull"),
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

#[gpui_kit::test]
fn the_page_has_one_list_with_a_row_for_each_agent_that_is_here_and_no_other_place_that_speaks_of_agents(cx: &mut TestAppContext) {
    // the calm Agents page (build6_settings_agents): a row is one line (the mark, the name, a word, one button where a step is left, a
    // chevron); what a row used to carry is in its panel, one press away, and the note, the caps and the checkpoints are behind More.
    let home = home_of("three");
    let config = Config::parse("acp_agents = [\"Claude Code\"]\n").unwrap();
    let agents = entries_named(&["Claude Code", "Codex", "Aider"]);
    let states = [State::Ready, State::NeedsSignIn, State::Found];
    let (_guard, handle, view) = the_list(cx, &config, agents.into_iter().zip(states).collect(), &home);
    let boxes = drawn(cx, handle);
    // One row for each, in the order of the first screen, each named and with its state in a word.
    let ids = ["claude-code", "codex", "aider"];
    let rows: Vec<Spot> = ids.iter().map(|id| boxes.at(&format!("catalogue-row-{id}"))).collect();
    assert!(rows.windows(2).all(|pair| pair[0].y + 40.0 < pair[1].y), "the rows follow one another: {rows:?}");
    for id in ids {
        assert!(boxes.has(&format!("catalogue-state-{id}")), "{id} says its state");
    }
    let seen = said(cx, &view);
    assert!(seen.contains("agent claude-code: ready; opens as a thread; set up off\n"), "{seen}");
    assert!(seen.contains("agent codex: needs sign-in; opens as the terminal; set up off\n"), "{seen}");
    assert!(seen.contains("agent aider: found; opens as one way; set up nothing to set up\n"), "{seen}");
    // The word of each is one of the five, and the one button it has at rest goes with it: a step that is left, a sign-in, none.
    assert!(seen.contains("  stand claude-code: Needs one step [Set up]\n"), "{seen}");
    assert!(seen.contains("  stand codex: Needs sign-in [Sign in]\n"), "{seen}");
    assert!(seen.contains("  stand aider: Ready [no button]\n"), "{seen}");
    // The button is at the right of the name, on its line, a hit high, and the chevron ends the line.
    let body = boxes.at("settings-body");
    for (id, button) in [("claude-code", "setup-claude-code"), ("codex", "catalogue-signin-codex")] {
        let (title, button, chevron) = (boxes.at(&format!("catalogue-row-{id}")), boxes.at(button), boxes.at(&format!("agent-more-{id}")));
        assert!(button.x >= title.right() - 1.0 && chevron.x >= button.right() - 1.0 && chevron.right() <= body.right() + 1.0, "{id}: {title:?} {button:?} {chevron:?}");
        assert!(button.h >= crate::controls::HIT - 1.0 && same(button.middle(), title.middle()), "{id}: the button is on the line of the name: {title:?} {button:?}");
        assert!(chevron.w >= crate::controls::HIT - 1.0 && chevron.h >= crate::controls::HIT - 1.0 && same(chevron.middle(), title.middle()), "{id}: {title:?} {chevron:?}");
    }
    // What a row used to carry is not on it at rest: it is in the panel that a press opens.
    for name in [
        "catalogue-start-claude-code",
        "catalogue-check-claude-code",
        "opens-claude-code-thread",
        "opens-claude-code-terminal",
        "setup-out-claude-code",
        "catalogue-start-aider",
        "setup-aider",
        "catalogue-signin-aider",
        "catalogue-install-aider",
    ] {
        assert!(!boxes.has(name), "{name}: not on a row at rest");
    }
    // The four places that spoke of agents are not on the page.
    for name in ["teach-run", "teach-remove", "open-welcome", "acp-claude-code", "teach-tick-claude", "state-teach-none"] {
        assert!(!boxes.has(name), "{name} is gone");
    }
    for name in ["settings-header-thread-agents", "settings-header-teach-my-agents-about-cursio", "settings-header-how-they-start", "settings-header-setting-up", "settings-row-set-up-your-agents"] {
        assert!(!boxes.has(name), "{name} is gone");
    }
    // The note, the caps and the checkpoints are behind More while it is shut, and under the list when it is opened.
    let behind = ["tell-agents", "agents-may-start", "agent-levels-up", "agent-each-up", "agents-may-focus", "keep-checkpoints"];
    for name in behind {
        assert!(!boxes.has(name), "{name} is behind More, which is shut");
    }
    let boxes = open_more(cx, handle, &view);
    for name in behind {
        assert!(boxes.has(name), "{name} is in More");
    }
    assert!(boxes.at("tell-agents").y > boxes.at("catalogue-row-aider").y, "under the list");
    let _ = std::fs::remove_dir_all(&home);
}

/// P3-7 of the third audit: how an agent opens is in one place in every row. It wrapped to a line under the buttons in a row that has an account chip and
/// stood at the right end of the buttons in one that has none, so it was in a different place from row to row. MENDED to the new fact (the open card in
/// four groups, `catalogue_page/card.rs`): it is the first row of the group `Use`, over the buttons of `Setup`, whether the panel has an account chip or
/// none, and it begins at one left edge in every panel (the labels of the groups are one column wide).
#[gpui_kit::test]
fn how_an_agent_opens_is_the_first_row_of_the_first_group_in_every_panel_with_a_chip_or_without_one(cx: &mut TestAppContext) {
    // the calm Agents page (build6_settings_agents): the choice is in the row's panel, which a press on the row opens (one at a time).
    let home = home_of("opens");
    // Grok is the agent with two forms and no account chip: Gemini CLI has one since it is a Product (`fix16_agent_dsh_gemini`).
    let ids = ["claude-code", "codex", "grok", "opencode"];
    let agents = entries_named(&["Claude Code", "Codex", "Grok", "OpenCode"]);
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents.into_iter().map(|entry| (entry, State::Found)).collect(), &home);
    for width in [900.0, 640.0] {
        super::welcome_settings::narrow(cx, handle, width, 900.0);
        let (mut with_chip, mut without) = (0, 0);
        let mut left = None;
        for id in ids {
            let boxes = open_panel(cx, handle, &view, id);
            let (start, thread, group) = (boxes.at(&format!("catalogue-start-{id}")), boxes.at(&format!("opens-{id}-thread")), boxes.at(&format!("agent-group-{id}-use")));
            let chip = boxes.0.keys().any(|name| name.starts_with("account-switch-"));
            if chip { with_chip += 1 } else { without += 1 }
            // The first group of its panel, over the buttons of Setup, whether that panel has an account chip or none.
            assert!(thread.y >= group.y - 1.0 && thread.y <= group.y + 8.0, "{width}: {id} (chip: {chip}): how it opens is the first row of Use: {group:?} {thread:?}");
            assert!(thread.bottom() <= start.y + 1.0, "{width}: {id} (chip: {chip}): how it opens is over the buttons: {thread:?} {start:?}");
            // And at the same left edge in every panel: the choice is the first thing on its line.
            let first = *left.get_or_insert(thread.x);
            assert!(same(thread.x, first), "{width}: {id} (chip: {chip}): the choice begins at {} and not at {first}", thread.x);
        }
        assert!(with_chip > 0 && without > 0, "{width}: the panels are of both kinds, with a chip and without: {with_chip} {without}");
    }
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_list_is_drawn_with_three_agents_and_with_nine_and_the_longer_one_is_longer_with_every_row_in_its_place(cx: &mut TestAppContext) {
    let names = ["Claude Code", "Codex", "Gemini CLI", "Cursor Agent", "Grok", "pi", "OpenCode", "omp", "dsh"];
    let home = home_of("nine");
    let mut length = Vec::new();
    for count in [3, 9] {
        let agents: Vec<(Entry, State)> = entries_named(&names[..count]).into_iter().map(|entry| (entry, State::Ready)).collect();
        let (_guard, handle, view) = the_list(cx, &Config::default(), agents, &home);
        // the calm Agents page (build6_settings_agents): the page is a sentence, one card of rows and the foot, and it may fit the window
        // with three rows and with nine, so it is the card that is longer, by a row of 44 for each.
        length.push(drawn(cx, handle).at("agent-list").h);
        // Every agent has a row, and the button of its step; the rows do not lie over one another, taking the page down to each.
        let mut last = f32::MIN;
        for (at, entry) in entries_named(&names[..count]).iter().enumerate() {
            let boxes = scrolled_to(cx, handle, &view, &format!("catalogue-row-{}", entry.id));
            let (title, button) = (boxes.at(&format!("catalogue-row-{}", entry.id)), boxes.at(&format!("setup-{}", entry.id)));
            let body = boxes.at("settings-body");
            // The body's box is the window the page is seen through, and it does not move with the scroll.
            let offset = cx.update(|cx| f32::from(view.read(cx).scroll.offset().y));
            assert!(title.y >= body.y - 1.0 && button.bottom() <= body.bottom() + 1.0, "{} is in the page's window after it was scrolled to: {title:?} {button:?} {body:?}", entry.name);
            assert!(same(title.middle(), button.middle()), "{}: the button is on the line of the name: {title:?} {button:?}", entry.name);
            // What is compared is the order the rows are in: how far each is from the top of the content (the first row is the highest),
            // which is its distance from the top of the window and the length of the page that was taken down.
            let top = title.y - body.y - offset;
            assert!(top > last, "{}: the rows go down the page, one after another ({top} after {last})", entry.name);
            last = top;
            assert!(at < count);
        }
    }
    assert!(length[1] > length[0] + 5.0 * 40.0, "six more rows make the card longer by six rows: {length:?}");
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_set_up_button_writes_the_skill_and_the_hooks_and_turns_the_note_on_and_taking_cursio_out_takes_only_cursios_away(cx: &mut TestAppContext) {
    if !crate::testkit::links::allowed() { return; }
    // the calm Agents page (build6_settings_agents): the Set up switch of a row is the Set up button of a row that has a step left, and
    // what turning it off did is `Take Cursio out of it` in the row's panel; the note's own switch is behind More.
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
    assert!(seen.contains("agent claude-code: ready; opens as the terminal; set up off\n") && seen.contains("agent omp: ready;") && seen.contains("; set up off\n"), "{seen}");
    assert!(seen.contains("  stand claude-code: Needs one step [Set up]\n") && seen.contains("  stand omp: Needs one step [Set up]\n"), "{seen}");

    // The button of Claude Code puts the skill and the hooks in, and turns on the note that a session is told at its start.
    click(cx, handle, "setup-claude-code");
    cx.run_until_parked();
    assert_eq!(*picked.borrow(), [Pick::TellAgents(true)]);
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("agent claude-code: ready; opens as the terminal; set up on\n"), "{}", said(cx, &view));
    assert!(said(cx, &view).contains("  stand claude-code: Ready [no button]\n"), "{}", said(cx, &view));
    assert!(!boxes.has("setup-claude-code") && boxes.has("setup-omp"), "a row that is done has no button, and the other still has its own");
    assert!(home.join(".claude/skills/cursio/SKILL.md").exists());
    let claude = std::fs::read_to_string(home.join(".claude/settings.json")).unwrap();
    assert!(claude.contains("SessionStart") && claude.contains("my-own-hook"), "{claude}");
    // omp has a skill and no hooks: its button links the skill and says that it is all there is, and asks no note of a session.
    assert!(!home.join(".omp/agent/skills/cursio").exists());
    click(cx, handle, "setup-omp");
    cx.run_until_parked();
    drawn(cx, handle);
    assert!(home.join(".omp/agent/skills/cursio/SKILL.md").exists());
    assert_eq!(*picked.borrow(), [Pick::TellAgents(true)], "omp takes no hint: the note is not asked for again");
    assert!(said(cx, &view).contains("agent omp: ready; opens as a thread; set up on\n"), "{}", said(cx, &view));

    // The note has its own switch, behind More, which leaves the skill and the hooks where they are.
    let on = Config { tell_agents: true, ..Config::default() };
    open_again(cx, handle, &view, &on);
    put_in(cx, handle, &view, agents(), &home);
    open_more(cx, handle, &view);
    // The page has one line more at its head since build172 (C6), which takes the switch under the fold: it is taken down to, as a script would scroll.
    scrolled_to(cx, handle, &view, "tell-agents");
    click(cx, handle, "tell-agents");
    assert_eq!(picked.borrow().last(), Some(&Pick::TellAgents(false)));
    assert!(home.join(".claude/skills/cursio/SKILL.md").exists());
    assert!(std::fs::read_to_string(home.join(".claude/settings.json")).unwrap().contains("SessionStart"));

    // Taking Cursio out is in the panel of the row: it takes Cursio's skill and hooks away and leaves the person's own hook.
    scrolled_to(cx, handle, &view, "catalogue-row-claude-code");
    open_panel(cx, handle, &view, "claude-code");
    assert!(drawn(cx, handle).has("setup-out-claude-code"), "Take Cursio out of it is in the panel of a row that Cursio is in");
    click(cx, handle, "setup-out-claude-code");
    cx.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("agent claude-code: ready; opens as the terminal; set up off\n"), "{}", said(cx, &view));
    assert!(!boxes.has("setup-out-claude-code") && boxes.has("setup-claude-code"), "taken out: the row has its Set up again");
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
    crate::library_skills::install(&places.library, crate::library::Agent::Claude, &places.folders, &["cursio".to_string()]);
    let agents = || entries_named(&["Claude Code"]).into_iter().map(|entry| (entry, State::Ready)).collect::<Vec<_>>();
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents(), &home);
    let seen = said(cx, &view);
    assert!(seen.contains("agent claude-code: ready; opens as the terminal; set up partly, missing status\n"), "{seen}");
    // the calm Agents page (build6_settings_agents): a part way set up agent needs one step, and its button finishes it.
    assert!(seen.contains("  stand claude-code: Needs one step [Set up]\n"), "{seen}");
    click(cx, handle, "setup-claude-code");
    cx.run_until_parked();
    drawn(cx, handle);
    assert!(said(cx, &view).contains("; set up on\n"), "{}", said(cx, &view));
    assert!(said(cx, &view).contains("  stand claude-code: Ready [no button]\n"), "{}", said(cx, &view));
    assert!(std::fs::read_to_string(home.join(".claude/settings.json")).unwrap().contains("SessionStart"));
    let _ = std::fs::remove_dir_all(&home);
}

#[gpui_kit::test]
fn the_choice_of_how_an_agent_opens_picks_the_same_thing_the_switch_of_how_they_start_picked(cx: &mut TestAppContext) {
    let home = home_of("opens");
    let agents = || entries_named(&["Claude Code", "pi"]).into_iter().map(|entry| (entry, State::Ready)).collect::<Vec<_>>();
    let (_guard, handle, view) = the_list(cx, &Config::default(), agents(), &home);
    let (picked, _listening) = listen(cx, &view);
    // the calm Agents page (build6_settings_agents): the choice is in the panel of the row, which is opened first.
    assert!(!drawn(cx, handle).has("opens-claude-code-terminal"), "the choice is not on the row at rest");
    open_panel(cx, handle, &view, "claude-code");
    // It opens as the terminal to begin with: a press on the one it is does nothing, and a press on Thread asks for a thread.
    click(cx, handle, "opens-claude-code-terminal");
    assert!(picked.borrow().is_empty(), "{:?}", picked.borrow());
    click(cx, handle, "opens-claude-code-thread");
    assert_eq!(*picked.borrow(), [Pick::AcpAgent("Claude Code".to_string(), true)]);
    // What it writes is the key `acp_agents`, as the switch did, and the file then has the agent in it.
    let changes = picked.borrow()[0].changes();
    assert_eq!(changes, [Change::AddAcp("Claude Code".to_string()), Change::RemoveOwnScreen("Claude Code".to_string())]);
    let written = Config::parse(&crate::config_edit::apply("", &changes).unwrap()).unwrap();
    assert_eq!(written.acp_agents, ["Claude Code"]);
    // With the file saying so, the choice shows a thread and the way back is Terminal.
    open_again(cx, handle, &view, &written);
    put_in(cx, handle, &view, agents(), &home);
    open_panel(cx, handle, &view, "claude-code");
    assert!(said(cx, &view).contains("agent claude-code: ready; opens as a thread;"), "{}", said(cx, &view));
    click(cx, handle, "opens-claude-code-terminal");
    assert_eq!(picked.borrow().last(), Some(&Pick::AcpAgent("Claude Code".to_string(), false)));
    assert_eq!(picked.borrow().last().unwrap().changes(), [Change::RemoveAcp("Claude Code".to_string())]);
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
    // Gemini was switched on and is not here: it is in the list, and it has no button to set it up; Codex is not asked for and is not listed.
    assert!(boxes.has("catalogue-row-gemini-cli") && boxes.has("catalogue-state-gemini-cli"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("setup-gemini-cli") && !boxes.has("catalogue-row-codex"));
    let seen = said(cx, &view);
    assert!(seen.contains("agent gemini-cli: not found; opens as a thread; set up nothing to set up\n"), "{seen}");
    assert!(seen.contains("  stand gemini-cli: Not installed ["), "{seen}");
    // the calm Agents page (build6_settings_agents): how it would open is in the panel of its row, with the way to get it.
    let boxes = open_panel(cx, handle, &view, "gemini-cli");
    assert!(boxes.has("opens-gemini-cli-thread") && boxes.has("opens-gemini-cli-terminal"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&home);
}
