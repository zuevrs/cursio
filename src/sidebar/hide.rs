//! The tab list that hides itself (`tabs_hide = "auto"`, `build124`): the one rule that says what is on show.
//!
//! With the setting on, the list is not in the layout at all: the panes have the room it had. A drawer of the same list lies over the panes
//! while the person needs it, and this file is the whole answer to "is the drawer up now?". It needs a pointer, a clock and what the window
//! knows of the moment (`Moment`), and nothing else, so every case of it is a test without a window (`hide_tests.rs`).
//!
//! What brings it: the pointer at the left edge of the window (`EDGE`, under the top row), or a hand (the list button of the bar, a key,
//! the swipe). What keeps it: the pointer in it, or something that belongs to it being open (a menu of a tab, a rename, a tab that is being
//! carried, the card a tab shows). What ends it: 400 ms (`LEAVE`) after the pointer has left, Escape, or a press in a pane. A drawer that a
//! hand asked for is not ended by the pointer going away, since a key does not need the pointer to be near, but it is by Escape and by a
//! press in a pane.
//!
//! A third way up is a PEEK (`tabs_hide = "hidden"`, b3171): the palette's `Reveal the tabs` shows the drawer for `PEEK` and it goes by itself, with nobody's hand on it. A pointer that comes into a
//! peek, or something of the drawer's that holds it, makes it the pointer's, which ends as the pointer's does; Escape and a press in a pane put it away at once, as with the others.
//!
//! A fourth is a PIN (his A1212c: «при ховер ... вертикальный тоже, но кнопка при этом там ничего не регулирует»): the pin in the head of the drawer, or of the bar, holds it out. It is the one hold that the
//! pointer, Escape and a press in a pane cannot end; the pin again, or the key that puts the drawer away (`toggle`), lets go of it. A palette or a sheet over the window only covers a pinned drawer, which is
//! there again when they are gone; a window with no room for it forgets the pin. The pin never writes the setting: it is the window's own memory, as the hand's drawer is.

use std::time::{Duration, Instant};

/// How wide the edge is that brings the drawer, in points. The window keeps 12 points clear round its panes, so the edge is empty ground
/// and never a program's column; six is as easy to hit as a hundred, since the pointer stops at the screen's edge.
pub const EDGE: f32 = 6.0;

/// How long the drawer waits after the pointer has left it before it goes. Short enough that it does not linger over the panes, long enough
/// that a pointer which grazes the drawer's border on the way to a pane does not lose it.
pub const LEAVE: Duration = Duration::from_millis(400);

/// How long a peek stays up when nobody's pointer or hand is on it (b3171; Rex's `Reveal Toolbar` shows the bar for a moment and takes it away again): three seconds, long enough to read the tabs and
/// reach one, short enough that the tabs do not lie over the panes once they have been seen.
pub const PEEK: Duration = Duration::from_secs(3);

/// How far the pointer reaches: how deep from the edge it brings the drawer, how much past the drawer it still keeps it, and how long the drawer waits once it has gone further. The list's drawer has the
/// edge of six points, no margin and the 400 ms (`Reach::LIST`); the strip of the horizontal tabs has its own (`workspace/strip_hide.rs`: as deep as its row, a margin of twelve, no wait).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    /// How deep from the edge, in points, the pointer brings the drawer.
    pub edge: f32,
    /// How much past the drawer's own width the pointer still keeps a drawer that is up. It brings nothing, and a press there is not the drawer's.
    pub margin: f32,
    /// How long a drawer that the pointer brought waits after the pointer has gone past the margin before it goes: nothing, and it goes with the event that moved the pointer.
    pub leave: Duration,
}

impl Reach {
    /// The list's drawer: `EDGE`, no margin and `LEAVE`.
    pub const LIST: Reach = Reach { edge: EDGE, margin: 0.0, leave: LEAVE };
}

/// Who brought the drawer, which says what ends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The pointer did, by being at the edge: it goes when the pointer has been away for `LEAVE`.
    Pointer,
    /// A hand did, with the list button of the bar, a key, the swipe or a command: it stays until it is put away.
    Hand,
    /// The palette's `Reveal the tabs` did (`tabs_hide = "hidden"`, b3171): it goes by itself `PEEK` after it came. A pointer in it, or something of the drawer's that holds it, makes it the
    /// pointer's (`Cause::Pointer`), which goes as the pointer's does; Escape and a press in a pane put it away at once.
    Peek,
    /// The pin did (his A1212c): it stays whatever the pointer, Escape or a press in a pane say, until the pin is pressed again or the key puts the drawer away.
    Pin,
}

/// What the window knows when it asks. All of it is read now and none of it is kept here.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// How wide the drawer is, in points: what the person dragged the list to, within its bounds. None where the list has no room (a
    /// window under 480 points) or the tabs are along the top.
    pub width: f32,
    /// The edge begins this far down the window: under the top row, where the traffic lights and the bar's buttons are.
    pub top: f32,
    /// How deep the edge is, how far past `width` the pointer still keeps the drawer and how long it waits: `Reach::LIST` for the list.
    pub reach: Reach,
    /// The edge is the app's to take: the window is in front, and what is under the pointer is no program that asked for the mouse.
    pub free: bool,
    /// A button is down: a text being selected, a divider, the window itself being dragged. Nothing is brought by a pointer that drags.
    pub pressed: bool,
    /// Something that belongs to the drawer is open: the menu of a tab, a rename, a tab or a pane being carried, the card of a tab, the
    /// edge of the drawer being dragged.
    pub held: bool,
    /// Something covers the window (the palette, the overview, a sheet): the drawer neither comes nor stays.
    pub covered: bool,
}

/// What the rule keeps between two questions: how the drawer came, since when the pointer has been away, and where the pointer is.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drawer {
    /// Whether it is up, and what brought it.
    up: Option<Cause>,
    /// Since when the pointer has been away from a drawer it brought; none while it is in the drawer, while something holds it, and for a
    /// hand's drawer.
    off_since: Option<Instant>,
    /// The drawer was put away while the pointer was at the edge: it stays down until the pointer has left the edge once, or it would
    /// spring back under the hand that just sent it away.
    latched: bool,
    /// Where the pointer is in the window, in points; none outside it.
    at: Option<(f32, f32)>,
    /// When a peek ends: set with the peek, none for every other cause.
    peek_until: Option<Instant>,
    /// The pin holds the drawer: kept apart from `up` so that a window that covers the drawer for a moment (the palette) finds the pin where it left it.
    pinned: bool,
}

/// Whether a pointer at `at` is on the edge that brings the drawer.
pub fn at_edge(at: Option<(f32, f32)>, top: f32) -> bool {
    within(at, EDGE, top)
}

/// Whether a pointer at `at` is within `depth` points of the edge, and not above `top` along it.
pub fn within(at: Option<(f32, f32)>, depth: f32, top: f32) -> bool {
    at.is_some_and(|(x, y)| (0.0..depth).contains(&x) && y >= top)
}

/// Whether the pointer is in the drawer: its column takes the whole height of the window.
fn in_drawer(at: Option<(f32, f32)>, width: f32) -> bool {
    at.is_some_and(|(x, _)| (0.0..width).contains(&x))
}

impl Drawer {
    /// Whether the drawer is up as of the last answer.
    pub fn is_up(&self) -> bool {
        self.up.is_some()
    }

    /// What brought it, while it is up.
    pub fn cause(&self) -> Option<Cause> {
        self.up
    }

    /// The pointer is at `at`, or has left the window (`None`). This only notes it: `settle` is what answers.
    pub fn point(&mut self, at: Option<(f32, f32)>) {
        // A pointer with no place (not a number) is nowhere.
        self.at = at.filter(|(x, y)| x.is_finite() && y.is_finite());
    }

    /// THE rule: whether the drawer is up now. It is asked after every pointer move, at every frame and when the timer of the 400 ms
    /// ends, and moves the drawer up or down itself.
    pub fn settle(&mut self, moment: &Moment, now: Instant) -> bool {
        // A list that has no room, or a window that is covered, has no drawer and none waiting to come back. A pin goes with the room, and only waits under a cover.
        if !moment.width.is_finite() || moment.width <= 0.0 || moment.covered {
            self.up = None;
            self.off_since = None;
            self.peek_until = None;
            self.latched = false;
            if !moment.width.is_finite() || moment.width <= 0.0 {
                self.pinned = false;
            }
            return false;
        }
        if self.pinned {
            // Nothing the pointer or the clock says reaches a pinned drawer.
            self.up = Some(Cause::Pin);
            self.off_since = None;
            self.peek_until = None;
            self.latched = false;
            return true;
        }
        let edge = within(self.at, moment.reach.edge, moment.top);
        if !edge {
            self.latched = false;
        }
        match self.up {
            None => {
                if edge && moment.free && !moment.pressed && !self.latched {
                    self.up = Some(Cause::Pointer);
                    self.off_since = None;
                }
            }
            Some(Cause::Hand | Cause::Pin) => self.off_since = None,
            Some(Cause::Peek) => {
                if in_drawer(self.at, moment.width) || moment.held {
                    // What the pointer has come into, or what something of the drawer's holds, is the pointer's from now on: it goes as the pointer's does.
                    self.up = Some(Cause::Pointer);
                    self.peek_until = None;
                    self.off_since = None;
                } else if self.peek_until.is_none_or(|end| now >= end) {
                    self.up = None;
                    self.peek_until = None;
                }
            }
            Some(Cause::Pointer) => {
                // The drawer is kept by the pointer in it or within the margin past it, and by what holds it; past the margin it waits `leave` (nothing, for the strip).
                if in_drawer(self.at, moment.width + moment.reach.margin) || moment.held {
                    self.off_since = None;
                } else {
                    let since = *self.off_since.get_or_insert(now);
                    if now.saturating_duration_since(since) >= moment.reach.leave {
                        self.up = None;
                        self.off_since = None;
                    }
                }
            }
        }
        self.up.is_some()
    }

    /// Something asked for the drawer by hand: a key, the swipe, the list button of the bar or a command. It stays until it is put away
    /// (the pointer going away does not end it), and nothing holds it back after an earlier put-away.
    pub fn bring(&mut self) {
        // A pinned drawer is held already, and a hand's drawer would let go of the pin at the next Escape.
        if self.pinned {
            return;
        }
        self.latched = false;
        self.off_since = None;
        self.peek_until = None;
        self.up = Some(Cause::Hand);
    }

    /// The palette's `Reveal the tabs` asked for a look at the drawer (b3171): it comes and goes by itself `PEEK` after `now`. A drawer that is up already, whether a hand's or the pointer's, is left as it is
    /// (a look is never taken for a hold); one that is a peek already has its time begin again.
    pub fn peek(&mut self, now: Instant) {
        if self.pinned || matches!(self.up, Some(Cause::Hand | Cause::Pointer)) {
            return;
        }
        self.latched = false;
        self.off_since = None;
        self.peek_until = Some(now + PEEK);
        self.up = Some(Cause::Peek);
    }

    /// A key asked for a glance at the drawer (`glance.rs`): it comes as the pointer's drawer does, so it goes the way a pointer's goes, the wait of `leave` after what holds it lets go. A
    /// drawer that is up already is left as it is: a glance never turns a hand's drawer into one that goes by itself. The latch of a drawer that was put away under the pointer is for the
    /// pointer's own springing back, and a key is not that.
    pub fn glance(&mut self) {
        if self.up.is_none() {
            self.latched = false;
            self.off_since = None;
            self.up = Some(Cause::Pointer);
        }
    }

    /// The same ask as a switch: up when it is down, and put away when it is up. The key is the one hand that can put a pinned drawer away: it lets go of the pin first, and a drawer that was
    /// only covered at that moment stays down, for the key was meant for the pin.
    pub fn toggle(&mut self, moment: &Moment) {
        let was_pinned = std::mem::take(&mut self.pinned);
        if self.up.is_some() {
            self.put_away(moment);
        } else if !was_pinned {
            self.bring();
        }
    }

    /// The pin was pressed: the drawer is up and stays up, whoever brought it and whatever came after, until `unpin` or `toggle`.
    pub fn pin(&mut self) {
        self.pinned = true;
        self.latched = false;
        self.off_since = None;
        self.peek_until = None;
        self.up = Some(Cause::Pin);
    }

    /// The pin was pressed again: the drawer is let go, and it is the pointer's from here on (the pin is a button in the drawer, so the pointer is in it), which goes as the pointer's does.
    pub fn unpin(&mut self) {
        self.pinned = false;
        if self.up == Some(Cause::Pin) {
            self.up = Some(Cause::Pointer);
            self.off_since = None;
        }
    }

    /// Whether the pin holds the drawer.
    pub fn is_pinned(&self) -> bool {
        self.pinned
    }

    /// The pointer is at the edge now and a hand has just taken the tabs away from it (the bar's button stands inside the band that brings the bar): the drawer stays down until the pointer has left the edge once,
    /// as it does after `put_away`. It is for a drawer that is down; an up one has `put_away` for this.
    pub fn latch(&mut self) {
        if self.up.is_none() {
            self.latched = true;
        }
    }

    /// The drawer is put away at once: Escape, the same key again, the list button, a press in a pane. If the pointer is at the edge it
    /// stays down until the pointer has been off the edge once. A pinned drawer is put away by none of these: only `toggle` and `unpin` let go of it.
    pub fn put_away(&mut self, moment: &Moment) {
        if self.pinned || self.up.take().is_none() {
            return;
        }
        self.off_since = None;
        self.peek_until = None;
        self.latched = within(self.at, moment.reach.edge, moment.top);
    }

    /// A button went down where the pointer is: a press anywhere but in the drawer puts it away without waiting for the 400 ms, unless
    /// something of the drawer's is open (a menu to be dismissed, the card of a tab with a link in it): that is not the pane's press. The margin past the drawer keeps it, but is not the
    /// drawer: a press there is the pane's.
    pub fn press(&mut self, moment: &Moment) {
        if self.up.is_some() && !moment.held && !in_drawer(self.at, moment.width) {
            self.put_away(moment);
        }
    }

    /// How long until the drawer would go if nothing changed: what the timer is set to. None when no clock is running (it is not up, the
    /// pointer is in it, something holds it, or it is a hand's). A peek's clock is the rest of its `PEEK`.
    pub fn leaves_in(&self, now: Instant) -> Option<Duration> {
        if let (Some(Cause::Peek), Some(end)) = (self.up, self.peek_until) {
            return Some(end.saturating_duration_since(now));
        }
        let since = self.off_since?;
        Some(LEAVE.saturating_sub(now.saturating_duration_since(since)))
    }
}
