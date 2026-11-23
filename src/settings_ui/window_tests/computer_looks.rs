//! Settings, Computers: what the open part of a computer lets a person choose about it (his A1065, b3510, b3512), and the field that narrows the list from five computers (b3511).

use super::keyboard_page::touch;
use super::*;
use crate::computer_looks;

/// `names` as the computers of the list, each reached at `me@NAME`.
fn computers(names: &[&str]) -> Config {
    Config {
        machines: names
            .iter()
            .map(|name| config::MachineConfig { name: name.to_string(), host: format!("me@{name}"), command: None, ssh_args: Vec::new(), watch: false })
            .collect(),
        ..Config::default()
    }
}

/// The line of the computer called `name` pressed open, as a press on it does.
fn unfold(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, name: &str) {
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.computers.unfolded.insert(name.to_string());
            cx.notify();
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn the_open_part_offers_each_picture_and_a_press_on_one_picks_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &computers(&["devbox", "lab"]));
    let (picks, _listening) = listen(cx, &view);
    unfold(cx, handle, &view, "devbox");
    let boxes = drawn(cx, handle);
    for word in computer_looks::ICONS {
        assert!(boxes.has(&format!("machine-icon-0-{word}")), "{word}: {:?}", boxes.0.keys().collect::<Vec<_>>());
    }
    assert!(!boxes.has("machine-icon-1-bot"), "the computer whose line is shut has none to choose from");
    touch(cx, handle, &view, "machine-icon-0-bot");
    assert_eq!(*picks.borrow(), [Pick::ComputerIcons(vec!["devbox=bot".to_string()])]);
}

#[gpui_kit::test]
fn the_first_picture_takes_the_entry_out_and_the_entries_of_the_other_computers_are_kept(cx: &mut TestAppContext) {
    let config = Config { computer_icons: vec!["devbox=laptop".to_string(), "lab=globe".to_string()], ..computers(&["devbox", "lab"]) };
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    let (picks, _listening) = listen(cx, &view);
    unfold(cx, handle, &view, "devbox");
    touch(cx, handle, &view, "machine-icon-0-server");
    assert_eq!(*picks.borrow(), [Pick::ComputerIcons(vec!["lab=globe".to_string()])], "the first picture is what none is, so its entry is no entry");
    touch(cx, handle, &view, "machine-icon-0-zap");
    assert_eq!(
        picks.borrow().last(),
        Some(&Pick::ComputerIcons(vec!["lab=globe".to_string(), "devbox=zap".to_string()])),
        "another picture replaces the entry of this computer and not the other's"
    );
}

/// The settings are told what the file says now, as the shell does after it has saved a pick.
fn show(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, config: &Config) {
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, cx| view.show(config, ThemeChoice::Auto, cx))).expect("the window is open");
    drawn(cx, handle);
}

/// Types into the field over the list, in place of what was there.
fn type_filter(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_computers_filter(text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str) {
    cx.update_window(handle, move |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse(name).expect("a key"), cx)).expect("the window is open");
    drawn(cx, handle);
}

fn in_the_filter(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> bool {
    cx.update_window(handle, |_, window, cx| view.read(cx).computers.filter.read(cx).focus.is_focused(window)).expect("the window is open")
}

/// The numbers, of the first `count` computers of the list, whose lines are drawn.
fn lines_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, count: usize) -> Vec<usize> {
    let boxes = drawn(cx, handle);
    (0..count).filter(|ix| boxes.has(&format!("machine-row-{ix}"))).collect()
}

#[gpui_kit::test]
fn the_field_stands_from_five_computers_counting_this_mac_and_not_before(cx: &mut TestAppContext) {
    {
        let (_guard, handle, _view) = settings_window(cx, Page::Computers, &computers(&["alpha", "bravo", "charlie"]));
        assert!(!drawn(cx, handle).has("machine-filter"), "four computers are a short list");
    }
    // The lock of the windows is let go before the next window is opened: a test that held both would wait for itself.
    let (_guard, handle, _view) = settings_window(cx, Page::Computers, &computers(&["alpha", "bravo", "charlie", "delta"]));
    assert!(drawn(cx, handle).has("machine-filter"), "with the four that were added, this Mac is the fifth");
}

#[gpui_kit::test]
fn what_is_typed_narrows_the_list_to_the_computers_whose_name_or_address_has_it_and_this_mac_stays(cx: &mut TestAppContext) {
    let mut config = computers(&["alpha", "bravo", "charlie", "delta"]);
    config.machines[3].host = "me@zulu.example".to_string();
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &config);
    assert_eq!(lines_drawn(cx, handle, 4), [0, 1, 2, 3], "nothing typed names every computer");
    type_filter(cx, handle, &view, "ra");
    assert_eq!(lines_drawn(cx, handle, 4), [1], "a part of the name");
    type_filter(cx, handle, &view, "ZULU");
    assert_eq!(lines_drawn(cx, handle, 4), [3], "a part of where ssh goes, whatever the case");
    type_filter(cx, handle, &view, "   ");
    assert_eq!(lines_drawn(cx, handle, 4), [0, 1, 2, 3], "spaces name no computer in particular");
    assert!(!drawn(cx, handle).has("machine-filter-none"), "and no line says that none is left");
    type_filter(cx, handle, &view, "nothing like it");
    assert_eq!(lines_drawn(cx, handle, 4), Vec::<usize>::new());
    let boxes = drawn(cx, handle);
    assert!(boxes.has("machine-filter-none"), "the list says that what was typed names no computer: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(boxes.has("machine-row-this-mac"), "this Mac is the person's own and is not narrowed away");
}

#[gpui_kit::test]
fn a_line_that_is_open_stays_open_and_keeps_its_own_number_while_the_list_is_narrowed(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &computers(&["alpha", "bravo", "charlie", "delta"]));
    let (picks, _listening) = listen(cx, &view);
    unfold(cx, handle, &view, "delta");
    type_filter(cx, handle, &view, "delt");
    assert_eq!(lines_drawn(cx, handle, 4), [3]);
    touch(cx, handle, &view, "machine-icon-3-bot");
    assert_eq!(*picks.borrow(), [Pick::ComputerIcons(vec!["delta=bot".to_string()])], "its pictures are its own, whatever place the narrowed list gives it");
}

#[gpui_kit::test]
fn escape_in_the_field_first_empties_it_then_leaves_it_and_the_settings_stay(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &computers(&["alpha", "bravo", "charlie", "delta"]));
    let closes = Rc::new(RefCell::new(0usize));
    let counted = closes.clone();
    let _closing = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if matches!(event, SettingsEvent::Close) {
                *counted.borrow_mut() += 1;
            }
        })
    });
    type_filter(cx, handle, &view, "bra");
    touch(cx, handle, &view, "machine-filter");
    assert!(in_the_filter(cx, handle, &view), "a press in the field puts the keyboard there");
    key(cx, handle, "/");
    assert!(in_the_filter(cx, handle, &view), "a slash in the field is the field's own and not the page's way to its search");
    key(cx, handle, "escape");
    let typed = cx.update(|cx| view.read(cx).computers.filter.read(cx).text().to_string());
    assert!(typed.is_empty() && in_the_filter(cx, handle, &view), "the first Escape empties the field and stays in it: {typed:?}");
    assert_eq!(lines_drawn(cx, handle, 4), [0, 1, 2, 3], "and the list is whole again");
    key(cx, handle, "escape");
    assert!(!in_the_filter(cx, handle, &view), "the second leaves the field");
    assert_eq!(*closes.borrow(), 0, "and the settings stay");
}

#[gpui_kit::test]
fn the_field_and_what_was_typed_in_it_are_gone_when_the_list_is_shorter_than_five(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &computers(&["alpha", "bravo", "charlie", "delta"]));
    type_filter(cx, handle, &view, "delta");
    assert_eq!(lines_drawn(cx, handle, 4), [3]);
    show(cx, handle, &view, &computers(&["alpha", "bravo", "charlie"]));
    assert_eq!(lines_drawn(cx, handle, 3), [0, 1, 2], "a list too short for the field is not narrowed by what the field held");
    assert!(!drawn(cx, handle).has("machine-filter"));
}

#[gpui_kit::test]
fn the_open_part_has_a_switch_for_the_list_of_the_tabs_and_a_press_hides_the_computer_and_a_second_lists_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Computers, &computers(&["devbox", "lab"]));
    let (picks, _listening) = listen(cx, &view);
    unfold(cx, handle, &view, "devbox");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("machine-shown-0") && !boxes.has("machine-shown-1"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("machine-shown-note-0"), "a computer that is listed has nothing to add to that");
    touch(cx, handle, &view, "machine-shown-0");
    assert_eq!(*picks.borrow(), [Pick::ComputersHidden(vec!["devbox".to_string()])]);
    let hidden = Config { computers_hidden: vec!["lab".to_string(), "devbox".to_string()], ..computers(&["devbox", "lab"]) };
    show(cx, handle, &view, &hidden);
    assert!(drawn(cx, handle).has("machine-shown-note-0"), "a computer that is left out says that it stays listed while a tab of it is open");
    touch(cx, handle, &view, "machine-shown-0");
    assert_eq!(picks.borrow().last(), Some(&Pick::ComputersHidden(vec!["lab".to_string()])), "a second press takes its name out and keeps the other's");
}
