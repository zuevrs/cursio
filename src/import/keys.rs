//! The keys of another terminal, read for what each comes to in Cursio. Every reader of the keys (`tmux`, `zellij`, `kitty`, `herdr`, and the
//! `keys` function of `wezterm`, `alacritty`, `ghostty` and `plist` for iTerm2) is a pure function of the file's text, and gives a `KeyRead`: a
//! `KeyPlan` for each binding it found, in the order the file has them. A plan says the key and the words of the other terminal (`found`), the
//! command of Cursio's that does the same (`ours`, the id that `[keys]` names), the word to give that command (`line`: `cmd-t`, or `prefix c` for a
//! key after the prefix), or why there is none (`why`). A key that Cursio has no command for is LISTED with the reason and never mapped to a guess.
//!
//! What is here is what the readers share: the types, the table of a terminal's command words (`Rule`, one table for each terminal, and `best`
//! picks the row that says most), how a key becomes a word of `[keys]` (`Stroke`, in the order of modifiers that GPUI writes them and that
//! `keymap::chord` reads back), the names of keys, and `Gather`, which keeps the order, lets a later binding of a key win over an earlier one
//! (`unbind` takes it away), and stops at a number of keys that a person does not reach.
//!
//! This file has no window code, so `cursio import --keys` and the session server of another computer run it too. That the words it writes are
//! the ones the keymap reads, and that every command it names is a command that can be rebound, is pinned by `keys_tests` where the keymap is.

use super::{MOST_LINE, MOST_LINES};
use crate::graphemes;

/// The most keys that a file gives: a person's own are a few dozen and zellij's whole default set is about a hundred and thirty; a file that has
/// more is rubbish or a dump of someone else's.
pub(crate) const MOST_KEYS: usize = 500;

/// The longest that a key or the words of a command are kept for showing, in characters.
pub(crate) const MOST_SHOWN: usize = 60;

/// The most lines of a file that a reader goes through (what `import` reads of any text).
pub(crate) const LINES: usize = MOST_LINES;

/// The longest line that a reader looks at; a longer one is left whole out.
pub(crate) const LINE: usize = MOST_LINE;

/// The ids of the commands that go to a tab by its number, one to nine: the tabs are told by a number in a file of another terminal.
pub(crate) const TAB_IDS: [&str; 9] = ["tab-1", "tab-2", "tab-3", "tab-4", "tab-5", "tab-6", "tab-7", "tab-8", "tab-9"];

/// The command that goes to the tab with this number, counted from one; none for a number that is no tab of Cursio's.
pub(crate) fn tab_id(number: i64) -> Option<&'static str> {
    usize::try_from(number).ok().filter(|number| (1..=9).contains(number)).map(|number| TAB_IDS[number - 1])
}

// ---- what a reader gives ----------------------------------------------------------------------------------------------

/// A binding as the file of the other terminal has it: the key and what it does, each in its own words and cut to what a row can show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theirs {
    pub key: String,
    pub does: String,
}

impl Theirs {
    pub(crate) fn new(key: &str, does: &str) -> Theirs {
        Theirs { key: shown(key), does: shown(does) }
    }
}

/// A text of a file made fit to be shown in a row: no control characters, one space between words, cut to `MOST_SHOWN` between whole grapheme
/// clusters (a family of emoji or a flag is never torn), with an ellipsis where it was cut.
pub(crate) fn shown(text: &str) -> String {
    let text: String = text.chars().filter(|ch| !ch.is_control() || ch.is_whitespace()).collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut = graphemes::head(&text, MOST_SHOWN);
    if cut.len() < text.len() { format!("{}\u{2026}", cut.trim_end()) } else { text }
}

/// What one binding of the other terminal comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyPlan {
    /// The key and its words as the other terminal has them.
    pub found: Theirs,
    /// The command of Cursio's that does the same: its id, the bare key of `[keys]` and a row of `keymap::table`.
    pub ours: Option<&'static str>,
    /// The word that is added to that command's keys: `cmd-t`, `ctrl-alt-left`, or `prefix c` for a key after the prefix.
    pub line: Option<String>,
    /// Why there is no line, in a sentence that begins with a capital and has no full stop.
    pub why: Option<String>,
}

impl KeyPlan {
    /// A key that Cursio has a command for.
    pub(crate) fn mapped(key: &str, does: &str, command: &'static str, word: String) -> KeyPlan {
        KeyPlan { found: Theirs::new(key, does), ours: Some(command), line: Some(word), why: None }
    }

    /// A key that comes to nothing in Cursio, and why.
    pub(crate) fn left(key: &str, does: &str, why: impl Into<String>) -> KeyPlan {
        KeyPlan { found: Theirs::new(key, does), ours: None, line: None, why: Some(why.into()) }
    }

    /// Whether Cursio has a line for it.
    pub fn is_mapped(&self) -> bool {
        self.line.is_some()
    }

    /// The same binding with no line, and the reason (the key was found to have a counterpart and then could not be given).
    pub(crate) fn demoted(mut self, why: impl Into<String>) -> KeyPlan {
        self.ours = None;
        self.line = None;
        self.why = Some(why.into());
        self
    }
}

/// The key that begins a sequence of two in the file (tmux's prefix, WezTerm's leader, the first key of a kitty or Ghostty sequence), and what
/// it comes to: Cursio has ONE prefix, `keymap_prefix`, and the keys that follow it are `prefix c` in `[keys]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrefixPlan {
    pub found: Theirs,
    /// The chord word to give `keymap_prefix`: `ctrl-a`.
    pub word: Option<String>,
    /// Why there is none.
    pub why: Option<String>,
}

/// What a reader found in one file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyRead {
    pub plans: Vec<KeyPlan>,
    /// The prefix of the file, where the keys have one.
    pub prefix: Option<PrefixPlan>,
    /// What is worth knowing of the whole file, a sentence each: a part that is not read, a count that was cut.
    pub notes: Vec<String>,
}

impl KeyRead {
    /// How many keys have a line.
    pub fn mapped(&self) -> usize {
        self.plans.iter().filter(|plan| plan.is_mapped()).count()
    }

    /// How many have none.
    pub fn left(&self) -> usize {
        self.plans.len() - self.mapped()
    }

    /// Whether the file said nothing of keys that is read or listed.
    pub fn is_empty(&self) -> bool {
        self.plans.is_empty() && self.prefix.is_none()
    }
}

// ---- the table of a terminal's command words ----------------------------------------------------------------------------------

/// A row of a terminal's table: one of its commands, with the flags or words that tell which of its kinds it is, and the command of Cursio's that
/// does the same. `theirs` is the command's name (`a|b` are two names for it), then each word that must be among its arguments; a word that ends
/// with `*` is one that begins so (`+*` is any number with a plus). The case of a word is not told apart.
pub(crate) struct Rule {
    pub theirs: &'static str,
    pub ours: &'static str,
}

fn word_fits(pattern: &str, word: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(head) => word.get(..head.len()).is_some_and(|start| start.eq_ignore_ascii_case(head)),
        None => pattern.eq_ignore_ascii_case(word),
    }
}

/// The row that says most of this command: its name fits, and every word it asks for is there; of those the one that asks for most wins, and the
/// first of equals.
pub(crate) fn best<'a>(table: &'a [Rule], command: &str, words: &[String]) -> Option<&'a Rule> {
    let mut chosen: Option<(usize, &Rule)> = None;
    for rule in table {
        let mut parts = rule.theirs.split(' ').filter(|part| !part.is_empty());
        let Some(names) = parts.next() else { continue };
        if !names.split('|').any(|name| name.eq_ignore_ascii_case(command)) {
            continue;
        }
        let wanted: Vec<&str> = parts.collect();
        if wanted.iter().all(|pattern| words.iter().any(|word| word_fits(pattern, word))) && chosen.is_none_or(|(most, _)| wanted.len() > most) {
            chosen = Some((wanted.len(), rule));
        }
    }
    chosen.map(|(_, rule)| rule)
}

// ---- a key as a word of `[keys]` --------------------------------------------------------------------------------------------

/// A key with the modifiers it is pressed with, read from another terminal's spelling and not yet a word of the file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Stroke {
    pub ctrl: bool,
    pub alt: bool,
    pub cmd: bool,
    pub shift: bool,
    pub key: String,
}

/// What a word of a modifier is, for the terminals that spell them alike: Control, Option, Command and Shift. The two Cursio has no key for
/// (`hyper`, and the ones that are states and not keys) are told as a reason.
pub(crate) fn modifier(word: &str) -> Option<Result<Modifier, String>> {
    let lowered = word.trim().to_ascii_lowercase();
    Some(match lowered.as_str() {
        "ctrl" | "control" | "ctl" => Ok(Modifier::Ctrl),
        "alt" | "opt" | "option" => Ok(Modifier::Alt),
        "shift" => Ok(Modifier::Shift),
        // `super` is the Windows key on another system and Command on a Mac: the one that a shortcut of the window is made with.
        "cmd" | "command" | "super" | "win" => Ok(Modifier::Cmd),
        "hyper" => Err("Cursio has no Hyper key".to_string()),
        "meta" => Err(format!("Cursio has no Meta key apart from {}", crate::os_words::alt_key())),
        "caps_lock" | "num_lock" | "fn" | "function" => Err(format!("Cursio takes no shortcut with {lowered}")),
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Modifier {
    Ctrl,
    Alt,
    Cmd,
    Shift,
}

impl Stroke {
    pub fn hold(&mut self, modifier: Modifier) {
        match modifier {
            Modifier::Ctrl => self.ctrl = true,
            Modifier::Alt => self.alt = true,
            Modifier::Cmd => self.cmd = true,
            Modifier::Shift => self.shift = true,
        }
    }

    fn mods_word(&self) -> String {
        let mut out = String::new();
        for (held, word) in [(self.ctrl, "ctrl"), (self.alt, "alt"), (self.cmd, "cmd"), (self.shift, "shift")] {
            if held {
                out.push_str(word);
                out.push('-');
            }
        }
        out
    }

    /// The key as the word has it. With Shift held, a character that is the shifted one of a key of an American layout (`|`, `}`) is told as the key
    /// and Shift (`shift-\`), the way the window's keys are, and not as the character with Shift.
    fn key_text(&self) -> String {
        let mut chars = self.key.chars();
        match (self.shift, chars.next(), chars.next()) {
            (true, Some(only), None) => unshifted(only).to_string(),
            _ => self.key.clone(),
        }
    }

    /// Which key it is, as a word that two spellings of one key share: the modifiers in the order that is written and the key.
    pub fn id(&self) -> String {
        format!("{}{}", self.mods_word(), self.key_text())
    }

    /// The key as a shortcut of the window, in the order of modifiers that GPUI writes them: `ctrl-alt-cmd-shift-` and the key. A shortcut with no
    /// modifier but Shift is what a program is typed (a letter, Return, an arrow), and the window does not take it from the programs: only a
    /// function key stands alone.
    pub fn chord(&self) -> Result<String, String> {
        let function = self.key.strip_prefix('f').is_some_and(|number| number.parse::<u8>().is_ok());
        if !(function || self.ctrl || self.alt || self.cmd) {
            return Err(format!("A key with no {}: Cursio would take it from every program in a pane", crate::os_words::held_with()));
        }
        Ok(format!("{}{}", self.mods_word(), self.key_text()))
    }

    /// The key that follows the prefix: `prefix c`. It is bare as a rule, for the prefix before it is what keeps it from the programs.
    pub fn chain(&self) -> String {
        format!("prefix {}{}", self.mods_word(), self.key_text())
    }
}

/// A shortcut written `ctrl+shift+t` as its modifiers and its key: the key is what follows the last `+`, and a `+` that ends the text is the plus key
/// (`cmd++`, `+`).
pub(crate) fn split_plus(text: &str) -> (&str, &str) {
    match text.rsplit_once('+') {
        Some((mods, key)) if !key.is_empty() => (mods, key),
        Some((mods, _)) => (mods.trim_end_matches('+'), "+"),
        None => ("", text),
    }
}

/// Cursio's word for a key as another terminal names it. A letter is the small letter (a capital is the caller's to read: it means Shift in
/// some files and nothing in others), a name is the name Cursio's keymap knows, and anything else that is ONE character is that character:
/// a key of another layout (`ö`, `й`) is the key as it is typed. A name that Cursio does not know, and a key of more than one character (a
/// letter with its accent made of two, a flag, a family) is told as a reason, whole.
pub(crate) fn key_word(name: &str) -> Result<String, String> {
    let name = name.trim();
    let mut chars = name.chars();
    if let (Some(only), None) = (chars.next(), chars.next()) {
        if only.is_control() || only.is_whitespace() {
            return Err("It is not a key that has a name Cursio knows".to_string());
        }
        return Ok(only.to_ascii_lowercase().to_string());
    }
    let lowered = name.to_ascii_lowercase();
    let word = match lowered.as_str() {
        "up" | "uparrow" | "arrow_up" | "arrowup" => "up",
        "down" | "downarrow" | "arrow_down" | "arrowdown" => "down",
        "left" | "leftarrow" | "arrow_left" | "arrowleft" => "left",
        "right" | "rightarrow" | "arrow_right" | "arrowright" => "right",
        "enter" | "return" | "kp_enter" | "numpadenter" => "enter",
        "escape" | "esc" => "escape",
        "tab" => "tab",
        "space" | "spc" => "space",
        "backspace" | "bspace" | "back" => "backspace",
        "delete" | "del" | "dc" | "kp_delete" => "delete",
        "insert" | "ins" | "ic" => "insert",
        "home" => "home",
        "end" => "end",
        "pageup" | "page_up" | "pgup" | "ppage" | "prior" => "pageup",
        "pagedown" | "page_down" | "pgdn" | "pgdown" | "npage" => "pagedown",
        "menu" | "context_menu" | "apps" => "menu",
        "plus" => "+",
        "minus" => "-",
        "equal" | "equals" => "=",
        "comma" => ",",
        "period" | "dot" => ".",
        "slash" => "/",
        "backslash" => "\\",
        "semicolon" => ";",
        "apostrophe" | "quote" => "'",
        "grave" | "grave_accent" | "backtick" => "`",
        "left_bracket" | "bracket_left" | "lbracket" | "leftbracket" => "[",
        "right_bracket" | "bracket_right" | "rbracket" | "rightbracket" => "]",
        "zero" | "digit_0" => "0",
        "one" | "digit_1" => "1",
        "two" | "digit_2" => "2",
        "three" | "digit_3" => "3",
        "four" | "digit_4" => "4",
        "five" | "digit_5" => "5",
        "six" | "digit_6" => "6",
        "seven" | "digit_7" => "7",
        "eight" | "digit_8" => "8",
        "nine" | "digit_9" => "9",
        other => {
            // `Key1` of Alacritty and WezTerm's `Numpad1` are the digit.
            let digit = other.strip_prefix("key").or_else(|| other.strip_prefix("numpad")).filter(|rest| rest.len() == 1).and_then(|rest| rest.chars().next());
            if let Some(digit) = digit.filter(char::is_ascii_digit) {
                return Ok(digit.to_string());
            }
            let number = other.strip_prefix('f').and_then(|number| number.parse::<u8>().ok()).filter(|number| (1..=35).contains(number));
            return match number {
                Some(number) => Ok(format!("f{number}")),
                None => Err(format!("Cursio has no key called {}", shown(name))),
            };
        }
    };
    Ok(word.to_string())
}

/// The key that a character stands for on the keys of an American layout when Shift is held: iTerm2 stores `}` for Shift and `]`.
pub(crate) fn unshifted(ch: char) -> char {
    match ch {
        '!' => '1',
        '@' => '2',
        '#' => '3',
        '$' => '4',
        '%' => '5',
        '^' => '6',
        '&' => '7',
        '*' => '8',
        '(' => '9',
        ')' => '0',
        '_' => '-',
        '+' => '=',
        '{' => '[',
        '}' => ']',
        '|' => '\\',
        ':' => ';',
        '"' => '\'',
        '<' => ',',
        '>' => '.',
        '?' => '/',
        '~' => '`',
        other => other.to_ascii_lowercase(),
    }
}

// ---- keeping what a reader finds ----------------------------------------------------------------------------------------------------

/// A plan that is held, with how the file said which key it is and, for the second key of a sequence, which key was the first.
struct Held {
    id: String,
    leader: Option<(String, String)>,
    plan: KeyPlan,
}

/// What a reader keeps while it goes through a file. A key that comes twice is one: the later binding is the one in force, so it takes the place
/// of the earlier, and an `unbind` takes the key away. The sequences of two keys whose first key is not the same one are told apart at the end: Cursio has
/// one prefix, so the most used first key is it, and the keys that follow another are listed with the reason.
#[derive(Default)]
pub(crate) struct Gather {
    held: Vec<Held>,
    pub prefix: Option<PrefixPlan>,
    notes: Vec<String>,
    over: bool,
}

impl Gather {
    /// `id` says which key of the file it is (the table it is in and its words normalised), so that the same key twice is one.
    pub fn add(&mut self, id: String, plan: KeyPlan) {
        self.put(id, None, plan);
    }

    /// The second key of a sequence of two: `leader` is the word of the first key and `leader_text` its words in the file.
    pub fn add_after(&mut self, id: String, leader: (String, String), plan: KeyPlan) {
        self.put(id, Some(leader), plan);
    }

    fn put(&mut self, id: String, leader: Option<(String, String)>, plan: KeyPlan) {
        self.unbind(&id);
        if self.held.len() >= MOST_KEYS {
            self.over = true;
            return;
        }
        self.held.push(Held { id, leader, plan });
    }

    /// The key is no longer bound: a later line took it away.
    pub fn unbind(&mut self, id: &str) {
        if let Some(at) = self.held.iter().position(|held| held.id == id) {
            self.held.remove(at);
        }
    }

    /// A sentence about the whole file, said once.
    pub fn note(&mut self, text: impl Into<String>) {
        let text = text.into();
        if !self.notes.contains(&text) {
            self.notes.push(text);
        }
    }

    pub fn finish(mut self) -> KeyRead {
        // The first key that most sequences begin with is the prefix; a file that has said its prefix (`self.prefix`) has no need of the count.
        if self.prefix.is_none() {
            let mut counts: Vec<(&(String, String), usize)> = Vec::new();
            for held in &self.held {
                if let Some(leader) = &held.leader {
                    match counts.iter_mut().find(|(known, _)| known.0 == leader.0) {
                        Some((_, count)) => *count += 1,
                        None => counts.push((leader, 1)),
                    }
                }
            }
            let mut top: Option<(&(String, String), usize)> = None;
            for (leader, count) in counts {
                if top.is_none_or(|(_, most)| count > most) {
                    top = Some((leader, count));
                }
            }
            if let Some((leader, _)) = top {
                self.prefix = Some(PrefixPlan { found: Theirs::new(&leader.1, "starts a sequence"), word: Some(leader.0.clone()), why: None });
            }
        }
        let prefix = self.prefix.as_ref().and_then(|prefix| prefix.word.clone());
        let mut plans = Vec::with_capacity(self.held.len());
        for held in self.held {
            let plan = match (&held.leader, &prefix) {
                (Some((word, text)), Some(prefix)) if word != prefix => {
                    held.plan.demoted(format!("Cursio has one prefix, and this key follows {} and not {}", shown(text), prefix))
                }
                _ => held.plan,
            };
            plans.push(plan);
        }
        if self.over {
            self.notes.push(format!("Only the first {MOST_KEYS} keys of the file are read"));
        }
        KeyRead { plans, prefix: self.prefix, notes: self.notes }
    }
}

/// The lines of a text that a reader goes through, with their numbers from one: no more than `LINES`, and a line of more than `LINE` bytes is
/// not read (the second part says how many were not, and whether the text was longer than the lines that are read).
pub(crate) fn lines_of(text: &str) -> (Vec<(usize, &str)>, usize, bool) {
    let mut out = Vec::new();
    let (mut long, mut cut) = (0, false);
    for (at, line) in text.lines().enumerate() {
        if at >= LINES {
            cut = true;
            break;
        }
        if line.len() > LINE {
            long += 1;
            continue;
        }
        out.push((at + 1, line));
    }
    (out, long, cut)
}

/// The notes about a text that was longer than is read, in the words every reader uses.
pub(crate) fn say_limits(gather: &mut Gather, long: usize, cut: bool) {
    if cut {
        gather.note(format!("The file is longer than {LINES} lines, and only those are read"));
    }
    if long > 0 {
        let (lines, are) = if long == 1 { ("line", "is") } else { ("lines", "are") };
        gather.note(format!("{} {lines} {are} longer than {LINE} characters and {are} not read", crate::diff::thousands_en(long)));
    }
}
