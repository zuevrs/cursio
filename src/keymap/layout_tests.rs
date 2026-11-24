//! The model of a keyboard layout against nine real ones (`layout_fixtures_tests.rs`: US, French AZERTY, Turkish Q, Russian, German QWERTZ, Dvorak,
//! Colemak, Greek, Hebrew) and against the chords of the window's keymap as they were when the audit was made (`old_keys.txt`, one binding a line:
//! chord, action, context, as `bind_keys` registered them before the table of k2).
//!
//! `audit_golden.txt` is the audit's answer written by a SECOND program (a Python port of GPUI's rule, kept with the study `build83_keys_layer`,
//! which reads the same layouts the fixtures were made from): every chord that is not fired as it is written, on each layout, and what fires it. The
//! Rust model has to say the same, line for line, so two programs written apart agree on what a French or a German keyboard needs.

use super::chord::{Chord, Mods};
use super::layout::{Fires, Layout, POSITIONS, Reach};
use super::layout_fixtures_tests::nine;

const OLD_KEYS: &str = include_str!("old_keys.txt");
const GOLDEN: &str = include_str!("audit_golden.txt");

/// The single-stroke chords of the old keymap, each once, in order of the text; and the contexts each was bound in.
fn old_chords() -> Vec<(Chord, Vec<String>)> {
    let mut out: Vec<(Chord, Vec<String>)> = Vec::new();
    for line in OLD_KEYS.lines() {
        let mut cells = line.split('\t');
        let (Some(text), Some(_action), Some(context)) = (cells.next(), cells.next(), cells.next()) else { panic!("a line of old_keys.txt: {line}") };
        let Some(chord) = Chord::parse(text) else { continue };
        match out.iter_mut().find(|(known, _)| *known == chord) {
            Some((_, contexts)) => contexts.push(context.to_string()),
            None => out.push((chord, vec![context.to_string()])),
        }
    }
    out
}

fn layout(name: &str) -> Layout {
    nine().into_iter().find(|(who, _)| *who == name).unwrap_or_else(|| panic!("no layout {name}")).1
}

/// The index of the key that has this legend on a US keyboard.
fn at(legend: &str) -> usize {
    POSITIONS.iter().position(|(_, one)| *one == legend).unwrap_or_else(|| panic!("no key {legend}"))
}

fn held(words: &str) -> Mods {
    let mut mods = Mods::NONE;
    for word in words.split('-').filter(|word| !word.is_empty()) {
        match word {
            "cmd" => mods.cmd = true,
            "ctrl" => mods.ctrl = true,
            "alt" => mods.alt = true,
            "shift" => mods.shift = true,
            other => panic!("{other} is not a modifier"),
        }
    }
    mods
}

/// What the press of the key with this US legend arrives as, holding these modifiers.
fn pressed(who: &str, legend: &str, modifiers: &str) -> String {
    let layout = layout(who);
    layout.delivered(at(legend), held(modifiers)).unparse()
}

/// The audit of one layout as lines `layout TAB chord TAB outcome`, for the chords that are not fired as written.
fn audit(who: &str) -> Vec<String> {
    let layout = layout(who);
    let mut rows: Vec<(String, String)> = Vec::new();
    for (chord, _) in old_chords() {
        if !chord.is_char_key() || !chord.is_command_chord() {
            continue;
        }
        let said = match layout.fires(&chord) {
            Fires::AsWritten => continue,
            Fires::WithShift => "shift".to_string(),
            Fires::Twin(twin) => format!("twin {}", twin.unparse()),
            Fires::No => "NO".to_string(),
        };
        rows.push((chord.unparse(), said));
    }
    rows.sort();
    rows.into_iter().map(|(chord, said)| format!("{who}\t{chord}\t{said}")).collect()
}

/// The lines of the golden file for one layout.
fn golden(who: &str) -> Vec<String> {
    GOLDEN.lines().filter(|line| line.split('\t').next() == Some(who)).map(str::to_string).collect()
}

fn agrees_with_the_golden_audit(who: &str) {
    let ours = audit(who);
    assert!(!ours.iter().any(|line| line.ends_with("\tNO")), "{who}: a chord that nothing fires: {ours:#?}");
    assert_eq!(ours, golden(who), "{who}: the model and the second program disagree about what this keyboard needs");
}

#[test]
fn a_press_arrives_as_gpui_names_it() {
    // US: Shift is spent on turning `]` into `}`, and stays on a small letter.
    assert_eq!(pressed("US", "]", "cmd-shift"), "cmd-}");
    assert_eq!(pressed("US", "p", "cmd-shift"), "cmd-shift-p");
    assert_eq!(pressed("US", "1", "cmd"), "cmd-1");
    assert_eq!(pressed("US", "1", "cmd-shift"), "cmd-!");
    assert_eq!(pressed("US", ",", "ctrl-shift"), "ctrl-<");
    // French: the key of `1` types `&` under Command (b314's finding), and the digit when Shift is held too.
    assert_eq!(pressed("French AZERTY", "1", "cmd"), "cmd-&");
    assert_eq!(pressed("French AZERTY", "1", "cmd-shift"), "cmd-1");
    // German: the keys beside `p` and `l` are `ü` and `ö`; `[` and `]` are only under Option.
    assert_eq!(pressed("German QWERTZ", "[", "cmd"), "cmd-ü");
    assert_eq!(pressed("German QWERTZ", ";", "cmd"), "cmd-ö");
    assert_eq!(pressed("German QWERTZ", ";", "cmd-shift"), "cmd-Ö");
    // Russian and the other keyboards of another script: Command reads the Latin letter of the place, and so does every chord (GPUI reads the Command row
    // of such a layout for all of them).
    assert_eq!(pressed("Russian", "z", "cmd"), "cmd-z");
    assert_eq!(pressed("Russian", "z", "ctrl"), "ctrl-z");
    assert_eq!(pressed("Greek", "a", "cmd"), "cmd-a");
    assert_eq!(pressed("Hebrew", "a", "cmd-shift"), "cmd-shift-a");
    // Dvorak and Colemak follow what the key types, under Command as well.
    assert_eq!(pressed("Dvorak", "s", "cmd"), "cmd-o");
    assert_eq!(pressed("Colemak", "s", "cmd"), "cmd-r");
    // Turkish Q has a dotless i on the key of `i`.
    assert_eq!(pressed("Turkish Q", "i", "cmd"), "cmd-ı");
}

#[test]
fn a_layout_that_types_latin_under_command_is_told_from_the_others() {
    for (who, layout) in nine() {
        let other_script = ["Russian", "Greek", "Hebrew"].contains(&who);
        assert_eq!(layout.commands_read_latin(), other_script, "{who}");
    }
}

#[test]
fn reach_says_how_a_chord_is_made() {
    let us = layout("US");
    let chord = |text: &str| Chord::parse(text).unwrap();
    assert_eq!(us.reach(&chord("cmd-t")), Reach::AsWritten);
    assert_eq!(us.reach(&chord("cmd-shift-p")), Reach::AsWritten);
    // The sign with Shift is a press of Shift and the key; the chord written with the key's own sign and Shift is never what arrives.
    assert_eq!(us.reach(&chord("cmd-+")), Reach::WithShift);
    assert_eq!(us.reach(&chord("cmd-shift-]")), Reach::No);
    // What a press of Shift, Command and `]` arrives as is the chord with the sign and no Shift: reached with Shift held, which is how it is pressed.
    assert_eq!(us.reach(&chord("cmd-}")), Reach::WithShift);
    assert_eq!(us.reach(&chord("cmd-p")), Reach::AsWritten);
    // French has no `[` under Command, and `cmd-1` is a press with Shift.
    let french = layout("French AZERTY");
    assert_eq!(french.reach(&chord("cmd-[")), Reach::No);
    assert_eq!(french.reach(&chord("cmd-1")), Reach::WithShift);
    assert_eq!(french.reach(&chord("cmd-&")), Reach::AsWritten);
    assert_eq!(french.reach(&chord("cmd-^")), Reach::AsWritten);
}

#[test]
fn us_needs_only_the_signs_that_shift_makes() {
    agrees_with_the_golden_audit("US");
    let us = layout("US");
    let twin = |text: &str| us.twin_of(&Chord::parse(text).unwrap()).map(|chord| chord.unparse());
    assert_eq!(twin("cmd-shift-]").as_deref(), Some("cmd-}"));
    assert_eq!(twin("cmd-shift-[").as_deref(), Some("cmd-{"));
    assert_eq!(twin("cmd-shift-\\").as_deref(), Some("cmd-|"));
    assert_eq!(twin("ctrl-shift-,").as_deref(), Some("ctrl-<"));
    assert_eq!(twin("ctrl-shift-.").as_deref(), Some("ctrl->"));
    // `cmd-+` is Shift and `=`, which works as it is written, and the letters and digits are the keys' own.
    assert_eq!(twin("cmd-+"), None);
    for text in ["cmd-t", "cmd-shift-p", "cmd-1", "cmd-alt-n", "cmd-]", "cmd-[", "cmd-,", "cmd-=", "cmd--"] {
        assert_eq!(twin(text), None, "{text}");
    }
}

#[test]
fn french_azerty_moves_the_digits_the_brackets_and_the_signs() {
    agrees_with_the_golden_audit("French AZERTY");
    let french = layout("French AZERTY");
    let twin = |text: &str| french.twin_of(&Chord::parse(text).unwrap()).map(|chord| chord.unparse());
    // b314's nine, and the tenth: the key of each digit under Command.
    for (digit, moved) in ["&", "é", "\"", "'", "(", "§", "è", "!", "ç"].iter().enumerate() {
        assert_eq!(twin(&format!("cmd-{}", digit + 1)).as_deref(), Some(format!("cmd-{moved}").as_str()), "cmd-{}", digit + 1);
    }
    assert_eq!(twin("cmd-0").as_deref(), Some("cmd-à"));
    assert_eq!(twin("alt-cmd-0").as_deref(), Some("alt-cmd-à"));
    // `[` and `]` cannot be typed under Command: Apple moves them to `^` and `$`, and the Shift of each is the sign of its key.
    assert_eq!(twin("cmd-[").as_deref(), Some("cmd-^"));
    assert_eq!(twin("cmd-]").as_deref(), Some("cmd-$"));
    assert_eq!(twin("ctrl-cmd-]").as_deref(), Some("ctrl-cmd-$"));
    assert_eq!(twin("cmd-shift-]").as_deref(), Some("cmd-*"));
    assert_eq!(twin("cmd-shift-[").as_deref(), Some("cmd-¨"));
    // The font size: `+` is Shift and `=`, and works; `-` is typed as it is.
    assert_eq!(twin("cmd-+"), None);
    assert_eq!(twin("cmd--"), None);
}

#[test]
fn german_qwertz_moves_the_brackets_to_the_umlauts() {
    agrees_with_the_golden_audit("German QWERTZ");
    let german = layout("German QWERTZ");
    let twin = |text: &str| german.twin_of(&Chord::parse(text).unwrap()).map(|chord| chord.unparse());
    assert_eq!(twin("cmd-[").as_deref(), Some("cmd-ö"));
    assert_eq!(twin("cmd-]").as_deref(), Some("cmd-ä"));
    assert_eq!(twin("ctrl-cmd-[").as_deref(), Some("ctrl-cmd-ö"));
    assert_eq!(twin("cmd-shift-]").as_deref(), Some("cmd-Ä"));
    assert_eq!(twin("cmd-shift-[").as_deref(), Some("cmd-Ö"));
    // The digits are typed as digits there, and `+` is a key of its own.
    for digit in 0..=9 {
        assert_eq!(twin(&format!("cmd-{digit}")), None, "cmd-{digit}");
    }
    assert_eq!(twin("cmd-+"), None);
}

#[test]
fn turkish_q_moves_the_brackets_the_backslash_and_the_equals() {
    agrees_with_the_golden_audit("Turkish Q");
    let turkish = layout("Turkish Q");
    let twin = |text: &str| turkish.twin_of(&Chord::parse(text).unwrap()).map(|chord| chord.unparse());
    assert_eq!(twin("cmd-[").as_deref(), Some("cmd-ğ"));
    assert_eq!(twin("cmd-]").as_deref(), Some("cmd-ü"));
    assert_eq!(twin("cmd-shift-]").as_deref(), Some("cmd-Ü"));
    assert_eq!(twin("cmd-shift-\\").as_deref(), Some("cmd-;"));
    // b314's finding stays true: the digits are typed as digits there.
    for digit in 1..=9 {
        assert_eq!(twin(&format!("cmd-{digit}")), None, "cmd-{digit}");
    }
}

#[test]
fn russian_greek_and_hebrew_read_the_latin_row_so_only_the_signs_with_shift_need_a_twin() {
    for who in ["Russian", "Greek", "Hebrew"] {
        agrees_with_the_golden_audit(who);
        let layout = layout(who);
        let twin = |text: &str| layout.twin_of(&Chord::parse(text).unwrap()).map(|chord| chord.unparse());
        assert_eq!(twin("cmd-shift-]").as_deref(), Some("cmd-}"), "{who}");
        assert_eq!(twin("ctrl-shift-,").as_deref(), Some("ctrl-<"), "{who}");
        // Every letter and digit of a chord is the Latin one of its place.
        for text in ["cmd-t", "cmd-shift-p", "cmd-1", "alt-cmd-n", "cmd-]", "cmd-[", "ctrl-u", "ctrl-b"] {
            assert_eq!(twin(text), None, "{who}: {text}");
        }
    }
}

#[test]
fn dvorak_and_colemak_follow_what_the_key_types() {
    for who in ["Dvorak", "Colemak"] {
        agrees_with_the_golden_audit(who);
    }
    // On Dvorak the brackets and the comma are on other keys, and the chord is met where its sign is typed: no twin for a chord that is typed as it
    // is written, one for the sign with Shift.
    let dvorak = layout("Dvorak");
    let twin = |text: &str| dvorak.twin_of(&Chord::parse(text).unwrap()).map(|chord| chord.unparse());
    assert_eq!(twin("cmd-]"), None);
    assert_eq!(twin("cmd-,"), None);
    assert_eq!(twin("cmd-shift-]").as_deref(), Some("cmd-}"));
    assert_eq!(twin("cmd-shift-p"), None);
}

#[test]
fn every_twin_is_what_one_key_arrives_as_when_a_person_holds_the_modifiers_of_the_chord() {
    // The person holds the chord's own modifiers (Shift too, for `cmd-shift-]`) and presses one key, and what arrives is the twin, which has the
    // sign of the key and no Shift: so the twin is never the chord itself, and is reached.
    for (who, layout) in nine() {
        for (chord, _) in old_chords() {
            if let Some(twin) = layout.twin_of(&chord) {
                assert_ne!(twin, chord, "{who}: {}", chord.unparse());
                assert!((0..POSITIONS.len()).any(|key| layout.delivered(key, chord.mods) == twin), "{who}: {} -> {}", chord.unparse(), twin.unparse());
                assert_ne!(layout.reach(&twin), Reach::No, "{who}: {} -> {}", chord.unparse(), twin.unparse());
            }
        }
    }
}

/// The twins that are a chord of the same context as the chord they twin, as `(layout, chord, twin)`. There was none when the audit was made. Ask on
/// the side was given `cmd-;` afterwards, and on a Turkish Q keyboard that is what the key of the comma arrives as under Command and Shift, which was
/// the twin of `cmd-shift-\` (Show the Board). The chord as it is written keeps it (`app/layout_keys.rs` never takes a chord that another binding of
/// the context has), so Show the Board has no key on that keyboard; the menu line and the palette still run it. The list is exact: when the keys
/// change so that a row is no longer true, or another comes, the test says so. The second row came with the pictures of a Thread: the apostrophe is the key of the 4 on a French AZERTY keyboard, so
/// the twin of `cmd-shift-'` (Show the pictures of this Thread) is `cmd-4`, which Go to tab 4 has, and the pictures have no key there either; the menu line and the palette still run it.
/// Mended to the new fact (b3537): Open diagnostics is `cmd-shift-,`, and the key of the comma with Shift arrives as `cmd-;` on a Turkish Q and on a German keyboard
/// too, so Ask on the side keeps that press there and Open diagnostics has no key on those two keyboards (the palette's row still runs it).
/// Mended to the new fact (b3561): Open the branch picker is `alt-cmd-.`, which is what the key of the equals sign arrives as under Option and Command on a Turkish Q keyboard, the twin of
/// `alt-cmd-=` (Zoom in the interface). The picker keeps that press there, and Zoom in the interface is left with `alt-cmd-+`, which a Turkish Q keyboard has with Shift as before.
const TAKEN: [(&str, &str, &str); 5] = [
    ("French AZERTY", "cmd-shift-'", "cmd-4"),
    ("Turkish Q", "cmd-shift-\\", "cmd-;"),
    ("Turkish Q", "alt-cmd-=", "alt-cmd-."),
    ("Turkish Q", "cmd-shift-,", "cmd-;"),
    ("German QWERTZ", "cmd-shift-,", "cmd-;"),
];

#[test]
fn a_twin_never_takes_a_chord_that_the_same_context_has_but_the_one_that_ask_on_the_side_took() {
    let all = old_chords();
    let mut taken: Vec<(String, String, String)> = Vec::new();
    for (who, layout) in nine() {
        for (chord, contexts) in &all {
            let Some(twin) = layout.twin_of(chord) else { continue };
            for (other, other_contexts) in &all {
                if *other == twin && contexts.iter().any(|context| other_contexts.contains(context)) {
                    taken.push((who.to_string(), chord.unparse(), twin.unparse()));
                }
            }
        }
    }
    let expected: Vec<(String, String, String)> = TAKEN.iter().map(|(who, chord, twin)| (who.to_string(), chord.to_string(), twin.to_string())).collect();
    assert_eq!(taken, expected, "the twins that are a chord of their own context");
}

#[test]
fn the_keys_that_came_after_the_audit_fire_as_written_but_the_semicolon_on_two_layouts() {
    // New Terminal, Pop out pane, Switch Thread and Terminal (`build133` t5) and Next unviewed are letters with Option or Control and Command: typed as they
    // are written on every layout. Ask on the side is `cmd-;`, and the semicolon is typed under Command only where it has a key of its own: on a German and on a Turkish Q keyboard it is Shift and
    // the comma, so Apple moves the shortcut to the key that stands in the place of the semicolon of a US keyboard (`ü` and `ş`).
    for (who, layout) in nine() {
        for text in ["alt-cmd-t", "ctrl-cmd-p", "ctrl-cmd-t", "alt-cmd-v"] {
            assert_eq!(layout.fires(&Chord::parse(text).unwrap()), Fires::AsWritten, "{who}: {text}");
        }
        let said = match layout.fires(&Chord::parse("cmd-;").unwrap()) {
            Fires::AsWritten => "as written".to_string(),
            Fires::Twin(twin) => format!("twin {}", twin.unparse()),
            other => format!("{other:?}"),
        };
        let want = match who {
            "German QWERTZ" => "twin cmd-ü",
            "Turkish Q" => "twin cmd-ş",
            _ => "as written",
        };
        assert_eq!(said, want, "{who}: cmd-;");
    }
}

#[test]
fn a_chord_with_a_name_or_without_command_or_control_is_nobodys_twin_work() {
    for (who, layout) in nine() {
        for text in ["cmd-up", "ctrl-tab", "cmd-shift-enter", "shift-f10", "tab", "alt-n", "shift-a", "menu", "ctrl-cmd-space"] {
            let chord = Chord::parse(text).unwrap();
            assert_eq!(layout.twin_of(&chord), None, "{who}: {text}");
            assert_eq!(layout.fires(&chord), Fires::AsWritten, "{who}: {text}");
        }
    }
}
