//! A click carries the version shown, never authority to read another Thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transfer {
    pub owner: String,
    pub project: String,
    pub source: String,
    pub destination: String,
    pub number: u64,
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
            && [&self.source, &self.destination, &self.owner, &self.project, &self.task]
                .iter().all(|id| !id.trim().is_empty())
    }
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
            owner: "a".into(), project: "p".into(), source: "first".into(), destination: "second".into(),
            number: 1, revision: 3, task: "t".into(), round: 1, changed: 5, title: "title".into(), summary: "ok".into(),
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
