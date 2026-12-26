//! Keep the original three portable role identifiers readable.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Template {
    Review,
    Plan,
    Guide,
}

impl Template {
    pub(super) const ALL: [Self; 3] = [Self::Review, Self::Plan, Self::Guide];

    pub(super) fn line(self) -> String {
        format!("cursio:role:v1/{}", match self { Self::Review => "review", Self::Plan => "plan", Self::Guide => "guide" })
    }

    pub(super) fn parse(text: &str) -> Option<Self> {
        if text.len() > 80 {
            return None;
        }
        Self::ALL.into_iter().find(|item| item.line() == text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_reviewed_line_round_trips() {
        for item in Template::ALL {
            let line = item.line();
            assert_eq!(Template::parse(&line), Some(item));
            for extra in [" ", "\n", "\0", "\u{202e}", "\nrun", "/private", "@host", "?access=true"] {
                assert!(Template::parse(&format!("{line}{extra}")).is_none());
                assert!(Template::parse(&format!("{extra}{line}")).is_none());
            }
            assert!(Template::parse(&line.replace("v1", "v2")).is_none());
        }
        assert!(Template::parse(&"a".repeat(100_000)).is_none());
    }
}
