//! The switches of the pack "the rail and the tabs" (`build117`) on the Appearance page: each is off until the file says otherwise, stands in the card `Tab behaviour` after the rows of the tab list,
//! says in its row what it does, and a press picks its own key. (They stood on the Rail page in two cards of their own until his A1163d, "the same thing twice": they are about tabs, and the Rail page is
//! the rail's own eight rows.) The walk of the whole pack is one script (`$RUN/rail_and_tabs_gui.sh`).

use super::agent_list::found;
use super::cursor_rows::into_view;
use super::select::choose;
use super::*;

/// The five switches of the card `Tab behaviour`, by the names that a script clicks them by, in the order the card has them. (`tab-status`, the choice of the dot and the words, stands in the first card of the page
/// now, and the switch for the words was joined to it.)
const FIVE_SWITCHES: [&str; 5] = ["activity-idle", "activity-each-process", "tabs-fill", "tab-numbers", "tab-bounce"];

/// The card (`settings-card-N`) that holds the control `name`: the last card that begins over it and ends under it.
pub(super) fn card_holding(boxes: &Drawn, name: &str) -> Spot {
    let at = boxes.at(name);
    (0..24)
        .filter_map(|n| boxes.0.get(&format!("settings-card-{n}")).copied())
        .rfind(|card| card.y <= at.y + 1.0 && card.bottom() + 1.0 >= at.bottom())
        .unwrap_or_else(|| panic!("no card holds {name}: {at:?}"))
}

/// The rows of the card `Tab behaviour` of the Appearance page, as the page lists them: from its first row to the first row of the fold that follows it (`Tab details`, the first of the sidebar). MENDED
/// to the new fact (the calm Appearance page, rule 8): the head of the card is the name of its fold (`Tabs`) and no `Item::Heading` any more, so the card is found by its first row; the pins of the
/// heading are deleted (pins of look). MENDED again to the new fact (the pack of fewer rows): the folds follow one another in the list of the page with no thing between them that is no row, so the end of
/// the card is the row that the next fold begins with.
fn rows_of_the_tab_behaviour(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<(&'static str, Option<String>)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = flat_items(view.items(Page::Appearance, window, cx));
            let at = items.iter().position(|item| matches!(item, Item::Row(row) if row.title == "Programs in list")).expect("the page has the first row of the tab behaviour");
            items[at..]
                .iter()
                .map_while(|item| if let Item::Row(row) = item { Some((row.title, row.detail.as_ref().map(|(words, _)| words.to_string()))) } else { None })
                .take_while(|(title, _)| *title != "Tab details")
                .collect()
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_switch_for_idle_processes_is_off_to_begin_with_and_a_press_picks_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // Mended to the new fact (his A1163d, "the same thing twice"): the switch is on the Appearance page now, in the card `Tab behaviour` far down a long page, so the page is taken down to it as the walk does.
    // Mended to the new facts (design51, his A835: the head of the page has its lead now and the switch stands just under the first screen of the page; build276, the peeks: the card of the rail has an
    // eighth row, which puts this switch under the fold of the window that the test opens, as the seventh put the one under it). The page is taken down first, as a script does with `ctlinto`, before the
    // switch is looked at and pressed, and the page's window and the switch are then read from the same frame.
    let boxes = into_view(cx, handle, &view, "activity-idle");
    let (body, switch) = (boxes.at("settings-body"), boxes.at("activity-idle"));
    assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "the switch is in the page's window: {body:?} {switch:?}");
    assert!(said(cx, &view).contains("activity idle: off"), "{}", said(cx, &view));
    // A press turns it on and says only its own key.
    click(cx, handle, "activity-idle");
    assert_eq!(*picked.borrow(), [Pick::ActivityIdle(true)]);
    // The file says it is on: the page says so, and a press turns it off.
    let on = Config { activity_idle: true, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    drawn(cx, handle);
    assert!(said(cx, &view).contains("activity idle: on"), "{}", said(cx, &view));
    into_view(cx, handle, &view, "activity-idle");
    click(cx, handle, "activity-idle");
    assert_eq!(*picked.borrow(), [Pick::ActivityIdle(true), Pick::ActivityIdle(false)]);
}

/// The Rail page is the rail's own rows and has none of the switches of the tabs (his A1163d, "the same thing twice": the six rows that stood under it in two more cards are about tabs). MENDED to
/// the NEW fact (the calm shape of the settings): three rows in the one card, and the other five behind the fold `Advanced`, which holds them when it is opened (the place along the edge and
/// the time to take an answer back were in the card before: a hand on the rail does the first and Esc the second).
#[gpui_kit::test]
fn the_rail_page_is_the_rows_of_the_rail_three_in_a_card_and_five_behind_advanced_and_has_none_of_the_switches_of_the_tabs(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Rail, &Config::default());
    let shut = drawn(cx, handle);
    assert!(shut.has("settings-card-0") && shut.has("settings-advanced-rail-more"), "the card of the three rows, and the line of the fold under it");
    assert!(
        shut.has("rail-show-smart") && shut.has("rail-outside") && !shut.has("rail-peeks-briefly") && !shut.has("undo-up") && !shut.has("rail-position-middle"),
        "three rows are there, and the other five are not drawn until the fold opens"
    );
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.expanded_advanced.insert(rail_page::MORE_ID);
            cx.notify();
        })
    });
    let boxes = drawn(cx, handle);
    assert!(boxes.has("rail-show-smart") && boxes.has("rail-outside") && boxes.has("rail-peeks-briefly") && boxes.has("rail-tile-keys"), "the eight rows are there with the fold open");
    for name in FIVE_SWITCHES {
        assert!(!boxes.has(name), "{name} is a row of the Appearance page");
    }
    assert!(!boxes.has("settings-header-vertical-tabs") && !boxes.has("settings-header-tabs") && !boxes.has("tab-icons-preview"), "no heading of the tabs and no strip of sample tabs");
}

/// The five switches stand in ONE card of the Appearance page, `Tab behaviour`: right after the card of the icons, whose strip of sample tabs follows four of them, and before the rows of the tab list, under
/// a heading of their own; the strip is the page's one, over the icons, which are over them.
#[gpui_kit::test]
fn the_five_switches_of_the_tabs_stand_in_one_card_after_the_icons_and_the_idle_one_says_what_the_eye_keeps(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let rows = rows_of_the_tab_behaviour(cx, handle, &view);
    let titles: Vec<&str> = rows.iter().map(|(title, _)| *title).collect();
    // Mended to the new fact (his A1163d, row 6): `Show activity in tabs` stood in the card of the icons and was the third row here.
    // Mended again to the new names (the calm Appearance page: a name is three words at most): `Programs in list`, `Busy pane lines` and `Stretch tabs` are the rows that had the long ones.
    // Mended to the new fact once more: what a tab says (the dot and the words, which were two rows here) is one choice, `Tab status`, in the first card of the page, so the card is five rows.
    assert_eq!(titles, ["Programs in list", "Busy pane lines", "Stretch tabs", "Tab numbers", "Tab icon bounce"], "the rows of the card, in order");
    let all = appearance_rows(cx, handle, &view);
    let all_titles: Vec<&str> = all.iter().map(|(title, _)| *title).collect();
    let first = all_titles.iter().position(|title| *title == "Programs in list").expect("the page has the row");
    assert_eq!(all_titles[first - 1], "Tab icon count", "the card follows the card of the icons, the strip of sample tabs over which it changes");
    assert_eq!(all_titles[first + 5], "Tab details", "and the rows of the tab list follow the card");
    let (says, icons) = (all_titles.iter().position(|title| *title == "Tab status"), all_titles.iter().position(|title| *title == "Agent icons"));
    assert!(says.is_some() && says < icons, "what a tab says is in the first card, before the card of the icons: {all_titles:?}");
    let (_, detail) = rows.first().cloned().expect("a row under the heading");
    let detail = detail.expect("the row says what it does");
    assert!(detail.contains("program running") && detail.contains("ended") && detail.contains("see it"), "{detail}");
    let boxes = super::agent_list::scrolled_to(cx, handle, &view, "tab-bounce");
    let card = card_holding(&boxes, "activity-idle");
    for name in FIVE_SWITCHES {
        let switch = boxes.at(name);
        assert!(switch.y >= card.y && switch.bottom() <= card.bottom() + 1.0, "{name} is in the one card: {switch:?} {card:?}");
    }
    // DELETED (rule 8, pins of look): that the heading of the card is drawn and stands over it. The head is the quiet name of the rows inside `More` now.
    // Mended to the new fact (the card is the plate of `More` now and holds the strip too, so the strip is compared with the first of the six rows and not with the card).
    assert!(boxes.has("tab-icons-preview") && boxes.at("tab-icons-preview").bottom() <= boxes.at("activity-idle").y, "the page draws its strip of sample tabs once, over the icons, which are over these rows");
}

#[gpui_kit::test]
fn a_search_for_the_words_of_the_switch_finds_its_row_on_the_appearance_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for typed in ["idle processes", "program ended", "vertical tabs"] {
        let rows = found(cx, handle, &view, typed);
        assert!(rows.contains(&"appearance/Programs in list".to_string()), "{typed:?} finds the row: {rows:?}");
    }
    let rows = found(cx, handle, &view, "idle processes");
    assert_eq!(rows.first().map(String::as_str), Some("appearance/Programs in list"), "{rows:?}");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(0, window, cx))).unwrap();
    assert!(said(cx, &view).contains("page: appearance\n"), "{}", said(cx, &view));
}

// ---- t2: the lines of the busy panes -----------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_switch_for_each_process_is_off_to_begin_with_stands_under_the_first_and_a_press_picks_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let boxes = drawn(cx, handle);
    let (idle, each) = (boxes.at("activity-idle"), boxes.at("activity-each-process"));
    assert!(idle.bottom() <= each.y + 1.0, "the second switch is under the first: {idle:?} {each:?}");
    assert!(said(cx, &view).contains("activity each process: off"), "{}", said(cx, &view));
    // Mended to the NEW fact (build275, the taps for the pull; build276, the peeks): the card of the rail has a seventh row and an eighth, which put this switch under the fold of the window that the test
    // opens, and a press on a control that is clipped lands on what is over it. It is brought into view first, as a script does with `ctlinto`, before each press.
    into_view(cx, handle, &view, "activity-each-process");
    click(cx, handle, "activity-each-process");
    assert_eq!(*picked.borrow(), [Pick::ActivityEachProcess(true)], "a press says only its own key");
    let on = Config { activity_each_process: true, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    drawn(cx, handle);
    assert!(said(cx, &view).contains("activity each process: on"), "{}", said(cx, &view));
    assert!(said(cx, &view).contains("activity idle: off"), "the other switch is not touched: {}", said(cx, &view));
    into_view(cx, handle, &view, "activity-each-process");
    click(cx, handle, "activity-each-process");
    assert_eq!(*picked.borrow(), [Pick::ActivityEachProcess(true), Pick::ActivityEachProcess(false)]);
}

#[gpui_kit::test]
fn a_search_for_the_words_of_each_process_finds_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for typed in ["each process", "busy panes", "line for each pane"] {
        let rows = found(cx, handle, &view, typed);
        assert!(rows.contains(&"appearance/Busy pane lines".to_string()), "{typed:?} finds the row: {rows:?}");
    }
}

// ---- t3: when an icon of a tab shows its colour -------------------------------------------------------------------------------------------------

/// The settings of a window whose agent icons are in colour, which is what the row `Tab icon color` waits for.
fn in_colour() -> Config {
    Config { agent_icons: crate::config::AgentIcons::Colour, ..Config::default() }
}

/// The rows that the appearance page has, in order: the title and what the row says under it.
fn appearance_rows(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Vec<(&'static str, Option<String>)> {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            flat_items(view.items(Page::Appearance, window, cx))
                .iter()
                .filter_map(|item| if let Item::Row(row) = item { Some((row.title, row.detail.as_ref().map(|(words, _)| words.to_string()))) } else { None })
                .collect()
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_choice_of_tab_icon_colour_stands_under_agent_icons_and_a_press_picks_its_key(cx: &mut TestAppContext) {
    use crate::config::TabIconColour;
    // Mended to the new fact: the colour of a tab icon is drawn only while the agent icons are in colour (`hung.rs`), so the window is opened with them so.
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &in_colour());
    let rows = appearance_rows(cx, handle, &view);
    let at = rows.iter().position(|(title, _)| *title == "Agent icons").expect("the page has Agent icons");
    let (title, _) = rows.get(at + 1).cloned().expect("a row after Agent icons");
    assert_eq!(title, "Tab icon color", "the new row is the one beside Agent icons");
    let (picked, _listening) = listen(cx, &view);
    // Mended to the new fact (`build169`, k2; m3 of A681): the choice of four words is a select, so the page draws its chip and the words stand in the list of the colour (under their old
    // names) while it is open; the choice of agent icons has two looks now and is a pair of segments, `agent-icons-plain` and `agent-icons-colour`.
    let boxes = super::agent_list::scrolled_to(cx, handle, &view, "select-tab-icon-colour");
    let (agent, always) = (boxes.at("agent-icons-plain"), boxes.at("select-tab-icon-colour"));
    assert!(agent.bottom() <= always.y + 1.0, "the new choice is under Agent icons: {agent:?} {always:?}");
    click(cx, handle, "select-tab-icon-colour");
    let list = drawn(cx, handle);
    for word in ["always", "active-panes", "active-tabs", "never"] {
        assert!(list.has(&format!("tab-icon-colour-{word}")), "the choice has {word}: {:?}", list.0.keys().filter(|name| name.starts_with("tab-icon")).collect::<Vec<_>>());
    }
    click(cx, handle, "tab-icon-colour-never");
    choose(cx, handle, "select-tab-icon-colour", "tab-icon-colour-active-panes");
    choose(cx, handle, "select-tab-icon-colour", "tab-icon-colour-active-tabs");
    assert_eq!(
        *picked.borrow(),
        [Pick::TabIconColour(TabIconColour::Never), Pick::TabIconColour(TabIconColour::ActivePanes), Pick::TabIconColour(TabIconColour::ActiveTabs)],
        "each press says only its own key"
    );
}

#[gpui_kit::test]
fn a_search_for_the_words_of_the_icon_colour_finds_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &in_colour());
    for typed in ["tab icon colour", "grey icons", "active panes"] {
        let rows = found(cx, handle, &view, typed);
        assert!(rows.iter().any(|row| row.ends_with("/Tab icon color")), "{typed:?} finds the row: {rows:?}");
    }
}

// ---- t4: the strip that fills ---------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_switch_for_the_strip_is_off_to_begin_with_stands_in_the_card_of_the_six_says_what_it_leaves_and_a_press_picks_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let rows = rows_of_the_tab_behaviour(cx, handle, &view);
    let (title, detail) = rows.iter().find(|(title, _)| *title == "Stretch tabs").cloned().expect("the page has the row");
    assert_eq!(title, "Stretch tabs");
    let detail = detail.expect("the row says what it does");
    // Mended to the new fact: the row is drawn only while the tabs stand in a strip (`hung.rs`), so its line no longer says that the list at the side is left alone.
    assert!(detail.contains("along the top") && detail.contains("share its room"), "the row says what it does: {detail}");
    let boxes = super::agent_list::scrolled_to(cx, handle, &view, "tabs-fill");
    let (each, fill, card) = (boxes.at("activity-each-process"), boxes.at("tabs-fill"), card_holding(&boxes, "tabs-fill"));
    assert!(each.bottom() <= fill.y, "the switch is under the rows of the vertical tabs: {each:?} {fill:?}");
    assert!(fill.y >= card.y && fill.bottom() <= card.bottom() + 1.0, "the switch is in the card of the six: {fill:?} {card:?}");
    assert!(said(cx, &view).contains("tabs fill: off"), "{}", said(cx, &view));
    click(cx, handle, "tabs-fill");
    assert_eq!(*picked.borrow(), [Pick::TabsFill(true)], "a press says only its own key");
    let on = Config { tabs_fill: true, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    drawn(cx, handle);
    assert!(said(cx, &view).contains("tabs fill: on"), "{}", said(cx, &view));
    assert!(said(cx, &view).contains("activity each process: off"), "the other switches are not touched: {}", said(cx, &view));
    super::agent_list::scrolled_to(cx, handle, &view, "tabs-fill");
    click(cx, handle, "tabs-fill");
    assert_eq!(*picked.borrow(), [Pick::TabsFill(true), Pick::TabsFill(false)]);
}

#[gpui_kit::test]
fn a_search_for_the_words_of_the_strip_finds_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for typed in ["fill the strip", "tabs stretch", "equal width"] {
        let rows = found(cx, handle, &view, typed);
        assert!(rows.contains(&"appearance/Stretch tabs".to_string()), "{typed:?} finds the row: {rows:?}");
    }
}

// ---- t5: shell icons ----------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_choice_of_shell_icons_stands_after_the_tab_icon_colour_says_what_plain_does_and_a_press_picks_its_key(cx: &mut TestAppContext) {
    use crate::config::ShellIcons;
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &in_colour());
    let rows = appearance_rows(cx, handle, &view);
    let at = rows.iter().position(|(title, _)| *title == "Tab icon color").expect("the page has the row of the colour");
    let (title, detail) = rows.get(at + 1).cloned().expect("a row after the colour");
    assert_eq!(title, "Shell icons", "the new row stands beside the other two");
    assert_eq!(detail.as_deref(), Some("Plain is one prompt for every tab with no agent"));
    let (picked, _listening) = listen(cx, &view);
    // MENDED to the new fact (b3482): the choice has four words (`Ink` is the fourth), and four words are a chip and a list under it (`controls::SELECT_FROM`), as the colour's above it are: the chip stands under the
    // colour's chip, and a press on a word of the list picks its key. (It was three segments side by side: the boxes of `shell-icons-drawn` and `shell-icons-plain` in a row.)
    let boxes = super::agent_list::scrolled_to(cx, handle, &view, "select-shell-icons");
    let (colour, chip) = (boxes.at("select-tab-icon-colour"), boxes.at("select-shell-icons"));
    assert!(colour.bottom() <= chip.y + 1.0, "the choice is under the colour's: {colour:?} {chip:?}");
    super::select::choose(cx, handle, "select-shell-icons", "shell-icons-plain");
    super::select::choose(cx, handle, "select-shell-icons", "shell-icons-themed");
    super::select::choose(cx, handle, "select-shell-icons", "shell-icons-drawn");
    assert_eq!(
        *picked.borrow(),
        [Pick::ShellIcons(ShellIcons::Plain), Pick::ShellIcons(ShellIcons::Themed), Pick::ShellIcons(ShellIcons::Drawn)],
        "each press says only its own key"
    );
}

#[gpui_kit::test]
fn a_search_for_the_words_of_the_shell_icons_finds_their_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for typed in ["shell icons", "program picture", "quiet prompt"] {
        let rows = found(cx, handle, &view, typed);
        assert!(rows.iter().any(|row| row.ends_with("/Shell icons")), "{typed:?} finds the row: {rows:?}");
    }
}

// ---- t6: tab numbers ----------------------------------------------------------------------------------------------------------------------

// Mended to the NEW fact (b3335): the numbers are on to begin with (Rex Beta has no switch), so the first press turns them OFF; this test said off to begin with and a first press picked on.
#[gpui_kit::test]
fn the_switch_for_the_numbers_is_on_to_begin_with_stands_after_the_strips_and_a_press_picks_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let rows = rows_of_the_tab_behaviour(cx, handle, &view);
    let titles: Vec<&str> = rows.iter().map(|(title, _)| *title).collect();
    let (fill, numbers) = (titles.iter().position(|title| *title == "Stretch tabs"), titles.iter().position(|title| *title == "Tab numbers"));
    assert!(fill.is_some() && numbers.is_some() && fill < numbers, "the numbers' row follows the strip's: {titles:?}");
    let detail = rows.iter().find(|(title, _)| *title == "Tab numbers").and_then(|(_, detail)| detail.clone()).expect("the row says what it does");
    assert!(detail.contains("Hold") && detail.contains("first nine tabs"), "{detail}");
    let boxes = super::agent_list::scrolled_to(cx, handle, &view, "tab-numbers");
    let (fill, numbers, card) = (boxes.at("tabs-fill"), boxes.at("tab-numbers"), card_holding(&boxes, "tab-numbers"));
    assert!(fill.bottom() <= numbers.y, "the switch is under the strip's: {fill:?} {numbers:?}");
    assert!(numbers.y >= card.y && numbers.bottom() <= card.bottom() + 1.0, "in the same card: {numbers:?} {card:?}");
    assert!(said(cx, &view).contains("tab numbers: on"), "{}", said(cx, &view));
    click(cx, handle, "tab-numbers");
    assert_eq!(*picked.borrow(), [Pick::TabNumbers(false)], "a press says only its own key");
    let off = Config { tab_numbers: false, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    drawn(cx, handle);
    assert!(said(cx, &view).contains("tab numbers: off"), "{}", said(cx, &view));
    assert!(said(cx, &view).contains("tabs fill: off"), "the strip's switch is not touched: {}", said(cx, &view));
    super::agent_list::scrolled_to(cx, handle, &view, "tab-numbers");
    click(cx, handle, "tab-numbers");
    assert_eq!(*picked.borrow(), [Pick::TabNumbers(false), Pick::TabNumbers(true)]);
}

#[gpui_kit::test]
fn a_search_for_the_words_of_the_numbers_finds_their_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for typed in ["tab numbers", "hold command", "go to tab"] {
        let rows = found(cx, handle, &view, typed);
        assert!(rows.contains(&"appearance/Tab numbers".to_string()), "{typed:?} finds the row: {rows:?}");
    }
}

// ---- t7: tab icon bounce ------------------------------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_switch_for_the_hop_is_off_to_begin_with_stands_after_the_numbers_and_a_press_picks_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    let rows = rows_of_the_tab_behaviour(cx, handle, &view);
    let titles: Vec<&str> = rows.iter().map(|(title, _)| *title).collect();
    let (numbers, bounce) = (titles.iter().position(|title| *title == "Tab numbers"), titles.iter().position(|title| *title == "Tab icon bounce"));
    assert!(numbers.is_some() && bounce.is_some() && numbers < bounce, "the hop's row follows the numbers': {titles:?}");
    let detail = rows.iter().find(|(title, _)| *title == "Tab icon bounce").and_then(|(_, detail)| detail.clone()).expect("the row says what it does");
    assert!(detail.contains("not in front") && detail.contains("finishes or asks"), "{detail}");
    let boxes = super::agent_list::scrolled_to(cx, handle, &view, "tab-bounce");
    let (numbers, bounce, card) = (boxes.at("tab-numbers"), boxes.at("tab-bounce"), card_holding(&boxes, "tab-bounce"));
    assert!(numbers.bottom() <= bounce.y, "the switch is under the numbers': {numbers:?} {bounce:?}");
    assert!(bounce.y >= card.y && bounce.bottom() <= card.bottom() + 1.0, "in the same card: {bounce:?} {card:?}");
    assert!(said(cx, &view).contains("tab bounce: off"), "{}", said(cx, &view));
    click(cx, handle, "tab-bounce");
    assert_eq!(*picked.borrow(), [Pick::TabBounce(true)], "a press says only its own key");
    let on = Config { tab_bounce: true, ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    drawn(cx, handle);
    assert!(said(cx, &view).contains("tab bounce: on"), "{}", said(cx, &view));
    // Mended to the NEW fact (b3335): the numbers' switch is on to begin with, and it is the one that is not touched here.
    assert!(said(cx, &view).contains("tab numbers: on"), "the numbers' switch is not touched: {}", said(cx, &view));
    super::agent_list::scrolled_to(cx, handle, &view, "tab-bounce");
    click(cx, handle, "tab-bounce");
    assert_eq!(*picked.borrow(), [Pick::TabBounce(true), Pick::TabBounce(false)]);
}

#[gpui_kit::test]
fn a_search_for_the_words_of_the_hop_finds_its_row(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    for typed in ["tab icon bounce", "icon hop", "agent finished"] {
        let rows = found(cx, handle, &view, typed);
        assert!(rows.contains(&"appearance/Tab icon bounce".to_string()), "{typed:?} finds the row: {rows:?}");
    }
}
