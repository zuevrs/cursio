//! A single canonical clipboard line. Adding a local example cannot extend this protocol.
//! The displayed line is the entire payload. No decoding, interpolation or free text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Template {
    Review,
    Plan,
    Guide,
}

impl Template {
    pub(super) const ALL: [Self; 3] = [Self::Review, Self::Plan, Self::Guide];

    pub(super) fn role(self) -> &'static str {
        match self {
            Self::Review => "Review changes for bugs and missing tests",
            Self::Plan => "Plan a change in small steps",
            Self::Guide => "Write a guide for new contributors",
        }
    }

    pub(super) fn line(self) -> String {
        format!("Cursio v1 | {}", self.role())
    }

    pub(super) fn of(role: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|item| item.role() == role)
    }

    pub(super) fn parse(text: &str) -> Option<Self> {
        if text.len() > 80 {
            return None;
        }
        Self::of(text.strip_prefix("Cursio v1 | ")?)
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
                assert!(Template::of(&format!("{}{extra}", item.role())).is_none());
            }
            assert!(Template::parse(item.role()).is_none());
            assert!(Template::parse(&line.replace("v1", "v2")).is_none());
        }
        assert!(Template::parse(&"a".repeat(100_000)).is_none());
    }
}
