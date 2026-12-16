//! A pointer that did not move brings no head (his b4681, «когда раскрываешь сайдбар - заголовок ... на доли секунды мигает хотя скрыт должен быть»). GPUI looks again, at every frame, at what lies under the pointer's last place, so when the window changes
//! under a pointer that is still (the pill of the window's buttons goes and the first head is under the place where it was, a pane is closed and the one beside it grows under the pointer, a key brings
//! another tab) the head that is newly under the pointer was drawn for the frames before its card went away, and a head flashed that nobody had asked for. The window's own pill lies over the first head
//! and takes the hover from it while it is up (that was already so); it is the frame after the press, in which the pill is gone and the card has not yet left, that lit it (`scenes/heads_g_frames.txt`).
//!
//! The rule is one: a head is lit by the person's own move. When the places of the panes (or whether a pill is up) are not what they were in the frame before and the pointer has not moved since,
//! every head is held clear until the pointer moves, except one that the pointer was moved onto and whose pane has not moved. A head that something holds open (a menu, a card of it), what a pane asks of the
//! person (`AtRest`) and the setting `always` are not the pointer's and are not held. A pane that turns into the agent's screen or back is a new pane (it has a number of its own) in the place of the old
//! one, under the pointer that pressed the button of its head: that is no change, and its head stays as the person left it. A hand that rests on the mouse slips a little when it presses a button (the one that opens the sidebar is
//! pressed exactly then), and that slip is no move either: while the heads are held, a move of less than `SLIP` points from the place where the hold began lets none of them go, and the head that GPUI
//! reports under the pointer after such a slip is not lit. This file is the rule with no window in it, and `Workspace` carries it (`heads_still`).

use super::*;
use gpui_kit::AnyElement;
use std::collections::BTreeSet;

/// How far, in points, a pointer may stray from the place where the heads were held and still be a hand at rest: the press of a button moves a mouse by a point or two, and the person
/// has not asked for a head by it. A move of this much or more is theirs.
pub(super) const SLIP: f32 = 3.0;

/// A pane's place in quarter points, so that the rounding of a glide's last step does not read as a move.
type Place = (i32, i32, i32, i32);

/// What a frame is, as far as the heads are concerned: where the panes stand and whether a pill of the window's buttons is up over the first of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Sight {
    /// The tab that is drawn: the panes of another tab, which a key brings, are other panes under the pointer even where they stand as the panes before them stood.
    tab: u64,
    panes: Vec<(PaneId, Place)>,
    pill: bool,
}

impl Sight {
    pub(super) fn of(tab: u64, panes: &[(PaneId, Rect)], pill: bool) -> Sight {
        let quarters = |points: f32| (points * 4.0).round() as i32;
        Sight { tab, panes: panes.iter().map(|(id, rect)| (*id, (quarters(rect.x), quarters(rect.y), quarters(rect.w), quarters(rect.h)))).collect(), pill }
    }

    /// Whether the window looks as it did to a pointer: the same tab, a pane in each place where one stood, the pill as it was. A pane that turns into the agent's screen or back is a new pane that
    /// stands where the old one stood, under the pointer that pressed the button of its head, so it is not a change.
    fn looks_as(&self, other: &Sight) -> bool {
        self.tab == other.tab && self.pill == other.pill && self.panes.len() == other.panes.len() && self.panes.iter().zip(&other.panes).all(|(a, b)| a.1 == b.1)
    }

    fn place_of(&self, id: PaneId) -> Option<Place> {
        self.panes.iter().find(|(pane, _)| *pane == id).map(|(_, place)| *place)
    }
}

/// What the heads know of the pointer's stillness.
#[derive(Debug, Default)]
pub(super) struct HeadsStill {
    /// The frame before this one, none before the first.
    last: Option<Sight>,
    /// Where the last move was heard, in the window's points: a move that is heard again at the same place is not a move.
    at: Option<(f32, f32)>,
    /// A move was heard since the last frame.
    moved: bool,
    /// The heads are held clear: the window changed under a pointer that has not moved since.
    held: bool,
    /// Where the pointer was when the heads were held, if a move had been heard by then: a slip is measured from there, so that a hand that drifts a point at a time still lets the heads go
    /// once it is `SLIP` away.
    held_from: Option<(f32, f32)>,
    /// The heads that the pointer was moved onto (GPUI's `on_hover`), so that the one under the pointer stays when something else changes. GPUI also says it, at every frame, of a head that a
    /// pane's move has put under a pointer that rests, so it is taken only while no head is held (`onto`).
    onto: BTreeSet<PaneId>,
    /// The heads whose buttons the pointer is on (GPUI's `on_hover` of the box that holds them). A button says its own tip, and the card of its head does not come over it.
    tools: BTreeSet<PaneId>,
}

impl HeadsStill {
    /// A frame is drawn with `now` for what the window is. A change with no move since the frame before holds the heads, and a frame that changed nothing leaves them as they are.
    pub(super) fn frame(&mut self, now: Sight) {
        let moved = std::mem::take(&mut self.moved);
        let Some(before) = self.last.replace(now.clone()) else { return };
        if before.looks_as(&now) || moved {
            return;
        }
        if !self.held {
            self.held_from = self.at;
        }
        self.held = true;
        if before.pill != now.pill {
            self.onto.clear();
        } else {
            self.onto.retain(|id| before.place_of(*id).is_some() && before.place_of(*id) == now.place_of(*id));
        }
    }

    /// The pointer moved to `at` (or is heard there again). Whether this let the heads go, so that the window is drawn again to show the one the pointer is on. While the heads are held, a move of
    /// less than `SLIP` points from where they were held is a hand at rest and lets none of them go.
    pub(super) fn hear(&mut self, at: (f32, f32)) -> bool {
        if self.at.replace(at) == Some(at) {
            return false;
        }
        if self.held && self.held_from.is_some_and(|from| (at.0 - from.0).hypot(at.1 - from.1) < SLIP) {
            return false;
        }
        self.moved = true;
        std::mem::replace(&mut self.held, false)
    }

    /// GPUI said that the pointer is now on the head of `id` or has left it. It says so for a move, and also at the frame in which a pane has moved so that its head is under a pointer that
    /// did not: while the heads are held that is the only way it can come, for a move lets them go first (`hear` runs in the capture phase, before the head hears the move), and the person
    /// has not chosen that head. So a head is noted as moved onto only while none is held.
    pub(super) fn onto(&mut self, id: PaneId, on: bool) {
        if on {
            if !self.held {
                self.onto.insert(id);
            }
        } else {
            self.onto.remove(&id);
        }
    }

    /// Whether the head of `id` may be lit by what lies under the pointer.
    pub(super) fn lights(&self, id: PaneId) -> bool {
        !self.held || self.onto.contains(&id)
    }

    /// GPUI said that the pointer is now on the buttons of the head of `id` or has left them. Whether that changed anything, so that the head is drawn again without its card or with it.
    pub(super) fn on_tools(&mut self, id: PaneId, on: bool) -> bool {
        if on {
            self.tools.insert(id)
        } else {
            self.tools.remove(&id)
        }
    }

    /// Whether the pointer is on a button of the head of `id`: the card of the head does not come then, the button's own tip does.
    pub(super) fn on_a_button(&self, id: PaneId) -> bool {
        self.tools.contains(&id)
    }

    /// The pane `id` is closed. The press of its own close button is a press on the buttons of its head, and a head that is no longer drawn never says that the pointer left them, so the pane
    /// would be kept as under the pointer for as long as the window is.
    pub(super) fn forget(&mut self, id: PaneId) {
        self.onto.remove(&id);
        self.tools.remove(&id);
    }
}

impl Workspace {
    /// What the window is in this frame as far as the heads are concerned (`HeadsStill::frame`).
    pub(super) fn heads_sight(&self) -> Sight {
        Sight::of(self.tabs[self.active].id, &self.layout.panes, self.sidebar.chrome.pill_is_up())
    }

    /// The ear of the heads: a layer that paints nothing and hears, in the capture phase, where the pointer moves, so that a head is lit only by a move that was made (`HeadsStill`).
    pub(super) fn heads_ear(&self, cx: &mut Context<Self>) -> AnyElement {
        let this = cx.weak_entity();
        canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                let moved = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.capture() {
                        let at = (f32::from(event.position.x), f32::from(event.position.y));
                        let _ = moved.update(cx, |workspace, cx| {
                            if workspace.heads_still.hear(at) {
                                cx.notify();
                            }
                        });
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32) -> Rect {
        Rect { x, y: 10.0, w: 400.0, h: 600.0 }
    }

    fn sight(first: f32, pill: bool) -> Sight {
        Sight::of(7, &[(1, rect(first)), (2, rect(first + 410.0))], pill)
    }

    #[test]
    fn the_first_frame_and_a_frame_that_changed_nothing_hold_no_head() {
        let mut still = HeadsStill::default();
        still.frame(sight(10.0, false));
        assert!(still.lights(1) && still.lights(2), "nothing has changed yet");
        still.frame(sight(10.0, false));
        assert!(still.lights(1) && still.lights(2), "and nothing changed in the next frame either");
    }

    #[test]
    fn a_pane_that_moves_under_a_pointer_that_did_not_move_brings_no_head_until_the_pointer_moves() {
        let mut still = HeadsStill::default();
        still.frame(sight(10.0, false));
        still.frame(sight(250.0, false));
        assert!(!still.lights(1) && !still.lights(2), "the panes moved and the pointer did not");
        still.frame(sight(250.0, false));
        assert!(!still.lights(1), "a frame that changes nothing does not let them go");
        assert!(still.hear((300.0, 20.0)), "the first move lets them go and asks for a frame");
        assert!(still.lights(1) && still.lights(2), "the pointer moved: the head under it is the hit test's");
        still.frame(sight(250.0, false));
        assert!(still.lights(1), "and it stays so while nothing else changes");
    }

    #[test]
    fn a_move_that_is_heard_at_the_same_place_is_not_a_move() {
        let mut still = HeadsStill::default();
        assert!(!still.hear((5.0, 5.0)), "the first place is a move, and nothing was held that it could let go");
        still.frame(sight(10.0, false));
        still.frame(sight(250.0, false));
        assert!(!still.hear((5.0, 5.0)), "the same place again changes nothing");
        assert!(!still.lights(1), "so the heads are still held");
        // Mended with the slip: a place a point away used to be a move; it is the hand at rest now, and a place `SLIP` away is the move.
        assert!(!still.hear((6.0, 5.0)), "a place a point away is a hand at rest");
        assert!(still.hear((5.0 + SLIP, 5.0)), "a place `SLIP` away is a move");
    }

    #[test]
    fn a_slip_of_a_hand_at_rest_lets_no_head_go_and_lights_none_that_gpui_finds_under_the_pointer() {
        let mut still = HeadsStill::default();
        still.hear((300.0, 20.0));
        still.frame(sight(10.0, false));
        still.frame(sight(250.0, false));
        assert!(!still.lights(1), "the panes moved under a pointer that did not");
        assert!(!still.hear((301.0, 20.5)), "the press of a button moves a mouse by a point: not a move");
        // GPUI says the head under the pointer is hovered, as it does after any move.
        still.onto(1, true);
        assert!(!still.lights(1) && !still.lights(2), "a slip is not the person's choice of the head that it finds under the pointer");
        assert!(still.hear((300.0 + SLIP, 20.0)), "a move of `SLIP` is theirs, and asks for a frame");
        still.onto(1, true);
        assert!(still.lights(1) && still.lights(2), "and from then on the heads are the pointer's");
    }

    #[test]
    fn a_head_that_gpui_finds_under_a_pointer_that_did_not_move_is_not_lit() {
        let mut still = HeadsStill::default();
        still.hear((300.0, 20.0));
        still.frame(sight(10.0, false));
        // GPUI says that the pointer is on the head of the pane that was moved under it at the frame after the move, as it says it of any head that comes under a pointer, with no move heard.
        still.frame(sight(250.0, false));
        still.onto(2, true);
        assert!(!still.lights(2), "no move was heard since the pane moved: the head that GPUI found under the pointer stays clear");
        assert!(still.hear((320.0, 20.0)), "a move lets the heads go");
        assert!(still.lights(2), "and the head under the pointer is drawn");
    }

    #[test]
    fn a_hand_that_drifts_a_point_at_a_time_is_measured_from_where_the_heads_were_held() {
        let mut still = HeadsStill::default();
        still.hear((300.0, 20.0));
        still.frame(sight(10.0, false));
        still.frame(sight(250.0, false));
        assert!(!still.hear((301.0, 20.0)) && !still.hear((302.0, 20.0)), "each step is a point from the one before and under `SLIP` from the held place");
        assert!(still.hear((300.0 + SLIP + 0.5, 20.0)), "the third is past it from where the heads were held, whatever the step before was");
    }

    #[test]
    fn with_no_move_heard_before_the_hold_the_first_move_is_the_persons() {
        let mut still = HeadsStill::default();
        still.frame(sight(10.0, false));
        still.frame(sight(250.0, false));
        assert!(!still.lights(1), "held");
        assert!(still.hear((5.0, 5.0)), "there is no place to measure a slip from: the first move is a move");
    }

    #[test]
    fn the_panes_move_with_the_pointer_and_nothing_is_held() {
        let mut still = HeadsStill::default();
        still.frame(sight(10.0, false));
        still.hear((300.0, 20.0));
        still.frame(sight(250.0, false));
        assert!(still.lights(1) && still.lights(2), "a divider that is dragged moves the panes and the pointer with them");
    }

    #[test]
    fn the_head_that_the_pointer_was_moved_onto_stays_where_its_pane_did_not_move_and_goes_where_it_did() {
        let mut still = HeadsStill::default();
        still.frame(sight(10.0, false));
        still.onto(1, true);
        // The second pane moves (a third was closed beside it), the first does not.
        still.frame(Sight::of(7, &[(1, rect(10.0)), (2, rect(500.0))], false));
        assert!(still.lights(1), "the head under the pointer stays: its pane has not moved");
        assert!(!still.lights(2), "and the head beside it, which the pointer was not moved onto, is held");
        // Its own pane moves now.
        still.frame(Sight::of(7, &[(1, rect(30.0)), (2, rect(500.0))], false));
        assert!(!still.lights(1), "its pane moved under a pointer that did not: held, whatever it was");
    }

    #[test]
    fn a_head_that_is_closed_is_not_kept_as_under_the_pointer() {
        let mut still = HeadsStill::default();
        still.frame(Sight::of(7, &[(1, rect(10.0)), (2, rect(420.0))], false));
        still.onto(2, true);
        assert!(still.on_tools(2, true), "the pointer is on the buttons of the second head");
        // The first pane moves and the second does not: the heads are held, but for the one that the pointer was moved onto.
        still.frame(Sight::of(7, &[(1, rect(30.0)), (2, rect(420.0))], false));
        assert!(still.lights(2) && !still.lights(1), "the head that the pointer was moved onto stays, in a pane that did not move");
        // Its close button is pressed: the head is not drawn again, so it never says that the pointer left it or its buttons.
        still.forget(2);
        assert!(!still.lights(2), "nothing is kept of a pane that is gone");
        assert!(!still.on_a_button(2) && !still.on_tools(2, false), "nor of the pointer on its buttons");
    }

    #[test]
    fn a_pane_that_turns_in_its_place_keeps_its_head_and_a_tab_that_a_key_brings_does_not() {
        let mut still = HeadsStill::default();
        still.hear((20.0, 20.0));
        still.frame(Sight::of(7, &[(1, rect(10.0)), (2, rect(420.0))], false));
        still.onto(1, true);
        // The press of the button that turns pane 1 into its screen: a new pane, 3, stands where 1 stood, and the pointer did not move.
        still.frame(Sight::of(7, &[(3, rect(10.0)), (2, rect(420.0))], false));
        still.onto(3, true);
        assert!(still.lights(3) && still.lights(2), "the new pane stands where the old one did: nothing changed under the pointer");
        // A key brings another tab whose panes stand where these did.
        still.frame(Sight::of(8, &[(5, rect(10.0)), (6, rect(420.0))], false));
        assert!(!still.lights(5) && !still.lights(6), "another tab is a change, whatever the places of its panes");
    }

    #[test]
    fn the_buttons_of_a_head_are_the_buttons_of_that_head_only_and_the_news_is_news_once() {
        let mut still = HeadsStill::default();
        assert!(!still.on_a_button(1), "nothing was heard yet");
        assert!(still.on_tools(1, true), "the pointer came onto the buttons: the head is drawn again, without its card");
        assert!(!still.on_tools(1, true), "and the same news again changes nothing");
        assert!(still.on_a_button(1) && !still.on_a_button(2), "of this head and of no other");
        assert!(still.on_tools(1, false), "the pointer left them: the head is drawn again so that its card may come");
        assert!(!still.on_a_button(1) && !still.on_tools(1, false), "and that is the whole of it");
    }

    #[test]
    fn a_pill_that_goes_leaves_the_first_head_clear_under_a_pointer_that_did_not_move() {
        // The pointer was on the first head, then on the pill's button that lies over it (a move: the head is not hovered any more), and the press put the pill away.
        let mut still = HeadsStill::default();
        still.frame(sight(10.0, false));
        still.onto(1, true);
        still.frame(sight(10.0, true));
        assert!(!still.lights(2), "the pill came: the panes are as they were, and what lay over the first head is a change");
        still.onto(1, false);
        still.hear((20.0, 14.0));
        still.frame(sight(10.0, true));
        assert!(still.lights(1), "the pointer moved onto the pill: the move is heard");
        still.frame(sight(10.0, false));
        assert!(!still.lights(1), "the press put the pill away: the head under the place where it was does not light");
        still.hear((24.0, 14.0));
        still.frame(sight(10.0, false));
        assert!(still.lights(1), "a move lights it as it always was");
    }
}
