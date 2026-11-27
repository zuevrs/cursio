//! The About page's switch `Press Return for me when I update an agent` (`build139_agent_update_follows`, t3; key `agent_update_return`, probe
//! `settings-agent-update-return`): off until it is turned on, in every state of the look (it is not Cursio's own download, so it is never dimmed with
//! the look), one sentence that says what Update does with the line it types and where the switch adds Return, found by a search, in its place between
//! the line that points to General and the settings file, and whole at 410, 700 and 1100 points. The windows are GPUI's test platform; nothing is run.

use super::welcome_settings::narrow;
use super::*;
use crate::config_edit::Pick;

fn detail(cx: &mut TestAppContext, view: &Entity<SettingsView>, title: &str) -> (String, &'static str) {
    let rows = cx.update(|cx| view.read(cx).searchable_of(Page::About));
    let row = rows.into_iter().find(|row| row.0 == title).unwrap_or_else(|| panic!("{title} is not a row of the page"));
    (row.1, row.2)
}

#[gpui_kit::test]
fn the_switch_is_off_from_the_start_and_the_first_press_says_true_and_the_next_says_false(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::About, &Config::default());
    let (picked, _listening) = listen(cx, &view);
    assert!(drawn(cx, handle).has("settings-agent-update-return"), "the switch is named for a script");
    click(cx, handle, "settings-agent-update-return");
    assert_eq!(*picked.borrow(), [Pick::AgentUpdateReturn(true)], "off until it is turned on, so the first press says true");
    let on = Config { agent_update_return: Some(true), ..Config::default() };
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.config = on;
            cx.notify();
        })
    });
    click(cx, handle, "settings-agent-update-return");
    assert_eq!(*picked.borrow(), [Pick::AgentUpdateReturn(true), Pick::AgentUpdateReturn(false)]);
}

#[gpui_kit::test]
fn the_switch_is_not_dimmed_where_the_look_is_off_because_an_agents_update_is_not_cursios_download(cx: &mut TestAppContext) {
    let off = Config { check_updates: Some(false), ..Config::default() };
    let (_guard, handle, view) = settings_window(cx, Page::About, &off);
    let (picked, _listening) = listen(cx, &view);
    click(cx, handle, "settings-agent-update-return");
    assert_eq!(*picked.borrow(), [Pick::AgentUpdateReturn(true)], "a press is taken with the look off: the agents' own Update does not need the look");
}

#[gpui_kit::test]
fn the_row_says_in_one_sentence_what_update_types_and_where_the_switch_adds_return_and_a_search_finds_it(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = settings_window(cx, Page::About, &Config::default());
    let (said, words) = detail(cx, &view, about_page::AGENT_RETURN_TITLE);
    assert_eq!(about_page::AGENT_RETURN_TITLE, "Press Return for me when I update an agent");
    assert_eq!(said, about_page::AGENT_RETURN_DETAIL);
    // One sentence in the window's words: no full stop, no `!`, no emoji, the line is typed (the default) and Return is pressed only on this switch.
    assert!(!said.contains('!') && !said.ends_with('.') && said.is_ascii(), "{said}");
    assert!(said.starts_with("Update types") && said.contains("on, Cursio also presses Return there, in that tab only"), "{said}");
    for typed in ["return", "enter", "update", "agent", "tab", "automatic", "type"] {
        assert!(words.split_whitespace().any(|word| word == typed), "the row is found by `{typed}`: {words}");
    }
    // The search reads the title, the sentence and the words.
    for typed in ["Press Return", "update an agent", "presses Return there", "in that tab only"] {
        let all = about_page::AGENT_RETURN_TITLE.to_string() + " " + &said;
        assert!(all.contains(typed), "`{typed}` is in the row's own words: {all}");
    }
}

#[gpui_kit::test]
fn the_row_stands_between_the_line_that_points_to_general_and_the_settings_file_and_is_whole_at_410_700_and_1100_points(cx: &mut TestAppContext) {
    let (_guard, handle, _view) = settings_window(cx, Page::About, &Config::default());
    for width in [1100.0, 700.0, 410.0] {
        let boxes = narrow(cx, handle, width, 900.0);
        let body = boxes.at("settings-body");
        // MENDED to the new fact: the channel is a row of General now, and About has a line in its place that points there.
        let names = ["settings-row-updates", "settings-row-press-return-for-me-when-i-update-an-agent", "settings-row-settings-file"];
        let mut last = f32::MIN;
        for name in names {
            assert!(boxes.has(name), "{width}: {name} is drawn: {:?}", boxes.0.keys().collect::<Vec<_>>());
            let spot = boxes.at(name);
            assert!(spot.y > last - 0.5, "{width}: {name} stands under the row before it ({spot:?})");
            assert!(spot.x >= body.x - 0.5 && spot.right() <= body.right() + 0.5, "{width}: {name} {spot:?} is whole in the body {body:?}");
            last = spot.bottom();
        }
        // The probe of a row is its words; the switch is beside them, at the right, on the same line, and inside the body.
        let switch = boxes.at("settings-agent-update-return");
        let row = boxes.at(names[1]);
        assert!(switch.x >= row.right() - 0.5 && switch.right() <= body.right() + 0.5, "{width}: the switch is at the right of the words of its row and in the body: {switch:?} {row:?} {body:?}");
        assert!(switch.y < row.bottom() && switch.bottom() > row.y, "{width}: and on the line of those words: {switch:?} {row:?}");
    }
}
