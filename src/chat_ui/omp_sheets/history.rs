//! The prompts that were typed in omp's sessions, as the picker lists them (`/history`, `ctrl+r` in the field of an omp Thread): the rows made
//! of what `sessions::omp_prompts` reads, in the groups of the day, newest first. A row gives back the words of its prompt, which the Thread
//! puts in its field in the place of what was there, and does not send (`build72_omp_windows_2` q2). The same window lists the prompts of the project's sessions
//! in a Thread of Claude Code, of Codex or of Gemini CLI (`sessions::earlier_prompts`, `ctrl+r` in the field, as the agent's own screen has it). Nothing here draws or reads a file.

use super::picker::{Action, Column, Do, Group, Item, Layout, Props, Size};
use super::resume::{DAYS, day_of};
use crate::assets;
use crate::elapsed;
use crate::sessions::{self, Prompt};
use std::time::SystemTime;

/// What the list says when there is nothing in it, and when the words that were typed find nothing of it.
pub(super) const EMPTY: &str = tr_const!("No history yet");
pub(super) const NO_MATCH: &str = tr_const!("No matching history");

/// How many letters of a prompt its row shows: a row is one line. The whole prompt is what the search reads and what is put in the field.
const LABEL_CHARS: usize = 200;

/// The prompts as the window lists them, by the clock of this computer.
pub(super) fn props(prompts: &[Prompt], now: SystemTime) -> Props {
    props_with(prompts, now, sessions::utc_offset(now))
}

/// The same window for the prompts of one project's sessions (a Thread of Claude Code, of Codex or of Gemini CLI): the rows are the same, and the line under the title says whose they are.
pub(super) fn project_props(prompts: &[Prompt], now: SystemTime) -> Props {
    Props { subtitle: tr!("Prompts from the sessions of this project").to_string(), ..props(prompts, now) }
}

/// What a Thread's agent has written down of the project's prompts (`found`, newest first), and with it the words that this Thread sent itself (`own`, oldest first) that
/// are not in the files yet: the agent writes them down as it takes them, so they are not there for a moment. Those are the newest, by this clock. A secret is left out here
/// as it is in the files, and so is what is empty.
pub(super) fn with_own(found: Vec<Prompt>, own: &[String], now: SystemTime) -> Vec<Prompt> {
    let mut missing: Vec<Prompt> = Vec::new();
    for text in own.iter().rev() {
        let text = text.trim();
        if text.is_empty() || text.lines().any(crate::typeahead::looks_secret) || found.iter().chain(missing.iter()).any(|prompt| prompt.text == text) {
            continue;
        }
        missing.push(Prompt { text: text.to_string(), at: now });
    }
    missing.extend(found);
    missing
}

/// `props` on a clock that is `offset` seconds east of UTC (a test says which, so that its days do not depend on where it runs).
pub(super) fn props_with(prompts: &[Prompt], now: SystemTime, offset: i64) -> Props {
    Props {
        title: tr!("History").to_string(),
        subtitle: tr!("Prompts from every session").to_string(),
        placeholder: tr!("Search prompts\u{2026}").to_string(),
        icon: assets::HISTORY,
        noun: tr_const!("prompts"),
        size: Size::Md,
        layout: Layout::Plain,
        columns: vec![Column { head: tr!("when"), width: 44.0 }],
        groups: DAYS.iter().map(|day| Group { label: tr!(*day).to_string() }).collect(),
        items: prompts.iter().map(|prompt| row(prompt, now, offset)).collect(),
        actions: actions(),
        empty: tr!(EMPTY).to_string(),
        no_match: tr!(NO_MATCH),
        ..Props::default()
    }
}

/// One row: the prompt on one line, how long ago it was typed in the column, and the exact words of it as what is given back. The id is the
/// prompt itself: prompts are listed once each, so no two rows have the same one.
fn row(prompt: &Prompt, now: SystemTime, offset: i64) -> Item {
    let line = one_line(&prompt.text);
    Item {
        id: prompt.text.clone(),
        label: cut(&line),
        facts: vec![elapsed::span(now.duration_since(prompt.at).map_or(0, |gone| gone.as_secs()))],
        group: day_of(now, prompt.at, offset),
        tip: elapsed::ago_at(now, prompt.at),
        // What the row does not show of a long prompt is still looked through.
        also: line,
        ..Item::default()
    }
}

/// The words of a prompt on one line: lines and runs of blanks are one space.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A line cut to what a row shows, at a whole letter, with a mark where it was cut.
fn cut(line: &str) -> String {
    let head = crate::graphemes::head(line, LABEL_CHARS);
    if head.len() < line.len() { format!("{head}\u{2026}") } else { head.to_string() }
}

/// The buttons of the foot: Close, and Insert, the main one, last.
pub(super) fn actions() -> Vec<Action> {
    vec![
        Action { what: Do::Close, label: tr!("Close").to_string(), key: tr!("Esc"), primary: false, left: false, off: None },
        Action { what: Do::Pick, label: tr!("Insert").to_string(), key: "\u{21b5}", primary: true, left: false, off: None },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::omp_sheets::picker::{Line, shown};
    use std::time::{Duration, UNIX_EPOCH};

    /// Noon of a day, UTC, with a clock that is on UTC.
    const NOON: u64 = 1_790_000_000 - 1_790_000_000 % 86_400 + 43_200;

    fn at(secs_before_noon: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(NOON - secs_before_noon)
    }

    fn typed(text: &str, secs_before_noon: u64) -> Prompt {
        Prompt { text: text.to_string(), at: at(secs_before_noon) }
    }

    fn labels(props: &Props, query: &str) -> Vec<String> {
        shown(props, query).items().map(|place| props.items[place].label.clone()).collect()
    }

    #[test]
    fn the_rows_are_the_prompts_newest_first_in_the_groups_of_the_day_with_how_long_ago_in_the_column() {
        let prompts = [typed("fix the build", 600), typed("add a flag", 86_400), typed("write the docs", 3 * 86_400), typed("old idea", 40 * 86_400)];
        let p = props_with(&prompts, at(0), 0);
        assert_eq!((p.title.as_str(), p.noun, p.placeholder.as_str()), ("History", "prompts", "Search prompts\u{2026}"));
        assert_eq!((p.size, p.layout), (Size::Md, Layout::Plain));
        assert_eq!(p.columns.iter().map(|column| column.head).collect::<Vec<_>>(), ["when"]);
        assert_eq!(p.items.iter().map(|item| (item.label.as_str(), item.group)).collect::<Vec<_>>(), [("fix the build", 0), ("add a flag", 1), ("write the docs", 2), ("old idea", 3)]);
        assert_eq!(p.items.iter().map(|item| item.facts[0].as_str()).collect::<Vec<_>>(), ["10m", "1d", "3d", "5w"]);
        let rows = shown(&p, "");
        let heads: Vec<usize> = rows.lines.iter().filter_map(|line| if let Line::Head(group) = line { Some(*group) } else { None }).collect();
        assert_eq!(heads, [0, 1, 2, 3], "a heading for each day that has a prompt");
    }

    #[test]
    fn what_is_given_back_is_the_prompt_as_it_was_typed_and_the_row_shows_it_on_one_line() {
        let long = format!("start {} end", "word ".repeat(120));
        let prompts = [typed("two lines\n  with   blanks\t", 10), typed(&long, 20)];
        let p = props_with(&prompts, at(0), 0);
        assert_eq!(p.items[0].id, "two lines\n  with   blanks\t", "the id is the words as they were");
        assert_eq!(p.items[0].label, "two lines with blanks");
        assert!(p.items[1].label.ends_with('\u{2026}') && p.items[1].label.chars().count() <= LABEL_CHARS + 1, "a long one is cut with a mark");
        assert_eq!(p.items[1].id, long, "but is given back whole");
        assert!(shown(&p, "end").count == 1, "and the search reads what the row does not show");
    }

    #[test]
    fn the_search_finds_by_the_words_of_the_prompt_and_says_so_when_it_finds_none() {
        let p = props_with(&[typed("fix the build", 10), typed("add a flag to the cli", 20), typed("write the docs", 30)], at(0), 0);
        assert_eq!(shown(&p, "the").count, 3, "all three have the letters");
        assert_eq!(labels(&p, "flag cli"), ["add a flag to the cli"]);
        assert!(labels(&p, "zebra").is_empty());
        assert_eq!((p.empty.as_str(), p.no_match), ("No history yet", "No matching history"));
    }

    #[test]
    fn the_prompts_of_a_project_are_the_same_rows_under_a_line_that_says_whose_they_are() {
        let prompts = [typed("fix the build", 600), typed("two lines\nof words", 86_400)];
        let (project, omp) = (project_props(&prompts, at(0)), props_with(&prompts, at(0), 0));
        assert_eq!(project.subtitle, "Prompts from the sessions of this project");
        assert_ne!(project.subtitle, omp.subtitle, "omp's window lists every session, and this one the project's");
        assert_eq!(project.items.iter().map(|item| (item.label.as_str(), item.id.as_str())).collect::<Vec<_>>(), [("fix the build", "fix the build"), ("two lines of words", "two lines\nof words")]);
        assert_eq!((project.title.as_str(), project.noun, project.placeholder.as_str()), (omp.title.as_str(), omp.noun, omp.placeholder.as_str()));
    }

    #[test]
    fn what_this_thread_sent_and_the_files_do_not_hold_yet_comes_first_and_nothing_is_listed_twice() {
        let found = vec![typed("fix the build", 600), typed("add a flag", 3_600)];
        let own = ["add a flag".to_string(), "  ".to_string(), "export API_TOKEN=abc123".to_string(), "just sent".to_string(), "fix the build".to_string(), "sent after".to_string()];
        let listed = with_own(found.clone(), &own, at(0));
        assert_eq!(listed.iter().map(|prompt| prompt.text.as_str()).collect::<Vec<_>>(), ["sent after", "just sent", "fix the build", "add a flag"], "the newest sent is the first; the two that the files hold stay as they are");
        assert!(listed[..2].iter().all(|prompt| prompt.at == at(0)), "what the files do not hold yet is from now");
        assert_eq!(listed[2..], found[..], "and what they hold is as it was read, with its own times");
        assert_eq!(with_own(found.clone(), &[], at(0)), found, "a Thread that sent nothing adds nothing");
        assert_eq!(with_own(Vec::new(), &["only one".to_string()], at(0)).len(), 1, "and with no file the Thread's own words are all there is");
    }

    #[test]
    fn the_buttons_are_close_and_insert_and_insert_is_last() {
        let p = props_with(&[], at(0), 0);
        assert_eq!(p.actions.iter().map(|action| (action.label.as_str(), action.key, action.primary)).collect::<Vec<_>>(), [("Close", "Esc", false), ("Insert", "\u{21b5}", true)]);
        assert!(p.items.is_empty() && p.action(Do::Pick).is_some());
    }
}
