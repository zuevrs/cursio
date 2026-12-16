//! The keys that work from any program, held as a PC holds them (`Keys` over `Os`), tried against a stand-in of the system that is held to what `RegisterHotKey` does: it refuses keys that are
//! held already to every asker (another program, or this program under another number), it keeps two keys that are asked for under one number, and it writes down what it is asked, so that a test
//! can say what the program did to the system and not only what the system answered. What the program does that a system asked right is never asked (a number let go of that was not held, a
//! number asked for while it is held) is kept in `Registry::strays`, and every test ends by saying that there is none. Nothing here asks Windows for a key.
//!
//! The rules are in `pc.rs`, and `keep_tests` tries that a replacement keeps the old keys. These are the rest: the numbers that Windows is told for every key and every keys held with it, what the
//! recorder writes and the config reads back, keys that are asked for twice, a replacement that is refused, a key that is turned off and on, and a press that was posted before a change.

use super::*;
use crate::config::Config;
use crate::config_edit::{self, Pick, Shortcut};
use crate::hotkey::{parse, spec_for_press};
use std::cell::RefCell;

/// What the program asked of the system, in the order that it asked: the number, and the keys (the bits of what is held with the key, and the key).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Call {
    Register(i32, (u32, u32)),
    Unregister(i32),
}

/// The system. Its rules are those of `RegisterHotKey`: a key that is held is refused to every second asker, whoever it is and under whatever number, and a second ask under a number that is in use
/// is kept beside the first (so the program must never make one).
#[derive(Default)]
struct Registry {
    /// What the system holds for this program: the number that each was asked under, and the keys.
    held: Vec<(i32, (u32, u32))>,
    /// The keys that another program holds (Windows holds some of its own).
    others: Vec<(u32, u32)>,
    /// While it is set, every ask ends with this error: a system that is out of something, which is not a key that is taken.
    broken: Option<u32>,
    calls: Vec<Call>,
    /// What the program did that a system that is asked right is never asked.
    strays: Vec<String>,
}

impl Os for Registry {
    fn register(&mut self, id: i32, modifiers: u32, key: u32) -> Result<(), u32> {
        let chord = (modifiers, key);
        self.calls.push(Call::Register(id, chord));
        if let Some(error) = self.broken {
            return Err(error);
        }
        if self.others.contains(&chord) || self.held.iter().any(|(_, held)| *held == chord) {
            return Err(ALREADY_HELD);
        }
        if self.held.iter().any(|(held, _)| *held == id) {
            self.strays.push(format!("the number {id} was asked for while the system held it"));
        }
        self.held.push((id, chord));
        Ok(())
    }

    fn unregister(&mut self, id: i32) {
        self.calls.push(Call::Unregister(id));
        match self.held.iter().position(|(held, _)| *held == id) {
            Some(at) => {
                self.held.remove(at);
            }
            None => self.strays.push(format!("the number {id} was let go of while the system did not hold it")),
        }
    }
}

impl Registry {
    fn assert_clean(&self) {
        assert!(self.strays.is_empty(), "the program was wrong with the system: {:?}", self.strays);
    }
}

thread_local! {
    /// The callbacks that were called on this thread since the last press, by their tags.
    static CALLED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

/// A callback that says which one it is: a press (`true`) puts its tag down, and a key coming up puts nothing.
fn tagged<const TAG: usize>(down: bool) {
    if down {
        CALLED.with(|called| called.borrow_mut().push(TAG));
    }
}

/// Four callbacks to tell apart: the tag of each is its place.
const CALLBACKS: [fn(bool); 4] = [tagged::<0>, tagged::<1>, tagged::<2>, tagged::<3>];

/// A press of the key that the system numbers `id`, as the thread that listens for keys hears it: the tags of what was called, none where nobody's key has that number.
fn press(keys: &Keys<Registry>, id: usize) -> Vec<usize> {
    CALLED.with(|called| called.borrow_mut().clear());
    let found = keys.pressed(id);
    let called = CALLED.with(|called| called.take());
    assert_eq!(found, !called.is_empty(), "`pressed` says {found} for the number {id} and {called:?} was called");
    called
}

fn fresh() -> Keys<Registry> {
    Keys::new(Registry::default())
}

/// The shortcut that the config names, which must be one.
fn named(spec: &str) -> Hotkey {
    parse(spec).unwrap_or_else(|error| panic!("{spec}: {error}"))
}

/// What the system is asked for when the config names this shortcut: the bits of the keys held, and the key.
fn chord_of(spec: &str) -> (u32, u32) {
    let hotkey = named(spec);
    (modifier_bits(hotkey.modifiers), virtual_key(hotkey.code).unwrap_or_else(|| panic!("{spec} has no key of Windows")))
}

/// What a person is told when keys are held already.
const TAKEN: &str = "another program already uses that shortcut";

/// What a config says of a shortcut, read from the place of the file that holds it.
type Reads<T> = fn(&Config) -> T;

// ---- what Windows is told ---------------------------------------------------------------------------------------------------------

/// The numbers of Windows for the keys that are no letter, digit or function key, typed out from its own list of virtual keys and not read from the table that the code has: a table that is
/// checked against itself cannot tell two keys that are swapped, and the table of the code is only checked for no key twice.
const WINDOWS_NUMBERS: &[(&str, u32)] = &[
    ("minus", 0xBD),     // VK_OEM_MINUS
    ("=", 0xBB),         // VK_OEM_PLUS, which is the key of the equals sign and the plus sign alike
    ("[", 0xDB),         // VK_OEM_4
    ("]", 0xDD),         // VK_OEM_6
    ("'", 0xDE),         // VK_OEM_7
    (";", 0xBA),         // VK_OEM_1
    ("\\", 0xDC),        // VK_OEM_5
    (",", 0xBC),         // VK_OEM_COMMA
    ("/", 0xBF),         // VK_OEM_2
    (".", 0xBE),         // VK_OEM_PERIOD
    ("`", 0xC0),         // VK_OEM_3
    ("return", 0x0D),    // VK_RETURN
    ("tab", 0x09),       // VK_TAB
    ("space", 0x20),     // VK_SPACE
    ("backspace", 0x08), // VK_BACK
    ("escape", 0x1B),    // VK_ESCAPE
    ("home", 0x24),      // VK_HOME
    ("pageup", 0x21),    // VK_PRIOR
    ("delete", 0x2E),    // VK_DELETE
    ("end", 0x23),       // VK_END
    ("pagedown", 0x22),  // VK_NEXT
    ("left", 0x25),      // VK_LEFT
    ("up", 0x26),        // VK_UP
    ("right", 0x27),     // VK_RIGHT
    ("down", 0x28),      // VK_DOWN
];

#[test]
fn the_numbers_of_windows_for_the_keys_are_those_of_its_own_list_and_no_two_keys_are_swapped() {
    let code_of = |name: &str| KEYS.iter().find(|(known, ..)| *known == name).map(|(_, code, _)| *code).unwrap_or_else(|| panic!("{name} is not a key of the table"));
    let mut checked = 0;
    for (name, number) in WINDOWS_NUMBERS {
        assert_eq!(virtual_key(code_of(name)), Some(*number), "the key {name}");
        checked += 1;
    }
    // The letters are the numbers of their capitals, the digits those of their figures, and the function keys follow F1 (0x70).
    for (place, letter) in ('a'..='z').enumerate() {
        assert_eq!(virtual_key(code_of(&letter.to_string())), Some(0x41 + place as u32), "the key {letter}");
        checked += 1;
    }
    for (place, digit) in ('0'..='9').enumerate() {
        assert_eq!(virtual_key(code_of(&digit.to_string())), Some(0x30 + place as u32), "the key {digit}");
        checked += 1;
    }
    for number in 1..=20_u32 {
        assert_eq!(virtual_key(code_of(&format!("f{number}"))), Some(0x6F + number), "the key f{number}");
        checked += 1;
    }
    // Every key of the table was checked, so a key that is put in the table has its number written here too, where it is read by eye and not from the code that is tried.
    assert_eq!(checked, KEYS.len(), "a key of the table has no number here");
    // What the program answers to when another program holds the keys is the number that Windows ends `RegisterHotKey` with.
    assert_eq!(ALREADY_HELD, 1409, "ERROR_HOTKEY_ALREADY_REGISTERED");
}

#[test]
fn the_bits_of_the_keys_held_are_those_of_windows_and_no_other_bit_is_sent() {
    // MOD_CONTROL, MOD_ALT, MOD_SHIFT and MOD_WIN as `winuser.h` numbers them, with MOD_NOREPEAT (0x4000) on every one: a key held down is one press.
    let windows = [(CTRL, 0x0002_u32), (ALT, 0x0001), (SHIFT, 0x0004), (CMD, 0x0008)];
    for held in 0..16_u32 {
        let (mut modifiers, mut asked): (u32, u32) = (0, 0x4000);
        for (at, (bit, number)) in windows.iter().enumerate() {
            if held & (1 << at) != 0 {
                modifiers |= bit;
                asked |= number;
            }
        }
        assert_eq!(modifier_bits(modifiers), asked, "the keys {modifiers:#x}");
    }
    // What is none of the four (the caps lock bit of a Mac, its right-hand keys, the low byte that Carbon keeps for other things) is not asked of the system, which refuses a bit it does not know.
    assert_eq!(modifier_bits(0x0400 | 0x2000 | 0x00FF), 0x4000);
    let all = modifier_bits(CTRL | ALT | SHIFT | CMD);
    assert_eq!(all & !(0x0001 | 0x0002 | 0x0004 | 0x0008 | 0x4000), 0, "none of Carbon's own numbers goes to Windows as it is: {all:#x}");
}

/// The virtual keys of each key that is held with another, as the input state of a thread tells them (the key itself, the left one and the right one), with the bit of Carbon's that the table
/// calls it and the number that `RegisterHotKey` has for it: Control, Alt, Shift and the Windows key, in the order of the bits of `held` below.
const HELD_DOWN: [(u32, &[u32], u32); 4] = [
    (CTRL, &[0x11, 0xA2, 0xA3], 0x0002),
    (ALT, &[0x12, 0xA4, 0xA5], 0x0001),
    (SHIFT, &[0x10, 0xA0, 0xA1], 0x0004),
    (CMD, &[0x5B, 0x5C], 0x0008),
];

/// A key press as the recorder of a shortcut has it from the keys that are down, written to the config, read back from it, and asked of the system, for every key of the table and every set of keys
/// held with it, and each of the three ways that the held keys are told. What is asked of the system is what was pressed, and the combinations that would take typing from every program are the
/// ones that the recorder and the reader both refuse: Control or the Windows key is held, or the key is a function key, or it is Space with Alt alone (the one that launchers have).
#[test]
fn what_the_recorder_writes_for_the_keys_that_are_down_is_what_the_system_is_asked_for_when_it_is_read_back() {
    let (mut taken, mut refused) = (0, 0);
    for (name, code, _) in KEYS {
        let number = virtual_key(*code).unwrap_or_else(|| panic!("{name} has no key of Windows"));
        let function_key = name.len() > 1 && name.starts_with('f') && name[1..].chars().all(|c| c.is_ascii_digit());
        for held in 0..16_u32 {
            for hand in 0..3 {
                let mut down = vec![number];
                let (mut carbon, mut windows): (u32, u32) = (0, 0x4000);
                for (at, (bit, numbers, asked)) in HELD_DOWN.iter().enumerate() {
                    if held & (1 << at) != 0 {
                        down.push(numbers[hand % numbers.len()]);
                        carbon |= bit;
                        windows |= asked;
                    }
                }
                let pressed = press_from(&down).unwrap_or_else(|| panic!("{name} with {held:#b} down is no press"));
                let wanted = Press { code: *code, ctrl: held & 1 != 0, alt: held & 2 != 0, shift: held & 4 != 0, cmd: held & 8 != 0 };
                assert_eq!(pressed, wanted, "{name} with {held:#b} down, told by the {hand}th of its keys");
                let allowed = held & 0b1001 != 0 || function_key || (*name == "space" && held == 0b0010);
                match spec_for_press(pressed) {
                    Ok(spec) => {
                        assert!(allowed, "{spec} takes typing from every program and is let through");
                        let read = parse(&spec).unwrap_or_else(|error| panic!("{spec} is written and cannot be read: {error}"));
                        assert_eq!(read, Hotkey { code: *code, modifiers: carbon }, "{spec}");
                        assert_eq!((modifier_bits(read.modifiers), virtual_key(read.code)), (windows, Some(number)), "{spec}: the system is asked for the keys that were pressed");
                        taken += 1;
                    }
                    Err(_) => {
                        assert!(!allowed, "{name} with {held:#b} down is refused and is no key that takes typing");
                        refused += 1;
                    }
                }
            }
        }
    }
    assert!(taken > refused && refused > 0, "{taken} are taken and {refused} refused");
}

#[test]
fn a_shortcut_written_to_the_config_is_read_back_as_the_same_keys_for_every_key_of_the_table() {
    // Every shortcut that the settings write, each in the place of the file that it is written to and read from.
    let places: [(Shortcut, Reads<String>); 8] = [
        (Shortcut::Window, |config: &Config| config.hotkey.key.clone()),
        (Shortcut::Dictation, |config: &Config| config.voice.key.clone()),
        (Shortcut::Agents, |config: &Config| config.rail.key.clone()),
        (Shortcut::Region, |config: &Config| config.region.key.clone()),
        (Shortcut::NextWaiting, |config: &Config| config.next_waiting.clone()),
        (Shortcut::QuickEntry, |config: &Config| config.quick_entry.key.clone()),
        (Shortcut::Capture, |config: &Config| config.capture.key.clone()),
        (Shortcut::QuickTerminal, |config: &Config| config.quick_terminal.key.clone()),
    ];
    for (name, code, _) in KEYS {
        // The backslash and the quote of the table are written to a file that has its own way of quoting: the key is the one that was pressed all the same.
        let spec = spec_for_press(Press { code: *code, ctrl: true, alt: true, shift: false, cmd: false }).unwrap_or_else(|error| panic!("{name}: {error}"));
        let asked = named(&spec);
        for (which, read) in &places {
            let text = config_edit::apply("", &Pick::Shortcut(*which, Some(spec.clone())).changes()).unwrap_or_else(|error| panic!("{name}: {error}"));
            let config = Config::parse(&text).unwrap_or_else(|error| panic!("{name}: {error:?}\n{text}"));
            assert_eq!(read(&config), spec, "{name} for {which:?} is not read back as it was written:\n{text}");
            assert_eq!(parse(&read(&config)), Ok(asked), "{name} for {which:?}");
        }
    }
}

#[test]
fn a_shortcut_that_is_crossed_out_is_no_key_and_one_that_has_a_switch_of_its_own_keeps_its_key_to_come_back_with() {
    let written = |text: &str, which: Shortcut, key: Option<&str>| config_edit::apply(text, &Pick::Shortcut(which, key.map(str::to_string)).changes()).unwrap_or_else(|error| panic!("{which:?}: {error}"));
    let read = |text: &str| Config::parse(text).unwrap_or_else(|error| panic!("{error:?}\n{text}"));
    // The ones that are on by a key and off by none: crossed out, the key is the empty one.
    let by_a_key: [(Shortcut, Reads<String>); 5] = [
        (Shortcut::Agents, |config: &Config| config.rail.key.clone()),
        (Shortcut::NextWaiting, |config: &Config| config.next_waiting.clone()),
        (Shortcut::QuickEntry, |config: &Config| config.quick_entry.key.clone()),
        (Shortcut::Capture, |config: &Config| config.capture.key.clone()),
        (Shortcut::QuickTerminal, |config: &Config| config.quick_terminal.key.clone()),
    ];
    for (which, key_of) in by_a_key {
        let set = written("", which, Some("ctrl-alt-j"));
        assert_eq!(key_of(&read(&set)), "ctrl-alt-j", "{which:?}");
        let crossed = written(&set, which, None);
        assert_eq!(key_of(&read(&crossed)), "", "{which:?} is crossed out:\n{crossed}");
    }
    // The ones that have a switch: turned off, they keep the key, and the key is the one that comes back when they are turned on.
    let by_a_switch: [(Shortcut, Reads<(bool, String)>); 3] = [
        (Shortcut::Window, |config: &Config| (config.hotkey.enabled, config.hotkey.key.clone())),
        (Shortcut::Dictation, |config: &Config| (config.voice.enabled, config.voice.key.clone())),
        (Shortcut::Region, |config: &Config| (config.region.enabled, config.region.key.clone())),
    ];
    for (which, state_of) in by_a_switch {
        let on = written("", which, Some("ctrl-alt-j"));
        assert_eq!(state_of(&read(&on)), (true, "ctrl-alt-j".to_string()), "{which:?}:\n{on}");
        let off = written(&on, which, None);
        assert_eq!(state_of(&read(&off)), (false, "ctrl-alt-j".to_string()), "{which:?} is turned off:\n{off}");
        let back = written(&off, which, Some("ctrl-alt-j"));
        assert_eq!(state_of(&read(&back)), (true, "ctrl-alt-j".to_string()), "{which:?} is turned on again:\n{back}");
    }
}

#[test]
fn keys_that_would_take_typing_are_refused_by_the_reader_whatever_the_order_of_the_words_and_the_system_is_never_asked_for_them() {
    // Nothing held, Shift alone and Alt alone take the letters, digits and marks that a person types; the recorder says so in the same breath (`spec_for_press`).
    for spec in ["a", "shift-a", "alt-a", "alt-shift-a", "shift-alt-a", "1", "shift-1", "shift-space", "alt-return", "alt-shift-space", "shift-minus", "alt-left", "shift-delete"] {
        assert!(parse(spec).is_err(), "{spec} would take typing and is let through");
    }
    // A word that is no modifier here (the Windows key is `cmd`, and AltGr, Fn and the left and right sides of a key are not told apart), a modifier with no key, and a key that the table has not, are no shortcut.
    for spec in ["", "ctrl", "ctrl-alt", "ctrl-", "win-a", "windows-a", "altgr-a", "fn-a", "hyper-a", "lctrl-a", "rctrl-a", "ctrl-lalt-a", "ctrl-alt-f21", "ctrl-alt-nonsense", "ctrl-kp1"] {
        assert!(parse(spec).is_err(), "{spec:?} is read as a shortcut");
    }
    // Ctrl or the Windows key makes any key a shortcut, with the other words in any order and any spelling; a function key needs none; Alt with Space alone is the launchers' own.
    for spec in ["ctrl-a", "a-ctrl", "cmd-a", "super-a", "meta-shift-a", "control-alt-delete", "shift-cmd-1", "f1", "shift-f12", "alt-f4", "alt-space", "opt-space"] {
        // `a-ctrl` is no shortcut (the key comes last): the one in the list that is read in a way that a person does not mean.
        let read = parse(spec);
        assert_eq!(read.is_ok(), spec != "a-ctrl", "{spec}: {read:?}");
    }
    // What the system is asked for is the bits that were written and nothing that was not: Alt alone with Space is MOD_ALT, a function key alone is no bit at all, and every other key has Ctrl or the Windows key.
    assert_eq!(chord_of("alt-space"), (0x4001, 0x20));
    assert_eq!(chord_of("f12"), (0x4000, 0x7B));
    assert_eq!(chord_of("shift-f12"), (0x4004, 0x7B));
    assert_eq!(chord_of("cmd-shift-a"), (0x400C, 0x41));
    assert_eq!(chord_of("ctrl-alt-shift-cmd-a"), (0x400F, 0x41));
    assert_eq!(chord_of("ctrl-ctrl-a"), chord_of("ctrl-a"), "a key that is named twice is held once");
}

/// The other names that the config may call a key by, with the numbers of Windows typed out from its own list: a name that stood for another key would still stand for a key of the table.
const OTHER_NAMES: &[(&str, u32)] = &[
    ("enter", 0x0D),         // VK_RETURN
    ("esc", 0x1B),           // VK_ESCAPE
    ("backtick", 0xC0),      // VK_OEM_3
    ("grave", 0xC0),         // VK_OEM_3
    ("equal", 0xBB),         // VK_OEM_PLUS
    ("equals", 0xBB),        // VK_OEM_PLUS
    ("comma", 0xBC),         // VK_OEM_COMMA
    ("period", 0xBE),        // VK_OEM_PERIOD
    ("dot", 0xBE),           // VK_OEM_PERIOD
    ("slash", 0xBF),         // VK_OEM_2
    ("backslash", 0xDC),     // VK_OEM_5
    ("semicolon", 0xBA),     // VK_OEM_1
    ("quote", 0xDE),         // VK_OEM_7
    ("lbracket", 0xDB),      // VK_OEM_4
    ("rbracket", 0xDD),      // VK_OEM_6
    ("del", 0x2E),           // VK_DELETE
    ("forwarddelete", 0x2E), // VK_DELETE
    ("bksp", 0x08),          // VK_BACK
    ("pgup", 0x21),          // VK_PRIOR
    ("pgdn", 0x22),          // VK_NEXT
];

#[test]
fn every_other_name_of_a_key_asks_the_system_for_the_key_that_it_stands_for() {
    use crate::hotkey::ALIASES;
    for (alias, number) in OTHER_NAMES {
        assert!(ALIASES.iter().any(|(known, _)| known == alias), "{alias} is no other name of a key any more");
        assert_eq!(chord_of(&format!("ctrl-{alias}")), (0x4002, *number), "{alias}");
    }
    // No name stands for a key that the table has not, and none is a key of the table as well.
    for (alias, name) in ALIASES {
        assert!(KEYS.iter().any(|(known, ..)| known == name), "{alias} stands for {name}, which is no key of the table");
        assert!(KEYS.iter().all(|(known, ..)| known != alias), "{alias} is the name of a key of the table as well as another name of {name}");
    }
}

// ---- keys asked for twice -----------------------------------------------------------------------------------------------------------

#[test]
fn two_slots_that_ask_for_the_same_keys_have_them_once_however_the_keys_are_spelled() {
    let mut keys = fresh();
    let window = keys.register(Slot::Window, named("ctrl-alt-c"), CALLBACKS[0]).unwrap();
    // The ordinary case: another slot with keys of its own has them.
    keys.register(Slot::Rail, named("ctrl-alt-i"), CALLBACKS[1]).unwrap();
    for spelled in ["ctrl-alt-c", "control-option-c", "alt-ctrl-C", "Ctrl+Alt+C"] {
        assert_eq!(keys.register(Slot::QuickEntry, named(spelled), CALLBACKS[2]), Err(TAKEN.to_string()), "{spelled}");
    }
    assert_eq!(keys.os.held, [(1, chord_of("ctrl-alt-c")), (3, chord_of("ctrl-alt-i"))], "the system holds what it held, once");
    assert_eq!(press(&keys, Slot::Window as usize), [0]);
    assert_eq!(press(&keys, Slot::Rail as usize), [1]);
    assert!(press(&keys, Slot::QuickEntry as usize).is_empty(), "the slot that was refused has no key, and calls nothing");
    // The slot that holds them lets go; they are free for the slot that was refused, and the callback is the one that asked for them.
    keys.release(Slot::Window, window);
    keys.register(Slot::QuickEntry, named("ctrl-alt-c"), CALLBACKS[2]).unwrap();
    assert!(press(&keys, Slot::Window as usize).is_empty());
    assert_eq!(press(&keys, Slot::QuickEntry as usize), [2]);
    keys.os.assert_clean();
}

#[test]
fn the_same_keys_asked_for_again_by_the_slot_that_holds_them_are_no_duplicate_under_either_of_its_numbers() {
    let mut keys = fresh();
    keys.register(Slot::Window, named("ctrl-alt-c"), CALLBACKS[0]).unwrap();
    // Replaced once, the slot holds its keys under the other number: asked for again they are the slot's own, as under the first.
    keys.register(Slot::Window, named("ctrl-alt-w"), CALLBACKS[1]).unwrap();
    let asked = keys.os.calls.len();
    let again = keys.register(Slot::Window, named("control-option-w"), CALLBACKS[2]).expect("the keys that the slot holds are not another program's");
    assert_eq!(keys.os.calls.len(), asked, "the system holds them already, and would refuse them to a second asker");
    let other = Slot::Window as usize + SPACE;
    assert_eq!(press(&keys, other), [2], "the press goes to the callback that was given last");
    assert!(press(&keys, Slot::Window as usize).is_empty(), "and the number of the keys that were let go of is still nobody's");
    keys.release(Slot::Window, again);
    assert!(keys.os.held.is_empty());
    keys.os.assert_clean();
}

#[test]
fn two_slots_that_swap_their_keys_are_both_refused_and_keep_theirs_and_a_third_key_is_the_way_out() {
    let mut keys = fresh();
    keys.register(Slot::Window, named("ctrl-alt-c"), CALLBACKS[0]).unwrap();
    keys.register(Slot::Rail, named("ctrl-alt-i"), CALLBACKS[1]).unwrap();
    // Each asks for what the other holds: the system holds both, so both are refused, and the program is as it was.
    assert_eq!(keys.register(Slot::Window, named("ctrl-alt-i"), CALLBACKS[0]), Err(TAKEN.to_string()));
    assert_eq!(keys.register(Slot::Rail, named("ctrl-alt-c"), CALLBACKS[1]), Err(TAKEN.to_string()));
    assert_eq!(keys.os.held, [(1, chord_of("ctrl-alt-c")), (3, chord_of("ctrl-alt-i"))]);
    assert_eq!((press(&keys, Slot::Window as usize), press(&keys, Slot::Rail as usize)), (vec![0], vec![1]));
    // One of them moves to a third key, and the other has the key that is free now: the refusals leave nothing behind that would get in the way.
    keys.register(Slot::Window, named("ctrl-alt-w"), CALLBACKS[0]).unwrap();
    keys.register(Slot::Rail, named("ctrl-alt-c"), CALLBACKS[1]).unwrap();
    keys.register(Slot::Window, named("ctrl-alt-i"), CALLBACKS[0]).unwrap();
    let held: Vec<(u32, u32)> = keys.os.held.iter().map(|(_, chord)| *chord).collect();
    assert_eq!(held.len(), 2, "{:?}", keys.os.held);
    assert!(held.contains(&chord_of("ctrl-alt-c")) && held.contains(&chord_of("ctrl-alt-i")), "{held:?}");
    let slots: Vec<(usize, usize)> = [Slot::Window, Slot::Rail].iter().map(|slot| (*slot as usize, press(&keys, *slot as usize + SPACE).len() + press(&keys, *slot as usize).len())).collect();
    assert_eq!(slots, [(1, 1), (3, 1)], "each slot has one key and one number");
    keys.os.assert_clean();
}

// ---- a replacement that is refused ---------------------------------------------------------------------------------------------------

#[test]
fn a_replacement_that_the_system_refuses_for_any_reason_leaves_the_old_keys_held_and_working() {
    // The refusal that a person can mend (another program has the keys), and two of the system's own words: each is told, and none is kept.
    for error in [ALREADY_HELD, 87, 5] {
        let mut keys = fresh();
        let old = keys.register(Slot::Window, named("ctrl-alt-c"), CALLBACKS[0]).unwrap();
        keys.os.broken = Some(error);
        let told = keys.register(Slot::Window, named("ctrl-alt-w"), CALLBACKS[1]).unwrap_err();
        keys.os.broken = None;
        assert_eq!(told, refusal(error), "the person is told what the system said");
        if error == ALREADY_HELD {
            assert_eq!(told, TAKEN);
        } else {
            assert!(told.starts_with("Windows refused the shortcut ("), "{told}");
            assert!(!told.contains("os error"), "no number is told: {told}");
        }
        // The system holds the old keys under the slot's own number, was asked once for the new under the other, and let go of nothing.
        let other = Slot::Window as i32 + SPACE as i32;
        assert_eq!(keys.os.held, [(Slot::Window as i32, chord_of("ctrl-alt-c"))], "error {error}");
        assert_eq!(keys.os.calls, [Call::Register(1, chord_of("ctrl-alt-c")), Call::Register(other, chord_of("ctrl-alt-w"))], "error {error}");
        assert_eq!(press(&keys, Slot::Window as usize), [0], "the old keys still call what they called");
        assert!(press(&keys, other as usize).is_empty(), "the keys that were refused call nothing");
        // The registration that the slot has is the old one still: it lets go of the old keys, and the system holds nothing more.
        keys.release(Slot::Window, old);
        assert!(keys.os.held.is_empty(), "error {error}");
        assert!(press(&keys, Slot::Window as usize).is_empty());
        keys.os.assert_clean();
    }
}

#[test]
fn a_replacement_that_was_refused_is_had_when_it_is_asked_for_again_and_the_old_keys_go_after_it() {
    let mut keys = fresh();
    keys.register(Slot::Rail, named("ctrl-alt-i"), CALLBACKS[0]).unwrap();
    keys.os.others.push(chord_of("ctrl-alt-j"));
    assert_eq!(keys.register(Slot::Rail, named("ctrl-alt-j"), CALLBACKS[1]), Err(TAKEN.to_string()));
    // The other program lets go: the same ask is had, under the same other number as the one that was refused, and the old keys are let go of after.
    keys.os.others.clear();
    let new = keys.register(Slot::Rail, named("ctrl-alt-j"), CALLBACKS[1]).unwrap();
    let other = Slot::Rail as i32 + SPACE as i32;
    let (old_keys, new_keys) = (chord_of("ctrl-alt-i"), chord_of("ctrl-alt-j"));
    assert_eq!(keys.os.calls, [Call::Register(3, old_keys), Call::Register(other, new_keys), Call::Register(other, new_keys), Call::Unregister(3)]);
    assert_eq!(keys.os.held, [(other, new_keys)]);
    assert!(press(&keys, Slot::Rail as usize).is_empty(), "the number of the old keys is nobody's");
    assert_eq!(press(&keys, other as usize), [1]);
    // And once more: the slot's own number is free again, and is the one that is asked for.
    let again = keys.register(Slot::Rail, named("ctrl-alt-k"), CALLBACKS[2]).unwrap();
    assert_eq!(keys.os.calls[4..], [Call::Register(3, chord_of("ctrl-alt-k")), Call::Unregister(other)]);
    keys.release(Slot::Rail, new);
    assert_eq!(keys.os.held.len(), 1, "a registration that was replaced cannot let go of the one that replaced it");
    keys.release(Slot::Rail, again);
    assert!(keys.os.held.is_empty());
    keys.os.assert_clean();
}

#[test]
fn keys_that_windows_has_no_number_for_are_refused_before_the_system_is_asked_and_leave_the_slot_as_it_was() {
    let mut keys = fresh();
    let old = keys.register(Slot::Window, named("ctrl-alt-c"), CALLBACKS[0]).unwrap();
    let asked = keys.os.calls.len();
    // The key of the keypad, which the table does not have.
    let told = keys.register(Slot::Window, Hotkey { code: 0x7F, modifiers: CTRL }, CALLBACKS[1]);
    assert_eq!(told, Err("Windows has no such key".to_string()));
    assert_eq!(keys.os.calls.len(), asked, "nothing was asked of the system");
    assert_eq!(press(&keys, Slot::Window as usize), [0], "the old keys are the slot's still");
    keys.release(Slot::Window, old);
    assert!(keys.os.held.is_empty());
    keys.os.assert_clean();
}

#[test]
fn a_first_key_that_is_refused_leaves_nothing_and_is_had_when_it_is_asked_for_again() {
    let mut keys = fresh();
    keys.os.others.push(chord_of("ctrl-alt-c"));
    assert_eq!(keys.register(Slot::Window, named("ctrl-alt-c"), CALLBACKS[0]), Err(TAKEN.to_string()));
    assert!(keys.os.held.is_empty());
    assert!(press(&keys, Slot::Window as usize).is_empty(), "keys that were refused call nothing");
    keys.os.others.clear();
    let had = keys.register(Slot::Window, named("ctrl-alt-c"), CALLBACKS[0]).unwrap();
    // Nothing was held for the slot, so both asks are under its own number.
    assert_eq!(keys.os.calls, [Call::Register(1, chord_of("ctrl-alt-c")), Call::Register(1, chord_of("ctrl-alt-c"))]);
    assert_eq!(press(&keys, Slot::Window as usize), [0]);
    keys.release(Slot::Window, had);
    assert!(keys.os.held.is_empty());
    keys.os.assert_clean();
}

// ---- turned off and on ---------------------------------------------------------------------------------------------------------------

#[test]
fn a_key_that_is_turned_off_and_on_again_is_asked_of_the_system_again_and_works() {
    let mut keys = fresh();
    let window = keys.register(Slot::Window, named("ctrl-alt-c"), CALLBACKS[0]).unwrap();
    keys.register(Slot::Rail, named("ctrl-alt-i"), CALLBACKS[1]).unwrap();
    // Off: the keys are let go of at once, and the key of the other slot is not touched.
    keys.release(Slot::Window, window);
    assert_eq!(keys.os.held, [(Slot::Rail as i32, chord_of("ctrl-alt-i"))]);
    assert!(press(&keys, Slot::Window as usize).is_empty());
    assert_eq!(press(&keys, Slot::Rail as usize), [1]);
    // On again with the same keys: the slot holds nothing, so the system is asked for them, under the slot's own number, and they are had.
    let asked = keys.os.calls.len();
    let again = keys.register(Slot::Window, named("ctrl-alt-c"), CALLBACKS[2]).unwrap();
    assert_ne!(window, again);
    assert_eq!(keys.os.calls[asked..], [Call::Register(1, chord_of("ctrl-alt-c"))]);
    assert_eq!(press(&keys, Slot::Window as usize), [2], "the callback of now, and not the one of before");
    // The old registration lets go of the keys again, late: it holds nothing now, and takes nothing from the new one. The new one lets go once.
    keys.release(Slot::Window, window);
    assert_eq!(press(&keys, Slot::Window as usize), [2]);
    keys.release(Slot::Window, again);
    keys.release(Slot::Window, again);
    assert_eq!(keys.os.held, [(Slot::Rail as i32, chord_of("ctrl-alt-i"))]);
    assert_eq!(keys.os.calls.iter().filter(|call| **call == Call::Unregister(1)).count(), 2, "one let go for each time that the slot was on");
    keys.os.assert_clean();
}

#[test]
fn a_key_that_is_turned_on_with_other_keys_than_it_had_is_asked_for_under_its_own_number_whatever_it_held_before() {
    let mut keys = fresh();
    // The slot was moved once (to the other number) and then turned off: the next keys are the slot's own number again.
    keys.register(Slot::NextWaiting, named("ctrl-alt-n"), CALLBACKS[0]).unwrap();
    let moved = keys.register(Slot::NextWaiting, named("ctrl-alt-m"), CALLBACKS[1]).unwrap();
    keys.release(Slot::NextWaiting, moved);
    assert!(keys.os.held.is_empty());
    keys.register(Slot::NextWaiting, named("ctrl-alt-j"), CALLBACKS[2]).unwrap();
    assert_eq!(keys.os.held, [(Slot::NextWaiting as i32, chord_of("ctrl-alt-j"))]);
    assert_eq!(press(&keys, Slot::NextWaiting as usize), [2]);
    assert!(press(&keys, Slot::NextWaiting as usize + SPACE).is_empty());
    keys.os.assert_clean();
}

#[test]
fn a_key_that_another_program_takes_while_it_is_off_is_refused_when_it_is_turned_on_and_had_when_it_is_free() {
    let mut keys = fresh();
    let first = keys.register(Slot::QuickEntry, named("ctrl-alt-q"), CALLBACKS[0]).unwrap();
    keys.release(Slot::QuickEntry, first);
    keys.os.others.push(chord_of("ctrl-alt-q"));
    // A refusal leaves no trace, so the second ask is as the first.
    for _ in 0..2 {
        assert_eq!(keys.register(Slot::QuickEntry, named("ctrl-alt-q"), CALLBACKS[1]), Err(TAKEN.to_string()));
        assert!(keys.os.held.is_empty());
        assert!(press(&keys, Slot::QuickEntry as usize).is_empty());
    }
    keys.os.others.clear();
    keys.register(Slot::QuickEntry, named("ctrl-alt-q"), CALLBACKS[1]).unwrap();
    assert_eq!(press(&keys, Slot::QuickEntry as usize), [1]);
    keys.os.assert_clean();
}

/// The three that work from any program, as a config names them: the slot, the callback that it is given (its place in the list), and the shortcut of each that is on. Show Cursio is on by its own
/// switch, and the others by having a key.
fn the_three_of(config: &Config) -> Vec<(Slot, usize, String)> {
    let mut on = Vec::new();
    if config.hotkey.enabled {
        on.push((Slot::Window, 0, config.hotkey.key.clone()));
    }
    for (slot, callback, key) in [(Slot::Rail, 1, &config.rail.key), (Slot::QuickEntry, 2, &config.quick_entry.key)] {
        if !key.trim().is_empty() {
            on.push((slot, callback, key.clone()));
        }
    }
    on
}

/// The keys that a config names put on the system as the window puts them (`Shell::register_place_keys`): each is asked for while the keys it replaces are held, a key that is refused leaves the slot
/// with the old one, and the keys that are not wanted any more are let go of once the others are had. What is told of the keys that were refused comes back.
fn put_in_place(keys: &mut Keys<Registry>, had: &mut Vec<(Slot, u64)>, config: &Config) -> Vec<String> {
    let mut old = std::mem::take(had);
    let mut told = Vec::new();
    for (slot, callback, spec) in the_three_of(config) {
        match keys.register(slot, named(&spec), CALLBACKS[callback]) {
            Ok(which) => had.push((slot, which)),
            Err(error) => {
                told.push(error);
                if let Some(at) = old.iter().position(|(was, _)| *was == slot) {
                    had.push(old.remove(at));
                }
            }
        }
    }
    for (slot, which) in old {
        keys.release(slot, which);
    }
    told
}

#[test]
fn the_switch_of_the_page_lets_go_of_the_three_keys_and_asks_for_them_again_and_the_key_of_the_person_is_the_one_that_comes_back() {
    let apply = |text: &str, pick: Pick| config_edit::apply(text, &pick.changes()).unwrap_or_else(|error| panic!("{error}"));
    let read = |text: &str| Config::parse(text).unwrap_or_else(|error| panic!("{error:?}\n{text}"));
    let (window, rail, quick) = (Slot::Window as usize, Slot::Rail as usize, Slot::QuickEntry as usize);
    let (mut keys, mut had) = (fresh(), Vec::new());
    // Off from the start (as a PC's file is): nothing is asked of the system.
    let off = apply("", Pick::PcKeys(false));
    assert!(put_in_place(&mut keys, &mut had, &read(&off)).is_empty());
    assert!(keys.os.calls.is_empty() && had.is_empty(), "{:?}", keys.os.calls);
    // On: the three are had, one number each, and no one of them is refused by another.
    let on = apply(&off, Pick::PcKeys(true));
    assert!(put_in_place(&mut keys, &mut had, &read(&on)).is_empty());
    assert_eq!(keys.os.held, [(1, chord_of("ctrl-alt-c")), (3, chord_of("ctrl-alt-i")), (6, chord_of("ctrl-alt-q"))]);
    assert_eq!((press(&keys, window), press(&keys, rail), press(&keys, quick)), (vec![0], vec![1], vec![2]));
    // Off again: all three are let go of, and a press that was posted before is late.
    let off = apply(&on, Pick::PcKeys(false));
    assert!(put_in_place(&mut keys, &mut had, &read(&off)).is_empty());
    assert!(keys.os.held.is_empty() && had.is_empty(), "{:?}", keys.os.held);
    assert_eq!((press(&keys, window), press(&keys, rail), press(&keys, quick)), (vec![], vec![], vec![]));
    // On again: the system is asked for each as the first time, and has them.
    let calls = keys.os.calls.len();
    let on = apply(&off, Pick::PcKeys(true));
    assert!(put_in_place(&mut keys, &mut had, &read(&on)).is_empty());
    assert_eq!(keys.os.calls[calls..], [Call::Register(1, chord_of("ctrl-alt-c")), Call::Register(3, chord_of("ctrl-alt-i")), Call::Register(6, chord_of("ctrl-alt-q"))]);
    assert_eq!((press(&keys, window), press(&keys, rail), press(&keys, quick)), (vec![0], vec![1], vec![2]));
    // The person chooses a key for Show Cursio: it replaces the one that is held, and the switch turns that shortcut off and on again without writing its key over theirs.
    let own = apply(&on, Pick::Shortcut(Shortcut::Window, Some("ctrl-alt-j".to_string())));
    assert!(put_in_place(&mut keys, &mut had, &read(&own)).is_empty());
    assert_eq!(keys.os.held.len(), 3);
    assert!(keys.os.held.contains(&(window as i32 + SPACE as i32, chord_of("ctrl-alt-j"))), "{:?}", keys.os.held);
    let off = apply(&own, Pick::PcKeys(false));
    put_in_place(&mut keys, &mut had, &read(&off));
    assert!(keys.os.held.is_empty());
    let back = apply(&off, Pick::PcKeys(true));
    assert!(put_in_place(&mut keys, &mut had, &read(&back)).is_empty());
    assert!(keys.os.held.contains(&(window as i32, chord_of("ctrl-alt-j"))), "the key that the person chose comes back, under the number of a slot that held nothing: {:?}", keys.os.held);
    assert_eq!(press(&keys, window), [0]);
    // Another program holds the key that the bar is moved to: the refusal is told, the bar keeps the key that it had, and the other two are had as they were.
    keys.os.others.push(chord_of("ctrl-alt-e"));
    let moved = apply(&back, Pick::Shortcut(Shortcut::QuickEntry, Some("ctrl-alt-e".to_string())));
    assert_eq!(put_in_place(&mut keys, &mut had, &read(&moved)), [TAKEN.to_string()]);
    assert_eq!((press(&keys, window), press(&keys, rail), press(&keys, quick)), (vec![0], vec![1], vec![2]));
    // The other program lets go of it, and the next time that the keys are put in place the bar has it, under the number that its old key was not asked under.
    keys.os.others.clear();
    assert!(put_in_place(&mut keys, &mut had, &read(&moved)).is_empty());
    assert_eq!(press(&keys, quick + SPACE), [2]);
    assert!(press(&keys, quick).is_empty());
    assert_eq!(keys.os.held.len(), 3, "{:?}", keys.os.held);
    keys.os.assert_clean();
}

// ---- a press that was posted before a change ---------------------------------------------------------------------------------------------

#[test]
fn a_press_that_was_posted_before_the_keys_were_changed_calls_nothing_and_the_new_keys_call_the_new_callback() {
    let mut keys = fresh();
    keys.register(Slot::NextWaiting, named("ctrl-alt-n"), CALLBACKS[0]).unwrap();
    let before = Slot::NextWaiting as usize;
    assert_eq!(press(&keys, before), [0], "the ordinary press of keys that nobody has changed");
    // The keys are changed: a press of the old keys that the system had posted already says the number of the old keys, which are no more the slot's.
    keys.register(Slot::NextWaiting, named("ctrl-alt-m"), CALLBACKS[1]).unwrap();
    assert!(press(&keys, before).is_empty(), "a press posted for the old keys calls nothing");
    let now = before + SPACE;
    assert_eq!(press(&keys, now), [1], "and the new keys call what was given with them");
    // Changed again, the slot comes back to its own number; the number that the keys of a moment ago had is nobody's.
    keys.register(Slot::NextWaiting, named("ctrl-alt-j"), CALLBACKS[2]).unwrap();
    assert!(press(&keys, now).is_empty());
    assert_eq!(press(&keys, before), [2]);
    // Of the same keys given a new callback, the press goes to the new one alone.
    keys.register(Slot::NextWaiting, named("ctrl-alt-j"), CALLBACKS[3]).unwrap();
    assert_eq!(press(&keys, before), [3]);
    keys.os.assert_clean();
}

#[test]
fn a_press_that_was_posted_for_a_key_that_is_let_go_of_or_for_a_number_that_is_none_calls_nothing() {
    let mut keys = fresh();
    let window = keys.register(Slot::Window, named("ctrl-alt-c"), CALLBACKS[0]).unwrap();
    keys.register(Slot::Rail, named("ctrl-alt-i"), CALLBACKS[1]).unwrap();
    keys.release(Slot::Window, window);
    assert!(press(&keys, Slot::Window as usize).is_empty(), "the keys were let go of, and the press that was posted before is late");
    assert_eq!(press(&keys, Slot::Rail as usize), [1], "the key that was not let go of is called as before");
    // A number that is no one's, whatever it says: none, the number just above the last slot's, the same number a turn later, and the largest there is.
    for id in [0, SPACE, 2 * SPACE, Slot::Rail as usize + 2 * SPACE, 99, usize::MAX] {
        assert!(press(&keys, id).is_empty(), "the number {id}");
    }
    keys.os.assert_clean();
}

#[test]
fn every_slot_holds_a_key_replaces_it_and_lets_go_of_it_under_numbers_of_its_own() {
    let mut keys = fresh();
    let letters: Vec<char> = ('a'..='z').collect();
    let mut first = Vec::new();
    for (at, slot) in SLOTS.iter().enumerate() {
        let spec = format!("ctrl-alt-{}", letters[at]);
        first.push(keys.register(*slot, named(&spec), CALLBACKS[at % CALLBACKS.len()]).unwrap_or_else(|error| panic!("{slot:?}: {error}")));
    }
    assert_eq!(keys.os.held.len(), SLOTS.len());
    for (at, slot) in SLOTS.iter().enumerate() {
        assert_eq!(press(&keys, *slot as usize), [at % CALLBACKS.len()], "{slot:?} under its own number");
    }
    // Replaced, each is asked for under the number that is SPACE above its own, and the number that it had is nobody's.
    let mut second = Vec::new();
    for (at, slot) in SLOTS.iter().enumerate() {
        let spec = format!("ctrl-shift-{}", letters[at]);
        second.push(keys.register(*slot, named(&spec), CALLBACKS[(at + 1) % CALLBACKS.len()]).unwrap_or_else(|error| panic!("{slot:?}: {error}")));
    }
    let mut numbers: Vec<i32> = keys.os.held.iter().map(|(id, _)| *id).collect();
    numbers.sort_unstable();
    numbers.dedup();
    assert_eq!(numbers.len(), SLOTS.len(), "no two keys have one number: {numbers:?}");
    for (at, slot) in SLOTS.iter().enumerate() {
        assert!(press(&keys, *slot as usize).is_empty(), "{slot:?}: the old number is nobody's");
        assert_eq!(press(&keys, *slot as usize + SPACE), [(at + 1) % CALLBACKS.len()], "{slot:?} under the other number");
    }
    // The first registrations are dropped late, all of them: they leave the second ones where they are. Then the second let go of one by one, and nothing is left.
    for (slot, which) in SLOTS.iter().zip(&first) {
        keys.release(*slot, *which);
    }
    assert_eq!(keys.os.held.len(), SLOTS.len());
    for (slot, which) in SLOTS.iter().zip(&second) {
        keys.release(*slot, *which);
    }
    assert!(keys.os.held.is_empty());
    keys.os.assert_clean();
}

// ---- any order -----------------------------------------------------------------------------------------------------------------------

/// A small source of numbers that is always the same for a seed, so that a walk that fails is run again as it was.
struct Dice(u64);

impl Dice {
    fn below(&mut self, count: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % count as u64) as usize
    }
}

/// The slots that a walk uses: the lowest number, the highest, and some between.
const WALKED: [Slot; 5] = [Slot::Window, Slot::Rail, Slot::QuickEntry, Slot::Tile9, Slot::QuickTerminal];

/// The keys that a walk asks for, as the config writes them: each is a shortcut that `parse` lets through, and no two are the same keys.
const POOL: [&str; 6] = ["ctrl-alt-c", "ctrl-alt-w", "ctrl-alt-i", "ctrl-shift-space", "cmd-return", "f12"];

/// What a slot holds, as the walk keeps count of it.
#[derive(Clone, Copy)]
struct Mine {
    /// Which of `POOL`.
    chord: usize,
    /// Which of `CALLBACKS`.
    callback: usize,
    which: u64,
}

/// The program and the system, with what each ought to hold kept apart from both.
struct Account {
    keys: Keys<Registry>,
    mine: [Option<Mine>; 5],
    /// Every registration that each slot was ever given, so that an old one can be let go of late.
    issued: [Vec<u64>; 5],
    /// Which of `POOL` other programs hold.
    others: Vec<usize>,
}

impl Account {
    fn new() -> Self {
        Account { keys: fresh(), mine: [None; 5], issued: Default::default(), others: Vec::new() }
    }

    /// Asks for keys for a slot, with the system failing or not, and says what the answer ought to be from what is held.
    fn ask(&mut self, at: usize, chord: usize, callback: usize, failing: Option<u32>) {
        let before = self.keys.os.calls.len();
        self.keys.os.broken = failing;
        let told = self.keys.register(WALKED[at], named(POOL[chord]), CALLBACKS[callback]);
        self.keys.os.broken = None;
        let same = self.mine[at].is_some_and(|held| held.chord == chord);
        let elsewhere = self.mine.iter().enumerate().any(|(other, held)| other != at && held.is_some_and(|held| held.chord == chord));
        let expected = if same {
            Ok(())
        } else if let Some(error) = failing {
            Err(refusal(error))
        } else if elsewhere || self.others.contains(&chord) {
            Err(refusal(ALREADY_HELD))
        } else {
            Ok(())
        };
        match (told, expected) {
            (Ok(which), Ok(())) => {
                self.mine[at] = Some(Mine { chord, callback, which });
                self.issued[at].push(which);
                assert_eq!(self.keys.os.calls.len() > before, !same, "the system is asked for keys that the slot does not hold, and for no others");
            }
            (Err(said), Err(wanted)) => assert_eq!(said, wanted),
            (told, expected) => panic!("{:?} asked for {}: told {told:?}, and ought to be {expected:?}", WALKED[at], POOL[chord]),
        }
    }

    /// A registration is let go of: the slot's own, or an old one that is no more the slot's.
    fn let_go(&mut self, at: usize, which: u64) {
        self.keys.release(WALKED[at], which);
        if self.mine[at].is_some_and(|held| held.which == which) {
            self.mine[at] = None;
        }
    }

    /// Another program takes keys that nobody here holds.
    fn other_takes(&mut self, chord: usize) {
        if self.others.contains(&chord) || self.mine.iter().flatten().any(|held| held.chord == chord) {
            return;
        }
        self.others.push(chord);
        self.keys.os.others.push(chord_of(POOL[chord]));
    }

    /// Another program lets go of one of the keys that it holds.
    fn other_lets_go(&mut self, which: usize) {
        if self.others.is_empty() {
            return;
        }
        let chord = self.others.remove(which % self.others.len());
        self.keys.os.others.retain(|held| *held != chord_of(POOL[chord]));
    }

    /// What the system holds is what the slots hold, and a press of any number calls the callback of the keys that hold it and nothing where none does.
    fn check(&self, doing: &str) {
        let registry = &self.keys.os;
        registry.assert_clean();
        let slots = self.mine.iter().flatten().count();
        assert_eq!(registry.held.len(), slots, "{doing}: the system holds {:?} and the slots hold {slots} keys", registry.held);
        for id in 0..3 * SPACE {
            let held = registry.held.iter().find(|(number, _)| *number == id as i32).map(|(_, chord)| *chord);
            let called = press(&self.keys, id);
            let Some(chord) = held else {
                assert!(called.is_empty(), "{doing}: the number {id} is nobody's and calls {called:?}");
                continue;
            };
            let Some(at) = WALKED.iter().position(|walked| *walked as usize == id % SPACE) else {
                panic!("{doing}: the system holds the number {id}, which is no slot of the walk's");
            };
            let Some(mine) = self.mine[at] else {
                panic!("{doing}: the system holds the number {id} for {:?}, which holds nothing", WALKED[at]);
            };
            assert_eq!(chord, chord_of(POOL[mine.chord]), "{doing}: the keys under the number {id}");
            assert_eq!(called, [mine.callback], "{doing}: the press of the number {id}");
        }
    }
}

#[test]
fn any_order_of_asks_let_gos_and_other_programs_leaves_the_system_holding_what_the_slots_hold() {
    for seed in 1..=8_u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut account = Account::new();
        for step in 0..600 {
            let doing = match dice.below(12) {
                0..=5 => {
                    let (at, chord, callback) = (dice.below(WALKED.len()), dice.below(POOL.len()), dice.below(CALLBACKS.len()));
                    account.ask(at, chord, callback, None);
                    format!("{:?} asks for {}", WALKED[at], POOL[chord])
                }
                6 | 7 => {
                    let at = dice.below(WALKED.len());
                    match account.mine[at] {
                        Some(held) => {
                            account.let_go(at, held.which);
                            format!("{:?} lets go of its keys", WALKED[at])
                        }
                        None => format!("{:?} has none to let go of", WALKED[at]),
                    }
                }
                8 => {
                    // A registration of the slot's that may be an old one: dropped late, as the shell drops what it replaced.
                    let at = dice.below(WALKED.len());
                    match account.issued[at].get(dice.below(account.issued[at].len().max(1))).copied() {
                        Some(which) => {
                            account.let_go(at, which);
                            format!("{:?} lets go of the registration {which}", WALKED[at])
                        }
                        None => format!("{:?} was given none yet", WALKED[at]),
                    }
                }
                9 => {
                    let chord = dice.below(POOL.len());
                    account.other_takes(chord);
                    format!("another program takes {}", POOL[chord])
                }
                10 => {
                    let which = dice.below(POOL.len());
                    account.other_lets_go(which);
                    "another program lets go of a key".to_string()
                }
                _ => {
                    let (at, chord, callback) = (dice.below(WALKED.len()), dice.below(POOL.len()), dice.below(CALLBACKS.len()));
                    account.ask(at, chord, callback, Some(87));
                    format!("{:?} asks for {} of a system that fails", WALKED[at], POOL[chord])
                }
            };
            account.check(&format!("seed {seed}, step {step}: {doing}"));
        }
    }
}
