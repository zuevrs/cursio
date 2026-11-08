//! The sheet of Customize and the settings' doors to it (`build172_customize_one_place`, C6): the settings' own view with no pages beside it, the
//! alias that the old name of the page keeps, the nav that no longer lists it, the button at the head of the Agents page, and what the sheet does
//! with Escape and with the doors of a row that lead to a page of the settings. The home that it reads is a folder that a test made; no agent runs.

use super::*;
use crate::settings_ui::customize::tests::Stand;
use crate::settings_ui::window_tests::{click, drawn, said, settings_window};
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::rc::Rc;

/// What the window is told, by name, of the events that the sheet and the pages raise.
fn heard_of(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Rc<RefCell<Vec<&'static str>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let log = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| {
            let name = match event {
                SettingsEvent::Show(Place::Tools) => "show tools",
                SettingsEvent::Show(Place::Teach) => "show teach",
                SettingsEvent::Show(Place::Plugins) => "show plugins",
                SettingsEvent::OpenCustomize => "open customize",
                SettingsEvent::Close => "close",
                _ => return,
            };
            log.borrow_mut().push(name);
        })
    });
    (heard, listening)
}

/// The view becomes the sheet, on a pill and for an agent, as the window does it (`Shell::open_customize`).
fn become_the_sheet(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &Entity<SettingsView>, sort: Option<Sort>, agent: Option<VendorId>) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.show_customize(sort, agent, window, cx);
            view.take_keyboard(window, cx);
        })
    })
    .expect("the window is open");
    cx.background_executor.run_until_parked();
}

#[gpui_kit::test]
fn the_nav_has_no_row_for_customize_and_the_old_name_of_the_page_is_an_alias_that_opens_it_on_skills(cx: &mut TestAppContext) {
    let stand = Stand::new("sheet-alias");
    stand.skill(".claude", "review", "Reads a change");
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("page-agents") && boxes.has("page-tools"), "the pages around it are listed");
    assert!(!boxes.has("page-customize"), "Customize is a sheet of its own and has no row in the list of pages");
    assert!(boxes.has("page-library"), "the old name is drawn, for the scripts that press it");
    // It is one point and has no look: a person never meets it.
    let alias = boxes.at("page-library");
    assert!(alias.w <= 1.5 && alias.h <= 1.5, "{alias:?}");
    assert!(!Page::listed_pages().contains(&Page::Customize) && Page::listed_pages().len() == Page::ALL.len() - 1);
    // A press on it opens Customize on Skills, in the place where the page was.
    click(cx, handle, "page-library");
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("page: customize") && seen.contains("customize pill: skills"), "{seen}");
    // The settings go on from there: the next page is pressed in the nav as before.
    click(cx, handle, "page-tools");
    assert!(said(cx, &view).contains("page: tools"));
}

#[gpui_kit::test]
fn the_sheet_has_no_nav_and_no_arrows_and_escape_puts_it_away(cx: &mut TestAppContext) {
    let stand = Stand::new("sheet-plain");
    stand.skill(".claude", "review", "Reads a change");
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (heard, _listening) = heard_of(cx, &view);
    assert!(!cx.update(|cx| view.read(cx).is_sheet()));
    become_the_sheet(cx, handle, &view, Some(Sort::Rules), Some(VendorId::Claude));
    let boxes = drawn(cx, handle);
    assert!(cx.update(|cx| view.read(cx).is_sheet()));
    for name in ["page-agents", "page-tools", "page-library", "settings-back", "settings-forward"] {
        assert!(!boxes.has(name), "the sheet has no {name}");
    }
    assert!(boxes.has("customize-pill-rules") && boxes.has("customize-search"), "the page is there");
    let seen = said(cx, &view);
    assert!(seen.contains("customize pill: rules") && seen.contains("customize agent: claude"), "the pill and the agent that were asked for: {seen}");
    // Nothing is nearer than the sheet itself: Escape puts it away.
    cx.simulate_keystrokes(handle, "escape");
    cx.background_executor.run_until_parked();
    assert_eq!(*heard.borrow(), ["close"]);
}

#[gpui_kit::test]
fn what_a_script_types_for_the_search_in_the_sheet_reaches_the_search_of_its_page(cx: &mut TestAppContext) {
    // fix261: the sheet draws none of the settings' own search, and no step of a script reached the page's, so `customize_gui.sh` typed into nothing.
    let stand = Stand::new("sheet-typed");
    stand.skill(".claude", "review", "Reads a change");
    stand.skill(".claude", "ship", "Cuts a release");
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    become_the_sheet(cx, handle, &view, None, None);
    drawn(cx, handle);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_search("shi", window, cx))).expect("the window is open");
    let seen = said(cx, &view);
    assert!(seen.contains("customize search: \"shi\""), "the word is in the search of the page: {seen}");
    assert!(seen.contains("customize skills: 1 (ship"), "and the list is what it leaves: {seen}");
    assert!(!seen.contains("\n  search:"), "and none of it is in the settings' own search, which the sheet does not draw: {seen}");
}

#[gpui_kit::test]
fn the_keys_that_look_for_something_put_the_keyboard_in_the_search_that_the_sheet_draws(cx: &mut TestAppContext) {
    // fix261 (the REAL fault of the Customize pack): `/` and Cmd-F sent the keyboard to the settings' own search, which the sheet does not draw. The keyboard was then
    // in no field that is seen: letters went nowhere and Escape no longer put the sheet away (the e2e probe saw `contexts:` empty and the sheet still open).
    let stand = Stand::new("sheet-slash");
    stand.skill(".claude", "review", "Reads a change");
    stand.skill(".claude", "ship", "Cuts a release");
    let (_guard, handle, view) = settings_window(cx, Page::Appearance, &Config::default());
    let (heard, _listening) = heard_of(cx, &view);
    become_the_sheet(cx, handle, &view, None, None);
    drawn(cx, handle);
    let in_search = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| view.read(cx).customize_has_keyboard(window, cx)).expect("the window is open");
    assert!(!in_search(cx), "the keyboard is on the sheet itself when it opens");
    for keys in ["/", "cmd-f"] {
        cx.simulate_keystrokes(handle, keys);
        drawn(cx, handle);
        assert!(in_search(cx), "{keys} puts the keyboard in the search of the page");
        cx.simulate_keystrokes(handle, "s h i");
        assert!(said(cx, &view).contains("customize search: \"shi\""), "a letter after {keys} is typed in it: {}", said(cx, &view));
        // The words go first, then the keyboard is back on the sheet; the sheet itself is still there.
        cx.simulate_keystrokes(handle, "escape escape");
        assert!(!in_search(cx), "after {keys} two Escapes give the keyboard back to the sheet");
        assert!(heard.borrow().is_empty(), "the sheet is not put away by them: {:?}", heard.borrow());
    }
    cx.simulate_keystrokes(handle, "escape");
    cx.background_executor.run_until_parked();
    assert_eq!(*heard.borrow(), ["close"], "and nothing is nearer than the sheet again");
}

#[gpui_kit::test]
fn the_doors_of_a_row_that_lead_to_a_page_go_there_in_the_frame_and_ask_the_window_from_the_sheet(cx: &mut TestAppContext) {
    let stand = Stand::new("sheet-doors");
    stand.skill(".claude", "review", "Reads a change");
    stand.file(".claude.json", r#"{"mcpServers":{"cursio":{"command":"/opt/cursio","args":["mcp"]}}}"#);
    // In the frame: the page that the door names.
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-pill-servers");
    drawn(cx, handle);
    click(cx, handle, "customize-row-servers-cursio");
    drawn(cx, handle);
    click(cx, handle, "customize-open-tools");
    assert!(said(cx, &view).contains("page: tools"), "Open Tools goes to the Tools page of the settings");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.go(Page::Customize, window, cx))).expect("the window is open");
    click(cx, handle, "customize-pill-hooks");
    drawn(cx, handle);
    click(cx, handle, "customize-row-hooks-cursio-status");
    drawn(cx, handle);
    click(cx, handle, "customize-set-up");
    assert!(said(cx, &view).contains("page: agents"), "Set up agents goes to the Agents page, where the agents are set up");
    // In the sheet there is no page to go to: the window is asked, and puts the sheet away and opens the settings there.
    let (heard, _listening) = heard_of(cx, &view);
    become_the_sheet(cx, handle, &view, Some(Sort::Servers), None);
    drawn(cx, handle);
    click(cx, handle, "customize-row-servers-cursio");
    drawn(cx, handle);
    click(cx, handle, "customize-open-tools");
    become_the_sheet(cx, handle, &view, Some(Sort::Hooks), None);
    drawn(cx, handle);
    click(cx, handle, "customize-row-hooks-cursio-status");
    drawn(cx, handle);
    click(cx, handle, "customize-set-up");
    assert_eq!(*heard.borrow(), ["show tools", "show teach"]);
}

#[gpui_kit::test]
fn the_agents_page_has_a_button_under_its_first_line_that_opens_the_sheet(cx: &mut TestAppContext) {
    let stand = Stand::new("sheet-agents-door");
    stand.skill(".claude", "review", "Reads a change");
    let (_guard, handle, view) = settings_window(cx, Page::Agents, &Config::default());
    let (heard, _listening) = heard_of(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agents-customize"), "the button is on the Agents page: {:?}", boxes.0.keys().filter(|key| key.starts_with("agent")).collect::<Vec<_>>());
    click(cx, handle, "agents-customize");
    assert_eq!(*heard.borrow(), ["open customize"]);
    // The settings' own search does not list the row twice: the page that it is a door to is found by its own name.
    assert!(cx.update(|cx| view.read(cx).describe(cx)).contains("page: agents"), "the press only asks the window; it does not leave the page");
}

#[gpui_kit::test]
fn the_plugins_pill_says_where_cursios_own_plugins_are_and_its_door_goes_there(cx: &mut TestAppContext) {
    let stand = Stand::new("sheet-plugins-door");
    stand.skill(".claude", "review", "Reads a change");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    assert!(!drawn(cx, handle).has("customize-plugins-link"), "only the Plugins pill has the line: Skills is the pill that opens first");
    click(cx, handle, "customize-pill-plugins");
    assert!(drawn(cx, handle).has("customize-plugins-link"), "the Plugins pill says where Cursio's own plugins are");
    click(cx, handle, "customize-plugins-link");
    assert!(said(cx, &view).contains("page: plugins"), "in the frame the door is the page itself: {}", said(cx, &view));
    // In the sheet the window is asked, and it puts the sheet away and opens the settings there.
    let (heard, _listening) = heard_of(cx, &view);
    become_the_sheet(cx, handle, &view, Some(Sort::Plugins), None);
    assert!(drawn(cx, handle).has("customize-plugins-link"));
    click(cx, handle, "customize-plugins-link");
    assert_eq!(*heard.borrow(), ["show plugins"]);
}

#[test]
fn the_settings_page_of_plugins_is_named_as_cursios_own_and_keeps_the_name_that_scripts_know_it_by() {
    assert_eq!(Page::Plugins.title(), "Cursio plugins");
    assert_eq!(Page::Plugins.name(), "plugins", "`page-plugins` and `page: plugins` do not change");
    assert!(super::super::plugins_page::LEAD.starts_with("Cursio's own plugins"), "the lead says whose plugins these are");
    assert!(super::super::plugins_page::LEAD.contains("Customize"), "and where an agent's are");
}
