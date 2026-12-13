//! The float as the window draws it (`build81`, f3): the pane's own view in a frame over the tab's panes. The frame is a card of the pane's
//! own radius with a hairline and a soft shadow, a slim head with the pane's tile and name (Return and Close come with the pointer), the
//! pane's body under it (`pane_body`: the same terminal or Thread, a smaller room), and three grips on its inner edges that resize it. It is
//! over the panes and under every menu, palette and sheet (the window adds those after this layer).
//!
//! What is arithmetic is in `model.rs` and pinned there; what is here is what the window holds between two frames: the glide of a float that
//! snapped to another corner (`Memory`, as the zoom keeps its own), a resize that is on (`Grab`), and when the last key was typed (the float
//! turns see-through over the cursor or the field that the person types in, and clear again 1.5 s after the last key).

use super::cast;
use super::model::{self, Corner, Float, Grip, HEAD, SEE_THROUGH_MS, SNAP_MS, float_rect};
use super::*;
use crate::design::skin::Skin;
use crate::design::{self, Form, Shaped};

/// How thick a grip is along an inner edge of a float (8 points, as thick as the edge handles of a floating window of Rex Beta; it was 6), and how big the one
/// at the inner corner is. They lie inside the frame, in the room the body keeps free at its sides (12 points), so they never cover a letter.
const GRIP_EDGE: f32 = 8.0;
const GRIP_CORNER: f32 = 14.0;
/// The foot of a Thread's pane in which the person types, as far as a float that covers it is concerned (its field is 75 points high).
const COMPOSER: f32 = 110.0;
/// How clear the ring round the pane under a float is, while the float has the keyboard: the focus colour, quieter than the ring of a pane
/// that has it.
const OWNER_RING: f32 = 0.5;
/// How long a float takes to glide to the corner it was let go near.
const SNAP: Duration = Duration::from_millis(SNAP_MS);

/// What the head of a float keeps round its tile and name, said once for the head and for the card that carries the same two marks while it folds into a chip or opens out of one
/// (`morph.rs`): the room before the tile, the room between the tile and the name, the room after the last button and between the buttons.
pub(super) const HEAD_ROOM_START: f32 = 10.0;
pub(super) const HEAD_MARKS_GAP: f32 = 8.0;
pub(super) const HEAD_ROOM_END: f32 = 4.0;
pub(super) const HEAD_BUTTONS_GAP: f32 = 2.0;
/// The size of the name in the head, which a card on its way takes towards the chip's (`CHIP_NAME_SIZE`).
pub(super) const HEAD_NAME_SIZE: f32 = 12.5;
/// What the tile of the head is called to the window's element state, which the card on its way keeps for its tile (so that the work of a pane does not begin again where the card turns into the head).
pub(super) const HEAD_MARK: &str = "float-head-mark";
/// How far from the end of the head the name has to stop: the room at the end, and the three buttons (Minimize, Return, Close), each with its gap before it.
pub(super) const HEAD_NAME_STOPS: f32 = HEAD_ROOM_END + 3.0 * (controls::ICON_BUTTON + HEAD_BUTTONS_GAP);

/// What a float is filled with: the colour a pane of the split shows (`card` laid on the window's ground), solid. A pane of the split is drawn
/// at the card's alpha because only the ground is under it; a float lies over another pane's text, and at that alpha the text showed through
/// its head and its body.
pub(in crate::workspace) fn float_fill(theme: &Theme) -> Hsla {
    Hsla { a: 1.0, ..crate::theme::over(theme.card, theme.ground) }
}

/// How the pane of a float shows itself, in its head and in its chip when it is put away (`strip.rs`): what it is called, its tile and how it
/// stands. One function says it for both, so that the chip and the head never tell two stories of one pane.
pub(in crate::workspace) struct FloatLook {
    pub name: String,
    pub tint: widgets::Tint,
    pub face: widgets::Face,
    /// The dot of the tile: what the agent says, or a program that ended or was lost is a failure; none where nothing is to be said.
    pub status: Option<mark::Status>,
}

/// A resize that is on: which float, which of its grips was pressed, where the pointer stood then and how big the float was (both in points).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::workspace) struct Grab {
    pub tab: u64,
    pub pane: PaneId,
    pub grip: Grip,
    pub from: (f32, f32),
    pub before: (f32, f32),
}

/// A float on its way to another corner: where it set out from, where it goes, when, and the number of the run (an animation is keyed by it).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    pane: PaneId,
    from: Rect,
    to: Rect,
    began: Instant,
    number: u64,
}

/// Each float of a tab on one frame: its pane, the corner it stood in and the box it was drawn in.
type Drawn = Vec<(PaneId, Corner, Rect)>;

/// What the glide keeps between two frames. It lives in the window's keyed state, so that the workspace has no field for it.
#[derive(Default)]
struct Memory {
    /// The tab in front on the last frame, and its floats as they were drawn.
    seen: Option<(u64, Drawn)>,
    runs: Vec<Run>,
    count: u64,
}

impl Memory {
    /// Looks at a frame: a float that stands in another corner than on the frame before begins a run from where it was drawn; a run is dropped
    /// after `SNAP` and when another tab comes to the front. A float that is new, or only resized, has nothing to come from.
    fn look(&mut self, tab: u64, drawn: &[(PaneId, Corner, Rect)], now: Instant) {
        self.runs.retain(|run| now.saturating_duration_since(run.began) < SNAP);
        match self.seen.take() {
            Some((was_tab, was)) if was_tab == tab => {
                for (pane, corner, rect) in drawn {
                    if let Some((_, was_corner, was_rect)) = was.iter().find(|(id, ..)| id == pane)
                        && was_corner != corner
                    {
                        self.count += 1;
                        self.runs.retain(|run| run.pane != *pane);
                        self.runs.push(Run { pane: *pane, from: *was_rect, to: *rect, began: now, number: self.count });
                    }
                }
            }
            _ => self.runs.clear(),
        }
        self.seen = Some((tab, drawn.to_vec()));
    }

    /// The runs that are on at `now`.
    fn running(&self, now: Instant) -> Vec<Run> {
        self.runs.iter().copied().filter(|run| now.saturating_duration_since(run.began) < SNAP).collect()
    }
}

impl Workspace {
    /// The floats of the tab in front as the layer draws them, over its panes: the frames of the floats that are drawn, then the strip of chips that
    /// stands for the ones that are put away (`strip.rs`, drawn from here and nowhere else), then the card of each pane that is on its way from a tile to its float or between its float and its
    /// chip (`morph.rs`). A pane that has a card has neither its frame nor its chip for as long as the card moves.
    pub(in crate::workspace) fn render_floats(&self, area: Rect, window: &mut Window, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let Some(tab) = self.tabs.get(self.active) else { return Vec::new() };
        let plan = self.strip_plan(tab, area);
        // Looked at on every frame, also when nothing floats, so that the first pane that comes out of its tile is seen to come.
        let morphs = self.float_morphs(tab, area, plan.as_ref(), window, cx);
        let moving: Vec<PaneId> = morphs.iter().map(|morph| morph.pane).collect();
        let mut layer = self.render_float_frames(tab, area, &moving, window, cx);
        layer.extend(self.render_float_strip(tab, area, plan, &moving, cx));
        layer.extend(morphs.iter().map(|morph| self.render_float_morph(morph, morph.pane == tab.focused, cx)));
        layer.extend(self.float_ears(tab, cx));
        layer
    }

    /// The ears of a resize: a layer that paints nothing and puts two listeners on the whole window, heard before anything below can take the pointer, for as long as the tab in front has a float (the only thing with a
    /// grip). The frame of a float is opaque to the pointer (`occlude`), and an element hears the pointer only where nothing opaque lies over it, so a pointer that went over the float itself, which is where a grip pulled
    /// toward the inside of the float goes, never reached the window's own listeners: the float stood still until the pointer came out onto the panes again, and a button let go over the float did not end the resize. The
    /// ears are there before a grip is pressed and not drawn from a frame that the press asks for, so that the first moves after the press are heard too; while no grip is held each of them answers with nothing.
    fn float_ears(&self, tab: &Tab, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        self.float.drawn(tab.id).next()?;
        let this = cx.weak_entity();
        Some(
            canvas(
                |_, _, _| {},
                move |_, (), window, _| {
                    let moved = this.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase.capture() {
                            let _ = moved.update(cx, |workspace, cx| workspace.drag_float(event, window, cx));
                        }
                    });
                    let released = this.clone();
                    window.on_mouse_event(move |event: &gpui_kit::MouseUpEvent, phase, _, cx| {
                        if phase.capture() && event.button == MouseButton::Left {
                            let _ = released.update(cx, |workspace, cx| workspace.let_go_of_float(cx));
                        }
                    });
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .into_any_element(),
        )
    }

    /// The frames of the floats that are drawn, over the panes: first a ring round the pane that a float with the keyboard floats over, then each
    /// float, the one with the keyboard last so that it is over the others. A tab with less room across than `NARROW` draws none: its floats are
    /// docked in the layout (`Floats::docked_tree`) and come back to their corners when it grows. A float that is put away has no frame, and one whose card is on its way (`moving`) has
    /// none yet.
    fn render_float_frames(&self, tab: &Tab, area: Rect, moving: &[PaneId], window: &mut Window, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let floats: Vec<Float> = self.float.drawn(tab.id).copied().collect();
        if floats.is_empty() || area.w < model::NARROW || self.layout_holds_the_floats(tab) {
            return Vec::new();
        }
        let theme = self.theme;
        let drawn: Vec<(PaneId, Corner, Rect)> = floats.iter().map(|float| (float.pane, float.corner, float_rect(area, float.corner, float.size))).collect();
        let rects: Vec<Rect> = drawn.iter().map(|(_, _, rect)| *rect).collect();
        let runs = self.float_runs(tab.id, &drawn, window, cx);
        let focused = tab.focused;
        let clear = self.float_clearness(tab, &rects, cx);
        if clear.iter().any(|clear| *clear < 1.0) {
            let since = self.float.typed.get().map_or(0, |at| widgets::now().saturating_duration_since(at).as_millis() as u64);
            self.float_repaint(SEE_THROUGH_MS.saturating_sub(since), cx);
        }
        let mut layer: Vec<gpui_kit::AnyElement> = Vec::new();
        // The ring is round the pane that the float with the keyboard is over now (where it was popped out from is only a hint for the tab's
        // name), so that it follows the float to another corner.
        if let Some(at) = floats.iter().position(|float| float.pane == focused) {
            let under = model::pane_under(&self.layout.panes, rects[at]).unwrap_or_else(|| self.float.owner(tab, &floats[at]));
            if let Some(rect) = self.layout.rect_of(under) {
                layer.push(owner_ring(under, rect, theme));
            }
        }
        let mut order: Vec<usize> = (0..floats.len()).collect();
        order.sort_by_key(|at| floats[*at].pane == focused);
        for at in order {
            let float = floats[at];
            if moving.contains(&float.pane) {
                continue;
            }
            let run = runs.iter().copied().find(|run| run.pane == float.pane);
            layer.push(self.render_float(&float, rects[at], run, clear[at], float.pane == focused, cx));
        }
        layer
    }

    /// Whether the layout of this frame has the floats of `tab` as tiles: a tab too narrow for them docks them (`Floats::docked_tree`), and a pane that stands there as a tile is not drawn
    /// again as a float over it. The layout goes by the room the panes END with, where `area` is the room they have in this frame, which is wider while a list that came is still on its
    /// slide, so for that while the two disagreed and one Thread was drawn in two places: its strip measured one room and the other in turn, and every frame asked for the next, for ever
    /// where the clock does not move (the model walk's seed 5).
    pub(super) fn layout_holds_the_floats(&self, tab: &Tab) -> bool {
        self.float.drawn(tab.id).any(|float| self.layout.rect_of(float.pane).is_some())
    }

    /// How clear each float of `tab` that is drawn is now, in the order of its floats (`rects` are their boxes): see-through (`SEE_THROUGH`) while
    /// the person types and the float covers where they type, and clear again `SEE_THROUGH_MS` after the last key. A float that has the keyboard
    /// is where they type, so it is never one of them.
    pub(in crate::workspace) fn float_clearness(&self, tab: &Tab, rects: &[Rect], cx: &gpui_kit::App) -> Vec<f32> {
        let now = widgets::now();
        let since = self.float.typed.get().map(|at| now.saturating_duration_since(at).as_millis() as u64);
        let typing = self.typing_box(tab, cx);
        self.float
            .drawn(tab.id)
            .zip(rects)
            .map(|(float, rect)| model::clearness(float.pane != tab.focused && typing.is_some_and(|typing| model::covers(*rect, typing)), since))
            .collect()
    }

    /// The glides that are on, and the frame looked at (`Memory::look`). None where motion is not wanted (`widgets::moves`).
    fn float_runs(&self, tab: u64, drawn: &[(PaneId, Corner, Rect)], window: &mut Window, cx: &mut Context<Self>) -> Vec<Run> {
        if !widgets::moves() {
            return Vec::new();
        }
        let memory = window.use_keyed_state("float-snap-memory", cx, |_, _| Memory::default());
        // The motion clock, as the rest of the float's moves have it (the wall's clock here made a glide that a pinned clock could not step).
        let now = widgets::now();
        memory.update(cx, |memory, _| memory.look(tab, drawn, now));
        memory.read(cx).running(now)
    }

    /// Where the person types, in the pane of the split that has the keyboard: the cell of a terminal's cursor, the foot of a Thread. None when
    /// a float has the keyboard (it is where they type) or the box is not known yet.
    pub(in crate::workspace) fn typing_box(&self, tab: &Tab, cx: &gpui_kit::App) -> Option<Rect> {
        if self.float.get(tab.id, tab.focused).is_some() {
            return None;
        }
        let rect = self.layout.rect_of(tab.focused)?;
        let pane = self.panes.get(&tab.focused)?;
        if pane.shows_chat() {
            let band = COMPOSER.min(rect.h);
            return Some(Rect::new(rect.x, rect.bottom() - band, rect.w, band));
        }
        let view = pane.view.read(cx);
        let (bounds, cell) = (view.geometry.bounds, view.geometry.cell);
        if f32::from(cell.width) <= 0.0 || f32::from(cell.height) <= 0.0 {
            return None;
        }
        let (line, column) = {
            let terminal = pane.terminal.read(cx);
            let term = terminal.term.lock();
            let grid = term.grid();
            (grid.cursor.point.line.0 + grid.display_offset() as i32, grid.cursor.point.column.0)
        };
        let at = |value: gpui_kit::Pixels| crate::scale::design(f32::from(value));
        let (width, height) = (at(cell.width).max(1.0), at(cell.height).max(1.0));
        Some(Rect::new(at(bounds.origin.x) + width * column as f32, at(bounds.origin.y) + height * line.max(0) as f32, width, height))
    }

    /// The window is drawn again when the see-through of a float is due to end: once for a wait that is already waited for.
    pub(super) fn float_repaint(&self, in_ms: u64, cx: &mut Context<Self>) {
        let now = widgets::now();
        if self.float.repaint.get().is_some_and(|due| due > now) {
            return;
        }
        let wait = Duration::from_millis(in_ms + 20);
        self.float.repaint.set(Some(now + wait));
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    /// A key was typed in the window: when a pane of the split has the keyboard in a tab that has floats, one of them may have to turn
    /// see-through. The window is drawn again at the first key after a quiet time; the next keys only say they were typed.
    pub(in crate::workspace) fn float_key(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        if self.float.of(tab.id).is_empty() || self.float.get(tab.id, tab.focused).is_some() {
            return;
        }
        let now = widgets::now();
        let quiet = self.float.typed.get().is_none_or(|at| now.saturating_duration_since(at).as_millis() as u64 >= SEE_THROUGH_MS);
        self.float.typed.set(Some(now));
        if quiet {
            cx.notify();
        }
    }

    /// One float: its frame at `rect`, its head, the pane's body, its grips. `run` is its glide when it is on its way to a corner, `clear` how
    /// clear it is (1 at rest, less while the person types under it) and `has_it` whether it has the keyboard.
    fn render_float(&self, float: &Float, rect: Rect, run: Option<Run>, clear: f32, has_it: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let id = float.pane;
        let group = SharedString::from(format!("float-{id}"));
        // While a pane is carried no frame blocks the pointer: the zones of the panes under it take the drop, and the box that says where it
        // would land is the one the zone says.
        let carried = self.carrying.is_some();
        let head = self.float_head(id, group.clone(), has_it, cx);
        let grips = self.float_grips(float, rect, cx);
        // The frame is a card and bends as a pane's card does: its fill (the first child) and its line (the last) are skins with continuous corners (`design::skin`), and the box keeps
        // its room, its clip, its lift and the hit box that blocks the pointer.
        let skin = Skin::new(px(Form::Card.corner().points())).over_the_border(gpui_kit::px(1.0));
        let frame = div()
            .id(("float", id))
            .group(group)
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .flex()
            .flex_col()
            .shaped(Form::Card)
            .border_1()
            .shadow(cast::float_cast(&theme).shadow())
            .when(!carried, |frame| frame.occlude())
            .when(clear < 1.0, |frame| frame.opacity(clear))
            .child(skin.fill(float_fill(&theme)).element())
            // The head takes its band of the column as an empty box and is painted after the body, over a scene that lies behind the Thread (the split's head does the same: `pane_view`, b4679).
            .child(div().h(px(HEAD)).flex_none())
            .children(self.pane_body(id, rect, has_it, false, cx))
            .child(head)
            .children(grips)
            .child(skin.ring(if has_it { theme.pane_focus } else { design::edge_on(&theme, float_fill(&theme)) }, gpui_kit::px(1.0)).element());
        let frame = probe::named(frame, move || format!("float-{id}"));
        match run {
            Some(run) => frame
                .with_animation(("float-snap", (run.number << 16) | u64::from(id)), Animation::new(SNAP), move |frame, done| {
                    let at = super::super::zoom::eased_rect(run.from, run.to, done);
                    frame.left(px(at.x)).top(px(at.y))
                })
                .into_any_element(),
            None => frame.into_any_element(),
        }
    }

    /// The slim head: the pane's tile and name (what a float is picked up by: carried to a corner, or against another pane), and at its end
    /// Minimize, Return and Close, which come with the pointer. A double press on it returns the float; a right press opens the pane's menu.
    /// It lies over the top of the frame (`HEAD` of it, which the frame keeps free with an empty box) so that it can be painted after the body.
    fn float_head(&self, id: PaneId, group: SharedString, has_it: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let look = self.float_look(id, cx);
        let label = SharedString::from(look.name.clone());
        let [tile, name] = self.head_marks(id, look, has_it, cx);
        let picked_up = probe::named(
            div()
                .id(("float-drag", id))
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .gap(px(HEAD_MARKS_GAP))
                .cursor_grab()
                .on_drag(DraggedPane { id, label }, {
                    let this = cx.entity().downgrade();
                    move |carried, _, _, cx| park::ghost::take_up(&this, carried, theme, cx)
                })
                .child(tile)
                .child(name),
            move || format!("float-drag-{id}"),
        );
        // The minus puts the float away: its chip stands in the strip along the foot of the tab until a press brings it back (`minimize.rs`).
        let minimize = probe::named(
            controls::icon_button(("float-minimize-button", id), assets::MINUS, theme)
                .chrome()
                .shown_with(group.clone())
                .tip(tr!("Minimize"), None)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.minimize_float(id, window, cx);
                })),
            move || format!("float-minimize-{id}"),
        );
        let back = probe::named(
            controls::icon_button(("float-return-button", id), assets::PIP_BACK, theme)
                .chrome()
                .shown_with(group.clone())
                .tooltip(widgets::tip(tr!("Dock pane"), None, crate::keymap::live::tip_keys("pop-out-pane", "\u{2303}\u{2318}P"), theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.return_to_split(id, window, cx);
                })),
            move || format!("float-return-{id}"),
        );
        let close = probe::named(
            controls::icon_button(("float-close-button", id), assets::CLOSE, theme)
                .chrome()
                .shown_with(group)
                .tip(tr!("Close pane"), crate::keymap::live::keys_or("close-pane", "\u{2318}W"))
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.request_close_pane(id, event.click_count() > 1, window, cx);
                })),
            move || format!("float-close-{id}"),
        );
        let head = div()
            .id(("float-head", id))
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(HEAD))
            .flex()
            .items_center()
            .gap(px(HEAD_BUTTONS_GAP))
            .pl(px(HEAD_ROOM_START))
            .pr(px(HEAD_ROOM_END))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    this.focus_pane(id, window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_head_menu(id, event.position, window, cx);
                }),
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.click_count() > 1 {
                    this.return_to_split(id, window, cx);
                }
            }))
            .child(picked_up)
            .child(minimize)
            .child(back)
            .child(close);
        probe::named(head, move || format!("float-head-{id}")).into_any_element()
    }

    /// The two marks that the head of a float is made of: the pane's tile and its name. The head of a float and the head that its card wears while it moves (`morph.rs`) both take them from
    /// here, so that a card that turns into a float changes none of what it says.
    pub(super) fn head_marks(&self, id: PaneId, look: FloatLook, has_it: bool, cx: &mut Context<Self>) -> [gpui_kit::AnyElement; 2] {
        let theme = self.theme;
        let FloatLook { name, tint, face, status } = look;
        // The head of a float is a pane's head: a Thread with its live line up tells its work by that line (A829).
        let line_up = self.pane_line_up(id, cx);
        [
            div()
                .flex_none()
                .child(mark::tile_with(tabs::DISC, tint, face, status, theme, move |sign| {
                    crate::work_motion::mark(crate::work_motion::Place::Head, sign, line_up, theme.working(), crate::work_motion::Beat::own((HEAD_MARK, id)))
                }))
                .into_any_element(),
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(px(HEAD_NAME_SIZE))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(if has_it { theme.text } else { theme.text_dim })
                .child(SharedString::from(name))
                .into_any_element(),
        ]
    }

    /// The three grips of a float, on its inner edges (the ones that face the middle of the tab): the edge across, the edge down and the corner
    /// between them. A press on one holds it (`grab_float`) and the pointer moving with it drags it.
    fn float_grips(&self, float: &Float, rect: Rect, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let id = float.pane;
        let on_left = !float.corner.at_left();
        let on_top = !float.corner.at_top();
        let diagonal = float.corner.at_left() == float.corner.at_top();
        let place = |grip: Grip, x: f32, y: f32, w: f32, h: f32| -> gpui_kit::AnyElement {
            let (name, word): (&'static str, &'static str) = match grip {
                Grip::Corner => ("float-grip-corner", "corner"),
                Grip::Across => ("float-grip-across", "across"),
                Grip::Down => ("float-grip-down", "down"),
            };
            let element = div().id((name, id)).absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h));
            let element = match grip {
                Grip::Across => element.cursor_ew_resize(),
                Grip::Down => element.cursor_ns_resize(),
                // The corner that lies between a float's inner edges runs along the diagonal that goes through the float's own corner.
                Grip::Corner if diagonal => element.cursor_nwse_resize(),
                Grip::Corner => element.cursor_nesw_resize(),
            };
            let element = element.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.grab_float(id, grip, event.position, event.click_count, window, cx);
                }),
            );
            probe::named(element, move || format!("float-grip-{word}-{id}")).into_any_element()
        };
        let (side_x, foot_y) = (if on_left { 0.0 } else { rect.w - GRIP_EDGE }, if on_top { 0.0 } else { rect.h - GRIP_EDGE });
        let (corner_x, corner_y) = (if on_left { 0.0 } else { rect.w - GRIP_CORNER }, if on_top { 0.0 } else { rect.h - GRIP_CORNER });
        vec![
            place(Grip::Across, side_x, if on_top { GRIP_CORNER } else { 0.0 }, GRIP_EDGE, (rect.h - GRIP_CORNER).max(0.0)),
            place(Grip::Down, if on_left { GRIP_CORNER } else { 0.0 }, foot_y, (rect.w - GRIP_CORNER).max(0.0), GRIP_EDGE),
            place(Grip::Corner, corner_x, corner_y, GRIP_CORNER, GRIP_CORNER),
        ]
    }

    /// What the pane `id` is called and how it looks and stands, as the head of its float shows it and the chip that stands for it.
    pub(in crate::workspace) fn float_look(&self, id: PaneId, cx: &gpui_kit::App) -> FloatLook {
        let (process, dead) = match self.panes.get(&id) {
            Some(pane) => {
                let terminal = pane.terminal.read(cx);
                (terminal.process.clone(), terminal.exited.is_some() || terminal.lost)
            }
            None => (None, false),
        };
        let tile = mark::head_tile(self.badges(&[id], &self.agents(cx)).first(), process.as_deref());
        let status = if dead { Some(mark::Status::Failed) } else { crate::notify::marks::keep(tile.status) };
        FloatLook { name: self.head_title(id, cx), tint: tile.tint, face: tile.face, status }
    }

    /// A press on a grip of the float `pane`: the resize begins (a double press gives the float back its first size).
    pub(in crate::workspace) fn grab_float(&mut self, pane: PaneId, grip: Grip, at: gpui_kit::Point<gpui_kit::Pixels>, clicks: usize, window: &Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active).map(|tab| tab.id) else { return };
        let Some(float) = self.float.get(tab, pane).copied() else { return };
        if clicks > 1 {
            if let Some(float) = self.float.get_mut(tab, pane) {
                float.size = None;
            }
            self.float.grab = None;
            self.touch(cx);
            cx.notify();
            return;
        }
        let area = self.panes_area(window);
        let from = (crate::scale::design(f32::from(at.x)), crate::scale::design(f32::from(at.y)));
        self.float.grab = Some(Grab { tab, pane, grip, from, before: model::size_in(area, float.size) });
    }

    /// The pointer moved with a grip held: the float is the size the grip's move makes it, held to the least and the most.
    pub(in crate::workspace) fn drag_float(&mut self, event: &MouseMoveEvent, window: &Window, cx: &mut Context<Self>) {
        let Some(grab) = self.float.grab else { return };
        if event.pressed_button != Some(MouseButton::Left) {
            self.float.grab = None;
            self.touch(cx);
            return;
        }
        let Some(float) = self.float.get(grab.tab, grab.pane).copied() else {
            self.float.grab = None;
            return;
        };
        let area = self.panes_area(window);
        let (x, y) = (crate::scale::design(f32::from(event.position.x)), crate::scale::design(f32::from(event.position.y)));
        let size = model::resized(area, float.corner, grab.before, grab.grip, x - grab.from.0, y - grab.from.1);
        if let Some(float) = self.float.get_mut(grab.tab, grab.pane)
            && float.size != Some(size)
        {
            float.size = Some(size);
            self.touch(cx);
            cx.notify();
        }
    }

    /// The button is up: a resize that was on is over (and saved with the layout).
    pub(in crate::workspace) fn let_go_of_float(&mut self, cx: &mut Context<Self>) {
        if self.float.grab.take().is_some() {
            self.touch(cx);
            cx.notify();
        }
    }
}

/// The ring round the pane under a float that has the keyboard: it says whose float it is, and is gone when the float docks or closes (it is
/// drawn from what is, on every frame). It has no listener and no hit box, and a script knows it as `float-ring-N`, N the pane it is round.
fn owner_ring(owner: PaneId, rect: Rect, theme: Theme) -> gpui_kit::AnyElement {
    // The box keeps the ring's width as a border with no colour, which is what the probe name measures from, and the ring is a skin over it with the corners of the card.
    let ring = div()
        .absolute()
        .left(px(rect.x))
        .top(px(rect.y))
        .w(px(rect.w))
        .h(px(rect.h))
        .shaped(Form::Control)
        .border_2()
        .child(Skin::new(px(Form::Card.corner().points())).over_the_border(gpui_kit::px(2.0)).ring(theme.pane_focus.opacity(OWNER_RING), gpui_kit::px(2.0)).element());
    probe::named(ring, move || format!("float-ring-{owner}")).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32) -> Rect {
        Rect::new(x, 10.0, 300.0, 200.0)
    }

    fn after(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    #[test]
    fn a_float_that_stands_in_another_corner_than_before_glides_from_where_it_was() {
        let start = Instant::now();
        let mut memory = Memory::default();
        memory.look(7, &[(2, Corner::BottomRight, rect(600.0))], start);
        assert!(memory.running(start).is_empty(), "nothing has changed on the first frame");
        memory.look(7, &[(2, Corner::BottomRight, rect(600.0))], after(start, 16));
        assert!(memory.running(after(start, 16)).is_empty(), "a frame like the last one is no run");
        memory.look(7, &[(2, Corner::TopLeft, rect(12.0))], after(start, 32));
        let runs = memory.running(after(start, 40));
        assert_eq!(runs.len(), 1);
        assert_eq!((runs[0].pane, runs[0].from, runs[0].to), (2, rect(600.0), rect(12.0)));
    }

    #[test]
    fn a_float_that_only_grew_or_was_never_seen_has_nothing_to_come_from() {
        let start = Instant::now();
        let mut memory = Memory::default();
        memory.look(7, &[(2, Corner::BottomRight, rect(600.0))], start);
        // The same corner in a box that is another: a resize, which follows the pointer and glides nowhere.
        memory.look(7, &[(2, Corner::BottomRight, rect(500.0)), (3, Corner::TopLeft, rect(12.0))], after(start, 16));
        assert!(memory.running(after(start, 20)).is_empty());
    }

    #[test]
    fn a_run_ends_after_its_time_and_a_looking_again_keeps_its_number() {
        let start = Instant::now();
        let mut memory = Memory::default();
        memory.look(7, &[(2, Corner::BottomRight, rect(600.0))], start);
        memory.look(7, &[(2, Corner::TopLeft, rect(12.0))], after(start, 10));
        let number = memory.running(after(start, 11))[0].number;
        memory.look(7, &[(2, Corner::TopLeft, rect(12.0))], after(start, 100));
        assert_eq!(memory.running(after(start, 100))[0].number, number, "the same frame again does not begin another");
        assert!(memory.running(after(start, 10 + SNAP_MS)).is_empty(), "after its time the float is where it is");
    }

    #[test]
    fn another_tab_in_front_drops_the_runs() {
        let start = Instant::now();
        let mut memory = Memory::default();
        memory.look(7, &[(2, Corner::BottomRight, rect(600.0))], start);
        memory.look(7, &[(2, Corner::TopLeft, rect(12.0))], after(start, 10));
        assert!(!memory.running(after(start, 20)).is_empty());
        memory.look(8, &[(5, Corner::BottomRight, rect(600.0))], after(start, 30));
        assert!(memory.running(after(start, 40)).is_empty(), "a tab that was left does not go on moving");
    }
}
