//! The parts of a turn that are logic and no drawing: what a thought is called, which of what the agent said a finished turn takes into
//! the fold of its work, how a tool ended and the one line that says why, and the file that the path of a tool opens. `chat_ui` and `rich`
//! draw them.

use super::*;

/// The most characters of the title of a thought: it shares its line with the words that say how long the thought took.
const TITLE_MOST: usize = 48;

/// What the line at the end of a turn calls what the turn changed: `1 file changed`, `3 files changed`, the one spelling of the count of changed files that the cards of the sessions have
/// too (`chat_checkpoint`), in sentence case like its neighbours `Undo all`, `Keep all` and `Review` (Cursor's own card writes it in title case).
pub(super) fn changed_words(files: usize) -> String {
    tr_n!(files, "{count} file changed", "{count} files changed", count = crate::diff::thousands(files))
}

/// What the last line of a card that is opened up to its cap says about the files it does not list, and where they are (`Review` has
/// them all): `and 120 more in Review`.
pub(super) fn more_words(more: usize) -> String {
    tr_f!("and {} more in Review", crate::diff::thousands(more))
}

/// What the row that opens the rest of a card says, in Cursor's words: `Show 2 more`.
pub(super) fn show_more_words(more: usize) -> String {
    tr_f!("Show {} more", crate::diff::thousands(more))
}

/// How many files a card lists whole, without a row that opens the rest (Cursor's `CWh`).
const WHOLE: usize = 5;

/// How many files a card of more than `WHOLE` lists before that row: the row takes the place of the last of the `WHOLE` lines, so the
/// card is never taller than a card of `WHOLE` files.
const FIRST: usize = WHOLE - 1;

/// Which of the files of a turn the card lists, and how many it leaves out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Rows {
    /// How many files have a row, in the order they were changed.
    pub shown: usize,
    /// How many files have none, when there are some: a card that is not opened has a row that shows them (`show_more_words`), and one
    /// that is opened up to its cap has a line that says where they are (`more_words`).
    pub more: Option<usize>,
}

/// The rows of the card of `files` files, in Cursor's rule: up to `WHOLE` files all have a row; above that only the first `FIRST` do, and
/// the line after them says how many more there are, until the person opens the card (`expanded`), which lists them all up to `cap`.
pub(super) fn card_rows(files: usize, expanded: bool, cap: usize) -> Rows {
    let shown = if files <= WHOLE { files } else if expanded { files.min(cap) } else { FIRST };
    Rows { shown, more: (files > shown).then(|| files - shown) }
}

/// The one quiet line under the title of the row of a child agent: which agent it is, how it ended when it did not end well (the verb of
/// the row says that it is at work or done, and the line does not say it again), how many calls it made and how many of them are at work,
/// and the words that the call carried. What is not there is not said.
pub(super) fn status_line(agent: Option<&str>, state: ToolState, aborted: bool, calls: Option<String>, at_work: usize, args: Option<&str>) -> String {
    let mut parts: Vec<String> = agent.filter(|agent| !agent.is_empty()).map(str::to_string).into_iter().collect();
    match state {
        ToolState::Failed => parts.push(tr!("failed").to_string()),
        ToolState::Stopped => parts.push(if aborted { tr!("aborted") } else { tr!("stopped") }.to_string()),
        ToolState::Running | ToolState::Done => {}
    }
    if let Some(calls) = calls {
        parts.push(if at_work > 0 { tr_f!("{calls}, {at_work} at work", calls = calls, at_work = at_work) } else { calls });
    }
    for part in args.unwrap_or_default().split(" \u{b7} ").filter(|part| !part.is_empty() && *part != "aborted") {
        parts.push(part.to_string());
    }
    parts.join(" \u{b7} ")
}

/// Whether the checkpoint line at `ix` has no place of its own: it follows the end of a turn that changed files, and the line of that end
/// has the way back (`Undo All`, which goes through this very checkpoint), so a second line with another way would say it twice. A
/// checkpoint after a turn in which no tool of the agent was seen to change a file (a command that wrote them) is alone, and is drawn. So is one that
/// puts back more files than the card lists (`checkpoint_beside`): its line says how many.
pub(super) fn checkpoint_yields(items: &[Item], ix: usize, cwd: &str) -> bool {
    ix > 0
        && matches!(items.get(ix), Some(Item::Checkpoint { .. }))
        && matches!(items.get(ix - 1), Some(Item::Footer { .. }))
        && super::cards::turn_touches_files(items, ix - 1, cwd)
        && checkpoint_beside(items, ix, cwd).is_none()
}

/// How many files the checkpoint at `ix` puts back that the card at the end of its turn does not list: files that commands changed (`rm`, `mv`, `sed -i`, a formatter) or a patch that deleted one,
/// of which the rows of the edits say nothing. The card's `Undo All` goes through this checkpoint and puts all of them back, so its line stays beside the card and says how many. None where the
/// card lists them all, and where there is no card (the checkpoint is then alone and is drawn whole). The files are counted, not told apart: one that was edited and also changed by a command is one
/// of both.
pub(super) fn checkpoint_beside(items: &[Item], ix: usize, cwd: &str) -> Option<usize> {
    let Some(Item::Checkpoint { files, root, .. }) = items.get(ix) else { return None };
    // One file is the one that the card lists, so there is nothing more to say and the turn is not read.
    if *files < 2 || ix == 0 || !matches!(items.get(ix - 1), Some(Item::Footer { .. })) || !super::cards::turn_touches_files(items, ix - 1, cwd) {
        return None;
    }
    let listed = super::cards::turn_listed_up_to(items, ix - 1, cwd, root, *files);
    files.checked_sub(listed).filter(|more| *more > 0)
}

/// A title for a thought, taken from what the agent wrote of it as Cursor takes one: the last phrase in `**bold**` or the last heading
/// (`# ...`) of the thought, whichever comes later. What is not closed is not a title yet (the thought is still being written), and
/// a thought that names nothing has none.
pub(super) fn thought_title(text: &str) -> Option<String> {
    let mut best: Option<(usize, &str)> = None;
    // A heading is a line of `#`s and a space and words that has its end (a line that goes on may be half of what it will say).
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\n', '\r']);
        let marks = body.bytes().take_while(|byte| *byte == b'#').count();
        if line.ends_with('\n') && (1..=6).contains(&marks) && body[marks..].starts_with(' ') && !body[marks..].trim().is_empty() {
            best = Some((at, body[marks..].trim()));
        }
        at += line.len();
    }
    // A bold phrase is between two pairs of stars and has its words on one line; a pair that holds none, or holds a break of the
    // line, is passed over whole.
    let (mut rest, mut base) = (text, 0);
    while let Some(open) = rest.find("**") {
        let after = &rest[open + 2..];
        let Some(close) = after.find("**") else { break };
        let phrase = &after[..close];
        if !phrase.trim().is_empty() && !phrase.contains('\n') && best.is_none_or(|(place, _)| base + open >= place) {
            best = Some((base + open, phrase.trim()));
        }
        rest = &after[close + 2..];
        base += open + 2 + close + 2;
    }
    let title = best?.1.split_whitespace().collect::<Vec<_>>().join(" ");
    let title = title.trim_end_matches(['.', ':', ';', ',']).trim();
    if title.is_empty() {
        return None;
    }
    Some(match title.chars().nth(TITLE_MOST) {
        Some(_) => format!("{}\u{2026}", crate::graphemes::head(title, TITLE_MOST).trim_end()),
        None => title.to_string(),
    })
}

/// Whether a line is a header of a thought as Cursor reads one (its `ThinkingLine`): the whole line in `**bold**`, or a heading of one to six `#` and its words. A phrase in bold in
/// the middle of words is no header, though `thought_title` takes it when it is the last one.
fn is_header_line(line: &str) -> bool {
    let line = line.trim();
    let marks = line.bytes().take_while(|byte| *byte == b'#').count();
    if (1..=6).contains(&marks) {
        return line[marks..].starts_with(' ') && !line[marks..].trim().is_empty();
    }
    // Both ends are ASCII stars, so the cuts are between characters.
    line.len() > 4 && line.starts_with("**") && line.ends_with("**") && !line[2..line.len() - 2].trim().is_empty() && !line[2..line.len() - 2].contains("**")
}

/// What a thought has to say under its line once the line is opened: its words, less the first line when that line is the one header of the thought and the line says it
/// (`**Mapping the loader**` over the words, `Mapping the loader` in the line), as Cursor's `ThinkingLine` does with a thought of one header, so that the title is not said twice, the
/// second time louder than the line itself. A thought of more than one header keeps all of its words, and so does one whose title is a phrase in the middle of its words (the line says
/// that phrase, not the header). A thought of its header alone has nothing under its line, and so nothing to open (Cursor's `isHeaderOnly`).
pub(super) fn thought_body(text: &str) -> &str {
    let rest = text.trim_start();
    let (first, after) = rest.split_once('\n').unwrap_or((rest, ""));
    let first = first.trim_end();
    if !is_header_line(first) || rest.lines().filter(|line| is_header_line(line)).count() != 1 {
        return text;
    }
    // The line says this header only when it is the title of the whole thought: a heading that is not ended yet is no title, and a phrase in bold that comes later is another one.
    if thought_title(&format!("{first}\n")) != thought_title(text) {
        return text;
    }
    after.trim_start()
}

/// For each item, whether it is something the agent said while it worked, which the fold of the work of a finished turn takes in with
/// the rest: the turn is over (its footer is there) and what follows it, not counting more of what the agent said, is work. What it
/// says last, the answer, has no work after it and stays where it is; so does what is said in a turn that goes on, which is being read.
#[cfg(test)]
pub(super) fn folded_narration(items: &[Item]) -> Vec<bool> {
    folded_narration_when(Thoughts::On, items)
}

/// `folded_narration` for a conversation whose thoughts are shown or are not (`Thoughts`): a thought with no row is no work that follows,
/// so what was said before it is taken in or left out as it would be with nothing there.
#[cfg(test)]
pub(super) fn folded_narration_when(thoughts: Thoughts, items: &[Item]) -> Vec<bool> {
    folded_narration_with(thoughts, items, &govern::PermissionPairs::of(items), 0)
}

/// `folded_narration_when` for items whose allowed permissions are paired with their tools already (`pairs`): a permission that was
/// allowed has no row either, so it is no work that follows. The first `history` items were told again from a session's history
/// (`ChatLog::history`): its turns are over with no footer to say so, each where the next begins and the last at the end of what was told.
#[cfg(test)]
pub(super) fn folded_narration_with(thoughts: Thoughts, items: &[Item], pairs: &govern::PermissionPairs, history: usize) -> Vec<bool> {
    folded_narration_hiding(HideCalls::Nothing, thoughts, items, pairs, history)
}

/// `folded_narration_with` for a conversation whose calls have rows or have not (`hide`, the choice `Hide calls`): a call that has no row is no work that follows, so what
/// was said before it is taken in or left out as it would be with nothing there.
pub(super) fn folded_narration_hiding(hide: HideCalls, thoughts: Thoughts, items: &[Item], pairs: &govern::PermissionPairs, history: usize) -> Vec<bool> {
    let mut folds = vec![false; items.len()];
    let (mut over, mut work_next) = (false, false);
    for (at, item) in items.iter().enumerate().rev() {
        if at + 1 == history {
            (over, work_next) = (true, false);
        }
        match item {
            // Found from the end back: what is met first is the end of the turn that is after it. What was told again ends a turn at each
            // message of the user's: the turn before it, as the turn before the end of it, is over.
            Item::User { queued: false, .. } => (over, work_next) = (at < history, false),
            Item::Footer { .. } => (over, work_next) = (true, false),
            // Words or a thought of blanks have no row: they are no work that follows and no words said while the agent worked.
            Item::Said(text) | Item::Thought(text) if is_blank(text) => {}
            Item::Said(_) => folds[at] = over && work_next,
            Item::Thought(_) if thoughts == Thoughts::Off => {}
            _ if hides_call(hide, items, at, pairs) => {}
            _ if pairs.permission_hidden(items, at) => {}
            _ => work_next = works_with(items, at, pairs),
        }
    }
    folds
}

/// Whether a run of work is set as its row alone, with no line over it: it is one row, open of itself (the turn goes on, so nothing
/// has shut it) and has no time to tell. A line over it would say what the row says: `Thought` over `Thinking`.
pub(super) fn is_bare(count: usize, open: bool, shut_of_itself: bool, worked: Option<u64>) -> bool {
    count == 1 && open && !shut_of_itself && worked.is_none()
}

/// Whether the call at `at` is the one that ended its turn badly: it did not go well and the end of a turn that failed comes right after
/// it, with nothing said between. That failure has the card of the footer (`cards::turn_error_line`), so the fold line of the run does not
/// count it again; a call that failed and was gone on from is a failure inside the turn, and it is counted.
pub(super) fn ended_the_turn(items: &[Item], at: usize) -> bool {
    matches!(items.get(at), Some(Item::Tool(tool)) if activity::went_badly(tool)) && matches!(items.get(at + 1), Some(Item::Footer { how: How::Failed, .. }))
}

/// Whether the turn that the footer at `footer` ends said nothing at all (`fix193`, b820): a message of the person's began it, and from that message to
/// the footer there is no words of the agent, no thought, no call, no plan, no question and no note. A real omp on a model that answered a picture with
/// empty text ended the turn `done`, and the Thread drew the message and nothing under it, so that a person could not tell a lost answer from none. Words
/// or a thought that are only blanks are nothing, as nothing is drawn of them. A thought alone, a plan alone and a call with no words are NOT empty: they are
/// rows. The turn is the one that `chat::run_of` says (what lies between two footers, with a message that the person sent into it taken in; a replayed
/// session has none), so a turn that the agent went on with by itself, with no message of the person's at all, is no empty turn: nobody was answered.
pub(super) fn said_nothing(items: &[Item], history: usize, footer: usize) -> bool {
    if !matches!(items.get(footer), Some(Item::Footer { .. })) {
        return false;
    }
    let Some(run) = chat::run_of(items, history, footer) else { return false };
    let turn = &items[run.start..footer];
    turn.iter().any(|item| matches!(item, Item::User { queued: false, .. }))
        && turn.iter().all(|item| match item {
            // A message that waits for its turn is no row of this one, and the checkpoint, the undo and the card of what git did in the turn before stand under its footer; the card of the commands that
            // `/help` made says nothing of the turn either.
            Item::User { .. } | Item::Checkpoint { .. } | Item::Undone { .. } | Item::Git(_) | Item::Help(_) => true,
            Item::Said(text) | Item::Thought(text) => is_blank(text),
            Item::Tool(_) | Item::Plan(_) | Item::Ask(_) | Item::Note { .. } | Item::Report { .. } | Item::Failure(_) | Item::Footer { .. } => false,
        })
}

/// The words of the quiet line under the footer at `footer` when its turn said nothing (`said_nothing`), and none when it did. The agent that ended the
/// turn is named as its card names it (`ChatLog::author_of`: `omp`, `Codex`), never by the model that it ran, which is the agent's own choice and says
/// nothing to a person of who did not answer.
pub(super) fn empty_turn_words(log: &chat::ChatLog, footer: usize) -> Option<String> {
    said_nothing(&log.items, log.history, footer).then(|| chat_states::words::ended_empty(log.author_of(footer)))
}

/// Whether a row opens to anything that its line does not say already (a row that does not has no chevron and no press). What a tool
/// printed is not on its line at rest, whether it went well or not (Cursor's way: a failed call says nothing under its row), so any word
/// of it is more: one that printed a line and failed has that line one press away. Empty lines are not words.
pub(super) fn opens(details: &[Detail]) -> bool {
    lines_of(details).iter().any(|line| !matches!(line, Detail::Output(text) if text.trim().is_empty()))
}

/// What the path of a tool opens in the window: the file, made whole with the folder the conversation works in, and the line when the
/// words end in `:12` or `:12:5`. Nothing for words that are not a path of this computer (a page, an empty word, a relative path when
/// no folder is known). A path that begins with `~/` is below the home folder, as a shell reads it, and not a name in the folder.
pub(super) fn open_target(cwd: &Path, said: &str) -> Option<(PathBuf, Option<usize>)> {
    open_target_from(cwd, said, &crate::os_paths::home_dir())
}

/// `open_target` with the home folder given, which `~/` is below: the one of a person is a folder that a test cannot choose.
fn open_target_from(cwd: &Path, said: &str, home: &Path) -> Option<(PathBuf, Option<usize>)> {
    let bare = |c: char| matches!(c, '`' | '\'' | '"' | ',' | ';' | '(' | ')');
    let said = said.trim().trim_matches(bare);
    // A `file:` address is read as the terminal reads one (`osc::file_path`): the host is none or this computer's, the `%` escapes are the characters they stand for (`my%20proj`), and
    // on Windows the drive is the first part of its path (`file:///C:/Users/me/a.rs`, which is `C:\Users\me\a.rs` and not a path under the folder of the Thread). An address that names
    // another computer's file is no file of this one.
    let decoded;
    let said = if said.get(..7).is_some_and(|scheme| scheme.eq_ignore_ascii_case("file://")) {
        decoded = crate::osc::file_path(said.as_bytes())?;
        decoded.as_str()
    } else {
        said
    };
    if said.is_empty() || said.contains("://") {
        return None;
    }
    let (path, line) = split_line(said);
    // Words that are only a line (`:12`) name no file.
    if path.is_empty() || path.starts_with(':') {
        return None;
    }
    let path = without_verbatim(path);
    // `~/notes.md` is `notes.md` below the home folder: a shell would say so, and an answer that links `[~/.zshrc](~/.zshrc)` means that file. Only where the home folder is a whole path.
    let below_home;
    let path = match crate::os_paths::tilde_below(path) {
        Some(rest) if !rest.is_empty() && home.is_absolute() => {
            below_home = home.join(rest);
            below_home.as_path()
        }
        _ => Path::new(path),
    };
    let whole = if path.is_absolute() {
        path.to_path_buf()
    } else if cwd.as_os_str().is_empty() {
        return None;
    } else if let Some((drive, rest)) = drive_relative(path) {
        // `C:notes.md` is a name below the current folder of the drive C: the Thread's own folder where that is on C, and else the root of C, which is the current folder of a drive that a program that
        // was started in `D:\proj` has never been in. Joined as it stands it is `C:notes.md` itself, which the system reads against the folder that Cursio is in, and that is no place of the Thread.
        match drive_of(cwd) {
            Some(own) if own.eq_ignore_ascii_case(&drive) => cwd.join(rest),
            _ => PathBuf::from(format!("{drive}:{}", std::path::MAIN_SEPARATOR)).join(rest),
        }
    } else {
        cwd.join(path)
    };
    let whole = tidy(&whole);
    // A share or a device of Windows is another computer's file, as a `file:` address of another host is (above): to open it is to ask the network for it, with the name of the person. It is a file of this one
    // where the folder that the Thread works in is that share and the file is below it.
    if crate::os_fs::is_far(&whole) && (cwd.as_os_str().is_empty() || !crate::os_fs::is_within(&whole, cwd)) {
        return None;
    }
    Some((whole, line))
}

/// A path of a drive in the long form that Windows gives a path (`\\?\C:\Users\me\a.rs`: what `canonicalize` says of one, and what a program prints of it) is the path of the drive: the prefix is taken off, so that
/// the file is the one that the Thread's folder is a folder of (`C:\Users\me`) and not another path to it. The prefix before anything that is no drive (`\\?\UNC\server\share`, `\\.\pipe\x`) is left, and what is no
/// path of that form is as it was.
pub(super) fn without_verbatim(path: &str) -> &str {
    match path.strip_prefix(r"\\?\") {
        Some(rest) if matches!(rest.as_bytes(), [drive, b':', b'\\', ..] if drive.is_ascii_alphabetic()) => rest,
        _ => path,
    }
}

/// The drive and the rest of a path that has a drive and no root (`C:notes.md`, `C:..\a.rs`), as Windows reads one: a name below the current folder of that drive. None for every other path, and for
/// every path on a system that has no drives.
fn drive_relative(path: &Path) -> Option<(char, PathBuf)> {
    use std::path::{Component, Prefix};
    if path.has_root() {
        return None;
    }
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else { return None };
    let Prefix::Disk(letter) = prefix.kind() else { return None };
    Some((char::from(letter), parts.as_path().to_path_buf()))
}

/// The letter of the drive that a path is on, when it has one.
fn drive_of(path: &Path) -> Option<char> {
    use std::path::{Component, Prefix};
    match path.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => Some(char::from(letter)),
            _ => None,
        },
        _ => None,
    }
}

/// The words without a line number at their end, and the number: `src/a.rs:12:5` is `src/a.rs` and 12.
fn split_line(said: &str) -> (&str, Option<usize>) {
    let mut path = said.trim_end_matches(':');
    let mut line = None;
    // At most two numbers (a line and a column) come after the name; the first of them is the line.
    for _ in 0..2 {
        match path.rsplit_once(':') {
            Some((head, tail)) if !head.is_empty() && !tail.is_empty() && tail.bytes().all(|byte| byte.is_ascii_digit()) => {
                line = tail.parse().ok();
                path = head;
            }
            _ => break,
        }
    }
    (path, line)
}

/// A path without its `.` and the `..` that go back over a folder before them, as written (no disk is asked).
fn tidy(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut tidy = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if tidy.file_name().is_some() => {
                tidy.pop();
            }
            other => tidy.push(other.as_os_str()),
        }
    }
    tidy
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod windows_tests;
#[cfg(test)]
mod hostile_fourth_tests;
#[cfg(test)]
mod thought_body_tests;
#[cfg(test)]
mod tilde_tests;
#[cfg(test)]
mod tests {
    use super::*;

    fn tool(kind: &str) -> Item {
        Item::Tool(Tool { id: "t".into(), title: "Read a".into(), kind: kind.into(), state: ToolState::Done, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None, purpose: None })
    }

    fn said(text: &str) -> Item {
        Item::Said(text.into())
    }

    fn user() -> Item {
        Item::User { text: "a".into(), queued: false, files: Vec::new() }
    }

    fn footer() -> Item {
        Item::Footer { how: How::Fine, words: "done".into(), secs: 1 }
    }

    #[test]
    fn a_thought_is_called_by_its_last_bold_phrase_or_heading() {
        assert_eq!(thought_title("**Mapping the loader**\n\nI need to see how it reads.").as_deref(), Some("Mapping the loader"));
        assert_eq!(thought_title("**First**\n\ntext\n\n**Second step**\n\nmore").as_deref(), Some("Second step"), "the last one");
        assert_eq!(thought_title("# Plan\ntext\n## Next move\nmore").as_deref(), Some("Next move"));
        assert_eq!(thought_title("**A bold one**\n\n## A heading after it\n").as_deref(), Some("A heading after it"), "whichever comes later");
        assert_eq!(thought_title("## A heading\n\nand then **a bold one** in it").as_deref(), Some("a bold one"));
        assert_eq!(thought_title("Let me think about this."), None);
        assert_eq!(thought_title(""), None);
    }

    #[test]
    fn what_is_not_closed_or_not_a_phrase_is_not_a_title() {
        assert_eq!(thought_title("**Mapping the loa"), None, "the thought is still being written");
        assert_eq!(thought_title("**Done**\n\nthen **unfinished"), Some("Done".to_string()), "an open one does not take the place of a closed one");
        assert_eq!(thought_title("## Half a head"), None, "a heading line that has not ended may be half written");
        assert_eq!(thought_title("#nospace\n"), None, "a hash that is not a heading");
        assert_eq!(thought_title("****"), None);
        assert_eq!(thought_title("**one\ntwo** and **three**").as_deref(), Some("three"), "a phrase over two lines is not one");
    }

    #[test]
    fn a_title_is_plain_and_short() {
        assert_eq!(thought_title("**Checking the tests.**").as_deref(), Some("Checking the tests"));
        assert_eq!(thought_title("**Reading   the\tloader:**").as_deref(), Some("Reading the loader"));
        let long = format!("**{}**", "word ".repeat(30));
        let title = thought_title(&long).unwrap();
        assert!(title.chars().count() <= TITLE_MOST + 1 && title.ends_with('\u{2026}'), "{title}");
        assert!(!title.contains("  "));
    }

    #[test]
    fn narration_of_a_finished_turn_goes_into_the_fold_and_the_answer_does_not() {
        // The first words of a turn, and what is said between work, are folded; what is said last is the answer.
        let items = [user(), said("I'll look."), tool("read"), said("Now the edit."), tool("edit"), said("Done."), footer()];
        assert_eq!(folded_narration(&items), vec![false, true, false, true, false, false, false]);
        // A turn that goes on is being read: nothing of it is folded.
        let going = [user(), said("I'll look."), tool("read"), said("Now the edit."), tool("edit")];
        assert_eq!(folded_narration(&going), vec![false; 5]);
        // A turn with no work has only what it says.
        assert_eq!(folded_narration(&[user(), said("Hi."), footer()]), vec![false; 3]);
        // More that is said in a row before work is folded with the rest.
        let two = [user(), said("a"), said("b"), tool("read"), said("answer"), footer()];
        assert_eq!(folded_narration(&two), vec![false, true, true, false, false, false]);
    }

    #[test]
    fn narration_is_folded_in_the_turn_it_is_said_in_and_in_no_other() {
        let items = [user(), said("a"), tool("read"), said("answer"), footer(), user(), said("b"), tool("read")];
        let folds = folded_narration(&items);
        assert!(folds[1] && !folds[3], "the turn that is over: {folds:?}");
        assert!(!folds[6], "the turn that goes on is not folded, as the one before it is");
        // A question stands between what is said and the work after it: the fold cannot take the words in.
        let ask = Item::Ask(Box::new(crate::chat::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "x".into(),
            details: Vec::new(),
            offers: Vec::new(),
            shape: Default::default(),
            answer: None,
        }));
        let asked = [user(), said("a"), ask, tool("read"), said("answer"), footer()];
        assert!(!folded_narration(&asked)[1], "what is said before a question stays");
    }

    #[test]
    fn the_path_of_a_tool_opens_the_file_it_names() {
        let cwd = Path::new("/work/alpha");
        assert_eq!(open_target(cwd, "src/main.rs"), Some((PathBuf::from("/work/alpha/src/main.rs"), None)));
        assert_eq!(open_target(cwd, "/etc/hosts"), Some((PathBuf::from("/etc/hosts"), None)), "a whole path is as it is");
        assert_eq!(open_target(cwd, "`src/lib.rs:41`"), Some((PathBuf::from("/work/alpha/src/lib.rs"), Some(41))), "quotes go, and the line is the number");
        assert_eq!(open_target(cwd, "src/lib.rs:41:7"), Some((PathBuf::from("/work/alpha/src/lib.rs"), Some(41))), "a column is not a line");
        assert_eq!(open_target(cwd, "file:///work/alpha/a.rs"), Some((PathBuf::from("/work/alpha/a.rs"), None)));
        assert_eq!(open_target(cwd, "./src/../Cargo.toml"), Some((PathBuf::from("/work/alpha/Cargo.toml"), None)), "no dots in a path");
        assert_eq!(open_target(cwd, "notes:"), Some((PathBuf::from("/work/alpha/notes"), None)));
    }

    #[test]
    fn what_is_not_a_path_of_this_computer_opens_nothing() {
        let cwd = Path::new("/work/alpha");
        assert_eq!(open_target(cwd, ""), None);
        assert_eq!(open_target(cwd, "   "), None);
        assert_eq!(open_target(cwd, "https://example.com/a.rs"), None, "a page is not a file");
        assert_eq!(open_target(cwd, ":12"), None);
        assert_eq!(open_target(Path::new(""), "src/main.rs"), None, "a relative path with no folder to be relative to");
        // A whole path begins with a drive on Windows: `/abs/a.rs` is not whole there, and has no folder to be relative to.
        let whole = if cfg!(windows) { "C:/abs/a.rs" } else { "/abs/a.rs" };
        assert_eq!(open_target(Path::new(""), whole), Some((PathBuf::from(whole), None)));
    }

    #[test]
    fn a_run_of_one_that_is_open_of_itself_has_no_line_over_it() {
        assert!(is_bare(1, true, false, None), "a thought that is being thought is its row");
        assert!(!is_bare(1, false, true, None), "shut: the line is all there is of it");
        assert!(!is_bare(1, true, true, None), "opened by a press: the line is the way to shut it again");
        assert!(!is_bare(1, true, false, Some(4)), "the line says how long the turn took");
        assert!(!is_bare(2, true, false, None), "two rows have a line that says what they are");
    }

    #[test]
    fn the_end_of_turn_line_says_what_changed_as_the_sessions_do() {
        assert_eq!(changed_words(1), "1 file changed");
        assert_eq!(changed_words(3), "3 files changed");
    }

    #[test]
    fn the_files_past_the_cap_are_said_to_be_in_review() {
        assert_eq!(more_words(120), "and 120 more in Review");
        assert_eq!(more_words(1), "and 1 more in Review");
    }

    #[test]
    fn the_row_that_opens_the_rest_says_how_many_there_are() {
        assert_eq!(show_more_words(2), "Show 2 more");
        assert_eq!(show_more_words(66), "Show 66 more");
    }

    #[test]
    fn a_card_of_up_to_five_files_lists_them_all_and_a_longer_one_lists_four_and_a_row_that_shows_the_rest() {
        // Cursor's rule: with more than five files, four have a row and the fifth row says how many more there are.
        let cap = 100;
        for (files, expanded, shown, more) in [
            (0, false, 0, None),
            (1, false, 1, None),
            (1, true, 1, None),
            (4, false, 4, None),
            (4, true, 4, None),
            (5, false, 5, None),
            (5, true, 5, None),
            (6, false, 4, Some(2)),
            (6, true, 6, None),
            (70, false, 4, Some(66)),
            (70, true, 70, None),
            (700, false, 4, Some(696)),
        ] {
            assert_eq!(card_rows(files, expanded, cap), Rows { shown, more }, "{files} files, expanded {expanded}");
        }
    }

    #[test]
    fn what_the_person_opened_is_shown_up_to_the_cap_and_the_rest_is_counted() {
        assert_eq!(card_rows(100, true, 100), Rows { shown: 100, more: None });
        assert_eq!(card_rows(101, true, 100), Rows { shown: 100, more: Some(1) });
        assert_eq!(card_rows(700, true, 100), Rows { shown: 100, more: Some(600) });
        // The cap is never what hides a card of five files or less.
        assert_eq!(card_rows(5, false, 100), Rows { shown: 5, more: None });
    }

    #[test]
    fn a_child_agent_has_one_status_line_that_does_not_repeat_the_verb() {
        let calls = || Some("3 calls".to_string());
        // At work, or done: the verb of the row (`Delegating`, `Delegated`) says so, so the line is the agent and the calls.
        assert_eq!(status_line(Some("explore"), ToolState::Running, false, calls(), 1, None), "explore \u{b7} 3 calls, 1 at work");
        assert_eq!(status_line(Some("explore"), ToolState::Done, false, calls(), 0, None), "explore \u{b7} 3 calls");
        // What went wrong is said, and what was stopped.
        assert_eq!(status_line(None, ToolState::Failed, false, None, 0, None), "failed");
        assert_eq!(status_line(None, ToolState::Stopped, true, None, 0, Some("aborted \u{b7} model x")), "aborted \u{b7} model x");
        assert_eq!(status_line(None, ToolState::Stopped, false, calls(), 0, None), "stopped \u{b7} 3 calls");
        // Nothing to say is no line.
        assert_eq!(status_line(Some(""), ToolState::Running, false, None, 0, Some("")), "");
    }

    #[test]
    fn a_checkpoint_line_gives_way_to_the_end_of_turn_line_that_has_its_undo() {
        let edit = Item::Tool(Tool {
            id: "e".into(),
            title: "Edit a.rs".into(),
            kind: "edit".into(),
            state: ToolState::Done,
            details: vec![Detail::File("a.rs".into()), Detail::Removed("x".into()), Detail::Added("y".into())],
            whole: Vec::new(),
            parent: None,
            agent: None,
            args: None,
            purpose: None,
        });
        let checkpoint = || Item::Checkpoint { turn: 1, scope: "s".into(), root: "/r".into(), files: 1 };
        // The turn changed a file and has its line: the checkpoint after it has no line of its own.
        let changed = [user(), edit.clone(), said("done"), footer(), checkpoint()];
        assert!(checkpoint_yields(&changed, 4, ""));
        // A turn that no tool of the agent changed a file in (a command wrote them) has no such line: the checkpoint is alone.
        let wrote = [user(), tool("execute"), said("done"), footer(), checkpoint()];
        assert!(!checkpoint_yields(&wrote, 4, ""));
        // What is not a checkpoint, and a checkpoint that does not follow an end of turn, are not asked.
        assert!(!checkpoint_yields(&changed, 3, ""));
        assert!(!checkpoint_yields(&[checkpoint()], 0, ""));
        assert!(!checkpoint_yields(&[user(), edit, checkpoint()], 2, ""));
    }

    #[test]
    fn a_checkpoint_that_puts_back_more_files_than_the_card_lists_keeps_its_line_and_counts_them() {
        let edited = |path: &str| {
            Item::Tool(Tool {
                id: path.into(),
                title: format!("Edit {path}"),
                kind: "edit".into(),
                state: ToolState::Done,
                details: vec![Detail::File(path.into()), Detail::Added("y".into())],
                whole: Vec::new(),
                parent: None,
                agent: None,
                args: None,
                purpose: None,
            })
        };
        let checkpoint = |files| Item::Checkpoint { turn: 1, scope: "s".into(), root: crate::testkit::whole("/r"), files };
        let turn = |files| [user(), edited("a.rs"), tool("execute"), said("done"), footer(), checkpoint(files)];
        // The card lists a.rs and the checkpoint holds three files: two were changed by commands or by a patch that deleted them, which no row of an edit says. The line stays beside the card and counts them.
        assert_eq!(checkpoint_beside(&turn(3), 5, ""), Some(2));
        assert!(!checkpoint_yields(&turn(3), 5, ""));
        assert_eq!(checkpoint_beside(&turn(2), 5, ""), Some(1));
        // As many files as the card lists, or fewer (an edit that changed nothing in the end), leave nothing to say: the card's line is the only one.
        assert_eq!(checkpoint_beside(&turn(1), 5, ""), None);
        assert!(checkpoint_yields(&turn(1), 5, ""));
        let two = [user(), edited("a.rs"), edited("b.rs"), said("done"), footer(), checkpoint(2)];
        assert_eq!(checkpoint_beside(&two, 5, ""), None);
        assert!(checkpoint_yields(&two, 5, ""));
        // A file outside the folder of the checkpoints is in none of them: the card lists a.rs and that one, and the checkpoint holds a.rs and a file that a command changed. Its path is a whole one of this
        // system (on Windows `C:\elsewhere\b.rs`: a path with no drive is no whole path there, and one that is not whole is read from where the agent stands, which is in the folder).
        let outside = [user(), edited("a.rs"), edited(&crate::testkit::whole("/elsewhere/b.rs")), said("done"), footer(), checkpoint(2)];
        assert_eq!(checkpoint_beside(&outside, 5, ""), Some(1));
        // A turn with no card has no line to stand beside, and its checkpoint is alone.
        let wrote = [user(), tool("execute"), said("done"), footer(), checkpoint(3)];
        assert_eq!(checkpoint_beside(&wrote, 4, ""), None);
        assert!(!checkpoint_yields(&wrote, 4, ""));
        // Only a checkpoint that follows an end of turn is asked.
        assert_eq!(checkpoint_beside(&turn(3), 4, ""), None);
        assert_eq!(checkpoint_beside(&turn(3), 0, ""), None);
    }
}
