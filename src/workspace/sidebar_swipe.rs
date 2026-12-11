//! The swipe that puts the list of vertical tabs away and brings it back (`sidebar_swipe`, build118 t4): the window's side of
//! `crate::sidebar::swipe`, which reads the gesture. The window hears every scroll event of its trackpad in the capture phase, so that no pane
//! that scrolls by the pixel or tells the wheel to its program can hide a swipe from it, and it stops none of them: a swipe is an ordinary
//! scroll to whatever is under the fingers. It tells the reader what it knows of the moment (whether the list is on the screen, a sheet or
//! a menu over the window, a program under the pointer that has the mouse, a box under it that goes sideways by itself: `sideways`) and does what the reader answers when the fingers lift.
//! A swipe begins anywhere over the window, as Rex's does (his word of 2026-12-09); those are the places it leaves to somebody else.
//!
//! The list put away is the window's own memory (`SidebarState::away`): the file's `tabs` key is not changed, a restart has the list back, and
//! while it is away the window's top is one row (`one_row`) and the corner of its first head has the door that brings the list back, as it has with a list that hides itself
//! (its door brings the drawer: `list_door`; a window under 480 points has the strip, as it always had, and so has a window of Windows its bar). A swipe is one door to it; the first button of the
//! list's head (`tabs_control`), the palette's `Hide the tab list` and the View menu's line are the others, and `put_the_list_away` is their one
//! rule. Every other door to the layout of the tabs (the button of the bar, the item of the View menu, the palette's two commands) brings the list
//! back before it flips anything, so a person who put it away has a way back that says what it does. The width that was dragged is kept:
//! `SidebarState::width` is written only by the drag of the list's own edge, never by a window that is made another size, so the list comes back as
//! wide as it was (`sidebar_swipe_tests`).
//!
//! It is drawn as the button draws it: the panes glide for `widgets::MOTION` when `widgets::moves()` (`follow_sidebar` sees the width go
//! from 0 to something or the other way about and does it), and none when the system asked for less motion.
//!
//! Two things are the window's here and not the reader's (fix434): the fingers' way, which the system turns with its scroll direction and which is
//! asked once for each gesture (`scroll_direction::natural`, `swipe::fingers_dx`), and the record of the last gesture that went sideways and what
//! became of it (`last_heard`), which the row `Tab list` of the Settings shows (while the list is hidden at the edge) so that a person who swipes can see whether the swipe was heard.
//! The record is plain data in one `static` behind a lock, never a handle of a window or an entity, and it is stamped with the motion clock where the
//! gesture ends: the reader reads no clock.

use super::*;
use crate::config::SidebarSwipe;
use crate::sidebar::swipe::{Ask, Hand, MOSTLY, Phase, Rules, TRAVEL, fingers_dx};
use crate::sidebar::{self as model};
use alacritty_terminal::term::TermMode;
use gpui_kit::{AnyElement, ScrollDelta, ScrollEvent, TouchPhase, canvas};
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

impl Workspace {
    /// The mode the swipe is read in, and the ONE place that says it (the ear and the reader of a gesture ask this and never the key): a list that is hidden at the edge (`tabs_hide = "auto"`, the choice `Hidden at the
    /// edge` of the row `Tab list`, his A980b) is brought out and put away by two fingers whatever `sidebar_swipe` says, so that the choice has no second setting to find; while the list is always shown the key is what the
    /// file says (off unless it says a word), as it has always been. The key stays in the file and is not shown on the page.
    pub(super) fn swipe_mode(&self) -> SidebarSwipe {
        // The one switch over every gesture of the trackpad (`trackpad_gestures`, b3489): off, the swipe is not heard, whatever the rest say.
        if !self.config.trackpad_gestures {
            return SidebarSwipe::Off;
        }
        match self.config.tabs_hide {
            // A list that is hidden (`on hover` or `hidden`) is brought by two fingers: with `hidden` it is one of the three hands that bring it, the pointer is none.
            crate::config::TabsHide::Auto | crate::config::TabsHide::Hidden => SidebarSwipe::Always,
            crate::config::TabsHide::Never => self.config.sidebar_swipe,
        }
    }

    /// The ear of the swipe for the frame that is drawn: a layer that paints nothing and puts up one listener of the wheel, and no layer
    /// at all where there is nothing to hear (the gesture is off, or the tabs are along the top), so the setting off costs a window nothing.
    pub(super) fn swipe_ears(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.swipe_mode() == SidebarSwipe::Off || !self.vertical() || self.zen_on() {
            return None;
        }
        let this = cx.weak_entity();
        Some(
            canvas(
                |_, _, _| {},
                move |_, (), window, _| {
                    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                        // Heard before anything below can stop it, and let through: the pane under the fingers scrolls as it did.
                        if phase.capture() {
                            let width = f32::from(crate::scale::viewport(window).width);
                            // A box that goes sideways by itself (a block of code, a table) keeps the fingers that come down over it: asked here, where the window is at hand.
                            let sideways = crate::sideways::under(window, event.position);
                            // A table of the library takes every step across, at its edge as well, and never says so there: the step before this one did not come to the last listener (`swipe_witness`).
                            let across = match event.delta {
                                ScrollDelta::Pixels(by) => f32::from(by.x).abs() > f32::from(by.y).abs(),
                                ScrollDelta::Lines(by) => by.x.abs() > by.y.abs(),
                            };
                            let taken = crate::sideways::taken(window, across, matches!(event.touch_phase, TouchPhase::Started));
                            let _ = this.update(cx, |workspace, cx| workspace.hear_swipe(event, width, sideways, taken, cx));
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

    /// The last listener of the capture phase, laid after everything else in the window (`render`): it paints nothing, updates nothing and takes nothing, and tells the window that a step came to it, which
    /// is a step that no box on the way took (`sideways::reached`). A strip that goes sideways by itself (a table in an answer) takes every step across that comes over it, at its edge as in the
    /// middle, and is the only box of the window that takes a step across in that phase; the ear above, which hears first, learns from the silence of this one that the fingers are the table's.
    pub(super) fn swipe_witness(&self) -> Option<AnyElement> {
        if self.swipe_mode() == SidebarSwipe::Off || !self.vertical() || self.zen_on() {
            return None;
        }
        Some(
            canvas(
                |_, _, _| {},
                move |_, (), window, _| {
                    window.on_mouse_event(move |_: &ScrollEvent, phase, window, _| {
                        if phase.capture() {
                            crate::sideways::reached(window);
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

    /// One scroll event of the window: the reader hears it with what the window knows now, and the list goes or comes when it says so. `over_sideways` is whether the pointer is over a box that goes
    /// sideways by itself (`sideways::under`), and `taken` whether the step before this one was taken by a table that the library draws (`sideways::taken`).
    fn hear_swipe(&mut self, event: &ScrollEvent, window_width: f32, over_sideways: bool, taken: bool, cx: &mut Context<Self>) {
        let mode = self.swipe_mode();
        if mode == SidebarSwipe::Off || !self.vertical() {
            self.sidebar.swipe.forget();
            return;
        }
        let (precise, dx, dy) = match event.delta {
            ScrollDelta::Pixels(by) => (true, f32::from(by.x), f32::from(by.y)),
            ScrollDelta::Lines(by) => (false, by.x, by.y),
        };
        let phase = match event.touch_phase {
            TouchPhase::Started => Phase::Started,
            TouchPhase::Moved => Phase::Moved,
            TouchPhase::Ended => Phase::Ended,
            // The system took the gesture and it will not end: what was followed is dropped, as if it never was.
            TouchPhase::Cancelled => {
                self.sidebar.swipe.forget();
                let_go_of_the_record();
                return;
            }
        };
        // A table of an answer in Markdown goes sideways by itself and is not offered to `sideways`: it says that a step moved it a moment ago, or took the step before this one where it moves no more (`taken`),
        // and the gesture is its own, begun or not.
        if matches!(phase, Phase::Started | Phase::Moved) && (taken || crate::sideways::claimed()) {
            self.sidebar.swipe.forget();
            return;
        }
        // What the list would be if it were shown: nothing in a window under `WINDOW_LEAST`, where no gesture begins either.
        let room = self.list_room(window_width);
        // A list that hides itself is "shown" while its drawer is up: the gesture puts the drawer away and brings it (`sidebar_hide.rs`).
        let hides = self.list_hides(window_width);
        let rules = Rules {
            need_alt: mode == SidebarSwipe::WithOption,
            list_shown: if hides { self.sidebar.hiding.drawer.is_up() } else { !self.sidebar.away && room > 0.0 },
            list_width: room,
            here: room > 0.0 && !self.something_is_over() && !self.program_has_the_mouse(event.position, cx) && !over_sideways,
        };
        let design = crate::scale::design;
        // The system says which way the CONTENT went, which is the fingers' way only with natural scrolling: with it off the sign is turned back
        // (fix434), so that "swipe right" is the fingers going right for everyone. It is asked when the fingers come down and kept for the gesture.
        let fingers = design(fingers_dx(dx, natural_for(phase)));
        // The reader is written for a list at the left: for one at the right the fingers are seen in a mirror (`sidebar::from_edge`), so a swipe from the
        // right edge towards the left is the swipe that shows the list and one across it towards the right puts it away.
        let side = self.tabs_side();
        let (dx, x) = match side {
            TabsSide::Left => (fingers, design(f32::from(event.position.x))),
            TabsSide::Right => (-fingers, model::from_edge(side, window_width, design(f32::from(event.position.x)))),
        };
        let hand = Hand { phase, precise, dx, dy: design(dy), x, alt: event.modifiers.alt };
        let asked = self.sidebar.swipe.hear(hand, rules);
        note(hand, fingers, rules, asked, crate::widgets::now());
        let Some(ask) = asked else { return };
        if hides {
            match ask {
                Ask::Hide => self.put_the_drawer_away(cx),
                Ask::Show => self.bring_the_drawer(cx),
            }
            return;
        }
        let away = ask == Ask::Hide;
        if self.sidebar.away != away {
            self.sidebar.away = away;
            // The menu of a tab belongs to the list that goes.
            self.sidebar.menu = None;
            cx.notify();
        }
    }

    /// Whether something stands over the window that has the keyboard or the pointer for itself: the palette, the overview and the gallery, a
    /// sheet of the shell, the picture viewer, a card that asks something, a menu. No swipe begins under one of them.
    pub(super) fn something_is_over(&self) -> bool {
        // What covers the whole window is also what the drawer of a hidden list gives way to (`covers_the_window`); the two menus are the list's.
        self.covers_the_window() || self.mark_menu.is_some() || self.sidebar.menu.is_some()
    }

    /// Whether the pane that is under the pointer shows a program that has asked for the mouse (vim and tmux with `mouse on`, a pager that
    /// reports the wheel): the wheel is then the program's, and a swipe that begins over it is read by nobody.
    pub(super) fn program_has_the_mouse(&self, position: gpui_kit::Point<gpui_kit::Pixels>, cx: &gpui_kit::App) -> bool {
        let (x, y) = (crate::scale::design(f32::from(position.x)), crate::scale::design(f32::from(position.y)));
        self.layout
            .panes
            .iter()
            .find(|(_, rect)| x >= rect.x && x <= rect.right() && y >= rect.y && y <= rect.bottom())
            .and_then(|(id, _)| self.panes.get(id))
            .is_some_and(|pane| !pane.shows_chat() && pane.terminal.read(cx).mode().intersects(TermMode::MOUSE_MODE))
    }

    /// Whether the list is NOT IN THE LAYOUT as the window sees it now, whatever took it out, in a window wide enough to have had it (`model::width`): put away by its button, the
    /// palette or a swipe (`SidebarState::away`), or hidden at the edge by the setting (`tabs_hide` `auto` or `hidden`, `tabs_hide_on`). It is the ONE answer that the top of the window
    /// follows (`one_row`, `cards_top`, the corner of the first head): a window looks the same at the top whether the list is beside the panes, was put away or hides itself, and
    /// then it has no bar row over its cards. The two ways differ only below the top: the door of a list that hides brings its drawer and the list stays out (`list_door`), the door of a
    /// list that a hand put away brings it back into the layout. It is the same at the left edge and at the right (his A1163a: the bar row that a list hiding at the right kept read as the
    /// horizontal layout): the panel of Files stands at the right of the panes then (`files_edge`) and the drawer comes over it. A window under 480 points has no list at all and keeps its strip.
    /// A window of Windows keeps its bar whatever this says (`one_row_allowed`).
    pub(super) fn list_put_away(&self, window_width: f32) -> bool {
        self.vertical() && self.list_room(window_width) > 0.0 && (self.tabs_hide_on() || self.sidebar.away)
    }

    /// The whole list is put away: the button of the head, the palette's command and the View menu's line all come here. The file's `tabs` key and the
    /// width that was dragged are not touched. Nothing is done where there is no list in the layout: the tabs along the top, or a list that hides itself.
    pub(super) fn put_the_list_away(&mut self, cx: &mut Context<Self>) {
        if !self.vertical() || self.tabs_hide_on() || self.sidebar.away {
            return;
        }
        self.sidebar.away = true;
        // The menu of a tab belongs to the list that goes, and so does a swipe that was under way.
        self.sidebar.menu = None;
        self.sidebar.swipe.forget();
        cx.notify();
    }

    /// The list that was put away comes back; whether there was one to bring back. The button, the View menu's item and the palette's
    /// commands for the layout of the tabs ask this first.
    pub(super) fn bring_back_the_list(&mut self, cx: &mut Context<Self>) -> bool {
        if !std::mem::take(&mut self.sidebar.away) {
            return false;
        }
        cx.notify();
        true
    }

    /// The key `sidebar_swipe` was changed: a gesture that is under way is let go, and a list that was put away comes back when the gesture
    /// is turned off, for with it off the only way back would be the button.
    pub(super) fn sidebar_swipe_changed(&mut self, now: SidebarSwipe, cx: &mut Context<Self>) {
        self.sidebar.swipe.forget();
        if now == SidebarSwipe::Off {
            self.bring_back_the_list(cx);
        }
    }

    /// The one switch over every gesture of the trackpad was turned over (`trackpad_gestures`): a gesture under way is let go, and with the switch off a list that a swipe put away comes back, as it does
    /// when the swipe itself is turned off.
    pub(super) fn trackpad_gestures_changed(&mut self, cx: &mut Context<Self>) {
        let mode = self.swipe_mode();
        self.sidebar_swipe_changed(mode, cx);
    }
}

/// The shortest sideways travel that is a try at a swipe at all, in points. A hand that wobbles, or a scroll down a page that drifts a little to
/// one side, goes less far than this or goes mostly up and down, and is not told: the record is of what a person meant to do.
const NOTICE: f32 = 16.0;

/// What became of a gesture that went sideways. Each is the first of the reasons, in the order in which the reader checks them, that stopped it (`swipe::begins`,
/// `swipe::judge`), or the reader's own answer when it acted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// The reader asked for the list to be shown.
    Shown,
    /// The reader asked for the list to be put away.
    PutAway,
    /// The fingers went less far than `TRAVEL`.
    TooShort,
    /// The fingers went far enough but too much up or down (`MOSTLY`).
    NotLevel,
    /// Far enough and level, but the other way for what the list was: left when the list is away, right when it is shown.
    WrongWay,
    /// The gesture needs Option (Alt) and it was not held from the fingers coming down to their lifting.
    NoOption,
    /// A sheet, a menu, the palette, a program that has the mouse or a box that goes sideways by itself was over the place where the fingers came down.
    InTheWay,
    /// The window is too narrow to have a list at all.
    TooNarrow,
    /// A wheel with notches: it never swipes.
    Wheel,
}

/// The last gesture of the trackpad that went sideways, and what became of it: what the row `Tab list` of the Settings tells under its sentence while the list is hidden at the edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Heard {
    /// The motion clock (`widgets::now`) where the fingers lifted.
    pub at: Instant,
    pub verdict: Verdict,
    /// How far the fingers went sideways, in points: to the right is positive, as the fingers went and not as the content did, whichever edge the list is at.
    pub along: f32,
    /// Where the fingers came down, in points from the edge the list stands at.
    pub from: f32,
    /// Whether the list was on the screen when the fingers came down: it is what says which way a swipe had to go.
    pub shown: bool,
}

/// A gesture under way, as the record follows it. It is not the reader's own `Under`: it is kept for every gesture that begins, also where the reader
/// would let it go at once (a program that has the mouse, the wrong place, Option not down), because what became of those is what the record is for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tally {
    /// How far the fingers went along the way and across it, as the reader sums them: in the list's own mirror, so positive is into the window.
    along: f32,
    across: f32,
    /// How far the fingers went sideways, as they went (not mirrored for a list at the right).
    fingers: f32,
    from: f32,
    shown: bool,
    here: bool,
    /// The window is under the width where a list stands at all.
    narrow: bool,
    need_alt: bool,
    /// Whether Option (Alt) has been down at every event so far.
    alt: bool,
}

impl Tally {
    /// A gesture begins with this event: the place it came down at and what the window knew then.
    fn begin(hand: Hand, fingers: f32, rules: Rules) -> Tally {
        Tally {
            along: hand.dx,
            across: hand.dy,
            fingers,
            from: hand.x,
            shown: rules.list_shown,
            here: rules.here,
            narrow: rules.list_width <= 0.0,
            need_alt: rules.need_alt,
            alt: hand.alt,
        }
    }

    fn add(&mut self, hand: Hand, fingers: f32) {
        self.along += hand.dx;
        self.across += hand.dy;
        self.fingers += fingers;
        self.alt &= hand.alt;
    }
}

/// What became of a gesture that is over: `asked` is what the reader answered, and none is no answer. A gesture that was no try at going sideways (it went
/// less far than `NOTICE`, or went more up and down than across) is told by nobody. The reasons are taken in the reader's order, so a gesture that the
/// reader let go is told by the first thing that was wrong with it, and one that the reader let go with nothing wrong (the window changed under the fingers:
/// a sheet came, the setting was turned) is told as in the way.
fn judged(tally: &Tally, asked: Option<Ask>) -> Option<Verdict> {
    let (along, across) = (tally.along.abs(), tally.across.abs());
    if along < NOTICE || along < across {
        return None;
    }
    Some(match asked {
        Some(Ask::Show) => Verdict::Shown,
        Some(Ask::Hide) => Verdict::PutAway,
        None if tally.need_alt && !tally.alt => Verdict::NoOption,
        None if tally.narrow => Verdict::TooNarrow,
        None if !tally.here => Verdict::InTheWay,
        None if along < TRAVEL => Verdict::TooShort,
        None if along < MOSTLY * across => Verdict::NotLevel,
        // Show is the way into the window for a list that is away, and hide is the way out for one that is shown.
        None if (tally.along > 0.0) == tally.shown => Verdict::WrongWay,
        None => Verdict::InTheWay,
    })
}

/// What the window keeps of the gestures it hears.
struct Record {
    /// Whether the system said natural scrolling when the gesture that is under way began.
    natural: bool,
    under: Option<Tally>,
    last: Option<Heard>,
}

static RECORD: Mutex<Record> = Mutex::new(Record { natural: true, under: None, last: None });

fn record() -> MutexGuard<'static, Record> {
    // The record is plain data, so a thread that panicked while it held the lock left nothing half done that the next reader cannot use.
    RECORD.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Which way the system turns the fingers' scroll for this event: asked when the fingers come down, and kept for the gesture, so that a person who
/// changes the setting is heard at their next gesture and a gesture is never read in two directions.
fn natural_for(phase: Phase) -> bool {
    let mut record = record();
    if phase == Phase::Started {
        record.natural = crate::scroll_direction::natural();
    }
    record.natural
}

/// A gesture that the system took away: the record lets go of it too.
fn let_go_of_the_record() {
    record().under = None;
}

/// One event for the record, after the reader has heard it. `fingers` is the way the fingers went in this event (not mirrored), `asked` what the reader
/// answered and `at` the time.
fn note(hand: Hand, fingers: f32, rules: Rules, asked: Option<Ask>, at: Instant) {
    let mut record = record();
    if !hand.precise {
        // A wheel with notches never swipes, as the reader says. One that goes sideways (a tilt, or Shift held) is told so, since a person who tries the swipe with
        // a mouse is waiting for a word about it; one that goes up and down is nobody's business.
        record.under = None;
        if hand.dx != 0.0 {
            record.last = Some(Heard { at, verdict: Verdict::Wheel, along: 0.0, from: hand.x, shown: rules.list_shown });
        }
        return;
    }
    match hand.phase {
        Phase::Started => record.under = Some(Tally::begin(hand, fingers, rules)),
        Phase::Moved => {
            if let Some(under) = record.under.as_mut() {
                under.add(hand, fingers);
            }
        }
        Phase::Ended => {
            let Some(mut under) = record.under.take() else { return };
            under.add(hand, fingers);
            if let Some(verdict) = judged(&under, asked) {
                record.last = Some(Heard { at, verdict, along: under.fingers, from: under.from, shown: under.shown });
            }
        }
    }
}

/// The last gesture that went sideways and what became of it, or none while no gesture has been heard since the program began.
pub(crate) fn last_heard() -> Option<Heard> {
    record().last
}

/// The record as a program that has just begun has it. A test that reads `last_heard` says this first, since the record outlives the window of the test that made it.
#[cfg(test)]
pub(crate) fn forget_heard() {
    let mut record = record();
    record.under = None;
    record.last = None;
}

/// A gesture said by a test of the page of Settings, which has no window with a trackpad to make one.
#[cfg(test)]
pub(crate) fn hear_for_test(heard: Heard) {
    record().last = Some(heard);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sidebar::swipe::Swipe;

    const HIDDEN: Rules = Rules { need_alt: false, list_shown: false, list_width: 260.0, here: true };
    const SHOWN: Rules = Rules { list_shown: true, ..HIDDEN };

    fn hand(phase: Phase, dx: f32, dy: f32, x: f32, alt: bool) -> Hand {
        Hand { phase, precise: true, dx, dy, x, alt }
    }

    /// A gesture of `total` points along and `across` across, that came down at `x` under `rules` and lifted: what the record has of it, with no lock and no window.
    fn tally(rules: Rules, x: f32, total: f32, across: f32, alt: bool) -> Tally {
        let mut tally = Tally::begin(hand(Phase::Started, 0.0, 0.0, x, alt), 0.0, rules);
        tally.add(hand(Phase::Moved, total, across, x, alt), total);
        tally.add(hand(Phase::Ended, 0.0, 0.0, x, alt), 0.0);
        tally
    }

    #[test]
    fn each_way_a_gesture_can_come_to_nothing_is_told_by_its_first_reason() {
        let said = |rules, x, total, across, alt| judged(&tally(rules, x, total, across, alt), None);
        let needs_option = Rules { need_alt: true, ..HIDDEN };
        assert_eq!(said(HIDDEN, 6.0, 31.0, 0.0, false), Some(Verdict::TooShort), "31 points is short of the 44 that are needed");
        assert_eq!(said(HIDDEN, 6.0, 80.0, 60.0, false), Some(Verdict::NotLevel), "80 across and 60 up is a diagonal");
        assert_eq!(said(HIDDEN, 6.0, -90.0, 0.0, false), Some(Verdict::WrongWay), "left at the edge of a list that is away");
        assert_eq!(said(SHOWN, 120.0, 90.0, 0.0, false), Some(Verdict::WrongWay), "right over a list that is shown");
        assert_eq!(said(needs_option, 6.0, 90.0, 0.0, false), Some(Verdict::NoOption), "Option is needed from the fingers coming down to their lifting");
        assert_eq!(said(Rules { here: false, ..HIDDEN }, 6.0, 90.0, 0.0, false), Some(Verdict::InTheWay), "a sheet, a menu or a program that has the mouse");
        assert_eq!(said(Rules { here: false, list_width: 0.0, ..HIDDEN }, 6.0, 90.0, 0.0, false), Some(Verdict::TooNarrow), "a window with no room for a list");
        // The first of the reasons tells it: a gesture that is short and had no Option is told by the Option, which the reader reads before the travel.
        assert_eq!(said(needs_option, 340.0, 31.0, 0.0, false), Some(Verdict::NoOption), "Option before any of them");
    }

    #[test]
    fn what_the_reader_did_is_what_the_record_says_it_did() {
        assert_eq!(judged(&tally(HIDDEN, 6.0, 84.0, 4.0, false), Some(Ask::Show)), Some(Verdict::Shown));
        assert_eq!(judged(&tally(SHOWN, 120.0, -90.0, 4.0, false), Some(Ask::Hide)), Some(Verdict::PutAway));
        // A gesture that the reader let go with nothing wrong in it (a sheet came, the setting was turned while the fingers were down) is told as in the way.
        assert_eq!(judged(&tally(HIDDEN, 6.0, 90.0, 0.0, false), None), Some(Verdict::InTheWay));
    }

    #[test]
    fn a_gesture_that_was_no_try_at_going_sideways_is_told_by_nobody() {
        for (total, across) in [(0.0, 0.0), (15.9, 0.0), (-15.9, 0.0), (20.0, 200.0), (-30.0, 31.0)] {
            assert_eq!(judged(&tally(HIDDEN, 6.0, total, across, false), None), None, "{total} points across and {across} up");
        }
        assert_eq!(judged(&tally(HIDDEN, 6.0, NOTICE, 0.0, false), None), Some(Verdict::TooShort), "16 points is the least that is a try");
        assert_eq!(judged(&tally(HIDDEN, 6.0, 80.0, 80.0, false), None), Some(Verdict::NotLevel), "as much across as up is still a try, and not a level one");
    }

    #[test]
    fn the_fingers_way_is_kept_as_the_fingers_went_and_the_place_from_the_edge_the_list_stands_at() {
        // The record keeps the fingers' own way (`fingers`, which the window does not mirror for a list at the right) beside the reader's mirrored sums.
        let mut mirrored = Tally::begin(hand(Phase::Started, 0.0, 0.0, 12.0, false), 0.0, HIDDEN);
        mirrored.add(hand(Phase::Moved, -84.0, 2.0, 12.0, false), 84.0);
        assert_eq!((mirrored.along, mirrored.fingers, mirrored.from), (-84.0, 84.0, 12.0), "a list at the right: the fingers went right, the mirror says left");
        assert!(!mirrored.shown, "the list was away when these fingers came down");
        let over = Tally::begin(hand(Phase::Started, 0.0, 0.0, 120.0, false), 0.0, SHOWN);
        assert!(over.shown, "and shown when these did");
    }

    /// Every gesture of a grid is read by the reader and by the record, and the record's word is the reader's: when the reader acted the record says so, and when it
    /// did not, the record never says it acted and never says "in the way" (nothing was in the way: `here` is true all through the grid).
    #[test]
    fn the_record_agrees_with_the_reader_on_every_gesture_of_a_grid() {
        let mut seen: Vec<Verdict> = Vec::new();
        for rules in [HIDDEN, SHOWN, Rules { need_alt: true, ..HIDDEN }, Rules { need_alt: true, ..SHOWN }] {
            for from in [0.0, 6.0, 27.5, 28.0, 120.0, 259.0, 260.0, 340.0] {
                for total in [-150.0, -90.0, -60.0, -59.0, -44.0, -43.0, -20.0, 0.0, 20.0, 43.0, 44.0, 59.0, 60.0, 90.0, 150.0] {
                    for across in [0.0, 30.0, 45.0, 50.0, 200.0] {
                        for alt in [false, true] {
                            let mut reader = Swipe::default();
                            let asked = reader
                                .hear(hand(Phase::Started, 0.0, 0.0, from, alt), rules)
                                .or(reader.hear(hand(Phase::Moved, total, across, from, alt), rules))
                                .or(reader.hear(hand(Phase::Ended, 0.0, 0.0, from, alt), rules));
                            let verdict = judged(&tally(rules, from, total, across, alt), asked);
                            let at = format!("{total} across, {across} up, from {from}, shown {}, option {alt}, needed {}", rules.list_shown, rules.need_alt);
                            match asked {
                                Some(Ask::Show) => assert_eq!(verdict, Some(Verdict::Shown), "{at}"),
                                Some(Ask::Hide) => assert_eq!(verdict, Some(Verdict::PutAway), "{at}"),
                                None => assert!(!matches!(verdict, Some(Verdict::Shown | Verdict::PutAway | Verdict::InTheWay)), "the reader did nothing, the record said {verdict:?}: {at}"),
                            }
                            if let Some(verdict) = verdict.filter(|verdict| !seen.contains(verdict)) {
                                seen.push(verdict);
                            }
                        }
                    }
                }
            }
        }
        // The grid is a wide one: it came to every word that does not need a sheet or a narrow window.
        for verdict in [Verdict::Shown, Verdict::PutAway, Verdict::TooShort, Verdict::NotLevel, Verdict::WrongWay, Verdict::NoOption] {
            assert!(seen.contains(&verdict), "{verdict:?} never came out of the grid: {seen:?}");
        }
    }
}
