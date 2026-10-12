//! What the composer of a conversation offers while a message is written: the commands that the agent has of its own, at
//! a `/` that begins the message, and the files of the project, at an `@`. Which word is being completed, which offers go
//! with it, and what a choice puts in its place. There is no window in it, so tests read it.

use crate::chat::Command;
use std::ops::Range;

/// What kind of word is being completed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `/compact`: the first word of the message.
    Command,
    /// `@src/main.rs`: a word that begins with `@`.
    File,
}

/// The word that the caret is at the end of, when it is one that is completed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub kind: Kind,
    /// Where it is in the text, in bytes, with its `/` or its `@`.
    pub range: Range<usize>,
    /// What is typed of it after that.
    pub typed: String,
}

/// The word that ends at the caret, if it is to be completed. A `/` completes only as the first word of the message (a
/// path in the middle of it is a path), and only up to a name (`/usr/bin` is a path too); an `@` completes anywhere,
/// where it begins a word. Where the caret is in the middle of a word, there is nothing to complete: the word goes on.
pub fn word_at(text: &str, cursor: usize) -> Option<Word> {
    if cursor > text.len() || !text.is_char_boundary(cursor) {
        return None;
    }
    if text[cursor..].chars().next().is_some_and(|next| !next.is_whitespace()) {
        return None;
    }
    let before = &text[..cursor];
    let start = before.rfind(char::is_whitespace).map_or(0, |at| at + before[at..].chars().next().map_or(1, char::len_utf8));
    let word = &before[start..];
    if let Some(typed) = word.strip_prefix('/') {
        return (start == 0 && !typed.contains('/')).then(|| Word { kind: Kind::Command, range: start..cursor, typed: typed.to_string() });
    }
    let typed = word.strip_prefix('@')?;
    Some(Word { kind: Kind::File, range: start..cursor, typed: typed.trim_start_matches('"').to_string() })
}

/// One thing that is offered.
#[derive(Clone, Debug, PartialEq)]
pub enum Offer {
    Command(Command),
    /// A file, by its path from where the agent works.
    File(String),
}

impl Offer {
    /// What goes in place of the word: with a space after it, for what comes next.
    pub fn text(&self) -> String {
        match self {
            Offer::Command(command) => format!("/{} ", command.name),
            // `@name` ends at a space: a path that has one is put in quotes after the `@`.
            Offer::File(path) if path.contains(char::is_whitespace) => format!("@\"{path}\" "),
            Offer::File(path) => format!("@{path} "),
        }
    }

    /// What the row says first.
    pub fn title(&self) -> String {
        match self {
            Offer::Command(command) => format!("/{}", command.name),
            Offer::File(path) => path.rsplit('/').next().unwrap_or(path).to_string(),
        }
    }

    /// What the row says after it, in fainter words: what a command does and takes, or the folder of a file.
    pub fn note(&self) -> String {
        match self {
            Offer::Command(command) => match (&command.hint, command.about.is_empty()) {
                (Some(hint), true) => format!("<{hint}>"),
                (Some(hint), false) => format!("<{hint}>  {}", command.about),
                (None, _) => command.about.clone(),
            },
            Offer::File(path) => path.rsplit_once('/').map_or_else(String::new, |(folder, _)| folder.to_string()),
        }
    }
}

/// The commands that go with what was typed after the `/`: the one that has just that name first, then those whose names
/// begin with it, then those that have it in the name, then those that have it in what they say; each group in the order
/// the agent gave them.
pub fn commands(list: &[Command], typed: &str, most: usize) -> Vec<Offer> {
    let typed = typed.to_lowercase();
    let rank = |command: &Command| -> Option<u8> {
        let name = command.name.to_lowercase();
        if !typed.is_empty() && name == typed {
            Some(0)
        } else if typed.is_empty() || name.starts_with(&typed) {
            Some(1)
        } else if name.contains(&typed) {
            Some(2)
        } else if command.about.to_lowercase().contains(&typed) {
            Some(3)
        } else {
            None
        }
    };
    let mut found: Vec<(u8, usize)> = list.iter().enumerate().filter_map(|(at, command)| rank(command).map(|rank| (rank, at))).collect();
    found.sort_by_key(|&(rank, at)| (rank, at));
    found.into_iter().take(most).map(|(_, at)| Offer::Command(list[at].clone())).collect()
}

/// Whether what is typed is already the whole of the one command that is offered, so that there is nothing left to
/// complete, and Enter is for sending it.
pub fn is_all_typed(rows: &[Offer], word: &str) -> bool {
    matches!(rows, [only @ Offer::Command(_)] if only.text().trim_end() == word)
}

/// The files that go with what was typed after the `@`, the best first. Nothing typed yet offers those that are nearest
/// to where the agent works.
pub fn files(index: &[String], typed: &str, most: usize) -> Vec<Offer> {
    if typed.trim().is_empty() {
        let mut near: Vec<&String> = index.iter().collect();
        near.sort_by_key(|path| (path.matches('/').count(), path.len(), path.to_string()));
        return near.into_iter().take(most).map(|path| Offer::File(path.clone())).collect();
    }
    crate::files::find(index, typed, most).into_iter().map(|at| Offer::File(index[at].clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(name: &str, about: &str, hint: Option<&str>) -> Command {
        Command { name: name.into(), about: about.into(), hint: hint.map(str::to_string) }
    }

    #[test]
    fn a_slash_that_begins_the_message_completes_a_command() {
        assert_eq!(word_at("/", 1), Some(Word { kind: Kind::Command, range: 0..1, typed: String::new() }));
        assert_eq!(word_at("/com", 4), Some(Word { kind: Kind::Command, range: 0..4, typed: "com".into() }));
        // Where the caret is in the middle of the word, the word goes on, and nothing is offered.
        assert_eq!(word_at("/com", 2), None);
        // A path in the middle of a message, or a path that is the first word of it, is a path.
        assert_eq!(word_at("look at /usr", 12), None);
        assert_eq!(word_at("/usr/bin", 8), None);
        // After the command has its space, what follows is its input.
        assert_eq!(word_at("/compact ", 9), None);
        assert_eq!(word_at("/compact now", 12), None);
    }

    #[test]
    fn an_at_that_begins_a_word_completes_a_file_wherever_it_is() {
        assert_eq!(word_at("@", 1), Some(Word { kind: Kind::File, range: 0..1, typed: String::new() }));
        assert_eq!(word_at("look at @src/ma", 15), Some(Word { kind: Kind::File, range: 8..15, typed: "src/ma".into() }));
        assert_eq!(word_at("a\n@x", 4), Some(Word { kind: Kind::File, range: 2..4, typed: "x".into() }));
        // An address is not a mention, nor is an `@` that is in the middle of a word.
        assert_eq!(word_at("mail me@example", 15), None);
        // The caret was moved back into the word.
        assert_eq!(word_at("look at @src/ma", 12), None);
        // A quote that was begun is not part of what is looked for; once a space is typed in it, the word is another.
        assert_eq!(word_at("@\"my fi", 7), None);
        assert_eq!(word_at("@\"x", 3).map(|word| word.typed), Some("x".to_string()));
    }

    #[test]
    fn the_caret_is_taken_where_it_can_be() {
        // Past the end, and in the middle of a letter that takes more than a byte.
        assert_eq!(word_at("/a", 5), None);
        assert_eq!(word_at("@привет", 3), None);
        assert_eq!(word_at("@привет", "@привет".len()).map(|word| word.typed), Some("привет".to_string()));
        assert_eq!(word_at("", 0), None);
    }

    #[test]
    fn commands_that_begin_with_what_is_typed_come_first() {
        let list = vec![
            command("init", "Set up a project", None),
            command("compact", "Free up room", Some("what to keep")),
            command("review", "Look at a change, and compact the findings", None),
            command("recompact", "again", None),
        ];
        let names = |typed: &str| -> Vec<String> { commands(&list, typed, 8).iter().map(Offer::title).collect() };
        // Nothing typed: all of them, as the agent gave them.
        assert_eq!(names(""), ["/init", "/compact", "/review", "/recompact"]);
        // A name that begins with it, then one that has it, then one that says it.
        assert_eq!(names("com"), ["/compact", "/recompact", "/review"]);
        assert_eq!(names("COMP"), ["/compact", "/recompact", "/review"]);
        assert_eq!(names("zzz"), Vec::<String>::new());
        assert_eq!(commands(&list, "", 2).len(), 2);
        // The one that has just that name is before the ones that begin with it, whatever order they came in.
        let list = vec![command("compact-all", "", None), command("compact", "", None)];
        assert_eq!(commands(&list, "compact", 8).iter().map(Offer::title).collect::<Vec<_>>(), ["/compact", "/compact-all"]);
    }

    #[test]
    fn a_command_that_is_typed_in_full_and_is_alone_has_nothing_left_to_complete() {
        let list = vec![command("compact", "", None), command("compact-all", "", None), command("init", "", None)];
        let rows = commands(&list, "init", 8);
        assert!(is_all_typed(&rows, "/init"));
        // Others that go with it, or less than the whole of it, are still to be completed.
        assert!(!is_all_typed(&commands(&list, "compact", 8), "/compact"));
        assert!(!is_all_typed(&commands(&list, "ini", 8), "/ini"));
        // A file that is typed in full is still put on the message, which is what choosing it does.
        assert!(!is_all_typed(&[Offer::File("a.md".into())], "@a.md"));
        assert!(!is_all_typed(&[], "/init"));
    }

    #[test]
    fn what_a_choice_puts_in_its_place_ends_with_a_space() {
        let compact = Offer::Command(command("compact", "Free up room", Some("what to keep")));
        assert_eq!(compact.text(), "/compact ");
        assert_eq!(compact.title(), "/compact");
        assert_eq!(compact.note(), "<what to keep>  Free up room");
        assert_eq!(Offer::Command(command("init", "", None)).note(), "");
        assert_eq!(Offer::Command(command("x", "", Some("a hint"))).note(), "<a hint>");
        let file = Offer::File("src/chat_ui.rs".into());
        assert_eq!((file.text().as_str(), file.title().as_str(), file.note().as_str()), ("@src/chat_ui.rs ", "chat_ui.rs", "src"));
        // A path with a space is put in quotes, as the mention of a file is anywhere else.
        assert_eq!(Offer::File("my notes/a b.md".into()).text(), "@\"my notes/a b.md\" ");
        assert_eq!(Offer::File("Cargo.toml".into()).note(), "");
    }

    #[test]
    fn files_that_go_with_what_is_typed_come_best_first_and_nothing_typed_is_the_nearest() {
        let index: Vec<String> =
            ["Cargo.toml", "src/chat.rs", "src/chat_ui.rs", "src/workspace.rs", "src/workspace/card.rs", "docs/a/b/c.md"].iter().map(|path| path.to_string()).collect();
        let titles = |typed: &str| -> Vec<String> {
            files(&index, typed, 3)
                .iter()
                .map(|offer| match offer {
                    Offer::File(path) => path.clone(),
                    Offer::Command(_) => unreachable!(),
                })
                .collect()
        };
        assert_eq!(titles("chat"), ["src/chat.rs", "src/chat_ui.rs"]);
        assert_eq!(titles("wsp"), ["src/workspace.rs", "src/workspace/card.rs"]);
        assert_eq!(titles("card"), ["src/workspace/card.rs"]);
        // Nothing typed: the files that are nearest to the root, the shortest first.
        assert_eq!(titles(""), ["Cargo.toml", "src/chat.rs", "src/chat_ui.rs"]);
        assert_eq!(titles("nothing-like-it"), Vec::<String>::new());
    }
}
