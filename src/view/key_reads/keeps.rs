//! The order in which a Terminal pane keeps a press for itself, put as plain facts and plain answers, so that it can be tried with no window, no keyboard and no program: the questions that
//! `key_down_read` asks of a press, one after another, until one of them takes it, in the order it asks them. `key_reads` asks them of the pane that is on the screen, for `Explain a shortcut`,
//! and puts the words of the window to the answer. Nothing here knows GPUI, a pane or those words: what it needs of the world is the press (`Press`) and what the pane is in (`Pane`), and what it
//! gives back is the first thing that keeps the press (`Kept`), or nothing where the press goes on to the program or to the text that the keyboard makes of it.
//!
//! `pc` is whether Control is the pane's own key, as it is on Windows (`cfg!(windows)` in the live handler): there Control-C copies what is selected, Control-V pastes, Control with → takes a word of
//! the suggestion in grey, and AltGr, which the system reads as Control with Alt, types the character that the keyboard makes of the key. Elsewhere none of the four is the pane's: they go to the
//! program as they always did. A keyboard of another alphabet changes none of it: GPUI names the key of every chord by the Latin letter of its place, so Control with the key that types `с` is
//! Control-C and the key that types `м` is Control-V.

/// A press as the pane reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press<'a> {
    /// The key by its name (`c`, `right`, `escape`): for a letter key, the Latin letter of its place, on a keyboard of any alphabet.
    pub key: &'a str,
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    /// Command on a Mac, the Windows key on a PC.
    pub platform: bool,
    /// The keyboard made text of the press: what AltGr types, the letter of another alphabet that the key stands for. A chord of Control has none.
    pub typed: bool,
}

/// What the pane is in, asked only when the order comes to it (some of the answers cost a look at the screen).
pub trait Pane {
    /// The pane shows an earlier time (`replay`): typing is off.
    fn stands_back(&self) -> bool;
    /// Copy mode is on.
    fn in_copy_mode(&self) -> bool;
    /// An input method is composing text in the pane.
    fn composing(&self) -> bool;
    /// A program has the screen to itself (the alternate screen): an editor, a pager, a monitor.
    fn program_has_the_screen(&self) -> bool;
    /// A suggestion in grey is shown at the prompt.
    fn suggestion_is_shown(&self) -> bool;
    /// The list that Tab opened is open.
    fn list_is_open(&self) -> bool;
    /// The line at the prompt of a shell can be asked what it is completed with.
    fn tab_asks_the_shell(&self) -> bool;
    /// What is selected has words in it, so that a copy puts something on the clipboard: a selection of blanks has none.
    fn selection_has_words(&self) -> bool;
    /// An agent that tells its screen to the pane works there, or asks a question and waits.
    fn agent_at_work(&self) -> bool;
    /// Option is Alt for the program, with this press, in this pane.
    fn option_is_alt(&self) -> bool;
}

/// What keeps a press: the first of these that does, in the order of `of`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    /// The pane shows an earlier time: it takes every key, and Escape goes back to Now.
    StandsBack,
    /// Copy mode takes every key.
    CopyMode,
    /// The input method takes every key that is not a chord of Control or Command, and Escape ends the composition.
    Composing,
    /// Shift with Page Up.
    PageUp,
    /// Shift with Page Down.
    PageDown,
    /// Shift or Command with Home.
    Oldest,
    /// Shift or Command with End.
    Newest,
    /// The rest of the suggestion in grey.
    RestOfSuggestion,
    /// A word of the suggestion in grey.
    WordOfSuggestion,
    /// A key that moves in the list that Tab opened.
    ListMove,
    /// The key that takes the chosen word of that list.
    ListTake,
    /// Tab at the prompt of a shell that can be asked.
    Completion,
    /// Control-C with words selected, on a PC: they go to the clipboard.
    Copy,
    /// Control-V on a PC, where no program has the screen: the clipboard goes in as a paste.
    Paste,
    /// Control-C while an agent works in the pane: it is told to stop.
    StopAgent,
    /// AltGr with a key that makes a character, on a PC: the pane types that character.
    AltGrText,
    /// Option held with a key that makes a character, where Option is Alt for the program: an Escape goes before the key.
    AltKey,
    /// The same where Option is not Alt: the pane types what the keyboard makes of the key.
    OptionText,
}

/// What keeps `press` in `pane`, where a PC (`pc`) or not; nothing where it goes on to the program or to the text that the keyboard makes of it.
pub fn of(pc: bool, press: &Press, pane: &dyn Pane) -> Option<Kept> {
    let Press { key, control, alt, shift, platform, typed } = *press;
    // What the pane is in takes every key, whichever it is: the time that it stands back at, copy mode, and the text that an input method composes (a chord of Control or Command is none of it).
    if pane.stands_back() {
        return Some(Kept::StandsBack);
    }
    if pane.in_copy_mode() {
        return Some(Kept::CopyMode);
    }
    if pane.composing() && !control && !platform {
        return Some(Kept::Composing);
    }
    // Shift with a paging key, and Command with Home or End, scroll the history, unless a program has the screen to itself.
    if !pane.program_has_the_screen() {
        if shift && !control && !alt && !platform {
            match key {
                "pageup" => return Some(Kept::PageUp),
                "pagedown" => return Some(Kept::PageDown),
                "home" => return Some(Kept::Oldest),
                "end" => return Some(Kept::Newest),
                _ => {}
            }
        }
        if platform && !shift && !control && !alt {
            match key {
                "home" => return Some(Kept::Oldest),
                "end" => return Some(Kept::Newest),
                _ => {}
            }
        }
    }
    let bare = !control && !alt && !platform;
    let plain = bare && !shift;
    let only_control = control && !alt && !platform && !shift;
    let only_alt = alt && !control && !platform && !shift;
    // The rest of a suggestion, or a word of it, with the keys that take it, where one is shown.
    let all = (plain && matches!(key, "right" | "end")) || (only_control && matches!(key, "f" | "e"));
    let by_word = (only_alt && matches!(key, "right" | "f")) || (pc && only_control && key == "right");
    if (all || by_word) && pane.suggestion_is_shown() {
        return Some(if by_word { Kept::WordOfSuggestion } else { Kept::RestOfSuggestion });
    }
    // The list that Tab opened takes the keys that move in it and the one that takes a word from it.
    if pane.list_is_open() {
        match key {
            "down" | "up" | "tab" | "pagedown" | "pageup" if bare => return Some(Kept::ListMove),
            "n" | "p" if only_control => return Some(Kept::ListMove),
            "enter" if plain => return Some(Kept::ListTake),
            _ => {}
        }
    }
    if key == "tab" && plain && pane.tab_asks_the_shell() {
        return Some(Kept::Completion);
    }
    // Control-C and Control-V as a PC has them: C copies what is selected and is the interrupt when nothing is, V pastes unless a program has the screen.
    if pc && only_control {
        if key == "c" && pane.selection_has_words() {
            return Some(Kept::Copy);
        }
        if key == "v" && !pane.program_has_the_screen() {
            return Some(Kept::Paste);
        }
    }
    if only_control && key == "c" && pane.agent_at_work() {
        return Some(Kept::StopAgent);
    }
    // What AltGr makes of a key is text, and the pane types it; the system reads the press as Control with Alt.
    if pc && control && alt && !platform && typed {
        return Some(Kept::AltGrText);
    }
    // Option with a key that makes a character: Alt for the program, or the character that the keyboard makes of it.
    if alt && !control && !platform && key.chars().count() == 1 {
        return Some(if pane.option_is_alt() { Kept::AltKey } else { Kept::OptionText });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the pane is in, as the facts that the order asks.
    #[derive(Clone, Copy, Default)]
    struct At {
        back: bool,
        copy_mode: bool,
        composing: bool,
        screen: bool,
        suggestion: bool,
        list: bool,
        tab: bool,
        selected: bool,
        agent: bool,
        alt: bool,
    }

    impl Pane for At {
        fn stands_back(&self) -> bool {
            self.back
        }
        fn in_copy_mode(&self) -> bool {
            self.copy_mode
        }
        fn composing(&self) -> bool {
            self.composing
        }
        fn program_has_the_screen(&self) -> bool {
            self.screen
        }
        fn suggestion_is_shown(&self) -> bool {
            self.suggestion
        }
        fn list_is_open(&self) -> bool {
            self.list
        }
        fn tab_asks_the_shell(&self) -> bool {
            self.tab
        }
        fn selection_has_words(&self) -> bool {
            self.selected
        }
        fn agent_at_work(&self) -> bool {
            self.agent
        }
        fn option_is_alt(&self) -> bool {
            self.alt
        }
    }

    /// A press written as the window writes one: the modifiers and the key, with `->` and the text that the keyboard made of it where it made some (`ctrl-alt-q->@`).
    fn press(spec: &str) -> Press<'_> {
        let (chord, typed) = match spec.split_once("->") {
            Some((chord, _)) => (chord, true),
            None => (spec, false),
        };
        let mut parts: Vec<&str> = chord.split('-').collect();
        let key = parts.pop().expect("a key");
        let has = |word: &str| parts.contains(&word);
        Press { key, control: has("ctrl"), alt: has("alt"), shift: has("shift"), platform: has("cmd"), typed }
    }

    fn kept(pc: bool, spec: &str, pane: At) -> Option<Kept> {
        of(pc, &press(spec), &pane)
    }

    /// A few keys of the Russian keyboard of Windows (KLID 00000419, `keymap::win_layout_fixtures_tests::RUSSIAN`): the key by the Latin letter of its place, and the letter that it types.
    const RUSSIAN: [(&str, &str); 6] = [("c", "с"), ("v", "м"), ("f", "а"), ("e", "у"), ("a", "ф"), ("q", "й")];

    #[test]
    fn a_pane_at_rest_keeps_no_plain_key_and_the_program_gets_it() {
        let rest = At::default();
        for pc in [true, false] {
            for spec in ["a->a", "enter", "escape", "backspace", "left", "up", "ctrl-a", "ctrl-d", "ctrl-z", "alt-left", "f5", "ctrl-shift-c", "ctrl-shift-v", "ctrl-right"] {
                assert_eq!(kept(pc, spec, rest), None, "pc {pc}: {spec}");
            }
        }
    }

    #[test]
    fn a_pane_that_stands_back_takes_every_key_before_any_other_state_or_key_does() {
        let back = At { back: true, ..At::default() };
        for pc in [true, false] {
            for spec in ["a->a", "escape", "enter", "tab", "ctrl-c", "ctrl-v", "ctrl-right", "ctrl-alt-q->@", "alt-b", "shift-pageup", "cmd-home", "right", "ctrl-f"] {
                assert_eq!(kept(pc, spec, back), Some(Kept::StandsBack), "pc {pc}: {spec}");
            }
        }
        // It comes before copy mode, composition and everything the pane has to say of a key: a selection to copy, an agent at work, a suggestion, a list, a shell to ask.
        let busy = At { back: true, copy_mode: true, composing: true, selected: true, agent: true, suggestion: true, list: true, tab: true, ..At::default() };
        for spec in ["ctrl-c", "ctrl-right", "tab", "enter", "down", "a->a"] {
            assert_eq!(kept(true, spec, busy), Some(Kept::StandsBack), "{spec}");
        }
        // Even with a selection that Control-C would copy: typing is off, and a copy of the pane's own is Control-Shift-C, which is a command of the table and not asked here.
        assert_eq!(kept(true, "ctrl-c", At { back: true, selected: true, ..At::default() }), Some(Kept::StandsBack));
    }

    #[test]
    fn copy_mode_takes_every_key_that_the_time_the_pane_stands_at_does_not() {
        let copy = At { copy_mode: true, ..At::default() };
        for pc in [true, false] {
            for spec in ["j", "k", "tab", "ctrl-c", "ctrl-v", "alt-b", "shift-pageup", "ctrl-alt-q->@", "j->о"] {
                assert_eq!(kept(pc, spec, copy), Some(Kept::CopyMode), "pc {pc}: {spec}");
            }
        }
        assert_eq!(kept(true, "j", At { copy_mode: true, composing: true, ..At::default() }), Some(Kept::CopyMode), "copy mode comes before composition");
    }

    #[test]
    fn composition_takes_every_key_but_a_chord_of_control_or_command() {
        let composing = At { composing: true, ..At::default() };
        for pc in [true, false] {
            for spec in ["a->a", "escape", "enter", "space", "tab", "left", "backspace", "alt-b", "shift-pageup", "right", "end", "j->о"] {
                assert_eq!(kept(pc, spec, composing), Some(Kept::Composing), "pc {pc}: {spec}");
            }
            // A chord of Control or Command is not part of a composition: the press goes on to what it is at rest.
            for spec in ["ctrl-a", "ctrl-d", "ctrl-right", "cmd-c", "cmd-home"] {
                assert_ne!(kept(pc, spec, composing), Some(Kept::Composing), "pc {pc}: {spec}");
            }
        }
        // What the chord is at rest it is under composition: the copy of a PC, the interrupt that stops an agent, the word of a suggestion, the text that AltGr makes.
        let all = At { composing: true, selected: true, suggestion: true, ..At::default() };
        assert_eq!(kept(true, "ctrl-c", all), Some(Kept::Copy));
        assert_eq!(kept(true, "ctrl-right", all), Some(Kept::WordOfSuggestion));
        assert_eq!(kept(true, "ctrl-alt-q->@", composing), Some(Kept::AltGrText), "AltGr holds Control: the composition does not take it");
        assert_eq!(kept(true, "ctrl-c", At { composing: true, agent: true, ..At::default() }), Some(Kept::StopAgent));
    }

    #[test]
    fn control_c_on_a_pc_copies_what_has_words_selected_and_is_the_interrupt_for_the_program_when_nothing_does() {
        let selected = At { selected: true, ..At::default() };
        assert_eq!(kept(true, "ctrl-c", selected), Some(Kept::Copy));
        assert_eq!(kept(true, "ctrl-c", At::default()), None, "nothing selected, or blanks only: the byte 3 goes to the program");
        // The program's screen does not change it: a selection was made on purpose.
        assert_eq!(kept(true, "ctrl-c", At { screen: true, ..selected }), Some(Kept::Copy));
        // On a Mac and on Linux the key is the program's whatever is selected.
        assert_eq!(kept(false, "ctrl-c", selected), None);
        // Only Control alone: with Shift it is the command of the table, with Alt it is AltGr's, with Command it is the window's.
        for spec in ["ctrl-shift-c", "ctrl-alt-c", "cmd-c", "c->c"] {
            assert_ne!(kept(true, spec, selected), Some(Kept::Copy), "{spec}");
        }
    }

    #[test]
    fn control_v_on_a_pc_pastes_unless_a_program_has_the_screen() {
        assert_eq!(kept(true, "ctrl-v", At::default()), Some(Kept::Paste));
        assert_eq!(kept(true, "ctrl-v", At { selected: true, ..At::default() }), Some(Kept::Paste), "what is selected does not change it");
        assert_eq!(kept(true, "ctrl-v", At { screen: true, ..At::default() }), None, "an editor or a pager has the key: the byte 22 goes to it");
        assert_eq!(kept(false, "ctrl-v", At::default()), None, "a Mac and Linux give the key to the program");
        for spec in ["ctrl-shift-v", "cmd-v", "v->v"] {
            assert_eq!(kept(true, spec, At::default()), None, "{spec}");
        }
    }

    #[test]
    fn control_c_stops_an_agent_at_work_on_every_system_and_a_selection_is_copied_first_on_a_pc() {
        let agent = At { agent: true, ..At::default() };
        for pc in [true, false] {
            assert_eq!(kept(pc, "ctrl-c", agent), Some(Kept::StopAgent), "pc {pc}");
            assert_eq!(kept(pc, "ctrl-d", agent), None, "only the interrupt is the stop: pc {pc}");
        }
        let both = At { agent: true, selected: true, ..At::default() };
        assert_eq!(kept(true, "ctrl-c", both), Some(Kept::Copy), "a PC copies what is selected before it stops anything");
        assert_eq!(kept(false, "ctrl-c", both), Some(Kept::StopAgent), "elsewhere the selection is not the key's");
    }

    #[test]
    fn control_right_takes_a_word_of_the_suggestion_on_a_pc_and_is_the_programs_elsewhere() {
        let shown = At { suggestion: true, ..At::default() };
        assert_eq!(kept(true, "ctrl-right", shown), Some(Kept::WordOfSuggestion));
        assert_eq!(kept(false, "ctrl-right", shown), None, "the word of a Mac's suggestion is Option with the key");
        assert_eq!(kept(true, "ctrl-right", At::default()), None, "no suggestion is shown: the step by a word goes to the program");
        for pc in [true, false] {
            assert_eq!(kept(pc, "alt-right", shown), Some(Kept::WordOfSuggestion), "pc {pc}");
            assert_eq!(kept(pc, "alt-f", shown), Some(Kept::WordOfSuggestion), "pc {pc}");
            assert_eq!(kept(pc, "right", shown), Some(Kept::RestOfSuggestion), "pc {pc}");
            assert_eq!(kept(pc, "end", shown), Some(Kept::RestOfSuggestion), "pc {pc}");
            assert_eq!(kept(pc, "ctrl-e", shown), Some(Kept::RestOfSuggestion), "pc {pc}");
            assert_eq!(kept(pc, "ctrl-f", shown), Some(Kept::RestOfSuggestion), "pc {pc}");
        }
    }

    #[test]
    fn altgr_is_the_text_that_the_key_makes_on_a_pc_and_nothing_where_the_keyboard_made_none() {
        let rest = At::default();
        // German: AltGr with Q is `@`, with E is `€`, with 7 is `{`.
        for spec in ["ctrl-alt-q->@", "ctrl-alt-e->€", "ctrl-alt-7->{"] {
            assert_eq!(kept(true, spec, rest), Some(Kept::AltGrText), "{spec}");
            assert_eq!(kept(false, spec, rest), None, "{spec}: only a PC reads Control with Alt as AltGr");
        }
        // The press that made no text is a chord of the program's: Control with Alt and the letter.
        assert_eq!(kept(true, "ctrl-alt-q", rest), None);
        // Alt alone is Option's (below), and Control alone is not AltGr.
        assert_ne!(kept(true, "alt-q->q", rest), Some(Kept::AltGrText));
        assert_ne!(kept(true, "ctrl-q->q", rest), Some(Kept::AltGrText));
    }

    #[test]
    fn option_with_a_key_that_makes_a_character_is_alt_or_the_layouts_text() {
        for pc in [true, false] {
            assert_eq!(kept(pc, "alt-b", At { alt: true, ..At::default() }), Some(Kept::AltKey), "pc {pc}");
            assert_eq!(kept(pc, "alt-b->∫", At::default()), Some(Kept::OptionText), "pc {pc}");
            assert_eq!(kept(pc, "alt-left", At::default()), None, "pc {pc}: a key with a name is no character");
            assert_eq!(kept(pc, "alt-shift-b", At { alt: true, ..At::default() }), Some(Kept::AltKey), "pc {pc}: Shift does not change it");
        }
    }

    #[test]
    fn the_scroll_keys_are_the_panes_unless_a_program_has_the_screen() {
        let rest = At::default();
        for (spec, scroll) in [("shift-pageup", Kept::PageUp), ("shift-pagedown", Kept::PageDown), ("shift-home", Kept::Oldest), ("shift-end", Kept::Newest), ("cmd-home", Kept::Oldest), ("cmd-end", Kept::Newest)] {
            assert_eq!(kept(true, spec, rest), Some(scroll), "{spec}");
            assert_eq!(kept(false, spec, rest), Some(scroll), "{spec}");
            assert_eq!(kept(true, spec, At { screen: true, ..rest }), None, "{spec}: the program has the screen");
        }
        for spec in ["pageup", "home", "ctrl-pageup", "alt-pageup", "cmd-shift-home", "cmd-pageup"] {
            assert_eq!(kept(true, spec, rest), None, "{spec}");
        }
    }

    #[test]
    fn the_list_that_tab_opened_and_the_line_that_tab_asks_about_are_the_panes() {
        let list = At { list: true, tab: true, ..At::default() };
        for spec in ["down", "up", "tab", "shift-tab", "pagedown", "pageup", "ctrl-n", "ctrl-p"] {
            assert_eq!(kept(true, spec, list), Some(Kept::ListMove), "{spec}");
        }
        assert_eq!(kept(true, "enter", list), Some(Kept::ListTake));
        for spec in ["a->a", "left", "backspace", "ctrl-a", "shift-enter", "ctrl-enter"] {
            assert_eq!(kept(true, spec, list), None, "{spec}: the shell has it, and the list follows");
        }
        let ask = At { tab: true, ..At::default() };
        assert_eq!(kept(true, "tab", ask), Some(Kept::Completion));
        assert_eq!(kept(true, "shift-tab", ask), None, "only the plain Tab is the question");
        assert_eq!(kept(true, "tab", At::default()), None);
    }

    #[test]
    fn a_russian_keyboard_changes_no_decision_a_chord_is_the_latin_key_of_its_place() {
        for (latin, cyrillic) in RUSSIAN {
            // The press of the letter itself: the Latin key, with the Cyrillic letter as the text it made. At rest the program is given the text; a state of the pane takes the key whatever it types.
            let letter = format!("{latin}->{cyrillic}");
            assert_eq!(kept(true, &letter, At::default()), None, "{cyrillic}");
            assert_eq!(kept(true, &letter, At { back: true, ..At::default() }), Some(Kept::StandsBack), "{cyrillic}");
            assert_eq!(kept(true, &letter, At { copy_mode: true, ..At::default() }), Some(Kept::CopyMode), "{cyrillic}");
            assert_eq!(kept(true, &letter, At { composing: true, ..At::default() }), Some(Kept::Composing), "{cyrillic}");
            // Control with the letter has no text and is the chord of the Latin key of its place: Ctrl+С is Control-C, Ctrl+М is Control-V, Ctrl+А and Ctrl+У are Control-F and Control-E.
            let at = At { selected: true, suggestion: true, ..At::default() };
            let told = match latin {
                "c" => Some(Kept::Copy),
                "v" => Some(Kept::Paste),
                "f" | "e" => Some(Kept::RestOfSuggestion),
                _ => None,
            };
            assert_eq!(kept(true, &format!("ctrl-{latin}"), at), told, "Ctrl+{cyrillic}");
            // The same chord where nothing is selected and no suggestion shown: only the paste is the pane's.
            let told = if latin == "v" { Some(Kept::Paste) } else { None };
            assert_eq!(kept(true, &format!("ctrl-{latin}"), At::default()), told, "Ctrl+{cyrillic} at rest");
            // Control with Alt makes no text on this keyboard (no AltGr layer for the letters): the chord is the program's.
            assert_eq!(kept(true, &format!("ctrl-alt-{latin}"), At::default()), None, "Ctrl+Alt+{cyrillic}");
        }
    }
}
