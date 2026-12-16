//! Where a search takes a person, and the way back: a row that Return found has the keyboard (the next Tab is its control) and is told to a reader, and Back and Forward bring a place back as
//! it was left (the words in the search, the line of the results the keyboard was on, how far the page was scrolled, the row that was gone to), with no new place for a letter typed or a field
//! entered. Everything is pressed through the window's own input; what is checked is where things stand and which row is lit, never how it looks.

use super::*;
use crate::settings_ui::reader;
use gpui_kit::{ElementId, Role};

/// A key through the window's dispatch, the app's keys bound, and the frames it asks for.
fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// A window on General with the app's keys bound and the keyboard in the window.
fn opened(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let (guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).expect("the window is open");
    drawn(cx, handle);
    (guard, handle, view)
}

fn page(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Page {
    cx.update(|cx| view.read(cx).page)
}

fn places(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> usize {
    cx.update(|cx| view.read(cx).visits.len())
}

fn searched(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> String {
    cx.update(|cx| view.read(cx).search.read(cx).text().to_string())
}

/// What is lit now, by the title of its row.
fn lit(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<&'static str> {
    cx.update(|cx| view.read(cx).flash.as_ref().map(|flash| flash.title))
}

/// Who has the keyboard, as the window says it, and whether its ring is drawn.
fn keyboard_is(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (String, bool) {
    let said = said(cx, view);
    let line = said.lines().find_map(|line| line.trim().strip_prefix("keyboard: ")).expect("the window says where the keyboard is");
    match line.strip_suffix(" (ring)") {
        Some(name) => (name.to_string(), true),
        None => (line.to_string(), false),
    }
}

/// The words typed into the search with the keyboard in it, letter by letter as a person types them, and the frame drawn.
fn type_in_search(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, words: &str) {
    key(cx, handle, "cmd-f");
    for letter in words.chars() {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_search(&letter.to_string(), window, cx))).expect("the window is open");
    }
    drawn(cx, handle);
}

/// The titles of the first rows that a page lists, for a test that needs two rows of one page and does not care which.
fn rows_of(cx: &mut TestAppContext, view: &Entity<SettingsView>, page: Page, count: usize) -> Vec<&'static str> {
    cx.update(|cx| view.read(cx).searchable_of(page).into_iter().map(|row| row.0).take(count).collect())
}

/// The line of the results that is `title` of `page`, found among what the words in the search show.
fn result_of(cx: &mut TestAppContext, view: &Entity<SettingsView>, page: Page, title: &str) -> usize {
    let found = cx.update(|cx| view.read(cx).results_shown.clone());
    found.iter().position(|(shown, row, _)| *shown == page && *row == title).unwrap_or_else(|| panic!("{page:?}/{title} is found: {found:?}"))
}

#[gpui_kit::test]
fn a_row_that_return_found_has_the_keyboard_and_the_next_tab_is_its_control(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    type_in_search(cx, handle, &view, "open at login");
    let at = result_of(cx, &view, Page::General, "Open at login");
    cx.update(|cx| view.update(cx, |view, _| view.cursor = at));
    key(cx, handle, "enter");
    assert_eq!(cx.update(|cx| view.read(cx).arrival.row()), Some((Page::General, "Open at login")), "a jump that a key made brings the keyboard to its row");
    assert_eq!(keyboard_is(cx, &view).0, "settings-arrived", "the row has the keyboard once a frame has drawn it: {}", said(cx, &view));
    assert_eq!(lit(cx, &view), Some("Open at login"), "and it is lit");
    key(cx, handle, "tab");
    let (name, ring) = keyboard_is(cx, &view);
    assert!(ring, "the next stop is one that a key put the keyboard on");
    assert!(
        !["settings-arrived", "search", "pages", "open-config", "settings", "none", "other"].contains(&name.as_str()),
        "Tab goes on into the control of the row and not back to the top of the window: {name}"
    );
}

#[gpui_kit::test]
fn a_row_behind_a_fold_is_opened_by_return_and_has_the_keyboard_and_back_comes_to_the_results(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    let fold = crate::settings_ui::general_page::PRIVACY_ID;
    assert!(!cx.update(|cx| view.read(cx).expanded_advanced.contains(fold)), "the fold of the questions is shut");
    type_in_search(cx, handle, &view, "hide private");
    let at = result_of(cx, &view, Page::General, "Hide private info");
    cx.update(|cx| view.update(cx, |view, _| view.cursor = at));
    key(cx, handle, "enter");
    assert!(cx.update(|cx| view.read(cx).expanded_advanced.contains(fold)), "the search opens the fold that holds the row");
    assert_eq!(cx.update(|cx| view.read(cx).arrival.row()), Some((Page::General, "Hide private info")));
    assert_eq!(keyboard_is(cx, &view).0, "settings-arrived", "the row behind the fold has the keyboard: {}", said(cx, &view));
    assert_eq!(lit(cx, &view), Some("Hide private info"));
    key(cx, handle, "tab");
    let (name, ring) = keyboard_is(cx, &view);
    assert!(ring && !["settings-arrived", "search", "pages", "open-config", "settings", "none", "other"].contains(&name.as_str()), "Tab goes on into the control of the row: {name}");

    key(cx, handle, "cmd-[");
    assert_eq!(searched(cx, &view), "hide private", "Back brings the words that were in the search");
    assert_eq!(cx.update(|cx| view.read(cx).cursor), at, "and the line the keyboard was on");
    assert_eq!(keyboard_is(cx, &view).0, "search", "the keyboard is on the search, where the keys of the results are: {}", said(cx, &view));
    // The keys go on working from there: Forward comes to the row, lit, with the keyboard on it again.
    key(cx, handle, "cmd-]");
    assert_eq!(lit(cx, &view), Some("Hide private info"), "Forward by a key comes to the row");
    assert_eq!(keyboard_is(cx, &view).0, "settings-arrived", "and the keyboard is on it again: {}", said(cx, &view));
    assert_eq!(places(cx, &view), 2, "walking added no place");
}

#[gpui_kit::test]
fn a_page_that_a_key_walks_to_takes_the_keyboard_from_a_row_that_is_not_drawn_there(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    type_in_search(cx, handle, &view, "keep awake");
    key(cx, handle, "enter");
    assert_eq!(keyboard_is(cx, &view).0, "settings-arrived", "{}", said(cx, &view));
    click(cx, handle, "page-appearance");
    assert_ne!(keyboard_is(cx, &view).0, "settings-arrived", "a press on another page takes it from the row: {}", said(cx, &view));
    key(cx, handle, "cmd-[");
    assert_eq!(page(cx, &view), Page::General, "the walk keys reach the window after it");
}

/// Every row of the table of rows (`rows.tsv`), on every page and behind every fold, is arrived at by a key as it is lit by a press: the same doors as `search_lands`, with Return in place of the press.
#[gpui_kit::test]
fn a_key_arrives_at_every_row_that_a_press_lights_on_every_page_and_behind_every_fold(cx: &mut TestAppContext) {
    let _guard = lock_window();
    let config = super::setting_doors::everything_on();
    let (handle, view) = settings_window_held(cx, Page::General, &config);
    let doors = crate::settings_ui::rows::listed_for(&config);
    // The same rows are left out as `search_lands` leaves out, for the same reasons: the plans' three settings stand on the card of an agent that tells a plan (their own tests hold the landing), and
    // a row that is compiled for a Mac alone has no hit on another system.
    let on_cards = cx.update(|cx| view.read(cx).plan_settings_on_cards());
    let plan_rows = [subscriptions_page::SHOW_LEFT, subscriptions_page::IN_LIST, subscriptions_page::TASK_BUDGET];
    let (mut wrong, mut tried) = (Vec::new(), 0);
    for door in &doors {
        if cfg!(not(target_os = "macos")) && super::setting_doors::A_MACS.iter().any(|line| line.ends_with(door.title)) {
            continue;
        }
        if on_cards && plan_rows.contains(&door.title) {
            continue;
        }
        let found = cx.update(|cx| view.read(cx).found_rows(door.title));
        let Some(hit) = found.iter().find(|hit| hit.title == door.title && hit.page == door.page) else { continue };
        tried += 1;
        let (page, title, group) = (hit.page, hit.title, hit.group);
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.results_shown = vec![(page, title, group)];
                view.arrival.armed = true;
                view.open_result(0, window, cx);
                view.arrival.armed = false;
            })
        })
        .expect("the window is open");
        let arrived = cx.update(|cx| view.read(cx).arrival.row());
        if arrived != Some((page, title)) {
            wrong.push(format!("{} / {title}: a key arrives at {arrived:?}", page.name()));
        }
    }
    assert!(tried > 200 && wrong.is_empty(), "{tried} tried of {}; {wrong:#?}", doors.len());
}

#[gpui_kit::test]
fn a_press_on_a_result_lights_the_row_and_leaves_the_keyboard_where_it_was(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    type_in_search(cx, handle, &view, "open at login");
    let at = result_of(cx, &view, Page::General, "Open at login");
    click(cx, handle, &format!("settings-result-{at}"));
    assert_eq!(lit(cx, &view), Some("Open at login"), "the row is lit");
    assert_eq!(cx.update(|cx| view.read(cx).arrival.row()), None, "the pointer took no keyboard to it");
    assert_ne!(keyboard_is(cx, &view).0, "settings-arrived");
}

#[gpui_kit::test]
fn a_reader_is_told_the_row_and_its_page_and_a_person_without_one_has_no_node(cx: &mut TestAppContext) {
    let status = |cx: &mut TestAppContext, handle: AnyWindowHandle| -> Option<String> {
        cx.update_window(handle, |_, window, _| {
            gpui_kit::base::test_support::snapshots(window)
                .iter()
                .find(|node| node.role() == Some(Role::Status) && node.path().last() == Some(&ElementId::from("settings-arrival-status")))
                .map(|node| node.label().unwrap_or_default().to_string())
        })
        .expect("the window is open")
    };
    {
        let _heard = reader::hear();
        let (_guard, handle, view) = opened(cx);
        assert_eq!(status(cx, handle), Some(String::new()), "the node is there for a reader before anything is said");
        type_in_search(cx, handle, &view, "open at login");
        let at = result_of(cx, &view, Page::General, "Open at login");
        cx.update(|cx| view.update(cx, |view, _| view.cursor = at));
        key(cx, handle, "enter");
        let told = status(cx, handle).expect("the node is there");
        assert!(told.contains("Open at login") && told.contains(Page::General.title()), "the row and its page are said: {told:?}");
    }
    let (_guard, handle, view) = opened(cx);
    type_in_search(cx, handle, &view, "open at login");
    let at = result_of(cx, &view, Page::General, "Open at login");
    cx.update(|cx| view.update(cx, |view, _| view.cursor = at));
    key(cx, handle, "enter");
    assert_eq!(status(cx, handle), None, "nothing is made for a window that no reader reads");
}

#[gpui_kit::test]
fn letters_typed_and_a_field_entered_add_no_place_and_a_way_to_another_row_adds_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    assert_eq!(places(cx, &view), 1);
    type_in_search(cx, handle, &view, "key sequence hints");
    key(cx, handle, "cmd-f");
    key(cx, handle, "cmd-f");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(places(cx, &view), 1, "what is typed and where the keyboard is are no way out of a place");
    let found = cx.update(|cx| view.read(cx).results_shown.clone());
    let at = found.iter().position(|(page, ..)| *page != Page::General).expect("a row of another page is found");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
    drawn(cx, handle);
    assert_eq!(places(cx, &view), 2, "a way to a row of another page is one place");
}

#[gpui_kit::test]
fn back_from_a_found_row_comes_to_the_results_as_they_were_left_and_forward_to_the_row_lit_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    type_in_search(cx, handle, &view, "tab");
    let found = cx.update(|cx| view.read(cx).results_shown.clone());
    assert!(found.len() > 2, "a word that many rows have: {found:?}");
    let at = found
        .iter()
        .rposition(|(page, ..)| !matches!(page, Page::General | Page::Agents) && page.listed())
        .expect("a row of another page than General and Agents is found");
    cx.update(|cx| view.update(cx, |view, _| view.cursor = at));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
    drawn(cx, handle);
    let (row_page, row_title, _) = found[at];
    assert_eq!(page(cx, &view), row_page);
    assert_eq!(lit(cx, &view), Some(row_title), "the row is lit where the page stands");
    assert_eq!(searched(cx, &view), "", "the search is put away");
    click(cx, handle, "settings-back");
    assert_eq!(page(cx, &view), Page::General, "Back comes to where the search was begun");
    assert_eq!(searched(cx, &view), "tab", "with the words that were in it");
    assert_eq!(cx.update(|cx| view.read(cx).cursor), at, "and the line that the keyboard was on");
    assert_eq!(cx.update(|cx| view.read(cx).results_shown.clone()), found, "so the results are the same");
    click(cx, handle, "settings-forward");
    assert_eq!(page(cx, &view), row_page, "Forward comes to the row");
    assert_eq!(lit(cx, &view), Some(row_title), "and it is lit again");
    assert_eq!(places(cx, &view), 2, "walking added no place");
}

#[gpui_kit::test]
fn two_rows_of_one_page_are_two_places_and_one_row_gone_to_twice_is_one(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    let rows = rows_of(cx, &view, Page::Terminal, 2);
    assert_eq!(rows.len(), 2, "the page lists rows");
    let go = |cx: &mut TestAppContext, title: &'static str| {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_row(Page::Terminal, title, window, cx))).expect("the window is open");
        drawn(cx, handle);
    };
    go(cx, rows[0]);
    go(cx, rows[1]);
    go(cx, rows[1]);
    assert_eq!(places(cx, &view), 3, "General, the first row, the second row: the same row again is where the person already is");
    click(cx, handle, "settings-back");
    assert_eq!((page(cx, &view), lit(cx, &view)), (Page::Terminal, Some(rows[0])), "Back comes to the first row, lit");
    click(cx, handle, "settings-back");
    assert_eq!(page(cx, &view), Page::General);
    click(cx, handle, "settings-forward");
    click(cx, handle, "settings-forward");
    assert_eq!((page(cx, &view), lit(cx, &view)), (Page::Terminal, Some(rows[1])), "Forward comes to the second");
}

#[gpui_kit::test]
fn a_place_whose_row_is_not_listed_any_more_opens_its_page_and_lights_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    cx.update(|cx| view.update(cx, |view, _| view.visits.arrive(Page::Terminal, Some("A row that no page lists"))));
    click(cx, handle, "settings-back");
    assert_eq!(page(cx, &view), Page::General);
    click(cx, handle, "settings-forward");
    assert_eq!(page(cx, &view), Page::Terminal, "the page opens");
    assert_eq!(lit(cx, &view), None, "and no row is lit: the row is not there to be found");
    assert!(cx.update(|cx| view.read(cx).visits.can_back()), "and the way back is still there");
}

#[gpui_kit::test]
fn a_new_way_after_walking_back_drops_what_was_ahead_of_the_place(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    let rows = rows_of(cx, &view, Page::Terminal, 1);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.show_row(Page::Terminal, rows[0], window, cx))).expect("the window is open");
    drawn(cx, handle);
    click(cx, handle, "page-agents");
    assert_eq!(places(cx, &view), 3);
    click(cx, handle, "settings-back");
    click(cx, handle, "settings-back");
    assert!(cx.update(|cx| view.read(cx).visits.can_forward()), "two places are ahead");
    click(cx, handle, "page-appearance");
    assert!(!cx.update(|cx| view.read(cx).visits.can_forward()), "a new way drops them");
    assert_eq!(places(cx, &view), 2);
}

/// How much longer the page that is open is than its window.
fn overflow(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> f32 {
    cx.update(|cx| f32::from(view.read(cx).scroll.max_offset().y))
}

#[gpui_kit::test]
fn how_far_the_page_was_scrolled_comes_back_with_the_place(cx: &mut TestAppContext) {
    let (_guard, handle, view) = opened(cx);
    // A page that is longer than the window, whichever it is: the first of these that scrolls.
    let mut long = None;
    for candidate in [Page::Terminal, Page::Appearance, Page::Shortcuts, Page::Agents, Page::Notifications] {
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(candidate, window, cx))).expect("the window is open");
        drawn(cx, handle);
        if overflow(cx, &view) > 120.0 {
            long = Some(candidate);
            break;
        }
    }
    let long = long.expect("a page is longer than the window");
    let down = -(overflow(cx, &view) / 2.0).min(150.0);
    cx.update(|cx| view.update(cx, |view, _| view.scroll.set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(down)))));
    drawn(cx, handle);
    let before = cx.update(|cx| f32::from(view.read(cx).scroll.offset().y));
    assert!(before < -50.0, "the page is scrolled: {before}");
    let other = if long == Page::Appearance { "page-terminal" } else { "page-appearance" };
    click(cx, handle, other);
    assert!(cx.update(|cx| f32::from(view.read(cx).scroll.offset().y)) > -1.0, "another page opens at its top");
    click(cx, handle, "settings-back");
    drawn(cx, handle);
    assert_eq!(page(cx, &view), long);
    let after = cx.update(|cx| f32::from(view.read(cx).scroll.offset().y));
    assert!(same(before, after), "Back puts the page where it was left: {before} then {after}");
}
