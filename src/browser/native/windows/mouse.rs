//! The mouse of the pages: what the window forwards to a page, since a page gets no mouse, wheel or pen event by itself (rows 23 and 24 of the plan for the Windows page).
//!
//! WHAT GPUI FAST GIVES. A page in visual hosting is drawn into a visual and has no window that the system's mouse can reach, so nothing of the person's hand arrives at it unless the program sends it
//! (`SendMouseInput` of the page's composition controller). The window's composition forwards to a native surface the buttons, the moves, the wheel and the leaving of its pointer (`WindowComposition::on_input`,
//! one handler for each surface; the points are in the window's content, in points), and nothing else: it hands the surface the buttons of the whole press (a surface is the pointer's from the press of
//! a button until the last one is let go, wherever the pointer goes: that is the capture of a drag), and says `MouseExited` to the surface that the pointer has left, before it says the next move to the
//! next one. Touch and pen are not forwarded as such: the window handles no pointer message, so the system turns a finger or a pen into the mouse messages that this file takes, and the page's own
//! touch and pen input (pressure, a pinch, a scroll that follows the finger: `SendPointerInput`) has no way in from here.
//!
//! WHAT THE PAGE IS TOLD. Each event becomes the messages that Windows itself would have sent a window of the page's: the kinds of `SendMouseInput` are the numbers of the Windows messages (the header,
//! `WebView2.h`, lists them, and Microsoft's page for the controller says what each argument is, with a sample that relays a window's messages the same way), the keys are the `MK_` bits that the message
//! carried (the buttons that are down, with the one that this message is about counted in a press and not in its release, and Shift and Control), and the point is in the page's own pixels.
//!  - THE POINT. GPUI Windows divides the pixels that the system says by the window's scale to make the points of an event, so the point is made again by multiplying by the same scale and rounding (what
//!    comes back is the whole pixel that the system said, for every pixel at every scale that a screen has: a test goes over them all), less the corner of the card in the window's pixels (`layer::device_bounds`,
//!    which the surface is put in): the page's own pixel (0, 0) is the card's corner. A point that is outside the card (a drag that goes on beyond it) is sent as it is, negative or beyond the size: the page
//!    follows a drag that leaves it, as a window that has the mouse captured does.
//!  - THE BUTTONS. Left, right, middle, and the two others (X1 and X2, whose number goes in the data). The second press of two in quick succession is the double click of the message numbers (GPUI counts
//!    the presses itself, and Windows makes a double click of the second, so every even count is one: a third press is a press, and a fourth is a double click). The page is told what it has been told is down, in
//!    this file, and not what the event says: a move that says no button is down, while the page was told that one is, means that the release was lost (the window lost the mouse, or the program was switched
//!    away from in the middle of a press), and the release is sent before the move; a press of a button that is down already sends the release first; and a release of a button that the page was never told
//!    was down is not sent.
//!  - THE LEAVE. When the surface is left, the page is sent `LEAVE`, which is the message that makes a page drop its hover (a menu of hover, a link's colour); its keys, data and point are all zero. The same
//!    is done when the page that the mouse is forwarded to is no longer the one in front (another tab, or the card is gone): what it held is let go of and it is told that the pointer has left it. And when the pointer
//!    leaves the WINDOW: GPUI Fast on Windows does not say `MouseExited` then (it is said only when the pointer goes from a surface to another place of the same window), so the window is asked every frame whether it
//!    has the pointer (`Mouse::window_hovered`), and a drag that goes on beyond the window is not left until its button is let go of.
//!  - THE WHEEL. GPUI Windows turns the system's notches into lines (a notch is 120 of the wheel's own units, and a line count of `SPI_GETWHEELSCROLLLINES`, 3 as it is set, for the vertical wheel and of
//!    `SPI_GETWHEELSCROLLCHARS` for the horizontal one, and for the vertical wheel while Shift is down, which it turns into a horizontal scroll), with the horizontal wheel's sign turned over (it is turned so
//!    that a positive number is a scroll to the left, as for the vertical one a positive number is a scroll up). The page takes the wheel's own units (a positive number is a wheel turned forward, away from
//!    the person, and for the horizontal wheel to the right) and does what Windows does with the settings itself, so the lines are turned back into notches by the same settings, read when the wheel is
//!    turned, and the sign is turned back. A setting of no lines scrolls nothing, as it does in the window; the page-at-a-time setting is `u32::MAX` lines and comes back as the notches that it was. A wheel
//!    turned with Shift down is sent as the vertical wheel with Shift in its keys, as the person turned it: the page makes it sideways itself. A precision touchpad reaches GPUI Windows as wheel messages of
//!    small amounts, which it turns into fractions of a line, and they come back as the same small amounts. A scroll that is given in points (the window's own pan of a finger, and whatever else says its
//!    distance in points) is sent as the notches that scroll the page that many points (a notch scrolls the page 100 points, which was measured at 125%), as small steps of the wheel's unit, and what
//!    is left over of a step is kept for the next one. The key of Control goes with the wheel, and where the page zooms by it is the page's own business.
//!  - THE KEYBOARD. A press is told to the window (`Event::Pressed`) before the page is told it: the page takes the keyboard of the system for itself when it is clicked, and the window must know that
//!    the page is what the person is on, or its next frame would take the keyboard back from a page that does not have the window's own focus (`Host::focus`).
//!  - THE CURSOR. The page says which cursor it wants (`Pointed::cursor`, the system's number of it: `cursor`), and the window shows it while the pointer is over the page and has no other (`Mouse::cursor`, asked
//!    by the paint of the card: the toolkit's window-wide cursor). Whether the pointer is over the page is what the page was last told (a move or a press enters it, the leave leaves it), and the window is
//!    told to draw again, where it asks, whenever that changes (`Event::Cursor`); the page's own change of cursor is told the same way, by the page (`web`).
//!
//! WHICH PAGE. The handler of a surface does not know the page that is on it (a surface is the next tab's when its tab is closed): the window tells where the page in front stands every time it places
//! the pages (`Mouse::aim`), and what the handlers are given goes to that page.
//!
//! NOT PROVED HERE (a hidden desktop has no hand): a real wheel (its feel, and the settings of a machine that has others), a real drag out of the window, hover, the touchpad's inertia, and touch and pen.

use super::super::{Event, Events};
use super::cursor;
use gpui_kit::{CursorStyle, DispatchEventResult, Modifiers, MouseButton, NavigationDirection, Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent, TouchPhase};
use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::Arc;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::UI::WindowsAndMessaging::{SPI_GETWHEELSCROLLCHARS, SPI_GETWHEELSCROLLLINES, SYSTEM_PARAMETERS_INFO_ACTION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW};

/// The kinds of `SendMouseInput` that stand alone (`COREWEBVIEW2_MOUSE_EVENT_KIND`, which are the numbers of the messages of Windows): the others are a button's, and go with it (`button`).
const MOVE: i32 = 512;
const WHEEL: i32 = 522;
const HORIZONTAL_WHEEL: i32 = 526;
const LEAVE: i32 = 675;

/// The keys of `SendMouseInput` (`COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS`, the `MK_` bits of a message): the buttons, and the two modifiers that a message carries.
const LEFT: u32 = 0x1;
const RIGHT: u32 = 0x2;
const SHIFT: u32 = 0x4;
const CONTROL: u32 = 0x8;
const MIDDLE: u32 = 0x10;
const X1: u32 = 0x20;
const X2: u32 = 0x40;

/// The buttons, each as the message of its press (its release is the next number, and its double click the one after), its bit among the keys and what the data says of it.
const BUTTONS: [(i32, u32, u32); 5] = [(513, LEFT, 0), (516, RIGHT, 0), (519, MIDDLE, 0), (523, X1, 1), (523, X2, 2)];

/// A notch of a wheel, in the wheel's own units (`WHEEL_DELTA`).
const NOTCH: f32 = 120.0;

/// The setting of a wheel that scrolls a page at a time (`WHEEL_PAGESCROLL`).
const PAGE_AT_A_TIME: u32 = u32::MAX;

/// How far the page scrolls for one line of the system's setting, in points: a notch of 3 lines scrolls the page 100 points, as it does in any program that uses the web view's own wheel.
const LINE: f32 = 100.0 / 3.0;

/// The button of GPUI's as `BUTTONS` has it.
fn button(button: MouseButton) -> (i32, u32, u32) {
    match button {
        MouseButton::Left => BUTTONS[0],
        MouseButton::Right => BUTTONS[1],
        MouseButton::Middle => BUTTONS[2],
        MouseButton::Navigate(NavigationDirection::Back) => BUTTONS[3],
        MouseButton::Navigate(NavigationDirection::Forward) => BUTTONS[4],
    }
}

/// The keys that the modifiers of an event are.
fn modifier_keys(modifiers: Modifiers) -> u32 {
    (if modifiers.shift { SHIFT } else { 0 }) | (if modifiers.control { CONTROL } else { 0 })
}

/// One call of `SendMouseInput`: the kind, the keys, the data (the wheel's amount, as the 32 bits that carry the sign of a number of 16, or which X button) and the point in the page's own pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Message {
    pub kind: i32,
    pub keys: u32,
    pub data: u32,
    pub at: (i32, i32),
}

/// One step of a drag that comes from outside the window (a file from a folder, a link, some text) and is over the page, as the system's drop target is told of it (`drops`): the keys that are down (the `MK_`
/// bits), the point in the page's own pixels (the card's corner is (0, 0), as the mouse's point is: `Card::local`) and the effects that the source allows (the `DROPEFFECT_` bits). The data is the source's own
/// object, which the page reads from.
#[derive(Clone, Copy, Debug)]
pub(super) enum Drag<'a> {
    Enter { data: &'a IDataObject, keys: u32, at: (i32, i32), effect: u32 },
    Over { keys: u32, at: (i32, i32), effect: u32 },
    Leave,
    Drop { data: &'a IDataObject, keys: u32, at: (i32, i32), effect: u32 },
}

/// What a page takes of the mouse: the system's own is `web::Web`, a test's is a stand-in that writes what it is sent. A call that the page refuses comes back as its words.
pub(super) trait Pointed {
    /// The page is sent one message.
    fn mouse(&self, message: Message) -> Result<(), String>;
    /// The system's number of the cursor that the page asks for (one of the `IDC_*` cursors; 0 where it is a cursor of the page's own image, or where the page has said none).
    fn cursor(&self) -> u32;
    /// The page is sent one step of a drag from outside the window. What comes back is the effect that the page answers with (`DROPEFFECT_NONE`, 0, where it takes nothing). A page that takes no drags refuses.
    fn drag(&self, step: Drag<'_>) -> Result<u32, String> {
        let _ = step;
        Err("this page takes no drags".to_string())
    }
}

/// Where the card of the page in front stands: its corner and its size in the window's pixels, and the window's scale (the one that GPUI divided the pixels by to make the points of an event).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Card {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub scale: f32,
}

impl Card {
    /// The point of an event (the window's points) as the page's own pixel.
    fn at(self, position: Point<Pixels>) -> (i32, i32) {
        let pixel = |points: Pixels| (points.as_f32() * self.scale).round() as i32;
        (pixel(position.x) - self.left, pixel(position.y) - self.top)
    }

    /// Whether the window's pixel `point` is in the card: its corner is, and the pixels past its far edge are not (a card of 700 by 500 at 50, 50 ends at the pixel 749, 549).
    pub(super) fn holds(self, point: (i32, i32)) -> bool {
        (self.left..self.left.saturating_add(self.width)).contains(&point.0) && (self.top..self.top.saturating_add(self.height)).contains(&point.1)
    }

    /// The window's pixel `point` as the page's own pixel, the card's corner being (0, 0): what `at` makes of an event's point, for a point that is already in the window's pixels.
    pub(super) fn local(self, point: (i32, i32)) -> (i32, i32) {
        (point.0 - self.left, point.1 - self.top)
    }
}

/// The settings that GPUI Windows turned the notches of the wheel into lines by: how many lines a notch of the vertical wheel is, and how many characters one of the horizontal wheel is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Wheel {
    pub lines: u32,
    pub chars: u32,
}

impl Wheel {
    /// What the system says now. A setting that the system does not say is 3, which is what Windows is set to.
    pub(super) fn system() -> Wheel {
        fn read(action: SYSTEM_PARAMETERS_INFO_ACTION) -> u32 {
            let mut value: u32 = 3;
            // SAFETY: the call writes one `u32` through the pointer, which is a local that is there for the whole call; the flags ask for nothing to be changed.
            let _ = unsafe { SystemParametersInfoW(action, 0, Some((&mut value as *mut u32).cast::<c_void>()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default()) };
            value
        }
        Wheel { lines: read(SPI_GETWHEELSCROLLLINES), chars: read(SPI_GETWHEELSCROLLCHARS) }
    }
}

/// A distance in lines (or characters) as the wheel's own units, by the setting that made it: a setting of none is no distance.
fn units(distance: f32, per_notch: u32) -> f32 {
    if per_notch == 0 { 0.0 } else { distance / per_notch as f32 * NOTCH }
}

/// A number of the wheel's own units as the data of a message: the number of 16 bits that a wheel message carries, with its sign carried into the 32.
fn data_of(units: i32) -> u32 {
    units.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as u32
}

/// What one event came to: the messages that the page is sent, whether a button went down on the page, and whether the pointer is over the page after it.
#[derive(Debug, PartialEq)]
pub(super) struct Step {
    pub messages: Vec<Message>,
    pub pressed: bool,
    pub over: bool,
}

/// What the page has been told of the mouse, and so what it is to be told next: the buttons that it was told are down, whether the pointer is over it, the last point it was given and what is left
/// over of the touchpad's scrolling.
#[derive(Default)]
pub(super) struct Forward {
    held: u32,
    over: bool,
    at: (i32, i32),
    rest: (f32, f32),
}

impl Forward {
    /// The messages that an event of the window comes to, or none where the page has no use for it.
    pub(super) fn step(&mut self, event: &PlatformInput, card: Card, wheel: &dyn Fn() -> Wheel) -> Option<Step> {
        let mut messages = Vec::new();
        let mut pressed = false;
        let mut over = true;
        match event {
            PlatformInput::MouseDown(down) => {
                let at = self.arrive(card, down.position);
                let keys = modifier_keys(down.modifiers);
                let (press, bit, data) = button(down.button);
                if self.held & bit != 0 {
                    // The release never came: the page is told it before it is told the press.
                    self.held &= !bit;
                    messages.push(Message { kind: press + 1, keys: self.held | keys, data, at });
                }
                self.held |= bit;
                // Windows makes a double click of the second press of two, and the press after that begins again.
                let kind = if down.click_count >= 2 && down.click_count % 2 == 0 { press + 2 } else { press };
                messages.push(Message { kind, keys: self.held | keys, data, at });
                pressed = true;
            }
            PlatformInput::MouseUp(up) => {
                let at = self.arrive(card, up.position);
                let (press, bit, data) = button(up.button);
                if self.held & bit == 0 {
                    // The page was never told that this button went down, so it is not told that it came up.
                    return Some(Step { messages, pressed, over: self.over });
                }
                self.held &= !bit;
                messages.push(Message { kind: press + 1, keys: self.held | modifier_keys(up.modifiers), data, at });
            }
            PlatformInput::MouseMove(moved) => {
                let at = self.arrive(card, moved.position);
                let keys = modifier_keys(moved.modifiers);
                if moved.pressed_button.is_none() && self.held != 0 {
                    // The system says that no button is down, and the page was told that some are: their releases were lost.
                    for (press, bit, data) in BUTTONS {
                        if self.held & bit != 0 {
                            self.held &= !bit;
                            messages.push(Message { kind: press + 1, keys: self.held | keys, data, at });
                        }
                    }
                }
                messages.push(Message { kind: MOVE, keys: self.held | keys, data: 0, at });
            }
            PlatformInput::MouseExited(_) => {
                messages.push(leave());
                over = false;
            }
            PlatformInput::Scroll(scroll) => {
                let at = self.arrive(card, scroll.position);
                self.scroll(scroll, at, wheel, &mut messages);
            }
            _ => return None,
        }
        self.over = over;
        Some(Step { messages, pressed, over })
    }

    /// The page is no longer the one that the mouse is forwarded to: the buttons that it was told are down are let go, and it is told that the pointer has left it (if it was told that it was over it).
    pub(super) fn reset(&mut self) -> Vec<Message> {
        let mut messages = Vec::new();
        for (press, bit, data) in BUTTONS {
            if self.held & bit != 0 {
                self.held &= !bit;
                messages.push(Message { kind: press + 1, keys: self.held, data, at: self.at });
            }
        }
        if std::mem::take(&mut self.over) {
            messages.push(leave());
        }
        self.rest = (0.0, 0.0);
        messages
    }

    /// Whether the page was told that the pointer is over it (and not told since that it left).
    pub(super) fn over(&self) -> bool {
        self.over
    }

    /// The pointer has left the window (not only the page): the page is told that it has left it, if it was told that the pointer was over it. Where a button is down the drag goes on (the window keeps the
    /// pointer while a button is held), and the page is told when the button is let go of and the pointer is still not in the window.
    pub(super) fn leave_window(&mut self) -> Vec<Message> {
        if self.held == 0 && std::mem::take(&mut self.over) { vec![leave()] } else { Vec::new() }
    }

    /// The point of an event, which is the last that the page was given.
    fn arrive(&mut self, card: Card, position: Point<Pixels>) -> (i32, i32) {
        self.at = card.at(position);
        self.at
    }

    /// The messages of a scroll.
    fn scroll(&mut self, scroll: &ScrollEvent, at: (i32, i32), wheel: &dyn Fn() -> Wheel, messages: &mut Vec<Message>) {
        let keys = self.held | modifier_keys(scroll.modifiers);
        let mut push = |kind: i32, amount: i32| {
            if amount != 0 {
                messages.push(Message { kind, keys, data: data_of(amount), at });
            }
        };
        let Wheel { lines, chars } = wheel();
        match scroll.delta {
            ScrollDelta::Lines(lines_moved) => {
                let (x, y) = (lines_moved.x, lines_moved.y);
                if scroll.modifiers.shift && y == 0.0 && x != 0.0 {
                    // GPUI Windows turned a wheel turned with Shift down into a sideways scroll by the characters; what was turned is the vertical wheel.
                    push(WHEEL, units(x, chars).round() as i32);
                } else {
                    push(WHEEL, units(y, lines).round() as i32);
                    push(HORIZONTAL_WHEEL, -(units(x, chars).round() as i32));
                }
            }
            ScrollDelta::Pixels(points) => {
                // The page scrolls `LINE` points for a line of the setting, and the setting that scrolls a page at a time is no setting to scroll by points: 3 stands for it.
                let per_notch = |setting: u32| if setting == PAGE_AT_A_TIME { 3.0 } else { setting as f32 };
                let across = |points: f32, setting: u32| if setting == 0 { 0.0 } else { points / (per_notch(setting) * LINE) * NOTCH };
                if scroll.touch_phase == TouchPhase::Started {
                    self.rest = (0.0, 0.0);
                }
                self.rest.0 += across(points.x.as_f32(), chars);
                self.rest.1 += across(points.y.as_f32(), lines);
                let (sideways, down) = (self.rest.0.trunc(), self.rest.1.trunc());
                self.rest.0 -= sideways;
                self.rest.1 -= down;
                push(WHEEL, down as i32);
                push(HORIZONTAL_WHEEL, -(sideways as i32));
                if matches!(scroll.touch_phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                    self.rest = (0.0, 0.0);
                }
            }
        }
    }
}

/// The page is told that the pointer has left it.
fn leave() -> Message {
    Message { kind: LEAVE, keys: 0, data: 0, at: (0, 0) }
}

/// What a handler of the window's composition answers for an event that it took: nothing else of the window is to have it.
pub(super) fn consumed() -> DispatchEventResult {
    DispatchEventResult { propagate: false, default_prevented: true }
}

/// What it answers for an event that it left: the window goes on with it as it would have.
pub(super) fn unhandled() -> DispatchEventResult {
    DispatchEventResult { propagate: true, default_prevented: false }
}

/// The page in front and where its card stands.
type Aim = (Rc<dyn Pointed>, Card);

/// The mouse of the window's pages: what the window's composition hands the surfaces goes to the page in front (`input`), and where that page stands is told to it in every frame (`aim`).
pub(super) struct Mouse {
    /// Where the window is told that a button went down on the page.
    events: Arc<Events>,
    inner: RefCell<Inner>,
}

struct Inner {
    forward: Forward,
    aim: Option<Aim>,
    /// What the page last refused: written to the log once, and again only when the words are others, because a refused page is asked at every move.
    refused: Option<String>,
}

/// Whether two pages are one page.
fn same_page(one: &Rc<dyn Pointed>, other: &Rc<dyn Pointed>) -> bool {
    std::ptr::addr_eq(Rc::as_ptr(one), Rc::as_ptr(other))
}

impl Mouse {
    /// A mouse with no page to forward to. A button that goes down on a page is told to the window in `events`.
    pub(super) fn new(events: Arc<Events>) -> Rc<Mouse> {
        Rc::new(Mouse { events, inner: RefCell::new(Inner { forward: Forward::default(), aim: None, refused: None }) })
    }

    /// The page in front and where its card stands, or none where there is none (a frame with no card). Asked in every frame. A page that is not the one that it was is let go of: the buttons that it was told
    /// are down are released and it is told that the pointer has left it, which is the last that it hears.
    pub(super) fn aim(&self, at: Option<Aim>) {
        let (old, owed, was_over) = {
            let mut inner = self.inner.borrow_mut();
            let same = match (&inner.aim, &at) {
                (Some((old, _)), Some((new, _))) => same_page(old, new),
                (None, None) => true,
                _ => false,
            };
            if same {
                inner.aim = at;
                return;
            }
            let was_over = inner.forward.over();
            let owed = inner.forward.reset();
            (std::mem::replace(&mut inner.aim, at), owed, was_over)
        };
        if was_over {
            // The pointer was over a page and is over none now: the cursor that the window shows is no longer the page's.
            self.events.push(Event::Cursor);
        }
        if let Some((old, _)) = old {
            self.tell(old.as_ref(), owed);
        }
    }

    /// Whether the window has the pointer (`Window::is_window_hovered`), asked in every frame that places the pages. GPUI Fast on Windows never says `MouseExited` when the pointer leaves the window (its window
    /// procedure only notes that the pointer is gone; the composition says it only when the pointer goes from a surface to another place of the same window), so the page would keep its hover for as long as the
    /// pointer is away; a window that has not the pointer is where the page is told that it has left it.
    pub(super) fn window_hovered(&self, hovered: bool) {
        if hovered {
            return;
        }
        let (page, owed) = {
            let mut inner = self.inner.borrow_mut();
            let Some((page, _)) = inner.aim.clone() else { return };
            (page, inner.forward.leave_window())
        };
        if !owed.is_empty() {
            self.events.push(Event::Cursor);
        }
        self.tell(page.as_ref(), owed);
    }

    /// The page in front and where its card stands, as the last frame told (`aim`): what a drag from outside the window is forwarded to (`drops`). None where no page is in front.
    pub(super) fn aimed(&self) -> Option<Aim> {
        self.inner.borrow().aim.clone()
    }

    /// The cursor that the page in front asks for, while the pointer is over it; none where it is not, or where no page is in front: the window shows its own then. The page's own number is turned into the style that the
    /// toolkit draws for it (`cursor`).
    pub(super) fn cursor(&self) -> Option<CursorStyle> {
        let inner = self.inner.borrow();
        let (page, _) = inner.aim.as_ref()?;
        inner.forward.over().then(|| cursor::style_of(page.cursor()))
    }

    /// An event of the window's composition for a surface: it goes to the page in front. What is taken is consumed, and what the page has no use for (or has none to go to) is left to the window.
    pub(super) fn input(&self, event: &PlatformInput, wheel: &dyn Fn() -> Wheel) -> DispatchEventResult {
        let (page, step, was_over) = {
            let mut inner = self.inner.borrow_mut();
            let Some((page, card)) = inner.aim.clone() else { return unhandled() };
            let was_over = inner.forward.over();
            let Some(step) = inner.forward.step(event, card, wheel) else { return unhandled() };
            (page, step, was_over)
        };
        if step.pressed {
            self.events.push(Event::Pressed);
        }
        if step.over != was_over {
            // The pointer came to the page or left it: the window is drawn again, and shows the page's cursor or its own.
            self.events.push(Event::Cursor);
        }
        self.tell(page.as_ref(), step.messages);
        consumed()
    }

    /// Sends the messages in order. The state is not borrowed while the page is called: a page that answers by calling into the mouse must not find it locked.
    fn tell(&self, page: &dyn Pointed, messages: Vec<Message>) {
        for message in messages {
            match page.mouse(message) {
                Ok(()) => self.inner.borrow_mut().refused = None,
                Err(why) => {
                    let mut inner = self.inner.borrow_mut();
                    if inner.refused.as_ref() != Some(&why) {
                        log::warn!("the page did not take the mouse: {why}");
                        inner.refused = Some(why);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::stand_in;
    use super::*;
    use gpui_kit::{MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, ScrollSource, point, px};
    use std::cell::Cell;

    /// The card of the pictures at 125 percent: at 50, 50 in the window's pixels.
    const CARD: Card = Card { left: 50, top: 50, width: 700, height: 500, scale: 1.25 };

    const SETTINGS: Wheel = Wheel { lines: 3, chars: 3 };

    fn settings() -> Wheel {
        SETTINGS
    }

    fn no_keys() -> Modifiers {
        Modifiers::default()
    }

    fn shift() -> Modifiers {
        Modifiers { shift: true, ..Modifiers::default() }
    }

    /// The event for the pixel (`x`, `y`) of the window at `scale`, as GPUI Windows makes it: the pixel divided by the scale.
    fn points(x: i32, y: i32, scale: f32) -> Point<Pixels> {
        point(px(x as f32 / scale), px(y as f32 / scale))
    }

    fn press(button: MouseButton, count: usize, modifiers: Modifiers) -> PlatformInput {
        PlatformInput::MouseDown(MouseDownEvent { button, position: points(125, 100, 1.25), modifiers, click_count: count, first_mouse: false })
    }

    fn release(button: MouseButton) -> PlatformInput {
        PlatformInput::MouseUp(MouseUpEvent { button, position: points(125, 100, 1.25), modifiers: no_keys(), click_count: 1 })
    }

    fn moved_to(x: i32, y: i32, pressed: Option<MouseButton>, modifiers: Modifiers) -> PlatformInput {
        PlatformInput::MouseMove(MouseMoveEvent { position: points(x, y, 1.25), pressed_button: pressed, modifiers })
    }

    fn exited() -> PlatformInput {
        PlatformInput::MouseExited(MouseExitEvent { position: points(10, 10, 1.25), pressed_button: None, modifiers: no_keys() })
    }

    fn scrolled(delta: ScrollDelta, modifiers: Modifiers, phase: TouchPhase) -> PlatformInput {
        PlatformInput::Scroll(ScrollEvent { position: points(125, 100, 1.25), delta, modifiers, touch_phase: phase, source: ScrollSource::Pointer })
    }

    fn by_lines(x: f32, y: f32, modifiers: Modifiers) -> PlatformInput {
        scrolled(ScrollDelta::Lines(point(x, y)), modifiers, TouchPhase::Moved)
    }

    fn by_points(x: f32, y: f32, phase: TouchPhase) -> PlatformInput {
        scrolled(ScrollDelta::Pixels(point(px(x), px(y))), no_keys(), phase)
    }

    /// What the page is sent for `event` in a forwarder that has been through nothing.
    fn sent(forward: &mut Forward, event: &PlatformInput) -> Vec<Message> {
        forward.step(event, CARD, &settings).expect("the page has a use for it").messages
    }

    fn message(kind: i32, keys: u32, data: u32, x: i32, y: i32) -> Message {
        Message { kind, keys, data, at: (x, y) }
    }

    /// The pixel (125, 100) of the window is the page's (75, 50) when the card is at 50, 50.
    const HERE: (i32, i32) = (75, 50);

    #[test]
    fn each_button_is_the_message_that_windows_sends_for_it_with_its_own_bit_in_the_press_and_none_in_the_release() {
        let (here_x, here_y) = HERE;
        for (button, press_kind, bit, data) in [
            (MouseButton::Left, 513, 0x1, 0),
            (MouseButton::Right, 516, 0x2, 0),
            (MouseButton::Middle, 519, 0x10, 0),
            (MouseButton::Navigate(NavigationDirection::Back), 523, 0x20, 1),
            (MouseButton::Navigate(NavigationDirection::Forward), 523, 0x40, 2),
        ] {
            let mut forward = Forward::default();
            assert_eq!(sent(&mut forward, &press(button, 1, no_keys())), [message(press_kind, bit, data, here_x, here_y)], "{button:?} down");
            assert_eq!(sent(&mut forward, &release(button)), [message(press_kind + 1, 0, data, here_x, here_y)], "{button:?} up");
        }
    }

    #[test]
    fn the_second_press_of_two_is_a_double_click_and_the_one_after_it_begins_again() {
        let mut forward = Forward::default();
        let mut kinds = Vec::new();
        for count in 1..=5 {
            kinds.push(sent(&mut forward, &press(MouseButton::Left, count, no_keys()))[0].kind);
            sent(&mut forward, &release(MouseButton::Left));
        }
        assert_eq!(kinds, [513, 515, 513, 515, 513], "a press, a double click, a press, a double click, a press");
        let mut forward = Forward::default();
        assert_eq!(sent(&mut forward, &press(MouseButton::Right, 2, no_keys()))[0].kind, 518);
        let mut forward = Forward::default();
        assert_eq!(sent(&mut forward, &press(MouseButton::Middle, 2, no_keys()))[0].kind, 521);
        let mut forward = Forward::default();
        assert_eq!(sent(&mut forward, &press(MouseButton::Navigate(NavigationDirection::Forward), 2, no_keys()))[0].kind, 525);
    }

    #[test]
    fn shift_and_control_go_with_every_message_and_alt_and_the_windows_key_do_not() {
        let mut forward = Forward::default();
        let all = Modifiers { shift: true, control: true, alt: true, platform: true, function: true };
        assert_eq!(sent(&mut forward, &press(MouseButton::Left, 1, all))[0].keys, 0x1 | 0x4 | 0x8);
        assert_eq!(sent(&mut forward, &moved_to(130, 100, Some(MouseButton::Left), shift()))[0].keys, 0x1 | 0x4, "a move with a button down and Shift");
        assert_eq!(sent(&mut forward, &release(MouseButton::Left))[0].keys, 0, "a release has no button of its own among the keys");
        assert_eq!(sent(&mut forward, &moved_to(130, 100, None, Modifiers { control: true, ..no_keys() }))[0].keys, 0x8);
        assert_eq!(sent(&mut forward, &by_lines(0.0, 3.0, all))[0].keys, 0x4 | 0x8);
    }

    #[test]
    fn every_button_that_is_down_is_among_the_keys_of_the_moves_and_the_presses_after_it() {
        let mut forward = Forward::default();
        sent(&mut forward, &press(MouseButton::Left, 1, no_keys()));
        assert_eq!(sent(&mut forward, &press(MouseButton::Right, 1, no_keys()))[0].keys, 0x1 | 0x2, "the second button's press has both");
        assert_eq!(sent(&mut forward, &moved_to(125, 100, Some(MouseButton::Left), no_keys()))[0].keys, 0x3, "the system says one button (the first it names), the page was told two");
        assert_eq!(sent(&mut forward, &release(MouseButton::Left))[0].keys, 0x2, "what is still down stays");
        assert_eq!(sent(&mut forward, &release(MouseButton::Right))[0].keys, 0);
    }

    #[test]
    fn a_move_is_the_message_of_a_move_at_the_page_pixel_and_the_pointer_is_over_the_page_after_it() {
        let mut forward = Forward::default();
        let step = forward.step(&moved_to(125, 100, None, no_keys()), CARD, &settings).expect("a move");
        assert_eq!(step, Step { messages: vec![message(512, 0, 0, 75, 50)], pressed: false, over: true });
    }

    #[test]
    fn a_press_is_told_as_a_press_and_a_move_or_a_release_is_not() {
        let mut forward = Forward::default();
        let down = forward.step(&press(MouseButton::Left, 1, no_keys()), CARD, &settings).expect("a press");
        assert!(down.pressed);
        assert!(!forward.step(&release(MouseButton::Left), CARD, &settings).expect("a release").pressed);
        assert!(!forward.step(&moved_to(125, 100, None, no_keys()), CARD, &settings).expect("a move").pressed);
    }

    #[test]
    fn the_point_is_the_pixel_that_the_system_said_less_the_corner_of_the_card_at_100_125_and_150_percent() {
        // The same pixel of the window, 300 by 200, in a card at 100, 80 pixels: the page's pixel is 200 by 120 at every scale; the points of the event are what GPUI Windows makes of it.
        for scale in [1.0_f32, 1.25, 1.5] {
            let card = Card { left: 100, top: 80, width: 400, height: 300, scale };
            let event = PlatformInput::MouseMove(MouseMoveEvent { position: points(300, 200, scale), pressed_button: None, modifiers: no_keys() });
            let mut forward = Forward::default();
            assert_eq!(forward.step(&event, card, &settings).expect("a move").messages, [message(512, 0, 0, 200, 120)], "at {scale}");
        }
        // The corner itself is the page's (0, 0), and the pixel before it is outside.
        let mut forward = Forward::default();
        let at = |x: i32, y: i32, forward: &mut Forward| forward.step(&moved_to(x, y, None, no_keys()), CARD, &settings).expect("a move").messages[0].at;
        assert_eq!(at(50, 50, &mut forward), (0, 0));
        assert_eq!(at(49, 49, &mut forward), (-1, -1));
    }

    #[test]
    fn the_pixel_that_the_system_said_comes_back_for_every_pixel_at_every_scale_of_a_screen() {
        // GPUI Windows divides by the scale (in 32 bits) and the forwarder multiplies by it: not one pixel of a 4K screen may come back as its neighbour, at the scales that Windows offers and the odd ones.
        for scale in [1.0_f32, 1.1, 1.25, 1.33, 1.5, 1.75, 2.0, 2.25, 2.5, 3.0, 3.5, 4.0, 5.0] {
            let card = Card { left: 0, top: 0, width: 400, height: 300, scale };
            for pixel in 0..4400 {
                let at = card.at(points(pixel, 4399 - pixel, scale));
                assert_eq!(at, (pixel, 4399 - pixel), "at scale {scale}");
            }
        }
    }

    #[test]
    fn a_point_outside_the_card_is_sent_as_it_is_so_that_a_drag_goes_on_beyond_it() {
        let mut forward = Forward::default();
        sent(&mut forward, &press(MouseButton::Left, 1, no_keys()));
        assert_eq!(sent(&mut forward, &moved_to(10, 20, Some(MouseButton::Left), no_keys())), [message(512, 0x1, 0, -40, -30)]);
        assert_eq!(sent(&mut forward, &moved_to(1900, 1200, Some(MouseButton::Left), no_keys())), [message(512, 0x1, 0, 1850, 1150)]);
    }

    #[test]
    fn leaving_is_the_leave_message_with_nothing_else_in_it_and_the_pointer_is_not_over_the_page_after_it() {
        let mut forward = Forward::default();
        sent(&mut forward, &moved_to(125, 100, None, no_keys()));
        let step = forward.step(&exited(), CARD, &settings).expect("the pointer left");
        assert_eq!(step, Step { messages: vec![message(675, 0, 0, 0, 0)], pressed: false, over: false });
        let again = forward.step(&moved_to(125, 100, None, no_keys()), CARD, &settings).expect("a move");
        assert!(again.over, "it is over the page again at its next move");
    }

    #[test]
    fn a_leave_does_not_let_go_of_a_button_that_is_down_because_the_press_is_the_pages_until_it_is_released() {
        let mut forward = Forward::default();
        sent(&mut forward, &press(MouseButton::Left, 1, no_keys()));
        sent(&mut forward, &exited());
        assert_eq!(sent(&mut forward, &moved_to(125, 100, Some(MouseButton::Left), no_keys()))[0].keys, 0x1, "still down for the page");
    }

    #[test]
    fn a_release_that_was_lost_is_made_good_by_the_next_move_that_says_no_button_is_down() {
        let mut forward = Forward::default();
        sent(&mut forward, &press(MouseButton::Left, 1, no_keys()));
        sent(&mut forward, &press(MouseButton::Middle, 1, no_keys()));
        let made_good = sent(&mut forward, &moved_to(130, 100, None, shift()));
        assert_eq!(made_good, [message(514, 0x10 | 0x4, 0, 80, 50), message(520, 0x4, 0, 80, 50), message(512, 0x4, 0, 80, 50)], "both releases, in the order of the buttons, then the move");
        assert_eq!(sent(&mut forward, &moved_to(130, 100, None, no_keys())), [message(512, 0, 0, 80, 50)], "nothing more is owed");
    }

    #[test]
    fn a_move_that_names_a_button_the_page_was_not_told_about_does_not_make_it_down() {
        // A press that began in the window itself and was dragged over the page is not the page's (the window's composition does not forward it); if one names a button, the page is told what it has been told.
        let mut forward = Forward::default();
        assert_eq!(sent(&mut forward, &moved_to(125, 100, Some(MouseButton::Left), no_keys())), [message(512, 0, 0, 75, 50)]);
    }

    #[test]
    fn a_press_of_a_button_that_is_down_releases_it_first_and_a_release_of_one_that_is_not_is_not_sent() {
        let mut forward = Forward::default();
        sent(&mut forward, &press(MouseButton::Left, 1, no_keys()));
        assert_eq!(sent(&mut forward, &press(MouseButton::Left, 1, no_keys())), [message(514, 0, 0, 75, 50), message(513, 0x1, 0, 75, 50)]);
        sent(&mut forward, &release(MouseButton::Left));
        let step = forward.step(&release(MouseButton::Left), CARD, &settings).expect("an event");
        assert_eq!(step.messages, [], "the page was told the release already");
        assert!(!step.pressed);
        let mut fresh = Forward::default();
        assert!(fresh.step(&release(MouseButton::Right), CARD, &settings).expect("an event").messages.is_empty());
    }

    #[test]
    fn what_the_page_has_no_use_for_is_not_forwarded() {
        let mut forward = Forward::default();
        let pinch = PlatformInput::Pinch(gpui_kit::PinchEvent::default());
        assert_eq!(forward.step(&pinch, CARD, &settings), None);
        let keys = PlatformInput::ModifiersChanged(gpui_kit::ModifiersChangedEvent::default());
        assert_eq!(forward.step(&keys, CARD, &settings), None);
    }

    #[test]
    fn a_notch_of_the_vertical_wheel_is_120_in_the_wheels_own_units_forward_is_positive() {
        let mut forward = Forward::default();
        // GPUI Windows: a notch forward (away from the person) at 3 lines is +3 lines, which scrolls the page up; the page takes +120 for it.
        assert_eq!(sent(&mut forward, &by_lines(0.0, 3.0, no_keys())), [message(522, 0, 120, 75, 50)]);
        assert_eq!(sent(&mut forward, &by_lines(0.0, -3.0, no_keys())), [message(522, 0, (-120_i32) as u32, 75, 50)], "a notch back is -120, with its sign carried through the 32 bits");
        assert_eq!(sent(&mut forward, &by_lines(0.0, 1.5, no_keys()))[0].data, 60, "half a notch");
        assert_eq!(sent(&mut forward, &by_lines(0.0, 6.0, no_keys()))[0].data, 240, "two notches in one event");
    }

    #[test]
    fn the_lines_are_turned_back_into_notches_by_the_setting_that_made_them() {
        let mut forward = Forward::default();
        let step = |lines: u32, chars: u32, event: &PlatformInput, forward: &mut Forward| forward.step(event, CARD, &move || Wheel { lines, chars }).expect("a scroll").messages;
        assert_eq!(step(6, 3, &by_lines(0.0, 6.0, no_keys()), &mut forward), [message(522, 0, 120, 75, 50)], "a notch is 6 lines where the setting is 6");
        assert_eq!(step(1, 3, &by_lines(0.0, 1.0, no_keys()), &mut forward), [message(522, 0, 120, 75, 50)], "and 1 line where it is 1");
        assert_eq!(step(0, 3, &by_lines(0.0, 0.0, no_keys()), &mut forward), [], "a setting of no lines scrolls nothing in the window and nothing is sent");
        assert_eq!(step(0, 3, &by_lines(0.0, 3.0, no_keys()), &mut forward), [], "and nothing is sent for lines that no setting made");
        assert_eq!(step(u32::MAX, 3, &by_lines(0.0, u32::MAX as f32, no_keys()), &mut forward), [message(522, 0, 120, 75, 50)], "a page at a time is a notch, and the page does what the setting says");
    }

    #[test]
    fn a_wheel_turned_a_great_deal_is_the_largest_that_a_wheel_message_carries_and_not_a_wrapped_number() {
        let mut forward = Forward::default();
        assert_eq!(sent(&mut forward, &by_lines(0.0, 3000.0, no_keys()))[0].data, 32767);
        assert_eq!(sent(&mut forward, &by_lines(0.0, -3000.0, no_keys()))[0].data, (-32768_i32) as u32);
    }

    #[test]
    fn the_horizontal_wheel_is_positive_to_the_right_and_gpuis_sign_is_turned_back() {
        let mut forward = Forward::default();
        // GPUI Windows turns the horizontal wheel's sign over (a positive number is a scroll to the left): a tilt to the right is -3 chars, and the page takes +120 for it.
        assert_eq!(sent(&mut forward, &by_lines(-3.0, 0.0, no_keys())), [message(526, 0, 120, 75, 50)]);
        assert_eq!(sent(&mut forward, &by_lines(3.0, 0.0, no_keys())), [message(526, 0, (-120_i32) as u32, 75, 50)]);
        let chars_six = |event: &PlatformInput, forward: &mut Forward| forward.step(event, CARD, &|| Wheel { lines: 3, chars: 6 }).expect("a scroll").messages;
        assert_eq!(chars_six(&by_lines(-6.0, 0.0, no_keys()), &mut forward), [message(526, 0, 120, 75, 50)], "a notch is as many characters as the setting says");
    }

    #[test]
    fn a_wheel_turned_with_shift_down_is_the_vertical_wheel_with_shift_in_its_keys() {
        let mut forward = Forward::default();
        // GPUI Windows turns it into a sideways scroll by the characters with the sign of the vertical wheel (+3 for a notch forward): the page is sent what was turned, and takes it sideways itself.
        assert_eq!(sent(&mut forward, &by_lines(3.0, 0.0, shift())), [message(522, 0x4, 120, 75, 50)]);
        assert_eq!(sent(&mut forward, &by_lines(-3.0, 0.0, shift())), [message(522, 0x4, (-120_i32) as u32, 75, 50)]);
        // With no Shift the same sideways scroll is the horizontal wheel, with its sign turned back.
        assert_eq!(sent(&mut forward, &by_lines(3.0, 0.0, no_keys())), [message(526, 0, (-120_i32) as u32, 75, 50)]);
    }

    #[test]
    fn a_wheel_is_sent_at_the_point_that_it_was_turned_at_and_with_the_buttons_that_are_down() {
        let mut forward = Forward::default();
        sent(&mut forward, &press(MouseButton::Left, 1, no_keys()));
        assert_eq!(sent(&mut forward, &by_lines(0.0, 3.0, no_keys())), [message(522, 0x1, 120, 75, 50)]);
    }

    #[test]
    fn a_touchpad_that_scrolls_by_points_is_sent_the_wheel_units_that_scroll_the_page_as_many_points() {
        let mut forward = Forward::default();
        // At 3 lines a notch the page scrolls 100 points for 120 units: 10 points are 12 units, forward (down on the screen, content following the fingers) is positive.
        assert_eq!(sent(&mut forward, &by_points(0.0, 10.0, TouchPhase::Started)), [message(522, 0, 12, 75, 50)]);
        assert_eq!(sent(&mut forward, &by_points(0.0, -10.0, TouchPhase::Moved)), [message(522, 0, (-12_i32) as u32, 75, 50)]);
        assert_eq!(sent(&mut forward, &by_points(-25.0, 0.0, TouchPhase::Moved)), [message(526, 0, 30, 75, 50)], "to the left of the screen is to the right of the page: positive");
    }

    #[test]
    fn what_a_touchpad_says_that_is_less_than_a_step_of_the_wheel_is_kept_for_the_next_and_not_lost() {
        let mut forward = Forward::default();
        let mut total = 0_i32;
        for _ in 0..100 {
            // 0.4 points is 0.48 of a unit: no step is made of one, and a hundred of them are 48 units (the sums are in 32 bits, so what was sent and what is kept are 48 to a few millionths).
            for sent in sent(&mut forward, &by_points(0.0, 0.4, TouchPhase::Moved)) {
                total += sent.data as i32;
            }
        }
        assert!(total >= 47, "{total} units were sent of 48");
        assert!((total as f32 + forward.rest.1 - 48.0).abs() < 0.001, "what was sent ({total}) and what is kept ({}) are the 48 that were turned", forward.rest.1);
        assert!((0.0..1.0).contains(&forward.rest.1), "less than a step is kept");
    }

    #[test]
    fn what_is_left_over_of_a_touchpad_is_dropped_when_the_gesture_ends_and_the_end_sends_nothing() {
        let mut forward = Forward::default();
        assert_eq!(sent(&mut forward, &by_points(0.0, 0.5, TouchPhase::Started)), [], "half a point is not a unit");
        assert_eq!(sent(&mut forward, &by_points(0.0, 0.0, TouchPhase::Ended)), [], "the end of a gesture is no scroll");
        assert_eq!(forward.rest, (0.0, 0.0));
        assert_eq!(sent(&mut forward, &by_points(0.0, 0.5, TouchPhase::Started)), [], "and the next gesture begins with nothing owed");
    }

    #[test]
    fn a_page_that_is_let_go_of_is_released_and_told_that_the_pointer_has_left_it() {
        let mut forward = Forward::default();
        sent(&mut forward, &press(MouseButton::Left, 1, no_keys()));
        sent(&mut forward, &press(MouseButton::Right, 1, no_keys()));
        assert_eq!(forward.reset(), [message(514, 0x2, 0, 75, 50), message(517, 0, 0, 75, 50), message(675, 0, 0, 0, 0)], "the buttons in order, at the last point, with what is still down among the keys; then the leave");
        assert_eq!(forward.reset(), [], "and nothing is owed after that");
        // A pointer that was never over the page is not told that it left.
        assert_eq!(Forward::default().reset(), []);
    }

    #[test]
    fn the_pointer_that_leaves_the_window_is_the_leave_message_once_and_only_where_it_was_over_the_page() {
        let mut forward = Forward::default();
        assert_eq!(forward.leave_window(), [], "the pointer was never over the page");
        sent(&mut forward, &moved_to(125, 100, None, no_keys()));
        assert_eq!(forward.leave_window(), [message(675, 0, 0, 0, 0)]);
        assert_eq!(forward.leave_window(), [], "told once");
        let again = forward.step(&moved_to(125, 100, None, no_keys()), CARD, &settings).expect("a move");
        assert!(again.over, "and the page is entered again by the next move");
    }

    #[test]
    fn a_drag_that_goes_on_beyond_the_window_is_not_left_until_the_button_is_let_go_of() {
        let mut forward = Forward::default();
        sent(&mut forward, &press(MouseButton::Left, 1, no_keys()));
        assert_eq!(forward.leave_window(), [], "a button is down: the drag goes on");
        sent(&mut forward, &release(MouseButton::Left));
        assert_eq!(forward.leave_window(), [message(675, 0, 0, 0, 0)], "the button is let go of, and the pointer is not in the window");
    }

    // ---- the mouse of the window ----

    /// A page that writes what it is sent, with whether the window had heard of a press when each message came (it reads the window's events, which takes them: `drains`), refuses where it is told to, and asks for
    /// the cursor that it is told to.
    struct Probe {
        name: &'static str,
        log: Rc<RefCell<Vec<String>>>,
        events: Arc<Events>,
        refuses: Cell<bool>,
        drains: Cell<bool>,
        cursor: Cell<u32>,
    }

    impl Pointed for Probe {
        fn mouse(&self, message: Message) -> Result<(), String> {
            let heard: Vec<Event> = if self.drains.get() { self.events.take() } else { Vec::new() };
            let pressed = heard.contains(&Event::Pressed);
            self.log.borrow_mut().push(format!("{} {} {:#x} {} {},{}{}", self.name, message.kind, message.keys, message.data, message.at.0, message.at.1, if pressed { " (the window had heard of a press)" } else { "" }));
            if self.refuses.get() { Err("the web view is closing".to_string()) } else { Ok(()) }
        }

        fn cursor(&self) -> u32 {
            self.cursor.get()
        }
    }

    struct Setup {
        mouse: Rc<Mouse>,
        events: Arc<Events>,
        log: Rc<RefCell<Vec<String>>>,
    }

    fn setup() -> Setup {
        let (events, _woken) = stand_in::listening();
        Setup { mouse: Mouse::new(events.clone()), events, log: Rc::default() }
    }

    impl Setup {
        fn page(&self, name: &'static str) -> Rc<Probe> {
            Rc::new(Probe { name, log: self.log.clone(), events: self.events.clone(), refuses: Cell::new(false), drains: Cell::new(true), cursor: Cell::new(0) })
        }

        fn aim(&self, page: &Rc<Probe>, card: Card) {
            self.mouse.aim(Some((page.clone() as Rc<dyn Pointed>, card)));
        }

        fn input(&self, event: &PlatformInput) -> DispatchEventResult {
            self.mouse.input(event, &settings)
        }

        fn log(&self) -> Vec<String> {
            self.log.borrow_mut().drain(..).collect()
        }
    }

    #[test]
    fn an_event_goes_to_the_page_in_front_and_is_consumed() {
        let setup = setup();
        let page = setup.page("a");
        setup.aim(&page, CARD);
        assert_eq!(setup.input(&moved_to(125, 100, None, no_keys())), consumed());
        assert_eq!(setup.log(), ["a 512 0x0 0 75,50"]);
        assert_eq!(setup.input(&by_lines(0.0, 3.0, no_keys())), consumed());
        assert_eq!(setup.log(), ["a 522 0x0 120 75,50"]);
    }

    #[test]
    fn with_no_page_in_front_the_window_keeps_the_event_and_the_page_hears_nothing() {
        let setup = setup();
        assert_eq!(setup.input(&press(MouseButton::Left, 1, no_keys())), unhandled());
        assert!(setup.events.take().is_empty(), "no press is told to the window");
        let page = setup.page("a");
        setup.aim(&page, CARD);
        setup.mouse.aim(None);
        assert_eq!(setup.input(&moved_to(125, 100, None, no_keys())), unhandled());
        assert_eq!(setup.log(), Vec::<String>::new());
    }

    #[test]
    fn a_window_that_has_not_the_pointer_tells_the_page_in_front_that_the_pointer_left_and_one_that_has_it_tells_nothing() {
        let setup = setup();
        setup.mouse.window_hovered(false);
        assert_eq!(setup.log(), Vec::<String>::new(), "no page in front: nobody to tell");
        let page = setup.page("a");
        setup.aim(&page, CARD);
        setup.mouse.window_hovered(false);
        assert_eq!(setup.log(), Vec::<String>::new(), "the pointer was never over the page");
        setup.input(&moved_to(125, 100, None, no_keys()));
        setup.log();
        setup.mouse.window_hovered(true);
        assert_eq!(setup.log(), Vec::<String>::new(), "the window has the pointer");
        setup.mouse.window_hovered(false);
        assert_eq!(setup.log(), ["a 675 0x0 0 0,0"]);
        setup.mouse.window_hovered(false);
        assert_eq!(setup.log(), Vec::<String>::new(), "told once");
    }

    #[test]
    fn an_event_that_the_page_has_no_use_for_is_left_to_the_window() {
        let setup = setup();
        let page = setup.page("a");
        setup.aim(&page, CARD);
        assert_eq!(setup.input(&PlatformInput::Pinch(gpui_kit::PinchEvent::default())), unhandled());
        assert_eq!(setup.log(), Vec::<String>::new());
    }

    #[test]
    fn a_press_is_told_to_the_window_before_the_page_hears_it() {
        let setup = setup();
        let page = setup.page("a");
        setup.aim(&page, CARD);
        setup.input(&moved_to(125, 100, None, no_keys()));
        setup.input(&press(MouseButton::Right, 1, no_keys()));
        setup.input(&release(MouseButton::Right));
        assert_eq!(setup.log(), ["a 512 0x0 0 75,50", "a 516 0x2 0 75,50 (the window had heard of a press)", "a 517 0x0 0 75,50"], "the page that is sent the press finds the window told already, and not the move or the release");
    }

    #[test]
    fn only_a_press_is_told_to_the_window_one_event_for_each() {
        let setup = setup();
        let page = setup.page("a");
        page.drains.set(false);
        setup.aim(&page, CARD);
        setup.input(&moved_to(125, 100, None, no_keys()));
        setup.input(&by_lines(0.0, 3.0, no_keys()));
        setup.input(&exited());
        assert_eq!(only_presses(&setup.events), [], "a move, a wheel and a leave are no press");
        setup.input(&press(MouseButton::Left, 1, no_keys()));
        setup.input(&release(MouseButton::Left));
        setup.input(&press(MouseButton::Left, 2, no_keys()));
        setup.input(&press(MouseButton::Right, 1, no_keys()));
        assert_eq!(only_presses(&setup.events), [Event::Pressed, Event::Pressed, Event::Pressed], "one for each press, and none for the release");
        setup.input(&release(MouseButton::Right));
        setup.input(&release(MouseButton::Left));
        assert_eq!(only_presses(&setup.events), [], "a release is no press");
    }

    /// What the window heard of presses, in order, and nothing else of what it heard (it takes all of it).
    fn only_presses(events: &Events) -> Vec<Event> {
        events.take().into_iter().filter(|event| *event == Event::Pressed).collect()
    }

    #[test]
    fn the_card_that_moves_or_changes_scale_is_followed_by_the_next_event() {
        let setup = setup();
        let page = setup.page("a");
        setup.aim(&page, CARD);
        setup.input(&moved_to(125, 100, None, no_keys()));
        setup.aim(&page, Card { left: 100, top: 80, width: 400, height: 300, scale: 1.25 });
        setup.input(&moved_to(125, 100, None, no_keys()));
        assert_eq!(setup.log(), ["a 512 0x0 0 75,50", "a 512 0x0 0 25,20"]);
    }

    #[test]
    fn another_page_in_front_lets_go_of_the_old_one_and_the_next_event_is_the_new_ones() {
        let setup = setup();
        let (a, b) = (setup.page("a"), setup.page("b"));
        setup.aim(&a, CARD);
        setup.input(&press(MouseButton::Left, 1, no_keys()));
        setup.log();
        setup.aim(&b, CARD);
        assert_eq!(setup.log(), ["a 514 0x0 0 75,50", "a 675 0x0 0 0,0"], "the old page is released and left");
        // The window's composition still has the press, and says its release: the page was not told of the press, so it is not told of the release.
        assert_eq!(setup.input(&release(MouseButton::Left)), consumed());
        assert_eq!(setup.log(), Vec::<String>::new());
        setup.input(&moved_to(125, 100, None, no_keys()));
        assert_eq!(setup.log(), ["b 512 0x0 0 75,50"]);
    }

    #[test]
    fn the_same_page_asked_again_is_not_let_go_of_and_no_page_in_front_lets_go_of_the_one_that_was() {
        let setup = setup();
        let a = setup.page("a");
        setup.aim(&a, CARD);
        setup.input(&press(MouseButton::Left, 1, no_keys()));
        setup.log();
        setup.aim(&a, CARD);
        assert_eq!(setup.log(), Vec::<String>::new(), "a frame that places the same page again lets go of nothing");
        setup.mouse.aim(None);
        assert_eq!(setup.log(), ["a 514 0x0 0 75,50", "a 675 0x0 0 0,0"]);
        setup.mouse.aim(None);
        assert_eq!(setup.log(), Vec::<String>::new());
    }

    #[test]
    fn a_page_that_refuses_is_asked_for_each_message_and_the_window_still_takes_the_event() {
        let setup = setup();
        let page = setup.page("a");
        page.refuses.set(true);
        page.drains.set(false);
        setup.aim(&page, CARD);
        assert_eq!(setup.input(&moved_to(125, 100, None, no_keys())), consumed());
        assert_eq!(setup.input(&press(MouseButton::Left, 1, no_keys())), consumed());
        assert_eq!(setup.log().len(), 2, "each message is sent, and what is refused is no reason to send fewer");
        assert_eq!(only_presses(&setup.events), [Event::Pressed]);
    }

    #[test]
    fn the_window_keeps_its_own_cursor_where_no_page_is_in_front_or_the_pointer_is_not_over_the_page() {
        let setup = setup();
        assert_eq!(setup.mouse.cursor(), None, "no page in front");
        let page = setup.page("a");
        page.cursor.set(32649);
        setup.aim(&page, CARD);
        assert_eq!(setup.mouse.cursor(), None, "the pointer was never over the page, whatever the page asks for");
        setup.input(&moved_to(125, 100, None, no_keys()));
        assert_eq!(setup.mouse.cursor(), Some(CursorStyle::PointingHand), "over the page: the page's");
        setup.input(&exited());
        assert_eq!(setup.mouse.cursor(), None, "the pointer left the page: the window's own cursor again");
        setup.input(&press(MouseButton::Left, 1, no_keys()));
        assert_eq!(setup.mouse.cursor(), Some(CursorStyle::PointingHand), "a press is the pointer on the page too");
        setup.mouse.aim(None);
        assert_eq!(setup.mouse.cursor(), None, "no page in front again");
    }

    #[test]
    fn the_cursor_is_the_style_for_what_the_page_asks_for_now_and_it_is_asked_each_time() {
        let setup = setup();
        let page = setup.page("a");
        setup.aim(&page, CARD);
        setup.input(&moved_to(125, 100, None, no_keys()));
        assert_eq!(setup.mouse.cursor(), Some(CursorStyle::Arrow), "a page that has said nothing asks for the arrow");
        for (number, style) in [(32513, CursorStyle::IBeam), (32649, CursorStyle::PointingHand), (32644, CursorStyle::ResizeLeftRight), (32514, CursorStyle::Arrow), (0, CursorStyle::Arrow), (32512, CursorStyle::Arrow)] {
            page.cursor.set(number);
            assert_eq!(setup.mouse.cursor(), Some(style), "the page says {number}");
        }
    }

    #[test]
    fn the_window_is_told_to_draw_again_when_the_pointer_comes_to_the_page_or_leaves_it_and_for_nothing_else() {
        let setup = setup();
        let page = setup.page("a");
        page.drains.set(false);
        setup.aim(&page, CARD);
        setup.input(&moved_to(125, 100, None, no_keys()));
        assert_eq!(setup.events.take(), [Event::Cursor], "the pointer came to the page");
        setup.input(&moved_to(130, 100, None, no_keys()));
        setup.input(&by_lines(0.0, 3.0, no_keys()));
        setup.input(&release(MouseButton::Left));
        assert_eq!(setup.events.take(), [], "it is over the page still");
        setup.input(&exited());
        assert_eq!(setup.events.take(), [Event::Cursor], "the pointer left the page");
        setup.input(&exited());
        assert_eq!(setup.events.take(), [], "it had left already");
        setup.input(&press(MouseButton::Left, 1, no_keys()));
        assert_eq!(setup.events.take(), [Event::Pressed, Event::Cursor], "a press brings the pointer to the page too, and is a press");
    }

    #[test]
    fn the_window_is_told_to_draw_again_when_the_window_loses_the_pointer_or_the_page_goes_while_the_pointer_was_over_it() {
        let setup = setup();
        let (a, b) = (setup.page("a"), setup.page("b"));
        a.drains.set(false);
        setup.aim(&a, CARD);
        setup.mouse.window_hovered(false);
        assert_eq!(setup.events.take(), [], "the pointer was never over the page");
        setup.input(&moved_to(125, 100, None, no_keys()));
        setup.events.take();
        setup.mouse.window_hovered(false);
        assert_eq!(setup.events.take(), [Event::Cursor], "the window lost the pointer");
        setup.mouse.window_hovered(false);
        assert_eq!(setup.events.take(), [], "once");
        setup.input(&moved_to(125, 100, None, no_keys()));
        setup.events.take();
        setup.aim(&b, CARD);
        assert_eq!(setup.events.take(), [Event::Cursor], "another page is in front: the pointer is not over a page now");
        setup.mouse.aim(None);
        assert_eq!(setup.events.take(), [], "and nothing more to say when it was over none");
    }

    #[test]
    fn the_mouse_forwards_what_a_page_is_sent_while_it_is_re_entered_by_the_page() {
        // A page that answers a message by sending the mouse another event finds the mouse free to take it.
        struct Again(Rc<Mouse>, Cell<u32>);
        impl Pointed for Again {
            fn mouse(&self, _message: Message) -> Result<(), String> {
                if self.1.replace(self.1.get() + 1) == 0 {
                    self.0.input(&moved_to(130, 100, None, no_keys()), &settings);
                }
                Ok(())
            }

            fn cursor(&self) -> u32 {
                0
            }
        }
        let (events, _woken) = stand_in::listening();
        let mouse = Mouse::new(events);
        let again = Rc::new(Again(mouse.clone(), Cell::new(0)));
        mouse.aim(Some((again.clone() as Rc<dyn Pointed>, CARD)));
        mouse.input(&moved_to(125, 100, None, no_keys()), &settings);
        assert_eq!(again.1.get(), 2);
    }

    #[test]
    fn the_card_holds_its_corner_and_its_pixels_up_to_the_far_edge_and_says_the_pages_own_pixel_of_a_pixel_of_the_window() {
        assert!(CARD.holds((50, 50)), "the corner is in the card");
        assert!(CARD.holds((749, 549)), "and so is the last pixel of a card of 700 by 500 at 50, 50");
        for outside in [(49, 50), (50, 49), (750, 50), (50, 550), (750, 550), (-5, -5), (i32::MAX, i32::MAX), (i32::MIN, i32::MIN)] {
            assert!(!CARD.holds(outside), "{outside:?} is past the card");
        }
        assert!(!Card { left: i32::MAX - 1, top: 0, width: 10, height: 10, scale: 1.0 }.holds((i32::MAX, 5)), "a card that would reach past the largest pixel does not wrap");
        assert_eq!(CARD.local((300, 235)), (250, 185), "the card's corner is the page's (0, 0)");
        assert_eq!(CARD.local((50, 50)), (0, 0));
        assert_eq!(CARD.local((10, 10)), (-40, -40), "a point that is not in the card is said from the corner all the same");
        assert_eq!(CARD.local((300, 235)), CARD.at(points(300, 235, 1.25)), "the same pixel as the page's own pixel that an event at that pixel is sent as");
    }

    #[test]
    fn the_page_in_front_and_its_card_are_what_the_last_frame_told_and_none_after_a_frame_with_none() {
        let setup = setup();
        assert!(setup.mouse.aimed().is_none(), "no frame has told yet");
        let page = setup.page("a");
        setup.aim(&page, CARD);
        let (aimed, card) = setup.mouse.aimed().expect("the page in front");
        assert_eq!(card, CARD);
        assert!(same_page(&aimed, &(page.clone() as Rc<dyn Pointed>)));
        setup.mouse.aim(None);
        assert!(setup.mouse.aimed().is_none(), "a frame with no card");
    }

    #[test]
    fn a_page_that_takes_no_drags_refuses_them_in_words() {
        let setup = setup();
        let page = setup.page("a");
        let (data, _) = stand_in::data_object();
        let why = page.drag(Drag::Enter { data: &data, keys: 0, at: (1, 1), effect: 1 }).expect_err("a stand-in of the mouse takes no drags");
        assert_eq!(why, "this page takes no drags");
    }
}
