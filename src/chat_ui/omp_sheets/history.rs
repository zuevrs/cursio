//! The prompts that were typed in omp's sessions, as the picker lists them (`/history`, `ctrl+r` in the field of an omp Thread): the rows made
//! of what `sessions::omp_prompts` reads, in the groups of the day, newest first. A row gives back the words of its prompt, which the Thread
//! puts in its field in the place of what was there, and does not send (`build72_omp_windows_2` q2). Nothing here draws or reads a file.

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
    fn the_buttons_are_close_and_insert_and_insert_is_last() {
        let p = props_with(&[], at(0), 0);
        assert_eq!(p.actions.iter().map(|action| (action.label.as_str(), action.key, action.primary)).collect::<Vec<_>>(), [("Close", "Esc", false), ("Insert", "\u{21b5}", true)]);
        assert!(p.items.is_empty() && p.action(Do::Pick).is_some());
    }
}
