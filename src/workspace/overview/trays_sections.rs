//! The band of sections that plugins add under the lanes of the Board (`plugin_board.rs` asks for them and keeps them), drawn as trays of the same make as the lanes' own: the head with the name
//! and the count in a pill, and under it a well of rows that scrolls by itself. A section with nothing in it is a head alone that says `nothing`, as a lane with no card is; one whose plugin failed has
//! one quiet line that says why, and `Try again`.
//!
//! The band is an addition. It stands under the page of the lanes in a line of its own, and the lanes are laid in the room that it leaves (`plugin_board_band_h` is subtracted from the room that
//! `render_overview` and `overview_settle` give them), so no card moves, hides or changes its keys. Where the window has not the room for the lanes at their least and the band, the band is not
//! drawn: the lanes are what the Board is for. The rows are the list's rows (the mark with its dot, the title, a quieter line, a badge, the ink of the Thread in front) and a press on one brings its
//! Thread to the front, with the pane that the row named having the keyboard; each is a stop of the Tab key, which opens it with Enter or Space as any button does.

use super::*;
use crate::design::{Form, Shaped};
use crate::plugin_list::document::{self, Line};
use crate::plugin_proto::{PluginStatus, Tone as WordTone};
use crate::sidebar::{self as model, Row};
use crate::workspace::list_limits::{LINE, WORDS};
use crate::workspace::plugin_list::{Frame, Place, pane_of, tab_of};
use crate::workspace::plugin_list_view::{GROUP_IN, SMALL, TEXT_LINE, shown_doc};
use crate::workspace::plugins::{chip_ink, look_of, shown_name};
use crate::workspace::sidebar::{HEADING, SIDE, row_height, row_in_view, title_ink};

/// What `lane_cap` keeps for the lanes before it takes anything else: the least that a well of theirs is let be (its floor, 160 points). The band is given only what is above that, so that a short window
/// has its lanes and no band. A test holds this to `lane_cap`.
const LANE_FLOOR: f32 = 160.0;

/// How high a section's well is at the most: five rows of one line and a little over, so that the lanes keep the room of the Board.
const WELL_MOST: f32 = 176.0;

/// How high a well must at least be for the band to be drawn: the air over a row, one row of two lines and the air under it. Under that the Board is too short for the band, and says nothing of it.
const WELL_LEAST: f32 = CARD_GAP_Y + 40.0 + TRAY_PAD;

/// One line of a section as it is laid out, as the list at the side has its own.
enum Piece {
    Group { id: String, title: String, folded: bool, depth: u8, count: usize },
    Thread { line: Box<document::Row>, at: usize, depth: u8, stack: u8 },
    Text { text: String, tone: WordTone, depth: u8 },
}

impl Piece {
    /// How tall the line is, in design points.
    fn height(&self) -> f32 {
        match self {
            Piece::Group { .. } => HEADING,
            Piece::Thread { line, .. } => row_height(line.note.is_some(), false),
            Piece::Text { .. } => TEXT_LINE,
        }
    }
}

/// What is in a section's tray under its head.
enum Body {
    /// No row and no word but that one: the head alone, with the plugin's own word for it or `nothing`.
    Folded(String),
    Rows(Vec<Piece>),
    /// The plugin failed: what is said of the section, what the plugin said (as the tip), and whether `Try again` can help.
    Quiet { words: String, why: String, again: bool },
}

struct Section {
    place: Place,
    title: String,
    /// The Threads in it, for the pill of the head.
    count: usize,
    body: Body,
}

impl Section {
    /// How high everything under the head is: the air over the first line, the lines, and the room at the foot (as a lane's content is, `lane_content_h`). Nothing for a folded one.
    fn content_h(&self) -> f32 {
        match &self.body {
            Body::Folded(_) => 0.0,
            Body::Rows(pieces) => CARD_GAP_Y + pieces.iter().map(Piece::height).sum::<f32>() + TRAY_PAD,
            Body::Quiet { again, .. } => CARD_GAP_Y + LINE * if *again { 2.0 } else { 1.0 } + TRAY_PAD,
        }
    }
}

/// The band as it lies in a Board `room` high: its sections, how high their wells are, and how high the whole is (the head, the well and the margin under it).
struct Plan {
    frame: Frame,
    sections: Vec<Section>,
    well_h: f32,
    height: f32,
}

/// How much of a Board `room` high the band may have, for the wells: what is left when the lanes have the header, their heads and their floor, and the band its own head and margin.
fn spare_for_wells(room: f32) -> f32 {
    room - HEADER_H - TRAY_HEAD_H - LANE_FLOOR - TRAY_HEAD_H - PANEL_PAD
}

impl Workspace {
    /// How the band lies, or none where no section can be drawn: none is chosen, none of them has answered, the Board is too short, or this is the window of another computer.
    fn plugin_board_plan(&self, room: f32, cx: &gpui_kit::App) -> Option<Plan> {
        let places = self.plugin_board_places();
        if places.is_empty() {
            return None;
        }
        let spare = spare_for_wells(room);
        let frame = self.plugin_board_frame(cx);
        let sections: Vec<Section> = places.iter().filter_map(|place| self.plugin_section(place, &frame)).collect();
        let tallest = sections.iter().map(Section::content_h).fold(0.0_f32, f32::max);
        if sections.is_empty() || spare < if tallest > 0.0 { WELL_LEAST } else { 0.0 } {
            return None;
        }
        let well_h = tallest.min(WELL_MOST).min(spare.max(0.0));
        Some(Plan { frame, sections, well_h, height: TRAY_HEAD_H + well_h + PANEL_PAD })
    }

    /// How high the band is in a Board `room` high: nothing where there is none. What the lanes are laid in is the room less this.
    pub(in crate::workspace) fn plugin_board_band_h(&self, room: f32, cx: &gpui_kit::App) -> f32 {
        self.plugin_board_plan(room, cx).map_or(0.0, |plan| plan.height)
    }

    /// One section as it is laid out now, or none where the window has nothing to draw for it yet (its plugin has not answered the first time, or is not one that can be asked).
    fn plugin_section(&self, place: &Place, frame: &Frame) -> Option<Section> {
        let plugin = self.plugins.iter().find(|plugin| plugin.id == place.plugin())?;
        let title = self.plugin_board_title(place);
        let quiet = |words: String, why: String, again: bool| Section { place: place.clone(), title: title.clone(), count: 0, body: Body::Quiet { words, why, again } };
        match &plugin.status {
            PluginStatus::Failed(reason) => Some(quiet(tr_f!("The section from {name} is not running", name = shown_name(plugin)), reason.clone(), false)),
            PluginStatus::Running => {
                let provider = self.plugin_state.lists.providers.get(place)?;
                if let Some(fault) = provider.fault() {
                    return Some(quiet(tr_f!("The section from {name} stopped", name = shown_name(plugin)), fault.why.clone(), true));
                }
                let standing = provider.active()?;
                let doc = shown_doc(&standing.doc, frame);
                let mut pieces: Vec<Piece> = Vec::new();
                for line in doc.lines(&|id, said| self.plugin_fold(place, id, said)) {
                    match line {
                        Line::Group { id, title, folded, depth, count } => pieces.push(Piece::Group { id: id.to_string(), title: title.to_string(), folded, depth, count }),
                        Line::Thread { row, depth, stack } => {
                            if let Some(at) = tab_of(&row.thread).and_then(|tab| frame.by_tab.get(&tab)) {
                                pieces.push(Piece::Thread { line: Box::new(document::Row { items: Vec::new(), ..row.clone() }), at: *at, depth, stack });
                            }
                        }
                        Line::Text { text, tone, depth } => pieces.push(Piece::Text { text: text.to_string(), tone, depth }),
                    }
                }
                let count = pieces.iter().filter(|piece| matches!(piece, Piece::Thread { .. })).count();
                let body = if pieces.is_empty() { Body::Folded(doc.empty.clone().unwrap_or_else(|| tr!(FOLDED_WORD).to_string())) } else { Body::Rows(pieces) };
                Some(Section { place: place.clone(), title, count, body })
            }
            _ => None,
        }
    }

    /// The band, with how high it is, or none where there is no section to draw (`plugin_board_plan`). `room` is the Board's own height, as `render_overview` has it. The row of trays goes sideways with
    /// the lanes in a window too narrow for them (`seen`, as the heads do), each section under the lane it stands at.
    pub(in crate::workspace) fn plugin_board_band(&self, width: f32, room: f32, window: &mut Window, cx: &mut Context<Self>) -> Option<(gpui_kit::AnyElement, f32)> {
        let plan = self.plugin_board_plan(room, cx)?;
        let (tray_w, row_w, _) = board_row(width);
        let seen = self.overview.as_ref().map_or(0.0, |overview| (-crate::scale::design(f32::from(overview.scroll.offset().x))).clamp(0.0, most_sideways(width)));
        let trays: Vec<gpui_kit::AnyElement> = plan.sections.iter().enumerate().map(|(n, section)| self.section_tray(n, section, &plan, tray_w, window, cx)).collect();
        let band = div().w_full().flex_none().overflow_hidden().pb(px(PANEL_PAD)).child(
            div()
                .w_full()
                .min_w(px(row_w + 2.0 * PANEL_PAD))
                .flex()
                .justify_center()
                .relative()
                .left(px(-seen))
                .child(div().w(px(row_w)).flex().items_start().gap(px(TRAY_GAP)).children(trays)),
        );
        Some((probe::named(band, || "plugin-board-band".to_string()).into_any_element(), plan.height))
    }

    /// One section's tray: its head, and under it its well. The press on the tray's own surface is not a press on the ground, as it is not on a lane.
    fn section_tray(&self, n: usize, section: &Section, plan: &Plan, tray_w: f32, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let head = div().id(("plugin-section-head", n)).w_full().h(px(TRAY_HEAD_H)).flex_none().px(px(TRAY_PAD)).tone(&theme, Tone::Sunken);
        let word = div().min_w_0().truncate().text_size(px(13.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(SharedString::from(section.title.clone()));
        let head = match &section.body {
            Body::Folded(said) => {
                let nothing = div().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(format!("\u{b7} {said}")));
                head.flex().items_center().shaped(Form::Panel).child(
                    div().h(px(HEAD_H - design::XS)).min_w_0().flex().items_center().gap(px(HEAD_GAP)).child(div().flex_none().max_w_full().child(word)).child(nothing),
                )
            }
            _ => {
                let pill = (section.count > 0).then(|| probe::named(count_chip(&theme, section.count, section.count), move || format!("plugin-section-count-{n}")));
                head.pt(px(TRAY_PAD))
                    .shaped_top(Form::Panel)
                    .child(div().h(px(HEAD_H - design::XS)).flex().items_center().gap(px(HEAD_GAP)).child(div().min_w_0().child(word)).children(pill))
            }
        };
        let head = probe::named(head.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()), move || format!("plugin-section-head-{n}"));
        let well = (!matches!(section.body, Body::Folded(_))).then(|| self.section_well(n, section, plan, window, cx));
        let tray = div().id(("plugin-section", n)).w(px(tray_w)).flex_none().flex().flex_col().child(head).children(well);
        probe::named(tray, move || format!("plugin-section-{n}")).into_any_element()
    }

    /// The well under a head: the rows that are in sight and a little over (the list's own windowing), in a scroll of its own that the section keeps.
    fn section_well(&self, n: usize, section: &Section, plan: &Plan, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let handle = self.plugin_board_scroll(&section.place);
        let content_h = section.content_h();
        let well_h = plan.well_h;
        let view_top = (-crate::scale::design(f32::from(handle.offset().y))).clamp(0.0, (content_h - well_h).max(0.0));
        let lines: Vec<gpui_kit::AnyElement> = match &section.body {
            Body::Rows(pieces) => {
                let mut out: Vec<gpui_kit::AnyElement> = Vec::new();
                let mut spacer = 0.0_f32;
                let mut top = CARD_GAP_Y;
                let mut headings = 0;
                for (at, piece) in pieces.iter().enumerate() {
                    let h = piece.height();
                    if !row_in_view(top, h, view_top, well_h) {
                        spacer += h;
                        if matches!(piece, Piece::Group { .. }) {
                            headings += 1;
                        }
                        top += h;
                        continue;
                    }
                    if spacer > 0.0 {
                        out.push(div().w_full().h(px(std::mem::take(&mut spacer))).flex_none().into_any_element());
                    }
                    let key = n * 1000 + at;
                    out.push(match piece {
                        Piece::Group { id, title, folded, depth, count } => {
                            let heading = self.plugin_heading(&section.place, n * 1000 + headings, id, title, *folded, *depth, *count, window, cx);
                            headings += 1;
                            heading
                        }
                        Piece::Thread { line, at: slot, depth, stack } => match plan.frame.rows.get(*slot) {
                            Some(row) => self.section_row(key, row, line, *depth, *stack, window, cx),
                            None => div().into_any_element(),
                        },
                        Piece::Text { text, tone, depth } => self.plugin_text_line(key, text, *tone, *depth),
                    });
                    top += h;
                }
                if spacer > 0.0 {
                    out.push(div().w_full().h(px(spacer)).flex_none().into_any_element());
                }
                out
            }
            Body::Quiet { words, why, again } => vec![self.section_quiet(n, &section.place, words, why, *again, cx)],
            Body::Folded(_) => Vec::new(),
        };
        let content = div().w_full().flex().flex_col().pt(px(CARD_GAP_Y)).pb(px(TRAY_PAD)).children(lines);
        let scroller = div().id(("plugin-section-well", n)).w_full().max_h(px(well_h)).overflow_y_scroll().track_scroll(&handle).child(content);
        let well = div()
            .id(("plugin-section-body", n))
            .relative()
            .w_full()
            .flex_none()
            .shaped_bottom(Form::Panel)
            .tone(&theme, Tone::Sunken)
            .edge(&theme, Tone::Sunken)
            // A press on the tray's own surface is not a press on the ground.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(scroller)
            .vertical_scrollbar(&handle);
        probe::named(well, move || format!("plugin-section-body-{n}")).into_any_element()
    }

    /// The row of a Thread in a section: the mark with its dot, the title (the plugin's own where it gave one), the plugin's quieter line and badge, the ink of the Thread in front, and a press that
    /// brings the Thread to the front with the pane that the row named having the keyboard. It is a stop of the Tab key.
    #[allow(clippy::too_many_arguments)]
    fn section_row(&self, key: usize, row: &Row, line: &document::Row, depth: u8, stack: u8, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let tab = row.tab;
        let surface = Tone::Sunken;
        let (title_size, line_size) = self.list_text();
        let height = row_height(line.note.is_some(), false);
        let front = row.front;
        let status = model::status_of(row).or_else(|| row.idle.status());
        let words = line.title.clone().unwrap_or_else(|| row.title.clone());
        let ink = title_ink(row, front, theme);
        let weight = if front { crate::theme::medium() } else { gpui_kit::FontWeight::NORMAL };
        let title_words = short_row(&words, if line.badge.is_some() { 7 } else { 10 });
        let title = crate::workspace::name_and_rest::name_and_rest(title_size, controls::SM, (SharedString::from(title_words), ink, weight), None, ("plugin-section-title", key));
        let note = line.note.clone().map(|note| {
            let tone = if line.tone == WordTone::Neutral { crate::workspace::sidebar::row_line_ink(row, status, theme) } else { chip_ink(look_of(Some(line.tone)), &theme) };
            probe::named(
                div().min_w_0().truncate().text_size(px(line_size)).line_height(px(model::morph::LINE)).text_color(tone).child(short_row(&note, 10)),
                move || format!("plugin-section-note-{key}"),
            )
        });
        let badge = line.badge.clone().map(|badge| {
            let ink = if line.tone == WordTone::Neutral { theme.text_faint } else { chip_ink(look_of(Some(line.tone)), &theme) };
            probe::named(div().flex_none().text_size(px(SMALL)).text_color(ink).child(short_row(&badge, 3)), move || format!("plugin-section-badge-{key}"))
        });
        let tile = pane_ring::tile(widgets::Place::square(20.0), row.tint, row.face.clone(), status, theme, true, false, ("plugin-section-mark", tab));
        let mark = probe::named(tile, move || format!("plugin-section-mark-{key}"));
        let tip = match &line.note {
            Some(note) => format!("{words}\n{note}"),
            None => words.clone(),
        };
        let carried_in = f32::from(depth.saturating_sub(1)) * GROUP_IN + f32::from(stack) * crate::workspace::nest_rows::NEST_IN;
        let pane = line.pane.as_deref().and_then(pane_of);
        let body = div()
            .id(("plugin-section-row", key))
            .relative()
            .w_full()
            .pl(px(crate::workspace::card::calm::ROW_INSET + carried_in))
            .pr(px(crate::workspace::card::calm::ROW_INSET))
            .h(px(height))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(model::fan::GAP))
            .rounded_by(design::row_corner(height))
            .cursor_pointer()
            .when(front, |this| this.bg(design::selected_row(&theme, surface)));
        let body = controls::lit_on(body, ElementId::from(("plugin-section-row", key)), front, design::row_corner(height), surface, &theme, window, cx);
        let name = format!("board-section-{key}");
        let focus = self.card_stop_handle(&name, cx);
        let body = controls::key_stop(body, &focus, SharedString::from(name), &theme)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.plugin_board_open(tab, pane, window, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_tab_menu(tab, event.position, window, cx);
                }),
            )
            .tooltip(widgets::tip_of(tip, None, theme))
            .child(mark)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .child(div().flex().items_center().gap(px(controls::XS)).child(div().flex_1().min_w_0().child(title)).children(badge))
                    .children(note),
            );
        let body = probe::named(body, move || format!("plugin-section-row-{key}"));
        div().mx(px(SIDE)).flex_none().child(body).into_any_element()
    }

    /// What a section whose plugin failed says, in the well: the words (what the plugin said is the tip) and, where it can help, `Try again`.
    fn section_quiet(&self, n: usize, place: &Place, words: &str, why: &str, again: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let line = |key: String, label: String| {
            div().id(SharedString::from(key)).mx(px(SIDE)).h(px(LINE)).flex_none().flex().items_center().px(px(crate::workspace::card::calm::ROW_INSET)).text_size(px(WORDS)).text_color(theme.text_dim).child(
                div().flex_1().min_w_0().truncate().child(SharedString::from(label)),
            )
        };
        let says = line(format!("plugin-section-says-{n}"), words.to_string()).tooltip(widgets::tip_of(why.to_string(), None, theme));
        let try_again = again.then(|| {
            let place = place.clone();
            let press = line(format!("plugin-section-again-{n}"), tr!("Try again").to_string())
                .shaped(Form::Control)
                .cursor_pointer()
                .map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Sunken)))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.plugin_board_try_again(&place, cx)));
            probe::named(press, move || format!("plugin-section-again-{n}"))
        });
        div().w_full().flex().flex_col().child(probe::named(says, move || format!("plugin-section-says-{n}"))).children(try_again).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The band is given what is above the lanes' floor, and the floor is the one `lane_cap` keeps: a Board short enough to be at the floor has no room for the band.
    #[test]
    fn the_floor_is_the_one_the_lanes_keep() {
        assert_eq!(lane_cap(0.0), LANE_FLOOR - PANEL_PAD - 1.0);
        assert!(spare_for_wells(HEADER_H + TRAY_HEAD_H + LANE_FLOOR) < 0.0);
        let room = HEADER_H + TRAY_HEAD_H + LANE_FLOOR + TRAY_HEAD_H + PANEL_PAD + WELL_LEAST;
        assert!(spare_for_wells(room) >= WELL_LEAST);
    }

    /// A folded section has no well and a section of rows has the air over them and the room under them, as a lane has.
    #[test]
    fn a_well_is_as_high_as_its_lines() {
        let place = Place::Board { plugin: "p".into(), section: "s".into() };
        let folded = Section { place: place.clone(), title: "S".into(), count: 0, body: Body::Folded("nothing".into()) };
        assert_eq!(folded.content_h(), 0.0);
        let text = Piece::Text { text: "x".into(), tone: WordTone::Neutral, depth: 0 };
        let height = text.height();
        let rows = Section { place, title: "S".into(), count: 0, body: Body::Rows(vec![text]) };
        assert_eq!(rows.content_h(), CARD_GAP_Y + height + TRAY_PAD);
    }
}
