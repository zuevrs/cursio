//! The doors of the palette to the rows of the settings pages (b3180). The table `rows.tsv` is the rows that the pages list, and the first test holds it to them: a row that a page
//! gains, or loses, turns it red and says how to make the file again. A door takes the page to its row and lights it, and opens the group of advanced settings that the row sits
//! behind; a row that a switch or a command is the door to already has no second line.

use super::*;
use crate::keymap::table::ROWS;
use crate::settings_ui::{rows, switches};
use std::collections::BTreeSet;

/// The pages whose rows are settings that a person asks for by name (`rows.rs` says which pages are left out, and why).
const PAGES: [Page; 13] = [
    Page::General,
    Page::Appearance,
    Page::Notifications,
    Page::Shortcuts,
    Page::Dictation,
    Page::Projects,
    Page::Terminal,
    Page::Agents,
    Page::Rail,
    Page::Tools,
    Page::Computers,
    Page::Updates,
    Page::About,
];

/// Where the file is, for the test that makes it again.
fn table_path() -> std::path::PathBuf {
    crate::testkit::tree::root().join("src/settings_ui/rows.tsv")
}

const HEADER: &str = "# The rows of the settings pages that the palette opens Settings at, by their names (`settings_ui/rows.rs`). Made from the rows that the pages list by the test\n\
# `window_tests/setting_doors.rs`; when a page gains or loses a row, `CURSIO_BLESS=1 cargo test --locked --release --features offscreen setting_doors` makes it again.\n\
# One line for a row: the page, the group of advanced settings that it sits behind (a dash for none), its title and, written by hand, the words besides its title that a person may\n\
# look for it by (at most six, separated by commas), with a tab between them.\n";

/// The settings with everything turned on that makes a page list a row more (dictation, the frame of a screenshot, the Quick Terminal's key and its settings, a computer in the list).
/// MENDED to the new fact (the Quick Terminal, rule 8): the panel's switch lists the seven rows under it, so the way with everything on has `[quick_terminal]` turned on too.
/// MENDED to the new fact again (a row that waits on a setting that stands the other way is not drawn, `hung.rs`): the panes stand on a sheet, the scrolling is smooth, the cursor blinks and the pane
/// follows its program, so that the rows which hang on those are drawn too.
/// MENDED to the new fact once more (`Pane glass` and `Glass amount` hang on the look, `hung.rs`): the look is Glass, as `hung::every_row_drawn` has it.
pub(super) fn everything_on() -> Config {
    Config::parse(
        "tell_agents = true\npane_surface = \"sheet\"\ninterface_style = \"glass\"\n\n[notifications]\nenabled = true\n\n[voice]\nenabled = true\n\n[region]\nenabled = true\n\n[quick_terminal]\nenabled = true\n\n\
         [terminal]\nsmooth_scroll = true\ncursor_blink = \"on\"\nmatch_program_background = true\n\n[[machine]]\nname = \"box\"\nhost = \"box.example\"\n",
    )
    .expect("a config with everything on")
}

/// `everything_on` with the tabs in a list at the side: the three rows that only a list uses (`Resize with list`, `Wheel switches tabs`, `Button order`, `hung.rs`) are drawn here, and `Stretch tabs` is not.
pub(super) fn everything_on_in_a_list() -> Config {
    Config { tabs: crate::config::TabsLayout::Vertical, ..everything_on() }
}

/// What a page lists: the title of each row and the group of advanced settings that it sits behind.
type Planned = Vec<(&'static str, Option<&'static str>)>;

/// The doors of the rows that only the pages of a Mac list, because the row is compiled for a Mac alone (`terminal_page.rs`, `Text smoothing`; `mac_only::ABSENT` is for the rows that a page leaves out
/// when it is drawn as Windows draws it, which a window of a test never is). The table is the one that a Mac's pages make, so the pages of another system lack these, and the check leaves them out of the
/// table there; the file is made again on a Mac (`CURSIO_BLESS`), or the rows would be lost from it.
pub(super) const A_MACS: [&str; 1] = ["appearance\tappearance-text\tText smoothing"];

/// The lines that the pages ask for, each row once, in the order of the pages and of their rows: `page`, `group` (a dash for none) and `title`, with a tab between.
fn wanted(cx: &mut TestAppContext) -> Vec<String> {
    let commands: BTreeSet<&str> = ROWS.iter().map(|row| row.title()).collect();
    // One window for each way the settings can be; the pages list what they list for those settings.
    // The way with the tabs in a list at the side is a window of its own, for a row that only a list at the side draws (`Bar when the list is away` was one until his A1163d, rule 8; no row is now, and the way stays).
    let mut listed: Vec<Vec<Planned>> = Vec::new();
    for config in [Config::default(), everything_on(), Config::parse("tabs = \"vertical\"\n").expect("a config with the tabs at the side")] {
        let (_guard, _handle, view) = settings_window(cx, Page::General, &config);
        listed.push(
            PAGES
                .iter()
                .map(|page| cx.update(|cx| view.read(cx).searchable_plan(*page)).into_iter().map(|(title, _, _, group)| (title, group)).collect())
                .collect(),
        );
    }
    let mut lines: Vec<String> = Vec::new();
    let mut seen: BTreeSet<(&str, &str)> = BTreeSet::new();
    for (at, page) in PAGES.iter().enumerate() {
        for rows in &listed {
            for (title, group) in &rows[at] {
                // The Keyboard page lists a row for each command of the window: the palette has the command itself.
                if *page == Page::Shortcuts && commands.contains(title) {
                    continue;
                }
                // One door for a title of a page: two rows of one name would be two lines for one thing.
                if !seen.insert((page.title(), *title)) {
                    continue;
                }
                lines.push(format!("{}\t{}\t{}", page.name(), group.unwrap_or("-"), title));
            }
        }
    }
    lines
}

fn lines_of(table: &str) -> BTreeSet<&str> {
    table.lines().filter(|line| !line.is_empty() && !line.starts_with('#')).collect()
}

/// A line of the table without its fourth cell, the words written by hand: the three cells that the pages make.
fn three_cells(line: &str) -> &str {
    line.match_indices('\t').nth(2).map_or(line, |(at, _)| &line[..at])
}

/// What a line of the table says: its page, its title and the words of its fourth cell (empty where it has none).
fn page_title_words(line: &str) -> Option<(&str, &str, &str)> {
    let mut cells = line.split('\t');
    let (page, _group, title) = (cells.next()?, cells.next()?, cells.next()?);
    Some((page, title, cells.next().unwrap_or("")))
}

#[gpui_kit::test]
fn the_table_of_doors_is_what_the_pages_list(cx: &mut TestAppContext) {
    // The page is what a computer with no agent on it draws: the programs of this one (a `cursor-agent` that tells a plan puts the three settings of the plans on its card) are not its words.
    let _alone = crate::testkit::programs_first::alone();
    let wanted = wanted(cx);
    assert!(wanted.len() > 150, "the pages were read: {} rows", wanted.len());
    if std::env::var_os("CURSIO_BLESS").is_some_and(|word| word == "1") {
        // The words that a person looks for a row by are written by hand and kept: the file is made again from the pages, and each row takes back what its line had.
        let kept: Vec<(&str, &str, &str)> = lines_of(rows::table()).into_iter().filter_map(page_title_words).collect();
        let made: Vec<String> = wanted
            .iter()
            .map(|line| {
                let mut cells = line.split('\t');
                let (page, title) = (cells.next().unwrap_or(""), line.rsplit('\t').next().unwrap_or(""));
                match kept.iter().find(|(had_page, had_title, _)| *had_page == page && *had_title == title) {
                    Some((_, _, words)) if !words.is_empty() => format!("{line}\t{words}"),
                    _ => line.clone(),
                }
            })
            .collect();
        std::fs::write(table_path(), format!("{HEADER}{}\n", made.join("\n"))).expect("the table of doors is written");
        return;
    }
    let want: BTreeSet<&str> = wanted.iter().map(String::as_str).collect();
    let have: BTreeSet<&str> = lines_of(rows::table()).into_iter().map(three_cells).filter(|line| cfg!(target_os = "macos") || !A_MACS.contains(line)).collect();
    let without: Vec<&&str> = want.difference(&have).collect();
    let gone: Vec<&&str> = have.difference(&want).collect();
    assert!(
        without.is_empty() && gone.is_empty(),
        "`settings_ui/rows.tsv` is not what the pages list.\n  rows that have no door: {without:?}\n  doors of no row: {gone:?}\n  \
         `CURSIO_BLESS=1 cargo test --locked --release --features offscreen setting_doors` makes the file again: commit it with the row."
    );
}

#[test]
fn every_line_of_the_table_is_a_door_of_a_page_that_the_settings_have() {
    let table = rows::table();
    assert_eq!(rows::doors().len(), lines_of(table).len(), "each line names a page of the settings, a group and a title");
    assert!(rows::doors().iter().all(|door| PAGES.contains(&door.page)), "only the pages that are meant to have doors");
    for line in lines_of(table) {
        assert!((3..=4).contains(&line.split('\t').count()), "{line:?}: a page, a group, a title and perhaps the words that find it");
    }
    assert!(rows::parse("terminal\t-\tShape\nnopage\t-\tX\nbroken\n# remark\n").len() == 1, "a line of no page, a short line and a remark are no doors");
}

#[test]
fn the_rows_that_a_page_shows_only_in_some_state_have_doors_and_the_commands_of_the_keyboard_page_have_none() {
    let table = rows::table();
    let doors: BTreeSet<&str> = lines_of(table).into_iter().map(three_cells).collect();
    for line in [
        // Mended to the new fact: the rows of the Terminal page stand in the folds that have their own names (`terminal_folds`), so their groups are the folds'.
        "terminal\tterminal-font\tLigatures",
        "terminal\tterminal-history\tHistory file",
        "dictation\tdictation-more\tSend with Return",
        // Mended to the new fact: the row stands behind `More` of the Computers page, so its group is the fold's.
        "computers\tcomputers\tOnly online",
        "shortcuts\tkeyboard-more\tKey sequence hints",
    ] {
        assert!(doors.contains(line), "no door for {line:?}");
    }
    assert!(!table.lines().any(|line| line.starts_with("shortcuts\t-\tNew tab")), "a command of the window is reached by its own name");
}

#[test]
fn a_row_that_a_switch_or_a_command_is_the_door_to_has_no_second_line() {
    for title in ["Copy on select", "Prefer generated titles", "Flash copied text"] {
        assert!(rows::covered_by_a_switch(Page::Terminal, title), "{title}: the palette has `Enable` or `Disable` for it");
    }
    // Mended to the NEW fact (his A1163d): the visual bell is a row of the Notifications page, beside the bell's banner.
    // Mended to the new name of the row: it is `Bell flash` now, as its banner is `Bell banner`.
    assert!(rows::covered_by_a_switch(Page::Notifications, "Bell flash"), "Bell flash: the palette has `Enable` or `Disable` for it");
    assert!(!rows::covered_by_a_switch(Page::Terminal, "Bell flash"), "and the Terminal page no longer has the row");
    // MENDED to the new fact: a row is covered by the switch that is drawn on it (`rows_of_switches.tsv`), and not by the words that its title shares with a switch's name. `Ligatures` is the row of
    // `font-ligatures`, so its command is the one line for it; `Bold and italic` (the weights) shares all its words with the name of another switch (`forcing of bold and italic styles`),
    // and is no switch's row; a title on another page than the switch's is not its row either.
    assert!(rows::covered_by_a_switch(Page::Terminal, "Ligatures"), "the row of font-ligatures has its command");
    for title in ["Show", "Font", "Theme", "Line height", "Bold and italic"] {
        assert!(!rows::covered_by_a_switch(Page::Terminal, title), "{title}: no switch is drawn on this row");
    }
    assert!(!rows::covered_by_a_switch(Page::General, "Bell flash"), "a switch covers the row of its own page and no other");
    for (page, title) in rows::HAS_ITS_OWN {
        assert!(rows::doors().iter().any(|door| door.page == page && door.title == title), "{title} is a row of the table, which a command is the door to");
        assert!(!rows::listed().iter().any(|door| door.page == page && door.title == title), "{title} has its command and no second line");
    }
    assert!(rows::listed().iter().any(|door| door.title == "Font"));
    assert!(rows::listed().iter().any(|door| door.title == "Bold and italic"), "the row that only shared words with a switch's name has its own door");
    assert!(!rows::listed().iter().any(|door| door.title == "Ligatures"));
    assert!(!rows::listed().iter().any(|door| door.title == "Bell flash"));
}

/// What the page says of each of its rows is what a search finds it by (`searchable_plan`: the title, the line under it and the words). The words of a switch (`switches.rs`: what finds it
/// besides its name) are said by the row that it is drawn on, so a row whose text holds every one of them and is the only row of the page that does is that switch's row, whatever its name shares
/// with the row's title.
#[gpui_kit::test]
fn a_row_that_a_switch_is_drawn_on_is_never_a_second_door_to_it_whichever_words_the_switch_and_the_row_share(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::General, &everything_on());
    let words = |text: &str| -> Vec<String> { text.to_lowercase().split_whitespace().map(str::to_string).collect() };
    let listed = rows::listed();
    let (mut judged, mut twice) = (0, Vec::new());
    for switch in switches::SWITCHES {
        let wanted = words(switch.words);
        if wanted.is_empty() {
            continue;
        }
        let plan = cx.update(|cx| view.read(cx).searchable_plan(switch.page));
        let drawn_on: Vec<&str> = plan
            .iter()
            .filter(|(title, detail, row_words, _)| {
                let said = words(&format!("{title} {detail} {row_words}"));
                wanted.iter().all(|word| said.contains(word))
            })
            .map(|(title, ..)| *title)
            .collect();
        // Words that more than one row says (the fade of the cursor among the rows of its blink) do not tell which of them is the switch's.
        let [title] = drawn_on.as_slice() else { continue };
        judged += 1;
        if listed.iter().any(|door| door.page == switch.page && door.title == *title) {
            twice.push(format!("{} is drawn on `{title}`, which the palette lists as a second door to it", switch.id));
        }
    }
    assert!(judged * 2 > switches::SWITCHES.len(), "the words of most of the switches name one row: {judged} of {}", switches::SWITCHES.len());
    assert!(twice.is_empty(), "two ways in to one command: {twice:#?}");
}

#[gpui_kit::test]
fn a_door_takes_the_page_to_its_row_and_lights_it_and_opens_the_group_that_it_sits_behind(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    assert!(!said(cx, &view).contains("lit:"), "no row is lit before a door is used");
    let door = |title: &str| *rows::doors().iter().find(|door| door.title == title).unwrap_or_else(|| panic!("no door for {title}"));

    // Mended to the new fact (the page in five tabs): every row of Terminal stands in a fold of its tab, and the first fold of each tab is open from the start, so `Copy on select` (in `Pasting`, the
    // first fold of the tab `Input & scroll`) is lit with its fold among the open ones, and the page shows its tab. The folds are named in the line by the names that they have in its list.
    let opened = |told: &str| -> Vec<String> {
        told.lines().find_map(|line| line.strip_prefix("  advanced open: ")).map(|names| names.split(", ").map(str::to_string).collect()).unwrap_or_default()
    };
    let copy = door("Copy on select");
    assert_eq!((copy.page, copy.group), (Page::Terminal, Some("terminal-pasting")));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_setting_row(copy.page, copy.title, copy.group, window, cx))).expect("the window is open");
    let told = said(cx, &view);
    assert!(told.contains("  lit: Copy on select on terminal\n"), "{told}");
    assert!(told.contains("  terminal tab: input\n") && opened(&told).contains(&"terminal-pasting".to_string()), "the tab and the fold of the row are open: {told}");

    // `Ligatures` is one of the rows behind the fold `Font` of the tab Text: a door to it shows that tab.
    let ligatures = door("Ligatures");
    assert_eq!((ligatures.page, ligatures.group), (Page::Terminal, Some("terminal-font")));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_setting_row(ligatures.page, ligatures.title, ligatures.group, window, cx))).expect("the window is open");
    let told = said(cx, &view);
    assert!(told.contains("  lit: Ligatures on terminal\n") && told.contains("  terminal tab: text\n") && opened(&told).contains(&"terminal-font".to_string()), "the fold is open and the row is lit: {told}");

    let history = door("History file");
    assert_eq!(history.group, Some("terminal-history"), "the history file is behind the fold History of the Terminal page");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_setting_row(history.page, history.title, history.group, window, cx))).expect("the window is open");
    let told = said(cx, &view);
    // Mended to the new fact: the doors open the folds of their tabs, and what one opened stays open, so the line names them all.
    assert!(told.contains("  lit: History file on terminal\n") && told.contains("  terminal tab: display\n"), "the row is lit in its tab: {told}");
    assert!(["terminal-font", "terminal-history", "terminal-pasting"].iter().all(|fold| opened(&told).contains(&fold.to_string())), "the folds that were opened stay open: {told}");
}

/// The words that find a row besides its name are short: at most `calm::SYNONYMS_MOST` of them, separated by commas, in lower case, none empty and none the title over again. They are
/// written by hand, so the table is the one place that a person who maintains it reads (`CURSIO_BLESS=1` keeps them).
#[test]
fn the_words_that_find_a_row_besides_its_name_are_few_short_and_in_lower_case() {
    let mut with = 0;
    for door in rows::doors().iter().filter(|door| !door.synonyms.is_empty()) {
        with += 1;
        let words: Vec<&str> = door.synonyms.split(',').map(str::trim).collect();
        let name = format!("{} / {}", door.page.name(), door.title);
        assert!(words.len() <= crate::settings_ui::calm::SYNONYMS_MOST, "{name}: {} synonyms, the most is {}", words.len(), crate::settings_ui::calm::SYNONYMS_MOST);
        assert!(words.iter().all(|word| !word.is_empty() && *word == word.to_lowercase() && *word != door.title.to_lowercase()), "{name}: {words:?} are plain lower-case words other than the title");
        assert!(door.synonyms == words.join(", "), "{name}: written as `one, two` with no space at the ends: {:?}", door.synonyms);
    }
    assert!(with >= 60, "the rows that a person asks for most are given their words: {with}");
}

/// What a person types for a row that the name does not say finds it: each of the first words of each row that has some is searched for, and the row is among what is found.
#[gpui_kit::test]
fn a_synonym_finds_its_row_in_the_search_of_the_window(cx: &mut TestAppContext) {
    // Mended to the new fact (`hung.rs`): the rows of the list at the side are left out while the tabs stand in a strip, and the row that stretches the tabs of a strip while they stand in a list, so the
    // words are tried in a window of each kind and a row is found when the window that draws it finds it.
    // A title on two pages is known by the first of them, and a row that this system does not draw has no hit.
    let doors: Vec<_> = rows::doors().iter().filter(|door| !door.synonyms.is_empty()).filter(|door| !(cfg!(not(target_os = "macos")) && A_MACS.iter().any(|line| line.ends_with(door.title)))).collect();
    let first_of = |door: &rows::Door| door.synonyms.split(',').next().unwrap_or("").trim().to_string();
    let mut found_by_one = vec![false; doors.len()];
    for config in [everything_on(), everything_on_in_a_list()] {
        let (_guard, _handle, view) = settings_window(cx, Page::General, &config);
        for (at, door) in doors.iter().enumerate() {
            let found = cx.update(|cx| view.read(cx).found_rows(&first_of(door)));
            found_by_one[at] |= found.iter().any(|hit| hit.title == door.title);
        }
    }
    let missed: Vec<String> = doors.iter().zip(&found_by_one).filter(|(_, found)| !**found).map(|(door, _)| format!("{} / {} is not found by {:?}", door.page.name(), door.title, first_of(door))).collect();
    assert!(doors.len() >= 60 && missed.is_empty(), "{} tried; {missed:#?}", doors.len());
}
