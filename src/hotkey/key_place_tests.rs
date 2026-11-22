//! The recorder of a shortcut on a PC names the key that was pressed by where it sits (`press_in_hand`), as a Mac's does, and not by the character that the layout in use made of it:
//! the key that types `.` on the Russian layout sits where `/` does on a US keyboard, so the keys that it is are those of the slash. What a PC asks for a key (`RegisterHotKey`) is a number
//! that goes by the key and not by what it types, so a shortcut that was named by the character is a shortcut of another key than the one that was pressed.
//!
//! The keys that are down are the ones that the input state of the thread says (`GetKeyboardState`, which is what a handler of a key going down is answered from). A test is not told by the
//! keyboard of the person who runs it, and cannot press a key of it: `win32::keys_down` gives what a test says is down (`with_down`), and the call to the system is tried once, for real, by
//! a test of its own.

use super::*;
use std::cell::RefCell;

/// `VK_CONTROL` and `VK_MENU`: the keys held with the key.
const VK_CONTROL: u32 = 0x11;
const VK_MENU: u32 = 0x12;
/// The keys that Windows numbers for the place of a US keyboard's `/` and `.`.
const VK_OEM_2: u32 = 0xBF;
const VK_OEM_PERIOD: u32 = 0xBE;

thread_local! {
    /// The keys that the test on this thread says are down.
    static DOWN: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

/// What `win32::keys_down` gives in a test: the keys that `with_down` has put down on this thread, none outside it.
pub(super) fn pretended() -> Vec<u32> {
    DOWN.with(|down| down.borrow().clone())
}

/// Runs `body` with these virtual keys down in the input state that `press_in_hand` reads, and puts back what was there before.
pub(super) fn with_down<T>(down: &[u32], body: impl FnOnce() -> T) -> T {
    let before = DOWN.with(|state| state.replace(down.to_vec()));
    let result = body();
    DOWN.with(|state| *state.borrow_mut() = before);
    result
}

/// The key that types `.` on the Russian layout is the key at the place of the slash: the character that GPUI tells is `.`, and the keys that are down are Control, Alt and the slash's. The
/// shortcut that the recorder writes is the one of the key that was pressed, and the system is asked for the same keys when it is made.
#[test]
fn the_key_that_types_a_dot_on_the_russian_layout_is_recorded_as_the_slash_key_that_it_is() {
    let spec = with_down(&[VK_CONTROL, VK_MENU, VK_OEM_2], || spec_for_pressed(".", true, true, false, false));
    assert_eq!(spec, Ok("ctrl-alt-/".to_string()), "the key at the place of the slash, whatever it types");
    // And the letter of that layout that sits where the dot does is the dot's key, as it was.
    let spec = with_down(&[VK_CONTROL, VK_MENU, VK_OEM_PERIOD], || spec_for_pressed("\u{44e}", true, true, false, false));
    assert_eq!(spec, Ok("ctrl-alt-.".to_string()));
}

/// A press that is over by the time that it is looked at (no key is down) is told by the character, as before.
#[test]
fn a_press_with_no_key_down_is_told_by_the_character() {
    assert_eq!(with_down(&[], press_in_hand), None);
    assert_eq!(with_down(&[VK_CONTROL, VK_MENU], || spec_for_pressed(".", true, true, false, false)), Ok("ctrl-alt-.".to_string()));
}

/// What a test puts down is of the thread that put it, and goes when the call that put it is over.
#[test]
fn the_keys_that_a_test_puts_down_are_of_its_thread_and_of_its_call() {
    assert_eq!(pretended(), Vec::<u32>::new());
    with_down(&[VK_CONTROL], || {
        assert_eq!(pretended(), [VK_CONTROL]);
        let other = std::thread::spawn(pretended).join().unwrap();
        assert!(other.is_empty(), "another thread has the keys that it has: {other:?}");
        with_down(&[VK_OEM_2], || assert_eq!(pretended(), [VK_OEM_2]));
        assert_eq!(pretended(), [VK_CONTROL], "what was down before the inner call is down again after it");
    });
    assert!(pretended().is_empty());
}

/// The call to the system is made once for real: it gives the numbers of keys, and nothing is put into the keyboard.
#[test]
fn what_the_system_says_of_the_keys_is_a_list_of_the_numbers_of_keys() {
    let down = super::win32::keys_now();
    assert!(down.iter().all(|key| *key < 256), "{down:?}");
    assert!(down.windows(2).all(|pair| pair[0] < pair[1]), "each key once, in the order of its number: {down:?}");
}
