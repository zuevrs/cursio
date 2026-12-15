//! The limits at the foot of the tab list (b2837, `research120`): ONE quiet row of what each agent that is switched on and has told its plan has left, between the rows of the tabs and the foot's buttons
//! (`limits::at_hand::TELLERS`). A piece of the row is the agent's flat mark and ONE figure, the window of its plan that presses most (`62%`), because the row is there for one decision: which agent has
//! room before a task is started. What does not serve it (each window with what is left of it and when it refills, how long ago it was told) is in the tip of the piece and on the card that a press opens.
//! Numbers that are old are drawn quietly with how long ago they were told after them and the sign that asks again, and stay where a question did not come back with new ones. The pieces stand side by side and
//! one goes to a row of its own only where the column has no room for it (`rows`), so that three agents take the height that one does.
//!
//! THE LIST DRAWS NUMBERS AND NOTHING ELSE (`limits::at_hand::listed`). An agent that has told nothing has no piece, whatever state it stands in: `Reading…`, `Not read yet`, `Press to read`, `Could not read`,
//! `Nothing used yet` and `Sign in` are said where a person works with that agent: under the field of its Thread (`chat_ui/limits_strip.rs`), on its card in Settings, and on the card that a press on a piece
//! opens, which has its own `Sign in`. So no piece comes to the list and goes again as a question is answered, a press on a piece never takes a person to another tab, and the strip is never shorter by
//! itself. One case takes a piece away: every window it told is past its reset, and the numbers are void (`limits::said_for`). An agent that has no plan to tell, or whose program is not here, has no piece.
//! It is the line under the field of a Thread for the whole list: exactly one of the two says the plan of the Thread's agent (`limits_here`), and both read what the card, the rail and the Thread
//! read (`limits::said_for`, `limits::at_hand::kind_of`), so they hold no number that the card does not. A press on a piece opens that card (`controls::limits_card::card_for`) over it.
//!
//! WHEN IT IS THERE is a rule as plain data (`plan`, `rows`, `limits::at_hand::kind`, `limits::at_hand::listed`), so that every case is tested without a window: for each agent that the window's list has (switched on,
//! here, with a card of ours) and that told numbers, never where the person turned it off (`limits_in_list`), and one piece at most for each of the six agents whose plans can be read. The strip is as tall as
//! its rows (`height`) and takes nothing where it is not there, so nothing of the list moves for an agent that has no piece.
//!
//! The figure of a window that is going (from three in four used, or faster than its time) is in the ink of a warning, the words' pair (`warn`), never a dot's token.

use super::sidebar::FOOT_SIDE;
use super::*;
use crate::chrome_buttons;
use crate::controls::limits_card;
use crate::design::{self, Tone};
use crate::design::{Form, Shaped};
use crate::limits::at_hand::{self, Outcome, Tells};
use crate::limits::{self, Ask, Said};
use crate::rail::Level;

/// How tall a row of the strip is, and the room kept over the first one so that the strip does not touch the last row of the list.
pub(super) const LINE: f32 = 22.0;
pub(super) const TOP: f32 = 4.0;
/// How far apart two pieces of a row stand: the room between their hover fills.
const GAP: f32 = design::XS;
/// The size of the words of a piece: the size of the small words of the list's rows.
pub(super) const WORDS: f32 = 11.5;
/// What the parts of the card that a piece opens are named from: `limits-menu-head`, `limits-menu-0`, `limits-menu-refresh`.
const CARD: &str = "limits-menu";

/// What the window knows of one agent that can tell its plan, as values: what `plan` is given.
#[derive(Clone, Debug)]
pub(super) struct Seen {
    pub who: &'static str,
    pub tells: Tells,
    /// What the agent told, with the windows that are over already left out (`limits::said_for`).
    pub said: Option<Said>,
    pub ask: Ask,
    /// What the last question came to (`at_hand::outcome_of`).
    pub outcome: Option<Outcome>,
    /// The window knows that the agent asks for a sign-in.
    pub signed_out: bool,
    /// The agent's program is here (`at_hand::here`).
    pub here: bool,
}

/// One piece of the strip: an agent that told numbers and the window of its plan that presses most.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Line {
    pub who: &'static str,
    /// How much of the window that presses most is used, in whole per cent as the card says it: the figure of the piece.
    pub percent: u32,
    /// How that window stands, by the rail's own levels: a figure at `Warn` or `Danger` is drawn in the ink of a warning.
    pub level: Level,
    /// What the agent told: what resting the pointer on the piece says of each window is drawn from it (`limits_card::tip_of`).
    pub said: Said,
    /// How long ago the agent told, where that is long ago (`12m ago`, `Said::age`): the figure is drawn quietly and the age stands after it.
    pub old: Option<String>,
    /// The sign that asks again stands on the piece: the agent can be asked and a read would bring numbers that are not old.
    pub sign: bool,
    /// A question is out: the sign waits.
    pub asking: bool,
}

/// What the window knows of each agent of `on` (the agents of its list, with whether each asks for a sign-in: `agents_on`) that can tell its plan, in the order the tellers are listed.
pub(super) fn seen(on: &[(String, bool)]) -> Vec<Seen> {
    at_hand::TELLERS
        .iter()
        .filter_map(|teller| {
            let who = teller.product.name();
            let (_, signed_out) = on.iter().find(|(name, _)| crate::agents::same_agent(name, who))?;
            // Claude Code is never asked, and the question that is out for another agent is not its question.
            let ask = if teller.tells == Tells::OnItsOwn { Ask::Idle } else { limits::ask_state_for(who) };
            Some(Seen { who, tells: teller.tells, said: limits::said_for(who), ask, outcome: at_hand::outcome_of(who), signed_out: *signed_out, here: at_hand::here(who) })
        })
        .collect()
}

/// The rule: the pieces of the strip for what the window knows of its agents. A piece is for an agent that told numbers (`at_hand::listed`) and for no other state: the agent that presses most first, and one
/// that presses as much as another after it in the order it came in. An agent that has told nothing has no piece however it stands (a question out, a sign-in asked for, a read that failed), and neither has
/// one that has no plan to tell, whose program is not here, or that told no window.
pub(super) fn plan(seen: &[Seen]) -> Vec<Line> {
    let mut lines = Vec::new();
    for one in seen {
        let facts = at_hand::Facts { tells: one.tells, said: one.said.as_ref(), ask: &one.ask, outcome: one.outcome.as_ref(), signed_out: one.signed_out, here: one.here };
        if !at_hand::kind(&facts).is_some_and(at_hand::listed) {
            continue;
        }
        let Some(said) = one.said.as_ref() else { continue };
        // The window that presses most is the one that stops the work first, so its figure says how much room the agent has; the ink says how the plan stands by the worst of its windows (`limits_card::headline`).
        let Some((percent, level)) = limits_card::headline(said) else { continue };
        let sign = one.tells != Tells::OnItsOwn && said.old.is_some();
        lines.push(Line { who: one.who, percent, level, said: said.clone(), old: said.age().map(str::to_string), sign, asking: one.ask == Ask::Asking });
    }
    // The sort is stable, so a tie keeps the order that the agents came in.
    lines.sort_by_key(|line| std::cmp::Reverse(line.percent));
    lines
}

/// What the window tells a Thread of its agent `who`, from the lines that the list draws in this frame (none where the list is not there) and the agent's place among those that are on (`mine`, with whether
/// it asks for a sign-in). `in_list` is true only where the list has a line for the agent, and the line under the field stands down then; for every state that the list leaves out, the Thread says it
/// (`at_hand::Here::thread_says`).
pub(super) fn here_for(who: &str, lines: &[Line], mine: Option<&(String, bool)>) -> at_hand::Here {
    let in_list = lines.iter().any(|line| crate::agents::same_agent(line.who, who));
    at_hand::Here { in_list, signed_out: mine.is_some_and(|(_, out)| *out), on: mine.is_some() }
}

/// How tall the strip is for `rows` rows of it: nothing where there are none.
pub(super) fn height(rows: usize) -> f32 {
    if rows == 0 { 0.0 } else { TOP + rows as f32 * LINE }
}

/// How the pieces of the strip are laid out: how many stand on each row, in order, where a row has `room` points and the pieces are `widths` wide with `GAP` between them. A piece stands on the row that has
/// room for it and begins the next row where it has none; one that is wider than a whole row stands alone on its own. The rows are what the height of the strip and the drawing both follow, so that the strip
/// is as tall as it was drawn.
pub(super) fn rows(widths: &[f32], room: f32) -> Vec<usize> {
    let mut rows: Vec<usize> = Vec::new();
    let mut used = 0.0;
    for &width in widths {
        match rows.last_mut() {
            Some(count) if used + GAP + width <= room => {
                *count += 1;
                used += GAP + width;
            }
            _ => {
                rows.push(1);
                used = width;
            }
        }
    }
    rows
}

/// The agent's mark, flat and quiet as the marks of the list are: its logo in the ink of the small words, or its letters where it has no logo.
pub(super) fn mark_of(who: &str, theme: Theme) -> gpui_kit::AnyElement {
    limits_card::mark(who, theme.text_dim, WORDS)
}

/// How wide `text` stands on one line in the small words of the strip, in points of the design: set in the window's own text, as the rows of the list are.
fn words_width(window: &Window, text: &str) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let run = window.text_style().to_run(text.len());
    let line = window.text_system().shape_line(SharedString::from(text.to_string()), crate::scale::px(WORDS), &[run], None);
    crate::scale::design(f32::from(line.width))
}

/// How wide a piece stands as `limits_piece` draws it: its padding, the mark, the figure and, where it has them, the age and the sign.
fn piece_width(line: &Line, left: bool, window: &Window) -> f32 {
    let mark = if crate::mark::auto_logo(line.who).is_some() { crate::controls::ICON_SMALL } else { words_width(window, &rail::monogram(line.who)) };
    let words = words_width(window, &limits_card::figure(line.percent, left)) + line.old.as_deref().map_or(0.0, |age| design::XS + words_width(window, age));
    let sign = if line.sign { design::XS + crate::controls::ICON_BUTTON_SMALL } else { 0.0 };
    2.0 * design::XS + mark + design::XS + words + sign
}

impl Workspace {
    /// The lines the foot has in this frame: none where the person turned the strip off (`limits_in_list`), where the window is another computer's (the numbers are read on this Mac), or where no agent of
    /// the window's list can tell its plan.
    pub(super) fn list_limit_lines(&self) -> Vec<Line> {
        if !self.config.limits_in_list || self.machine.is_some() {
            return Vec::new();
        }
        plan(&seen(&self.agents_on()))
    }

    /// `list_limit_lines` for agents that the caller has looked at already (`agents_on`): a Thread asks at every frame, and the look at the list's agents is made once for it.
    fn limit_lines_of(&self, on: &[(String, bool)]) -> Vec<Line> {
        if !self.config.limits_in_list || self.machine.is_some() {
            return Vec::new();
        }
        plan(&seen(on))
    }

    /// Whether the list says the plans of the agents itself in this frame: the strip is on (`limits_in_list`) and the list stands beside the panes (the drawer that comes over them for a moment
    /// does not count). Where the window has not been drawn yet its width is not known and the list is not there.
    pub(super) fn list_says_limits(&self) -> bool {
        self.config.limits_in_list && self.door_column(self.sidebar.window_now) == chrome_buttons::Column::Shown
    }

    /// What the window tells a Thread of the plan of its agent `who` (`ChatView::set_list_limits_source`): whether the list has a line for the agent in this frame, and then the line under the field leaves out
    /// its own, which would say the same words of the same agent (the plan is said in one place: the list's while the list is there, the Thread's where it is not), and whether the window knows that
    /// the agent asks for a sign-in.
    pub(super) fn limits_here(&self, who: &str) -> at_hand::Here {
        let on = self.agents_on();
        let mine = on.iter().find(|(name, _)| crate::agents::same_agent(name, who));
        let lines = if self.list_says_limits() { self.limit_lines_of(&on) } else { Vec::new() };
        here_for(who, &lines, mine)
    }

    /// How many pieces stand on each row of the strip for `lines`, in a column `column` points wide (`rows`). Each piece is measured as it is drawn, so that the height that the strip is given is the height that it has.
    pub(super) fn list_limit_rows(&self, lines: &[Line], column: f32, window: &Window) -> Vec<usize> {
        let left = limits::showing_left();
        let widths: Vec<f32> = lines.iter().map(|line| piece_width(line, left, window)).collect();
        rows(&widths, column - 2.0 * FOOT_SIDE)
    }

    /// The strip over the foot: a piece for each of `lines`, laid out in `rows` (`list_limit_rows`), named `side-limits` and, for each agent, `side-limits-AGENT`, with `-words` (the figure and the age), `-window-0` (the
    /// figure) and `-refresh` of it. None where there is no piece, and then no name is left behind.
    pub(super) fn list_limits_strip(&self, lines: &[Line], rows: &[usize], cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if lines.is_empty() {
            return None;
        }
        let left = limits::showing_left();
        let mut pieces = lines.iter().map(|line| self.limits_piece(line, left, cx)).collect::<Vec<_>>().into_iter();
        let rows: Vec<gpui_kit::AnyElement> = rows
            .iter()
            .map(|&count| div().flex_none().w_full().h(px(LINE)).overflow_hidden().flex().items_center().gap(px(GAP)).children(pieces.by_ref().take(count)).into_any_element())
            .collect();
        let strip = div().flex_none().w_full().px(px(FOOT_SIDE)).pt(px(TOP)).flex().flex_col().children(rows);
        Some(probe::named(strip, || "side-limits".to_string()).into_any_element())
    }

    /// One piece of the strip: the mark and the figure of what the agent told, the age after it and the sign that asks again where the piece has them. A press on it opens the card of the plan over it and goes nowhere else.
    fn limits_piece(&self, line: &Line, left: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let who = line.who;
        let stem = format!("side-limits-{}", probe::slug(who, || "agent".to_string()));
        // Numbers that are old are drawn quietly, with how long ago they were told, and the sign beside them says that they can be had afresh.
        let quiet = line.old.is_some();
        let ink = if quiet { theme.text_faint } else { theme.text_dim };
        // The figure is in the ink of a warning where the window is going, and in the red of a failure from nine in ten used, as the rail's levels are.
        let figure_ink = match line.level {
            _ if quiet => ink,
            Level::Ok => ink,
            Level::Warn => theme.warn,
            Level::Danger => theme.danger,
        };
        let words = div()
            .flex_none()
            .h(px(LINE))
            .flex()
            .items_center()
            .gap(px(design::XS))
            .text_size(px(WORDS))
            .child(probe::named(div().text_color(figure_ink).child(SharedString::from(limits_card::figure(line.percent, left))), {
                let name = format!("{stem}-window-0");
                move || name
            }))
            .children(line.old.clone().map(|age| div().text_color(ink).child(SharedString::from(age))));
        let sign = line.sign.then(|| limits_card::sign_small(&stem, who, line.asking, Tone::Ground, theme));
        // The card that a press opens stands over the piece: what the piece says in a tip is the card's own words, and a tip over the card would hide them.
        let card_open = self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == CARD);
        let row = div()
            .id(SharedString::from(stem.clone()))
            .flex_none()
            .h(px(LINE))
            .px(px(design::XS))
            .flex()
            .items_center()
            .gap(px(design::XS))
            .shaped(Form::Control)
            .cursor_pointer()
            .map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Ground)))
            .child(mark_of(who, theme))
            .child(probe::named(words, {
                let name = format!("{stem}-words");
                move || name
            }))
            .children(sign)
            .when(!card_open, |row| row.tooltip(limits_card::tip_of(who.to_string(), &line.said, left, theme)))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| this.open_limits_card(who, event.position(), window, cx)));
        probe::named(row, move || stem).into_any_element()
    }

    /// Opens the card of the plan of `who` over the line that was pressed (`limits_card::card_for`, the one drawing of the foot, the line under the field and the chip of the bar): the numbers, with the sign that
    /// asks again. The foot is at the window's bottom, so the card rises from the line, as the menu of the foot's own button does. A press on a line does only this: it never moves the person to another tab.
    fn open_limits_card(&mut self, who: &'static str, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        // The layer of a menu is given design points (`controls::popup_layer_from`): the pointer's place is in real ones. The card stands on the line's own top.
        let at = gpui_kit::point(gpui_kit::px(crate::scale::design(f32::from(at.x))), gpui_kit::px(crate::scale::design(f32::from(at.y)) - LINE / 2.0));
        let corner = if self.list_at_right() { gpui_kit::Anchor::BottomRight } else { gpui_kit::Anchor::BottomLeft };
        let live = std::rc::Rc::new(std::cell::Cell::new(self.theme));
        // The one way from the list to a sign-in is the card's own button: it shows where the agent asks for a sign-in and no numbers are left to show (`limits_card::card_for`).
        let this = cx.entity().downgrade();
        let door: limits_card::Door = std::rc::Rc::new(move |window: &mut Window, cx: &mut gpui_kit::App| {
            this.update(cx, |this, cx| this.sign_in_to(who, window, cx)).ok();
        });
        let popup = crate::controls::build_menu(window, cx, None, move |menu, _, _| {
            menu.min_w(px(limits_card::MENU_MIN)).max_w(px(limits_card::MENU_MAX)).item(limits_card::card_item(who.to_string(), None, Some(door.clone()), live.clone(), CARD))
        });
        self.show_tab_menu("limits-menu", None, at, popup, window, cx);
        if let Some(menu) = self.sidebar.menu.as_mut() {
            menu.rises = Some(corner);
        }
    }

    /// Opens the agent's own sign-in in a new tab, as the Agents page's `Sign in` does: the line that the catalogue has for it (with the ways that its last check remembered), run in a tab in the folder
    /// of the one that is open. Nothing is read of the agent's files and no token is touched.
    pub(super) fn sign_in_to(&mut self, who: &str, window: &mut Window, cx: &mut Context<Self>) {
        let merged = crate::catalogue::merged(&self.config);
        let Some(entry) = merged.entries.iter().find(|entry| agent_switch::same_agent(entry, who)) else { return };
        let ways = crate::catalogue::remembered_for(entry).map(|checked| checked.ways).unwrap_or_default();
        let line = entry.sign_in_line(&ways);
        self.sidebar.menu = None;
        self.open_tab_with(line, true, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::at_hand::Kind;
    use crate::limits::{Pace, Part};

    fn part(percent: u32, pace: Pace) -> Part {
        Part { percent, fill: percent as f32 / 100.0, pace, resets_in: "3h 30m".to_string(), at: "17:00".to_string() }
    }

    fn said(five: Option<u32>, week: Option<u32>, month: Option<u32>) -> Said {
        let on = |percent: Option<u32>| percent.map(|percent| part(percent, Pace::On));
        Said { five: on(five), week: on(week), month: on(month), resets: None, old: None }
    }

    /// An agent that is on, here and signed in, that has told `said`: the facts that the window would read.
    fn one(who: &'static str, tells: Tells, said: Option<Said>) -> Seen {
        Seen { who, tells, said, ask: Ask::Idle, outcome: None, signed_out: false, here: true }
    }

    fn words(lines: &[Line]) -> Vec<String> {
        lines.iter().map(|line| format!("{}: {}", line.who, line.percent)).collect()
    }

    /// How the facts of an agent stand by the rule (`at_hand::kind`).
    fn stands(seen: &Seen) -> Option<Kind> {
        at_hand::kind(&at_hand::Facts { tells: seen.tells, said: seen.said.as_ref(), ask: &seen.ask, outcome: seen.outcome.as_ref(), signed_out: seen.signed_out, here: seen.here })
    }

    /// An agent that is on and here, standing as `kind`. The match has no wildcard: a state added to `Kind` stops this from compiling until it is named here.
    fn standing_as(kind: Kind) -> Seen {
        let by_itself = one("Codex", Tells::ByItself, None);
        match kind {
            Kind::Told => Seen { said: Some(said(Some(40), Some(10), None)), ..by_itself },
            Kind::Reading => Seen { ask: Ask::Asking, ..by_itself },
            Kind::NotRead => by_itself,
            Kind::PressToRead => one("Cursor Agent", Tells::ByPress, None),
            Kind::SignIn => Seen { outcome: Some(Outcome::SignIn), ..by_itself },
            Kind::CouldNot => Seen { outcome: Some(Outcome::Could("Codex did not answer".into())), ..by_itself },
            Kind::NothingCounted => Seen { outcome: Some(Outcome::NothingCounted), ..by_itself },
        }
    }

    #[test]
    fn an_agent_that_can_only_tell_by_itself_and_told_nothing_has_no_line_and_the_strip_takes_no_room() {
        assert!(plan(&[]).is_empty());
        assert_eq!(height(0), 0.0, "nothing of the list moves for an agent that has no piece");
        assert!(plan(&[one("Claude Code", Tells::OnItsOwn, None)]).is_empty(), "Claude Code tells by what it writes: before the first turn nothing is said, and nothing is drawn");
        // A reading with no window in it (a plan that told its name and nothing else) is no line either.
        assert!(plan(&[one("Codex", Tells::ByItself, Some(said(None, None, None)))]).is_empty());
    }

    // MENDED to the new fact: the list draws numbers and nothing else, so an agent that told nothing has no line in any state it stands in. It had one (`Reading…`, `Not read yet`, a door to its sign-in)
    // that came and went as a question was answered; its Thread and its card say the state now.
    #[test]
    fn an_agent_that_told_nothing_has_no_line_whatever_state_it_is_in() {
        for kind in Kind::ALL {
            let seen = standing_as(kind);
            assert_eq!(stands(&seen), Some(kind), "the agent stands as {kind:?}");
            assert_eq!(!plan(&[seen]).is_empty(), kind == Kind::Told, "{kind:?}: a line for numbers and for no state");
        }
        let asked = |ask: Ask, outcome: Option<Outcome>, signed_out| Seen { ask, outcome, signed_out, ..one("Antigravity", Tells::ByItself, None) };
        assert!(plan(&[asked(Ask::Idle, Some(Outcome::NoPlan), false)]).is_empty(), "an account with no plan to tell has none");
        assert!(plan(&[asked(Ask::Idle, None, true)]).is_empty(), "an agent that the window knows asks for a sign-in has none: its card has the door");
        assert!(plan(&[Seen { here: false, ..asked(Ask::Idle, None, false) }]).is_empty(), "nor has an agent whose program is not here");
    }

    #[test]
    fn a_failed_read_keeps_the_numbers_that_the_agent_told_and_does_not_replace_them_with_the_failure() {
        let old = Said { old: Some("as of 12m ago".into()), ..said(Some(40), Some(10), None) };
        let failed = Seen { outcome: Some(Outcome::Could("Antigravity did not answer".into())), ..one("Antigravity", Tells::ByItself, Some(old)) };
        let lines = plan(&[failed]);
        assert_eq!(words(&lines), ["Antigravity: 40"]);
        assert_eq!(lines[0].old.as_deref(), Some("12m ago"), "with the age that they are, said alone: the piece has the figure before it");
        assert!(lines[0].sign, "and the sign that gets them afresh");
        let fresh = plan(&[one("Antigravity", Tells::ByItself, Some(said(Some(40), None, None)))]);
        assert!(!fresh[0].sign && fresh[0].old.is_none(), "numbers that are fresh need no sign on the line");
        let claude = plan(&[one("Claude Code", Tells::OnItsOwn, Some(Said { old: Some("as of 20m ago".into()), ..said(Some(40), None, None) }))]);
        assert!(!claude[0].sign, "and Claude Code is not asked, however old what it told");
    }

    // MENDED to the new fact: the two agents that told nothing used to follow the numbers with a line of words each (`Not read yet`, `Press to read`); the list draws numbers and nothing else.
    #[test]
    fn the_agent_that_presses_most_comes_first_and_an_agent_that_told_nothing_has_no_line() {
        let seen = [
            one("Claude Code", Tells::OnItsOwn, Some(said(Some(20), Some(40), None))),
            one("Codex", Tells::ByItself, Some(said(Some(85), Some(10), Some(5)))),
            one("Antigravity", Tells::ByItself, None),
            one("Cursor Agent", Tells::ByPress, None),
        ];
        let lines = plan(&seen);
        assert_eq!(words(&lines), ["Codex: 85", "Claude Code: 40"], "the figure of an agent is the window of it that presses most: the week's 40 for Claude Code, whose 5 hours are at 20");
        assert_eq!(lines[0].level, Level::Warn, "85 is going: its figure is in the ink of a warning");
        assert_eq!(lines[1].level, Level::Ok);
        let windows = |line: &Line| limits_card::window_lines(&line.said, false).len();
        assert_eq!((windows(&lines[0]), windows(&lines[1])), (3, 2), "the tooltip says a line for each window that the agent told: Codex told three, Claude Code two");
    }

    #[test]
    fn two_agents_that_press_alike_keep_the_order_they_came_in() {
        let told = [one("Claude Code", Tells::OnItsOwn, Some(said(Some(30), None, None))), one("Codex", Tells::ByItself, Some(said(Some(30), None, None)))];
        assert_eq!(words(&plan(&told)), ["Claude Code: 30", "Codex: 30"]);
        let swapped = [told[1].clone(), told[0].clone()];
        assert_eq!(words(&plan(&swapped)), ["Codex: 30", "Claude Code: 30"]);
    }

    #[test]
    fn a_window_that_goes_faster_than_its_time_is_a_warning_at_any_figure() {
        let over = Said { five: Some(part(20, Pace::Over)), ..said(None, Some(10), None) };
        let lines = plan(&[one("Claude Code", Tells::OnItsOwn, Some(over))]);
        assert_eq!(lines[0].level, Level::Warn);
        assert_eq!(lines[0].percent, 20);
        // It warns where another window is more used: the figure is the tightest window's, and the warning is the plan's.
        let beside = Said { five: Some(part(20, Pace::Over)), ..said(None, Some(50), None) };
        let lines = plan(&[one("Claude Code", Tells::OnItsOwn, Some(beside))]);
        assert_eq!((lines[0].percent, lines[0].level), (50, Level::Warn));
    }

    #[test]
    fn from_nine_in_ten_used_the_plan_is_in_danger_as_the_rail_says_and_the_figure_is_the_one_that_presses_most() {
        let full = plan(&[one("Codex", Tells::ByItself, Some(said(Some(95), Some(10), None)))]);
        assert_eq!((full[0].percent, full[0].level), (95, Level::Danger));
        let going = plan(&[one("Codex", Tells::ByItself, Some(said(Some(89), Some(10), None)))]);
        assert_eq!((going[0].percent, going[0].level), (89, Level::Warn), "one under nine in ten is still only going");
    }

    #[test]
    fn the_window_looks_at_the_agents_of_its_list_in_the_order_they_are_listed_and_leaves_out_the_ones_that_are_off() {
        let on = vec![("Codex".to_string(), false), ("Claude Code".to_string(), false), ("Antigravity".to_string(), true)];
        let seen = seen(&on);
        let names: Vec<(&str, bool)> = seen.iter().map(|one| (one.who, one.signed_out)).collect();
        assert_eq!(names, [("Claude Code", false), ("Codex", false), ("Antigravity", true)], "the tellers' order, not the list's; omp, Grok and Cursor Agent are off, so no line");
        assert!(seen.iter().all(|one| one.said.is_none()), "nothing was told in this test");
    }

    #[test]
    fn the_strip_is_as_tall_as_its_rows_and_the_figure_says_used_or_left_as_the_bars_do() {
        assert_eq!(height(2), height(1) + LINE);
        assert_eq!(limits_card::figure(62, false), "62%");
        assert_eq!(limits_card::figure(62, true), "38% left");
        assert_eq!(limits_card::figure(100, true), "0% left");
        assert_eq!(limits_card::figure(130, true), "0% left", "a figure over a hundred never goes below nothing left");
    }

    #[test]
    fn the_pieces_stand_in_one_row_and_one_goes_to_the_next_only_where_there_is_no_room_for_it() {
        let none: [f32; 0] = [];
        assert!(rows(&none, 100.0).is_empty(), "no piece, no row");
        assert_eq!(rows(&[30.0], 100.0), [1]);
        assert_eq!(rows(&[30.0, 30.0], 100.0), [2]);
        // Three of 30 with a gap between them are 60 + 2 gaps wide: they stand together where the row has that, and the last begins a row where it has a point less.
        let three = 90.0 + 2.0 * GAP;
        assert_eq!(rows(&[30.0, 30.0, 30.0], three), [3]);
        assert_eq!(rows(&[30.0, 30.0, 30.0], three - 0.5), [2, 1]);
        // A piece that is wider than a whole row stands alone on one, and the pieces keep their order.
        assert_eq!(rows(&[130.0, 30.0], 100.0), [1, 1]);
        assert_eq!(rows(&[30.0, 130.0, 30.0], 100.0), [1, 1, 1]);
    }

    /// Whatever the pieces and the room: every piece is on a row, in order, and a row that has more than one piece has room for all of them.
    #[test]
    fn every_piece_is_on_a_row_and_no_row_of_more_than_one_is_wider_than_the_room() {
        let sets: [&[f32]; 5] = [&[44.0, 44.0, 44.0, 44.0], &[44.0, 100.0, 44.0], &[60.0, 60.0, 60.0], &[44.0], &[44.0, 44.0, 120.0, 44.0, 44.0, 44.0]];
        for widths in sets {
            for room in [60.0, 100.0, 172.0, 210.0, 400.0] {
                let rows = rows(widths, room);
                assert_eq!(rows.iter().sum::<usize>(), widths.len(), "{widths:?} in {room}: every piece is on a row");
                let mut at = 0;
                for count in rows {
                    let row = &widths[at..at + count];
                    at += count;
                    let wide = row.iter().sum::<f32>() + GAP * (count - 1) as f32;
                    assert!(count == 1 || wide <= room, "{widths:?} in {room}: a row of {count} is {wide} wide");
                }
            }
        }
    }

    // MENDED to the new fact: the Thread says a state that holds; `Reading…` and `Not read yet` are the moment before the first answer, which may be that there is no plan, and nobody says them.
    /// The list and the line under the field of a Thread say the plan of its agent between them: the numbers by the list, and every other state that holds by the Thread. Never both (a plan said twice), never
    /// neither (a state that nobody says), for each state that an agent that is on can stand as, except the two before the first answer, which nobody says.
    #[test]
    fn the_list_says_numbers_and_the_thread_says_every_other_state_that_holds_never_both_and_never_neither() {
        for kind in Kind::ALL {
            let seen = standing_as(kind);
            assert_eq!(stands(&seen), Some(kind), "the agent stands as {kind:?}");
            let lines = plan(std::slice::from_ref(&seen));
            assert_eq!(lines.len(), usize::from(at_hand::listed(kind)), "{kind:?}: the rule says whether the list has a line");
            let on = (seen.who.to_string(), false);
            let here = here_for(seen.who, &lines, Some(&on));
            assert_eq!(here.in_list, !lines.is_empty(), "{kind:?}: the Thread leaves its line out exactly where the list has one");
            assert_eq!(here.in_list || here.thread_says(kind), kind.holds(), "{kind:?}: the list says it {}, the Thread says it {}", here.in_list, here.thread_says(kind));
            assert!(!(here.in_list && here.thread_says(kind)), "{kind:?}: a plan is never said twice");
            // Where the list is not there (turned off, too narrow, another computer's window) every state that holds is the Thread's.
            let alone = here_for(seen.who, &[], Some(&on));
            assert!(!alone.in_list && alone.thread_says(kind) == kind.holds(), "{kind:?}: with no list the Thread says it if it holds");
        }
    }

    #[test]
    fn what_the_window_tells_a_thread_is_whether_its_agent_has_a_line_whether_it_asks_for_a_sign_in_and_whether_it_is_on() {
        let lines = plan(&[one("Codex", Tells::ByItself, Some(said(Some(30), None, None)))]);
        let codex = ("Codex".to_string(), false);
        assert_eq!(here_for("Codex", &lines, Some(&codex)), at_hand::Here { in_list: true, signed_out: false, on: true });
        assert!(!here_for("Claude Code", &lines, Some(&("Claude Code".to_string(), true))).in_list, "a line of another agent is not its line");
        assert!(here_for("Claude Code", &lines, Some(&("Claude Code".to_string(), true))).signed_out, "the window knows that it asks for a sign-in");
        assert_eq!(here_for("Codex", &[], None), at_hand::Here { in_list: false, signed_out: false, on: false }, "an agent that is off is not on");
    }

    /// What can happen to one agent that is on: a question goes out and comes to something, the person switches it off or on, its numbers are void (the account is another, or every window it told is past
    /// its reset), and the window hears that it asks for a sign-in or that it does not.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Step {
        Asked,
        NoPlan,
        SignIn,
        CouldNot,
        NothingCounted,
        Told,
        SwitchedOff,
        SwitchedOn,
        NumbersVoid,
        HearsSignedOut,
        HearsSignedIn,
    }

    const STEPS: [Step; 11] = [
        Step::Asked,
        Step::NoPlan,
        Step::SignIn,
        Step::CouldNot,
        Step::NothingCounted,
        Step::Told,
        Step::SwitchedOff,
        Step::SwitchedOn,
        Step::NumbersVoid,
        Step::HearsSignedOut,
        Step::HearsSignedIn,
    ];

    /// What the window knows of one agent, changed by each step as the window's own memory is (`at_hand::note`, `limits::said_for`, `agents_on`).
    #[derive(Clone)]
    struct Agent {
        on: bool,
        said: Option<Said>,
        ask: Ask,
        outcome: Option<Outcome>,
        signed_out: bool,
    }

    impl Agent {
        fn ended(&mut self, outcome: Outcome) {
            self.ask = Ask::Idle;
            self.outcome = Some(outcome);
        }

        fn after(&self, step: Step) -> Agent {
            let mut next = self.clone();
            match step {
                Step::Asked => next.ask = Ask::Asking,
                Step::NoPlan => next.ended(Outcome::NoPlan),
                Step::SignIn => next.ended(Outcome::SignIn),
                Step::CouldNot => next.ended(Outcome::Could("Codex did not answer".into())),
                Step::NothingCounted => next.ended(Outcome::NothingCounted),
                Step::Told => {
                    next.ended(Outcome::Told);
                    next.said = Some(said(Some(40), Some(10), None));
                }
                Step::SwitchedOff => next.on = false,
                Step::SwitchedOn => next.on = true,
                Step::NumbersVoid => {
                    next.said = None;
                    next.outcome = None;
                    next.ask = Ask::Idle;
                }
                Step::HearsSignedOut => next.signed_out = true,
                Step::HearsSignedIn => next.signed_out = false,
            }
            next
        }

        /// The lines that the list has for it: none where it is switched off (the list has only the agents that are on).
        fn lines(&self) -> Vec<Line> {
            if !self.on {
                return Vec::new();
            }
            plan(&[Seen { who: "Codex", tells: Tells::ByItself, said: self.said.clone(), ask: self.ask.clone(), outcome: self.outcome.clone(), signed_out: self.signed_out, here: true }])
        }
    }

    /// Every order of up to `depth` steps from `before`: after each step the list has a line for numbers and for nothing else, and a line goes only where the agent is switched off or its numbers are void.
    /// How many orders were looked at is counted into `looked`.
    fn walk(before: &Agent, depth: usize, path: &mut Vec<Step>, looked: &mut usize) {
        if depth == 0 {
            return;
        }
        let was = before.lines().len();
        for step in STEPS {
            let after = before.after(step);
            path.push(step);
            let now = after.lines().len();
            assert_eq!(now, usize::from(after.on && after.said.is_some()), "a line is numbers and nothing else: {path:?}");
            let may_go = matches!(step, Step::SwitchedOff | Step::NumbersVoid);
            assert!(now >= was || may_go, "a line went by itself: {path:?}");
            assert!(height(now) >= height(was) || may_go, "the strip got shorter by itself: {path:?}");
            *looked += 1;
            walk(&after, depth - 1, path, looked);
            path.pop();
        }
    }

    /// Nothing comes to the list and goes again as questions are answered: whatever order the answers come in, the set of lines only grows, except where the agent is switched off or its numbers are void. This
    /// fails for any state that is drawn on the list and then replaced by another answer (`Reading…` that ends in no plan, a door that ends in numbers that are not there).
    #[test]
    fn nothing_appears_on_the_list_and_goes_again_whatever_order_the_answers_come_in() {
        let start = Agent { on: true, said: None, ask: Ask::Idle, outcome: None, signed_out: false };
        let mut looked = 0;
        walk(&start, 4, &mut Vec::new(), &mut looked);
        assert_eq!(looked, (1..=4).map(|depth| STEPS.len().pow(depth)).sum::<usize>(), "every order of up to four steps was looked at");
    }
}
