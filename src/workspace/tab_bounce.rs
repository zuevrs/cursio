//! A tab behind that asks for a look hops until it is looked at (`tab_bounce`, `build117` t7; b3326, his A1065a: Rex Beta's attention beat on the stack of cards of a tab).
//!
//! The one key the owner's list names is `tab_bounce`, and a person turned it on: while an agent of a tab that is NOT in front waits for an answer or has ended its turn with nobody
//! looking, the icon of that tab (the whole stack of its cards, as one thing) hops, and it hops again every `REPEAT` (3 s), for as long as the tab asks. A turn that fails does not hop,
//! as before. Each beat takes
//! `ATTENTION` (0.7 s): the stack rises `RISE` points, falls, gives a second smaller hop and is still, as a spring that settles (Rex Beta's attention beat is the same 0.7 s every 3 s, with a spring of
//! a small scale). It is for the person who works in one tab and wants a tab behind to say, with a movement and no sound, that it has something, and to go on saying it until they look;
//! the dots and the ring that say it for good are not changed. Before b3326 it was ONE hop of 0.3 s and the tab was let alone for 10 s.
//!
//! What it never does: beat where motion is not wanted (`widgets::moves()`), beat in a window the person is not in (the tab is marked when they come back, and a movement nobody sees is
//! only frames), beat the tab in front (they are looking at it), keep on after the tab stops asking (it is looked at, the agent is answered or the badge is gone: `Workspace::tab_asks`),
//! or ask for a frame when nothing is in the air: between two beats the window sleeps, and a timer of 3 s wakes it for the next (`keep_beating`). A tab that closes while it beats is
//! gone with its beat. The state is in memory, never saved. The arc as a number is `rise`; the window's part is `bounce_tab` (when a tab begins to ask), `tab_lift` (how high the stack
//! is in a frame) and `keep_beating` (the frames and the timer).

use super::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::collections::hash_map::Entry;

/// How long one beat takes, how high the stack rises at the top of the first hop, and how long it is from the start of one beat to the start of the next.
pub(super) const ATTENTION: Duration = Duration::from_millis(700);
pub(super) const RISE: f32 = 3.0;
pub(super) const REPEAT: Duration = Duration::from_secs(3);
/// The share of a beat that its first hop takes, and the height of the second hop as a share of the first: two parabolas, the second smaller, so that it reads as a spring.
const FIRST_PART: f32 = 0.55;
const SECOND_SHARE: f32 = 0.35;

/// How high the stack is, `since` the beat began: 0 before, the first hop (up to `RISE` and down, a parabola, slow at the top and quick at the ends as a thing thrown up is), the second
/// hop (`SECOND_SHARE` of it) and 0 from the end of the beat.
pub(super) fn rise(since: Duration) -> f32 {
    if since >= ATTENTION {
        return 0.0;
    }
    let part = since.as_secs_f32() / ATTENTION.as_secs_f32();
    let hop = |share: f32| 4.0 * share * (1.0 - share);
    if part < FIRST_PART { RISE * hop(part / FIRST_PART) } else { RISE * SECOND_SHARE * hop((part - FIRST_PART) / (1.0 - FIRST_PART)) }
}

/// How long ago the beat that is going on (or the last one) began, at `now`, for a tab that began to ask at `began`: the beats come every `REPEAT` from there. None for a clock that
/// reads before the tab began to ask.
fn since_beat(began: Duration, now: Duration) -> Option<Duration> {
    let since = now.checked_sub(began)?;
    let within = since.as_nanos() % REPEAT.as_nanos();
    Some(Duration::from_nanos(u64::try_from(within).unwrap_or(0)))
}

/// The tabs that ask and when each began to, and which pane stood in front of each tab's stack when it was last drawn (`front_swaps`): in memory, by the number a tab has for good
/// (`Tab::id`), not by its place. It is read while a frame is drawn, which takes `&self` (`render_bar`), so what changes sits in cells.
#[derive(Default)]
pub(super) struct Bounces {
    /// The tabs that ask for a look, and when each began to (by the motion clock): the beats count from there.
    asking: RefCell<HashMap<u64, Duration>>,
    /// A timer is out for the next beat, so that no second one is made while it waits.
    waking: Cell<bool>,
    /// The pane that was in front of the stack of each tab in the last frame that drew it, and how many times the front has changed since the first: the card that takes the front fades in
    /// (`tab_stack::swap_in`), and a card that was there from the first frame does not.
    fronts: RefCell<HashMap<u64, (PaneId, u32)>>,
}

impl Bounces {
    /// How many times the pane in front of the stack of tab `tab` has changed since the stack was first drawn, with `pane` the one that is in front now: none until it changes, so that a
    /// window that comes up, a tab that is opened or one that is shown again is drawn as it is and only a card that takes the front of a stack that stood there fades in. Asking again in the
    /// same frame, or in the next while the front is the same pane, gives the same number.
    pub(super) fn front_swaps(&self, tab: u64, pane: PaneId) -> u32 {
        let mut fronts = self.fronts.borrow_mut();
        let seen = fronts.entry(tab).or_insert((pane, 0));
        if seen.0 != pane {
            *seen = (pane, seen.1.wrapping_add(1));
        }
        seen.1
    }

    /// The record of fronts lets go of the tabs that are gone, once it holds more than the window has tabs (`tabs`): `live` says, by the tab's number, whether a tab is still there. Until then
    /// asking costs nothing, and a record of a closed tab is a few bytes.
    pub(super) fn keep_fronts(&self, tabs: usize, live: impl Fn(u64) -> bool) {
        let mut fronts = self.fronts.borrow_mut();
        if fronts.len() > tabs {
            fronts.retain(|tab, _| live(*tab));
        }
    }

    /// Tab `tab` begins to ask at `now`. Whether it began: false for a tab that asked already, whose beats go on as they were.
    pub(super) fn begin(&self, tab: u64, now: Duration) -> bool {
        match self.asking.borrow_mut().entry(tab) {
            Entry::Occupied(_) => false,
            Entry::Vacant(slot) => {
                slot.insert(now);
                true
            }
        }
    }

    /// How high the stack of tab `tab` is at `now`.
    pub(super) fn lift(&self, tab: u64, now: Duration) -> f32 {
        let asking = self.asking.borrow();
        asking.get(&tab).and_then(|began| since_beat(*began, now)).map_or(0.0, rise)
    }

    /// Whether any beat is in the air at `now`: only then the window asks for frames.
    pub(super) fn busy(&self, now: Duration) -> bool {
        self.asking.borrow().values().any(|began| since_beat(*began, now).is_some_and(|since| since < ATTENTION))
    }

    /// How long until the next beat of any tab that asks begins, at `now`; none while no tab asks. A beat that is in the air has its frames asked for and no wait.
    pub(super) fn until_next_beat(&self, now: Duration) -> Option<Duration> {
        self.asking.borrow().values().filter_map(|began| since_beat(*began, now)).filter(|since| *since >= ATTENTION).map(|since| REPEAT - since).min()
    }

    /// The tabs that ask no more are forgotten: `still` says, by the tab's number, whether a tab goes on. A tab is let go of only after its first beat is over, so that the agent that
    /// asked at once is seen to ask even when its badge is a frame late.
    pub(super) fn keep(&self, now: Duration, still: impl Fn(u64) -> bool) {
        self.asking.borrow_mut().retain(|tab, began| now.saturating_sub(*began) < ATTENTION || still(*tab));
    }

    /// Whether any tab asks.
    pub(super) fn any(&self) -> bool {
        !self.asking.borrow().is_empty()
    }

    /// Everything is forgotten (the switch was turned off).
    pub(super) fn clear(&self) {
        self.asking.borrow_mut().clear();
        self.waking.set(false);
    }

    /// A wait for the next beat is wanted: true once, until `woke` says that it came. The caller makes the timer only when this says so.
    fn wake_wanted(&self) -> bool {
        !self.waking.replace(true)
    }

    /// The timer came: the next frame may ask for another.
    fn woke(&self) {
        self.waking.set(false);
    }
}

impl Workspace {
    /// Whether the tab asks for a look now: a pane of it waits for the person or ended its turn while nobody looked (the marks of its stack say it: `Status::Needs` and `Unseen`).
    /// A pane at work asks nothing, and neither does a failed turn or a plan's limit.
    pub(super) fn tab_asks(&self, tab: &Tab, agents: &[rail::Agent], cx: &gpui_kit::App) -> bool {
        let leaves = self.float.panes(tab);
        self.badges_told_by_program(&leaves, agents, cx).iter().any(|badge| matches!(badge.status(), Some(mark::Status::Needs | mark::Status::Unseen)))
    }

    /// An agent in pane `id` asked, or ended its turn (`attend` is told so): if the switch is on, the window is the one the person is in, motion is wanted and the pane's tab is
    /// not the one in front, that tab begins to hop, and goes on hopping every 3 s while it asks.
    pub(super) fn bounce_tab(&mut self, id: PaneId, kind: notify::Kind, window: &Window, cx: &mut Context<Self>) {
        if !self.config.tab_bounce || !matches!(kind, notify::Kind::Waiting | notify::Kind::Finished) {
            return;
        }
        if !widgets::moves() || !notify::window_active(window) {
            return;
        }
        // Only an agent: a program that ended in a shell is not a turn, and the dots say it anyway. An agent that says how it is has a status; one
        // that does not is known by its program (the same two ways `look_for_quiet` knows an agent).
        let is_agent = self.panes.get(&id).is_some_and(|pane| {
            let terminal = pane.terminal.read(cx);
            terminal.status.is_some() || (kind == notify::Kind::Waiting && terminal.process.as_deref().is_some_and(|process| self.is_agent(process)))
        });
        if !is_agent {
            return;
        }
        let Some(ix) = self.tabs.iter().position(|tab| self.float.holds(tab, id)) else { return };
        if ix == self.active {
            return;
        }
        if self.sidebar.bounces.begin(self.tabs[ix].id, widgets::clock_elapsed()) {
            cx.notify();
        }
    }

    /// How high the stack of tab `tab` is in this frame: nothing for the tab in front (the person is looking at it) and with the switch off.
    pub(super) fn tab_lift(&self, tab: u64) -> f32 {
        if !self.config.tab_bounce || !widgets::moves() || self.tabs.get(self.active).is_some_and(|front| front.id == tab) {
            return 0.0;
        }
        self.sidebar.bounces.lift(tab, widgets::clock_elapsed())
    }

    /// What a frame does for the beats: the tabs that ask no more are forgotten (and so are the fronts of closed tabs, `keep_fronts`), a beat that is in the air asks for the next frame (a window
    /// that draws only when something changes would stop in the middle of it), and between two beats a timer wakes the window for the next (it is the only thing that draws it again in those 2.3 s).
    pub(super) fn keep_beating(&self, window: &mut Window, cx: &mut Context<Self>) {
        let bounces = &self.sidebar.bounces;
        bounces.keep_fronts(self.tabs.len(), |tab| self.tabs.iter().any(|candidate| candidate.id == tab));
        if !self.config.tab_bounce || !widgets::moves() || !bounces.any() {
            return;
        }
        let now = widgets::clock_elapsed();
        let app: &gpui_kit::App = cx;
        let agents = self.agents(app);
        let front = self.tabs.get(self.active).map(|tab| tab.id);
        bounces.keep(now, |tab| Some(tab) != front && self.tabs.iter().find(|candidate| candidate.id == tab).is_some_and(|candidate| self.tab_asks(candidate, &agents, app)));
        if !notify::window_active(window) {
            return;
        }
        if bounces.busy(now) {
            if !widgets::step_mode() {
                window.request_animation_frame();
            }
            return;
        }
        let Some(wait) = bounces.until_next_beat(now) else { return };
        if widgets::step_mode() || !bounces.wake_wanted() {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait.max(Duration::from_millis(1))).await;
            let _ = this.update(cx, |this, cx| {
                this.sidebar.bounces.woke();
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn a_beat_rises_by_the_first_hop_then_gives_a_smaller_second_one_and_is_still_at_its_end() {
        assert_eq!(rise(ms(0)), 0.0);
        let first = (0..700).map(|at| rise(ms(at))).fold(0.0_f32, f32::max);
        assert!((first - RISE).abs() < 0.05, "the top of the first hop is the rise: {first}");
        let part = |from: u64, to: u64| (from..to).map(|at| rise(ms(at))).fold(0.0_f32, f32::max);
        // The second hop begins where the first has come down, and is smaller.
        let between = ms((ATTENTION.as_millis() as f32 * FIRST_PART) as u64);
        assert!(rise(between) < 0.05, "it is down between the hops: {}", rise(between));
        let second = part(between.as_millis() as u64 + 5, 700);
        assert!(second > 0.0 && second < first, "the second hop is smaller than the first: {second} against {first}");
        assert_eq!(rise(ATTENTION), 0.0, "still at the end of the beat");
        assert_eq!(rise(Duration::from_secs(60)), 0.0);
    }

    #[test]
    fn the_stack_is_never_below_where_it_stands_or_above_the_rise() {
        for at in 0..800 {
            let up = rise(ms(at));
            assert!((0.0..=RISE + 1e-5).contains(&up), "{up} at {at} ms is outside the beat");
        }
    }

    #[test]
    fn a_tab_that_asks_hops_again_every_three_seconds_from_when_it_began() {
        let bounces = Bounces::default();
        assert!(bounces.begin(1, ms(10_000)));
        assert!(!bounces.begin(1, ms(10_100)), "asking again changes nothing: the beats go on from the first");
        assert!(bounces.lift(1, ms(10_300)) > 1.0, "the first beat");
        assert_eq!(bounces.lift(1, ms(11_500)), 0.0, "still between the beats");
        assert!(bounces.lift(1, ms(13_300)) > 1.0, "the second beat comes three seconds after the first began");
        assert!(bounces.lift(1, ms(16_300)) > 1.0, "and the third");
        assert_eq!(bounces.lift(2, ms(10_300)), 0.0, "a tab that does not ask does not rise");
        assert_eq!(bounces.lift(1, ms(9_000)), 0.0, "a clock that reads before the tab began lifts nothing");
    }

    #[test]
    fn frames_are_asked_for_only_while_a_beat_is_in_the_air_and_the_wait_is_told_between_beats() {
        let bounces = Bounces::default();
        assert!(!bounces.busy(ms(0)) && bounces.until_next_beat(ms(0)).is_none(), "nothing asks to begin with");
        bounces.begin(7, ms(1_000));
        assert!(bounces.busy(ms(1_000)) && bounces.busy(ms(1_699)));
        assert!(!bounces.busy(ms(1_700)), "no frame is asked for once the beat is over");
        assert_eq!(bounces.until_next_beat(ms(1_700)), Some(REPEAT - ATTENTION), "from the end of a beat to the start of the next");
        assert_eq!(bounces.until_next_beat(ms(3_999)), Some(ms(1)));
        assert_eq!(bounces.until_next_beat(ms(1_100)), None, "a beat in the air has frames and no wait");
    }

    #[test]
    fn the_nearest_beat_of_several_tabs_is_the_wait() {
        let bounces = Bounces::default();
        bounces.begin(1, ms(0));
        bounces.begin(2, ms(1_000));
        // At 1.8 s tab 1's next beat is 1.2 s away and tab 2's 2.2 s.
        assert_eq!(bounces.until_next_beat(ms(1_800)), Some(ms(1_200)));
    }

    #[test]
    fn a_tab_that_asks_no_more_is_forgotten_after_its_first_beat_and_not_in_it() {
        let bounces = Bounces::default();
        bounces.begin(1, ms(0));
        bounces.begin(2, ms(0));
        bounces.keep(ms(100), |_| false);
        assert!(bounces.any(), "in its first beat a tab is kept even if its mark is a frame late");
        bounces.keep(ms(2_000), |tab| tab == 2);
        assert!(bounces.lift(2, ms(3_300)) > 1.0, "tab 2 still asks");
        assert_eq!(bounces.lift(1, ms(3_300)), 0.0, "tab 1 was looked at and is forgotten");
        bounces.keep(ms(4_000), |_| false);
        assert!(!bounces.any());
    }

    #[test]
    fn a_stack_drawn_for_the_first_time_has_no_swap_and_each_change_of_its_front_is_one() {
        let bounces = Bounces::default();
        assert_eq!(bounces.front_swaps(1, 10), 0, "the card a stack is first drawn with is not a swap: a window that comes up does not fade");
        assert_eq!(bounces.front_swaps(1, 10), 0, "and it is none for as long as the same pane is in front");
        assert_eq!(bounces.front_swaps(1, 11), 1, "another pane that takes the front is the first swap");
        assert_eq!(bounces.front_swaps(1, 11), 1, "drawn again in the next frame it is the same one, so the card fades once and not in every frame");
        assert_eq!(bounces.front_swaps(1, 10), 2, "and the pane that takes the front back is the second");
        assert_eq!(bounces.front_swaps(2, 10), 0, "a tab has a count of its own");
        bounces.clear();
        assert_eq!(bounces.front_swaps(1, 10), 2, "turning the beat off does not forget the fronts: they are not the beat's");
    }

    #[test]
    fn the_record_of_fronts_lets_go_of_closed_tabs_only_when_it_holds_more_than_the_window_has_tabs() {
        let bounces = Bounces::default();
        for tab in 1..=4 {
            bounces.front_swaps(tab, 10);
        }
        bounces.front_swaps(3, 11);
        bounces.keep_fronts(4, |_| false);
        assert_eq!(bounces.front_swaps(3, 11), 1, "four tabs in a window of four: nothing is let go of");
        bounces.keep_fronts(2, |tab| tab == 3);
        assert_eq!(bounces.front_swaps(3, 11), 1, "the tab that is still there keeps its count");
        assert_eq!(bounces.front_swaps(1, 12), 0, "a tab that is gone is begun again, with no swap");
    }

    #[test]
    fn clearing_forgets_every_tab_and_lets_a_new_timer_be_made() {
        let bounces = Bounces::default();
        bounces.begin(1, ms(0));
        assert!(bounces.wake_wanted(), "the first wait is wanted");
        assert!(!bounces.wake_wanted(), "and a second is not made while the first is out");
        bounces.clear();
        assert!(!bounces.any() && bounces.begin(1, ms(10)), "cleared, a tab begins at once");
        assert!(bounces.wake_wanted(), "and a timer may be made again");
        bounces.woke();
        assert!(bounces.wake_wanted(), "after it came, the next may be made");
    }
}
