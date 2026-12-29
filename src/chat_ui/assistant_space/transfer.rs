//! A click carries the version shown, never authority to read another Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transfer {
    pub owner: String,
    pub project: String,
    pub source_project: String,
    pub origin: String,
    pub target: String,
    pub source: String,
    pub destination: String,
    pub number: u64,
    pub target_number: u64,
    pub revision: u64,
    pub task: String,
    pub round: u32,
    pub changed: u64,
    pub title: String,
    pub summary: String,
}

impl Transfer {
    pub(crate) fn draft(&self, source: &str, result: &str) -> String {
        format!("{source} · {}\n{result} · {}", self.title, self.summary)
    }

    pub(crate) fn accepts(&self, current: Option<&Self>, in_history: bool, editing: bool) -> bool {
        in_history && !editing && current == Some(self) && self.source != self.destination
            && [&self.source, &self.destination, &self.owner, &self.project, &self.source_project, &self.task]
                .iter().all(|id| !id.trim().is_empty())
    }
}

/// The selection lives only in this History visit. Keep the version inspected,
/// not a moving index into search results or an authority to open a Project.
#[derive(Default)]
pub(super) struct Selection {
    pub(super) changed: bool,
    pub(super) other_projects: bool,
    pub(super) chosen: Vec<Transfer>,
}

impl Selection {
    pub(super) fn confirms(&self, rows: &[Transfer]) -> bool {
        !self.changed && !rows.is_empty() && self.chosen == rows
            && rows.iter().all(|row| self.other_projects || row.source_project == row.project)
    }

    pub(super) fn toggle(&mut self, row: &Transfer) {
        if let Some(at) = self.chosen.iter().position(|old| old.task == row.task) {
            self.chosen.remove(at);
        } else if self.other_projects || row.source_project == row.project {
            self.chosen.push(row.clone());
        }
    }

    pub(super) fn restrict(&mut self) {
        self.other_projects = false;
        self.chosen.retain(|row| row.source_project == row.project);
    }

    pub(super) fn reconcile(&mut self, current: &std::collections::HashMap<String, Transfer>) -> bool {
        let before = self.chosen.len();
        self.chosen.retain(|row| current.get(&row.task) == Some(row));
        before != self.chosen.len()
    }
}

/// Validate the entire selection against one read before touching the composer.
impl Transfer {
    pub(crate) fn authorize(rows: &[Transfer], history: bool, editing: bool, mut resolve: impl FnMut(&Transfer) -> Option<Transfer>) -> bool {
        let Some(first) = rows.first() else { return false };
        let mut seen = std::collections::HashSet::new();
        rows.iter().all(|row| {
            row.owner == first.owner && row.project == first.project && row.destination == first.destination
                && row.revision == first.revision && seen.insert(&row.task)
                && row.accepts(resolve(row).as_ref(), history, editing)
        })
    }
}

/// A restored draft is the receipt. Removing a block deliberately makes it
/// available again. Never interpret a partial title or a substring as a receipt.
pub(super) fn missing<'a>(draft: &str, blocks: impl IntoIterator<Item = &'a str>) -> String {
    let mut existing = std::collections::HashSet::new();
    let mut lines = draft.lines().peekable();
    while let Some(line) = lines.next() {
        if let Some(next) = lines.peek() {
            existing.insert((line, *next));
        }
    }
    blocks.into_iter().filter(|block| block.split_once('\n').is_some_and(|pair| existing.insert(pair))).collect::<Vec<_>>().join("\n\n")
}

/// Use only the first nonempty line of the saved result. Never look through a
/// rejected line for something else (such as the body of a command transcript).
pub(crate) fn excerpt(text: &str, limit: usize, head: fn(&str, usize) -> &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let lower = line.to_ascii_lowercase();
    if line.chars().any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        || ["$ ", "> ", "% ", "# ", "diff ", "tool:", "stdout:", "stderr:", "tool_call", "command:", "output:"].iter().any(|prefix| lower.starts_with(*prefix))
        || lower.strip_prefix("exit").is_some_and(|tail| tail.starts_with(char::is_whitespace) && tail.trim_start().starts_with("code"))
        || line.contains(['`', '{', '}', '[', ']', '/', '\\'])
        || line.split_whitespace().any(|word| word.starts_with('.') && word.len() > 1)
    {
        return None;
    }
    let short = head(line, limit).trim_end();
    (!short.is_empty()).then(|| if short == line { short.to_owned() } else { format!("{short}…") })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved() -> Transfer {
        Transfer {
            source_project: "p".into(), origin: "North".into(), target: "South".into(),
            owner: "a".into(), project: "p".into(), source: "first".into(), destination: "second".into(),
            target_number: 2, number: 1, revision: 3, task: "t".into(), round: 1, changed: 5, title: "title".into(), summary: "ok".into(),
        }
    }

    #[test]
    fn only_the_painted_result_in_the_current_thread_can_be_added() {
        let row = saved();
        for other in [
            Transfer { owner: "b".into(), ..saved() },
            Transfer { project: "q".into(), ..saved() },
            Transfer { destination: "third".into(), ..saved() },
            Transfer { source: "other".into(), ..saved() },
            Transfer { round: 2, ..saved() },
            Transfer { summary: "changed".into(), ..saved() },
            Transfer { revision: 4, ..saved() },
        ] {
            assert!(!row.accepts(Some(&other), true, false));
        }
        let same = Transfer { destination: row.source.clone(), ..saved() };
        assert!(!same.accepts(Some(&same), true, false));
        assert!(!row.accepts(None, true, false));
        assert!(!row.accepts(Some(&row), false, false));
        assert!(!row.accepts(Some(&row), true, true));
        assert!(row.accepts(Some(&saved()), true, false));
    }

    #[test]
    fn narrowing_access_discards_foreign_picks_and_rechecking_drops_removed_work() {
        let local = saved();
        let other = Transfer { task: "different".into(), source_project: "elsewhere".into(), ..saved() };
        let mut pick = Selection::default();
        pick.toggle(&other);
        assert!(pick.chosen.is_empty());
        pick.toggle(&local);
        pick.other_projects = true;
        pick.toggle(&other);
        let painted = pick.chosen.clone();
        assert!(pick.confirms(&painted));
        pick.restrict();
        assert!(!pick.confirms(&painted));
        assert!(pick.confirms(std::slice::from_ref(&local)));
        pick.toggle(&local);
        assert!(pick.chosen.is_empty());
        pick.toggle(&local);
        assert!(pick.reconcile(&Default::default()));
        assert!(pick.chosen.is_empty());
        let newer = Transfer { changed: local.changed + 1, ..saved() };
        pick.toggle(&local);
        assert!(pick.reconcile(&[(local.task.clone(), newer.clone())].into()));
        pick.toggle(&newer);
        assert!(pick.confirms(&[newer]));
    }

    #[test]
    fn a_failed_lookup_or_a_mixed_destination_rejects_the_whole_draft() {
        let local = saved();
        let other = Transfer { task: "review".into(), source_project: "alternate".into(), ..saved() };
        let selected = vec![other.clone(), local.clone()];
        let fresh = |row: &Transfer| Some(row.clone());
        assert!(!Transfer::authorize(&[], true, false, fresh));
        assert!(!Transfer::authorize(&selected, true, false, |row| (row == &other).then(|| row.clone())));
        assert!(!Transfer::authorize(&selected, true, false, |row| Some(Transfer { revision: 99, ..row.clone() })));
        for stale in [
            local.clone(),
            Transfer { owner: "foreign".into(), ..other.clone() },
            Transfer { project: "elsewhere".into(), ..other.clone() },
            Transfer { destination: "switched".into(), ..other.clone() },
        ] {
            assert!(!Transfer::authorize(&[local.clone(), stale], true, false, fresh));
        }
        assert!(Transfer::authorize(&selected, true, false, fresh));
    }

    #[test]
    fn retry_after_restoring_a_draft_keeps_each_intact_block_once() {
        let a = saved().draft("north", "answer");
        let b = Transfer { task: "u".into(), summary: "reviewed".into(), ..saved() }.draft("west", "answer");
        let blocks = [a.as_str(), b.as_str()];
        assert_eq!(missing("", blocks), [a.clone(), b.clone()].join("\n\n"));
        assert_eq!(missing(&format!("notes\n\n{a}\n"), blocks), b);
        assert_eq!(missing(&format!("{a}\n\n{b}"), blocks), "");
        assert_eq!(missing(&format!("{a} extra"), [&*a, &*a]), a);
    }

    #[test]
    fn the_draft_contains_no_storage_keys() {
        let row = saved();
        let words = row.draft("origin", "outcome");
        assert!(words.contains("origin") && words.contains(&row.title) && words.contains(&row.summary));
        assert!(!words.contains(&row.source) && !words.contains(&row.destination));
    }

    #[test]
    fn a_result_does_not_expand_into_the_transcript() {
        let short = |text| excerpt(text, 4, |s, n| s.get(..n).unwrap_or(s));
        assert_eq!(short("\nDone\n$ log"), Some("Done".into()));
        assert_eq!(short("abcde"), Some("abcd…".into()));
        for unsafe_line in ["", "EXIT   CODE 0", "$ ls\nok", "Read .env", "src/.hidden", "{}", "a\u{202e}b", "```"] {
            assert!(short(unsafe_line).is_none());
        }
    }
}
