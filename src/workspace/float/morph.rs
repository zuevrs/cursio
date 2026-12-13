//! A pane becomes a float, a chip and a float again as ONE movement (Rex Beta's `FloatingWindowMorph`): the pane's card goes from the box it was in to the box it goes to, over
//! 0.4 s on one curve, and takes the corner and the shadow of each end by the way, so that its first frame is what stood there and its last is what stands after it, and nothing
//! pops where two drawings meet. Three ways run on it: a tile of the split that is popped out lifts to its float (`Way::Lift`), a chip opens out to its float (`Way::Unfold`), and
//! a float that is put away folds into its chip (`Way::Fold`). The body of the pane under the head fades as Rex's face does: whole while the card is open, gone before it is a chip
//! (`Way::faces`). The two marks that say whose card it is, the tile and the name, are never faded and never drawn twice: they are ONE row that goes along with the card, from where the
//! head of a float keeps them to where a chip keeps them and back (`Marks`), so a card that folds or opens shows no second label that comes up beside the first.
//!
//! What is arithmetic here is pinned by its own tests: `Watch::look` (which change of place is a movement) and `Morph::stage` (where the card is and how it looks at each moment).
//! What the window draws is `render_float_morph`, called from `render_floats` for each movement that is on; the frame and the chip that the card stands for are not drawn for as long
//! as it moves. Nothing is looked at where motion is not wanted (`widgets::moves`): a pane that changes its place then changes it at once, as it did before.

use super::cast::{self, Cast};
use super::frame::{FloatLook, HEAD_MARK, HEAD_MARKS_GAP, HEAD_NAME_SIZE, HEAD_NAME_STOPS, HEAD_ROOM_START, float_fill};
use super::model::{self, HEAD, float_rect};
use super::strip::{CHIP_H, CHIP_MARK, CHIP_MARKS_GAP, CHIP_NAME_SIZE, CHIP_PAD_L, CHIP_PAD_R, CHIP_TILE, Plan, chip_ring};
use super::*;
use crate::design::motion::{Curve, Move, ms};
use crate::design::skin::Skin;
use crate::design::{self, Form, Shaped};
use crate::workspace::glide::{along, lerp, lerp_rect};

/// How long the card takes and on which curve: Rex's `FloatingWindowMorph.duration` falls back to 0.4 s, and the panes of his window run the timing function 0.2 / 0.9 / 0.25 / 1.
pub(in crate::workspace) const MORPH: Move = Move { time: ms(400), curve: Curve(0.2, 0.9, 0.25, 1.0) };

/// Where a pane stands on a frame, with its box in the coordinates of the panes' area: a tile of the split, a float in its corner, or a chip in the strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Spot {
    Tile(Rect),
    Float(Rect),
    Chip(Rect),
}

/// Which way a card goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    /// A tile that was popped out comes out of its place to its float.
    Lift,
    /// A chip that was pressed opens out to its float.
    Unfold,
    /// A float that was put away folds into its chip.
    Fold,
}

impl Way {
    /// How much of the pane's body shows, and where the marks stand between the head of a float (0) and a chip (1), when the card is `e` of the way along its curve. The body is Rex's face:
    /// his `frame(at:)` gives it a smoothstep of the eased progress, going in through `0.15..0.60` and coming out through `0..0.35`, and what shows of it is `clamp((1 - face) * 4)`, so that it
    /// is whole until the card is three parts of the way to its chip's look. The marks are not faded: they go along with the card, in the head while it is a float and in the chip's place once it
    /// is a chip. A lift keeps the body and the head throughout.
    pub(super) fn faces(self, e: f32) -> (f32, f32) {
        let (chip_look, slide) = match self {
            Way::Lift => (0.0, 0.0),
            Way::Fold => (smoothstep(0.15, 0.60, e), e),
            Way::Unfold => (1.0 - smoothstep(0.0, 0.35, e), 1.0 - e),
        };
        (((1.0 - chip_look) * 4.0).clamp(0.0, 1.0), slide)
    }
}

/// How thick the hairline of the card is: what lies inside it is counted from its outer edge, which is where the box of a chip begins.
const HAIRLINE: f32 = 1.0;

/// Where the row of the two marks, the tile and the name, stands in the card, counted from the card's outer edge: the room before the tile, between the tile and the name, and after the name,
/// and how tall the row is. The head of a float keeps its marks in one place and a chip in another; a card that is on its way between them has each number part of the way, so that the tile
/// and the name go along with the card and are one row at every moment, never a head that fades and a label that comes up beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Marks {
    pub start: f32,
    pub gap: f32,
    pub end: f32,
    pub height: f32,
}

impl Marks {
    /// The marks as the head of a float keeps them: inside the hairline, and clear of the three buttons that the head holds at its end, so that a long name stops where the head's own does.
    pub(super) fn of_head() -> Marks {
        Marks { start: HAIRLINE + HEAD_ROOM_START, gap: HEAD_MARKS_GAP, end: HAIRLINE + HEAD_NAME_STOPS, height: HAIRLINE + HEAD + HAIRLINE }
    }

    /// The marks as a chip keeps them: in the box of the chip, which the hairline is part of.
    pub(super) fn of_chip() -> Marks {
        Marks { start: CHIP_PAD_L, gap: CHIP_MARKS_GAP, end: CHIP_PAD_R, height: CHIP_H }
    }

    /// The marks `slide` of the way from the head's (0) to the chip's (1).
    pub(super) fn at(slide: f32) -> Marks {
        let (head, chip) = (Marks::of_head(), Marks::of_chip());
        Marks { start: lerp(head.start, chip.start, slide), gap: lerp(head.gap, chip.gap, slide), end: lerp(head.end, chip.end, slide), height: lerp(head.height, chip.height, slide) }
    }
}

/// The box that the body of the pane is laid out in. A terminal is laid out in the float's own box whatever the card is now, so that the program in it is never asked to be another size
/// while it moves. A Thread has no screen to keep still: while a tile lifts it is laid out in the card's own box, so that its composer stays at the foot of the card as the card shrinks and the
/// Thread is, at the first frame, the Thread that the tile showed.
fn face_box(morph: &Morph, card: Rect, follows: bool) -> Rect {
    if follows && morph.way == Way::Lift { Rect::new(morph.rest.x, morph.rest.y, card.w, card.h) } else { morph.rest }
}

/// How far `x` is through the window `from..to`, eased at both ends (Rex's `smoothstep`): 0 before it, 1 after it.
fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A movement that is on: which pane, which way, the box it sets out from and the one it goes to, the box its face is laid out in (the float's own, whatever the card is now, so that a
/// terminal is never asked to be another size while it moves) and when it began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Morph {
    pub pane: PaneId,
    pub way: Way,
    pub from: Rect,
    pub to: Rect,
    pub rest: Rect,
    pub began: Instant,
}

/// How the card looks at one moment of its way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Stage {
    pub rect: Rect,
    /// The corner of the card, in points.
    pub radius: f32,
    pub cast: Cast,
    /// How much of the pane's body shows.
    pub face: f32,
    /// Where the marks stand: 0 in the head of a float, 1 in a chip (`Marks::at`).
    pub slide: f32,
}

impl Morph {
    /// The movement that a pane that stood at `before` and stands at `now` makes, if it makes one: from a tile to a float it lifts, from a chip to a float it unfolds, from a float to a
    /// chip it folds. Any other change (a tile that moved, a float that was dragged or resized, a float that went back to its tile) is no movement of the card.
    fn between(pane: PaneId, before: Spot, now: Spot, began: Instant) -> Option<Morph> {
        let (way, from, to, rest) = match (before, now) {
            (Spot::Tile(from), Spot::Float(to)) => (Way::Lift, from, to, to),
            (Spot::Chip(from), Spot::Float(to)) => (Way::Unfold, from, to, to),
            (Spot::Float(from), Spot::Chip(to)) => (Way::Fold, from, to, from),
            _ => return None,
        };
        Some(Morph { pane, way, from, to, rest, began })
    }

    /// Whether the card is still on its way at `now`.
    pub(super) fn is_on(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.began) < MORPH.time
    }

    /// How far along its curve the card is at `now`: 0 at the start and exactly 1 at the end.
    fn e_at(&self, now: Instant) -> f32 {
        along(MORPH, now.saturating_duration_since(self.began))
    }

    /// The box of the card at `now`.
    pub(super) fn rect_at(&self, now: Instant) -> Rect {
        lerp_rect(self.from, self.to, self.e_at(now))
    }

    /// The card at `now`: the box, the corner, the cast and the marks follow ONE progress between the two ends, and the body of the pane takes its turn on it.
    pub(super) fn stage(&self, now: Instant, theme: &Theme) -> Stage {
        let e = self.e_at(now);
        let rect = lerp_rect(self.from, self.to, e);
        let (card, chip) = (Form::Card.corner().points(), Form::Chip.corner().points());
        let ((from_radius, to_radius), (from_cast, to_cast)) = match self.way {
            Way::Lift => ((card, card), (cast::tile_cast(theme), cast::float_cast(theme))),
            Way::Unfold => ((chip, card), (cast::chip_cast(theme), cast::float_cast(theme))),
            Way::Fold => ((card, chip), (cast::float_cast(theme), cast::chip_cast(theme))),
        };
        let (face, slide) = self.way.faces(e);
        Stage { rect, radius: lerp(from_radius, to_radius, e).min(rect.w.min(rect.h) / 2.0), cast: from_cast.mix(to_cast, e), face, slide }
    }
}

/// What the window keeps between two frames: where each pane stood on the last one and the movements that are on. It lives in the window's keyed state, so that the workspace has no
/// field for it.
#[derive(Default)]
pub(super) struct Watch {
    /// The tab in front on the last frame, and where its panes stood.
    seen: Option<(u64, Vec<(PaneId, Spot)>)>,
    runs: Vec<Morph>,
}

impl Watch {
    /// Looks at a frame: a pane that stands where another kind of place was on the frame before begins a movement (`Morph::between`); a movement is dropped after `MORPH` and when another
    /// tab comes to the front. A pane that is new, or that stands where it stood, has nothing to come from. A pane that turns again while its card is on its way sets out from where the
    /// card is, and not from where the float would have rested. A card goes on only while its pane stands where it goes (a pane that was closed, or that went back to its tile, has no card),
    /// and goes to the box the pane stands in now, which has moved if the room of the panes changed while the card did.
    pub(super) fn look(&mut self, tab: u64, spots: &[(PaneId, Spot)], now: Instant) {
        self.runs.retain(|run| run.is_on(now));
        match self.seen.take() {
            Some((was_tab, was)) if was_tab == tab => {
                for &(pane, spot) in spots {
                    let Some(&(_, before)) = was.iter().find(|(id, _)| *id == pane) else { continue };
                    let Some(mut run) = Morph::between(pane, before, spot, now) else { continue };
                    if let Some(old) = self.runs.iter().find(|old| old.pane == pane) {
                        run.from = old.rect_at(now);
                    }
                    self.runs.retain(|old| old.pane != pane);
                    self.runs.push(run);
                }
            }
            _ => self.runs.clear(),
        }
        self.runs.retain_mut(|run| match spots.iter().find(|(pane, _)| *pane == run.pane) {
            Some(&(_, Spot::Float(rect))) if run.way != Way::Fold => {
                run.to = rect;
                run.rest = rect;
                true
            }
            Some(&(_, Spot::Chip(rect))) if run.way == Way::Fold => {
                run.to = rect;
                true
            }
            _ => false,
        });
        self.seen = Some((tab, spots.to_vec()));
    }

    /// The movements that are on at `now`.
    pub(super) fn running(&self, now: Instant) -> Vec<Morph> {
        self.runs.iter().copied().filter(|run| run.is_on(now)).collect()
    }
}

impl Workspace {
    /// The movements that are on, and the frame looked at (`Watch::look`): where each pane stands on this frame (a tile of the split, a float in its corner, a chip in the strip) is set
    /// beside where it stood on the one before. None where motion is not wanted (`widgets::moves`); a window test sees a move as it ends, as a scripted run does, unless it asks for it
    /// (`Floats::morphs_asked`). While a card is on its way the window is drawn again at every refresh, and not with a stepped clock, which the script steps itself.
    pub(super) fn float_morphs(&self, tab: &Tab, area: Rect, plan: Option<&Plan>, window: &mut Window, cx: &mut Context<Self>) -> Vec<Morph> {
        let watch = window.use_keyed_state("float-morph-watch", cx, |_, _| Watch::default());
        if !widgets::moves() || (cfg!(test) && !self.float.morphs_asked) {
            // What was seen is forgotten, so that a window that comes to want motion again does not read a change of long ago as a move.
            watch.update(cx, |watch, _| *watch = Watch::default());
            return Vec::new();
        }
        let mut spots: Vec<(PaneId, Spot)> = self.layout.panes.iter().map(|(pane, rect)| (*pane, Spot::Tile(*rect))).collect();
        // A float is a float where the layer draws its frame: a tab too narrow for floats docks them as tiles, and so does a layout that still holds them.
        if area.w >= model::NARROW && !self.layout_holds_the_floats(tab) {
            spots.extend(self.float.drawn(tab.id).map(|float| (float.pane, Spot::Float(float_rect(area, float.corner, float.size)))));
        }
        if let Some(plan) = plan {
            let row = plan.row;
            spots.extend(
                self.float.minimized(tab.id).zip(&plan.chips).map(|(float, rect)| (float.pane, Spot::Chip(Rect::new(row.x + rect.x, row.y + rect.y, rect.w, rect.h)))),
            );
        }
        // The motion clock, as the rest of the float's moves have it.
        let now = widgets::now();
        watch.update(cx, |watch, _| watch.look(tab.id, &spots, now));
        let mut runs = watch.read(cx).running(now);
        runs.retain(|run| self.panes.contains_key(&run.pane));
        if !runs.is_empty() && !widgets::step_mode() {
            window.request_animation_frame();
        }
        runs
    }

    /// The tile and the name of the pane as a card on its way shows them: the head's own at `slide` 0 (`head_marks`) and the chip's own at 1 (`chip_marks`), the tile as big as each makes it and the
    /// name in each one's size and tone, and every one of those part of the way between, so that the marks neither fade nor give way to a second set drawn beside them. The dot or the work of the tile
    /// and the weight of the name are the nearer end's.
    fn morph_marks(&self, id: PaneId, look: FloatLook, has_it: bool, slide: f32, cx: &mut Context<Self>) -> [gpui_kit::AnyElement; 2] {
        let theme = self.theme;
        let FloatLook { name, tint, face, status } = look;
        let line_up = self.pane_line_up(id, cx);
        // The last hundredth of the way is the end's own, so that the last frames of a card draw exactly what takes over from it, and no text is set at a size a thousandth off.
        let slide = if slide < 0.01 { 0.0 } else if slide > 0.99 { 1.0 } else { slide };
        let head = slide < 0.5;
        // Not called `tone`: the lint of words in a dot's colour reads that bare name as the rail's own `tone(..)`, and this is a mix of two inks.
        let ink_at = |from: Hsla, to: Hsla| if slide <= 0.0 { from } else if slide >= 1.0 { to } else { crate::theme::mix(from, to, slide) };
        [
            div()
                .flex_none()
                .child(mark::tile_with(lerp(tabs::DISC, CHIP_TILE, slide), tint, face, status, theme, move |sign| {
                    if head {
                        crate::work_motion::mark(crate::work_motion::Place::Head, sign, line_up, theme.working(), crate::work_motion::Beat::own((HEAD_MARK, id)))
                    } else {
                        crate::work_motion::mark(crate::work_motion::Place::Elsewhere, sign, false, theme.working(), crate::work_motion::Beat::own((CHIP_MARK, id)))
                    }
                }))
                .into_any_element(),
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(lerp(HEAD_NAME_SIZE, CHIP_NAME_SIZE, slide)))
                .when(head, |name| name.font_weight(gpui_kit::FontWeight::MEDIUM))
                .text_color(ink_at(if has_it { theme.text } else { theme.text_dim }, theme.text_dim))
                .child(SharedString::from(name))
                .into_any_element(),
        ]
    }

    /// The card of a pane that is on its way, at this moment of it: its box, its corner and its cast, the body of the pane in it as clear as the moment says, and the one row of the pane's
    /// tile and name where the moment puts it (`Marks::at`). It has no listener and shuts the pointer out of what lies under it for its 0.4 s: a press in the middle of a movement is a press
    /// on neither end. `has_it` says whether the pane has the keyboard.
    pub(super) fn render_float_morph(&self, morph: &Morph, has_it: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let id = morph.pane;
        let stage = morph.stage(widgets::now(), &theme);
        let fill = float_fill(&theme);
        let look = self.float_look(id, cx);
        // The ring is the float's while the marks are nearer the head and the chip's (a pane that asks rings its chip in the colour of its dot) once they are nearer a chip.
        let rung = if stage.slide > 0.5 { chip_ring(look.status, theme) } else { None };
        let ring = rung.unwrap_or_else(|| if has_it { theme.pane_focus } else { design::edge_on(&theme, fill) });
        let skin = Skin::new(px(stage.radius)).over_the_border(gpui_kit::px(1.0));
        // The body is laid out in its box (`face_box`), under the room of the head and inside the hairline, and cut by the card as it shrinks.
        let room = face_box(morph, stage.rect, self.panes.get(&id).is_some_and(|pane| pane.shows_chat()));
        let body = (stage.face > 0.001).then(|| {
            div()
                .absolute()
                .left(px(0.0))
                .top(px(0.0))
                .w(px(room.w - 2.0 * HAIRLINE))
                .h(px(room.h - 2.0 * HAIRLINE))
                .flex()
                .flex_col()
                .opacity(stage.face)
                .child(div().h(px(HEAD)).flex_none())
                .children(self.pane_body(id, room, has_it, false, cx))
        });
        // The marks are one row as wide as the card that goes from the room of the head to the room of the chip, and the tile and the name in it are the head's own at one end and the chip's own at
        // the other.
        let row = Marks::at(stage.slide);
        let [tile, name] = self.morph_marks(id, look, has_it, stage.slide, cx);
        let marks = div()
            .absolute()
            .left(px(-HAIRLINE))
            .top(px(-HAIRLINE))
            .w(px(stage.rect.w))
            .h(px(row.height))
            .flex()
            .items_center()
            .gap(px(row.gap))
            .pl(px(row.start))
            .pr(px(row.end))
            .child(tile)
            .child(name);
        let carried = self.carrying.is_some();
        let card = div()
            .id(("float-morph", id))
            .absolute()
            .left(px(stage.rect.x))
            .top(px(stage.rect.y))
            .w(px(stage.rect.w))
            .h(px(stage.rect.h))
            .overflow_hidden()
            .rounded_by(design::Corner::following(stage.radius))
            .border_1()
            .shadow(stage.cast.shadow())
            .when(!carried, |card| card.occlude())
            .child(skin.fill(fill).element())
            .children(body)
            .child(marks)
            .when(!carried, |card| card.child(div().absolute().top_0().left_0().right_0().bottom_0().occlude()))
            .child(skin.ring(ring, gpui_kit::px(1.0)).element());
        probe::named(card, move || format!("float-morph-{id}")).into_any_element()
    }
}

#[cfg(test)]
#[path = "morph_tests.rs"]
mod tests;
