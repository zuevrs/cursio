//! The mark of an agent: a colour, and a picture if the user wants one, to tell
//! it by among the tabs and in the rail.
//!
//! Nothing has to be chosen. An agent that was not marked has the colour its
//! kind has (the same one wherever it runs) and its initials; a mark only
//! says what the user wants different. It belongs to the pane, so it stays
//! while the agent in it is started again, and it is kept with the layout.

/// The colours to choose from: the name that is saved, and the colour. Mid
/// tones, which read on glass and on paper.
pub const TINTS: [(&str, u32); 8] = [
    ("coral", 0xE8765A),
    ("amber", 0xE0A030),
    ("lime", 0x8DBB3A),
    ("mint", 0x3FB98A),
    ("sky", 0x3AA7D8),
    ("blue", 0x5B7BEA),
    ("violet", 0x9B70E0),
    ("pink", 0xDE6AA8),
];

/// The pictures to choose from: the name that is saved, and the icon that is
/// drawn (see `assets`).
pub const GLYPHS: [(&str, &str); 15] = [
    ("bot", "cursio/mark-bot.svg"),
    ("sparkles", "cursio/mark-sparkles.svg"),
    ("brain", "cursio/mark-brain.svg"),
    ("cpu", "cursio/mark-cpu.svg"),
    ("zap", "cursio/mark-zap.svg"),
    ("flame", "cursio/mark-flame.svg"),
    ("rocket", "cursio/mark-rocket.svg"),
    ("bug", "cursio/mark-bug.svg"),
    ("branch", "cursio/mark-branch.svg"),
    ("database", "cursio/mark-database.svg"),
    ("shield", "cursio/mark-shield.svg"),
    ("flask", "cursio/mark-flask.svg"),
    ("star", "cursio/mark-star.svg"),
    ("heart", "cursio/mark-heart.svg"),
    ("ghost", "cursio/mark-ghost.svg"),
];

/// What the user chose for a pane. Either part left out is as it would be
/// without a mark: the colour of the kind, the initials.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    /// An index into `TINTS`.
    pub tint: Option<usize>,
    /// An index into `GLYPHS`.
    pub glyph: Option<usize>,
}

impl Mark {
    /// Nothing is chosen.
    pub fn is_empty(self) -> bool {
        self.tint.is_none() && self.glyph.is_none()
    }

    /// What is saved: `coral`, `coral:rocket`, or `:rocket`. A name that is
    /// not known (from a version that has more) is taken as not chosen.
    pub fn parse(text: &str) -> Mark {
        let (tint, glyph) = text.split_once(':').unwrap_or((text, ""));
        Mark {
            tint: TINTS.iter().position(|(name, _)| *name == tint.trim()),
            glyph: GLYPHS.iter().position(|(name, _)| *name == glyph.trim()),
        }
    }

    /// What is saved of it; nothing when it is empty.
    pub fn text(self) -> Option<String> {
        if self.is_empty() {
            return None;
        }
        let tint = self.tint.and_then(|ix| TINTS.get(ix)).map_or("", |(name, _)| *name);
        Some(match self.glyph.and_then(|ix| GLYPHS.get(ix)) {
            Some((glyph, _)) => format!("{tint}:{glyph}"),
            None => tint.to_string(),
        })
    }

    /// The icon, when a picture was chosen.
    pub fn glyph_path(self) -> Option<&'static str> {
        self.glyph.and_then(|ix| GLYPHS.get(ix)).map(|(_, path)| *path)
    }

    /// The colour, as a number, when one was chosen.
    pub fn tint_rgb(self) -> Option<u32> {
        self.tint.and_then(|ix| TINTS.get(ix)).map(|(_, rgb)| *rgb)
    }

    pub fn with_tint(self, tint: Option<usize>) -> Mark {
        Mark { tint, ..self }
    }

    pub fn with_glyph(self, glyph: Option<usize>) -> Mark {
        Mark { glyph, ..self }
    }

    /// In words, for the places that are read as text.
    pub fn words(self) -> String {
        let tint = self.tint.and_then(|ix| TINTS.get(ix)).map(|(name, _)| *name);
        let glyph = self.glyph.and_then(|ix| GLYPHS.get(ix)).map(|(name, _)| *name);
        match (tint, glyph) {
            (Some(tint), Some(glyph)) => format!("{tint} {glyph}"),
            (Some(one), None) | (None, Some(one)) => one.to_string(),
            (None, None) => "none".to_string(),
        }
    }
}

/// The colour a kind of agent has when the user chose none, as a number: the
/// well known ones each have their own, and the rest are spread by name.
pub fn auto_rgb(kind: &str) -> u32 {
    TINTS[auto_tint(kind)].1
}

/// The index of that colour.
pub fn auto_tint(kind: &str) -> usize {
    let name = kind.trim().to_lowercase();
    known(&name).unwrap_or_else(|| {
        // FNV-1a, so that the same name is the same colour on every run.
        let mut hash: u32 = 0x811c_9dc5;
        for byte in name.bytes() {
            hash ^= u32::from(byte);
            hash = hash.wrapping_mul(0x0100_0193);
        }
        hash as usize % TINTS.len()
    })
}

/// The colour of an agent that people run a lot: its own, so that the ones
/// that run side by side are told apart. Long names are found in what is
/// written around them (`claude code`), the short ones only as words of
/// their own: `omp` is in `composer`.
fn known(name: &str) -> Option<usize> {
    const LONG: [(&str, usize); 6] = [("claude", 0), ("opencode", 1), ("aider", 2), ("codex", 3), ("deepseek", 4), ("gemini", 5)];
    const SHORT: [(&str, usize); 3] = [("omp", 6), ("pi", 7), ("dsh", 4)];
    LONG.iter()
        .find(|(word, _)| name.contains(word))
        .or_else(|| SHORT.iter().find(|(short, _)| name.split(|ch: char| !ch.is_alphanumeric()).any(|word| word == *short)))
        .map(|(_, tint)| *tint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_is_saved_by_names_and_read_back() {
        let both = Mark { tint: Some(0), glyph: Some(6) };
        assert_eq!(both.text().as_deref(), Some("coral:rocket"));
        assert_eq!(Mark::parse("coral:rocket"), both);
        let colour = Mark { tint: Some(4), glyph: None };
        assert_eq!(colour.text().as_deref(), Some("sky"));
        assert_eq!(Mark::parse("sky"), colour);
        let picture = Mark { tint: None, glyph: Some(1) };
        assert_eq!(picture.text().as_deref(), Some(":sparkles"));
        assert_eq!(Mark::parse(":sparkles"), picture);
        assert_eq!(Mark::default().text(), None);
    }

    #[test]
    fn what_is_not_known_is_not_chosen() {
        // A name from a version that has more colours, or a file that was edited.
        assert_eq!(Mark::parse("chartreuse:rocket"), Mark { tint: None, glyph: Some(6) });
        assert_eq!(Mark::parse("coral:unicorn"), Mark { tint: Some(0), glyph: None });
        assert!(Mark::parse("").is_empty());
        assert!(Mark::parse(":").is_empty());
        assert!(Mark::parse("nonsense:more:nonsense").is_empty());
    }

    #[test]
    fn a_part_is_changed_without_the_other() {
        let mark = Mark::default().with_tint(Some(2));
        assert_eq!(mark.with_glyph(Some(3)), Mark { tint: Some(2), glyph: Some(3) });
        assert_eq!(mark.with_glyph(Some(3)).with_tint(None), Mark { tint: None, glyph: Some(3) });
        assert!(mark.with_tint(None).is_empty());
    }

    #[test]
    fn the_names_are_what_is_saved_so_none_is_given_twice() {
        for (ix, (name, _)) in TINTS.iter().enumerate() {
            assert_eq!(TINTS.iter().position(|(other, _)| other == name), Some(ix), "{name}");
        }
        for (ix, (name, _)) in GLYPHS.iter().enumerate() {
            assert_eq!(GLYPHS.iter().position(|(other, _)| other == name), Some(ix), "{name}");
        }
    }

    #[test]
    fn a_kind_of_agent_has_the_same_colour_every_time_and_the_well_known_differ() {
        assert_eq!(auto_tint("Claude Code"), auto_tint("claude code"));
        assert_eq!(auto_tint("Some Unknown Agent"), auto_tint("Some Unknown Agent"));
        let kinds = ["Claude Code", "Codex", "Gemini CLI", "OpenCode", "omp", "DeepSeek", "pi"];
        let mut seen: Vec<usize> = kinds.iter().map(|kind| auto_tint(kind)).collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), kinds.len(), "the agents people run side by side are told apart");
        assert_eq!(known("omp"), Some(6));
        assert_eq!(known("pi"), Some(7));
        assert_eq!(known("oh my pi"), Some(7), "a short name is found as a word");
        assert_eq!(known("composer"), None, "and not in the middle of one");
        assert_eq!(known("pipeline"), None);
        assert_eq!(known("claude code"), Some(0));
        assert!(auto_tint("whatever") < TINTS.len());
        assert!(auto_tint("") < TINTS.len());
    }
}
