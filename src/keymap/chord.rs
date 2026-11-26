//! A chord as the keymap writes it (`cmd-shift-p`), held as data so that the rest of the keymap can reason about it without the window: which of
//! the four modifiers, and which key. The words follow GPUI's own (`cmd`, `ctrl`, `alt`, `shift`; a key is the character it types, or its name:
//! `enter`, `tab`, `up`, `f10`), and `unparse` writes the order GPUI writes them in, so that a chord from here and the keymap's own compare equal
//! as text.

/// Which modifiers a chord holds. Fn is not one of them: no shortcut of the window asks for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub cmd: bool,
}

impl Mods {
    pub const NONE: Mods = Mods { ctrl: false, alt: false, shift: false, cmd: false };

    pub fn with_shift(self, on: bool) -> Mods {
        Mods { shift: on, ..self }
    }

    /// How many are held.
    #[cfg(test)]
    pub fn count(self) -> usize {
        [self.ctrl, self.alt, self.shift, self.cmd].into_iter().filter(|held| *held).count()
    }

    /// The modifier that the library calls the secondary key (`Modifiers::secondary`, which a click that picks more and a Return that does the other thing read): Command on a Mac,
    /// Control on a PC (`pc`). A line that names it asks for it here, and says it with `glyphs`.
    pub fn secondary(pc: bool) -> Mods {
        if pc { Mods { ctrl: true, ..Mods::NONE } } else { Mods { cmd: true, ..Mods::NONE } }
    }

    /// The modifiers as a person reads them on the keys of the system the window runs on: a Mac's glyphs (`⌥`), and on a PC, where the window binds the keys of `windows.rs`, a PC's
    /// words (`Alt`). This is for a line that names a key by itself ("hold Option"), where a chord's `glyphs` has no key to follow them.
    pub fn glyphs(self) -> String {
        if super::windows::windows_keys() { self.pc_words() } else { self.mac_glyphs() }
    }

    /// The modifiers as a person reads them on a Mac's keys: Control, Option, Shift, Command in the system's order, with nothing between them (`⇧⌘`).
    pub fn mac_glyphs(self) -> String {
        let mut out = String::new();
        for (held, glyph) in [(self.ctrl, '⌃'), (self.alt, '⌥'), (self.shift, '⇧'), (self.cmd, '⌘')] {
            if held {
                out.push(glyph);
            }
        }
        out
    }

    /// The modifiers as a person reads them on a PC's keys: the Windows key, Control, Alt and Shift, each by the word on its cap, with a plus between them (`Ctrl+Shift`).
    pub fn pc_words(self) -> String {
        let held = [(self.cmd, "Win"), (self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")];
        held.into_iter().filter(|(held, _)| *held).map(|(_, word)| word).collect::<Vec<_>>().join("+")
    }
}

/// One keystroke of a shortcut: the modifiers and the key.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    pub mods: Mods,
    pub key: String,
}

/// What a word of a modifier does to the held ones.
type Hold = fn(&mut Mods);

/// The words of modifiers that GPUI's parser takes, with the modifier each one is.
const MODIFIER_WORDS: [(&str, Hold); 9] = [
    ("ctrl", |mods| mods.ctrl = true),
    ("control", |mods| mods.ctrl = true),
    ("alt", |mods| mods.alt = true),
    ("option", |mods| mods.alt = true),
    ("shift", |mods| mods.shift = true),
    ("cmd", |mods| mods.cmd = true),
    ("command", |mods| mods.cmd = true),
    ("super", |mods| mods.cmd = true),
    ("win", |mods| mods.cmd = true),
];

/// The glyphs that the page draws and a person may type or paste into a box, each as the word it says (a modifier with its plus, so that `⇧⌘P` is `shift+cmd+p`).
const TYPED_GLYPHS: [(char, &str); 14] = [
    ('⌃', "ctrl+"),
    ('⌥', "alt+"),
    ('⇧', "shift+"),
    ('⌘', "cmd+"),
    ('↑', "up"),
    ('↓', "down"),
    ('←', "left"),
    ('→', "right"),
    ('↩', "enter"),
    ('⇥', "tab"),
    ('⎋', "escape"),
    ('⌫', "backspace"),
    ('⌦', "delete"),
    ('−', "-"),
];

/// The short names that are on the caps for words of GPUI's, as a person types them into a box.
const TYPED_NAMES: [(&str, &str); 3] = [("opt", "alt"), ("return", "enter"), ("esc", "escape")];

/// The keys that have a name and not a character: where they are on the keyboard does not change with the layout.
const NAMED_KEYS: [&str; 16] = [
    "up", "down", "left", "right", "tab", "enter", "escape", "space", "backspace", "delete", "pageup", "pagedown", "home", "end", "insert", "menu",
];

impl Chord {
    pub fn new(mods: Mods, key: &str) -> Chord {
        Chord { mods, key: key.to_string() }
    }

    /// Reads `cmd-shift-p`, `cmd--` (the minus key), `ctrl-shift-,` and `shift-f10`. Nothing for a chord that is not one: no key, a modifier
    /// word that is not GPUI's, or more than one key. A sequence of strokes (`ctrl-b %`) is not one chord: the words around it split it first.
    pub fn parse(text: &str) -> Option<Chord> {
        let mut rest = text.trim();
        if rest.is_empty() || rest.contains(char::is_whitespace) {
            return None;
        }
        let mut mods = Mods::NONE;
        // A modifier word is taken only when a dash and more follow it: `cmd--` is the minus key, `cmd-` has no key at all, and a lone `-` is
        // the minus key with nothing before it.
        'words: while rest.len() > 1
            && let Some((word, after)) = rest.split_once('-')
        {
            if after.is_empty() {
                return None;
            }
            for (name, set) in MODIFIER_WORDS {
                if word.eq_ignore_ascii_case(name) {
                    set(&mut mods);
                    rest = after;
                    continue 'words;
                }
            }
            break;
        }
        // What is left is the key: one character, or a name.
        let one = rest.chars().count() == 1;
        let named = NAMED_KEYS.contains(&rest)
            || (rest.starts_with('f') && rest[1..].parse::<u8>().is_ok_and(|number| (1..=35).contains(&number)));
        if !one && !named {
            return None;
        }
        // GPUI's key for a capital letter is the small letter with Shift held.
        let key = if one && rest.chars().all(|c| c.is_ascii_uppercase()) {
            mods.shift = true;
            rest.to_ascii_lowercase()
        } else {
            rest.to_string()
        };
        Some(Chord { mods, key })
    }

    /// Reads a key as a person types it into a box: modifiers and a key joined by a plus, a dash or a space, in any case (`Cmd+K`, `ctrl-shift-p`, `cmd + shift + p`), the Mac's glyphs as the page
    /// draws them (`⇧⌘P`), and a plus or a minus that ends the text after a separator as the key itself (`cmd++`, `cmd+-`). Nothing for a text with no modifier in it (`k` and `tab` are words),
    /// for modifiers alone, and for words that are no key.
    pub fn typed(text: &str) -> Option<Chord> {
        let mut said = text.trim().to_lowercase();
        for (glyph, word) in TYPED_GLYPHS {
            said = said.replace(glyph, word);
        }
        let apart = |c: char| c == '+' || c == '-' || c.is_whitespace();
        let mut key = None;
        let mut ends = said.chars().rev();
        if let (Some(last @ ('+' | '-')), Some(before)) = (ends.next(), ends.next())
            && apart(before)
        {
            key = Some(last.to_string());
            said.pop();
        }
        let mut words: Vec<String> = said.split(apart).filter(|word| !word.is_empty()).map(str::to_string).collect();
        words.extend(key);
        if words.len() < 2 {
            return None;
        }
        for word in &mut words {
            if let Some((_, name)) = TYPED_NAMES.iter().find(|(short, _)| word == short) {
                *word = name.to_string();
            }
        }
        Chord::parse(&words.join("-"))
    }

    /// The chord as GPUI writes it: Control, Option, Command, then Shift, then the key.
    pub fn unparse(&self) -> String {
        let mut out = String::new();
        for (held, word) in [(self.mods.ctrl, "ctrl"), (self.mods.alt, "alt"), (self.mods.cmd, "cmd"), (self.mods.shift, "shift")] {
            if held {
                out.push_str(word);
                out.push('-');
            }
        }
        out.push_str(&self.key);
        out
    }

    /// Whether the key is a character that a layout may put somewhere else, and not one with a name.
    pub fn is_char_key(&self) -> bool {
        self.key.chars().count() == 1
    }

    /// Whether the chord holds Command or Control: the shortcuts of the window, as against a letter that a terminal or a field is given.
    pub fn is_command_chord(&self) -> bool {
        self.mods.cmd || self.mods.ctrl
    }

    /// The chord as a person reads it on the keys of the system the window runs on: a Mac's glyphs (`⇧⌘P`), and on a PC, where the window binds the keys
    /// of `windows.rs`, a PC's words (`Ctrl+Shift+P`).
    pub fn glyphs(&self) -> String {
        if super::windows::windows_keys() { self.pc_words() } else { self.mac_glyphs() }
    }

    /// The chord as a person reads it on a Mac's keys: `⇧⌘P`. Control, Option, Shift, Command in the system's order, then the key; the minus is
    /// the true minus sign, as the palette has always drawn it.
    pub fn mac_glyphs(&self) -> String {
        let mut out = self.mods.mac_glyphs();
        out.push_str(&key_glyph(&self.key));
        out
    }

    /// The chord as a person reads it on a PC's keys: `Ctrl+Shift+P`. The Windows key, Control, Alt and Shift, each followed by a plus, then the key by the name
    /// that the keyboard and the menus of Windows give it.
    pub fn pc_words(&self) -> String {
        let mut out = self.mods.pc_words();
        if !out.is_empty() {
            out.push('+');
        }
        out.push_str(&pc_key(&self.key));
        out
    }
}

/// How a key is written in a shortcut on a PC: a letter in capitals, a named key by the word on its cap. The caps are printed in Latin letters whatever the language of the window is
/// (`Enter`, `Esc`, `Del`, and `Ctrl`, `Alt` and `Shift` in `Mods::pc_words`), and a button of the window says some of these words too (a row of the language's table for `Delete` would change the
/// button with the key); `Space` is the one word that a window of another language says in its own, as `hotkey::pc_label` does for the same key.
pub fn pc_key(key: &str) -> String {
    match key {
        "up" => "Up".into(),
        "down" => "Down".into(),
        "left" => "Left".into(),
        "right" => "Right".into(),
        "enter" => "Enter".into(),
        "tab" => "Tab".into(),
        "escape" => "Esc".into(),
        "backspace" => "Backspace".into(),
        "delete" => "Del".into(),
        "pageup" => "PgUp".into(),
        "pagedown" => "PgDn".into(),
        "home" => "Home".into(),
        "end" => "End".into(),
        "space" => tr!("Space").into(),
        "insert" => "Ins".into(),
        "menu" => "Menu".into(),
        other => other.to_uppercase(),
    }
}

/// How a key is drawn in a shortcut: a letter in capitals, an arrow as its arrow, and the others by their words (`Space` in the language of the window, as `pc_key` says it).
pub fn key_glyph(key: &str) -> String {
    match key {
        "up" => "↑".into(),
        "down" => "↓".into(),
        "left" => "←".into(),
        "right" => "→".into(),
        "enter" => "↩".into(),
        "tab" => "⇥".into(),
        "escape" => "⎋".into(),
        "backspace" => "⌫".into(),
        "delete" => "⌦".into(),
        "pageup" => "⇞".into(),
        "pagedown" => "⇟".into(),
        "home" => "↖".into(),
        "end" => "↘".into(),
        "space" => tr!("Space").into(),
        "insert" => "Ins".into(),
        "menu" => "Menu".into(),
        "-" => "−".into(),
        other => other.to_uppercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(text: &str) -> Chord {
        Chord::parse(text).unwrap_or_else(|| panic!("{text} is a chord"))
    }

    #[test]
    fn a_chord_is_read_with_its_modifiers_and_its_key() {
        let shifted = chord("cmd-shift-p");
        assert_eq!(shifted.mods, Mods { cmd: true, shift: true, ..Mods::NONE });
        assert_eq!(shifted.key, "p");
        assert_eq!(chord("ctrl-alt-cmd-j").mods.count(), 3);
        assert_eq!(chord("tab"), Chord::new(Mods::NONE, "tab"));
        assert_eq!(chord("shift-f10"), Chord::new(Mods::NONE.with_shift(true), "f10"));
        assert_eq!(chord("Command-Shift-P"), shifted, "the words are not case-sensitive, and a capital is Shift and the small letter");
    }

    #[test]
    fn the_keys_that_are_dashes_or_signs_are_keys_and_not_words() {
        assert_eq!(chord("cmd--"), Chord::new(Mods { cmd: true, ..Mods::NONE }, "-"));
        assert_eq!(chord("cmd-alt--"), Chord::new(Mods { cmd: true, alt: true, ..Mods::NONE }, "-"));
        assert_eq!(chord("cmd-+").key, "+");
        assert_eq!(chord("ctrl-shift-,").key, ",");
        assert_eq!(chord("cmd-shift-\\").key, "\\");
        assert_eq!(chord("-").key, "-");
    }

    #[test]
    fn what_is_not_a_chord_is_not_read() {
        for text in ["", "cmd-", "cmd-shift", "ctrl-b %", "hyper-x", "cmd-xx", "f99", "cmd-f0", "  "] {
            assert_eq!(Chord::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn unparse_writes_the_order_that_gpui_writes_and_read_it_back() {
        use gpui_kit::Keystroke;
        for text in [
            "cmd-shift-p", "alt-cmd-n", "ctrl-cmd-=", "alt-cmd-shift-left", "ctrl-shift-down", "cmd--", "cmd-alt-+", "shift-f10", "menu", "ctrl-tab",
            "cmd-shift-\\", "cmd-,", "cmd-1", "ctrl-cmd-space", "tab",
        ] {
            let mine = chord(text).unparse();
            let theirs = Keystroke::parse(text).unwrap().unparse(crate::testkit::keys::MAC);
            assert_eq!(mine, theirs, "{text}");
            assert_eq!(chord(&mine), chord(text));
        }
    }

    #[test]
    fn a_chord_is_drawn_as_a_mac_draws_it() {
        assert_eq!(chord("cmd-shift-p").glyphs(), "⇧⌘P");
        assert_eq!(chord("ctrl-cmd-=").glyphs(), "⌃⌘=");
        assert_eq!(chord("alt-cmd-s").glyphs(), "⌥⌘S");
        assert_eq!(chord("cmd--").glyphs(), "⌘−");
        assert_eq!(chord("cmd-alt--").glyphs(), "⌥⌘−");
        assert_eq!(chord("cmd-shift-enter").glyphs(), "⇧⌘↩");
        assert_eq!(chord("ctrl-shift-down").glyphs(), "⌃⇧↓");
        assert_eq!(chord("cmd-shift-\\").glyphs(), "⇧⌘\\");
        assert_eq!(chord("ctrl-shift-,").glyphs(), "⌃⇧,");
        assert_eq!(chord("shift-f10").glyphs(), "⇧F10");
        // The window's own tests press a Mac's keys, so `glyphs` is the Mac's here on every system; the PC's words are `pc_words`.
        assert_eq!(chord("cmd-shift-p").glyphs(), chord("cmd-shift-p").mac_glyphs());
    }

    #[test]
    fn a_chord_is_written_as_a_pc_writes_it_with_the_names_on_its_keys() {
        for (text, written) in [
            ("ctrl-shift-t", "Ctrl+Shift+T"),
            ("alt-shift-n", "Alt+Shift+N"),
            ("ctrl-,", "Ctrl+,"),
            ("ctrl--", "Ctrl+-"),
            ("ctrl-=", "Ctrl+="),
            ("ctrl-+", "Ctrl++"),
            ("ctrl-shift-\\", "Ctrl+Shift+\\"),
            ("ctrl-pagedown", "Ctrl+PgDn"),
            ("ctrl-shift-enter", "Ctrl+Shift+Enter"),
            ("ctrl-alt-shift-left", "Ctrl+Alt+Shift+Left"),
            ("ctrl-tab", "Ctrl+Tab"),
            ("shift-f10", "Shift+F10"),
            ("menu", "Menu"),
            ("f6", "F6"),
            ("cmd-t", "Win+T"),
        ] {
            assert_eq!(chord(text).pc_words(), written, "{text}");
        }
        let words = ["ctrl-alt-shift-enter", "ctrl-backspace", "ctrl-shift-down", "ctrl-shift-tab"].map(|text| chord(text).pc_words());
        for glyph in ["⌘", "⌥", "⇧", "⌃", "↩", "⌫", "↓", "⇥"] {
            assert!(words.iter().all(|written| !written.contains(glyph)), "a PC's words have no Mac glyph ({glyph}): {words:?}");
        }
    }

    /// `build202_win_left_after_build199` x4: a line that names a key by itself ("hold Option for a new tab") asks the modifiers, which say a Mac's glyph and a PC's word, and a chord's
    /// own words are made of the same two.
    #[test]
    fn a_modifier_alone_is_a_mac_s_glyph_and_a_pc_s_word_and_a_chord_is_made_of_the_same() {
        let (alt, both) = (Mods { alt: true, ..Mods::NONE }, Mods { cmd: true, shift: true, ..Mods::NONE });
        assert_eq!((alt.mac_glyphs(), alt.pc_words()), ("⌥".to_string(), "Alt".to_string()));
        assert_eq!((both.mac_glyphs(), both.pc_words()), ("⇧⌘".to_string(), "Win+Shift".to_string()), "the Mac's order, and the PC's with a plus");
        assert_eq!((Mods::NONE.mac_glyphs(), Mods::NONE.pc_words()), (String::new(), String::new()), "no modifier, no word");
        assert_eq!((Mods::secondary(false).mac_glyphs(), Mods::secondary(true).pc_words()), ("⌘".to_string(), "Ctrl".to_string()), "the secondary key is Command on a Mac and Control on a PC");
        assert_eq!(alt.glyphs(), "⌥", "the window of a test is a Mac's on every system");
        for text in ["cmd-shift-p", "ctrl-alt-up", "alt-f6", "tab"] {
            let chord = chord(text);
            assert!(chord.mac_glyphs().starts_with(&chord.mods.mac_glyphs()) && chord.pc_words().starts_with(&chord.mods.pc_words()), "{text}");
        }
    }

    #[test]
    fn a_key_with_a_name_is_told_from_a_character() {
        assert!(chord("cmd-]").is_char_key() && chord("cmd-1").is_char_key());
        assert!(!chord("cmd-up").is_char_key() && !chord("ctrl-tab").is_char_key() && !chord("shift-f10").is_char_key());
        assert!(chord("cmd-t").is_command_chord() && chord("ctrl-b").is_command_chord());
        assert!(!chord("alt-b").is_command_chord() && !chord("shift-f10").is_command_chord());
    }
}
