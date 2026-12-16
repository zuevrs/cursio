//! Editing the keys as data and arithmetic: the keys a command has now, what a press would run, what it costs the programs in a pane to lose a
//! key, and what goes in the file after an edit. The Keyboard page (`settings_ui/keyboard_page.rs`) draws these and holds no rule of its own, so
//! each rule is a test here and not a click in a window.
//!
//! A command's keys are `Token`s. The file writes them as words (`cmd-shift-p`), the page shows them as a Mac draws them (`⇧⌘P`), and a token that is
//! not a single chord (a second key after the prefix, a double tap of a modifier, two or three chords one after another) joins the list with the
//! work that gives it a meaning.

use super::chord::{Chord, Mods};
use super::layout::Layout;
use super::taps::Tap;
use super::table::{self, Row, row_of};
use crate::config::KeysConfig;
use gpui_kit::{App, KeyContext, Keystroke};
use std::collections::HashMap;

/// One of the keys of a command, as the file has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    /// One key with its modifiers: `cmd-shift-p`.
    Chord(Chord),
    /// The key after the prefix (`keymap_prefix`): `prefix c` in the file. The prefix itself is not in the word, so a chain follows the prefix when
    /// a person changes it.
    Chain(Chord),
    /// A modifier tapped twice, with no other key between the taps: `double-cmd` in the file.
    Double(Tap),
    /// Two or three chords one after another, joined by `>` in the file (`ctrl-a>c`, `cmd-k>cmd-s`): the window waits after each for the next
    /// (`chains.rs`, `listen.rs`). Never one chord and never more than `SEQUENCE_MOST`.
    Sequence(Vec<Chord>),
}

/// The word that starts a chain in the file.
const CHAIN_WORD: &str = "prefix ";

/// The word that starts a double tap in the file; a modifier follows it.
const DOUBLE_WORD: &str = "double-";

/// What joins the chords of a sequence in the file. `>` is also a key (`shift-.` on a US keyboard types it), so it is a joint only where a whole
/// chord stands before it (`sequence_pieces`).
const SEQUENCE_JOIN: char = '>';

/// The most chords that one sequence holds. A longer one is a thing to remember and not a shortcut, and the wait for the next chord is only
/// `chains::HOLD` long for each.
pub const SEQUENCE_MOST: usize = 3;

/// The words of a file that holds `>` cut at each `>` that has a whole chord before it: `a>>b` is `a` and `>b`, `a>>` is `a` and `>`, `cmd->` is
/// itself (the `>` of a chord comes after `cmd-`, which is no chord). A piece may still be no chord, which the caller finds out.
fn sequence_pieces(word: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut start = 0;
    for (at, joint) in word.char_indices() {
        if joint == SEQUENCE_JOIN && Chord::parse(&word[start..at]).is_some() {
            pieces.push(&word[start..at]);
            start = at + SEQUENCE_JOIN.len_utf8();
        }
    }
    pieces.push(&word[start..]);
    pieces
}

/// What a word with `>` in it is as a sequence: its chords, or the count of them when they are too many (each a chord).
enum Pieces {
    Chords(Vec<Chord>),
    TooMany(usize),
    NotKeys,
}

fn read_sequence(word: &str) -> Pieces {
    let pieces = sequence_pieces(word);
    let Some(chords) = pieces.iter().map(|piece| Chord::parse(piece)).collect::<Option<Vec<Chord>>>() else {
        return Pieces::NotKeys;
    };
    match chords.len() {
        0 | 1 => Pieces::NotKeys,
        count if count > SEQUENCE_MOST => Pieces::TooMany(count),
        _ => Pieces::Chords(chords),
    }
}

impl Token {
    /// Reads a word of the file; nothing for a word that is no key.
    pub fn parse(word: &str) -> Option<Token> {
        let word = word.trim();
        if let Some(key) = word.strip_prefix(CHAIN_WORD) {
            return Chord::parse(key).map(Token::Chain);
        }
        if let Some(modifier) = word.strip_prefix(DOUBLE_WORD) {
            return Tap::parse(modifier).map(Token::Double);
        }
        // A word that is one chord is one (`cmd->` and a lone `>` are chords); one that holds a `>` after a whole chord is a sequence.
        if let Some(chord) = Chord::parse(word) {
            return Some(Token::Chord(chord));
        }
        match read_sequence(word) {
            Pieces::Chords(chords) => Some(Token::Sequence(chords)),
            _ => None,
        }
    }

    /// How many chords a word has when it is a sequence that is too long, for the line that says so; `None` for every other word (the page
    /// says "is not a key").
    pub fn too_long(word: &str) -> Option<usize> {
        match read_sequence(word.trim()) {
            Pieces::TooMany(count) => Some(count),
            _ => None,
        }
    }

    /// The word the file has for it, in GPUI's order of modifiers.
    pub fn unparse(&self) -> String {
        match self {
            Token::Chord(chord) => chord.unparse(),
            Token::Chain(chord) => format!("{CHAIN_WORD}{}", chord.unparse()),
            Token::Double(tap) => format!("{DOUBLE_WORD}{}", tap.word()),
            Token::Sequence(chords) => chords.iter().map(Chord::unparse).collect::<Vec<_>>().join(&SEQUENCE_JOIN.to_string()),
        }
    }

    /// How the page draws it, where the prefix is not known: `⇧⌘P`, `Prefix C` for a chain, the modifier twice (`⌘⌘`, and `Double Shift` on a PC) for a double tap, and the
    /// chords of a sequence one after another with a space between (`⌘K ⌘S`).
    pub fn glyphs(&self) -> String {
        match self {
            Token::Chord(chord) => chord.glyphs(),
            Token::Chain(chord) => tr_f!("Prefix {}", chord.glyphs()),
            Token::Double(tap) => tap.twice(),
            Token::Sequence(chords) => chords.iter().map(Chord::glyphs).collect::<Vec<_>>().join(" "),
        }
    }

    /// How a line of words draws it when the prefix is known: `⌃B C` for a chain after `⌃B`.
    pub fn glyphs_after(&self, prefix: Option<&Chord>) -> String {
        match (self, prefix) {
            (Token::Chain(chord), Some(prefix)) => format!("{} {}", prefix.glyphs(), chord.glyphs()),
            _ => self.glyphs(),
        }
    }

    /// Whether it is a key after the prefix.
    pub fn is_chain(&self) -> bool {
        matches!(self, Token::Chain(_))
    }

    /// Whether it is a modifier tapped twice.
    #[cfg(test)]
    pub fn is_double(&self) -> bool {
        matches!(self, Token::Double(_))
    }

    /// Whether it is two or three chords one after another.
    pub fn is_sequence(&self) -> bool {
        matches!(self, Token::Sequence(_))
    }
}

/// The keys a command has before a person says otherwise: the table's chords, and the key after the prefix that tmux has for it where a prefix
/// is set.
pub fn default_tokens(row: &Row, keys: &KeysConfig) -> Vec<Token> {
    let mut out: Vec<Token> = row.default_chords().iter().filter_map(|word| Token::parse(word)).collect();
    if row.rebindable && super::chains::prefix_of(keys).is_some() {
        out.extend(super::chains::default_words(row.id).iter().filter_map(|word| Token::parse(word)));
    }
    out
}

#[cfg(test)]
thread_local! {
    /// How many times this thread has read the keys of a row (`tokens_of`): a test counts what a pass over the table costs in these, and never in time.
    static ROWS_READ: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many times the keys of a row have been read on this thread so far: a test takes the difference over the pass that it asks about.
#[cfg(test)]
pub(super) fn rows_read() -> usize {
    ROWS_READ.with(std::cell::Cell::get)
}

/// The keys a command has now, in the order the page lists them: what the file gave it, or what the table does. A word of the file that is no
/// key is left out, and a key that is there twice is there once.
pub fn tokens_of(row: &Row, keys: &KeysConfig) -> Vec<Token> {
    #[cfg(test)]
    ROWS_READ.with(|read| read.set(read.get() + 1));
    let mut out: Vec<Token> = Vec::new();
    match keys.rows.get(row.id).filter(|_| row.rebindable) {
        Some(list) => {
            for token in list.iter().filter_map(|word| Token::parse(word)) {
                if !out.contains(&token) {
                    out.push(token);
                }
            }
        }
        None => out = default_tokens(row, keys),
    }
    out
}

/// Whether the keys of the command are other than the table's: a file that spells the table's keys another way has not changed it.
pub fn is_changed(row: &Row, keys: &KeysConfig) -> bool {
    row.rebindable && tokens_of(row, keys) != default_tokens(row, keys)
}

/// What the file keeps for a list of keys: nothing when it is the table's own (the line is taken out), the words otherwise (an empty list is a
/// command with no key).
pub fn stored(row: &Row, keys: &KeysConfig, tokens: &[Token]) -> Option<Vec<String>> {
    (tokens != default_tokens(row, keys).as_slice()).then(|| tokens.iter().map(Token::unparse).collect())
}

/// The list after `token` is given to the command: in the place of the one at `at`, or at the end. A key that the list has already is not put twice.
pub fn with(list: &[Token], at: Option<usize>, token: Token) -> Vec<Token> {
    let mut out: Vec<Token> = list.to_vec();
    match at.filter(|at| *at < out.len()) {
        Some(at) => out[at] = token.clone(),
        None => out.push(token.clone()),
    }
    // The same key twice is one: the first of them stays where it is.
    let mut seen: Vec<Token> = Vec::new();
    out.retain(|one| {
        let fresh = !seen.contains(one);
        if fresh {
            seen.push(one.clone());
        }
        fresh
    });
    out
}

/// The list without the key at `at`.
pub fn without(list: &[Token], at: usize) -> Vec<Token> {
    let mut out = list.to_vec();
    if at < out.len() {
        out.remove(at);
    }
    out
}

// ---- what a press can be --------------------------------------------------------------------------------------------------------------------

/// What the page hears when a key is pressed while it records one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Esc alone: leave the keys as they are.
    Cancel,
    /// Backspace or Delete alone: this key is no longer one of the command's.
    Remove,
    /// A modifier alone, or a press that is the start of a longer one: nothing to say yet.
    Waiting,
    /// Command, Option, Control or Shift pressed and let go alone: one tap, which is half of a double tap. The page counts the two (`taps::Taps`),
    /// because this has no time in it.
    Tapped(Tap),
    /// A press that cannot be a shortcut, and why, in a sentence.
    Refused(&'static str),
    /// A shortcut.
    Chord(Chord),
}

/// The modifiers of a press, as the keymap names them.
pub fn mods_of(press: &Keystroke) -> Mods {
    let held = press.modifiers;
    Mods { ctrl: held.control, alt: held.alt, shift: held.shift, cmd: held.platform }
}

/// Whether a key is one of the function keys, which a person may use with no modifier (programs in a pane use them too, which `care` says).
fn is_function_key(key: &str) -> bool {
    key.strip_prefix('f').is_some_and(|number| number.parse::<u8>().is_ok_and(|number| (1..=35).contains(&number)))
}

/// Whether a press is the AltGr key of a PC keyboard typing a character: Windows says AltGr as Control and Alt held together, and what the key makes on a layout that has it (the `@` of the Q of a German
/// keyboard, `€`, `ł`) is the press's `key_char`. Such a press is text and no chord of the letter that the key sits on, as the field reads it (`chat_ui::field_keys::altgr_types`). A Mac says no such thing, so
/// the caller asks it of a PC alone.
fn altgr_types(press: &Keystroke) -> bool {
    let held = &press.modifiers;
    held.control && held.alt && !held.platform && !held.function && press.key_char.as_deref().is_some_and(|typed| typed.chars().any(|ch| !ch.is_control() && !ch.is_whitespace()))
}

/// What a press is when it is recorded as a shortcut of the window. `layout` is the keyboard in use, where it can be asked: a sign that Shift made
/// (`}` on a US keyboard) is written as the table writes its own (`shift-]`), so that the chord is the same one the table has. On a PC a press of AltGr that types a character is no shortcut at all (`altgr_types`).
pub fn hear(press: &Keystroke, layout: Option<&Layout>) -> Heard {
    let mods = mods_of(press);
    let key = press.key.as_str();
    match key {
        "escape" if mods == Mods::NONE => return Heard::Cancel,
        "backspace" | "delete" if mods == Mods::NONE => return Heard::Remove,
        // A modifier let go by itself is what a double tap is made of: it is not a key by itself.
        "shift" | "control" | "alt" | "platform" if mods == Mods::NONE => return Tap::of_key(key).map_or(Heard::Waiting, Heard::Tapped),
        "shift" | "control" | "alt" | "platform" | "function" | "fn" => return Heard::Waiting,
        _ => {}
    }
    // A key that Windows keeps for itself (the Windows key and what is pressed with it, Alt and Tab, Control and Alt and Delete) never reaches a command of the window, or is the system's own for every window.
    if let Some(why) = super::windows_keeps::why(super::windows::windows_keys(), key, mods) {
        return Heard::Refused(why);
    }
    // On a PC, Control with Alt and a character is the AltGr key typing it: the person's text, which the table keeps clear of (rule 4 of `windows.rs`). Recorded as the chord of the letter it sits on
    // (`ctrl-alt-q` for the `@` of a German keyboard) it would take that character away from every program, in every pane and field of the window.
    if super::windows::windows_keys() && altgr_types(press) {
        return Heard::Refused(tr!("That key cannot be used for a shortcut"));
    }
    // Only a press that holds Command, Control or Option is a shortcut of the window: a plain key, and Shift with it, belongs to the program in the pane.
    if !mods.cmd && !mods.ctrl && !mods.alt && !is_function_key(key) {
        return Heard::Refused(hold_words(super::windows::windows_keys()));
    }
    let chord = Chord::new(mods, key);
    let chord = layout.map_or_else(|| chord.clone(), |layout| layout.spelled(&chord));
    if Chord::parse(&chord.unparse()).as_ref() != Some(&chord) {
        return Heard::Refused(tr!("That key cannot be used for a shortcut"));
    }
    Heard::Chord(chord)
}

/// What is said to a plain key that is pressed while the page listens for a shortcut: which keys to hold with it, as the system writes them. A Mac holds Command, Control
/// or Option; a PC holds Control or Alt, for the Windows key is the system's own and never arrives as part of a shortcut of the window.
fn hold_words(pc: bool) -> &'static str {
    let keys = |mods: Mods| if pc { mods.pc_words() } else { mods.mac_glyphs() };
    let (cmd, ctrl, alt) = (keys(Mods { cmd: true, ..Mods::NONE }), keys(Mods { ctrl: true, ..Mods::NONE }), keys(Mods { alt: true, ..Mods::NONE }));
    // One whole sentence for each system, so that a language puts the keys where its own sentence has them.
    super::live::kept(if pc {
        tr_f!("Hold {ctrl} or {alt} with the key: a plain key goes to the program in the pane", ctrl = ctrl, alt = alt)
    } else {
        tr_f!("Hold {cmd}, {ctrl} or {alt} with the key: a plain key goes to the program in the pane", cmd = cmd, ctrl = ctrl, alt = alt)
    })
}

/// Whether a program in a pane is given this chord as one of its own keys: Control with a letter, and Option (Alt) alone. On a PC the window's own keys are Control with Shift (rule 1 of
/// `windows.rs`) and Alt with Shift (rule 2), which no program in a pane is given, so a chord with Shift in it is none of these there.
fn is_given_to_a_pane(chord: &Chord) -> bool {
    let window_key_of_a_pc = super::windows::windows_keys() && chord.mods.shift;
    !chord.mods.cmd && !window_key_of_a_pc && ((chord.mods.ctrl && chord.is_char_key()) || (chord.mods.alt && !chord.mods.ctrl))
}

/// What a chord costs the programs in a pane, in a sentence, when it is one that they use: Control with a letter is what a shell and an editor are
/// given, and Option alone is how a shell moves by a word. The window takes the key, so the program no longer gets it.
pub fn care(token: &Token) -> Option<String> {
    // The first chord of a sequence is waited on: a program in a pane gets it after a short wait, or at once when the next key is not the sequence's.
    if let Token::Sequence(chords) = token {
        let first = chords.first()?;
        let plain = !first.mods.cmd && !first.mods.ctrl && !first.mods.alt && first.is_char_key();
        let costly = is_given_to_a_pane(first);
        return (costly || plain).then(|| {
            tr_f!(
                "{} starts a sequence, so a shell or an editor in a pane gets it after a short wait, or when the next key is none of the sequence's",
                first.glyphs()
            )
        });
    }
    // The key after the prefix is a plain key and goes to no program: the prefix before it is what costs a key, and that is said once, under the prefix.
    let Token::Chord(chord) = token else { return None };
    let costly = is_given_to_a_pane(chord);
    costly.then(|| {
        tr_f!(
            "{} is a key that a shell or an editor in a pane uses too. The window takes it, so the program does not get it",
            chord.glyphs()
        )
    })
}

// ---- who has a key ---------------------------------------------------------------------------------------------------------------------------

/// The contexts that a context is inside of, nearest first: where a key bound in `Workspace` is also heard.
fn parents(context: &str) -> Vec<&'static str> {
    match context {
        "Terminal" | "Chat" | "Palette" => vec!["Workspace"],
        // The pane where a shell waits for a command has the context of a Terminal and `Prompt` besides (`view::terminal_context`): the keys of the Terminal and of the window are heard there too.
        other if other == table::PROMPT => vec![table::TERMINAL, table::WORKSPACE],
        other if other == crate::chat_ui::BAR_CONTEXT => vec!["Chat", "Workspace"],
        other if other == super::table::PEEK_CONTEXT => vec!["Workspace"],
        _ => Vec::new(),
    }
}

/// Whether two contexts can both hold the keyboard at once: they are the same, one is inside the other, or one is the whole window.
pub fn overlap(a: &str, b: &str) -> bool {
    a.is_empty() || b.is_empty() || a == b || parents(a).contains(&b) || parents(b).contains(&a)
}

/// Whether two commands, by their ids, take turns on a key that both have, so that they are no clash: Find next, which has the key where a find bar is open, and a command of `Prompt`,
/// which the pane puts away then (`view::terminal_context`). The table has the two on one key on purpose (Go to recent folder is on Find next's own chord), and whoever gives either of them
/// the key is not told about the other.
pub fn take_turns(first: &str, second: &str) -> bool {
    let at_a_prompt = |id: &str| row_of(id).is_some_and(|row| row.contexts().all(|context| context == table::PROMPT));
    (first == "find-next" && at_a_prompt(second)) || (second == "find-next" && at_a_prompt(first))
}

/// The names of the contexts from the window's root to the one that has the keyboard.
fn stack_names(context: &str) -> Vec<&str> {
    match context {
        "" | "Workspace" => vec!["Workspace"],
        "Terminal" | "Chat" | "Palette" => vec!["Workspace", context],
        other if other == table::PROMPT => vec![table::WORKSPACE, table::TERMINAL, other],
        other if other == crate::chat_ui::BAR_CONTEXT => vec!["Workspace", "Chat", other],
        other if other == super::table::PEEK_CONTEXT => vec!["Workspace", other],
        other => other.split(" > ").collect(),
    }
}

fn stack_of(context: &str) -> Vec<KeyContext> {
    stack_names(context)
        .into_iter()
        .map(|name| {
            let mut one = KeyContext::default();
            one.add(name.to_string());
            one
        })
        .collect()
}

/// Every place the keyboard can be that some command has keys in: one stack of contexts for each, without a stack twice.
fn places() -> Vec<&'static str> {
    let mut all: Vec<&'static str> = Vec::new();
    for row in table::all() {
        for context in row.contexts() {
            let context = if context.is_empty() { "Workspace" } else { context };
            if !all.contains(&context) {
                all.push(context);
            }
        }
    }
    all
}

/// The other command that this press runs, where `row` has keys: in any place the keyboard can be that `row`'s own keys work in or that is inside
/// one of them (a key given to a command of the window is shadowed by the terminal's own use of it). What the keymap runs is asked, so that a
/// press that arrives as another key than the table writes it (a twin on a French keyboard) is met as well. When more than one command has the press, it is the first of `holders`.
/// The Keyboard page asks `holders` itself, since it names every command that would lose the key; this one stays for the tests of what a press runs.
#[cfg(test)]
pub fn taken_by(cx: &App, row: &Row, press: &Keystroke) -> Option<&'static Row> {
    holders(cx, row, press).first().copied()
}

/// Every other command that this press runs in the places `taken_by` looks in, each once. A command that cannot be changed comes before one that can, because the Keyboard page offers to take the key
/// from the one it names, and that offer frees nothing while another holder of the key stays out of its reach. The rest follow the order of the table: the order in which the places are met moves
/// whenever another command is given a key in a place of its own, and a key would then be said to be taken by another command each time.
pub fn holders(cx: &App, row: &Row, press: &Keystroke) -> Vec<&'static Row> {
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let mut held: Vec<&'static Row> = Vec::new();
    for place in places() {
        // A place matters to the command when it is one of its own contexts, inside one of them, or the command works anywhere.
        let matters = row.contexts().any(|own| overlap(own, place));
        if !matters {
            continue;
        }
        let (found, _) = keymap.bindings_for_input(std::slice::from_ref(press), &stack_of(place));
        let Some(action) = found.first().map(|binding| binding.action().boxed_clone()) else { continue };
        if let Some(other) = table::all().iter().find(|other| other.id != row.id && !take_turns(row.id, other.id) && other.action().partial_eq(&*action))
            && !held.iter().any(|already| already.id == other.id)
        {
            held.push(other);
        }
    }
    held.sort_by_key(|other| (other.rebindable, table::all().iter().position(|each| each.id == other.id)));
    held
}

/// A chord as it is compared between commands: Shift and a sign (`cmd-shift-]`) are the one key that makes the shifted sign (`cmd-}`), which is what
/// the keymap hears of the press. Letters keep their Shift.
pub fn same_key(chord: &Chord) -> Chord {
    const SHIFTED: [(char, char); 21] = [
        ('`', '~'), ('1', '!'), ('2', '@'), ('3', '#'), ('4', '$'), ('5', '%'), ('6', '^'), ('7', '&'), ('8', '*'), ('9', '('), ('0', ')'),
        ('-', '_'), ('=', '+'), ('[', '{'), (']', '}'), ('\\', '|'), (';', ':'), ('\'', '"'), (',', '<'), ('.', '>'), ('/', '?'),
    ];
    let mut chars = chord.key.chars();
    if let (true, Some(only), None) = (chord.mods.shift, chars.next(), chars.next())
        && let Some((_, shifted)) = SHIFTED.iter().find(|(plain, _)| *plain == only)
    {
        return Chord { mods: chord.mods.with_shift(false), key: shifted.to_string() };
    }
    chord.clone()
}

/// A key written as it is compared between commands: `cmd-shift-]` and `cmd-}` are one key (`same_key`). What a preset asks is whether the command has a key already.
pub fn same_token(token: &Token) -> Token {
    match token {
        Token::Chord(chord) => Token::Chord(same_key(chord)),
        Token::Chain(chord) => Token::Chain(same_key(chord)),
        Token::Double(tap) => Token::Double(*tap),
        Token::Sequence(chords) => Token::Sequence(chords.iter().map(same_key).collect()),
    }
}

/// Whether a press is the key `held`: the same key, or the key that stands for it on the layout in use (its twin).
pub fn arrives_as(held: &Chord, press: &Chord, layout: Option<&Layout>) -> bool {
    same_key(held) == same_key(press) || layout.and_then(|layout| layout.twin_of(held)).is_some_and(|twin| same_key(&twin) == same_key(press))
}

/// Whether a key of a command is the one that a press runs: the same key as the one that was recorded or as the press itself, or the key that
/// stands for it on the layout in use (its twin, which is what arrives when the key is pressed on a keyboard that cannot type it as written).
pub fn runs_on(held: &Token, recorded: &Token, press: &Chord, layout: Option<&Layout>) -> bool {
    match (held, recorded) {
        (Token::Chord(held), Token::Chord(recorded)) => same_key(held) == same_key(recorded) || arrives_as(held, press, layout),
        // The key after the prefix is the character that is typed, so the key that was recorded and the one that is pressed are the same word.
        (Token::Chain(held), Token::Chain(recorded)) => same_key(held) == same_key(recorded) || same_key(held) == same_key(press),
        // A double tap is the modifier and nothing else: the press is no part of it.
        (Token::Double(held), Token::Double(recorded)) => held == recorded,
        // A sequence is the same chords in the same order: the press is one of them and settles nothing alone.
        (Token::Sequence(held), Token::Sequence(recorded)) => held.iter().map(same_key).eq(recorded.iter().map(same_key)),
        _ => false,
    }
}

/// Two commands that have the same key where the keyboard can be in both, as the file says them: the pair and the key. A key that is bound twice on
/// purpose in places that cannot both hold the keyboard (`cmd-k` clears a terminal and opens the palette in a Thread) is no pair. The keys of a command are read once for the
/// whole pass and the commands that hold a key are found by the key, so the pass does not grow with the square of the commands.
pub fn clashes(keys: &KeysConfig) -> Vec<(&'static Row, &'static Row, Chord)> {
    let rows = table::all();
    let held: Vec<Vec<Chord>> = rows
        .iter()
        .map(|row| tokens_of(row, keys).iter().filter_map(|token| if let Token::Chord(chord) = token { Some(same_key(chord)) } else { None }).collect())
        .collect();
    // The commands that have a key, by the key, in the order of the table. A command with no chord has none to share: the rows made for the commands of the palette have none
    // until a person gives one (`commands.rs`).
    let mut holders: HashMap<&Chord, Vec<usize>> = HashMap::new();
    for (at, chords) in held.iter().enumerate() {
        for chord in chords {
            let list = holders.entry(chord).or_default();
            if list.last() != Some(&at) {
                list.push(at);
            }
        }
    }
    let mut found: Vec<(&'static Row, &'static Row, Chord)> = Vec::new();
    for (at, first) in rows.iter().enumerate() {
        // The commands after this one that have one of its keys, with the place of the key in its list: in the order of the table, and of this command's keys for one command.
        let mut meets: Vec<(usize, usize)> = Vec::new();
        for (nth, chord) in held[at].iter().enumerate() {
            if !held[at][..nth].contains(chord) {
                meets.extend(holders[chord].iter().filter(|&&other| other > at).map(|&other| (other, nth)));
            }
        }
        meets.sort_unstable();
        for (other, nth) in meets {
            let second = &rows[other];
            if first.contexts().any(|a| second.contexts().any(|b| overlap(a, b))) && !take_turns(first.id, second.id) {
                found.push((first, second, held[at][nth].clone()));
            }
        }
    }
    found
}

/// An entry that types a key (`send.rs`) and a command that have the same chord where a Terminal pane has the keyboard: the entry's id, the command
/// and the key. The entry is bound in the `Terminal` context, so the commands of the whole window and of the Terminal are met and those of a Thread
/// (cmd-k opens the palette there) are not; an entry whose key is no key binds nothing and clashes with nothing.
pub fn send_clashes(keys: &KeysConfig) -> Vec<(&str, &'static Row, Chord)> {
    let mut found: Vec<(&str, &'static Row, Chord)> = Vec::new();
    for (id, words) in &keys.rows {
        if super::send::key_of(id).is_none_or(|key| !super::send::is_key(key)) {
            continue;
        }
        let mut mine: Vec<Chord> = Vec::new();
        for chord in words.iter().filter_map(|word| Chord::parse(word)).map(|chord| same_key(&chord)) {
            if !mine.contains(&chord) {
                mine.push(chord);
            }
        }
        for row in table::all().iter().filter(|row| row.contexts().any(|context| overlap(context, "Terminal"))) {
            for token in tokens_of(row, keys) {
                if let Token::Chord(chord) = token
                    && mine.contains(&same_key(&chord))
                    && !found.iter().any(|(entry, held, key)| *entry == id.as_str() && held.id == row.id && *key == same_key(&chord))
                {
                    found.push((id.as_str(), row, same_key(&chord)));
                }
            }
        }
    }
    found
}

/// The command that already has `chord` after the prefix, other than `row`. A key after the prefix is heard wherever the prefix is, so no place
/// is asked.
pub fn chain_taken_by(keys: &KeysConfig, row: &Row, chord: &Chord) -> Option<&'static Row> {
    let wanted = same_key(chord);
    table::all().iter().filter(|other| other.id != row.id && other.rebindable).find(|other| {
        tokens_of(other, keys).iter().any(|token| matches!(token, Token::Chain(held) if same_key(held) == wanted))
    })
}

/// The command that already has a double tap of `tap`, other than `row`. A double tap is heard wherever the window is, so no place is asked.
pub fn double_taken_by(keys: &KeysConfig, row: &Row, tap: Tap) -> Option<&'static Row> {
    table::all().iter()
        .filter(|other| other.id != row.id && other.rebindable)
        .find(|other| tokens_of(other, keys).iter().any(|token| matches!(token, Token::Double(held) if *held == tap)))
}

/// Two commands that have the same double tap: the pair and the modifier.
pub fn double_clashes(keys: &KeysConfig) -> Vec<(&'static Row, &'static Row, Tap)> {
    let mut found: Vec<(&'static Row, &'static Row, Tap)> = Vec::new();
    let taps_of = |row: &Row| -> Vec<Tap> { tokens_of(row, keys).iter().filter_map(|token| if let Token::Double(tap) = token { Some(*tap) } else { None }).collect() };
    for (at, first) in table::all().iter().enumerate().filter(|(_, row)| row.rebindable) {
        let mine = taps_of(first);
        if mine.is_empty() {
            continue;
        }
        for second in table::all()[at + 1..].iter().filter(|row| row.rebindable) {
            let theirs = taps_of(second);
            for tap in mine.iter().filter(|tap| theirs.contains(tap)) {
                found.push((first, second, *tap));
            }
        }
    }
    found
}

/// The chords that a key walks from the first press to the last, for the keys that are more than one: a sequence's own, and a key after the prefix as
/// the prefix and the key (so that `ctrl-b>c` and `prefix c` meet as the one path they are, which is what `chains::Machine` makes of both).
fn path_of(token: &Token, prefix: Option<&Chord>) -> Option<Vec<Chord>> {
    match token {
        Token::Sequence(chords) => Some(chords.iter().map(same_key).collect()),
        Token::Chain(chord) => prefix.map(|prefix| vec![same_key(prefix), same_key(chord)]),
        _ => None,
    }
}

/// The chords that any key made of chords walks, as `waits` reads them: a chord is a path of one, and the rest are `path_of`'s. None for a double tap, and for a key after the
/// prefix when there is no prefix to go with it.
pub(super) fn whole_path(token: &Token, prefix: Option<&Chord>) -> Option<Vec<Chord>> {
    match token {
        Token::Chord(chord) => Some(vec![same_key(chord)]),
        other => path_of(other, prefix),
    }
}

/// Two commands that have the same path of chords, at least one of them a sequence: the pair and the path. (Two keys after the prefix are
/// `chain_clashes`.) The commands that one chord is the start of, and a sequence goes on from, are no pair: the chord runs after the wait.
pub fn sequence_clashes(keys: &KeysConfig) -> Vec<(&'static Row, &'static Row, Vec<Chord>)> {
    let prefix = super::chains::prefix_of(keys);
    let paths_of = |row: &Row| -> Vec<(bool, Vec<Chord>)> {
        tokens_of(row, keys).iter().filter_map(|token| path_of(token, prefix.as_ref()).map(|path| (token.is_sequence(), path))).collect()
    };
    let mut found: Vec<(&'static Row, &'static Row, Vec<Chord>)> = Vec::new();
    for (at, first) in table::all().iter().enumerate().filter(|(_, row)| row.rebindable) {
        let mine = paths_of(first);
        if mine.is_empty() {
            continue;
        }
        for second in table::all()[at + 1..].iter().filter(|row| row.rebindable) {
            let theirs = paths_of(second);
            for (is_sequence, path) in &mine {
                let same = theirs.iter().any(|(other_is_sequence, other)| other == path && (*is_sequence || *other_is_sequence));
                if same && !found.iter().any(|(a, b, held)| a.id == first.id && b.id == second.id && held == path) {
                    found.push((first, second, path.clone()));
                }
            }
        }
    }
    found
}

/// How a path of chords is said in a line of words: `⌘K ⌘S`.
pub fn path_glyphs(path: &[Chord]) -> String {
    path.iter().map(Chord::glyphs).collect::<Vec<_>>().join(" ")
}

/// A key that waits for a longer one (k4 of `build184`): `short` is a command whose whole key, one chord or a shorter sequence, is also the start of a
/// sequence of `long`, so pressing it runs the command only when the time for the next chord is over, or another key shows that the sequence was not
/// meant (`chains::Machine`). It is no fault and the file is not told off for it (`problems`); the Keyboard page says it under both rows (`wait_words`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wait {
    pub short: &'static Row,
    pub short_path: Vec<Chord>,
    pub long: &'static Row,
    pub long_path: Vec<Chord>,
}

/// Every key that waits for a longer one, each pair once, in the order of the table. The table gives no command a sequence, so a file with no `>` in it
/// has no wait and the page of a person who wrote none is asked nothing.
pub fn waits(keys: &KeysConfig) -> Vec<Wait> {
    if keys.rows.values().flatten().all(|word| !word.contains(SEQUENCE_JOIN)) {
        return Vec::new();
    }
    let prefix = super::chains::prefix_of(keys);
    let mut longs: Vec<(&'static Row, Vec<Chord>)> = Vec::new();
    for row in table::all().iter().filter(|row| row.rebindable) {
        for token in tokens_of(row, keys).iter().filter(|token| token.is_sequence()) {
            if let Some(path) = path_of(token, prefix.as_ref()) {
                longs.push((row, path));
            }
        }
    }
    let mut found: Vec<Wait> = Vec::new();
    for short in table::all().iter().filter(|row| row.rebindable) {
        for token in tokens_of(short, keys) {
            let Some(whole) = whole_path(&token, prefix.as_ref()) else { continue };
            for (long, path) in &longs {
                let goes_on = path.len() > whole.len() && path[..whole.len()] == whole[..];
                let known = found.iter().any(|held| held.short.id == short.id && held.short_path == whole && held.long.id == long.id && held.long_path == *path);
                if goes_on && !known {
                    found.push(Wait { short, short_path: whole.clone(), long, long_path: path.clone() });
                }
            }
        }
    }
    found
}

/// What a row says under its name when its key waits for a longer one, or is the longer one that another command's key waits for: one sentence, and a
/// count of the others when there are more. None when nothing of its waits.
pub fn wait_words(row: &Row, keys: &KeysConfig) -> Option<String> {
    let mut told: Vec<String> = Vec::new();
    for wait in waits(keys) {
        if wait.short.id == row.id {
            told.push(tr_f!(
                "{} is also the start of {} ({}): Cursio waits a moment for the next key, and this runs when none comes",
                path_glyphs(&wait.short_path),
                path_glyphs(&wait.long_path),
                tr!(wait.long.words)
            ));
        } else if wait.long.id == row.id {
            told.push(tr_f!(
                "{} starts like the key of {}, which now waits a moment for another key before it runs",
                path_glyphs(&wait.long_path),
                tr!(wait.short.words)
            ));
        }
    }
    let first = told.first()?.clone();
    // English says the same two words for one more and for several, and a language that does not has the three forms of its count.
    Some(if told.len() == 1 { first } else { tr_n!(told.len() - 1, "{first}. {n} more like it", "{first}. {n} more like it", first = first) })
}

/// What a row says under its name when one of its keys is a sequence: how it is pressed, in words. None for a row that has none.
pub fn sequence_words(row: &Row, keys: &KeysConfig) -> Option<String> {
    let token = tokens_of(row, keys).into_iter().find(Token::is_sequence)?;
    Some(tr_f!("{}: press the keys one after another, with no more than a second and a half between them", token.glyphs()))
}

/// Two commands that have the same key after the prefix: the pair and the key.
pub fn chain_clashes(keys: &KeysConfig) -> Vec<(&'static Row, &'static Row, Chord)> {
    let mut found: Vec<(&'static Row, &'static Row, Chord)> = Vec::new();
    let chains_of = |row: &Row| -> Vec<Chord> {
        tokens_of(row, keys).iter().filter_map(|token| if let Token::Chain(chord) = token { Some(same_key(chord)) } else { None }).collect()
    };
    for (at, first) in table::all().iter().enumerate().filter(|(_, row)| row.rebindable) {
        let mine = chains_of(first);
        if mine.is_empty() {
            continue;
        }
        for second in table::all()[at + 1..].iter().filter(|row| row.rebindable) {
            let theirs = chains_of(second);
            for chord in mine.iter().filter(|chord| theirs.contains(chord)) {
                found.push((first, second, chord.clone()));
            }
        }
    }
    found
}

// ---- what is wrong with the file -----------------------------------------------------------------------------------------------------------

/// How far apart two words are, counting a letter put in, taken out or changed as one step (for "did you mean").
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut last = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = if x == y { last } else { 1 + last.min(above).min(row[j]) };
            last = above;
        }
    }
    row[b.len()]
}

/// The command whose id is nearest to `id`, when it is near enough to be a slip of the hand.
pub(super) fn nearest(id: &str) -> Option<&'static str> {
    table::all().iter().map(|row| (distance(id, row.id), row.id)).filter(|(apart, _)| *apart <= 2).min().map(|(_, id)| id)
}

/// What is wrong with `[keys]` and `keymap_prefix`, a line each, in plain words: a command that is not one, a key that is no key, a command that
/// cannot be changed, and two commands that now have the same key. The commands and keys that are right still work.
pub fn problems(keys: &KeysConfig) -> Vec<String> {
    let mut out = keys.problems.clone();
    for (id, words) in &keys.rows {
        // An entry that turns a key mode on or off (`modes.rs`) is told there, where what the file defines is known.
        if super::modes::is_entry(id) {
            continue;
        }
        if let Some(key) = super::send::key_of(id) {
            // An entry that types a key (`send.rs`): the key has to be one that `cursio keys` knows, and its words are chords.
            if !super::send::is_key(key) {
                out.push(tr_f!("keys.{id}: \"{key}\" is not a key to type (they are written like ctrl-u, alt-b or f5): it is left out", id = id, key = key));
                continue;
            }
            for word in words {
                if Chord::parse(word).is_some() {
                    continue;
                }
                out.push(match Token::parse(word) {
                    // A key after the prefix and a double tap are keys of a command, and an entry that types a key takes one chord at a time.
                    Some(_) => tr_f!(
                        "keys.{id}: \"{word}\" is more than one chord: an entry that types a key takes single chords, like {}: it is left out",
                        crate::os_words::example_chord("cmd-shift-u"),
                        id = id,
                        word = word
                    ),
                    None => tr_f!(
                        "keys.{id}: \"{word}\" is not a key (they are written like {}): it is left out",
                        crate::os_words::example_chord("cmd-shift-u"),
                        id = id,
                        word = word
                    ),
                });
            }
            continue;
        }
        let Some(row) = row_of(id) else {
            out.push(match nearest(id) {
                Some(near) => tr_f!("keys.{id} is not a command (did you mean {near}?)", id = id, near = near),
                None => tr_f!("keys.{id} is not a command: it is left out", id = id),
            });
            continue;
        };
        if !row.rebindable {
            out.push(tr_f!("keys.{id} is the system's own and keeps its key", id = id));
            continue;
        }
        for word in words {
            if Token::parse(word).is_none() {
                out.push(match Token::too_long(word) {
                    // Never one chord, so English has only the many form; a language that counts by three forms has all of them.
                    Some(count) => tr_n!(
                        count,
                        "keys.{id}: \"{word}\" is {n} chord one after another and a sequence has at most {most}: it is left out",
                        "keys.{id}: \"{word}\" is {n} chords one after another and a sequence has at most {most}: it is left out",
                        id = id,
                        word = word,
                        most = SEQUENCE_MOST
                    ),
                    None => tr_f!(
                        "keys.{id}: \"{word}\" is not a key (they are written like {}): it is left out",
                        crate::os_words::example_chord("cmd-shift-p"),
                        id = id,
                        word = word
                    ),
                });
            }
        }
    }
    if let Some(prefix) = &keys.prefix
        && Chord::parse(prefix).is_none()
    {
        out.push(tr_f!("keymap_prefix: \"{prefix}\" is not a key (it is written like ctrl-b): chains are off", prefix = prefix));
    }
    for (first, second, chord) in clashes(keys) {
        out.push(tr_f!("{} and {} both have {}: only one of them runs", tr!(first.words), tr!(second.words), chord.glyphs()));
    }
    for (id, row, chord) in send_clashes(keys) {
        out.push(tr_f!("keys.{id} and {} both have {}: in a terminal pane the entry is heard first", tr!(row.words), chord.glyphs(), id = id));
    }
    out.extend(super::modes::problems(keys));
    out.extend(super::scripts::problems(keys));
    out.extend(super::run_commands::problems(keys));
    let prefix = super::chains::prefix_of(keys);
    for row in table::all().iter().filter(|row| row.rebindable) {
        if prefix.is_none() && keys.rows.contains_key(row.id) && tokens_of(row, keys).iter().any(Token::is_chain) {
            out.push(tr_f!("keys.{}: a key after the prefix, and keymap_prefix is not set: it does nothing", row.id));
        }
    }
    for (first, second, chord) in chain_clashes(keys) {
        out.push(tr_f!("{} and {} both have {} after the prefix: only one of them runs", tr!(first.words), tr!(second.words), chord.glyphs()));
    }
    for (first, second, path) in sequence_clashes(keys) {
        out.push(tr_f!("{} and {} both have {}: only one of them runs", tr!(first.words), tr!(second.words), path_glyphs(&path)));
    }
    for (first, second, tap) in double_clashes(keys) {
        out.push(tr_f!("{} and {} both have a double tap of {}: only one of them runs", tr!(first.words), tr!(second.words), tap.glyph()));
    }
    if let Some(prefix) = &prefix {
        for row in prefix_holders(keys, prefix) {
            out.push(tr_f!("{} is the prefix and also a key of {}: in a terminal pane the prefix is heard first", prefix.glyphs(), tr!(row.words)));
        }
    }
    out
}

/// The commands that have `prefix` as a key of their own where a terminal pane has the keyboard, which hears the prefix first and never gives them the press, in the order of the
/// table. A command in a place that a terminal is not in (a Thread) has the key to itself, and a command that cannot be changed has no word of the file to be told by. This is what a
/// chord that is about to become the prefix meets, as `problems` says it of the prefix that the file has.
pub fn prefix_holders(keys: &KeysConfig, prefix: &Chord) -> Vec<&'static Row> {
    let wanted = Token::Chord(same_key(prefix));
    table::all()
        .iter()
        .filter(|row| row.rebindable && row.contexts().any(|context| overlap(context, "Terminal")))
        .filter(|row| tokens_of(row, keys).iter().any(|held| same_token(held) == wanted))
        .collect()
}

#[cfg(test)]
mod language_tests;
