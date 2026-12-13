//! The select (`controls::select`, `build169_settings_kit_select` k2). A choice of four words or more used to be a track of 255 to 376 points,
//! which took the room of its sentence; it is one chip now, with the value and a chevron, and the words are a list that opens under it. These
//! tests keep what the chip and the list promise: the chip is a control tall and at most 160 points wide, its row keeps the room of its
//! sentence, the list has a row for each word with the chosen one ticked and stays inside the page, Up and Down walk it, Return takes the
//! row the keys are on, and Escape puts it away and does not take the sheet with it. (The arithmetic of which side it opens on is in
//! `controls/select_tests.rs`.)

use super::cursor_rows::into_view;
use super::row_kit::Probing;
use super::rows_keyboard::{keyboard_is, tap};
use super::*;

/// The five words of `Option as Meta`: a choice that was a track of 300 points.
const WORDS: [&str; 5] = ["alt", "special", "left", "right", "auto"];

fn terminal(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    settings_window(cx, Page::Terminal, &Config::default())
}

/// A choice made as a person makes it from a select: the chip is pressed, and then the row of the word in the list that opens. (The rows
/// keep the names that the words had in the track, `ID-WORD`, and are drawn only while the list is open.)
pub(super) fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, select: &'static str, row: &'static str) {
    click(cx, handle, select);
    click(cx, handle, row);
}

/// The choices that were made, whether the window was asked to close, and the subscription that hears both (dropped, it hears nothing).
type Heard = (Rc<RefCell<Vec<Pick>>>, Rc<std::cell::Cell<bool>>, gpui_kit::Subscription);

/// What the window was told, in the order it was told it: the choices that were made, and whether it was asked to close.
fn heard(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Heard {
    let picked = Rc::new(RefCell::new(Vec::<Pick>::new()));
    let closed = Rc::new(std::cell::Cell::new(false));
    let (heard_picks, heard_close) = (picked.clone(), closed.clone());
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| match event {
            SettingsEvent::Pick(pick) => heard_picks.borrow_mut().push(pick.clone()),
            SettingsEvent::Close => heard_close.set(true),
            _ => {}
        })
    });
    (picked, closed, listening)
}

#[gpui_kit::test]
fn a_choice_of_five_words_is_one_chip_of_at_most_160_points_and_its_row_keeps_the_room_of_its_sentence(cx: &mut TestAppContext) {
    let _probing = Probing::on();
    let (_guard, handle, _view) = terminal(cx);
    let boxes = drawn(cx, handle);
    let chip = boxes.at("select-option-as-meta");
    assert!(chip.w <= controls::SELECT_MOST + 0.5 && chip.w >= controls::SELECT_LEAST - 0.5, "{chip:?}");
    assert!(same(chip.h, controls::CONTROL), "a control tall: {chip:?}");
    // The words are not drawn until the list opens, and the track is gone.
    for word in WORDS {
        assert!(!boxes.has(&format!("option-as-meta-{word}")), "{word} is drawn with the list shut");
    }
    // The control at the right of the title is the chip's, and what is left of the row is the sentence's.
    let (control, title) = (boxes.at("settings-control-option-as-meta"), boxes.at("settings-row-option-as-meta"));
    assert!(same(control.w, chip.w), "the control's box is the chip's: {control:?} {chip:?}");
    let body = boxes.at("settings-body");
    // Mended to the new fact (the column of a page is at most `calm::PAGE_MOST` wide): the half is of the column, not of the window that has room on both sides of it.
    assert!(control.x - title.x >= body.w.min(calm::PAGE_MOST) * 0.5, "the sentence has at least half of the page's column: {title:?} {control:?} in {body:?}");
}

#[gpui_kit::test]
fn the_list_has_a_row_for_each_word_with_the_chosen_one_ticked_and_stays_inside_the_page(cx: &mut TestAppContext) {
    let (_guard, handle, view) = terminal(cx);
    // Mended to the new fact (design51, his A835): the head of the page has its lead, so the Option row stands under the first screen; the page is taken down as a script would before the press.
    into_view(cx, handle, &view, "select-option-as-meta");
    click(cx, handle, "select-option-as-meta");
    let boxes = drawn(cx, handle);
    let (chip, list, body) = (boxes.at("select-option-as-meta"), boxes.at("select-option-as-meta-list"), boxes.at("settings-body"));
    let rows: Vec<Spot> = WORDS.iter().map(|word| boxes.at(&format!("option-as-meta-{word}"))).collect();
    for pair in rows.windows(2) {
        assert!(same(pair[1].y - pair[0].y, controls::MENU_PITCH), "a row of a menu is {} points from the next: {pair:?}", controls::MENU_PITCH);
    }
    for row in &rows {
        assert!(row.x >= list.x - 0.5 && row.right() <= list.right() + 0.5, "{row:?} is not inside {list:?}");
    }
    // The chosen word (Auto, which the settings start with since b1423: it was Alt) is the one that is ticked, and no other.
    let (tick, auto) = (boxes.at("select-option-as-meta-tick"), &rows[4]);
    assert!(tick.y >= auto.y - 0.5 && tick.bottom() <= auto.bottom() + 0.5 && tick.x >= auto.x, "the tick is not in the row of Auto: {tick:?} {auto:?}");
    assert_eq!(boxes.0.keys().filter(|name| name.ends_with("-tick")).count(), 1, "one tick");
    assert!(same(list.right(), chip.right()), "the list's right edge is the chip's: {list:?} {chip:?}");
    assert!(list.w >= chip.w - 0.5, "the list is as wide as the chip at the least: {list:?} {chip:?}");
    // Under the chip or over it, never on it; and in the page either way.
    assert!(list.y >= chip.bottom() - 0.5 || list.bottom() <= chip.y + 0.5, "the list covers its chip: {chip:?} {list:?}");
    assert!(list.y >= body.y - 0.5 && list.bottom() <= body.bottom() + 0.5, "the list is not inside the page: {list:?} {body:?}");
}

#[gpui_kit::test]
fn down_and_return_take_the_next_word_and_escape_puts_the_list_away_and_leaves_the_sheet(cx: &mut TestAppContext) {
    let (_guard, handle, view) = terminal(cx);
    let (picked, closed, _listening) = heard(cx, &view);
    // Mended to the new fact (design51, his A835): the Option row stands under the first screen of the page, so the page is taken down as a script would before the press.
    into_view(cx, handle, &view, "select-option-as-meta");
    click(cx, handle, "select-option-as-meta");
    assert!(drawn(cx, handle).has("option-as-meta-alt"), "a press opens the list");
    tap(cx, handle, "down");
    tap(cx, handle, "enter");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("option-as-meta-alt"), "the list is put away when a word is taken");
    // Mended to the new fact (b1423): the keys start on the word that is chosen, and that is Auto now, the last of the five (it was Alt, the first), so Down
    // comes round to the first.
    assert_eq!(picked.borrow().as_slice(), [Pick::OptionKey(config::OptionKey::Alt)], "Down came round from the last word to the first and Return took it");
    // Escape: the list goes, no choice is made, and the sheet stays.
    tap(cx, handle, "enter");
    assert!(drawn(cx, handle).has("option-as-meta-alt"), "Return on the chip opens the list (the keyboard is on it)");
    tap(cx, handle, "escape");
    assert!(!drawn(cx, handle).has("option-as-meta-alt"), "Escape puts the list away");
    assert!(!closed.get(), "and the sheet is still there");
    assert_eq!(picked.borrow().len(), 1, "no choice was made by it");
    tap(cx, handle, "escape");
    assert!(closed.get(), "Escape with the list shut is the sheet's own");
}

// Home and End are the first and the last word of the list, and a page goes as many words as the list shows (eight) and stops at the ends: with five words a page is the whole list.
#[gpui_kit::test]
fn home_goes_to_the_first_word_of_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, view) = terminal(cx);
    let (picked, _closed, _listening) = heard(cx, &view);
    into_view(cx, handle, &view, "select-option-as-meta");
    click(cx, handle, "select-option-as-meta");
    tap(cx, handle, "home");
    tap(cx, handle, "enter");
    assert_eq!(picked.borrow().as_slice(), [Pick::OptionKey(config::OptionKey::Alt)], "Home went to the first word and Return took it");
}

#[gpui_kit::test]
fn a_page_back_from_the_last_word_stops_on_the_first_and_does_not_come_round(cx: &mut TestAppContext) {
    let (_guard, handle, view) = terminal(cx);
    let (picked, _closed, _listening) = heard(cx, &view);
    into_view(cx, handle, &view, "select-option-as-meta");
    click(cx, handle, "select-option-as-meta");
    // The keys start on the word that is chosen, Auto, the last of the five.
    tap(cx, handle, "pageup");
    tap(cx, handle, "enter");
    assert_eq!(picked.borrow().as_slice(), [Pick::OptionKey(config::OptionKey::Alt)], "a page back from the last word is the first, and Return took it");
}

#[gpui_kit::test]
fn end_and_a_page_on_go_to_the_last_word_and_stay_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = terminal(cx);
    let (picked, _closed, _listening) = heard(cx, &view);
    into_view(cx, handle, &view, "select-option-as-meta");
    click(cx, handle, "select-option-as-meta");
    // Return on the word that is chosen (Auto, the last) only puts the list away: any other word that the keys came to would be taken.
    tap(cx, handle, "home");
    tap(cx, handle, "end");
    tap(cx, handle, "pagedown");
    tap(cx, handle, "enter");
    assert!(picked.borrow().is_empty(), "the keys came to the last word and stayed, and no other was taken: {:?}", picked.borrow());
    assert!(!drawn(cx, handle).has("option-as-meta-alt"), "the list is put away");
}

#[gpui_kit::test]
fn name_it_on_the_computers_page_has_the_look_of_the_select_chip(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::Computers, &Config::default());
    let boxes = drawn(cx, handle);
    let name_it = boxes.at("machine-name-open");
    assert!(same(name_it.h, controls::CONTROL), "a control tall, as the select's chip is: {name_it:?}");
    assert!(name_it.w >= controls::SELECT_LEAST - 0.5, "as wide as the chip at the least: {name_it:?}");
}

#[gpui_kit::test]
fn the_tab_key_comes_to_the_chip_named_by_its_row_and_an_arrow_opens_the_list_from_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, view) = terminal(cx);
    drawn(cx, handle);
    let mut walked = Vec::new();
    let found = (0..200).any(|_| {
        tap(cx, handle, "tab");
        let now = keyboard_is(cx, &view).0;
        walked.push(now.clone());
        now == "option-as-meta"
    });
    assert!(found, "the chip is a stop of the Tab key and has its row's name; the keyboard went by {walked:?}");
    assert!(!drawn(cx, handle).has("option-as-meta-alt"), "the keyboard on the chip does not open the list");
    tap(cx, handle, "down");
    assert!(drawn(cx, handle).has("option-as-meta-alt"), "an arrow opens the list");
    // Not pinned: whether Tab or Shift-Tab puts an open list away. The window test saw it stay open (GPUI runs its own focus action for
    // Tab before the chip's key listener), so the list is put away by Escape, by a press and by a word, and that is all this pins.
}

