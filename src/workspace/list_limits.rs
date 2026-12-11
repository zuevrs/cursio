//! The limits at the foot of the tab list (b2837, `research120`): ONE quiet line for each agent whose plan Cursio reads and that has told how much of it is used, between the rows of the tabs and the
//! foot's buttons: the agent's flat mark, a thin meter of the window that presses most, and the words of the two windows that press most (`5h 62% · Week 38%`), the most used first. It is the line
//! under the field of a Thread (`chat_ui/limits_strip.rs`) for the whole list: it reads what the card, the rail and the Thread read (`limits::said_for`, which the window keeps reading whether or not
//! a panel is open: `card_follow`), so it holds no number that the card does not, and a press on a line opens Usage and limits, which has the card.
//!
//! WHEN IT IS THERE is a rule as plain data (`plan`), so that every case is tested without a window: never for an agent that told nothing (an agent with no limits to read, a file that cannot be
//! read, every window reset), never where the person turned it off (`limits_in_list`), and one line at most for each of the two agents whose plans are read. The strip is as tall as its lines
//! (`height`) and takes nothing where it is not there, so nothing of the list moves for an agent that has not told.
//!
//! The figure of a window that is going (from three in four used, or faster than its time) is in the ink of a warning, the words' pair (`warn`), never a dot's token; the meter is a fill and takes the
//! token of the rail's level, as every meter does.

use super::sidebar::FOOT_SIDE;
use super::*;
use crate::chrome_buttons;
use crate::controls::limits_card;
use crate::design::{self, Tone};
use crate::limits::{self, Part, Said};
use crate::rail::Level;
use crate::sessions::Product;
use crate::design::{Form, Shaped};

/// The two agents whose plans are read (`limits::Shown` holds these two), in the order the foot lists them when they press alike. The names are the catalogue's, which `limits::said_for` knows.
fn agents() -> [&'static str; 2] {
    [Product::Claude.name(), Product::Codex.name()]
}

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

/// One line of the strip: an agent, the windows of it that press most and the window the meter draws.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Line {
    pub who: &'static str,
    /// The windows it names, the most used first (the first is the meter's).
    pub pieces: Vec<Piece>,
    /// The window that presses most, for the meter.
    pub meter: Part,
    /// What resting the pointer on the line says: each window with what is left of it and when it resets (`limits::left_tip`).
    pub tip: String,
}

/// What the agents whose plans are read have told, each with the windows that are over already left out (`limits::said_for`).
pub(super) fn told_agents() -> Vec<(&'static str, Said)> {
    agents().iter().filter_map(|who| Some((*who, limits::said_for(who)?))).collect()
}

/// The rule: the lines of the strip for what the agents told, the agent that presses most first, and one that presses as much as another after it in the order it came in. An agent with no
/// window told has no line.
pub(super) fn plan(told: &[(&'static str, Said)]) -> Vec<Line> {
    let mut lines: Vec<Line> = told
        .iter()
        .filter_map(|(who, said)| {
            let windows = limits_card::pressing(said, NAMED);
            let meter = windows.first().map(|&(_, part)| part.clone())?;
            let pieces = windows.iter().map(|&(label, part)| Piece { label, percent: part.percent, level: Level::of(part) }).collect();
            Some(Line { who, pieces, meter, tip: limits::left_tip(said)? })
        })
        .collect();
    // The sort is stable, so a tie keeps the order that the agents came in.
    lines.sort_by_key(|line| std::cmp::Reverse(line.pieces[0].percent));
    lines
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
    /// The lines the foot has in this frame: none where the person turned the strip off (`limits_in_list`) or where no agent told.
    pub(super) fn list_limit_lines(&self) -> Vec<Line> {
        if self.config.limits_in_list { plan(&told_agents()) } else { Vec::new() }
    }

    /// Whether the list says the plans of the agents itself in this frame: the strip is on (`limits_in_list`) and the list stands beside the panes (the drawer that comes over them for a moment
    /// does not count). The Thread asks it (`ChatView::set_list_limits_source`) and then leaves out its own line under the field, which says the same words of the same agent: the plan is said in
    /// one place, the list's while the list is there, the Thread's where it is not. Where the window has not been drawn yet its width is not known and the list is not there.
    pub(super) fn list_says_limits(&self) -> bool {
        self.config.limits_in_list && self.door_column(self.sidebar.window_now) == chrome_buttons::Column::Shown
    }

    /// The strip over the foot: a line for each of `lines`, named `side-limits` and, for each agent, `side-limits-AGENT`, with `-meter`, `-words` and `-window-N` of it. None where there is no line, and then no
    /// name is left behind.
    pub(super) fn list_limits_strip(&self, lines: &[Line], cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if lines.is_empty() {
            return None;
        }
        let theme = self.theme;
        let left = limits::showing_left();
        let rows: Vec<gpui_kit::AnyElement> = lines
            .iter()
            .map(|line| {
                let stem = format!("side-limits-{}", probe::slug(line.who, || "agent".to_string()));
                let meter = probe::named(limits_card::meter(&line.meter, Some(METER), METER_THICK, Tone::Ground, &theme), {
                    let name = format!("{stem}-meter");
                    move || name
                });
                // One row of the height of a line, clipped: a window that does not fit wraps to a row of its own below and is not seen (its words are in the tooltip).
                let mut words = div().flex_1().min_w_0().h(px(LINE)).overflow_hidden().flex().flex_wrap().items_center().text_size(px(WORDS));
                for (at, piece) in line.pieces.iter().enumerate() {
                    // The figure is in the ink of a warning where the window is going; the name of the window stays quiet.
                    let figure_ink = if piece.level == Level::Ok { theme.text_dim } else { theme.warn };
                    words = words.child(probe::named(
                        div()
                            .flex_none()
                            .h(px(LINE))
                            .flex()
                            .items_center()
                            .gap(px(design::XS))
                            .when(at > 0, |this| this.pl(px(design::SM)).child(div().text_color(theme.text_dim).child("\u{b7}")))
                            .child(div().text_color(theme.text_dim).child(piece.label))
                            .child(div().text_color(figure_ink).child(SharedString::from(figure(piece, left)))),
                        {
                            let name = format!("{stem}-window-{at}");
                            move || name
                        },
                    ));
                }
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
                    .child(mark_of(line.who, theme))
                    .child(meter)
                    .child(probe::named(words, {
                        let name = format!("{stem}-words");
                        move || name
                    }))
                    .tooltip(widgets::tip_with(line.who.to_string(), line.tip.clone(), theme))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(WorkspaceEvent::Subscriptions)));
                probe::named(row, move || stem).into_any_element()
            })
            .collect();
        let strip = div().flex_none().w_full().px(px(FOOT_SIDE)).pt(px(TOP)).flex().flex_col().children(rows);
        Some(probe::named(strip, || "side-limits".to_string()).into_any_element())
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

    fn words(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .map(|line| format!("{}: {}", line.who, line.pieces.iter().map(|piece| format!("{} {}", piece.label, piece.percent)).collect::<Vec<_>>().join(" / ")))
            .collect()
    }

    #[test]
    fn an_agent_that_told_nothing_has_no_line_and_the_strip_takes_no_room() {
        assert!(plan(&[]).is_empty());
        assert_eq!(height(0), 0.0, "nothing of the list moves for an agent that has not told");
        // A reading with no window in it (a plan that told its name and nothing else) is no line either.
        assert!(plan(&[("Codex", said(None, None, None))]).is_empty());
    }

    #[test]
    fn a_line_names_the_two_windows_that_press_most_and_the_agent_that_presses_most_comes_first() {
        let told = [("Claude Code", said(Some(20), Some(40), None)), ("Codex", said(Some(85), Some(10), Some(5)))];
        let lines = plan(&told);
        assert_eq!(words(&lines), ["Codex: 5h 85 / Week 10", "Claude Code: Week 40 / 5h 20"], "the most used window first inside a line, and the most used line first");
        assert_eq!(lines[0].pieces[0].level, Level::Warn, "85 is going: its figure is in the ink of a warning");
        assert_eq!(lines[1].pieces.iter().map(|piece| piece.level).collect::<Vec<_>>(), [Level::Ok, Level::Ok]);
        assert_eq!(lines[0].meter.percent, 85, "the meter is the window that presses most");
        assert!(!lines[0].tip.is_empty(), "the tooltip says each window with what is left of it");
    }

    #[test]
    fn two_agents_that_press_alike_keep_the_order_they_came_in() {
        let told = [("Claude Code", said(Some(30), None, None)), ("Codex", said(Some(30), None, None))];
        assert_eq!(words(&plan(&told)), ["Claude Code: 5h 30", "Codex: 5h 30"]);
        let swapped = [("Codex", said(Some(30), None, None)), ("Claude Code", said(Some(30), None, None))];
        assert_eq!(words(&plan(&swapped)), ["Codex: 5h 30", "Claude Code: 5h 30"]);
    }

    #[test]
    fn a_window_that_goes_faster_than_its_time_is_a_warning_at_any_figure() {
        let over = Said { five: Some(part(20, Pace::Over)), ..said(None, Some(10), None) };
        let lines = plan(&[("Claude Code", over)]);
        assert_eq!(lines[0].pieces[0].level, Level::Warn);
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
