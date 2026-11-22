//! The keys that work from any program when one of them is changed (`Shell::register_place_keys`): the new keys are asked of the system while the old ones are still held, and when the
//! system refuses the new (another program has them) the slot keeps the old, with the word that says so, and is not left with no key at all.

use super::*;

fn problems(cx: &mut TestAppContext, o: &Opened) -> Vec<String> {
    o.shell.read_with(cx, |shell, _| shell.problems())
}

#[gpui_kit::test]
fn a_key_that_is_refused_for_a_replacement_leaves_the_old_one_held_and_the_refusal_is_told(cx: &mut TestAppContext) {
    let o = opened(cx, with_the_keys_on(Config::default()));
    as_a_pc(|| put_in_place(cx, &o));
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.place.keys.len()), 3, "the window's key, the agents' key and the bar's are had");

    // The person chooses Ctrl+Alt+W for the window, and another program has it.
    HELD_BY_ANOTHER.with(|held| held.borrow_mut().push(hotkey::Slot::Window));
    let before = logged().len();
    as_a_pc(|| change(cx, &o, |config| config.hotkey.key = "ctrl-alt-w".to_string()));
    let after = logged().split_off(before);

    assert!(after.contains(&"key of Window: Ctrl+Alt+W".to_string()), "the new key is asked for: {after:?}");
    assert!(!after.contains(&"let go of the key of the window".to_string()), "the key that the window has is not let go of for a key that was refused: {after:?}");
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.place.keys.len()), 3, "the three keys are still held: {after:?}");
    let said = problems(cx, &o);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("Show Cursio: Ctrl+Alt+W is not available: another program already uses that shortcut"), "the refusal is told with its name and why: {said:?}");
    assert!(said[0].contains("Ctrl+Alt+C"), "and the word says which keys the window has still: {said:?}");

    // The other program lets go of the keys: the next change has them, the old keys are let go of once the new are had, and nothing is told any more.
    HELD_BY_ANOTHER.with(|held| held.borrow_mut().clear());
    let before = logged().len();
    as_a_pc(|| change(cx, &o, |_| {}));
    let after = logged().split_off(before);
    let asked = after.iter().position(|line| line == "key of Window: Ctrl+Alt+W").expect("the key is asked for again");
    let let_go = after.iter().position(|line| line == "let go of the key of the window");
    assert!(let_go.is_none_or(|let_go| asked < let_go), "the old keys are let go of after the new are had: {after:?}");
    assert!(problems(cx, &o).is_empty(), "a key that is free is had, and no word is left of the one that was not");
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.place.keys.len()), 3);
}

#[gpui_kit::test]
fn a_key_that_replaces_another_is_asked_for_before_the_old_one_is_let_go_of(cx: &mut TestAppContext) {
    let o = opened(cx, with_the_keys_on(Config::default()));
    as_a_pc(|| put_in_place(cx, &o));
    let before = logged().len();
    as_a_pc(|| change(cx, &o, |config| config.hotkey.key = "ctrl-alt-w".to_string()));
    let after = logged().split_off(before);
    let asked = after.iter().position(|line| line == "key of Window: Ctrl+Alt+W").expect("the new key is asked for");
    let let_go = after.iter().position(|line| line == "let go of the key of the window").expect("and the old one is let go of");
    assert!(asked < let_go, "the system is asked for the new keys while it holds the old: {after:?}");
    assert!(problems(cx, &o).is_empty());
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.place.keys.len()), 3);
}

/// A key that is turned off, or is no key, is not kept for the sake of a replacement that is not asked for: the setting is what the person wants, and the old key is let go of.
#[gpui_kit::test]
fn a_key_that_is_turned_off_is_let_go_of_and_not_kept(cx: &mut TestAppContext) {
    let o = opened(cx, with_the_keys_on(Config::default()));
    as_a_pc(|| put_in_place(cx, &o));
    as_a_pc(|| change(cx, &o, |config| config.hotkey.enabled = false));
    assert!(logged().contains(&"let go of the key of the window".to_string()), "{:?}", logged());
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.place.keys.len()), 2);
    as_a_pc(|| change(cx, &o, |config| {
        config.hotkey.enabled = true;
        config.hotkey.key = "ctrl-alt-nonsense".to_string();
    }));
    let said = problems(cx, &o);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("Show Cursio: the shortcut in the settings is not valid"), "{said:?}");
    assert_eq!(o.shell.read_with(cx, |shell, _| shell.place.keys.len()), 2, "no key is asked for a key that is not one");
}
