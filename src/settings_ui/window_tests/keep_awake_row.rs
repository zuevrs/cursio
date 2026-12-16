//! The row `Keep awake` of the General page (Appearance until build242), after `Open at login`: one row, one line under
//! it that says what is held and what is not, and a choice of two (`Off` and `While agents work`) that is `Off` until the file says
//! `while_working` and that writes its key (`Pick::KeepAwake`) and nothing else. What the window does with the key is in
//! `workspace/awake.rs`; that the search and the page agree on the row is the lock-step test of `searchable_of` (`perf.rs`), and the
//! script `keep_awake_gui.sh` uses the row as a person would.

use super::*;
use crate::config::KeepAwake;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again (as a script would).
fn page_down_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
    let first = drawn(cx, handle);
    let (body, at) = (first.at("settings-body"), first.at(name));
    let gone = cx.update(|cx| -f32::from(view.read(cx).scroll.offset().y));
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(gpui_kit::point(px(0.0), px(-(at.y - body.y + gone - 150.0).max(0.0))));
            cx.notify();
        });
    })
    .expect("the window is open");
    drawn(cx, handle)
}

fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
}

#[gpui_kit::test]
fn the_general_page_has_one_row_after_the_login_item_with_the_one_line_that_says_what_it_holds_and_what_it_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::General, window, cx);
            let rows: Vec<&Row> = items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            let at: Vec<usize> = titles.iter().enumerate().filter(|(_, title)| **title == "Keep awake").map(|(at, _)| at).collect();
            assert_eq!(at.len(), 1, "one row, titled as the owner asked: {titles:?}");
            // Mended to the NEW fact (the page in the calm shape): the rows are no longer one card under `Startup`. MENDED again (the page is cut in four groups): the row is the one right after the login
            // item, in `Startup`, and the window at launch (a Mac's own row) has a group of its own after it.
            let first = |title: &str| titles.iter().position(|row| *row == title).unwrap_or_else(|| panic!("the page has {title}: {titles:?}"));
            assert_eq!(first("Open at login") + 1, at[0], "it comes right after the login item: {titles:?}");
            if let Some(window) = titles.iter().position(|row| *row == "Window on launch") {
                assert!(at[0] < window, "and the window at launch, where there is one, comes after it: {titles:?}");
            }
            let hint = rows[at[0]].detail.as_ref().map(|(words, colour)| (words.to_string(), *colour));
            assert_eq!(
                hint.as_ref().map(|(words, _)| words.as_str()),
                Some("Stops the Mac\u{2019}s idle sleep while any agent is working. Closing the lid still sleeps it."),
                "the one line under it: what is held and what is not"
            );
            assert_eq!(hint.map(|(_, colour)| colour), Some(view.theme.text_dim), "in the colour of every hint");
            assert!(rows[at[0]].fit == crate::settings_ui::RowFit::Line && rows[at[0]].flip.is_none(), "a row of one line and a choice, not a switch");
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_row_offers_two_words_and_off_is_the_one_that_is_chosen_until_the_file_says_otherwise(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let boxes = page_down_to(cx, handle, &view, "keep-awake-off");
    let body = boxes.at("settings-body");
    let (off, working) = (boxes.at("keep-awake-off"), boxes.at("keep-awake-while-agents-work"));
    assert!(off.y >= body.y && off.bottom() <= body.bottom(), "the choice is in the page's window once the page is taken down to it: {body:?} {off:?}");
    assert!(off.x < working.x && (off.y - working.y).abs() < 1.0, "Off first, the other beside it: {off:?} {working:?}");
    assert!(boxes.has("settings-row-keep-awake"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(said(cx, &view).contains("keep awake: off\n"), "the file says nothing: off");

    show(cx, handle, &view, &Config { keep_awake: KeepAwake::WhileWorking, ..Config::default() });
    page_down_to(cx, handle, &view, "keep-awake-off");
    assert!(said(cx, &view).contains("keep awake: while_working\n"), "the file says it, and the window reads it");
}

#[gpui_kit::test]
fn a_press_picks_that_word_and_writes_nothing_but_its_key(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    page_down_to(cx, handle, &view, "keep-awake-off");
    click(cx, handle, "keep-awake-while-agents-work");
    assert_eq!(*picked.borrow(), [Pick::KeepAwake(KeepAwake::WhileWorking)]);
    assert_eq!(
        Pick::KeepAwake(KeepAwake::WhileWorking).changes(),
        [crate::config_edit::Change::Set { table: "", key: "keep_awake", value: crate::config_edit::Setting::Text("while_working".to_string()) }],
        "one key, at the top of the file"
    );

    show(cx, handle, &view, &Config { keep_awake: KeepAwake::WhileWorking, ..Config::default() });
    page_down_to(cx, handle, &view, "keep-awake-off");
    click(cx, handle, "keep-awake-off");
    assert_eq!(picked.borrow().last(), Some(&Pick::KeepAwake(KeepAwake::Off)));
    assert_eq!(picked.borrow().len(), 2, "a press picks once");
}

/// What the row `Keep awake` says under its title now: the words, and whether they are left as a tip on the title (a line that is not drawn).
fn keep_awake_line(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> (String, bool) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::General, window, cx);
            let row = items.iter().find_map(|item| if let Item::Row(row) = item { (row.title == "Keep awake").then_some(row) } else { None }).expect("the page has the row");
            let (words, _) = row.detail.as_ref().expect("the row has a line");
            (words.to_string(), row.tipped)
        })
    })
    .expect("the window is open")
}

#[gpui_kit::test]
fn the_row_says_why_the_hold_is_let_go_only_while_it_is_and_the_line_goes_with_the_reason(cx: &mut TestAppContext) {
    use crate::this_computer::power::{self, Battery, Reading, Why};
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    let (usual, tipped) = keep_awake_line(cx, handle, &view);
    assert!(tipped, "the line of what it holds is a tip on the title, as it was");

    // Off, on a battery at 9 percent: nothing is held, so nothing is let go and nothing is said.
    let low = power::assume(Reading { battery: Battery::OnBattery, charge: Some(9) }, false);
    assert_eq!(keep_awake_line(cx, handle, &view), (usual.clone(), true), "off says what it always said");

    // On: the line says why, and it is drawn.
    show(cx, handle, &view, &Config { keep_awake: KeepAwake::WhileWorking, ..Config::default() });
    assert_eq!(keep_awake_line(cx, handle, &view), (Why::LowBattery.words().to_string(), false), "the reason is drawn under the row");

    // The charger is in: the reason is gone, and the line is what it was.
    drop(low);
    let on_power = power::assume(Reading { battery: Battery::OnPower, charge: Some(9) }, false);
    assert_eq!(keep_awake_line(cx, handle, &view), (usual.clone(), true));

    // Critical heat is a reason of its own, on power as well.
    drop(on_power);
    let _hot = power::assume(Reading { battery: Battery::OnPower, charge: Some(80) }, true);
    assert_eq!(keep_awake_line(cx, handle, &view), (Why::TooHot.words().to_string(), false));
}

#[gpui_kit::test]
fn the_search_finds_the_row_by_what_a_person_types_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::General, &Config::default());
    for query in ["awake", "sleep", "caffeinate", "lid"] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.search.update(cx, |field, cx| field.clear(window, cx));
                view.type_search(query, window, cx);
            });
        })
        .expect("the window is open");
        drawn(cx, handle);
        let found = cx.update(|cx| view.read(cx).results_shown.clone());
        assert!(
            found.iter().any(|(page, title, _)| *page == Page::General && *title == "Keep awake"),
            "{query:?} finds the row, and found {:?}",
            found.iter().map(|(page, title, _)| format!("{}/{title}", page.name())).collect::<Vec<_>>()
        );
    }
}
