//! `Move pane to tab...` (b5118; Rex Beta's `Move Pane to Tab...`): the command is listed once, has no key of its own, opens a list and is found by its own words and by one word of what it does; and the page of the other
//! tabs ends in the row that a name typed makes (`typed_rows.rs`), which stands after the tabs that matched, is lit when none did, and is not made for a pane that is all its tab has. Nothing here pins a word of the
//! window: the queries are the command's own title as it is written and single words of what it does, and the rows are read by what they do.

use super::*;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

const PANE: u32 = 7;

fn place(command: Command, query: &str) -> Option<usize> {
    let entries: Vec<Entry> = Command::ALL.iter().copied().map(Entry::command).collect();
    rank(&entries, query).iter().position(|hit| entries[hit.entry].choice == Choice::Command(command))
}

#[test]
fn it_is_listed_once_has_no_key_of_its_own_and_opens_a_list() {
    let command = Command::MovePaneToTab;
    assert_eq!(Command::ALL.iter().filter(|each| **each == command).count(), 1, "listed once");
    assert_eq!(command.key_id(), None, "no key of its own");
    assert_eq!(command.shortcut(), None);
    assert!(command.opens_a_list(), "the other tabs come next, so the row has the chevron");
    assert!(command.values_page().is_none(), "the list is made from the window's tabs, not from a page of words");
    assert!(!command.is_setting(), "it is written by hand and is no switch that `set ` lists");
    assert!(command.title().ends_with('\u{2026}'), "it opens a list, and its title says so: {}", command.title());
    assert_eq!(Choice::Command(command).key(), Some(format!("cmd:{}", command.title())), "it is remembered by its English title");
}

#[test]
fn it_is_found_first_by_its_own_words_and_by_one_word_of_what_it_does() {
    let own = Command::MovePaneToTab.title().trim_end_matches('\u{2026}').to_lowercase();
    assert_eq!(place(Command::MovePaneToTab, &own), Some(0), "first for its own words: {own:?}");
    // The keywords are searched one word at a time, so a person who looks for the command by what it does types ONE of them.
    for query in ["send", "join", "transfer", "another"] {
        assert!(place(Command::MovePaneToTab, query).is_some(), "found by {query:?}");
    }
}

#[test]
fn the_words_of_the_neighbour_that_moves_a_tab_do_not_bring_this_one_up_first_and_the_other_way_round() {
    let tab_move = Command::MoveTabToProject.title().trim_end_matches('\u{2026}').to_lowercase();
    let pane_move = Command::MovePaneToTab.title().trim_end_matches('\u{2026}').to_lowercase();
    assert_eq!(place(Command::MoveTabToProject, &tab_move), Some(0), "the tab's move is first for its own words");
    assert_ne!(place(Command::MovePaneToTab, &tab_move), Some(0), "and the pane's move is not first for them");
    assert_ne!(place(Command::MoveTabToProject, &pane_move), Some(0), "the tab's move is not first for the words of the pane's");
}

// ---- the row that a typed name makes -----------------------------------------------------------------------------------------------------------

#[test]
fn a_name_typed_makes_a_row_that_carries_the_name_as_a_tab_is_named() {
    let row = typed_rows::new_tab_row(PANE, "  build   logs ").expect("a name is a row");
    assert_eq!(row.choice, Choice::MovePaneToNewTab { pane: PANE, name: "build logs".to_string() }, "one line, no run of blanks: the rule of a tab's own rename");
    assert!(row.title.contains("build logs"), "the row says the name that the tab will have: {}", row.title);
    assert_eq!(row.detail, None);
}

#[test]
fn nothing_typed_or_only_blanks_make_no_row() {
    for typed in ["", "   ", "\n", "\t \t"] {
        assert!(typed_rows::new_tab_row(PANE, typed).is_none(), "{typed:?} is no name");
    }
}

#[test]
fn a_name_too_long_for_a_tab_is_cut_as_the_tab_cuts_it_and_the_row_stays_short() {
    let typed = "x".repeat(500);
    let row = typed_rows::new_tab_row(PANE, &typed).expect("a row");
    let Choice::MovePaneToNewTab { name, .. } = &row.choice else { panic!("the row makes a tab") };
    assert_eq!(Some(name.clone()), crate::tab_names::clean_name(&typed), "the tab keeps what its own rename would keep");
    assert!(row.title.chars().count() < 100, "the row does not carry the whole of a long line: {} chars", row.title.chars().count());
}

#[test]
fn a_name_in_the_words_of_a_family_of_emoji_is_cut_whole_or_not_at_all() {
    // Families of four emoji joined by the joiner: a cut in the middle of one would leave a joiner at the end of the name, which shows as a broken mark.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let row = typed_rows::new_tab_row(PANE, &family.repeat(30)).expect("a row");
    let letters: Vec<char> = row.title.chars().collect();
    assert!(letters.contains(&'\u{200d}'), "some of the name is in the row: {:?}", row.title);
    for (at, letter) in letters.iter().enumerate() {
        if *letter == '\u{200d}' {
            assert!(letters.get(at + 1).is_some_and(|next| *next >= '\u{1f000}'), "a joiner always has its emoji after it: {:?}", row.title);
        }
    }
}

// ---- the page: where the row stands and when it is lit -----------------------------------------------------------------------------------------

/// What a window that listens to the page hears, in order: the picks that it ran.
type Heard = Rc<RefCell<Vec<Choice>>>;

fn tabs() -> Vec<Entry> {
    vec![Entry::move_pane_to(PANE, 11, "api", "2 panes".to_string()), Entry::move_pane_to(PANE, 12, "docs", "1 pane".to_string())]
}

fn open(cx: &mut TestAppContext, entries: Vec<Entry>, may_make: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Palette>, Heard) {
    let guard = crate::probe::lock_window();
    let (handle, palette) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| Palette::move_pane_to_tab(entries, "No other tab".to_string(), PANE, may_make, Theme::new(Appearance::Dark), window, cx))
        })
        .expect("a window")
    });
    let heard: Heard = Rc::new(RefCell::new(Vec::new()));
    let log = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&palette, move |_, event: &PaletteEvent, _| {
            if let PaletteEvent::Run { choice, .. } = event {
                log.borrow_mut().push(choice.clone());
            }
        })
        .detach();
    });
    (guard, handle, palette, heard)
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, palette: &Entity<Palette>, keys: &str) {
    for key in keys.split(' ') {
        let event = KeyDownEvent { keystroke: crate::testkit::keys::parse(key).expect("a key"), is_held: false, prefer_character_input: false };
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.key_down(&event, window, cx))).unwrap();
    }
}

fn type_words(cx: &mut TestAppContext, handle: AnyWindowHandle, palette: &Entity<Palette>, text: &str) {
    cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.type_text(text, window, cx))).unwrap();
}

/// The rows of the page as the palette has them now, by what they do, and the place of the one that the keys are on.
fn rows(cx: &mut TestAppContext, palette: &Entity<Palette>) -> (Vec<Choice>, usize) {
    cx.update(|cx| {
        let page = palette.read(cx);
        (page.rows.iter().map(|row| row.entry.choice.clone()).collect(), page.selected)
    })
}

fn to(tab: u64) -> Choice {
    Choice::MovePaneTo { pane: PANE, tab }
}

fn new_tab(name: &str) -> Choice {
    Choice::MovePaneToNewTab { pane: PANE, name: name.to_string() }
}

#[gpui_kit::test]
fn the_page_lists_the_tabs_in_their_order_and_a_name_typed_that_matches_none_is_the_one_row_and_lit(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, tabs(), true);
    assert_eq!(rows(cx, &palette).0, [to(11), to(12)], "no word typed, no row of a name: the tabs, in the order the window has them");
    type_words(cx, handle, &palette, "build");
    assert_eq!(rows(cx, &palette), (vec![new_tab("build")], 0), "no tab is found by the word, so the row that makes the tab is the one the keys are on");
    press(cx, handle, &palette, "enter");
    assert_eq!(*heard.borrow(), [new_tab("build")], "Return makes the tab");
}

#[gpui_kit::test]
fn a_name_that_a_tab_has_finds_the_tab_first_and_the_new_tab_stands_last(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, tabs(), true);
    type_words(cx, handle, &palette, "docs");
    assert_eq!(rows(cx, &palette), (vec![to(12), new_tab("docs")], 0), "the tab that has the name is lit, and a new tab of the same name is one row down");
    press(cx, handle, &palette, "enter");
    assert_eq!(*heard.borrow(), [to(12)], "Return moves the pane to the tab that has the name: no second tab of it is made unasked");
}

#[gpui_kit::test]
fn a_person_who_wants_a_second_tab_of_the_name_goes_one_row_down(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, tabs(), true);
    type_words(cx, handle, &palette, "docs");
    press(cx, handle, &palette, "down enter");
    assert_eq!(*heard.borrow(), [new_tab("docs")]);
}

#[gpui_kit::test]
fn the_row_follows_the_words_as_they_change_and_goes_with_them(cx: &mut TestAppContext) {
    let (_guard, handle, palette, _heard) = open(cx, tabs(), true);
    type_words(cx, handle, &palette, "do");
    assert_eq!(rows(cx, &palette).0, [to(12), new_tab("do")], "the row says what is typed so far");
    type_words(cx, handle, &palette, "x");
    assert_eq!(rows(cx, &palette).0, [new_tab("dox")], "and says the new word when it is typed on, with the tab that matched the first words gone");
}

#[gpui_kit::test]
fn a_pane_that_is_all_its_tab_has_makes_no_new_tab_of_a_name(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, tabs(), false);
    type_words(cx, handle, &palette, "build");
    assert_eq!(rows(cx, &palette).0, Vec::<Choice>::new(), "it is in a tab of its own: a name makes no second one for it");
    press(cx, handle, &palette, "enter");
    assert!(heard.borrow().is_empty(), "and Return on nothing picks nothing");
}

#[gpui_kit::test]
fn for_a_pane_that_is_all_its_tab_has_the_tabs_that_match_are_the_rows_and_none_is_made_of_the_words(cx: &mut TestAppContext) {
    let (_guard, handle, palette, _heard) = open(cx, tabs(), false);
    type_words(cx, handle, &palette, "do");
    assert_eq!(rows(cx, &palette).0, [to(12)]);
}

#[gpui_kit::test]
fn a_window_with_no_other_tab_says_so_until_a_name_is_typed_and_then_the_row_is_the_answer(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, Vec::new(), true);
    let said = cx.update(|cx| palette.read(cx).describe(cx));
    assert!(said.contains("nothing: No other tab"), "the page says why it has no rows: {said}");
    type_words(cx, handle, &palette, "scratch");
    assert_eq!(rows(cx, &palette), (vec![new_tab("scratch")], 0));
    press(cx, handle, &palette, "enter");
    assert_eq!(*heard.borrow(), [new_tab("scratch")]);
}
