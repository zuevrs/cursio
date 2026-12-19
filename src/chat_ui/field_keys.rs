//! Two chords of the field that Cursor's Composer has and the Thread had no word for (his A1065a on b3291): Shift-Command-/ goes to the next level of how much the agent thinks, and
//! Command-. opens the menu of the access. Command-/ alone is the first menu of the model (`opens_the_models` in `render.rs`); these two are told from it by Shift and by the key. The
//! table binds none of the three, so the Thread reads them from the field where it reads Option-Command-L, and a chord is a person's own word: what is written in the field stays. A third
//! chord of the same kind, Shift-Command-I, edits the nearest message of the person (`edits_the_nearest`, b3594).

use super::*;
use crate::chat_offer::{Builtin, Pick};
use crate::reasons::{Reason, Spot};
use gpui_kit::Keystroke;
use std::cell::Cell;
use std::rc::Rc;

/// Whether a press goes to the next level of the effort: the secondary key of the system, Shift and the slash, and no other modifier: Shift-Command-/ on a Mac and Shift-Control-/ on a PC.
/// macOS tells the shifted slash of a US keyboard as a `?` that has taken the Shift into it (GPUI does so for every key that is not a lower case letter), and a layout that keeps the two
/// apart tells the slash with Shift held: both are the chord.
pub(super) fn cycles_the_effort(pc: bool, keys: &Keystroke) -> bool {
    let held = &keys.modifiers;
    let slash = (keys.key == "/" && held.shift) || (keys.key == "?" && !held.shift);
    slash && crate::keymap::windows::secondary_as(pc, held) && !held.alt && !crate::keymap::windows::other_than_secondary_as(pc, held)
}

/// Whether a press opens the menu of the access: the secondary key and the full stop, and no other modifier: Command-. on a Mac and Control-. on a PC.
pub(super) fn opens_the_access(pc: bool, keys: &Keystroke) -> bool {
    keys.key == "." && crate::keymap::windows::secondary_alone_as(pc, &keys.modifiers)
}

/// Whether a press edits the nearest message of the person (b3594): Shift-Command-I on a Mac, as Cursor's own key for it is, and Control-Alt-M on a PC, which is its key there. No other
/// modifier is part of it. On a PC, Control and Alt together is also what the AltGr key of a keyboard sends, and where that key types a letter with the M the press is the letter, which the field
/// takes and not the chord (`opens_the_plan` keeps clear of it the same way). A Mac reads the press as it always did.
pub(super) fn edits_the_nearest(pc: bool, keys: &Keystroke) -> bool {
    let held = &keys.modifiers;
    let secondary_only = crate::keymap::windows::secondary_as(pc, held) && !crate::keymap::windows::other_than_secondary_as(pc, held);
    if pc {
        keys.key == "m" && secondary_only && held.alt && !held.shift && keys.key_char.is_none()
    } else {
        keys.key.eq_ignore_ascii_case("i") && secondary_only && held.shift && !held.alt
    }
}

/// Whether a press is the AltGr key of a PC keyboard typing a character: Windows says AltGr as Control and Alt held together, and the character that the key makes on a layout that has it
/// (`@`, `{`, `[` and `\` on a German or a French keyboard, `€`, `ł` on a Polish one) is the press's `key_char`. Such a press is text and no chord, so a place that reads Control or Alt as a
/// command lets it go on to the person's words. A Mac says no such thing: Control with Option is a chord there, so `pc` is false.
pub(super) fn altgr_types(pc: bool, keys: &Keystroke) -> bool {
    let held = &keys.modifiers;
    pc && held.control && held.alt && !held.platform && !held.function && keys.key_char.as_deref().is_some_and(|typed| typed.chars().any(|ch| !ch.is_control() && !ch.is_whitespace()))
}

/// Whether a press is Option and a key that types a letter of the Latin alphabet which a US keyboard does not type there. Option-O types `ø` on a US keyboard, Option-P `π` and Option-T `†`, and the
/// Thread makes keys of them (`key_steps`). Option-O types `ó` on an Irish, a Maltese and a Polish Pro keyboard, `œ` on a French one, `ō` on a Māori one and `ö` on a Turkish QWERTY one, and Option-T
/// types the `þ` of US Extended and of the keyboards of Sami and Welsh: a letter of a person's own words, which is no chord, so a key that types one goes on to the field. What leaves the chord as it is: a sign (the `‘` that Option-P
/// types on a Russian keyboard), a letter of another alphabet (the `ў` of its Option-O), the key's own plain letter (what Option types on a Korean, a Japanese or a Bulgarian keyboard, to write
/// Latin with the letters of the other alphabet at hand) and a press that types nothing. What the layout types is the press's `key_char`, which a Mac tells for Option held alone; the AltGr of a PC
/// is the same for its letters (`altgr_types`).
pub(super) fn option_types_a_letter(keys: &Keystroke) -> bool {
    let held = &keys.modifiers;
    if !held.alt || held.shift || held.control || held.platform || held.function {
        return false;
    }
    let (named, on_a_us_keyboard) = match keys.key.as_str() {
        "o" => ('o', 'ø'),
        "p" => ('p', 'π'),
        "t" => ('t', '†'),
        _ => return false,
    };
    let mut typed = keys.key_char.as_deref().unwrap_or_default().chars();
    let (Some(letter), None) = (typed.next(), typed.next()) else { return false };
    let latin = matches!(letter, 'A'..='Z' | 'a'..='z' | '\u{c0}'..='\u{2af}' | '\u{1e00}'..='\u{1eff}');
    latin && letter.is_alphabetic() && letter != on_a_us_keyboard && letter.to_ascii_lowercase() != named
}

thread_local! {
    /// Whether the press that the window deals with is one that types a letter under Option (`option_types_a_letter`): said by `note_option_letter` before the window's keys are asked, and
    /// read by the handlers of the three keys that Option makes in the Thread (`option_letter_pressed`).
    static OPTION_LETTER: Cell<bool> = const { Cell::new(false) };
}

/// Notes what a press is, before the keys of the window are asked: every press says it afresh, so that what an earlier one was is never taken for this one's.
pub(super) fn note_option_letter(keys: &Keystroke) {
    OPTION_LETTER.with(|noted| noted.set(option_types_a_letter(keys)));
}

/// Whether the key that is being dealt with is a press that types a letter under Option and no chord of the Thread. An action that a mouse asked for (the palette's row, a menu) is no press.
pub(super) fn option_letter_pressed(window: &Window) -> bool {
    window.last_input_was_keyboard() && OPTION_LETTER.with(Cell::get)
}

/// The row of the question that waits which a press picks from the field (`Control-1` to `Control-9`, and `Option-1` to `Option-9` where Option is held alone): the key is one digit with Control or Alt
/// held and neither Command nor Shift. The AltGr key of a PC keyboard is no part of it: the digit key under it types `{`, `[`, `]` or `#` on the layouts that have those there (`altgr_types`).
pub(super) fn picks_row(pc: bool, keys: &Keystroke) -> Option<usize> {
    let held = &keys.modifiers;
    if !(held.control || held.alt) || held.platform || held.shift || altgr_types(pc, keys) {
        return None;
    }
    let [digit @ b'1'..=b'9'] = keys.key.as_bytes() else { return None };
    Some(usize::from(digit - b'1'))
}

/// Whether a press is Control-C, which stops the agent as it does on the screen of a program: the field has no use for it.
pub(super) fn interrupts(keys: &Keystroke) -> bool {
    keys.key == "c" && keys.modifiers.control && !keys.modifiers.platform && !keys.modifiers.alt
}

/// What the Thread's own listener (the `on_key_down` of its body, `render.rs`) does with a press that no row of the table has, in the words of a command: the keys that it reads whoever of the Thread has
/// the keyboard, and of which the field of text gets nothing. It asks the very questions that the listener asks, so that `Explain a shortcut` says where the press really goes. The keys that
/// are read only while something is up (the card that asks, a sheet, the bar of the find) are not here: Escape ends the explanation, and the others depend on what is on the screen.
fn read_by_the_thread(pc: bool, keys: &Keystroke) -> Option<&'static str> {
    if interrupts(keys) {
        Some(tr!("Stop the Agent"))
    } else if super::render::opens_the_plan(pc, keys) {
        Some(tr!("Show or hide the plan"))
    } else if super::render::opens_the_models(pc, keys) {
        Some(tr!("Change model, effort or mode"))
    } else if cycles_the_effort(pc, keys) {
        Some(tr!("Switch to the next level of thinking"))
    } else if opens_the_access(pc, keys) {
        Some(tr!("Pick the access"))
    } else if let Some(forward) = super::render::steps_the_find(keys) {
        Some(if forward { tr!("Find next") } else { tr!("Find previous") })
    } else if edits_the_nearest(pc, keys) {
        Some(tr!("Edit message"))
    } else {
        None
    }
}

impl ChatView {
    /// What a Thread does by itself with `keys`, when it is one of the keys that it reads and no row of the table has (`read_by_the_thread`): for `Explain a shortcut`, which says where a press really
    /// goes. The same in every Thread, so it asks no one.
    pub(crate) fn reads_by_itself(keys: &Keystroke) -> Option<&'static str> {
        read_by_the_thread(crate::keymap::windows::windows_keys(), keys)
    }
}

/// The level after the one that is in use, round to the first after the last: none where there is no other level to go to, and the first where the agent has not said which one is in use.
pub(super) fn next_level(rows: &[Pick]) -> Option<&Pick> {
    if rows.len() < 2 {
        return None;
    }
    let at = rows.iter().position(|row| row.current).map_or(0, |at| (at + 1) % rows.len());
    rows.get(at)
}

impl ChatView {
    /// Shift-Command-/: how much the agent thinks goes to its next level, as a press on a row of the model's menu would set it (`change`), and the Thread says so in the words of the typed
    /// `/thinking`. An agent that has no levels, or whose levels its own settings force, has none to go to, and the Thread says so.
    pub(super) fn cycle_effort_by_key(&mut self, cx: &mut Context<Self>) {
        let Some(talk) = self.talk(cx) else { return };
        // An agent that lists no levels says so as `/thinking` does; one that lists a single level, or whose own settings force it, has no other to go to.
        if let Some(why) = crate::chat_offer::refused_by_key(Builtin::Thinking, &talk) {
            self.quiet_once(&why, cx);
            return;
        }
        let rows = crate::chat_offer::picks(&talk, Builtin::Thinking, "");
        let Some(next) = next_level(&rows) else {
            self.quiet_once(Reason::NoOtherLevel.at(Spot::Note), cx);
            return;
        };
        let called = chat::setting_notes::Called { what: next.what, title: next.title.clone() };
        self.change(&next.id, &next.value, Some(&called), false, cx);
    }

    /// Command-.: the menu where the access is set opens at the next draw. The access is a row of the first menu of the model, so the chip of the model opens that menu (`model_entry` takes the
    /// ask) with the row of the mode lit and its list open, the keyboard in it: the key still opens the list of the mode, as it did when the mode had a chip of its own. A Thread whose agent has
    /// no mode has nothing to open, and says so as `/mode` does.
    pub(super) fn open_access_by_key(&mut self, cx: &mut Context<Self>) {
        if let Some(why) = self.talk(cx).and_then(|talk| crate::chat_offer::refused_by_key(Builtin::Mode, &talk)) {
            self.quiet_once(&why, cx);
            return;
        }
        self.row.access_by_key.set(true);
        cx.notify();
    }

    /// At the start of each draw: what a key asked of the chips is handed to this frame's chips, once. The cell is made again by every frame, so an ask that no chip took is not kept for a later one.
    pub(super) fn serve_key_asks(&mut self) {
        self.row.access_now = Rc::new(Cell::new(self.row.access_by_key.replace(false)));
        self.row.mode_list = Rc::new(Cell::new(false));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(text: &str) -> Keystroke {
        crate::testkit::keys::parse(text).expect("a key")
    }

    fn level(value: &str, current: bool) -> Pick {
        Pick { id: "effort".into(), value: value.into(), title: value.to_uppercase(), note: String::new(), current, what: "Thinking", route: String::new() }
    }

    #[test]
    fn the_effort_cycles_with_the_secondary_key_shift_and_the_slash_and_with_no_other_modifier() {
        // A Mac: Shift-Command-/ arrives as the `?` that has taken the Shift in, and as a slash with Shift held where a layout keeps them apart.
        for key in ["cmd-?", "cmd-shift-/"] {
            assert!(cycles_the_effort(false, &keys(key)), "{key} cycles it on a Mac");
        }
        for key in ["/", "?", "cmd-/", "shift-/", "ctrl-shift-/", "ctrl-cmd-?", "alt-cmd-?", "alt-cmd-shift-/", "cmd-shift-.", "cmd-."] {
            assert!(!cycles_the_effort(false, &keys(key)), "{key} does not cycle it on a Mac");
        }
        // A PC: Control, which is its secondary key; the Windows key is the system's own.
        for key in ["ctrl-?", "ctrl-shift-/"] {
            assert!(cycles_the_effort(true, &keys(key)), "{key} cycles it on a PC");
        }
        for key in ["/", "ctrl-/", "shift-/", "cmd-shift-/", "ctrl-cmd-?", "ctrl-alt-?", "ctrl-alt-shift-/", "ctrl-shift-."] {
            assert!(!cycles_the_effort(true, &keys(key)), "{key} does not cycle it on a PC");
        }
    }

    #[test]
    fn the_access_opens_with_the_secondary_key_and_the_full_stop_and_with_no_other_modifier() {
        assert!(opens_the_access(false, &keys("cmd-.")), "Command-. opens it on a Mac");
        for key in [".", "ctrl-.", "cmd-shift-.", "alt-cmd-.", "ctrl-cmd-.", "cmd-/", "cmd-,"] {
            assert!(!opens_the_access(false, &keys(key)), "{key} does not open it on a Mac");
        }
        assert!(opens_the_access(true, &keys("ctrl-.")), "Control-. opens it on a PC");
        for key in [".", "cmd-.", "ctrl-shift-.", "ctrl-alt-.", "ctrl-cmd-.", "ctrl-/", "ctrl-,"] {
            assert!(!opens_the_access(true, &keys(key)), "{key} does not open it on a PC");
        }
    }

    #[test]
    fn the_nearest_message_is_edited_with_shift_and_the_secondary_key_and_i_on_a_mac_and_with_control_alt_and_m_on_a_pc() {
        assert!(edits_the_nearest(false, &keys("cmd-shift-i")), "Shift-Command-I on a Mac");
        for key in ["i", "cmd-i", "shift-i", "cmd-alt-i", "cmd-alt-shift-i", "ctrl-cmd-shift-i", "ctrl-shift-i", "cmd-shift-m", "ctrl-alt-m", "cmd-shift-l"] {
            assert!(!edits_the_nearest(false, &keys(key)), "{key} does not edit it on a Mac");
        }
        assert!(edits_the_nearest(true, &keys("ctrl-alt-m")), "Control-Alt-M on a PC");
        for key in ["m", "ctrl-m", "alt-m", "ctrl-alt-shift-m", "ctrl-cmd-alt-m", "ctrl-alt-i", "ctrl-shift-i", "cmd-shift-i", "ctrl-alt-l"] {
            assert!(!edits_the_nearest(true, &keys(key)), "{key} does not edit it on a PC");
        }
        // The AltGr key that types a letter with the M is the letter's, which the field takes.
        let mut typed = keys("ctrl-alt-m");
        typed.key_char = Some("\u{b5}".into());
        assert!(!edits_the_nearest(true, &typed), "a press that types a letter is the letter");
    }

    #[test]
    fn the_next_level_is_the_one_after_the_one_in_use_round_to_the_first_and_none_where_there_is_no_other() {
        let at = |rows: &[Pick]| next_level(rows).map(|row| row.value.clone());
        let rows = [level("low", false), level("medium", true), level("high", false)];
        assert_eq!(at(&rows), Some("high".to_string()));
        let last = [level("low", false), level("medium", false), level("high", true)];
        assert_eq!(at(&last), Some("low".to_string()), "after the last comes the first");
        let first = [level("low", true), level("medium", false)];
        assert_eq!(at(&first), Some("medium".to_string()));
        let unknown = [level("low", false), level("medium", false)];
        assert_eq!(at(&unknown), Some("low".to_string()), "where the agent has not said which is in use, the first");
        assert_eq!(at(&[level("low", true)]), None, "one level is nothing to go to");
        assert_eq!(at(&[]), None, "no levels, no change");
    }

    #[test]
    fn option_with_a_key_that_types_a_latin_letter_of_the_layout_is_the_letter_and_no_chord() {
        // What the keyboards that a Mac ships type on the three keys, read from the layouts with Option held alone, told as a Mac tells a press: the key by the character of its place on the
        // keyboard, and what the layout types in `key_char`.
        for (typed, layout) in [
            ("alt-o->ó", "Irish, Maltese, Polish Pro"),
            ("alt-o->œ", "French, Belgian, Swedish"),
            ("alt-o->ō", "Māori, Hawaiian, Latvian"),
            ("alt-o->ö", "Turkish QWERTY"),
            ("alt-o->ô", "Welsh"),
            ("alt-o->ọ", "Yoruba, Igbo"),
            ("alt-t->þ", "US Extended, Sami, Welsh"),
            ("alt-t->ŧ", "Croatian PC, Sami"),
            ("alt-p->þ", "Brazilian ABNT2, Croatian PC"),
            ("alt-p->Ļ", "Hungarian"),
        ] {
            assert!(option_types_a_letter(&keys(typed)), "{typed} ({layout}) is a letter");
        }
        // What leaves the keys the keys: the three signs of a US keyboard (and of the many that follow it), a sign, a letter of another alphabet, no text at all, and any other modifier.
        for (typed, why) in [
            ("alt-o->ø", "the US Option-O"),
            ("alt-p->π", "the US Option-P"),
            ("alt-t->†", "the US Option-T"),
            ("alt-o->ў", "a Russian keyboard"),
            ("alt-p->‘", "a Russian keyboard"),
            ("alt-t->ё", "a Ukrainian PC keyboard"),
            ("alt-o->£", "a Polish keyboard"),
            ("alt-t->₺", "a Turkish keyboard"),
            ("alt-o->×", "a sign of the Latin-1 block"),
            ("alt-o->o", "the key's own letter: Korean, Japanese, Bulgarian, Serbian"),
            ("alt-t->T", "the key's own letter, as a capital"),
            ("alt-o", "a press that types nothing (a script's, or a PC's)"),
            ("alt-o->ab", "more than one character"),
            ("alt-shift-o->ó", "Shift is another key"),
            ("ctrl-alt-o->ó", "the AltGr of a PC, or Control with Option"),
            ("cmd-alt-o->ó", "Command is a chord"),
            ("alt-l->ó", "a key that is none of the three"),
            ("o->ó", "Option is not held"),
        ] {
            assert!(!option_types_a_letter(&keys(typed)), "{typed} ({why}) leaves the chord");
        }
    }

    #[test]
    fn the_keys_that_the_thread_reads_by_itself_are_told_with_the_command_each_is_and_a_key_of_the_field_is_not() {
        let mut told = Vec::new();
        for (text, what) in [
            ("ctrl-c", "the agent is stopped"),
            ("alt-cmd-l", "the plan"),
            ("cmd-/", "the menu of the model"),
            ("cmd-shift-/", "the level of thinking"),
            ("cmd-.", "the access"),
            ("f3", "the find, forward"),
            ("shift-f3", "the find, back"),
            ("cmd-shift-i", "the nearest message"),
        ] {
            let words = read_by_the_thread(false, &keys(text));
            assert!(words.is_some(), "{text} ({what}) is read by the Thread");
            told.push(words);
        }
        told.dedup();
        assert_eq!(told.len(), 8, "each of the eight is a command of its own: {told:?}");
        for (text, why) in [
            ("a", "a letter"),
            ("a->\u{43b}", "a letter of another alphabet"),
            ("enter", "the field's own"),
            ("cmd-k", "a command of the table"),
            ("cmd-shift-p", "a command of the table"),
            ("ctrl-alt-l", "another system's key for the plan"),
            ("alt-f3", "Option with F3 is another key"),
        ] {
            assert_eq!(read_by_the_thread(false, &keys(text)), None, "{text} ({why}) is no key that the Thread reads by itself");
        }
    }

    #[test]
    fn a_pc_reads_the_same_keys_by_its_own_secondary_key() {
        assert!(read_by_the_thread(true, &keys("ctrl-/")).is_some(), "Control-/ opens the menu of the model there");
        assert!(read_by_the_thread(true, &keys("ctrl-.")).is_some(), "Control-. opens the access");
        assert_eq!(read_by_the_thread(true, &keys("cmd-/")), None, "Command is no key of a PC's");
    }
}
