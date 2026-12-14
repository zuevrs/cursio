//! The limits at the foot of the tab list (b2837, `research120`): ONE quiet line for each agent that is switched on and can tell its plan (`limits::at_hand::TELLERS`), between the rows of the tabs
//! and the foot's buttons, in the state it is in. Where the agent has told, the line is the agent's flat mark, a thin meter of the window that presses most, and the words of the two windows that press most
//! (`5h 62% · Week 38%`), the most used first; numbers that are old are drawn quietly with their age after them, and stay where a question did not come back with new ones. Where it has told nothing the
//! line says how the agent stands in the place where the numbers will stand (`Reading…`, `Not read yet`, `Press to read`, `Could not read`, `Nothing used yet`) with the sign that asks again on the line, and
//! for an agent that asks for a sign-in the line is the door to it: the agent's own sign-in in a new tab. Where two lines or more stand so, each says its agent's name before its state (`Codex: Not read yet`):
//! the same words would stand twice and only the small mark would tell the lines apart (`names_its_agent`). An agent that has no plan to tell, or whose program is not here, has no line. It is the line
//! under the field of a Thread (`chat_ui/limits_strip.rs`) for the whole list: exactly one of the two says the plan of the Thread's agent (`limits_here`), and both read what the card, the rail and the Thread
//! read (`limits::said_for`, `limits::at_hand::kind_of`), so they hold no number that the card does not. A press on a line opens that card (`controls::limits_card::card_for`) over it.
//!
//! WHEN IT IS THERE is a rule as plain data (`plan`, `limits::at_hand::kind`), so that every case is tested without a window: for each agent that the window's list has (switched on, here, with a card of
//! ours), never where the person turned it off (`limits_in_list`), and one line at most for each of the six agents whose plans can be read. The strip is as tall as its lines (`height`) and takes nothing
//! where it is not there, so nothing of the list moves for an agent that has no line.
//!
//! The figure of a window that is going (from three in four used, or faster than its time) is in the ink of a warning, the words' pair (`warn`), never a dot's token; the meter is a fill and takes the
//! token of the rail's level, as every meter does.

use super::sidebar::FOOT_SIDE;
use super::*;
use crate::chrome_buttons;
use crate::controls::limits_card;
use crate::design::{self, Tone};
use crate::design::{Form, Shaped};
use crate::limits::at_hand::{self, Kind, Outcome, Tells};
use crate::limits::{self, Ask, Part, Said};
use crate::rail::Level;
use gpui_kit::component::menu::PopupMenu;

/// How many windows a line names: the two that press most. The card that a press opens has all of them.
const NAMED: usize = 2;

/// How tall a line is, and the room kept over the first one so that the strip does not touch the last row of the list.
pub(super) const LINE: f32 = 22.0;
pub(super) const TOP: f32 = 4.0;
/// How wide the meter is and how thick: a thin pill, the thickness of the rail's meters. The words have what is left of the row; a window of them that does not fit (the narrowest column, with the
/// bars saying what is left) wraps under the first and is clipped by the row, so that a line never reaches out of its column and a window is never cut in the middle.
const METER: f32 = 32.0;
const METER_THICK: f32 = 4.0;
/// The size of the words of a line: the size of the small words of the list's rows.
pub(super) const WORDS: f32 = 11.5;
/// What the parts of the card that a line opens are named from: `limits-menu-head`, `limits-menu-0`, `limits-menu-refresh`.
const CARD: &str = "limits-menu";

/// One window a line names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Piece {
    /// The window's short name: `5h`, `Week` or `Month`.
    pub label: &'static str,
    /// How much of it is used, in whole per cent as the card says it.
    pub percent: u32,
    /// How it stands, by the rail's own levels: a figure at `Warn` or `Danger` is drawn in the ink of a warning.
    pub level: Level,
}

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

/// One line of the strip: an agent, how it stands, and where it told, the windows of it that press most and the window the meter draws.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Line {
    pub who: &'static str,
    pub kind: Kind,
    /// The windows it names, the most used first (the first is the meter's); none for a line that has no numbers.
    pub pieces: Vec<Piece>,
    /// The window that presses most, for the meter; none for a line that has no numbers.
    pub meter: Option<Part>,
    /// What resting the pointer on the line says: each window with what is left of it and when it resets (`limits::left_tip`), or what stands in the way (`limits_card::state_hint`).
    pub tip: String,
    /// What the agent told is old (`as of 12m ago`): its numbers are drawn quietly and the age stands after them.
    pub old: Option<String>,
    /// The sign that asks again stands on the line: the agent can be asked and a read would tell what the line does not (words of a state, numbers that are old).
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

/// The rule: the lines of the strip for what the window knows of its agents. The lines with numbers come first, the agent that presses most first, and one that presses as much as another after it in the
/// order it came in; the lines that have none follow, in the order the agents are listed. An agent that has no plan to tell, or whose program is not here, has no line, and neither has one that told no window.
pub(super) fn plan(seen: &[Seen]) -> Vec<Line> {
    let (mut told, mut stated) = (Vec::new(), Vec::new());
    for one in seen {
        let facts = at_hand::Facts { tells: one.tells, said: one.said.as_ref(), ask: &one.ask, outcome: one.outcome.as_ref(), signed_out: one.signed_out, here: one.here };
        let Some(kind) = at_hand::kind(&facts) else { continue };
        let asking = one.ask == Ask::Asking;
        match (kind, one.said.as_ref()) {
            (Kind::Told, Some(said)) => {
                let windows = limits_card::pressing(said, NAMED);
                let Some(meter) = windows.first().map(|&(_, part)| part.clone()) else { continue };
                let Some(tip) = limits::left_tip(said) else { continue };
                let pieces = windows.iter().map(|&(label, part)| Piece { label, percent: part.percent, level: Level::of(part) }).collect();
                let sign = one.tells != Tells::OnItsOwn && said.old.is_some();
                told.push(Line { who: one.who, kind, pieces, meter: Some(meter), tip, old: said.old.clone(), sign, asking });
            }
            (Kind::Told, None) => {}
            (kind, _) => {
                let sign = one.tells != Tells::OnItsOwn && kind != Kind::SignIn;
                stated.push(Line { who: one.who, kind, pieces: Vec::new(), meter: None, tip: limits_card::state_hint(one.who, kind), old: None, sign, asking });
            }
        }
    }
    // The sort is stable, so a tie keeps the order that the agents came in.
    told.sort_by_key(|line| std::cmp::Reverse(line.pieces[0].percent));
    told.extend(stated);
    told
}

/// Whether the lines that have no numbers say their agent's name: where two or more stand so their words are the same (`Not read yet` twice) and the small mark alone would tell them apart. A line of
/// words that stands by itself has no twin, and the lines that have numbers are told apart by their meters and their figures.
pub(super) fn names_its_agent(lines: &[Line]) -> bool {
    lines.iter().filter(|line| line.kind != Kind::Told).count() > 1
}

/// What a line that has no numbers says: the words of how its agent stands, and before them the agent's name where `named` (`names_its_agent`).
pub(super) fn state_text(who: &str, kind: Kind, named: bool) -> String {
    let said = limits_card::state_words(kind);
    if named { tr_f!("{agent}: {said}", agent = who, said = said) } else { said.to_string() }
}

/// How tall the strip is for `lines` lines of it: nothing where there are none.
pub(super) fn height(lines: usize) -> f32 {
    if lines == 0 { 0.0 } else { TOP + lines as f32 * LINE }
}

/// The figure of a window as the bars say it: what is used, or what is left where the person asked the bars to say that (`limits_left`). The rule above goes by what is used.
pub(super) fn figure(piece: &Piece, left: bool) -> String {
    if left { tr_f!("{percent}% left", percent = 100u32.saturating_sub(piece.percent)) } else { format!("{}%", piece.percent) }
}

/// The agent's mark, flat and quiet as the marks of the list are: its logo in the ink of the small words, or its letters where it has no logo.
pub(super) fn mark_of(who: &str, theme: Theme) -> gpui_kit::AnyElement {
    match crate::mark::auto_logo(who) {
        Some(path) => glyph(path, crate::controls::ICON_SMALL, theme.text_dim).into_any_element(),
        None => div().flex_none().text_size(px(WORDS)).text_color(theme.text_dim).child(SharedString::from(rail::monogram(who))).into_any_element(),
    }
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
        let in_list = self.list_says_limits() && self.limit_lines_of(&on).iter().any(|line| crate::agents::same_agent(line.who, who));
        at_hand::Here { in_list, signed_out: mine.is_some_and(|(_, out)| *out), on: mine.is_some() }
    }

    /// The strip over the foot: a line for each of `lines`, named `side-limits` and, for each agent, `side-limits-AGENT`, with `-meter`, `-words`, `-window-N` and `-refresh` of it. None where there is no line,
    /// and then no name is left behind.
    pub(super) fn list_limits_strip(&self, lines: &[Line], cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if lines.is_empty() {
            return None;
        }
        let left = limits::showing_left();
        let named = names_its_agent(lines);
        let rows: Vec<gpui_kit::AnyElement> = lines.iter().map(|line| self.limits_line(line, left, named, cx)).collect();
        let strip = div().flex_none().w_full().px(px(FOOT_SIDE)).pt(px(TOP)).flex().flex_col().children(rows);
        Some(probe::named(strip, || "side-limits".to_string()).into_any_element())
    }

    /// One line of the strip: the mark, the meter and the words of what the agent told, or the words of the state it is in (with the agent's name before them where `named`), and the sign that asks
    /// again where the line has one.
    fn limits_line(&self, line: &Line, left: bool, named: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (who, kind) = (line.who, line.kind);
        let stem = format!("side-limits-{}", probe::slug(who, || "agent".to_string()));
        // Numbers that are old are drawn quietly, with the time that they are from, and the sign beside them says that they can be had afresh.
        let quiet = line.old.is_some();
        let ink = if quiet { theme.text_faint } else { theme.text_dim };
        let meter = line.meter.as_ref().map(|part| {
            let name = format!("{stem}-meter");
            probe::named(limits_card::meter(part, Some(METER), METER_THICK, Tone::Ground, &theme).when(quiet, |meter| meter.opacity(0.5)), move || name)
        });
        // One row of the height of a line, clipped: a window that does not fit wraps to a row of its own below and is not seen (its words are in the tooltip).
        let mut words = div().flex_1().min_w_0().h(px(LINE)).overflow_hidden().flex().flex_wrap().items_center().text_size(px(WORDS));
        if kind == Kind::Told {
            for (at, piece) in line.pieces.iter().enumerate() {
                // The figure is in the ink of a warning where the window is going; the name of the window stays quiet.
                let figure_ink = if piece.level == Level::Ok || quiet { ink } else { theme.warn };
                words = words.child(probe::named(
                    div()
                        .flex_none()
                        .h(px(LINE))
                        .flex()
                        .items_center()
                        .gap(px(design::XS))
                        .when(at > 0, |this| this.pl(px(design::SM)).child(div().text_color(ink).child("\u{b7}")))
                        .child(div().text_color(ink).child(piece.label))
                        .child(div().text_color(figure_ink).child(SharedString::from(figure(piece, left)))),
                    {
                        let name = format!("{stem}-window-{at}");
                        move || name
                    },
                ));
            }
            if let Some(old) = &line.old {
                words = words.child(div().flex_none().h(px(LINE)).flex().items_center().pl(px(design::SM)).text_color(ink).child(SharedString::from(old.clone())));
            }
        } else {
            // A door reads as one: its words are in the ink of the text, and the others' are quiet. With the agent's name before them they can be longer than the column: they end in an ellipsis there, and the
            // tip has all of them.
            let ink = if kind == Kind::SignIn { theme.text } else { ink };
            let said = SharedString::from(state_text(who, kind, named));
            words = words.child(div().max_w_full().min_w_0().h(px(LINE)).flex().items_center().text_color(ink).child(div().min_w_0().truncate().child(said)));
        }
        let sign = line.sign.then(|| limits_card::sign_small(&stem, who, line.asking, Tone::Ground, theme));
        // The card that a press opens stands over the line: what the line says in a tip is the card's own words, and a tip over the card would hide them.
        let card_open = self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == CARD);
        let row = div()
            .id(SharedString::from(stem.clone()))
            .w_full()
            .h(px(LINE))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .shaped(Form::Control)
            .cursor_pointer()
            .map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Ground)))
            .child(mark_of(who, theme))
            .children(meter)
            .child(probe::named(words, {
                let name = format!("{stem}-words");
                move || name
            }))
            .children(sign)
            .when(!card_open, |row| row.tooltip(widgets::tip_with(who.to_string(), line.tip.clone(), theme)))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| this.press_limits_line(who, kind, event.position(), window, cx)));
        probe::named(row, move || stem).into_any_element()
    }

    /// A press on a line: the agent that asks for a sign-in has its own sign-in opened in a new tab (the line is the door), and for any other the card of its plan opens over the line.
    fn press_limits_line(&mut self, who: &'static str, kind: Kind, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        if kind == Kind::SignIn {
            self.sign_in_to(who, window, cx);
        } else {
            self.open_limits_card(who, at, window, cx);
        }
    }

    /// Opens the card of the plan of `who` over the line that was pressed (`limits_card::card_for`, the one drawing of the foot, the line under the field and the chip of the bar): the numbers where the agent told
    /// them, and where it has not the state in words, with the sign that asks again. The foot is at the window's bottom, so the card rises from the line, as the menu of the foot's own button does.
    fn open_limits_card(&mut self, who: &'static str, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        // The layer of a menu is given design points (`controls::popup_layer_from`): the pointer's place is in real ones. The card stands on the line's own top.
        let at = gpui_kit::point(gpui_kit::px(crate::scale::design(f32::from(at.x))), gpui_kit::px(crate::scale::design(f32::from(at.y)) - LINE / 2.0));
        let corner = if self.list_at_right() { gpui_kit::Anchor::BottomRight } else { gpui_kit::Anchor::BottomLeft };
        let live = std::rc::Rc::new(std::cell::Cell::new(self.theme));
        // The card's own sign can find that the agent asks for a sign-in; the card then has the door to it, which is what the line of that agent is.
        let this = cx.entity().downgrade();
        let door: limits_card::Door = std::rc::Rc::new(move |window: &mut Window, cx: &mut gpui_kit::App| {
            this.update(cx, |this, cx| this.sign_in_to(who, window, cx)).ok();
        });
        let popup = PopupMenu::build(window, cx, move |menu, _, _| {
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
    use crate::limits::Pace;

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
        lines
            .iter()
            .map(|line| {
                if line.kind == Kind::Told {
                    format!("{}: {}", line.who, line.pieces.iter().map(|piece| format!("{} {}", piece.label, piece.percent)).collect::<Vec<_>>().join(" / "))
                } else {
                    format!("{}: {:?}", line.who, line.kind)
                }
            })
            .collect()
    }

    #[test]
    fn an_agent_that_can_only_tell_by_itself_and_told_nothing_has_no_line_and_the_strip_takes_no_room() {
        assert!(plan(&[]).is_empty());
        assert_eq!(height(0), 0.0, "nothing of the list moves for an agent that has no line");
        assert!(plan(&[one("Claude Code", Tells::OnItsOwn, None)]).is_empty(), "Claude Code tells by what it writes: before the first turn nothing is said, and nothing is drawn");
        // A reading with no window in it (a plan that told its name and nothing else) is no line either.
        assert!(plan(&[one("Codex", Tells::ByItself, Some(said(None, None, None)))]).is_empty());
    }

    #[test]
    fn an_agent_that_is_on_and_can_be_asked_has_its_line_in_the_state_it_is_in() {
        let asked = |tells, ask: Ask, outcome: Option<Outcome>, signed_out| Seen { ask, outcome, signed_out, ..one("Antigravity", tells, None) };
        let state = |seen: Seen| plan(&[seen]).first().map(|line| line.kind);
        assert_eq!(state(asked(Tells::ByItself, Ask::Idle, None, false)), Some(Kind::NotRead));
        assert_eq!(state(asked(Tells::ByItself, Ask::Asking, None, false)), Some(Kind::Reading));
        assert_eq!(state(asked(Tells::ByPress, Ask::Idle, None, false)), Some(Kind::PressToRead));
        assert_eq!(state(asked(Tells::ByItself, Ask::Idle, None, true)), Some(Kind::SignIn));
        assert_eq!(state(asked(Tells::ByItself, Ask::Idle, Some(Outcome::Could("Antigravity did not answer".into())), false)), Some(Kind::CouldNot));
        assert_eq!(state(asked(Tells::ByItself, Ask::Idle, Some(Outcome::NothingCounted), false)), Some(Kind::NothingCounted));
        assert_eq!(state(asked(Tells::ByItself, Ask::Idle, Some(Outcome::NoPlan), false)), None, "an account with no plan to tell has no line");
        assert_eq!(state(Seen { here: false, ..asked(Tells::ByItself, Ask::Idle, None, false) }), None, "nor has an agent whose program is not here");
    }

    #[test]
    fn a_line_with_no_numbers_has_the_sign_that_asks_again_unless_it_is_the_door_to_a_sign_in() {
        let lines = plan(&[
            one("Codex", Tells::ByItself, None),
            Seen { signed_out: true, ..one("Antigravity", Tells::ByItself, None) },
            one("Cursor Agent", Tells::ByPress, None),
            Seen { signed_out: true, ..one("Claude Code", Tells::OnItsOwn, None) },
        ]);
        let signs: Vec<(&str, bool)> = lines.iter().map(|line| (line.who, line.sign)).collect();
        assert_eq!(signs, [("Codex", true), ("Antigravity", false), ("Cursor Agent", true), ("Claude Code", false)], "the door has none, and an agent that is never asked has none");
    }

    #[test]
    fn a_failed_read_keeps_the_numbers_that_the_agent_told_and_does_not_replace_them_with_the_failure() {
        let old = Said { old: Some("as of 12m ago".into()), ..said(Some(40), Some(10), None) };
        let failed = Seen { outcome: Some(Outcome::Could("Antigravity did not answer".into())), ..one("Antigravity", Tells::ByItself, Some(old)) };
        let lines = plan(&[failed]);
        assert_eq!(words(&lines), ["Antigravity: 5h 40 / Week 10"]);
        assert_eq!(lines[0].old.as_deref(), Some("as of 12m ago"), "with the age that they are");
        assert!(lines[0].sign, "and the sign that gets them afresh");
        let fresh = plan(&[one("Antigravity", Tells::ByItself, Some(said(Some(40), None, None)))]);
        assert!(!fresh[0].sign && fresh[0].old.is_none(), "numbers that are fresh need no sign on the line");
        let claude = plan(&[one("Claude Code", Tells::OnItsOwn, Some(Said { old: Some("as of 20m ago".into()), ..said(Some(40), None, None) }))]);
        assert!(!claude[0].sign, "and Claude Code is not asked, however old what it told");
    }

    #[test]
    fn the_lines_with_numbers_come_first_the_agent_that_presses_most_first_and_the_others_follow_in_the_order_listed() {
        let seen = [
            one("Claude Code", Tells::OnItsOwn, Some(said(Some(20), Some(40), None))),
            one("Codex", Tells::ByItself, Some(said(Some(85), Some(10), Some(5)))),
            one("Antigravity", Tells::ByItself, None),
            one("Cursor Agent", Tells::ByPress, None),
        ];
        let lines = plan(&seen);
        assert_eq!(words(&lines), ["Codex: 5h 85 / Week 10", "Claude Code: Week 40 / 5h 20", "Antigravity: NotRead", "Cursor Agent: PressToRead"]);
        assert_eq!(lines[0].pieces[0].level, Level::Warn, "85 is going: its figure is in the ink of a warning");
        assert_eq!(lines[1].pieces.iter().map(|piece| piece.level).collect::<Vec<_>>(), [Level::Ok, Level::Ok]);
        assert_eq!(lines[0].meter.as_ref().map(|meter| meter.percent), Some(85), "the meter is the window that presses most");
        assert!(!lines[0].tip.is_empty() && !lines[2].tip.is_empty(), "the tooltip says each window with what is left of it, or what stands in the way");
    }

    #[test]
    fn two_agents_that_press_alike_keep_the_order_they_came_in() {
        let told = [one("Claude Code", Tells::OnItsOwn, Some(said(Some(30), None, None))), one("Codex", Tells::ByItself, Some(said(Some(30), None, None)))];
        assert_eq!(words(&plan(&told)), ["Claude Code: 5h 30", "Codex: 5h 30"]);
        let swapped = [told[1].clone(), told[0].clone()];
        assert_eq!(words(&plan(&swapped)), ["Codex: 5h 30", "Claude Code: 5h 30"]);
    }

    #[test]
    fn lines_that_have_no_numbers_name_their_agent_where_two_or_more_stand_so_and_not_otherwise() {
        let told = one("Codex", Tells::ByItself, Some(said(Some(40), None, None)));
        let asked = |who: &'static str| one(who, Tells::ByItself, None);
        let pressed = one("Cursor Agent", Tells::ByPress, None);
        let door = Seen { signed_out: true, ..asked("Antigravity") };
        let named = |seen: &[Seen]| names_its_agent(&plan(seen));
        assert!(!named(&[]), "no line, no name");
        assert!(!named(&[told.clone()]), "numbers are told apart by their meters and figures");
        assert!(!named(&[told.clone(), asked("Antigravity")]), "a line of words that stands alone has no twin");
        assert!(named(&[asked("Antigravity"), pressed.clone()]), "two lines of words are told apart by their names");
        assert!(named(&[told, door, pressed]), "a door is a line of words too, and a line of numbers beside them does not change that");
    }

    #[test]
    fn the_words_of_a_line_that_has_no_numbers_are_those_of_its_state_with_the_agent_before_them_where_it_is_named() {
        for kind in [Kind::Reading, Kind::NotRead, Kind::PressToRead, Kind::SignIn, Kind::CouldNot, Kind::NothingCounted] {
            let state = limits_card::state_words(kind);
            assert_eq!(state_text("Codex", kind, false), state, "alone, only the state: {kind:?}");
            let named = state_text("Codex", kind, true);
            assert!(named.starts_with("Codex") && named.ends_with(state) && named.len() > state.len(), "the agent, then the state: {named}");
        }
    }

    #[test]
    fn a_window_that_goes_faster_than_its_time_is_a_warning_at_any_figure() {
        let over = Said { five: Some(part(20, Pace::Over)), ..said(None, Some(10), None) };
        let lines = plan(&[one("Claude Code", Tells::OnItsOwn, Some(over))]);
        assert_eq!(lines[0].pieces[0].level, Level::Warn);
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
    fn the_strip_is_as_tall_as_its_lines_and_the_figure_says_used_or_left_as_the_bars_do() {
        assert_eq!(height(2), height(1) + LINE);
        let piece = Piece { label: "5h", percent: 62, level: Level::Ok };
        assert_eq!(figure(&piece, false), "62%");
        assert_eq!(figure(&piece, true), "38% left");
        assert_eq!(figure(&Piece { percent: 100, ..piece.clone() }, true), "0% left");
        assert_eq!(figure(&Piece { percent: 130, ..piece }, true), "0% left", "a figure over a hundred never goes below nothing left");
    }
}
