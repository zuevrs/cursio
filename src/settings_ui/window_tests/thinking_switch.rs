//! The switch `Show thinking` on the Agents page, the page that holds a Thread's own choices: one row under its own heading, with its words, and
//! a switch that is on until the file says it is not and writes its key. That the search finds it is the lock-step test of `searchable_of` and the
//! script `thought_switch_gui.sh`: a window test that types into the search reads the Library, and the test that counts those reads
//! (`opening_settings_on_appearance_with_200_library_items...`) fails when another one runs in its window. What the switch does to a Thread is
//! in `chat_ui/window_tests/thoughts_off.rs`.

use super::*;

/// The page taken down to a control that is under the fold, as a script would scroll, and drawn again. The body is the window the page is
/// seen through and it does not move, so the control's place in the page is its distance from the top of the body and what the page is
/// already taken down by (the page is taken down again after the file is read again, and it stays where it was).
pub(super) fn page_down_to(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) -> Drawn {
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

#[gpui_kit::test]
fn the_agents_page_has_one_row_for_the_agents_thoughts_under_a_heading_of_the_thread_with_the_words_that_say_what_it_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            // the calm Agents page (build6_settings_agents): the row is one of those that are behind More, which draws no heading, so the
            // row is found in the fold and has the rows of the caps and the checkpoints before it.
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let at: Vec<usize> = more.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::Row(row) if row.title == "Show thinking")).map(|(at, _)| at).collect();
            assert_eq!(at.len(), 1, "one row, titled as the owner asked");
            let Item::Row(row) = &more.items[at[0]] else { unreachable!() };
            let hint = row.detail.as_ref().map(|(words, colour)| (words.to_string(), *colour));
            assert_eq!(
                hint.as_ref().map(|(words, _)| words.as_str()),
                Some("One line for each thought; press it to read the words. Off: they are not shown."),
                "its words say what is shown, and what is not when it is off"
            );
            assert_eq!(hint.map(|(_, colour)| colour), Some(view.theme.text_dim), "in the colour of every hint");
            assert!(more.items.iter().all(|item| !matches!(item, Item::Heading(_))), "a fold is a card of rows: its headings are not carried in");
            assert!(at[0] > 3, "among the rows of More, after the note, the caps and the checkpoints: {}", at[0]);
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_switch_is_on_until_the_file_says_it_is_not_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    // the calm Agents page (build6_settings_agents): the switch is behind More, which is opened first (and stays open when the file is read again).
    super::agents_calm::open_more(cx, handle, &view);
    let body = drawn(cx, handle).at("settings-body");
    let boxes = page_down_to(cx, handle, &view, "settings-show-thoughts");
    let switch = boxes.at("settings-show-thoughts");
    assert!(switch.y >= body.y && switch.bottom() <= body.bottom(), "the switch is in the page's window once the page is taken down to it: {body:?} {switch:?}");
    assert!(boxes.has("settings-row-show-thinking"), "the row's title is named for the scripts: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // The file says nothing: the thoughts are shown, so a press turns them off.
    click(cx, handle, "settings-show-thoughts");
    assert_eq!(*picked.borrow(), [Pick::ShowThoughts(false)]);
    // The file says they are not shown: a press turns them on.
    let off = Config { show_thoughts: Some(false), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "settings-show-thoughts");
    click(cx, handle, "settings-show-thoughts");
    assert_eq!(*picked.borrow(), [Pick::ShowThoughts(false), Pick::ShowThoughts(true)]);
    // The file says they are shown, in as many words: the same as saying nothing.
    let on = Config { show_thoughts: Some(true), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&on, ThemeChoice::Auto, cx))).unwrap();
    page_down_to(cx, handle, &view, "settings-show-thoughts");
    click(cx, handle, "settings-show-thoughts");
    assert_eq!(picked.borrow().last(), Some(&Pick::ShowThoughts(false)));
}
