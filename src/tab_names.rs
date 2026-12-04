//! What a tab is called: the name a person types for it, the title a program sets for its pane, and whether that title is only what the agent says of every session it runs. Text
//! work with no window in it, so what reads a name or a title (the control commands, the tests of the scratch folders) need not have the row of tabs.

/// The longest name a tab is given; a tab shows far less, but the name is
/// the user's.
pub const MAX_NAME: usize = 60;

/// The longest title a program may set for its pane (`clean_title`).
pub const MAX_TITLE: usize = 200;

/// What was typed as the name of a tab, tidied: one line, no run of blanks,
/// not too long: a name over `MAX_NAME` is cut and ends with an ellipsis, so
/// that the cut says it is one and does not pass for the end of a word. A name
/// with nothing in it means "no name": the tab goes back to showing what is
/// running in it.
pub fn clean_name(typed: &str) -> Option<String> {
    tidy(typed, MAX_NAME)
}

/// What a field that renames a tab shows while it is empty, when there was a name in it (the person cleared it, or has not typed yet and the label
/// that stood there is still to be replaced): what an empty name does, which is what `clean_name` says, so the words are true wherever the field is
/// kept (the tab's own, the menu of the rail, the card of the sessions). Rex: "Leave the name empty to restore the default." It is as short as it
/// can be and still be a sentence, since a tab of the strip is not wide and a hint that is cut at its edge says less than none.
pub const TAB_NAME_CLEARED: &str = tr_const!("Empty: automatic name");
/// The same for a session in the card of the sessions: with no name given it is called by its own title (what the agent calls it).
pub const SESSION_NAME_CLEARED: &str = tr_const!("Empty: its own title");
/// What a field that renames a tab shows while it is empty and there was no name in it to take away: what the field is for.
pub const TAB_NAME_ASKED: &str = tr_const!("Name this tab");

/// The hint of a field that renames a tab: what an empty name does where a name was (or a label is) there to be cleared, and what the field is for
/// where nothing was.
pub fn tab_name_hint(something_was_there: bool) -> &'static str {
    if something_was_there { tr!(TAB_NAME_CLEARED) } else { tr!(TAB_NAME_ASKED) }
}

/// What a program set as the title of its pane, tidied as a name is, but let run to `MAX_TITLE`: a pane's head and the palette have
/// room for far more than a tab has, and the cut is there to keep a title of a megabyte out of every frame, not to shorten a real one.
pub fn clean_title(title: &str) -> Option<String> {
    tidy(title, MAX_TITLE)
}

/// Whether a title is only what an agent says of every session it runs, and so no name for this one: its mark or a spinner in front, its own name, the
/// folder it is in, and the dashes and bars that join them. Confirmed against the screens that `vendors/real_screens` recorded: omp's `π > zuevrs` (and
/// `π >` before it knows the folder, `π ⠋ zuevrs` at work), Claude Code's `✳ Claude Code` (`◐ Claude Code` at work), Codex's folder (`⠸ zuevrs` at work),
/// OpenCode's `OpenCode`; what is a name is `✳ PONG reply test`, `Reply with PONG | zuevrs` and `OC | PONG reply test`. A pane that wore a name through a
/// switch of its form keeps it until a title comes that is not of this shape (`Terminal::heading`, build225 item 3).
pub fn is_default_title(title: &str, folder: Option<&str>) -> bool {
    let Some(title) = clean_title(title) else {
        return true;
    };
    let words: Vec<&str> = title.split(' ').filter(|word| !is_ornament(word)).collect();
    if words.is_empty() {
        return true;
    }
    let said = words.join(" ").to_lowercase();
    let is = |name: &str| said == name.trim().to_lowercase();
    // A program that titles itself by its folder says the name that the folder has on the disk, and for a folder that was made for a Thread with no project that is a date and an id, which no person gave
    // (the tab says the folder in two words: `thread_scratch::display_name`).
    folder.is_some_and(is)
        || crate::thread_scratch::made_of(&said).is_some()
        || crate::vendors::all().iter().map(|vendor| vendor.spec()).any(|card| {
            [card.key, card.display_name, card.chip_label, card.tui_binary].into_iter().chain(card.binaries.iter().copied()).chain(card.aliases.iter().copied()).any(is)
        })
}

/// A word of a title that is no word of a name: a bar, a dash or an arrow, a spinner or a sign (nothing in it that a person reads), and a mark of one
/// character (omp's `π`, Claude Code's `✳`); a letter or a digit of its own is a word.
pub(crate) fn is_ornament(word: &str) -> bool {
    !word.chars().any(char::is_alphanumeric) || (word.chars().count() == 1 && !word.is_ascii())
}

/// Whether a title is nothing but the path of a program on Windows (`C:\windows\System32\WindowsPowerShell\v1.0\powershell.exe`): the console of a pane says that
/// as its title from the moment its program starts until the program says one of its own, so it is what the shell is and no name for the pane (a tab called
/// by it was cut at `C:\windows\System32\Win`). A drive or a share first, then the folders, then a file that ends in `.exe` and nothing after it; a title that
/// has more than the path in it (`C:\windows\system32\cmd.exe - npm run dev`), a folder, or the bare name of a program is a title. Windows keeps such a title and
/// calls the pane by the name of its program (`os_shell::profile`), so only the other systems ask.
#[cfg(not(windows))]
pub fn is_program_path(title: &str) -> bool {
    let title = title.trim();
    let bytes = title.as_bytes();
    let drive = bytes.len() > 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/');
    let share = title.starts_with("\\\\");
    if !(drive || share) || title.chars().any(char::is_control) {
        return false;
    }
    let file = title.rsplit(['\\', '/']).next().unwrap_or("");
    file.len() > ".exe".len() && file.get(file.len() - ".exe".len()..).is_some_and(|ending| ending.eq_ignore_ascii_case(".exe"))
}

pub(crate) fn tidy(text: &str, longest: usize) -> Option<String> {
    // What is not for the eye (a zero-width mark, one that turns the text round) is no part of a name that is read, and a word that was only
    // that is no word: it goes before the blanks are counted, or the blanks on both sides of it would stay as two. A joiner between two letters
    // or two emoji is not of it: it is what makes a family one picture and keeps the half-space of a Persian word (`graphemes::without_unseen_keeping_joiners`).
    let seen = crate::graphemes::without_unseen_keeping_joiners(text);
    let line: Vec<&str> = seen
        .split(|ch: char| ch.is_whitespace() || ch.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    let name = line.join(" ");
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    if name.chars().count() <= longest {
        return Some(name.to_string());
    }
    let head = crate::graphemes::head(name, longest - 1);
    Some(format!("{}\u{2026}", head.trim_end()))
}
