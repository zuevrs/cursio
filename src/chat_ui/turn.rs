//! The parts of a turn that are logic and no drawing: what a thought is called, which of what the agent said a finished turn takes into
//! the fold of its work, how a tool ended and the one line that says why, and the file that the path of a tool opens. `chat_ui` and `rich`
//! draw them.

use super::*;

/// The most characters of the title of a thought: it shares its line with the words that say how long the thought took.
const TITLE_MOST: usize = 48;

/// What the line at the end of a turn calls what the turn changed, in Cursor's words: `1 File Changed`, `3 Files Changed`.
pub(super) fn changed_words(files: usize) -> String {
    format!("{files} {} Changed", if files == 1 { "File" } else { "Files" })
}

/// What the last line of a card that is opened up to its cap says about the files it does not list, and where they are (`Review` has
/// them all): `and 120 more in Review`.
pub(super) fn more_words(more: usize) -> String {
    format!("and {more} more in Review")
}

/// What the row that opens the rest of a card says, in Cursor's words: `Show 2 more`.
pub(super) fn show_more_words(more: usize) -> String {
    format!("Show {more} more")
}

/// How long something took, in Cursor's words and in as few as are plain: `1s` (nothing is said to take less), `45s`, `6m 34s`, `10m`,
/// `1h 2m`, `2h`. A unit that is nought is not said, and an hour and more has no seconds. The line of the work of a turn, the line of
/// a turn that did not end well and the clock of a long tool all say a time this way, so that one time is not told three ways.
pub(super) fn duration_words(secs: u64) -> String {
    match secs {
        0..=59 => format!("{}s", secs.max(1)),
        60..=3599 if secs.is_multiple_of(60) => format!("{}m", secs / 60),
        60..=3599 => format!("{}m {}s", secs / 60, secs % 60),
        _ if secs % 3600 < 60 => format!("{}h", secs / 3600),
        _ => format!("{}h {}m", secs / 3600, secs % 3600 / 60),
    }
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
        ToolState::Failed => parts.push("failed".to_string()),
        ToolState::Stopped => parts.push(if aborted { "aborted" } else { "stopped" }.to_string()),
        ToolState::Running | ToolState::Done => {}
    }
    if let Some(calls) = calls {
        parts.push(if at_work > 0 { format!("{calls}, {at_work} at work") } else { calls });
    }
    for part in args.unwrap_or_default().split(" \u{b7} ").filter(|part| !part.is_empty() && *part != "aborted") {
        parts.push(part.to_string());
    }
    parts.join(" \u{b7} ")
}

/// Whether the checkpoint line at `ix` has no place of its own: it follows the end of a turn that changed files, and the line of that end
/// has the way back (`Undo All`, which goes through this very checkpoint), so a second line with another way would say it twice. A
/// checkpoint after a turn in which no tool of the agent was seen to change a file (a command that wrote them) is alone, and is drawn.
pub(super) fn checkpoint_yields(items: &[Item], ix: usize) -> bool {
    ix > 0
        && matches!(items.get(ix), Some(Item::Checkpoint { .. }))
        && matches!(items.get(ix - 1), Some(Item::Footer { .. }))
        && !super::turn_edits(items, ix - 1).is_empty()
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
    Some(match title.char_indices().nth(TITLE_MOST) {
        Some((cut, _)) => format!("{}\u{2026}", title[..cut].trim_end()),
        None => title.to_string(),
    })
}

/// For each item, whether it is something the agent said while it worked, which the fold of the work of a finished turn takes in with
/// the rest: the turn is over (its footer is there) and what follows it, not counting more of what the agent said, is work. What it
/// says last, the answer, has no work after it and stays where it is; so does what is said in a turn that goes on, which is being read.
pub(super) fn folded_narration(items: &[Item]) -> Vec<bool> {
    let mut folds = vec![false; items.len()];
    let (mut over, mut work_next) = (false, false);
    for (at, item) in items.iter().enumerate().rev() {
        match item {
            // Found from the end back: what is met first is the end of the turn that is after it.
            Item::User { queued: false, .. } => (over, work_next) = (false, false),
            Item::Footer { .. } => (over, work_next) = (true, false),
            Item::Said(_) => folds[at] = over && work_next,
            _ => work_next = works(items, at),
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

/// How a tool ended when it did not go well, as its row says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ended {
    /// A command ended with this code, which was not 0.
    Code(i32),
    /// The agent said that the tool failed, and no code says more.
    Failed,
}

/// How a tool ended, when it did not go well: by the code of a command that ended with one that was not 0 (OpenCode says `completed` of
/// such a command and the code is what tells), else by the agent's own word that it failed. A tool that was stopped did not fail.
pub(super) fn ended(state: ToolState, details: &[Detail]) -> Option<Ended> {
    match (exit_of(details), state) {
        (Some(code), _) => Some(Ended::Code(code)),
        (None, ToolState::Failed) => Some(Ended::Failed),
        _ => None,
    }
}

/// What a row says under itself of a tool that did not go well, so that a failure is not behind a press: the last line that it printed
/// with something in it, without the escapes of a terminal. What a command ends with is what says why it ended (`error: test failed,
/// to rerun pass ...`), so it is the end that is looked for and not the start. Nothing for a tool that went well, one that was stopped,
/// and one that printed no word.
pub(super) fn failure_line(state: ToolState, details: &[Detail]) -> Option<String> {
    if state == ToolState::Stopped || ended(state, details).is_none() {
        return None;
    }
    let (printed, _) = chat_tools::printed(lines_of(details));
    printed.iter().rev().map(|line| line.trim()).find(|line| !line.is_empty()).map(str::to_string)
}

/// Whether a row opens to anything that its line does not say already (a row that does not has no chevron and no press). What a tool
/// printed is not on its line at rest, so any word of it is more; but the line of a tool that did not go well is the last line that it
/// printed (`failure_line`), so one that printed that line and no more has nothing else to open to. Empty lines are not words.
pub(super) fn opens(state: ToolState, details: &[Detail]) -> bool {
    let words = lines_of(details).iter().filter(|line| !matches!(line, Detail::Output(text) if text.trim().is_empty())).count();
    words > usize::from(failure_line(state, details).is_some())
}

/// What the path of a tool opens in the window: the file, made whole with the folder the conversation works in, and the line when the
/// words end in `:12` or `:12:5`. Nothing for words that are not a path of this computer (a page, an empty word, a relative path when
/// no folder is known).
pub(super) fn open_target(cwd: &Path, said: &str) -> Option<(PathBuf, Option<usize>)> {
    let bare = |c: char| matches!(c, '`' | '\'' | '"' | ',' | ';' | '(' | ')');
    let said = said.trim().trim_matches(bare);
    let said = said.strip_prefix("file://").unwrap_or(said);
    if said.is_empty() || said.contains("://") {
        return None;
    }
    let (path, line) = split_line(said);
    // Words that are only a line (`:12`) name no file.
    if path.is_empty() || path.starts_with(':') {
        return None;
    }
    let path = Path::new(path);
    let whole = if path.is_absolute() {
        path.to_path_buf()
    } else if cwd.as_os_str().is_empty() {
        return None;
    } else {
        cwd.join(path)
    };
    Some((tidy(&whole), line))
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
mod tests {
    use super::*;

    fn tool(kind: &str) -> Item {
        Item::Tool(Tool { id: "t".into(), title: "Read a".into(), kind: kind.into(), state: ToolState::Done, details: Vec::new(), whole: Vec::new(), parent: None, agent: None, args: None })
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
        let ask = Item::Ask(crate::chat::Ask {
            id: 1,
            what: AskKind::Permission,
            title: "x".into(),
            details: Vec::new(),
            offers: Vec::new(),
            shape: Default::default(),
            answer: None,
        });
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
        assert_eq!(open_target(Path::new(""), "/abs/a.rs"), Some((PathBuf::from("/abs/a.rs"), None)));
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
    fn the_end_of_turn_line_says_what_changed_in_cursors_words() {
        assert_eq!(changed_words(1), "1 File Changed");
        assert_eq!(changed_words(3), "3 Files Changed");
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
    fn how_long_it_took_is_said_in_the_units_that_fit() {
        // Cursor's rule: `1s` under a second, `Ns`, `Xm Ys` or `Xm`, `Xh Ym` or `Xh`; a unit that is nought is not said.
        for (secs, words) in [
            (0, "1s"),
            (1, "1s"),
            (59, "59s"),
            (60, "1m"),
            (61, "1m 1s"),
            (119, "1m 59s"),
            (120, "2m"),
            (3599, "59m 59s"),
            (3600, "1h"),
            (3659, "1h"),
            (3660, "1h 1m"),
            (3 * 3600 + 25 * 60 + 9, "3h 25m"),
            (7200, "2h"),
            (25 * 3600, "25h"),
        ] {
            assert_eq!(duration_words(secs), words, "{secs} s");
        }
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
        });
        let checkpoint = || Item::Checkpoint { turn: 1, scope: "s".into(), root: "/r".into(), files: 1 };
        // The turn changed a file and has its line: the checkpoint after it has no line of its own.
        let changed = [user(), edit.clone(), said("done"), footer(), checkpoint()];
        assert!(checkpoint_yields(&changed, 4));
        // A turn that no tool of the agent changed a file in (a command wrote them) has no such line: the checkpoint is alone.
        let wrote = [user(), tool("execute"), said("done"), footer(), checkpoint()];
        assert!(!checkpoint_yields(&wrote, 4));
        // What is not a checkpoint, and a checkpoint that does not follow an end of turn, are not asked.
        assert!(!checkpoint_yields(&changed, 3));
        assert!(!checkpoint_yields(&[checkpoint()], 0));
        assert!(!checkpoint_yields(&[user(), edit, checkpoint()], 2));
    }
}
