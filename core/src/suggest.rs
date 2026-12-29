//! The rest of a command, in grey after what is typed at the prompt, taken from
//! the commands that were run before.
//!
//! Nothing is put in the shell for this. The screen says what is typed: the
//! line began where the cursor was at the first key after the prompt, and what
//! is between there and the cursor now is the typed part, however it got there
//! (typed, completed with Tab, brought back with ↑). So this works with any
//! shell, a prompt of any kind, and over ssh. It does not work for a line that
//! is turned into something else (a reverse search, a cleared screen), nor for
//! a prompt that was typed on before it was there: where the line starts is
//! not known then, so nothing is guessed until the next prompt.

use alacritty_terminal::event::EventListener;
use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::{Term, TermMode};

use crate::typeahead::{Hint, Why};

/// What is known of the line that is being typed at a prompt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Typing {
    /// A prompt with nothing typed after it yet: the first letter says where
    /// the line starts.
    #[default]
    Fresh,
    /// The line started here (a row of the screen and a column).
    From(Point),
    /// The line has something on it that was not typed from its start; where
    /// it begins is not known before the next prompt.
    Unknown,
}

/// What a key does to the line that is being typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// The line stays where it is on the screen, and is moved in, edited, or
    /// filled with something else (a completion, a command brought back): it
    /// starts where it started.
    Keeps,
    /// The line is gone (run, or given up): the next thing is a new prompt.
    Ends,
    /// The screen is made over (a search through the commands, a clear): it
    /// cannot be told where the line is until the next prompt.
    Changes,
}

impl Effect {
    /// What a keystroke that is sent to the shell does: its key as `gpui`
    /// names it, and which modifiers are held.
    pub fn of(key: &str, control: bool, alt: bool, platform: bool) -> Effect {
        if platform {
            // ⌘⌫ is Ctrl-U, which kills the line; ⌘← and ⌘→ go to its ends.
            return if key == "backspace" { Effect::Ends } else { Effect::Keeps };
        }
        if control {
            return match key {
                // Gives up the line, kills it, or runs it.
                "c" | "u" | "z" | "o" | "j" | "m" => Effect::Ends,
                // Moves, erases, recalls, pastes what was killed.
                "a" | "e" | "b" | "f" | "h" | "k" | "w" | "p" | "n" | "d" | "y" | "t" | "v" | "left" | "right"
                | "backspace" | "delete" | "up" | "down" | "home" | "end" => Effect::Keeps,
                // A search, a clear, a prefix for more keys: not known.
                _ => Effect::Changes,
            };
        }
        if alt {
            return match key {
                "b" | "f" | "d" | "." | "u" | "l" | "c" | "t" | "y" | "left" | "right" | "backspace" | "delete"
                | "up" | "down" => Effect::Keeps,
                _ => Effect::Changes,
            };
        }
        match key {
            "enter" => Effect::Ends,
            "pageup" | "pagedown" | "f1" | "f2" | "f3" | "f4" | "f5" | "f6" | "f7" | "f8" | "f9" | "f10" | "f11"
            | "f12" => Effect::Changes,
            _ => Effect::Keeps,
        }
    }
}

impl Typing {
    /// Letters are typed (or pasted) with the cursor where it is now.
    pub fn typed(self, cursor: Point) -> Typing {
        match self {
            Typing::Fresh => Typing::From(cursor),
            other => other,
        }
    }

    /// A key that goes to the shell, with the cursor as it is before the shell
    /// has done anything with it: at a prompt that is where the line starts.
    pub fn key(self, effect: Effect, cursor: Point) -> Typing {
        match (self, effect) {
            (_, Effect::Ends) => Typing::Fresh,
            (_, Effect::Changes) => Typing::Unknown,
            (Typing::Fresh, Effect::Keeps) => Typing::From(cursor),
            (other, Effect::Keeps) => other,
        }
    }
}

/// What follows the cursor, to be shown and to be taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub text: String,
    /// The cell the text begins at: the one the cursor is on.
    pub at: Point,
    /// Where it comes from, which the hint tells when the pointer rests on it.
    pub why: Why,
    /// The column that the free room after the cursor ends at (the first cell that something else is in, or the width of the
    /// row): what is drawn beside the text, the key cap that names the key, has to end before it as well.
    pub limit: usize,
}

/// How many cells a character takes.
pub fn width(ch: char) -> usize {
    match ch as u32 {
        0x1100..=0x115f
        | 0x2e80..=0xa4cf
        | 0xac00..=0xd7a3
        | 0xf900..=0xfaff
        | 0xfe30..=0xfe6f
        | 0xff00..=0xff60
        | 0xffe0..=0xffe6
        | 0x1f300..=0x1f64f
        | 0x1f900..=0x1f9ff
        | 0x20000..=0x3fffd => 2,
        _ => 1,
    }
}

/// The file whose presence says that a suggestion has been taken with a key.
fn learned_marker(folder: &std::path::Path) -> std::path::PathBuf {
    folder.join("took-a-suggestion")
}

fn learned_in(folder: &std::path::Path) -> bool {
    learned_marker(folder).exists()
}

fn learn_in(folder: &std::path::Path) {
    let _ = std::fs::create_dir_all(folder);
    let _ = std::fs::write(learned_marker(folder), "1\n");
}

fn learned_flag() -> &'static std::sync::atomic::AtomicBool {
    static LEARNED: std::sync::OnceLock<std::sync::atomic::AtomicBool> = std::sync::OnceLock::new();
    LEARNED.get_or_init(|| std::sync::atomic::AtomicBool::new(learned_in(&crate::config::data_dir())))
}

/// Whether a suggestion was ever taken with a key. Until it was, a key cap with its word
/// after the grey text says which key takes it.
pub fn learned() -> bool {
    #[cfg(any(test, test_support))]
    if let Some(says) = LEARNED_HERE.with(std::cell::Cell::get) {
        return says;
    }
    learned_flag().load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(any(test, test_support))]
thread_local! {
    /// What a test says of it: a window test is one thread, and the flag of the process is the one of all of them.
    static LEARNED_HERE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// A test says whether one was taken, for its own thread only.
#[cfg(any(test, test_support))]
pub fn learned_here(says: bool) {
    LEARNED_HERE.with(|here| here.set(Some(says)));
}

/// Notes that one was taken, for good.
pub fn learn() {
    // The tests run in the user's own folders: they leave nothing there.
    if cfg!(any(test, test_support)) {
        return;
    }
    if !learned_flag().swap(true, std::sync::atomic::Ordering::Relaxed) {
        learn_in(&crate::config::data_dir());
    }
}

/// A gap that has to be left between what is typed and anything else on the
/// line (a prompt on the right) for the rest of a command to be shown in it.
const GAP: usize = 4;

/// What is on a line of the screen from `from` up to `to` (not including it),
/// as it is typed: the second cell of a wide character has no text of its own.
fn text_between<T: EventListener>(term: &Term<T>, line: Line, from: usize, to: usize) -> String {
    let row = &term.grid()[line];
    (from..to.min(row.len()))
        .map(|column| &row[Column(column)])
        .filter(|cell| !cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER))
        .map(|cell| cell.c)
        .collect()
}

/// What is typed at the prompt of the screen, from where the line began to the
/// cursor, and where the cursor is: for a line that is followed from its first
/// key, on a screen that is a prompt, looked at where the prompt is.
pub fn typed_at<T: EventListener>(term: &Term<T>, typing: Typing) -> Option<(Point, String)> {
    let Typing::From(start) = typing else {
        return None;
    };
    let mode = *term.mode();
    if mode.contains(TermMode::ALT_SCREEN) || !mode.contains(TermMode::SHOW_CURSOR) {
        return None;
    }
    // Looking at what was, and not at the prompt.
    if term.grid().display_offset() != 0 {
        return None;
    }
    let cursor = term.grid().cursor.point;
    if cursor.line != start.line || cursor.column < start.column {
        return None;
    }
    let typed = text_between(term, cursor.line, start.column.0, cursor.column.0);
    (!typed.is_empty()).then_some((cursor, typed))
}

/// How many cells of the cursor's row are free after the cursor: what is left of the
/// line must be empty, or far enough away to leave room (a prompt on the
/// right). `None` when there is something in the way.
pub fn room_after<T: EventListener>(term: &Term<T>, cursor: Point) -> Option<usize> {
    let row = &term.grid()[cursor.line];
    let columns = row.len();
    let end = (cursor.column.0..columns)
        .find(|&column| {
            let cell = &row[Column(column)];
            // The mark of a tab that was moved over is a blank.
            !cell.c.is_control() && cell.c != ' '
        })
        .unwrap_or(columns);
    let room = if end >= columns { columns - cursor.column.0 } else { end - cursor.column.0 };
    if end < columns && room < GAP {
        return None;
    }
    Some(room)
}

/// The rest of the command that `choose` gives for what is typed (`typeahead::pick` in the window), if there is a place
/// for it after the cursor. The place is looked at first: a screen where nothing could be drawn asks nobody.
pub fn suggest<T: EventListener>(
    term: &Term<T>,
    typing: Typing,
    choose: impl FnOnce(&str) -> Option<Hint>,
) -> Option<Suggestion> {
    let (cursor, typed) = typed_at(term, typing)?;
    let room = room_after(term, cursor)?;
    let limit = cursor.column.0 + room;
    // The last cell of a row is left alone: a letter there would wrap.
    let room = room.saturating_sub(1);
    if room == 0 {
        return None;
    }
    let hint = choose(&typed)?;
    let mut used = 0;
    let text: String = hint
        .rest
        .chars()
        .take_while(|&ch| {
            used += width(ch);
            used <= room
        })
        .collect();
    (!text.is_empty()).then_some(Suggestion { text, at: cursor, why: hint.why, limit })
}

/// What follows `typed` in the latest of the commands that begin with it and have more: what the window offered before it
/// chose by folder, count and outcome (`typeahead`). It is kept for the pictures of the screen that these tests draw, which
/// are about where the grey text goes and not about which text it is, and for the column of the study that says what it was.
#[cfg(any(test, test_support))]
pub fn continuation<'a>(typed: &str, history: &'a [String]) -> Option<&'a str> {
    if typed.is_empty() {
        return None;
    }
    history
        .iter()
        .find(|command| {
            command.len() > typed.len() && command.starts_with(typed) && !command.chars().any(char::is_control)
        })
        .map(|command| &command[typed.len()..])
}

/// The first word of what is suggested, with the space that follows it: what
/// one step of ⌥→ takes.
pub fn first_word(text: &str) -> &str {
    let trimmed = text.trim_start();
    let lead = text.len() - trimmed.len();
    let word = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
    let after = trimmed[word..].find(|ch: char| !ch.is_whitespace()).unwrap_or(trimmed.len() - word);
    &text[..lead + word + after]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_suggestion_that_was_taken_is_remembered() {
        let folder = std::env::temp_dir().join(format!("cursio-learn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        assert!(!learned_in(&folder));
        learn_in(&folder);
        assert!(learned_in(&folder));
        let _ = std::fs::remove_dir_all(&folder);
    }
    use alacritty_terminal::event::{Event, EventListener};
    use alacritty_terminal::term::Config;
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

    struct Quiet;
    impl EventListener for Quiet {
        fn send_event(&self, _: Event) {}
    }

    struct Size(usize, usize);
    impl alacritty_terminal::grid::Dimensions for Size {
        fn total_lines(&self) -> usize {
            self.1
        }
        fn screen_lines(&self) -> usize {
            self.1
        }
        fn columns(&self) -> usize {
            self.0
        }
    }

    fn screen(columns: usize, rows: usize, bytes: &str) -> Term<Quiet> {
        let mut term = Term::new(Config::default(), &Size(columns, rows), Quiet);
        Processor::<StdSyncHandler>::new().advance(&mut term, bytes.as_bytes());
        term
    }

    fn history(commands: &[&str]) -> Vec<String> {
        commands.iter().map(|command| command.to_string()).collect()
    }

    /// The chooser of the days before `typeahead`: the latest line that begins with what is typed.
    fn today<'a>(ran: &'a [String]) -> impl FnOnce(&str) -> Option<Hint> + 'a {
        move |typed| continuation(typed, ran).map(|rest| Hint { rest: rest.to_string(), why: Why::History })
    }

    fn at(line: i32, column: usize) -> Point {
        Point::new(Line(line), Column(column))
    }

    #[test]
    fn the_latest_command_that_begins_with_what_is_typed_gives_the_rest() {
        let ran = history(&["git push origin main", "git pull", "git status", "ls"]);
        assert_eq!(continuation("git pu", &ran), Some("sh origin main"));
        assert_eq!(continuation("git s", &ran), Some("tatus"));
        // The whole of one, and what is not the start of any, are not it.
        assert_eq!(continuation("git status", &ran), None);
        assert_eq!(continuation("cargo", &ran), None);
        assert_eq!(continuation("", &ran), None);
        // A space that was typed is part of what is typed.
        assert_eq!(continuation("git ", &ran), Some("push origin main"));
        // Upper and lower case are different letters in a shell.
        assert_eq!(continuation("GIT", &ran), None);
    }

    #[test]
    fn a_command_with_a_control_character_is_not_offered() {
        let ran = history(&["echo a\tb", "echo ab"]);
        assert_eq!(continuation("echo", &ran), Some(" ab"));
    }

    #[test]
    fn one_word_at_a_time() {
        assert_eq!(first_word("commit -m \"x\""), "commit ");
        assert_eq!(first_word("commit"), "commit");
        assert_eq!(first_word(" --force now"), " --force ");
        assert_eq!(first_word(""), "");
    }

    #[test]
    fn a_line_is_followed_from_its_first_key_and_given_up_when_the_screen_is_made_over() {
        let begin = at(5, 8);
        // Letters at a fresh prompt say where the line began; more of them do not move it.
        let typing = Typing::Fresh.typed(begin);
        assert_eq!(typing, Typing::From(begin));
        assert_eq!(typing.typed(at(5, 11)), Typing::From(begin));
        // So does any other key that is the line's: ↑ brings a command back to where the prompt ended.
        assert_eq!(Typing::Fresh.key(Effect::Keeps, begin), Typing::From(begin));
        assert_eq!(typing.key(Effect::Keeps, at(5, 12)), Typing::From(begin));
        // A search through the commands, a cleared screen: not known until the next prompt...
        let lost = typing.key(Effect::Changes, at(5, 12));
        assert_eq!(lost, Typing::Unknown);
        assert_eq!(lost.typed(at(5, 20)), Typing::Unknown);
        assert_eq!(lost.key(Effect::Keeps, at(5, 20)), Typing::Unknown);
        assert_eq!(Typing::Fresh.key(Effect::Changes, begin), Typing::Unknown);
        // ... which Enter, or Ctrl-C, brings.
        assert_eq!(lost.key(Effect::Ends, at(5, 20)), Typing::Fresh);
        assert_eq!(typing.key(Effect::Ends, at(5, 12)), Typing::Fresh);
        assert_eq!(Typing::Fresh.key(Effect::Ends, begin), Typing::Fresh);
    }

    #[test]
    fn keys_are_what_they_do_to_a_line() {
        let of = |key: &str, control: bool, alt: bool, platform: bool| Effect::of(key, control, alt, platform);
        assert_eq!(of("enter", false, false, false), Effect::Ends);
        assert_eq!(of("c", true, false, false), Effect::Ends);
        assert_eq!(of("u", true, false, false), Effect::Ends);
        assert_eq!(of("backspace", false, false, true), Effect::Ends);
        for key in ["left", "right", "home", "end", "backspace", "delete", "up", "down", "tab", "escape"] {
            assert_eq!(of(key, false, false, false), Effect::Keeps, "{key}");
        }
        for key in ["a", "e", "b", "f", "w", "k", "p", "n"] {
            assert_eq!(of(key, true, false, false), Effect::Keeps, "ctrl-{key}");
        }
        for key in ["b", "f", "left", "right", "backspace", "."] {
            assert_eq!(of(key, false, true, false), Effect::Keeps, "alt-{key}");
        }
        for key in ["r", "s", "l", "x", "g"] {
            assert_eq!(of(key, true, false, false), Effect::Changes, "ctrl-{key}");
        }
        for key in ["pageup", "f5"] {
            assert_eq!(of(key, false, false, false), Effect::Changes, "{key}");
        }
        assert_eq!(of("left", false, false, true), Effect::Keeps);
    }

    #[test]
    fn what_is_typed_at_a_prompt_is_continued_with_the_rest_of_a_command() {
        let ran = history(&["git push origin main", "git status"]);
        // The prompt, and "git pu" typed after it; the line began at column 7.
        let term = screen(40, 5, "~ % git pu");
        let found = suggest(&term, Typing::From(at(0, 4)), today(&ran)).expect("a suggestion");
        assert_eq!(found, Suggestion { text: "sh origin main".to_string(), at: at(0, 10), why: Why::History, limit: 40 });
        // Typed from another place, the text is another text.
        assert_eq!(suggest(&term, Typing::From(at(0, 8)), today(&ran)), None, "'pu' begins no command");
    }

    #[test]
    fn nothing_is_shown_unless_it_is_a_line_that_is_followed_at_a_screen_that_is_a_prompt() {
        let ran = history(&["git status"]);
        let term = screen(40, 5, "~ % git ");
        assert!(suggest(&term, Typing::From(at(0, 4)), today(&ran)).is_some());
        // The line was not followed from its start.
        assert_eq!(suggest(&term, Typing::Fresh, today(&ran)), None);
        assert_eq!(suggest(&term, Typing::Unknown, today(&ran)), None);
        // Nothing typed yet.
        let empty = screen(40, 5, "~ % ");
        assert_eq!(suggest(&empty, Typing::From(at(0, 4)), today(&ran)), None);
        // Another row than the line that began: output came, the screen moved.
        let moved = screen(40, 5, "~ % git \r\nmore");
        assert_eq!(suggest(&moved, Typing::From(at(0, 4)), today(&ran)), None);
        // A program with a screen of its own is not a prompt.
        let program = screen(40, 5, "\x1b[?1049h~ % git ");
        assert_eq!(suggest(&program, Typing::From(at(0, 4)), today(&ran)), None);
        // A cursor that is hidden is not at a prompt.
        let hidden = screen(40, 5, "~ % git \x1b[?25l");
        assert_eq!(suggest(&hidden, Typing::From(at(0, 4)), today(&ran)), None);
        // The cursor behind where the line began: the line was cleared.
        let cleared = screen(40, 5, "~ % ");
        assert_eq!(suggest(&cleared, Typing::From(at(0, 9)), today(&ran)), None);
    }

    #[test]
    fn the_cursor_has_to_be_at_the_end_of_the_line() {
        let ran = history(&["git status --short"]);
        // "git s|tatus": the cursor was moved left, with letters after it.
        let middle = screen(40, 5, "~ % git status\x1b[5D");
        assert_eq!(suggest(&middle, Typing::From(at(0, 4)), today(&ran)), None);
        // With room right after it, it is the end.
        let end = screen(40, 5, "~ % git status");
        assert_eq!(suggest(&end, Typing::From(at(0, 4)), today(&ran)).map(|found| found.text), Some(" --short".to_string()));
    }

    /// A shell that suggests for itself (zsh-autosuggestions, fish) draws its grey text AFTER the cursor, and the cursor stays
    /// where the typing ends: that is a line with letters after the cursor, and Cursio draws nothing of its own over it.
    #[test]
    fn a_shells_own_grey_text_is_left_alone_and_no_second_one_is_drawn_over_it() {
        let ran = history(&["git status --short"]);
        // zsh-autosuggestions: the rest in grey right after the cursor, the cursor moved back to the end of what was typed.
        let zsh = screen(60, 5, "~ % git st\x1b[90matus --short\x1b[0m\x1b[11D");
        assert_eq!(suggest(&zsh, Typing::From(at(0, 4)), today(&ran)), None);
        // fish: the same, with its own colour for the rest.
        let fish = screen(60, 5, "~> git st\x1b[38;5;244matus --short\x1b[m\x1b[11D");
        assert_eq!(suggest(&fish, Typing::From(at(0, 3)), today(&ran)), None);
        // With nothing after the cursor, Cursio's is the only one there is.
        let bare = screen(60, 5, "~ % git st");
        assert_eq!(suggest(&bare, Typing::From(at(0, 4)), today(&ran)).map(|found| found.text), Some("atus --short".to_string()));
    }

    #[test]
    fn a_prompt_on_the_right_is_left_alone_and_the_text_is_cut_short_to_fit() {
        let ran = history(&["git status --short --branch"]);
        // A prompt of 12 cells at the right edge of 40: "[main]" at column 34.
        let term = screen(40, 5, "~ % git status\x1b[35G[main]\x1b[1;15H");
        let found = suggest(&term, Typing::From(at(0, 4)), today(&ran)).expect("it fits in part");
        // From column 14 to the one before 34: 20 cells, less one.
        assert_eq!(found.text, " --short --branch");
        let narrow = screen(30, 5, "~ % git status\x1b[22G[main]\x1b[1;15H");
        let found = suggest(&narrow, Typing::From(at(0, 4)), today(&ran)).expect("a part of it");
        assert_eq!(found.text.chars().count(), 21 - 14 - 1);
        // With less than a gap between, nothing.
        let close = screen(30, 5, "~ % git status\x1b[17G[main]\x1b[1;15H");
        assert_eq!(suggest(&close, Typing::From(at(0, 4)), today(&ran)), None);
    }

    #[test]
    fn the_text_is_cut_at_the_edge_and_wide_characters_take_two_cells() {
        let ran = history(&["echo 0123456789abcdef"]);
        let term = screen(16, 5, "~ % echo");
        let found = suggest(&term, Typing::From(at(0, 4)), today(&ran)).unwrap();
        // 16 cells, the cursor on the 9th: 8 cells left, less the last one.
        assert_eq!(found.text, " 012345");
        assert_eq!(width('a'), 1);
        assert_eq!(width('ж'), 1);
        assert_eq!(width('漢'), 2);
        let wide = history(&["echo 漢漢漢漢漢漢"]);
        let found = suggest(&term, Typing::From(at(0, 4)), today(&wide)).unwrap();
        // Seven cells: a space and three of them.
        assert_eq!(found.text, " 漢漢漢");
    }

    #[test]
    fn a_line_that_was_typed_with_wide_characters_is_read_as_it_was() {
        let ran = history(&["echo 漢字 done"]);
        let term = screen(40, 5, "~ % echo 漢字");
        let found = suggest(&term, Typing::From(at(0, 4)), today(&ran)).unwrap();
        assert_eq!(found.text, " done");
    }
}
