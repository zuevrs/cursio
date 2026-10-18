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
        (crate::vendors::claude::SPEC.key, crate::vendors::claude::SPEC.logo),
        (crate::vendors::codex::SPEC.key, crate::vendors::codex::SPEC.logo),
        (crate::vendors::gemini::SPEC.key, crate::vendors::gemini::SPEC.logo),
        (crate::vendors::opencode::SPEC.key, crate::vendors::opencode::SPEC.logo),
        ("openhands", "cursio/logo-openhands.svg"),
        ("deepseek", crate::vendors::dsh::SPEC.logo),
        ("copilot", "cursio/logo-copilot.svg"),
        (crate::vendors::cursor::SPEC.key, crate::vendors::cursor::SPEC.logo),
        ("mistral", "cursio/logo-mistral.svg"),
    ];
    const WORD: [(&str, &str); 13] = [
        (crate::vendors::grok::SPEC.key, crate::vendors::grok::SPEC.logo),
        ("qwen", "cursio/logo-qwen.svg"),
        ("kimi", "cursio/logo-kimi.svg"),
        ("goose", "cursio/logo-goose.svg"),
        ("cline", "cursio/logo-cline.svg"),
        ("devin", "cursio/logo-devin.svg"),
        ("junie", "cursio/logo-junie.svg"),
        ("trae", "cursio/logo-trae.svg"),
        ("amp", "cursio/logo-amp.svg"),
        ("vibe", "cursio/logo-mistral.svg"),
        (crate::vendors::dsh::SPEC.key, crate::vendors::dsh::SPEC.logo),
        (crate::vendors::pi::SPEC.key, crate::vendors::pi::SPEC.logo),
        (crate::vendors::omp::SPEC.key, crate::vendors::omp::SPEC.logo),
    ];
    if let Some(vendor) = crate::vendors::by_key(kind).or_else(|| crate::vendors::by_binary(kind)) {
        return Some(vendor.spec().logo);
    }
    let name = kind.trim().to_lowercase();
    if spelled_out_omp(&name) {
        return Some(crate::vendors::omp::SPEC.logo);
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
            Status::Working => theme.working(),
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
    tile_with(size, tint, face, status, theme, move || crate::widgets::dot_grid(12.0, theme.working(), id))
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
        Status::Working => crate::widgets::spinner(12.0, theme.working(), id),
        other => crate::widgets::dot(other.colour(theme), 7.0).into_any_element(),
    }
}

/// What a program that is no agent is told by in the head of its pane. A small table, not a guess: a shell, and every name that is
/// not in it, is the prompt that the tab draws for a shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    /// `>_`: a shell, or a program nobody here knows.
    Prompt,
    /// A hexagon: Node, and what runs on it.
    Node,
    /// A page of code: an editor of the terminal.
    Editor,
    /// A branch: git, and the screens that are made for it.
    Git,
}

impl Glyph {
    /// The picture that is drawn (see `assets`).
    pub fn path(self) -> &'static str {
        match self {
            Glyph::Prompt => crate::assets::PROMPT,
            Glyph::Node => crate::assets::HEXAGON,
            Glyph::Editor => crate::assets::FILE_CODE,
            Glyph::Git => crate::assets::GIT_BRANCH,
        }
    }
}

/// The picture of the program in the foreground of a pane (`Terminal.process`, the name a person typed it by: a program that runs a
/// script is called by the script, so a `.js` file is Node's). Nothing in front, a shell and an unknown name are the prompt.
pub fn program_glyph(process: Option<&str>) -> Glyph {
    let Some(name) = process else {
        return Glyph::Prompt;
    };
    let name = name.trim().trim_start_matches('-');
    let name = name.rsplit('/').next().unwrap_or(name).to_ascii_lowercase();
    match name.as_str() {
        "node" | "nodejs" | "npm" | "npx" | "pnpm" | "yarn" | "bun" | "deno" | "tsx" | "ts-node" => Glyph::Node,
        "vim" | "nvim" | "vi" | "view" | "vimdiff" | "nano" | "emacs" | "hx" | "helix" | "micro" | "kak" => Glyph::Editor,
        "git" | "lazygit" | "tig" | "gitui" => Glyph::Git,
        script if [".js", ".mjs", ".cjs", ".ts"].iter().any(|ending| script.ends_with(ending)) => Glyph::Node,
        _ => Glyph::Prompt,
    }
}

/// What the head of a pane draws as its tile: the colour, the picture, and how the pane stands as the one mark at its corner.
pub struct HeadTile {
    pub tint: crate::widgets::Tint,
    pub face: crate::widgets::Face,
    pub status: Option<Status>,
}

/// The tile of a pane's head. It is the tab's tile (`Workspace::badges`): an agent, or a pane that a person marked, keeps the one
/// it has whatever program is in front just now, since the mark belongs to the pane. A pane that has neither is told by its
/// program (`program_glyph`), on the grey of a shell or the colour that was chosen for it. How it stands is the tab's mark as well.
pub fn head_tile(badge: Option<&crate::workspace::Badge>, process: Option<&str>) -> HeadTile {
    use crate::widgets::{Face, Tint};
    let plain = |face: &Face| matches!(face, Face::Glyph(path) if *path == crate::assets::PROMPT);
    match badge {
        Some(badge) if !plain(&badge.face) => {
            HeadTile { tint: badge.tint, face: badge.face.clone(), status: Status::of(badge.look, badge.unseen) }
        }
        Some(badge) => HeadTile {
            tint: badge.tint,
            face: Face::Glyph(program_glyph(process).path()),
            status: Status::of(badge.look, badge.unseen),
        },
        None => HeadTile {
            tint: Tint { rgb: crate::workspace::SHELL_GREY, chosen: false },
            face: Face::Glyph(program_glyph(process).path()),
            status: None,
        },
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

    #[test]
    fn a_program_is_told_by_the_picture_of_its_kind_and_a_shell_or_a_stranger_by_the_prompt() {
        // Nothing in front, the shells (a login shell has a dash before its name) and what the table does not have: `>_`.
        for name in [None, Some("zsh"), Some("-zsh"), Some("bash"), Some("fish"), Some("make"), Some("cargo"), Some(""), Some("claude")] {
            assert_eq!(program_glyph(name), Glyph::Prompt, "{name:?}");
        }
        for name in ["node", "nodejs", "npm", "npx", "pnpm", "yarn", "bun", "deno", "tsx"] {
            assert_eq!(program_glyph(Some(name)), Glyph::Node, "{name}");
        }
        for name in ["vim", "nvim", "vi", "nano", "emacs", "hx", "micro"] {
            assert_eq!(program_glyph(Some(name)), Glyph::Editor, "{name}");
        }
        for name in ["git", "lazygit", "tig", "gitui"] {
            assert_eq!(program_glyph(Some(name)), Glyph::Git, "{name}");
        }
        // A program that runs a script is called by the script (`procinfo::friendly_name`), and a script of Node's is told by its ending.
        for name in ["server.js", "build.mjs", "worker.cjs", "dev.ts"] {
            assert_eq!(program_glyph(Some(name)), Glyph::Node, "{name}");
        }
        // The name is read as it is typed: a path, a capital, a space round it.
        assert_eq!(program_glyph(Some("/usr/local/bin/nvim")), Glyph::Editor);
        assert_eq!(program_glyph(Some("Node")), Glyph::Node);
        assert_eq!(program_glyph(Some(" git ")), Glyph::Git);
        // A name that only contains one of them is not it.
        for name in ["vimeo-dl", "gitlab-runner", "nodemon-not", "jsx"] {
            assert_eq!(program_glyph(Some(name)), Glyph::Prompt, "{name}");
        }
    }

    #[test]
    fn every_picture_a_program_has_is_in_the_assets_and_no_two_are_alike() {
        use gpui_kit::AssetSource;
        let all = [Glyph::Prompt, Glyph::Node, Glyph::Editor, Glyph::Git];
        for glyph in all {
            let svg = crate::assets::Assets.load(glyph.path()).unwrap().unwrap_or_else(|| panic!("{glyph:?} has no picture"));
            assert!(svg.starts_with(b"<svg"), "{glyph:?}");
        }
        let mut paths: Vec<&str> = all.iter().map(|glyph| glyph.path()).collect();
        paths.sort_unstable();
        paths.dedup();
        assert_eq!(paths.len(), all.len(), "told apart");
        // The prompt is the very one the tab draws for a shell.
        assert_eq!(Glyph::Prompt.path(), crate::assets::PROMPT);
    }

    fn badge(face: crate::widgets::Face, tint: crate::widgets::Tint, look: crate::rail::Look, unseen: bool) -> crate::workspace::Badge {
        crate::workspace::Badge { pane: 1, face, tint, look, unseen, said: String::new() }
    }

    fn picture_of(face: &crate::widgets::Face) -> String {
        match face {
            crate::widgets::Face::Glyph(path) | crate::widgets::Face::Logo(path) => path.to_string(),
            crate::widgets::Face::Initials(letters) => format!("initials {letters}"),
        }
    }

    #[test]
    fn an_agent_keeps_its_tile_when_its_program_changes_because_the_mark_belongs_to_the_pane() {
        use crate::rail::Look;
        use crate::widgets::{Face, Tint};
        let claude = badge(Face::Logo("cursio/logo-claude.svg"), Tint { rgb: auto_rgb("Claude Code"), chosen: false }, Look::Idle, false);
        let letters = badge(Face::Initials("AI".into()), Tint { rgb: auto_rgb("Aider"), chosen: false }, Look::Idle, false);
        // Claude runs node for a tool, then vim, then it is quiet: whatever is in front, the tile is the tab's.
        for process in [Some("claude"), Some("node"), Some("vim"), Some("git"), Some("zsh"), None] {
            let tile = head_tile(Some(&claude), process);
            assert_eq!(picture_of(&tile.face), "cursio/logo-claude.svg", "{process:?}");
            assert_eq!(tile.tint, claude.tint, "{process:?}");
            let tile = head_tile(Some(&letters), process);
            assert_eq!(picture_of(&tile.face), "initials AI", "{process:?}");
        }
        // What a person chose for a pane is its tile too, with the colour as a choice.
        let chosen = Tint { rgb: TINTS[0].1, chosen: true };
        let marked = badge(Face::Glyph(GLYPHS[6].1), chosen, Look::Idle, false);
        for process in [Some("zsh"), Some("node"), None] {
            let tile = head_tile(Some(&marked), process);
            assert_eq!(picture_of(&tile.face), GLYPHS[6].1, "{process:?}");
            assert_eq!(tile.tint, chosen);
        }
    }

    #[test]
    fn a_pane_without_an_agent_is_told_by_its_program_on_the_grey_of_a_shell_or_the_colour_it_was_given() {
        use crate::rail::Look;
        use crate::widgets::{Face, Tint};
        let grey = Tint { rgb: crate::workspace::SHELL_GREY, chosen: false };
        let shell = badge(Face::Glyph(crate::assets::PROMPT), grey, Look::Idle, false);
        for (process, want) in [
            (Some("zsh"), crate::assets::PROMPT),
            (None, crate::assets::PROMPT),
            (Some("make"), crate::assets::PROMPT),
            (Some("node"), crate::assets::HEXAGON),
            (Some("nvim"), crate::assets::FILE_CODE),
            (Some("git"), crate::assets::GIT_BRANCH),
        ] {
            let tile = head_tile(Some(&shell), process);
            assert_eq!(picture_of(&tile.face), want, "{process:?}");
            assert_eq!(tile.tint, grey, "{process:?}: a shell stays grey");
        }
        // A colour and no picture: the program's picture, on that colour.
        let coral = Tint { rgb: TINTS[0].1, chosen: true };
        let tinted = badge(Face::Glyph(crate::assets::PROMPT), coral, Look::Idle, false);
        let tile = head_tile(Some(&tinted), Some("node"));
        assert_eq!((picture_of(&tile.face), tile.tint), (crate::assets::HEXAGON.to_string(), coral));
        // No badge at all (the pane is not in the list): still a tile, grey, with no mark at its corner.
        let none = head_tile(None, Some("vim"));
        assert_eq!((picture_of(&none.face), none.tint, none.status), (crate::assets::FILE_CODE.to_string(), grey, None));
    }

    #[test]
    fn the_head_tile_stands_as_the_tab_says_the_pane_stands() {
        use crate::rail::Look;
        use crate::widgets::{Face, Tint};
        let tint = Tint { rgb: auto_rgb("omp"), chosen: false };
        let status = |look, unseen| head_tile(Some(&badge(Face::Logo("cursio/logo-omp.svg"), tint, look, unseen)), Some("omp")).status;
        assert_eq!(status(Look::Working, false), Some(Status::Working));
        assert_eq!(status(Look::Waiting, false), Some(Status::Needs));
        assert_eq!(status(Look::Error, true), Some(Status::Failed));
        assert_eq!(status(Look::Done, true), Some(Status::Unseen));
        // What is idle, or finished and seen, has no mark: a mark that is always there tells nothing.
        assert_eq!(status(Look::Idle, false), None);
        assert_eq!(status(Look::Done, false), None);
        // A shell that rang is what a shell can ask.
        let shell = badge(Face::Glyph(crate::assets::PROMPT), Tint { rgb: crate::workspace::SHELL_GREY, chosen: false }, Look::Waiting, true);
        assert_eq!(head_tile(Some(&shell), Some("zsh")).status, Some(Status::Needs));
    }
}
