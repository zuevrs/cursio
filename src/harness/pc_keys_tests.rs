//! What `cmd` means in a script on a PC: the host's secondary key, Control, for a held modifier (`click X Y cmd`), and for a key (`key cmd-t`) the chord that the same command of the window has there.

use super::{as_pressed, held_keys, host_keys_of};
use crate::keymap::chord::Chord;
use crate::keymap::table::ROWS;
use crate::keymap::windows::{ENTRIES, Plan, as_a_pc};
use gpui_kit::Keystroke;

#[test]
fn a_script_that_says_cmd_presses_control_on_a_pc() {
    as_a_pc(|| {
        // Mended to the new fact (fix452): this pin said `ctrl-t`, which binds nothing on a PC, where a command takes Control WITH Shift: New Tab is `ctrl-shift-t`.
        assert_eq!(host_keys_of("cmd-t"), "ctrl-shift-t", "the shortcut that a Mac calls Command-T is New Tab's own on a PC");
        assert_eq!(host_keys_of("cmd-shift-p"), "ctrl-shift-p", "the words after the first stay as they are");
        assert_eq!(host_keys_of("cmd-shift-\\"), "ctrl-shift-\\", "a key that is a sign stays itself");
        assert_eq!(host_keys_of("cmd--"), "ctrl--", "the minus key after the modifier is kept");
        // Mended to the new fact (fix452): `cmd-k` is Clear screen in a pane and the palette's key in a Thread, `ctrl-shift-k` on a PC, where `ctrl-k` is a shell's kill-line.
        assert_eq!(host_keys_of("CMD-k"), "ctrl-shift-k", "the spelling of the modifier's case does not matter, as the kit reads it");
        // Mended to the new fact again: `cmd-z` is Undo the last archive on a Mac now, a command with no key on a PC, so it is one of the chords that a field reads by hand.
        assert_eq!(host_keys_of("CMD-z"), "ctrl-z", "the same for a chord that a field reads by hand: it is the field's own, and the secondary key is Control");
        assert_eq!(host_keys_of("ctrl-c"), "ctrl-c", "a script that names Control means Control");
        assert_eq!(host_keys_of("escape"), "escape", "a key with no modifier is left alone");
        assert!(held_keys("400 300 cmd").control, "a click with the secondary key held is a Control click on a PC");
        assert!(!held_keys("400 300 cmd").platform, "and the Windows key is not held");
    });
}

#[test]
fn a_script_that_says_cmd_presses_command_on_a_mac_and_in_the_windows_own_tests() {
    assert_eq!(host_keys_of("cmd-t"), "cmd-t", "the window's own tests press the Mac's keys and pin what the table says of them");
    assert!(held_keys("400 300 cmd").platform);
    assert!(!held_keys("400 300 cmd").control);
}

/// Every chord with `cmd` in it that a script of the end-to-end suite presses with `key`, one of each, as the suite stood on 2026-11-16 (the words are cleaned of the shell's quotes and
/// of the `\n` that a printf left after them). A script is written once for every host, so these are the Mac's words and a PC has to answer each with a chord that it binds.
const PRESSED_BY_SCRIPTS: &[&str] = &[
    "alt-cmd-c", "alt-cmd-left", "alt-cmd-n", "alt-cmd-right", "alt-cmd-s", "alt-cmd-t", "alt-cmd-w", "alt-shift-cmd-left",
    "cmd-,", "cmd--", "cmd-.", "cmd-0", "cmd-1", "cmd-2", "cmd-3", "cmd-4", "cmd-5", "cmd-6", "cmd-7", "cmd-9", "cmd-;", "cmd-=", "cmd-[", "cmd-]",
    "cmd-a", "cmd-alt--", "cmd-alt-0", "cmd-alt-=", "cmd-alt-[", "cmd-alt-]", "cmd-alt-c", "cmd-alt-f", "cmd-alt-j", "cmd-alt-l", "cmd-alt-left", "cmd-alt-n",
    "cmd-alt-p", "cmd-alt-right", "cmd-alt-s", "cmd-alt-t", "cmd-alt-v",
    "cmd-b", "cmd-backspace", "cmd-c", "cmd-ctrl-left", "cmd-d", "cmd-down", "cmd-enter", "cmd-f", "cmd-g", "cmd-j", "cmd-l", "cmd-left", "cmd-o", "cmd-p", "cmd-r",
    "cmd-shift-[", "cmd-shift-\\", "cmd-shift-]", "cmd-shift-a", "cmd-shift-b", "cmd-shift-c", "cmd-shift-d", "cmd-shift-down", "cmd-shift-enter", "cmd-shift-l",
    "cmd-shift-p", "cmd-shift-r", "cmd-shift-s", "cmd-shift-t", "cmd-shift-up", "cmd-shift-v", "cmd-shift-z",
    "cmd-t", "cmd-up", "cmd-v", "cmd-w", "cmd-z", "ctrl-cmd-p", "ctrl-cmd-t", "shift-cmd-space",
];

/// The chords that a command of the table has in a pane or in the main window and that something else reads by hand with the secondary key on a PC: a field (Select
/// all, Copy, Paste), a pane's Control-C and Control-V (`keymap::windows::press`), the Settings page's search, and the palette's split and a Thread's send (Command-Return, which the table gave
/// `Split pane best fit` in a terminal pane; mended to the new fact, it was four chords), and the Undo of a field (Command-Z, which the table gave `Undo the last archive` in the window;
/// mended to the new fact again, it was five chords). A script says the same words for both places, and the by-hand reading is the one that a field,
/// the Settings page, the palette and a Thread have, so these stay the plain swap.
const READ_BY_HAND: [&str; 6] = ["cmd-a", "cmd-c", "cmd-enter", "cmd-f", "cmd-v", "cmd-z"];

/// The chords that a script presses and that a command holds on a Mac and has NO key for on a PC (`keymap/windows_audit.txt`: Redo of an archive, whose pair, the Undo, has none either,
/// b3604). The words stay as they are, so the press does nothing and is never a Control chord that a program in a pane would read; the table's rows of a PC do not list them.
const NO_KEY_ON_A_PC: [&str; 1] = ["cmd-shift-z"];

/// What the swap of `cmd` for `ctrl`, word for word, makes of a chord: what a script's key was on a PC before it looked the command up.
fn swapped(chord: &str) -> String {
    chord.split('-').map(|part| if part.eq_ignore_ascii_case("cmd") { "ctrl" } else { part }).collect::<Vec<_>>().join("-")
}

#[test]
fn a_script_presses_the_chord_that_its_command_has_on_a_pc() {
    as_a_pc(|| {
        // A command of the window takes Control WITH Shift (or Alt with Shift) on a PC and never Control and a letter alone, which a shell reads: `ctrl-p` binds nothing, so the palette
        // stayed shut for every script that opens it. The script's chord is looked up in the table's rows and answered with the chord that the same command has on a PC, at the same place.
        for (script, pc, why) in [
            ("cmd-p", "ctrl-shift-p", "the palette's second key has no twin on a PC (Control-P is a shell's history), so it is the command's first chord"),
            ("cmd-t", "ctrl-shift-t", "New Tab"),
            ("cmd-d", "ctrl-shift-d", "Split right"),
            ("cmd-shift-d", "alt-shift-d", "Split down: Alt with Shift, where the Mac has a second command on the letter"),
            ("cmd-c", "ctrl-c", "a field's Copy and a pane's Control-C with a selection are read by hand: the swap"),
            ("cmd-a", "ctrl-a", "a field's Select all is read by hand: the swap"),
            ("cmd-v", "ctrl-v", "a field's Paste and a pane's Control-V are read by hand: the swap"),
            ("cmd-f", "ctrl-f", "the Settings page's search is read by hand as Control-F: the swap, and not the main window's Find"),
            ("cmd-enter", "ctrl-enter", "the palette's split and a Thread's send are read by hand as Control-Return, and not the split of a terminal pane, which is Alt-Shift-Return there"),
            ("cmd-alt-n", "ctrl-shift-n", "New Thread: the order of a script's words is its own, the table writes alt-cmd-n"),
            ("alt-shift-cmd-left", "ctrl-alt-shift-left", "Move the pane to the left, from words in another order than the table's"),
            ("ctrl-cmd-t", "ctrl-shift-x", "Switch Thread and Terminal: Control is a word of the Mac's chord that is not the PC's"),
            ("cmd-alt-left", "alt-left", "Focus the pane on the left: no Control and Alt together with an arrow, that is Back"),
            ("cmd-shift-up", "ctrl-alt-up", "Select the output of the last command, and not the parked panes that Control-Shift-Up is, and not the start of a Thread, which has the key beside Home on a Mac"),
            ("cmd-shift-down", "ctrl-alt-down", "Select the output of the command under the pointer, and not the end of a Thread, which has the key beside End on a Mac"),
            ("cmd-alt-w", "alt-shift-w", "Close tab: the order of a script's words is its own, the table writes alt-cmd-w, and of the two chords that it has on a PC it is the first"),
            ("cmd-shift-w", "cmd-shift-w", "Close window has no key on a PC (Alt-F4 is the system's): the words stay, so the press does nothing"),
            ("cmd-h", "cmd-h", "Hide has no key on a PC: the words stay, so the press does nothing and is never a Control chord that a program in a pane reads"),
        ] {
            assert_eq!(host_keys_of(script), pc, "{script}: {why}");
        }

        // Every chord that a script presses is a chord that a command has on a PC, or the plain swap where no command holds it (or where it is read by hand).
        let listed: Vec<&str> = ENTRIES
            .iter()
            .filter_map(|entry| match &entry.plan {
                Plan::Keys(binds) => Some(*binds),
                _ => None,
            })
            .flatten()
            .flat_map(|bind| bind.chords.iter().copied())
            .collect();
        let held: Vec<Chord> = ROWS.iter().flat_map(|row| row.binds).flat_map(|bind| bind.chords).filter_map(|chord| Chord::parse(chord)).collect();
        for script in PRESSED_BY_SCRIPTS {
            let pc = host_keys_of(script);
            let held_by_a_command = Chord::parse(script).is_some_and(|chord| held.contains(&chord));
            if NO_KEY_ON_A_PC.contains(script) {
                assert_eq!(pc, *script, "{script}: its command has no key on a PC, so the words stay and the press does nothing");
            } else if held_by_a_command && !READ_BY_HAND.contains(script) {
                assert!(listed.contains(&pc.as_str()), "{script} is a command's chord on a Mac, so on a PC it has to be a chord that the table lists there, and {pc} is none");
            } else {
                assert_eq!(pc, swapped(script), "{script}: no command holds it, or it is read by hand, so the secondary key is Control");
            }
        }
    });
}

/// How the keyboard mapper of Windows reads a chord on a US keyboard (`map_key_equivalent`): Shift and a sign, or a digit, are the shifted sign, and the Shift is spent.
fn read_on_a_us_keyboard(mut chord: Keystroke) -> Keystroke {
    const SHIFTED: [(&str, &str); 21] = [
        ("`", "~"), ("1", "!"), ("2", "@"), ("3", "#"), ("4", "$"), ("5", "%"), ("6", "^"), ("7", "&"), ("8", "*"), ("9", "("), ("0", ")"), ("-", "_"),
        ("=", "+"), ("[", "{"), ("]", "}"), ("\\", "|"), (";", ":"), ("'", "\""), (",", "<"), (".", ">"), ("/", "?"),
    ];
    if chord.modifiers.shift
        && let Some((_, shifted)) = SHIFTED.iter().find(|(plain, _)| *plain == chord.key)
    {
        chord.key = (*shifted).to_string();
        chord.modifiers.shift = false;
    }
    chord
}

/// The keystroke that a script's words become for the window of a PC, with the mapper of a US keyboard.
fn pressed(words: &str) -> Keystroke {
    let keystroke = Keystroke::parse_with_os(words, gpui_kit::OperatingSystem::Windows).expect("words of a key");
    as_pressed(keystroke, read_on_a_us_keyboard)
}

#[test]
fn a_script_presses_control_shift_and_a_sign_as_a_hand_does_on_a_pc_and_leaves_every_other_key_as_it_was_written() {
    as_a_pc(|| {
        // Shift is spent on the sign: the board's key, `ctrl-shift-\`, reaches the window as `ctrl-|`, which is what its keymap holds for it (the platform's mapper turned the binding the same way).
        let board = pressed("ctrl-shift-\\");
        assert_eq!((board.key.as_str(), board.modifiers.control, board.modifiers.shift), ("|", true, false));
        // Every chord of the PC's table that holds Control or Alt, Shift and a sign arrives with Shift spent, and the board's is one of them.
        let held: Vec<&str> = ENTRIES
            .iter()
            .filter_map(|entry| match &entry.plan {
                Plan::Keys(binds) => Some(*binds),
                _ => None,
            })
            .flatten()
            .flat_map(|bind| bind.chords.iter().copied())
            .collect();
        let signs: Vec<&str> = held
            .into_iter()
            .filter(|chord| {
                let written = Keystroke::parse_with_os(chord, gpui_kit::OperatingSystem::Windows).expect("a chord of the table");
                written.modifiers.shift && (written.modifiers.control || written.modifiers.alt) && read_on_a_us_keyboard(written.clone()) != written
            })
            .collect();
        assert!(signs.contains(&"ctrl-shift-\\"), "the board's key is a chord with Control, Shift and a sign: {signs:?}");
        for chord in signs {
            let hears = pressed(chord);
            assert!(!hears.modifiers.shift, "{chord}: Shift is spent on the sign, as a hand's press has it");
            assert!(hears.modifiers.control || hears.modifiers.alt, "{chord}: the modifiers that are left are kept");
        }
        // A typed sign, a letter, a named key and a chord that no sign makes is left as written.
        for words in ["shift-1", "shift-/", "a", "ctrl-shift-p", "ctrl-shift-tab", "alt-shift-left", "ctrl-/", "escape"] {
            let written = Keystroke::parse_with_os(words, gpui_kit::OperatingSystem::Windows).expect("words of a key");
            assert_eq!(pressed(words), written, "{words}");
        }
    });
}

#[test]
fn a_script_presses_every_key_as_it_was_written_on_a_mac_and_in_the_windows_own_tests() {
    for words in ["ctrl-shift-\\", "cmd-shift-\\", "alt-shift--", "cmd-shift-]"] {
        let written = Keystroke::parse_with_os(words, gpui_kit::OperatingSystem::Mac).expect("words of a key");
        assert_eq!(as_pressed(written.clone(), |_| panic!("the mapper is asked of a PC only")), written, "{words}");
    }
}
