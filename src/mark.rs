//! The mark of an agent: a colour, and a picture if the user wants one, to tell
//! it by among the tabs and in the rail.
//!
//! Nothing has to be chosen. An agent that was not marked has the colour its
//! kind has (the same one wherever it runs) and its initials; a mark only
//! says what the user wants different. It belongs to the pane, so it stays
//! while the agent in it is started again, and it is kept with the layout.

use crate::vendors::logos::{Known, known};
use crate::vendors::{MarkInk, VendorId};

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

/// The colour a kind of agent has when the user chose none, as a number. An agent that has a card (`vendors`) has what its card says
/// its provider's mark is drawn in: the colour of the original icon, one number for it even where it is a gradient (the middle of
/// it) and the grey of a shell where the original has no colour. Only a program that has no card is spread by name over Cursio's
/// own palette, which is also what a person chooses from (`TINTS`).
pub fn auto_rgb(kind: &str) -> u32 {
    match agent_of(kind) {
        Some(vendor) => number_of(vendor.spec().mark.ink),
        None => TINTS[spread(kind)].1,
    }
}

/// One number for what a mark is inked in, for what only carries a number (`widgets::Tint`): a colour is itself, a gradient is its
/// middle stop, and a mark with no colour is the grey of a shell, which is nobody's colour. The tile that draws the mark does not
/// read this number for an agent that has a card but the card (`ink_of`).
fn number_of(ink: MarkInk) -> u32 {
    match ink {
        MarkInk::Solid(rgb) => rgb,
        MarkInk::Gradient(stops) => stops.get(stops.len() / 2).copied().unwrap_or(crate::workspace::SHELL_GREY),
        MarkInk::Mono => crate::workspace::SHELL_GREY,
    }
}

/// What the logo of an agent is inked in: what its card says, when it is the logo of an agent that has one and nobody chose a colour
/// for the pane; anything else (a colour or a picture a person chose, a program with no card, letters, the prompt of a shell) is the
/// one colour it was handed. The painter (`widgets::painted`) reads this and the theme, and nothing else, to colour a mark.
pub fn ink_of(face: &crate::widgets::Face, tint: crate::widgets::Tint) -> MarkInk {
    match face {
        crate::widgets::Face::Logo(path) if !tint.chosen => {
            crate::vendors::by_logo(path).map_or(MarkInk::Solid(tint.rgb), |vendor| vendor.spec().mark.ink)
        }
        _ => MarkInk::Solid(tint.rgb),
    }
}

/// The colour of a program that has no card, as an index into `TINTS`: spread by its name, so that the same name is the same colour on
/// every run. Aider keeps the lime it was given before the cards had colours.
fn spread(kind: &str) -> usize {
    let name = kind.trim().to_lowercase();
    if name.contains("aider") {
        return 2;
    }
    // FNV-1a.
    let mut hash: u32 = 0x811c_9dc5;
    for byte in name.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash as usize % TINTS.len()
}

/// The agent that has a card, which a name says it is.
pub fn agent_of(kind: &str) -> Option<VendorId> {
    match known(kind)? {
        Known::Agent(vendor) => Some(vendor),
        Known::Logo(_) => None,
    }
}

/// The logo a program is told by when no picture was chosen for it: of the
/// agents that are known by it (`known`). pi and omp have the marks of their own projects.
pub fn auto_logo(kind: &str) -> Option<&'static str> {
    match known(kind)? {
        Known::Agent(vendor) => Some(vendor.spec().logo),
        Known::Logo(path) => Some(path),
    }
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
    /// It stopped at a limit that ends by itself, or that another agent gets round (`rail::stopped_at_limit`): nothing is broken, and the
    /// person may wait or go on with another agent. It is as pressing as a failure (a person is wanted) and it is not drawn as one: the
    /// dot and the ring are the amber of waiting, never the red of what is broken (`build186`, his A544a answer to the grill's Q2).
    Limit,
    /// It finished while the user was elsewhere and has not been looked at: a dot like the others, in the colour of done,
    /// which is the quiet one (nothing is asked of the user but to read what it did).
    Unseen,
    /// It is at work: the sign of three dots (`work_motion`: it moves, or stands still in the same box where the Thread in front tells the work by its own line).
    Working,
}

impl Status {
    /// `of`, for a pane whose failure is a limit (`limit`, what `rail::stopped_at_limit` says of it): the failure that nobody has seen is a
    /// `Limit`, and every other look is what `of` says.
    pub fn of_stop(look: crate::rail::Look, unseen: bool, limit: bool) -> Option<Status> {
        match Status::of(look, unseen) {
            Some(Status::Failed) if limit => Some(Status::Limit),
            other => other,
        }
    }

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

    /// Whether a pane in this state comes to the front of its tab's stack (`workspace::tab_stack::promote`, b3329): it waits for the person, failed, stopped at a limit, or ended while
    /// nobody looked. A pane at work never does: the sign tells its work, and a stack that re-ordered itself for every turn would not stand still. Every kind is named, so that a new
    /// one has to say which it is.
    pub fn is_promoted(self) -> bool {
        match self {
            Status::Needs | Status::Failed | Status::Limit | Status::Unseen => true,
            Status::Working => false,
        }
    }

    /// The colour of its DOT (and of its ring): `waiting` and `done` are made to be seen at 3 to 1 on what they lie on, and so is the red of a failure (`Theme::failed_mark`, vivid where
    /// `danger`, the red of words, is pale). Words that say the same are read at 4.5 to 1 and take `word_colour`; `look_rules` refuses this one to `text_color`.
    pub fn colour(self, theme: crate::theme::Theme) -> gpui_kit::Hsla {
        match self {
            Status::Needs | Status::Limit => theme.waiting,
            Status::Failed => theme.failed_mark(),
            Status::Unseen => theme.done,
            Status::Working => theme.working(),
        }
    }

    /// The colour of the WORDS that say how it stands (the second line of a tab): `warn` where the dot is `waiting` and `ok` where it is `done`,
    /// the two that are made to be read at 4.5 to 1, and `danger` where the dot is the red of a failure (a pale red in a dark look). The colour of work is made to be read already, so it is the one
    /// colour for a dot and for words. Every kind is named, so that a new one has to say what its words are in.
    pub fn word_colour(self, theme: crate::theme::Theme) -> gpui_kit::Hsla {
        match self {
            Status::Needs | Status::Limit => theme.warn,
            Status::Unseen => theme.ok,
            Status::Failed => theme.danger,
            Status::Working => self.colour(theme),
        }
    }
}

/// Whether an agent that looks as `look` says is at work, for a place that has the look of its agent and not the mark (the head of a rail card, the foot of a card on the Board): the ONE function that
/// says whether the sign of work (`work_motion`) is drawn there, so that an agent at work is told by the same mark in those places as at the corner of its tile.
pub fn works(look: crate::rail::Look) -> bool {
    Status::of(look, false) == Some(Status::Working)
}

/// How one pane stands as to sleep, which is all that the lists of tabs ask of it (`Sleep::of_panes`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    /// Nothing in the pane can sleep, and nothing in it is up to speak for the tab: a shell at its prompt, a Thread whose program has ended. It neither lets a tab sleep nor keeps it awake.
    Plain,
    /// An agent or a page that is up. One such pane keeps its tab awake whatever the others do.
    Up,
    /// The agent was let go of while it was quiet, or the system's web view of the page was, to save memory: the next message, key or look brings it back.
    Asleep,
    /// It is being brought back and is not up yet.
    Waking,
    /// A Thread that is idle until the next run of something its agent set going (a wakeup it asked for, a loop): it is up, and nothing is at work in it, and it begins a turn by itself.
    NextRun,
}

impl Rest {
    /// How a Thread stands as to sleep, from what its window was told of it: one whose program has ended says nothing (`Plain`), one whose agent was let go of sleeps, one that is being brought back is
    /// waking, one that is idle until its next run (`Event::NextRun`) says so, and any other is up.
    pub fn of_thread(log: &crate::chat::ChatLog) -> Rest {
        match (log.over, log.asleep, log.waking, log.next_run) {
            (true, ..) => Rest::Plain,
            (_, true, ..) => Rest::Asleep,
            (_, _, true, _) => Rest::Waking,
            (_, _, _, true) => Rest::NextRun,
            _ => Rest::Up,
        }
    }
}

/// Whether a tab sleeps, as every list that shows tabs says it: ONE quiet mark after the name (the crescent, `assets::MOON`), the name itself quieter, and where the list has a second line the
/// word of it instead of the word of the stand the agent had when it was let go of (a Thread that finished and then slept said `Done` in every list, so that twenty tabs with five asleep
/// read as twenty that are done).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sleep {
    /// Every pane that could sleep does, and at least one: nothing in the tab is up.
    Asleep,
    /// Nothing in the tab is up, and one pane is being brought back.
    Waking,
    /// Nothing in the tab is at work, and a Thread of it is idle until its next run: its agent holds a wakeup or a loop and will begin a turn by itself. It is the same quiet moon, and no sleep: the agent is
    /// there, and the name of the tab keeps the ink it has.
    NextRun,
}

/// How much of its own a tile keeps while its agent sleeps: the tile is the quietest of its row, as the name of a row that sleeps is the quietest of its list, so that a tile that sleeps is read from the others
/// at the first look. It is not hidden: it is still the agent's mark, and the person may want it next. The rail's tiles and the strip's pinned chips, which have no name to quiet, wear it.
pub const SLEEP_TILE: f32 = 0.5;

impl Sleep {
    /// The sleep that a surface says of a target whose mark is `status`. A result that nobody has seen (`Status::Unseen`) is the one thing the person still has to read, and a green dot beside a crescent
    /// and the word `Asleep` said two things of one target, so the result is said and the sleep waits: it is told again as soon as nothing is left to read. What asks (`Needs`, `Failed`, `Limit`) and
    /// what works never meet a sleep (a pane that is up keeps its tab awake), and this does not hide them either way: it only lets go of the sleep, never of a mark.
    pub fn unless_unseen(sleep: Option<Sleep>, status: Option<Status>) -> Option<Sleep> {
        sleep.filter(|_| status != Some(Status::Unseen))
    }

    /// What a tab says, from what its panes say. A pane that is up keeps the tab awake (a tab with a Thread that sleeps and a Thread at work is a tab at work), a pane that is plain has no say
    /// (a shell beside a Thread that sleeps), and a tab with no pane that can sleep is awake: `None`.
    pub fn of_panes(panes: impl IntoIterator<Item = Rest>) -> Option<Sleep> {
        let (mut asleep, mut waking, mut next_run) = (false, false, false);
        for rest in panes {
            match rest {
                Rest::Up => return None,
                Rest::Asleep => asleep = true,
                Rest::Waking => waking = true,
                Rest::NextRun => next_run = true,
                Rest::Plain => {}
            }
        }
        if waking {
            Some(Sleep::Waking)
        } else if asleep {
            Some(Sleep::Asleep)
        } else if next_run {
            Some(Sleep::NextRun)
        } else {
            None
        }
    }

    /// The word a list with a second line says, and the head of a card: one word, no stop.
    pub fn word(self) -> &'static str {
        match self {
            Sleep::Asleep => tr!("Asleep"),
            Sleep::Waking => tr!("Waking"),
            Sleep::NextRun => tr!("Idle until next run"),
        }
    }

    /// The second line of the tip that the crescent has, under its word: why the tab is quiet, where there is more to say than the word.
    pub fn detail(self) -> Option<&'static str> {
        match self {
            Sleep::Asleep => Some(tr!("Let go to save memory")),
            Sleep::Waking => None,
            Sleep::NextRun => Some(tr!("Goes on by itself at its next run")),
        }
    }

    /// Whether the name of a row or a pill that says this is set quieter than the others: only a tab that sleeps. A tab that is being brought back is on its way to being read again and keeps the name it has.
    pub fn quiets_the_name(self) -> bool {
        matches!(self, Sleep::Asleep)
    }

    /// The ink of the crescent, and of the words that say it: a tab that sleeps has the quietest ink the window has for a mark, as the pin and the crossed bell have; one that is being brought back has the
    /// next, since it is on its way to being read. Both are the text's own tokens and no state's colour: nothing about a tab that sleeps asks for the person.
    pub fn ink(self, theme: crate::theme::Theme) -> gpui_kit::Hsla {
        match self {
            Sleep::Asleep => theme.text_faint,
            Sleep::Waking | Sleep::NextRun => theme.text_dim,
        }
    }
}

/// The tile of an agent or a shell, the one component of it in the tabs, the rows, the rail and the cards: a rounded square (6 points
/// of corner up to 24 across, 10 above) of the agent's colour with its plain glyph on it, no line round it, and how it stands as one
/// mark at its corner: a dot, or while it is at work the sign of three dots (`work_motion`; `id` tells that one from the others).
pub fn tile(
    size: f32,
    tint: impl Into<crate::widgets::Tint>,
    face: crate::widgets::Face,
    status: Option<Status>,
    theme: crate::theme::Theme,
    id: impl Into<gpui_kit::ElementId>,
) -> gpui_kit::Div {
    let id = id.into();
    tile_with(size, tint, face, status, theme, move |sign| crate::work_motion::mark(crate::work_motion::Place::Elsewhere, sign, false, theme.working(), crate::work_motion::Beat::Own(id)))
}

/// The same where the mark of the work is drawn by the caller, which is told the size of the sign that the tile's corner has (`work_motion::Size::of_tile`, so that no two places pick their own): the rail
/// steps its own sign at its own beats, because a mark that asked its window for every frame would cost the app more than all the rest of it, and a head or a tab says whether its Thread is in front.
pub fn tile_with(
    size: f32,
    tint: impl Into<crate::widgets::Tint>,
    face: crate::widgets::Face,
    status: Option<Status>,
    theme: crate::theme::Theme,
    working: impl FnOnce(crate::work_motion::Size) -> gpui_kit::AnyElement,
) -> gpui_kit::Div {
    tile_in(size, tint, face, status, theme, true, working)
}

/// The tile of a tab: `tile_with` where the rule of `tab_icon_colour` has said whether the colour shows (`colour_shows`). How the tab stands
/// (the dot, the sign at work) keeps its colour either way: a state is not a colour of the icon.
pub fn tile_in(
    size: f32,
    tint: impl Into<crate::widgets::Tint>,
    face: crate::widgets::Face,
    status: Option<Status>,
    theme: crate::theme::Theme,
    colour: bool,
    working: impl FnOnce(crate::work_motion::Size) -> gpui_kit::AnyElement,
) -> gpui_kit::Div {
    tile_at(crate::widgets::Place::square(size), tint, face, status, theme, colour, working)
}

/// `tile_in` for a card that is not a square, or is one of a stack (`widgets::Place`, `mark::stack`): the same paint from the same rule, how the tab
/// stands at its corner as before. The card in front is the one that says how the tab stands, so a card behind is made with `status` None.
pub fn tile_at(
    place: crate::widgets::Place,
    tint: impl Into<crate::widgets::Tint>,
    face: crate::widgets::Face,
    status: Option<Status>,
    theme: crate::theme::Theme,
    colour: bool,
    working: impl FnOnce(crate::work_motion::Size) -> gpui_kit::AnyElement,
) -> gpui_kit::Div {
    badged(crate::widgets::brand_card_in(place, tint, face, None, colour, theme), place, status, theme, working)
}

/// A card that is drawn in the paint it is given (`widgets::tile_card`), with how the tab stands at its corner as `tile_at` has it: the card of the pane that has the keyboard in the
/// tab in front is the one that takes another paint than the look's own, so that it is told from the others at a look.
pub fn tile_painted_at(
    place: crate::widgets::Place,
    paint: crate::widgets::Painted,
    face: crate::widgets::Face,
    status: Option<Status>,
    theme: crate::theme::Theme,
    working: impl FnOnce(crate::work_motion::Size) -> gpui_kit::AnyElement,
) -> gpui_kit::Div {
    badged(crate::widgets::tile_card(place, paint, face, None), place, status, theme, working)
}

/// The card, and the dot or the sign of work at its corner. The card is drawn alone, and the dot or the sign stands BESIDE it in a box of the card's size, not inside it (the judge's row 9 of
/// `pack_heads_cards_and_overlays_1201`): a card of a stack has a hairline round it, which the card paints AFTER what it holds, so a dot that was inside it was crossed by the line
/// (`list_badges`); beside the card it is painted over the line.
fn badged(
    card: gpui_kit::Div,
    place: crate::widgets::Place,
    status: Option<Status>,
    theme: crate::theme::Theme,
    working: impl FnOnce(crate::work_motion::Size) -> gpui_kit::AnyElement,
) -> gpui_kit::Div {
    use gpui_kit::{ParentElement, Styled, div};
    let badge = match status {
        None => return card,
        Some(Status::Working) => {
            let sign = crate::work_motion::Size::of_tile(place.w.min(place.h));
            div().absolute().top(crate::scale::px(-sign.out())).right(crate::scale::px(-sign.out())).child(working(sign))
        }
        Some(other) => crate::widgets::status_dot(other.colour(theme)),
    };
    div().relative().w(crate::scale::px(place.w)).h(crate::scale::px(place.h)).flex_none().child(card).child(badge)
}

/// Whether the icon of a tab shows its colour (`tab_icon_colour`, `build117` t3): the ONE rule that the strip, the list of tabs and the
/// overview ask. `front_tab` is whether the tab is the one in front, `front_pane` whether the icon is the one of the pane that has the
/// keyboard in its tab. `active_tabs` is every icon of the tab in front; `active_panes` is only that pane's, so it is the narrower of the two.
pub fn colour_shows(rule: crate::config::TabIconColour, front_tab: bool, front_pane: bool) -> bool {
    use crate::config::TabIconColour;
    match rule {
        TabIconColour::Always => true,
        TabIconColour::ActiveTabs => front_tab,
        TabIconColour::ActivePanes => front_tab && front_pane,
        TabIconColour::Never => false,
    }
}

/// The same mark with no tile under it, for what stands for several tiles or for none (the chip of folded tabs, a line of words): a
/// dot, or the sign of a tab at work (the one that the tabs' own tiles have, `work_motion`).
pub fn alone(status: Status, theme: crate::theme::Theme, id: impl Into<gpui_kit::ElementId>) -> gpui_kit::AnyElement {
    alone_in(status, false, theme, id)
}

/// `alone`, for a line that knows whether its Thread is the one in front with its live line up: then the sign of the work stands still
/// (`work_motion::moves_for`), because the line says it. Every other state is the bead of `widgets::glossy_dot` (the flat seven point disc that stood here is gone), in a box of the sign's own
/// size, so that what stands beside it does not move when the state changes.
pub fn alone_in(status: Status, in_front: bool, theme: crate::theme::Theme, id: impl Into<gpui_kit::ElementId>) -> gpui_kit::AnyElement {
    use crate::work_motion::{Beat, Place, Size};
    use gpui_kit::{IntoElement, ParentElement, Styled, div};
    match status {
        Status::Working => crate::work_motion::mark(Place::Tab, Size::Row, in_front, theme.working(), Beat::Own(id.into())),
        other => div()
            .flex_none()
            .size(crate::scale::px(Size::Row.across()))
            .flex()
            .items_center()
            .justify_center()
            .child(crate::widgets::glossy_dot(other.colour(theme), theme.appearance == crate::theme::Appearance::Dark))
            .into_any_element(),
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
    /// A page of code: an editor of the terminal, and the page that `man` shows.
    Editor,
    /// A branch: git, the screens that are made for it, and `gh`.
    Git,
    // The programs below have their pictures in `programs` (build101 t1), which says which names each is told by.
    /// A window cut in panes: tmux, zellij and the other multiplexers.
    Panes,
    /// A ship's wheel: kubectl and the tools of a cluster.
    Helm,
    /// Blocks put together: terraform and its kin.
    Blocks,
    /// A ribbed box: docker and the other container tools.
    Container,
    /// A snake: Python, its shells and its scripts.
    Snake,
    /// A key: ssh and the other remote shells, and `curl`, which reaches a computer as they do.
    Key,
    /// Six arms from one point: Nix.
    Snowflake,
    /// A Z: Zig.
    Zigzag,
    /// A hammer: make and the other builders.
    Hammer,
    /// A cut stone: Ruby, its shells and its scripts.
    Gem,
    /// Three bars: htop and the other monitors of the machine.
    Bars,
    /// A crate: cargo and the rest of Rust's tools.
    Crate,
}

impl Glyph {
    /// The picture that is drawn (see `assets`).
    pub fn path(self) -> &'static str {
        match self {
            Glyph::Prompt => crate::assets::PROMPT,
            Glyph::Node => crate::assets::HEXAGON,
            Glyph::Editor => crate::assets::FILE_CODE,
            Glyph::Git => crate::assets::GIT_BRANCH,
            Glyph::Panes => programs::PANES,
            Glyph::Helm => programs::HELM,
            Glyph::Blocks => programs::BLOCKS,
            Glyph::Container => programs::CONTAINER,
            Glyph::Snake => programs::SNAKE,
            Glyph::Key => programs::KEY,
            Glyph::Snowflake => programs::SNOWFLAKE,
            Glyph::Zigzag => programs::ZIGZAG,
            Glyph::Hammer => programs::HAMMER,
            Glyph::Gem => programs::GEM,
            Glyph::Bars => programs::BARS,
            Glyph::Crate => programs::CRATE,
        }
    }

    /// Every glyph there is, for the tests that look at each and for `is_program_picture`.
    pub const ALL: [Glyph; 16] = [
        Glyph::Prompt,
        Glyph::Node,
        Glyph::Editor,
        Glyph::Git,
        Glyph::Panes,
        Glyph::Helm,
        Glyph::Blocks,
        Glyph::Container,
        Glyph::Snake,
        Glyph::Key,
        Glyph::Snowflake,
        Glyph::Zigzag,
        Glyph::Hammer,
        Glyph::Gem,
        Glyph::Bars,
        Glyph::Crate,
    ];
}

/// What a line that names the program in the foreground of a pane calls it (`Running cargo`): the name a person typed it by, without a
/// wrapper in front of it (`sudo`, `env FOO=1`, `time`) and in lower case, as the table of drawn programs reads it. A text with no program
/// in it is itself.
pub fn program_name(process: &str) -> String {
    let name = programs::program_of(process);
    if name.is_empty() { process.trim().to_string() } else { name }
}

/// The picture of the program in the foreground of a pane (`Terminal.process`, the name a person typed it by: a program that runs a
/// script is called by the script, so a `.js` file is Node's). Nothing in front, a shell and an unknown name are the prompt.
pub fn program_glyph(process: Option<&str>) -> Glyph {
    let Some(name) = process else {
        return Glyph::Prompt;
    };
    let name = programs::program_of(name);
    match name.as_str() {
        "node" | "nodejs" | "npm" | "npx" | "pnpm" | "yarn" | "bun" | "deno" | "tsx" | "ts-node" => Glyph::Node,
        // `man` is the page of the editors: what it shows is a page to read (b4166).
        "vim" | "nvim" | "vi" | "view" | "vimdiff" | "nano" | "emacs" | "hx" | "helix" | "micro" | "kak" | "man" => Glyph::Editor,
        // `gh` is the branch of git: its pull requests are the branches that git has (b4166).
        "git" | "lazygit" | "tig" | "gitui" | "gh" => Glyph::Git,
        script if [".js", ".mjs", ".cjs", ".ts"].iter().any(|ending| script.ends_with(ending)) => Glyph::Node,
        // The rest of the table, which is in its own file (build101 t1): tmux, kubectl, cargo ...
        other => programs::glyph_of(other).unwrap_or(Glyph::Prompt),
    }
}

/// How a pane with no agent is drawn (`shell_icons`, `build117` t5), kept as `widgets::agent_icons` is: the strip, the list of tabs and the
/// heads of the panes follow it without being handed it, and a test has one for each thread.
#[cfg(not(test))]
static SHELL_ICONS: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

#[cfg(test)]
std::thread_local! {
    static SHELL_ICONS: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// The window says what the file says, when it starts and whenever the file changes.
pub fn set_shell_icons(icons: crate::config::ShellIcons) {
    #[cfg(not(test))]
    SHELL_ICONS.store(icons as u8, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    SHELL_ICONS.with(|slot| slot.set(icons as u8));
}

pub fn shell_icons() -> crate::config::ShellIcons {
    #[cfg(not(test))]
    let raw = SHELL_ICONS.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    let raw = SHELL_ICONS.with(std::cell::Cell::get);
    match raw {
        raw if raw == crate::config::ShellIcons::Plain as u8 => crate::config::ShellIcons::Plain,
        raw if raw == crate::config::ShellIcons::Themed as u8 => crate::config::ShellIcons::Themed,
        raw if raw == crate::config::ShellIcons::Ink as u8 => crate::config::ShellIcons::Ink,
        _ => crate::config::ShellIcons::Drawn,
    }
}

/// Which colour the picture on a tab icon is drawn in (`tab_icon_tint`, b3324), kept as `shell_icons` is: the strip, the list of tabs, the pinned chip and the overview's corner follow it without being handed it
/// (`widgets::card_painted`), and a test has one for each thread.
#[cfg(not(test))]
static TAB_ICON_TINT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

#[cfg(test)]
std::thread_local! {
    static TAB_ICON_TINT: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// The window says what the file says, when it starts and whenever the file changes.
pub fn set_tab_icon_tint(source: crate::config::TabIconTint) {
    #[cfg(not(test))]
    TAB_ICON_TINT.store(source as u8, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    TAB_ICON_TINT.with(|slot| slot.set(source as u8));
}

pub fn tab_icon_tint() -> crate::config::TabIconTint {
    #[cfg(not(test))]
    let raw = TAB_ICON_TINT.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    let raw = TAB_ICON_TINT.with(std::cell::Cell::get);
    match raw {
        raw if raw == crate::config::TabIconTint::Accent as u8 => crate::config::TabIconTint::Accent,
        raw if raw == crate::config::TabIconTint::Terminal as u8 => crate::config::TabIconTint::Terminal,
        _ => crate::config::TabIconTint::Off,
    }
}

/// Whether `path` is the picture of one of the programs a pane with no agent in it is drawn as (`Glyph::path` of any of them, the prompt too): the faces that `shell_icons` is about. A picture that a person chose for a pane is
/// one of these as well, and the tint of such a pane says it was chosen (`widgets::Tint::chosen`), which is how the two are told apart.
pub fn is_program_picture(path: &str) -> bool {
    Glyph::ALL.iter().any(|glyph| glyph.path() == path)
}

/// The picture of the pane that has no agent in it: the program in front of it (`program_glyph`), or the shell's own prompt for all of
/// them where `shell_icons` says `plain`.
fn shell_glyph(process: Option<&str>) -> Glyph {
    if shell_icons() == crate::config::ShellIcons::Plain { Glyph::Prompt } else { program_glyph(process) }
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
        Some(badge) if !plain(&badge.face) => HeadTile { tint: badge.tint, face: badge.face.clone(), status: badge.status() },
        Some(badge) => HeadTile { tint: badge.tint, face: Face::Glyph(shell_glyph(process).path()), status: badge.status() },
        None => HeadTile {
            tint: Tint { rgb: crate::workspace::SHELL_GREY, chosen: false },
            face: Face::Glyph(shell_glyph(process).path()),
            status: None,
        },
    }
}

/// The tile of a pane of the Browser kind (`workspace/browser_view/pane.rs`): a globe on the grey that a shell has, which is nobody's colour. The tile `Browser` of the new tab's page, the row
/// of the tab in the lists and the head of the pane all draw this one, so that the three say the same thing.
pub fn browser_tile() -> HeadTile {
    use crate::widgets::{Face, Tint};
    HeadTile { tint: Tint { rgb: crate::workspace::SHELL_GREY, chosen: false }, face: Face::Glyph(crate::assets::GLOBE), status: None }
}

/// The tile `New assistant…` of the new tab's page: the robot that the rows, the line of the menu and the head of an assistant's Thread have (`assets::BOT`), on the grey that a shell has,
/// which is nobody's colour: nothing is made yet, so no agent's colour stands in it.
pub fn assistant_tile() -> HeadTile {
    use crate::widgets::{Face, Tint};
    HeadTile { tint: Tint { rgb: crate::workspace::SHELL_GREY, chosen: false }, face: Face::Glyph(crate::assets::BOT), status: None }
}

/// The tile of a pane of the Browser kind that a person may have marked (`Mark agent...` is in the menu of its tab as it is in every tab's): the picture and the colour they chose
/// stand in it where they chose them, and what they left out is what `browser_tile` draws, so that a pane never marked looks as it did. The tab's tile and the pane's head both draw this one.
pub fn browser_tile_of(mark: Mark) -> HeadTile {
    use crate::widgets::{Face, Tint};
    let globe = browser_tile();
    HeadTile {
        tint: Tint { rgb: mark.tint_rgb().unwrap_or(globe.tint.rgb), chosen: !mark.is_empty() },
        face: mark.glyph_path().map_or(globe.face, Face::Glyph),
        status: None,
    }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod browser_marked_tests;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_browser_has_the_globe_on_the_grey_of_a_shell_and_no_mark_of_how_it_stands() {
        let tile = browser_tile();
        assert!(matches!(tile.face, crate::widgets::Face::Glyph(path) if path == crate::assets::GLOBE), "a globe, and not the prompt that a shell has");
        assert_eq!((tile.tint.rgb, tile.tint.chosen, tile.status), (crate::workspace::SHELL_GREY, false, None), "nobody's colour, and a page asks for nobody");
    }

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
    fn a_colour_a_picture_or_both_is_a_choice_and_nothing_is_not() {
        // What a choice is drawn as is `widgets::painted_chosen` (a filled disc in both looks); what makes it one is here.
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
    fn every_agent_that_keeps_sessions_has_its_logo_and_its_card_by_the_name_a_chat_says() {
        use crate::sessions::Product;
        let all = [Product::Claude, Product::Codex, Product::Omp, Product::Pi];
        // A chat calls itself by the name it is started with (`cursio acp --name "pi"`), which is the name that the
        // list of earlier sessions says.
        for product in all {
            assert!(auto_logo(product.name()).is_some(), "{}", product.name());
            assert!(agent_of(product.name()).is_some(), "{} has a card, which says its colours", product.name());
        }
        // pi and omp are black and white, with no colour to be told apart by: they are told apart in the rail by the shape of their marks.
        let mut logos: Vec<_> = all.iter().map(|product| auto_logo(product.name())).collect();
        logos.sort_unstable();
        logos.dedup();
        assert_eq!(logos.len(), all.len(), "told apart in the rail");
    }

    #[test]
    fn a_kind_of_agent_has_the_same_colour_every_time_and_a_program_with_no_card_is_spread_by_its_name() {
        assert_eq!(auto_rgb("Claude Code"), auto_rgb("claude code"));
        assert_eq!(auto_rgb("Some Unknown Agent"), auto_rgb("Some Unknown Agent"));
        // What has no card is one of the palette's colours (Cursio's own), and Aider keeps the lime it had.
        for name in ["whatever", "", "Some Unknown Agent", "GitHub Copilot", "Mistral Vibe"] {
            assert!(TINTS.iter().any(|(_, rgb)| *rgb == auto_rgb(name)), "{name:?}");
        }
        assert_eq!(auto_rgb("Aider"), TINTS[2].1);
        // A name is read by its card first; a short one is found as a word, and oh-my-pi is omp spelled out and not pi.
        assert_eq!(agent_of("omp"), Some(VendorId::Omp));
        assert_eq!(agent_of("pi"), Some(VendorId::Pi));
        assert_eq!(agent_of("pi coding agent"), Some(VendorId::Pi), "a short name is found as a word");
        assert_eq!(agent_of("oh my pi"), Some(VendorId::Omp), "oh-my-pi is omp, spelled out, and not pi");
        assert_eq!(agent_of("composer"), None, "and not in the middle of one");
        assert_eq!(agent_of("pipeline"), None);
        assert_eq!(agent_of("claude code"), Some(VendorId::Claude));
        assert_eq!(agent_of("Cursor Agent"), Some(VendorId::Cursor));
        assert_eq!(agent_of("Grok"), Some(VendorId::Grok));
        assert_eq!(agent_of("GitHub Copilot"), None, "a logo that is not an agent's card has no card");
    }

    #[test]
    fn a_program_is_told_by_the_picture_of_its_kind_and_a_shell_or_a_stranger_by_the_prompt() {
        // Nothing in front, the shells (a login shell has a dash before its name) and what the table does not have: `>_`.
        // `make` and `cargo` stood in this list until build101 t1 gave each a picture of its own (`programs`): this pin is mended to the new
        // fact, and `ls` is the stranger now. `curl` stood in it as well until b4166 gave it the key of `ssh` (`gh_man_curl_tests.rs`): mended to that fact too.
        for name in [None, Some("zsh"), Some("-zsh"), Some("bash"), Some("fish"), Some("ls"), Some(""), Some("claude")] {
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
    fn the_programs_of_a_terminal_have_pictures_of_their_own_whatever_stands_before_their_names() {
        // build101 t1: one picture for each kind, by the name as a person typed it: in capitals, with a path, with a wrapper in front.
        for (said, want) in [
            ("tmux", Glyph::Panes),
            ("zellij", Glyph::Panes),
            ("kubectl", Glyph::Helm),
            ("terraform", Glyph::Blocks),
            ("docker", Glyph::Container),
            ("python3", Glyph::Snake),
            ("deploy.py", Glyph::Snake),
            ("ssh", Glyph::Key),
            ("nix-shell", Glyph::Snowflake),
            ("zig", Glyph::Zigzag),
            ("make", Glyph::Hammer),
            ("ruby", Glyph::Gem),
            ("htop", Glyph::Bars),
            ("cargo", Glyph::Crate),
            ("/usr/local/bin/KUBECTL", Glyph::Helm),
            ("-tmux", Glyph::Panes),
            ("sudo kubectl get pods", Glyph::Helm),
            ("env FOO=1 time cargo build", Glyph::Crate),
        ] {
            assert_eq!(program_glyph(Some(said)), want, "{said:?}");
        }
        // A name that only begins with one of them, a wrapper with nothing to run, and a program that has no picture are the prompt.
        for said in ["makeinfo", "sshd", "tmuxinator", "dockerd", "cargo-watch", "sudo", "sudo -n", "go", "make sudo"] {
            assert_eq!(program_glyph(Some(said)), Glyph::Prompt, "{said:?}");
        }
        // What had a picture before keeps it, also behind a wrapper.
        assert_eq!(program_glyph(Some("sudo nvim")), Glyph::Editor);
        assert_eq!(program_glyph(Some("emacs")), Glyph::Editor);
        assert_eq!(program_glyph(Some("time node")), Glyph::Node);
    }

    #[test]
    fn every_picture_a_program_has_is_in_the_assets_and_no_two_are_alike() {
        use gpui_kit::AssetSource;
        // The four of the first table and the twelve of `programs` (build101 t1): this pin was a list of four and is the list of all.
        let all = Glyph::ALL;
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
        crate::workspace::Badge { pane: 1, face, tint, look, unseen, limit: false, said: String::new() }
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
            // `make` was the prompt here until build101 t1 drew it a hammer: the pin follows the new fact, `ls` is a stranger now.
            (Some("ls"), crate::assets::PROMPT),
            (Some("make"), programs::HAMMER),
            (Some("kubectl"), programs::HELM),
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

#[cfg(test)]
mod colours_tests;
#[cfg(test)]
mod painter_tests;
#[cfg(test)]
mod shell_icons_tests;
#[cfg(test)]
mod tab_colour_tests;
#[cfg(test)]
mod word_tests;
#[cfg(test)]
mod limit_tests;
// The tab pictures of `gh`, `man` and `curl`, each a mark that the table already has (b4166).
#[cfg(test)]
mod gh_man_curl_tests;
// What a tab says of sleep from what its panes say (b5420).
#[cfg(test)]
mod sleep_tests;
pub(crate) mod programs;
// The stack of cards for the panes of a tab, one geometry for the strip, the pinned chip, the list and the overview's corner (`build147`).
pub(crate) mod stack;
#[cfg(test)]
mod stack_tests;
// The colour of the picture on a tab's card from `tab_icon_tint` (b3324).
#[cfg(test)]
mod tab_tint_tests;
// `shell_icons = "ink"` in the paint of a card (b3482).
#[cfg(test)]
mod shell_ink_tests;
// How many cards a stack holds from `tab_icon_count`, and the room each place has for them (b3483).
#[cfg(test)]
mod stack_count_tests;
// Which states are told by the sign of work, in the one function that says it.
#[cfg(test)]
mod work_tests;
// What the marks of three agents are, as the window serves and draws them (they were asked in the tests of `vendors`).
#[cfg(test)]
mod vendor_marks_tests;
