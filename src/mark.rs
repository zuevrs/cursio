//! The mark of an agent: a colour, and a picture if the user wants one, to tell
//! it by among the tabs and in the rail.
//!
//! Nothing has to be chosen. An agent that was not marked has the colour its
//! kind has (the same one wherever it runs) and its initials; a mark only
//! says what the user wants different. It belongs to the pane, so it stays
//! while the agent in it is started again, and it is kept with the layout.

use crate::config::AgentIcons;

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

/// How a mark is drawn, given what the config asks of the agent icons and whether a person chose something for the pane (a colour
/// or a picture): what was chosen is a filled disc whichever way they are set, as it was chosen to be seen; what was not is drawn
/// as the config says.
pub fn drawn(icons: AgentIcons, chosen: bool) -> AgentIcons {
    if chosen { AgentIcons::Colour } else { icons }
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

/// The logo a program is told by when no picture was chosen for it: of the
/// agents that are known by it. A long name is found in what is written round
/// it (`claude-code`, `ClaudeCode`), a short one only as a word of its own, as
/// with the colours. pi and omp have the marks of their own projects, and oh-my-pi
/// is omp, spelled out.
pub fn auto_logo(kind: &str) -> Option<&'static str> {
    const INSIDE: [(&str, &str); 9] = [
        ("claude", "cursio/logo-claude.svg"),
        ("codex", "cursio/logo-codex.svg"),
        ("gemini", "cursio/logo-gemini.svg"),
        ("opencode", "cursio/logo-opencode.svg"),
        ("openhands", "cursio/logo-openhands.svg"),
        ("deepseek", "cursio/logo-deepseek.svg"),
        ("copilot", "cursio/logo-copilot.svg"),
        ("cursor", "cursio/logo-cursor.svg"),
        ("mistral", "cursio/logo-mistral.svg"),
    ];
    const WORD: [(&str, &str); 13] = [
        ("grok", "cursio/logo-grok.svg"),
        ("qwen", "cursio/logo-qwen.svg"),
        ("kimi", "cursio/logo-kimi.svg"),
        ("goose", "cursio/logo-goose.svg"),
        ("cline", "cursio/logo-cline.svg"),
        ("devin", "cursio/logo-devin.svg"),
        ("junie", "cursio/logo-junie.svg"),
        ("trae", "cursio/logo-trae.svg"),
        ("amp", "cursio/logo-amp.svg"),
        ("vibe", "cursio/logo-mistral.svg"),
        ("dsh", "cursio/logo-deepseek.svg"),
        ("pi", "cursio/logo-pi.svg"),
        ("omp", "cursio/logo-omp.svg"),
    ];
    let name = kind.trim().to_lowercase();
    if spelled_out_omp(&name) {
        return Some("cursio/logo-omp.svg");
    }
    INSIDE
        .iter()
        .find(|(word, _)| name.contains(word))
        .or_else(|| WORD.iter().find(|(short, _)| name.split(|ch: char| !ch.is_alphanumeric()).any(|word| word == *short)))
        .map(|(_, path)| *path)
}

/// Whether a name is oh-my-pi spelled out (`oh my pi`, `oh-my-pi`, `OhMyPi`): that is omp, and not pi, whose name it ends in.
fn spelled_out_omp(name: &str) -> bool {
    name.chars().filter(|ch| ch.is_alphanumeric()).collect::<String>().contains("ohmypi")
}

/// The colour of an agent that people run a lot: its own, so that the ones
/// that run side by side are told apart. Long names are found in what is
/// written around them (`claude code`), the short ones only as words of
/// their own: `omp` is in `composer`.
fn known(name: &str) -> Option<usize> {
    if spelled_out_omp(name) {
        return Some(6);
    }
    const LONG: [(&str, usize); 6] = [("claude", 0), ("opencode", 1), ("aider", 2), ("codex", 3), ("deepseek", 4), ("gemini", 5)];
    const SHORT: [(&str, usize); 3] = [("omp", 6), ("pi", 7), ("dsh", 4)];
    LONG.iter()
        .find(|(word, _)| name.contains(word))
        .or_else(|| SHORT.iter().find(|(short, _)| name.split(|ch: char| !ch.is_alphanumeric()).any(|word| word == *short)))
        .map(|(_, tint)| *tint)
}

/// How an agent stands, as the one mark its tile carries. What has nothing to say has no mark (an agent that is idle, or that
/// finished and was seen): a mark that is always there tells nothing. The order is the order of what a person should look at
/// first: what asks, what failed, what finished while they were away, what carries on; it is `activity::Stand`'s, which a test holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    /// It asks the user for something (or a shell rang for them): what can be acted on now, in the colour of waiting.
    Needs,
    /// It stopped with an error nobody has seen yet.
    Failed,
    /// It finished while the user was elsewhere and has not been looked at: a dot like the others, in the colour of done,
    /// which is the quiet one (nothing is asked of the user but to read what it did).
    Unseen,
    /// It is at work: a third of a ring that turns.
    Working,
}

impl Status {
    /// The mark of a pane that looks as `look` says, when its finish (or its bell) has not been seen yet if `unseen`.
    pub fn of(look: crate::rail::Look, unseen: bool) -> Option<Status> {
        use crate::activity::Stand;
        // An agent that has said nothing has no mark, whether or not its pane rang.
        let state = look.state()?;
        match Stand::of(Some(state), unseen) {
            Stand::NeedsYou => Some(Status::Needs),
            Stand::Failed => Some(Status::Failed),
            Stand::Unread => Some(Status::Unseen),
            Stand::Running => Some(Status::Working),
            Stand::Draft | Stand::Done => None,
        }
    }

    /// What a tab (or a row) with several panes carries: the mark of the pane that most wants a look.
    pub fn most_pressing(marks: impl IntoIterator<Item = Option<Status>>) -> Option<Status> {
        marks.into_iter().flatten().min()
    }

    /// The colour of its dot.
    pub fn colour(self, theme: crate::theme::Theme) -> gpui_kit::Hsla {
        match self {
            Status::Needs => theme.waiting,
            Status::Failed => theme.danger,
            Status::Unseen => theme.done,
            Status::Working => theme.accent,
        }
    }
}

/// The tile of an agent or a shell, the one component of it in the tabs, the rows, the rail and the cards: a rounded square (6 points
/// of corner up to 24 across, 10 above) of the agent's colour with its plain glyph on it, no line round it, and how it stands as one
/// mark at its corner: a dot, or while it is at work a third of a ring that turns (`id` tells that one from the others).
pub fn tile(
    size: f32,
    tint: impl Into<crate::widgets::Tint>,
    face: crate::widgets::Face,
    status: Option<Status>,
    theme: crate::theme::Theme,
    id: impl Into<gpui_kit::ElementId>,
) -> gpui_kit::Div {
    let id = id.into();
    tile_with(size, tint, face, status, theme, move || crate::widgets::spinner(12.0, theme.accent, id))
}

/// The same where the ring that turns is drawn by the caller: the rail turns its own a step at a time, because a ring that asked its
/// window for every frame would cost the app more than all the rest of it.
pub fn tile_with(
    size: f32,
    tint: impl Into<crate::widgets::Tint>,
    face: crate::widgets::Face,
    status: Option<Status>,
    theme: crate::theme::Theme,
    working: impl FnOnce() -> gpui_kit::AnyElement,
) -> gpui_kit::Div {
    use gpui_kit::{ParentElement, Styled, div};
    let radius = if size <= 24.0 { crate::design::R_SMALL } else { crate::design::R_CONTROL };
    let dot = status.filter(|status| *status != Status::Working).map(|status| status.colour(theme));
    let tile = crate::widgets::brand_tile(size, radius, tint, face, dot, theme);
    match status {
        Some(Status::Working) => tile.child(div().absolute().top(crate::scale::px(-5.0)).right(crate::scale::px(-5.0)).child(working())),
        _ => tile,
    }
}

/// The same mark with no tile under it, for what stands for several tiles or for none (the chip of folded tabs, a line of words): a
/// dot, or the ring that turns.
pub fn alone(status: Status, theme: crate::theme::Theme, id: impl Into<gpui_kit::ElementId>) -> gpui_kit::AnyElement {
    use gpui_kit::IntoElement;
    match status {
        Status::Working => crate::widgets::spinner(12.0, theme.accent, id),
        other => crate::widgets::dot(other.colour(theme), 7.0).into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_has_one_mark_and_idle_or_seen_work_has_none() {
        use crate::rail::Look;
        assert_eq!(Status::of(Look::Waiting, false), Some(Status::Needs));
        assert_eq!(Status::of(Look::Error, false), Some(Status::Failed));
        assert_eq!(Status::of(Look::Working, false), Some(Status::Working));
        // What finished is told only until it has been looked at, and what is idle is never told.
        assert_eq!(Status::of(Look::Done, true), Some(Status::Unseen));
        assert_eq!(Status::of(Look::Done, false), None);
        assert_eq!(Status::of(Look::Idle, true), None);
        assert_eq!(Status::of(Look::Idle, false), None);
    }

    #[test]
    fn the_marks_are_in_the_order_of_the_one_order_of_agents() {
        use crate::activity::Stand;
        use crate::rail::Look;
        // Whatever the look and whether it was seen, the mark that is more pressing is the one whose stand is (`activity::Stand`).
        let all = [Look::Working, Look::Waiting, Look::Done, Look::Error, Look::Idle];
        for (a, b) in all.iter().flat_map(|a| all.iter().map(move |b| (*a, *b))) {
            for (seen_a, seen_b) in [(true, true), (true, false), (false, true), (false, false)] {
                let (mark_a, mark_b) = (Status::of(a, seen_a), Status::of(b, seen_b));
                let (stand_a, stand_b) = (Stand::of(a.state(), seen_a), Stand::of(b.state(), seen_b));
                if let (Some(mark_a), Some(mark_b)) = (mark_a, mark_b) {
                    assert_eq!(mark_a.cmp(&mark_b), stand_a.cmp(&stand_b), "{a:?}/{seen_a} against {b:?}/{seen_b}");
                }
            }
        }
        // And the order the lists of the rail go by is the same function.
        for look in all {
            assert_eq!(look.urgency(), crate::activity::rank(look.state(), look == Look::Done), "{look:?}");
        }
    }

    #[test]
    fn a_tab_with_several_panes_carries_the_mark_of_the_one_that_most_wants_a_look() {
        let at_work = Some(Status::Working);
        let asking = Some(Status::Needs);
        assert_eq!(Status::most_pressing([at_work, None, asking]), asking);
        assert_eq!(Status::most_pressing([at_work, Some(Status::Unseen)]), Some(Status::Unseen));
        assert_eq!(Status::most_pressing([Some(Status::Unseen), Some(Status::Failed)]), Some(Status::Failed));
        assert_eq!(Status::most_pressing([None, None]), None);
        assert_eq!(Status::most_pressing([]), None);
    }

    #[test]
    fn what_a_person_chose_is_a_filled_disc_and_what_nobody_chose_is_drawn_as_the_config_says() {
        for icons in [AgentIcons::Plain, AgentIcons::Brand, AgentIcons::Colour] {
            assert_eq!(drawn(icons, true), AgentIcons::Colour, "{icons:?}: chosen is always the disc");
            assert_eq!(drawn(icons, false), icons);
        }
        // A colour, a picture, or both is a choice; nothing is not.
        assert!(Mark::default().is_empty());
        assert!(!Mark::default().with_tint(Some(1)).is_empty());
        assert!(!Mark::default().with_glyph(Some(1)).is_empty());
    }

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
    fn a_well_known_agent_has_its_logo_and_a_short_name_is_found_as_a_word_only() {
        assert_eq!(auto_logo("Claude Code"), Some("cursio/logo-claude.svg"));
        assert_eq!(auto_logo("claude-code"), Some("cursio/logo-claude.svg"));
        assert_eq!(auto_logo("Cursor Agent"), Some("cursio/logo-cursor.svg"));
        assert_eq!(auto_logo("Grok"), Some("cursio/logo-grok.svg"));
        assert_eq!(auto_logo("GitHub Copilot"), Some("cursio/logo-copilot.svg"));
        assert_eq!(auto_logo("OpenCode"), Some("cursio/logo-opencode.svg"));
        assert_eq!(auto_logo("OpenHands"), Some("cursio/logo-openhands.svg"));
        assert_eq!(auto_logo("dsh"), Some("cursio/logo-deepseek.svg"));
        // pi and omp each have their own mark; a name that has them inside is not them, and oh-my-pi is omp.
        assert_eq!(auto_logo("pi"), Some("cursio/logo-pi.svg"));
        assert_eq!(auto_logo("omp"), Some("cursio/logo-omp.svg"));
        for spelled in ["oh my pi", "oh-my-pi", "Oh My Pi", "OhMyPi", "oh_my_pi"] {
            assert_eq!(auto_logo(spelled), Some("cursio/logo-omp.svg"), "{spelled}");
        }
        assert_eq!(auto_logo("composer"), None);
        assert_eq!(auto_logo("pipeline"), None);
        assert_eq!(auto_logo("Example"), None);
        // What nobody knows has none, and shows its letters.
        assert_eq!(auto_logo("Aider"), None);
        assert_eq!(auto_logo(""), None);
    }

    #[test]
    fn every_logo_that_is_named_is_in_the_assets() {
        use gpui_kit::AssetSource;
        for name in [
            "Claude Code", "Codex", "Gemini CLI", "OpenCode", "OpenHands", "DeepSeek", "GitHub Copilot", "Cursor Agent",
            "Mistral Vibe", "Grok", "Qwen Code", "Kimi CLI", "Goose", "Cline", "Devin", "Junie", "Trae Agent", "Amp", "dsh",
            "pi", "omp",
        ] {
            let path = auto_logo(name).unwrap_or_else(|| panic!("{name} has no logo"));
            let svg = crate::assets::Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not in the assets"));
            assert!(svg.starts_with(b"<svg"), "{path}");
        }
    }

    #[test]
    fn pi_and_omp_have_the_marks_of_their_own_projects_each_in_one_colour_and_unlike_each_other() {
        use gpui_kit::AssetSource;
        let load = |name: &str| {
            let path = auto_logo(name).unwrap_or_else(|| panic!("{name} has no logo"));
            String::from_utf8(crate::assets::Assets.load(path).unwrap().unwrap().into_owned()).unwrap()
        };
        let (pi, omp) = (load("pi"), load("omp"));
        assert_ne!(auto_logo("pi"), auto_logo("omp"));
        assert_ne!(pi, omp, "two marks, not one drawn twice");
        // pi is three blocks (the paths of its press kit's badge) and omp one path (the site's icon).
        assert_eq!(pi.matches("<path").count(), 3, "{pi}");
        assert_eq!(omp.matches("<path").count(), 1, "{omp}");
        assert!(pi.contains("M420 280H280V140H0V0H420V280Z") && omp.contains("M14 16h36v8H40v32h-8V24h-6v22h-8V24h-4z"));
        for (name, svg) in [("pi", &pi), ("omp", &omp)] {
            // One colour, the one the icon is drawn in: no fill, stroke or gradient of its own.
            assert!(svg.contains("fill=\"currentColor\""), "{name}");
            assert!(!svg.contains('#') && !svg.contains("gradient") && !svg.contains("stroke"), "{name}: {svg}");
            // And not the hand-drawn pi letter that stood in for both.
            assert!(!svg.contains("<line"), "{name}");
        }
    }

    #[test]
    fn every_agent_that_keeps_sessions_has_its_logo_and_a_colour_of_its_own_by_the_name_a_chat_says() {
        use crate::sessions::Product;
        let all = [Product::Claude, Product::Codex, Product::Omp, Product::Pi];
        let mut seen: Vec<usize> = all.iter().map(|product| auto_tint(product.name())).collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), all.len(), "told apart in the rail");
        // A chat calls itself by the name it is started with (`cursio acp --name "pi"`), which is the name that the
        // list of earlier sessions says.
        for product in all {
            assert!(auto_logo(product.name()).is_some(), "{}", product.name());
        }
        assert_eq!((auto_tint("pi"), auto_tint("omp")), (7, 6));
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
        assert_eq!(known("pi coding agent"), Some(7), "a short name is found as a word");
        assert_eq!(known("oh my pi"), Some(6), "oh-my-pi is omp, spelled out, and not pi");
        assert_eq!(known("composer"), None, "and not in the middle of one");
        assert_eq!(known("pipeline"), None);
        assert_eq!(known("claude code"), Some(0));
        assert!(auto_tint("whatever") < TINTS.len());
        assert!(auto_tint("") < TINTS.len());
    }
}
