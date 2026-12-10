//! The two rows after `Suggest next message` in the More of the Agents page, which say which cards stick to the top of a Thread while an answer is read: `Pin the message at the top` (key `sticky_prompt`)
//! and `Pin the to-dos at the top` (key `sticky_todos`). Both are switches that are on until the file says they are off; each says in a line what it does and what off does, picks its own pick on a press,
//! and opens the fold when the file turns it off. That the search finds them is the lock-step test of `searchable_of`; what a Thread draws is `chat_ui/window_tests/top_cards.rs`. Nothing is started and
//! nothing is written.

use super::*;

#[gpui_kit::test]
fn the_more_of_the_agents_page_has_the_two_pin_rows_after_suggest_next_message_with_words_that_say_what_off_does(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            let items = view.items(Page::Agents, window, cx);
            let Some(Item::Advanced(more)) = items.iter().find(|item| matches!(item, Item::Advanced(group) if group.id == ADVANCED_AGENTS)) else {
                panic!("the page has More");
            };
            let rows: Vec<&Row> = more.items.iter().filter_map(|item| if let Item::Row(row) = item { Some(row) } else { None }).collect();
            let titles: Vec<&str> = rows.iter().map(|row| row.title).collect();
            let suggest = titles.iter().position(|title| *title == "Suggest next message").expect("the row of the next message is there");
            assert_eq!(titles.get(suggest + 1), Some(&"Pin the message at the top"), "the message stands right after the next message: {titles:?}");
            assert_eq!(titles.get(suggest + 2), Some(&"Pin the to-dos at the top"), "and the to-dos under it: {titles:?}");
            // The word `Off` is no longer pinned: the line says what the card is, and a switch that is off says what it does by being off.
            for (title, wanted) in [("Pin the message at the top", ["card", "message", "Thread"]), ("Pin the to-dos at the top", ["list", "to-dos", "Thread"])] {
                let says = rows.iter().find(|row| row.title == title).and_then(|row| row.detail.as_ref()).map(|(line, _)| line.to_string()).unwrap_or_default();
                for word in wanted {
                    assert!(says.contains(word), "{title}: the words under the title say {word}: {says}");
                }
            }
        })
    })
    .unwrap();
}

#[gpui_kit::test]
fn each_switch_is_on_until_the_file_says_it_is_off_and_a_press_picks_the_other_end(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    super::agents_calm::open_more(cx, handle, &view);
    let boxes = super::thinking_switch::page_down_to(cx, handle, &view, "settings-sticky-todos");
    for name in ["settings-row-pin-the-message-at-the-top", "settings-row-pin-the-to-dos-at-the-top"] {
        assert!(boxes.has(name), "the row's title is named for the scripts: {name} in {:?}", boxes.0.keys().filter(|key| key.contains("pin")).collect::<Vec<_>>());
    }
    // The file says nothing: both are on, so a press turns each off, and what it picks is its own.
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-sticky-prompt");
    click(cx, handle, "settings-sticky-prompt");
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-sticky-todos");
    click(cx, handle, "settings-sticky-todos");
    assert_eq!(*picked.borrow(), [Pick::StickyPrompt(false), Pick::StickyTodos(false)]);
    // What those picks write is the keys `sticky_prompt` and `sticky_todos`, and a config that reads them back has neither card.
    let first = crate::config_edit::apply("", &Pick::StickyPrompt(false).changes()).expect("the pick makes a file");
    assert!(first.contains("sticky_prompt = false"), "the key and its word: {first}");
    let written = crate::config_edit::apply(&first, &Pick::StickyTodos(false).changes()).expect("the pick makes a file");
    assert!(written.contains("sticky_todos = false"), "the key and its word: {written}");
    let read = Config::parse(&written).expect("the file reads");
    assert!(!read.sticky_prompt() && !read.sticky_todos());
    // The file says they are off: a press turns each on.
    let off = Config { sticky_prompt: Some(false), sticky_todos: Some(false), ..Config::default() };
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(&off, ThemeChoice::Auto, cx))).unwrap();
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-sticky-prompt");
    click(cx, handle, "settings-sticky-prompt");
    assert_eq!(picked.borrow().last(), Some(&Pick::StickyPrompt(true)));
    super::thinking_switch::page_down_to(cx, handle, &view, "settings-sticky-todos");
    click(cx, handle, "settings-sticky-todos");
    assert_eq!(picked.borrow().last(), Some(&Pick::StickyTodos(true)));
}

#[test]
fn the_more_of_the_agents_page_opens_for_a_file_that_leaves_a_card_out_and_stays_shut_for_one_that_says_what_is_so() {
    let opens = |file: &str| advanced_set(Page::Agents, &Config::parse(file).expect("a file"), false) == [ADVANCED_AGENTS];
    assert!(opens("sticky_prompt = false") && opens("sticky_todos = false"), "off is not as it starts");
    assert!(!opens("sticky_prompt = true\nsticky_todos = true"), "a file that says what is so moves nothing");
    assert!(!opens(""), "an empty file moves nothing");
}
