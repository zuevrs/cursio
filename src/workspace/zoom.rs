//! One pane of a tab made as large as the tab, and put back. Only what is drawn changes: the tree of the tab is not touched (see
//! `layout::Node::layout_zoomed`), and the panes that are not drawn are still there and still run: their output is read, what their
//! agents say of themselves reaches the rail, and `cursio read` reaches their screens. What a program is told of its size follows
//! what is drawn (a view reports its bounds), so the zoomed pane grows and the others keep the size they last had. With
//! motion wanted (`widgets::moves()`: not in a scripted run, not with reduced motion) the pane gets there on a spring (`SOFT` of
//! `design::springs`: quick at first, no swing, about a quarter of a second): a box that is what the pane was grows or shrinks to
//! what it is, and the pane inside it is already the size it will be, so that its program is told of its size once and not on every
//! frame of the way. A zoom that is put back while it grows turns the box where it is drawn, at the speed it has, and does not
//! begin from where the first move was meant to end. Without motion the pane is as large as the tab on the frame after the key.

use super::*;
use crate::design::springs::{self, Glide};
use crate::design::{Form, Shaped};

const ZOOM_DOT_TOP: f32 = 5.0;
const ZOOM_DOT_RIGHT: f32 = 12.0;
const ZOOM_DOT_SIZE: f32 = 5.0;

/// A pane's rectangle `done` (0 to 1) of the way from where it was to where it is, on the spring that the panes of a split move on (`springs::PANE`,
/// `split_motion`), so that a snap and a split are one curve: quick at first, a hair past the end and back. The snap of a float takes its way from here.
pub(super) fn eased_rect(from: Rect, to: Rect, done: f32) -> Rect {
    let way = springs::PANE.ease(done.clamp(0.0, 1.0));
    let step = |from: f32, to: f32| from + (to - from) * way;
    Rect::new(step(from.x, to.x), step(from.y, to.y), step(from.w, to.w), step(from.h, to.h))
}

/// A pane's box as the four numbers that a move carries: where it begins and how big it is.
pub(super) fn quad(rect: Rect) -> [f32; 4] {
    [rect.x, rect.y, rect.w, rect.h]
}

/// The box that four numbers of a move say.
pub(super) fn rect_of(quad: [f32; 4]) -> Rect {
    Rect::new(quad[0], quad[1], quad[2], quad[3])
}

type DrawnPanes = Vec<(PaneId, Rect)>;

/// A run of the zoom: the move of each pane that it moves, from where the pane was drawn to where it is, and its number (an animation is
/// keyed by it, so that each run begins from its beginning).
struct Run {
    glides: Vec<(PaneId, Glide<4>)>,
    number: u64,
}

/// What the transition of a zoom keeps between two frames. It lives in the window's keyed state, so that the workspace has
/// no field for it.
#[derive(Default)]
struct ZoomMemory {
    /// The tab in front on the last frame, the pane of it that was zoomed, and where its panes were drawn.
    seen: Option<(u64, Option<PaneId>, DrawnPanes)>,
    /// The run that is on, or the last one that was.
    run: Option<Run>,
    runs: u64,
}

impl ZoomMemory {
    /// Looks at a frame: a run begins when the pane that is zoomed in the tab in front is not the one that was on the frame
    /// before, and a run is dropped when another tab comes to the front. A pane that the run before was still moving is turned
    /// from where it is drawn now, with the speed it has (`Glide::retarget`); every other pane begins at rest where it was drawn.
    fn look(&mut self, tab: u64, zoomed: Option<PaneId>, drawn: &[(PaneId, Rect)], now: Instant) {
        match self.seen.take() {
            Some((was_tab, was_zoomed, was_drawn)) if was_tab == tab && was_zoomed != zoomed => {
                self.runs += 1;
                let before = self.run.take();
                let glides = drawn
                    .iter()
                    .filter_map(|(id, rect)| {
                        let to = quad(*rect);
                        let on_its_way = before.as_ref().and_then(|run| run.glides.iter().find(|(pane, _)| pane == id)).map(|(_, glide)| *glide);
                        if let Some(mut glide) = on_its_way.filter(|glide| !glide.settled(now)) {
                            glide.retarget(to, now);
                            return Some((*id, glide));
                        }
                        let (_, from) = was_drawn.iter().find(|(pane, _)| pane == id)?;
                        Some((*id, Glide::between(springs::pane(), quad(*from), to, now)))
                    })
                    .collect();
                self.run = Some(Run { glides, number: self.runs });
            }
            Some((was_tab, ..)) if was_tab != tab => self.run = None,
            _ => {}
        }
        self.seen = Some((tab, zoomed, drawn.to_vec()));
    }

    /// The move of `pane` in the run that is on, and the number of that run. None when no run is on or it is over for the pane, for a pane that
    /// was not drawn before (it has nothing to come from), and for a pane that is drawn somewhere else than the move is going (the window was
    /// resized on the way: the pane is at its place at once).
    fn from(&self, pane: PaneId, now: Instant, to: Rect) -> Option<(Glide<4>, u64)> {
        let run = self.run.as_ref()?;
        let (_, glide) = run.glides.iter().find(|(id, _)| *id == pane)?;
        (glide.target() == quad(to) && !glide.settled(now)).then_some((*glide, run.number))
    }
}

impl Workspace {
    /// What the zoom button of a pane shows: nothing when the pane is alone in its tab (it has all of it), else whether it
    /// is the one that is zoomed.
    pub(super) fn zoom_state(&self, id: PaneId) -> Option<bool> {
        // In Zen mode the zoom is the window's to hold and is no choice of the pane's: it draws no button or chip for it (`zen.rs`).
        if self.zen_on() {
            return None;
        }
        let tab = self.tabs.get(self.active)?;
        tab.root.zoomable(id).then(|| tab.zoomed == Some(id))
    }

    /// Zooms the pane `id`, or puts the zoomed one back: the key, the button on the pane, the chip and the palette all come
    /// here. A pane that is alone in its tab has all of it already, and says so.
    pub(super) fn toggle_zoom(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        // A float is in no tree and has no room to fill: the zoom of a float is the zoom of the pane it floats over, and the float stays over it.
        let id = self.tabs.get(self.active).and_then(|tab| self.float.get(tab.id, id).map(|float| self.float.owner(tab, float))).unwrap_or(id);
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        if layout::keep_zoom(tab.zoomed, &tab.root).is_some() {
            tab.zoomed = None;
        } else if tab.root.zoomable(id) {
            tab.zoomed = Some(id);
            tab.focused = id;
        } else {
            self.say_plain_here(tr!("This tab has one pane: it has all of it already").to_string(), cx);
            return;
        }
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    pub(super) fn on_zoom_pane(&mut self, _: &ZoomPane, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::ZoomPane, window, cx);
    }

    /// The button on a pane's header that zooms it, or puts it back when it is the zoomed one.
    pub(super) fn zoom_button(&self, id: PaneId, zoomed: bool, group: SharedString, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        probe::named(
            controls::icon_button(("pane-zoom", id), if zoomed { assets::MINIMIZE } else { assets::MAXIMIZE }, theme)
                .chrome()
                .shown_with(group)
                .tooltip(widgets::tip(if zoomed { tr!("Unzoom") } else { tr!("Zoom") }, None, crate::keymap::live::tip_keys("zoom-pane", "\u{21e7}\u{2318}\u{21a9}"), theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.toggle_zoom(id, window, cx);
                })),
            move || format!("pane-zoom-{id}"),
        )
    }

    /// What the header of the zoomed pane says, quietly: that it is, and a click on it puts the panes back.
    pub(super) fn zoomed_chip(&self, id: PaneId, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let quiet = crate::design::quiet(&theme);
        probe::named(
            div()
                .id(("pane-zoomed", id))
                .flex_none()
                .h(px(18.0))
                .px(px(7.0))
                .flex()
                .items_center()
                .shaped(Form::Round)
                .cursor_pointer()
                .bg(quiet.fill)
                .map(|chip| crate::controls::fade_fill(chip, quiet.hover))
                .text_size(px(11.0))
                .text_color(theme.text_dim)
                .tooltip(widgets::tip(tr!("Put the panes back"), None, crate::keymap::live::tip_keys("zoom-pane", "\u{21e7}\u{2318}\u{21a9}"), theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.toggle_zoom(id, window, cx);
                }))
                .child(tr!("Zoomed")),
            move || format!("pane-zoomed-{id}"),
        )
    }

    /// The mark of a tab that has a pane zoomed: a small dot at the corner of its chip, or of its row.
    pub(super) fn zoom_dot(&self, ix: usize) -> impl IntoElement {
        probe::named(
            div().absolute().top(px(ZOOM_DOT_TOP)).right(px(ZOOM_DOT_RIGHT)).size(px(ZOOM_DOT_SIZE)).shaped(Form::Round).bg(self.theme.text),
            move || format!("tab-zoom-{ix}"),
        )
    }

    /// What the harness is told of how the tab in front is drawn: the rectangle of each pane that is drawn, and while a pane
    /// is zoomed, the rectangles the tree gives all of them (they are what the panes get back when it is put back).
    pub(super) fn zoom_report(&self) -> String {
        let Some(tab) = self.tabs.get(self.active) else {
            return String::new();
        };
        let rects = |layout: &Layout| -> String {
            layout
                .panes
                .iter()
                .map(|(id, rect)| format!("{id}=({:.0},{:.0},{:.0}x{:.0})", rect.x, rect.y, rect.w, rect.h))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut out = format!("drawn: {}\n", rects(&self.layout));
        // The zoomed pane has all the room there is, so that is the area the tree divides.
        if let Some(zoomed) = layout::keep_zoom(tab.zoomed, &tab.root)
            && let Some(area) = self.layout.rect_of(zoomed)
        {
            out.push_str(&format!("tree: {}\n", rects(&tab.root.layout(area, pane_gap()))));
        }
        out
    }

    /// The panes of the tab in front, as the layer draws them. Where a pane has just been zoomed or put back, its card is
    /// the size it will be inside a box that grows or shrinks from what the pane was to what it is (a spring, `springs::SOFT`); the box
    /// is over the other panes, which stand where they will be. The panes of a split or a close are in boxes of the same kind
    /// (`split_motion`). Without motion every pane is its card.
    pub(super) fn render_panes(
        &self,
        panes: &[(PaneId, Rect)],
        focused: PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<gpui_kit::AnyElement> {
        let mut moving: Vec<(PaneId, Glide<4>, Rect, u64)> = Vec::new();
        if springs::chrome_moves()
            && let Some(tab) = self.tabs.get(self.active)
        {
            let zoomed = layout::keep_zoom(tab.zoomed, &tab.root);
            let memory = window.use_keyed_state("pane-zoom-memory", cx, |_, _| ZoomMemory::default());
            // The motion clock and not the wall's: a script and a test that pin it (`widgets::step_clock_in_test`) say how far the zoom has gone.
            let now = widgets::now();
            memory.update(cx, |memory, _| memory.look(tab.id, zoomed, panes, now));
            let memory = memory.read(cx);
            for (id, rect) in panes {
                if let Some((glide, run)) = memory.from(*id, now, *rect) {
                    moving.push((*id, glide, *rect, run));
                }
            }
        }
        // A split or a close moves the panes that take part in it in boxes too (`split_motion`); one that the zoom is moving is left to it.
        let mut sliding = self.split_slides(panes, window, cx);
        sliding.retain(|slide| moving.iter().all(|(zoomed, ..)| *zoomed != slide.pane));
        // The system's glass under each pane's card (`pane_glass`): a pane that a zoom or a split carries in a box has none while it is carried.
        let carried: Vec<PaneId> = moving.iter().map(|(id, ..)| *id).chain(sliding.iter().map(|slide| slide.pane)).collect();
        self.place_pane_glass(panes, &carried, window);
        let theme = self.theme;
        // On a sheet (`sheet_look`) the lift of the whole of it lies under every card, as each card's own does on cards.
        let mut layer = self.sheet_under(panes);
        layer.reserve(panes.len());
        for (id, rect) in panes {
            if moving.iter().all(|(moves, ..)| moves != id) && sliding.iter().all(|slide| slide.pane != *id) {
                layer.push(self.render_pane_card(*id, *rect, *id == focused, None, window, cx));
            }
        }
        let mut heads = Vec::new();
        for slide in &sliding {
            layer.push(self.slide_card(slide, slide.pane == focused, &mut heads, window, cx));
        }
        // What a pane's ring (`pane_ring`) is drawn round: its card, or the box that it is in on its way. While the zoom moves a pane the rings wait:
        // a box that grows over the others, or the panes that come back under a box that shrinks, would have the line of a ring float over them.
        let ring_panes: Vec<(PaneId, Rect)> = if moving.is_empty() {
            panes.iter().map(|(id, rect)| (*id, sliding.iter().find(|slide| slide.pane == *id).map_or(*rect, |slide| slide.at))).collect()
        } else {
            Vec::new()
        };
        // The seams of a sheet wait while any pane is in a box on its way, as the rings do (`sheet_look`).
        let at_rest = moving.is_empty() && sliding.is_empty();
        for (id, glide, to, run) in moving {
            // The card is laid out at the size it will have, at the corner of the box: a box that shrinks or grows round
            // it shows more or less of it, and the program in it is asked to be one size.
            let card = self.render_pane_card(id, Rect::new(0.0, 0.0, to.w, to.h), id == focused, Some((to, &mut heads)), window, cx);
            // The box has the corners of the place the pane is going to: all four of a card, and on a sheet the ones that are the sheet's (`sheet_look`).
            let shape = self.card_shape(id);
            // The box is where the move is now, which is where the last run left it when this one turns it half way; the animation is as long as
            // the move, and `done` of it is the same part of the move's time.
            let (from, time) = (rect_of(glide.at(widgets::now())), glide.run().max(Duration::from_millis(1)));
            layer.push(
                sheet_look::rounded_by(div().absolute().left(px(from.x)).top(px(from.y)).w(px(from.w)).h(px(from.h)).overflow_hidden(), shape.radii)
                    // The colour of a card on the window's ground, as the card is at rest (`card_on_ground`), in the corner that the card has (`design::skin`).
                    .child(shape.skin().fill(theme.card_on_ground()).element())
                    .child(card)
                    .with_animation(("pane-zooms", (run << 16) | u64::from(id)), Animation::new(time), move |boxed, done| {
                        let at = rect_of(glide.after(time.mul_f32(done.clamp(0.0, 1.0))));
                        boxed.left(px(at.x)).top(px(at.y)).w(px(at.w)).h(px(at.h))
                    })
                    .into_any_element(),
            );
        }
        // On a sheet: the line on each seam, which a hand takes hold of, and the line of a card round the whole (`sheet_look`). Nothing on cards, which have the gap of each divider.
        layer.extend(self.sheet_over(at_rest, cx));
        layer.extend(heads);
        // A pane whose agent ended out of sight wears a ring until it is seen, over the panes (`pane_ring`).
        layer.extend(self.render_rings(&ring_panes, window, cx));
        // No strip comes to the pane that gets the keyboard: it did (`focus_cue`, 0.26 s along the top edge and 0.24 s of fade) and was taken out at his word (A669,
        // `build201_tabs_calm` t3). The pane's own line and the ring of `pane_ring` are what says where the keyboard is.
        layer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::new(x, y, w, h)
    }

    fn after(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    /// Whether two boxes are one to a thousandth of a point (a move asked for at its beginning gives back what it began with, up to what a float costs).
    fn near(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
    }

    #[test]
    fn a_pane_goes_from_where_it_was_to_where_it_is() {
        let (from, to) = (rect(10.0, 20.0, 300.0, 200.0), rect(0.0, 0.0, 900.0, 600.0));
        assert_eq!(eased_rect(from, to, 0.0), from);
        assert_eq!(eased_rect(from, to, 1.0), to);
        // Out of range is held to the ends: an animation may overshoot by a frame.
        assert_eq!(eased_rect(from, to, -0.5), from);
        assert_eq!(eased_rect(from, to, 1.5), to);
    }

    #[test]
    fn at_the_same_progress_the_snap_and_the_splits_spring_give_the_same_fraction() {
        use crate::config::AnimationStyle;
        // A move of one point in each of the four numbers of a box, so that each number of the box is the fraction itself.
        let (from, to) = (rect(0.0, 0.0, 0.0, 0.0), rect(1.0, 1.0, 1.0, 1.0));
        // The split moves a pane on a `Glide` of `springs::PANE` (`split_motion`): the same move, read `done` of the spring's run after it began.
        let split = Glide::between(springs::PANE, quad(from), quad(to), Instant::now());
        let run = springs::PANE.ease_run();
        for style in [AnimationStyle::Snappy, AnimationStyle::Natural] {
            springs::set_style(style);
            for step in 1..20 {
                let done = step as f32 / 20.0;
                let snap = quad(eased_rect(from, to, done));
                let theirs = split.after(run.mul_f32(done));
                for (ours, split) in snap.iter().zip(theirs) {
                    assert!((ours - split).abs() < 1e-3, "{style:?} at {done}: the snap is {snap:?}, the split's spring {theirs:?}");
                }
            }
        }
        springs::set_style(AnimationStyle::Snappy);
    }

    #[test]
    fn a_zoom_begins_a_run_from_where_the_panes_were_drawn() {
        let (start, cell, whole) = (Instant::now(), rect(8.0, 8.0, 400.0, 300.0), rect(8.0, 8.0, 900.0, 600.0));
        let mut memory = ZoomMemory::default();
        memory.look(7, None, &[(1, cell), (2, rect(416.0, 8.0, 400.0, 300.0))], start);
        assert!(memory.from(1, start, cell).is_none(), "nothing has changed on the first frame");
        memory.look(7, None, &[(1, cell), (2, rect(416.0, 8.0, 400.0, 300.0))], after(start, 16));
        assert!(memory.from(1, after(start, 16), cell).is_none(), "a frame like the last one is not a run");
        memory.look(7, Some(1), &[(1, whole)], after(start, 32));
        let (glide, run) = memory.from(1, after(start, 40), whole).expect("the zoomed pane comes from its cell");
        assert_eq!(run, 1);
        assert!(near(glide.at(after(start, 32)), quad(cell)), "it begins in its cell, at rest");
        assert_eq!(glide.target(), quad(whole));
        assert!(memory.from(3, after(start, 40), whole).is_none(), "a pane that was not drawn before has nothing to come from");
        assert!(memory.from(1, after(start, 40), cell).is_none(), "a pane that is drawn somewhere else than the move goes is at its place at once");
    }

    #[test]
    fn a_run_is_over_when_its_move_is_and_the_same_frame_does_not_begin_another() {
        let (start, cell, whole) = (Instant::now(), rect(8.0, 8.0, 400.0, 300.0), rect(8.0, 8.0, 900.0, 600.0));
        let mut memory = ZoomMemory::default();
        memory.look(7, Some(1), &[(1, whole)], start);
        memory.look(7, None, &[(1, cell)], after(start, 10));
        let (glide, run) = memory.from(1, after(start, 11), cell).expect("put back: it comes from the whole tab");
        assert!(run == 1 && near(glide.at(after(start, 10)), quad(whole)), "it begins as the whole tab");
        let time = glide.run().as_millis() as u64;
        assert!((200..=450).contains(&time), "the way from the whole tab to a cell is a quarter of a second or so: {time} ms");
        assert!(memory.from(1, after(start, 10 + time / 2), cell).is_some(), "half way it is on");
        // Looking again at the same frame, as a second render of it does, keeps the run and its number.
        memory.look(7, None, &[(1, cell)], after(start, 100));
        assert_eq!(memory.from(1, after(start, 100), cell).map(|(_, run)| run), Some(1));
        assert!(memory.from(1, after(start, 12 + time), cell).is_none(), "after its move a pane is its card");
    }

    #[test]
    fn a_zoom_put_back_half_way_turns_the_box_where_it_is_drawn_and_keeps_its_speed() {
        let (start, cell, whole) = (Instant::now(), rect(8.0, 8.0, 400.0, 300.0), rect(8.0, 8.0, 900.0, 600.0));
        let mut memory = ZoomMemory::default();
        memory.look(7, None, &[(1, cell)], start);
        memory.look(7, Some(1), &[(1, whole)], after(start, 10));
        let (first, _) = memory.from(1, after(start, 11), whole).expect("the zoom");
        let turned = after(start, 110);
        let (drawn, speed) = (first.at(turned), first.state(turned).map(|state| state.velocity));
        assert!(drawn[2] > 450.0 && drawn[2] < 890.0 && speed[2] > 100.0, "the box is on its way and goes on: {drawn:?} at {speed:?}");
        memory.look(7, None, &[(1, cell)], turned);
        let (second, run) = memory.from(1, after(start, 111), cell).expect("the run that puts it back");
        assert_eq!(run, 2);
        // At the moment it turns the box is where it was drawn, going as fast as it went: it does not begin again from the whole tab, which is where
        // the first move was meant to end and the box never was, and it does not begin from rest.
        assert!(near(second.at(turned), drawn), "{:?} against {drawn:?}", second.at(turned));
        assert!(near(second.state(turned).map(|state| state.velocity), speed), "the speed is kept");
        assert!(second.at(after(start, 111))[2] > drawn[2], "a moment later it has gone on the way it was going, and it comes back after that");
        let from_rest = Glide::between(springs::SOFT, drawn, quad(cell), turned);
        assert!(from_rest.at(after(start, 111))[2] < drawn[2], "a move that began from rest would turn back at once");
        assert_eq!(second.target(), quad(cell));
    }

    #[test]
    fn another_tab_in_front_drops_a_run_and_the_next_zoom_has_its_own_number() {
        let (start, cell, whole) = (Instant::now(), rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 400.0, 300.0));
        let mut memory = ZoomMemory::default();
        memory.look(1, None, &[(5, cell)], start);
        memory.look(1, Some(5), &[(5, whole)], after(start, 10));
        assert!(memory.from(5, after(start, 20), whole).is_some());
        memory.look(2, None, &[(6, cell)], after(start, 30));
        assert!(memory.from(5, after(start, 40), whole).is_none(), "a tab that was left does not go on moving");
        memory.look(2, Some(6), &[(6, whole)], after(start, 50));
        let (glide, run) = memory.from(6, after(start, 60), whole).expect("the next zoom");
        assert!(run == 2 && near(glide.at(after(start, 50)), quad(cell)), "the next zoom is run 2 and begins in its cell");
    }

    #[test]
    fn zoom_dot_sits_inside_the_stadium_pill_shoulder() {
        let radius = tabs::HEIGHT * 0.5;
        let dx = (radius - ZOOM_DOT_RIGHT).max(0.0);
        let dy = (radius - ZOOM_DOT_TOP).max(0.0);
        let dist = (dx * dx + dy * dy).sqrt();
        assert!(dist + ZOOM_DOT_SIZE * 0.5 < radius, "zoom dot must sit inside the rounded pill corner: dist={dist} radius={radius}");
    }
}
