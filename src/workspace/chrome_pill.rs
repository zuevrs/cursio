//! The window's side of the top buttons that show only under the pointer while the tab list is away (`chrome_when_list_away = "hover"`, design40, the owner's A759: Rex
//! draws its chrome only while the pointer is over it). `crate::sidebar::reveal` is the one rule that says whether the pill is up; this feeds it the pointer, the clock and what
//! the window knows, draws the pill over the panes, and does what its answer asks.
//!
//! With the key on, the tabs in a list that is put away and a window that is wide enough (`reveal::NARROW`) and not in full screen, the one row (`one_row.rs`) draws no button
//! at its corner: the window's own buttons, the way back for the list and Sessions are not drawn and take no press, so the place where they stood is empty. The head of the
//! first card keeps that place clear all the same (`head_padding`: its mark and its name begin `HEAD_CLEARANCE` right of the pill's right edge, fix390, A786), so that the pill, when
//! it comes, lies over nothing but the empty place and nothing in the head moves. They come as a pill over the top left corner, the window's own buttons in a capsule and the other two
//! in another, while the pointer is in the strip at the corner; it stays while the pointer is there or a menu of the corner is open, and goes `reveal::WAIT` after the pointer has
//! left. The cards do not move for it: nothing is laid out again when it comes. The keys and the commands that bring the list back work as they did.
//!
//! The window's own buttons are the system's views (GPUI moves them and does not hide them): `macos::set_lights_alpha` makes them as clear as the pill is, and hides them when it is
//! away, so that they take no press either. A window that is not a Mac's has none, and its pill is the one capsule.
//!
//! A window of Windows does the same at the other corner, with the same rule (his A979b of 2026-11-17: «светофор с другой стороны и его бы тоже как-то прятать»): the three buttons of its
//! caption (minimize, maximize, close) are drawn by the app (`caption.rs`), so there are none to hide at rest and they come as ONE pill at the top RIGHT corner (`caption::pill`), while the
//! pointer is there. The key means those three buttons there, whatever the tabs are (a list at the side or the strip along the top: the head's own buttons stand at the right edge in
//! either), and the window that keeps them drawn is the one the key says `always` for, one under `reveal::NARROW`, one that is maximized, and one in full screen, which has none. At rest the
//! bar and the heads keep no room for them, so the head's own buttons stand at the edge; while the pill is shown they keep clear of it (`caption::room`: the pill's room, which the window
//! says to the shell in each frame, `caption::pill::tell`). The strip that brings the pill is the free band along the top edge above the head's buttons (they are where the pointer
//! goes for them, and must not give way when it only comes near); the strip that holds it is the pill and a margin round it. The pointer is measured from the right corner.
//!
//! The ears are one layer of the frame that paints nothing and hears the pointer in the capture phase, as the drawer's do (`sidebar_hide.rs`): no pane and no card that occludes
//! can hide the pointer from it, and it stops nothing. With the key off there is no layer at all.

use super::*;
use crate::config::ChromeWhenListAway;
use crate::design::{self, Surface};
use crate::sidebar::reveal::{self, Glide, Moment, Pill, Shape, Zone};
use gpui_kit::{AnyElement, MouseExitEvent, Pixels, Point};

/// How far clear of the pill's right edge the mark and the name of the first head begin (fix390, A786): the room that is left between the capsules and the words.
pub(super) const HEAD_CLEARANCE: f32 = 8.0;

/// How far from the left edge of its head the first mark or control of the first card stands while the pill can come: clear of the pill's right edge (`pill_right`, design points
/// from the window's left edge) by `HEAD_CLEARANCE`, less the `margin` that the card has at the left and the border `edge` (real points, so it is `edge / scale` of them) that the head
/// stands inside, and never less than the head's own padding `own`. It is the same at rest and with the pill up, so nothing in the head moves when the pill comes.
pub(super) fn head_padding(pill_right: f32, scale: f32, own: f32, margin: f32, edge: f32) -> f32 {
    (pill_right + HEAD_CLEARANCE - margin - edge / scale).max(own)
}

/// What the last pointer event or frame knew of the window that the timer and the next frame need again.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct View {
    /// The window is in front.
    active: bool,
    /// How wide the window is, in design points: a Windows window measures the pointer from its right corner.
    width: f32,
}

/// What one frame decided about the pill, for what draws it: how far in it is, and whether the rule has it up (it takes the presses of its place then).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    pub reveal: f32,
    pub up: bool,
}

/// What the window keeps of the pill between frames.
pub(super) struct Chrome {
    /// The rule's state: whether it is up, where the pointer is.
    pill: Pill,
    view: View,
    /// A button was down at the last event of the pointer.
    pressed: bool,
    /// The timer that ends the wait; none while no clock runs.
    timer: Option<Task<()>>,
    /// Whether the last frame drew the window with its buttons away at rest.
    applies: bool,
    /// Whether the last frame drew the pill as up.
    was_up: bool,
    glide: Option<Glide>,
    /// How far in the pill was in the last frame, 0 to 1: 1 while the buttons are not hidden.
    shown: f32,
    /// How clear the window's own buttons were last asked to be: 1 where they were never asked, which is how a window begins.
    lights: f32,
}

impl super::sidebar::SidebarState {
    /// Writes down how clear the window's own buttons are asked to be; false when that is what they already were. A button that is shown again (or is part way in) is laid out by
    /// the system afresh and stands at the system's own place, high in the pill's capsule, so the place the window last gave them is no longer known: the same frame's
    /// `put_the_lights` gives it again (A862).
    pub(super) fn note_lights(&mut self, alpha: f32) -> bool {
        if self.chrome.lights == alpha {
            return false;
        }
        self.chrome.lights = alpha;
        if alpha > 0.0 {
            self.one_row.forget_the_lights();
        }
        true
    }
}

impl Chrome {
    pub(super) fn new() -> Self {
        Chrome { pill: Pill::default(), view: View::default(), pressed: false, timer: None, applies: false, was_up: false, glide: None, shown: 1.0, lights: 1.0 }
    }

    /// Whether the last frame was drawn with the window's top buttons away at rest.
    pub(super) fn applies(&self) -> bool {
        self.applies
    }

    /// Whether the rule has the pill up.
    #[cfg(test)]
    pub(super) fn is_up(&self) -> bool {
        self.pill.is_up()
    }

    /// How far in the pill was in the last frame (1 where the buttons are not hidden).
    #[cfg(test)]
    pub(super) fn shown(&self) -> f32 {
        self.shown
    }

    /// How clear the window's own buttons were last asked to be.
    #[cfg(test)]
    pub(super) fn lights(&self) -> f32 {
        self.lights
    }

    /// Whether a frame has been asked at the end of the pill's wait (the timer is set).
    #[cfg(test)]
    pub(super) fn waits(&self) -> bool {
        self.timer.is_some()
    }

    /// Everything that belongs to a pill that is not drawn: the rule's state, the glide and the clock. Where the pointer is stays known.
    fn let_go(&mut self) {
        self.pill.forget();
        self.timer = None;
        self.was_up = false;
        self.glide = None;
        self.shown = 1.0;
        self.applies = false;
    }
}

/// What the window says of itself to the ear. Whether it is in front is what `notify::window_active` says, which a script's `active yes` can turn on: a window of an
/// offscreen run is never in front by itself.
fn view_of(window: &Window) -> View {
    View { active: crate::notify::window_active(window), width: f32::from(crate::scale::viewport(window).width) }
}

/// Whether a window hides its top buttons at rest and brings them as a pill: the key says `hover`, the window is `window_width` design points wide (not under `reveal::NARROW`) and not in full
/// screen, and then a Mac's is the window in one row (`one_row`: the list put away), while a Windows window (`windows`) hides its three buttons whatever the tabs are, unless it is maximized (a
/// maximized window keeps them in the corner, where the system's own are).
pub(super) fn hides_at_rest(key: ChromeWhenListAway, windows: bool, window_width: f32, fullscreen: bool, maximized: bool, one_row: bool) -> bool {
    if key != ChromeWhenListAway::Hover || fullscreen || window_width < reveal::NARROW {
        return false;
    }
    if windows { !maximized } else { one_row }
}

/// Where the pointer is for the rule, in design points from the corner that the pill is at: the window's top left one on a Mac, its top right one on Windows.
fn chrome_place(at: Point<Pixels>, view: View) -> (f32, f32) {
    let (x, y) = (crate::scale::design(f32::from(at.x)), crate::scale::design(f32::from(at.y)));
    if crate::caption::windows_window() { (view.width - x, y) } else { (x, y) }
}

impl Workspace {
    /// Whether the window draws its top buttons only under the pointer now: the key says so, in a window that is wide enough and not in full screen. A Mac's is the window with the list put away
    /// (one row); a Windows window hides its three buttons whatever the tabs are, unless it is maximized. Everything else, a window under `reveal::NARROW` points, the window in full screen,
    /// a maximized window of Windows and (on a Mac) every window with the list shown, keeps them drawn as they always were.
    pub(super) fn chrome_hovers(&self, window_width: f32, fullscreen: bool, maximized: bool) -> bool {
        hides_at_rest(self.config.chrome_when_list_away(), crate::caption::windows_window(), window_width, fullscreen, maximized, self.one_row(window_width))
    }

    /// Whether the window listens for the pointer in the strip: the key says hover and, on a Mac, the tabs are in a list, in a window that has a one row at all. It listens before the
    /// list is put away too, so that a list put away with the pointer in the strip has the pill up from its first frame, as it was in the strip. A Windows window listens whenever the key says hover.
    fn chrome_listens(&self) -> bool {
        let windows = crate::caption::windows_window();
        self.config.chrome_when_list_away() == ChromeWhenListAway::Hover && (windows || (self.vertical() && super::one_row::one_row_allowed(false)))
    }

    /// How many buttons the pill's second capsule holds: the way back for the list, and the new tab's plus unless the person hid it (`pill_buttons`).
    pub(super) fn pill_button_count(&self) -> usize {
        1 + usize::from(!self.config.bar_buttons().has("new-tab"))
    }

    /// Where the capsules stand, at the interface scale there is now. The capsule of the window's own buttons is as wide as the size the system draws them (`lights_fit`), so that they
    /// stand in the middle of it: what a window that has not read that size yet (the first frame, before `chrome_frame`) says is the usual one.
    pub(super) fn chrome_shape(&self) -> Shape {
        let lights = cfg!(target_os = "macos").then(|| self.sidebar.one_row.lights_size().capsule());
        reveal::shape(crate::scale::factor(), self.pill_button_count(), lights)
    }

    /// The strip that brings the pill: the row of the window's buttons, as far to the right as the pill goes and a margin, and down to the foot of the capsules if they stand lower than
    /// the row, so that a pointer on the lowest edge of a capsule is still in the strip that holds it.
    pub(super) fn chrome_zone(&self) -> Zone {
        if crate::caption::windows_window() {
            return self.caption_zone(self.sidebar.chrome.pill.is_up());
        }
        let foot = self.chrome_middle() + reveal::CAPSULE / 2.0;
        Zone::of(self.chrome_shape().right, bar_row().max(foot))
    }

    /// The strip of a Windows window, measured from its top right corner (`chrome_place`): while the pill is away, the free band along the top edge above the buttons of the row, so that the
    /// head's own buttons, which stand at the right edge at rest, are not covered when the pointer only comes near them; while it is up, the pill and a margin round it, down to its foot
    /// and at least the row, so that a pointer on any edge of the capsule is still in the strip that holds it.
    pub(super) fn caption_zone(&self, up: bool) -> Zone {
        let middle = self.chrome_middle();
        if up {
            Zone::of(crate::caption::pill::ROOM, bar_row().max(middle + reveal::CAPSULE / 2.0))
        } else {
            Zone::of(crate::caption::pill::ROOM, middle - design::rhythm::CONTROL / 2.0)
        }
    }

    /// How far from the window's top edge the middle of the row is that the pill stands in: the middle of the head of the first card, where the window's buttons are put (a Mac's); on Windows
    /// the middle of the row that the head's own buttons stand in, which is the heads' where the bar's buttons stand over them and the bar's own everywhere else (`note_one_row`).
    pub(super) fn chrome_middle(&self) -> f32 {
        if crate::caption::windows_window() {
            return if self.bar_over_the_heads() { super::one_surface::head_middle() } else { bar_row() / 2.0 };
        }
        let sessions = self.sidebar.one_row.frame.borrow().as_ref().is_some_and(|row| row.sessions);
        design::GLASS_GUTTER + if sessions { HEADER_HEIGHT } else { design::pane_head().height } / 2.0
    }

    /// Whether something belongs to the pill, so that it stays: the menu of one line that a right press on one of its buttons opens (`Hide this button`).
    fn chrome_is_held(&self) -> bool {
        self.sidebar.menu.is_some()
    }

    /// The question of the rule, with what the window knows now.
    fn chrome_moment(&self, cx: &gpui_kit::App) -> Moment {
        let chrome = &self.sidebar.chrome;
        Moment {
            zone: self.chrome_zone(),
            // The strip is the window's own row, the head of the first card: no program has the mouse there.
            free: chrome.view.active && !cx.has_active_drag(),
            pressed: chrome.pressed,
            held: self.chrome_is_held(),
            covered: self.covers_the_window(),
        }
    }

    // ---- the ears ----------------------------------------------------------------------------------------------------------------------------

    /// The ear of the pill for the frame that is drawn: a layer that paints nothing and puts up three listeners in the capture phase (the pointer moves, a button goes down, the
    /// pointer leaves the window), and none at all where there is nothing to hear.
    pub(super) fn chrome_ears(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.chrome_listens() {
            return None;
        }
        let this = cx.weak_entity();
        Some(
            canvas(
                |_, _, _| {},
                move |_, (), window, _| {
                    let moved = this.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase.capture() {
                            let (at, pressed, view) = (event.position, event.pressed_button.is_some(), view_of(window));
                            let _ = moved.update(cx, |workspace, cx| workspace.hear_chrome_pointer(Some(at), pressed, view, cx));
                        }
                    });
                    let pressed = this.clone();
                    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                        if phase.capture() {
                            let (at, view) = (event.position, view_of(window));
                            let _ = pressed.update(cx, |workspace, cx| workspace.hear_chrome_press(at, view, cx));
                        }
                    });
                    let left = this.clone();
                    window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                        if phase.capture() {
                            let view = view_of(window);
                            let _ = left.update(cx, |workspace, cx| workspace.hear_chrome_pointer(None, false, view, cx));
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

    /// The pointer moved, or left the window (`None`).
    fn hear_chrome_pointer(&mut self, at: Option<Point<Pixels>>, pressed: bool, view: View, cx: &mut Context<Self>) {
        let place = at.map(|at| chrome_place(at, view));
        let chrome = &mut self.sidebar.chrome;
        chrome.view = view;
        chrome.pressed = pressed;
        chrome.pill.point(place);
        self.settle_the_pill(cx);
    }

    /// A button went down: a press anywhere but in the strip puts the pill away at once. The press goes on to what is under it.
    fn hear_chrome_press(&mut self, at: Point<Pixels>, view: View, cx: &mut Context<Self>) {
        let chrome = &mut self.sidebar.chrome;
        chrome.view = view;
        chrome.pill.point(Some(chrome_place(at, view)));
        if !self.sidebar.chrome.applies {
            return;
        }
        let moment = self.chrome_moment(cx);
        let was = self.sidebar.chrome.pill.is_up();
        self.sidebar.chrome.pill.press(&moment);
        if was != self.sidebar.chrome.pill.is_up() {
            cx.notify();
        }
        self.arm_the_pill_timer(cx);
    }

    /// The rule asked again, after a pointer event or when the timer ends: the window is drawn again when what is on show changes. Nothing is asked of a window that does not
    /// hide its buttons now: the pointer's place is kept and that is all.
    fn settle_the_pill(&mut self, cx: &mut Context<Self>) {
        if !self.sidebar.chrome.applies {
            return;
        }
        let moment = self.chrome_moment(cx);
        let was = self.sidebar.chrome.pill.is_up();
        let up = self.sidebar.chrome.pill.settle(&moment, widgets::now());
        if up != was {
            cx.notify();
        }
        self.arm_the_pill_timer(cx);
    }

    /// The timer of the wait: set while a clock runs (the pointer is away from a pill that is up and nothing holds it), put down when none does. A timer that is set is not set
    /// again at each move of the pointer: when it ends the rule is asked, and a time that is not yet over sets it again for what is left.
    fn arm_the_pill_timer(&mut self, cx: &mut Context<Self>) {
        let chrome = &mut self.sidebar.chrome;
        let Some(left) = chrome.pill.leaves_in(widgets::now()) else {
            chrome.timer = None;
            return;
        };
        if chrome.timer.is_some() {
            return;
        }
        chrome.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(left + Duration::from_millis(20)).await;
            let _ = this.update(cx, |this, cx| {
                this.sidebar.chrome.timer = None;
                this.settle_the_pill(cx);
            });
        }));
    }

    /// The key `chrome_when_list_away` was changed: what the old way had (a pill that was up, the clock that ends it, the window's buttons that were hidden) is let go, and the
    /// next frame draws the window as the new way has it.
    pub(super) fn chrome_when_list_away_changed(&mut self, cx: &mut Context<Self>) {
        self.sidebar.chrome.let_go();
        cx.notify();
    }

    // ---- the frame ---------------------------------------------------------------------------------------------------------------------------

    /// Looked at in each frame before the cards are laid out: whether the window hides its buttons at rest (`one_row.rs` asks), what the rule says for this frame, the glide of the
    /// pill and how clear the window's own buttons are. It gives what draws the pill; None where the buttons are not hidden. The system's own size of those buttons is read here first
    /// (once), because the pill's width, which the head of the first card keeps clear of, is made for it. A Windows window has no such buttons to make clear: it tells the shell instead
    /// (`caption::pill::tell`) that its three are away and how much room the pill takes, which the bar, the heads and the shell's own buttons read later in the same frame.
    pub(super) fn chrome_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Frame> {
        self.sidebar.one_row.read_the_lights(window);
        let width = f32::from(crate::scale::viewport(window).width);
        let active = crate::notify::window_active(window);
        let windows = crate::caption::windows_window();
        self.sidebar.chrome.view = View { active, width };
        if !self.chrome_listens() {
            // Nobody hears the pointer now (the key says always, or the tabs are along the top): where it was last heard is no longer where it is.
            self.sidebar.chrome.pill.point(None);
        }
        if !self.chrome_hovers(width, window.is_fullscreen(), window.is_maximized()) {
            // The buttons are where they always were: whatever the pill had is let go, and the window's own buttons are as clear as they are.
            self.sidebar.chrome.let_go();
            if windows {
                // The three buttons of the caption are drawn as the window's own, and the bar and the heads keep their room (`caption::room`).
                crate::caption::pill::tell(window, None);
            } else {
                self.show_the_lights(1.0, window);
            }
            return None;
        }
        if !active {
            // A window that is behind has no pointer in it.
            self.sidebar.chrome.pill.point(None);
        }
        let moment = self.chrome_moment(cx);
        let now = widgets::now();
        let up = self.sidebar.chrome.pill.settle(&moment, now);
        let moves = widgets::moves();
        let chrome = &mut self.sidebar.chrome;
        if !chrome.applies {
            // The first frame of a window that hides its buttons: they are away, or, where the pointer is in the strip, they stay where they were (nothing blinks).
            chrome.applies = true;
            chrome.was_up = up;
            chrome.glide = None;
            chrome.shown = if up { 1.0 } else { 0.0 };
        }
        if up != chrome.was_up {
            let from = chrome.glide.map_or(chrome.shown, |glide| glide.at(now));
            chrome.was_up = up;
            chrome.glide = moves.then(|| Glide::new(from, if up { 1.0 } else { 0.0 }, now));
        }
        let reveal = match chrome.glide {
            Some(glide) if moves => {
                if glide.over(now) {
                    chrome.glide = None;
                } else if !widgets::step_mode() {
                    window.request_animation_frame();
                }
                glide.at(now)
            }
            _ if up => 1.0,
            _ => 0.0,
        };
        chrome.shown = reveal;
        self.arm_the_pill_timer(cx);
        if windows {
            // The buttons are not drawn at rest and the bar keeps no room for them; while the pill is shown (and while it fades) it keeps the room of the pill. Said before the bar and the
            // heads are made, which read it in this frame.
            crate::caption::pill::tell(window, Some(if reveal > 0.0 { crate::caption::pill::ROOM } else { 0.0 }));
        } else {
            self.show_the_lights(reveal, window);
        }
        Some(Frame { reveal, up })
    }

    /// The window's own buttons are as clear as `alpha` says (hidden at 0), when that is not what they were last asked to be. Only a Mac's window has them to ask.
    fn show_the_lights(&mut self, alpha: f32, window: &Window) {
        if !self.sidebar.note_lights(alpha) {
            return;
        }
        #[cfg(target_os = "macos")]
        crate::macos::set_lights_alpha(window, alpha);
        #[cfg(not(target_os = "macos"))]
        let _ = window;
    }

    /// The pill over the panes: the window's own buttons stand in the first capsule (the system draws them; the capsule is the ground they stand on) and the way back for the list
    /// and Sessions in the second, on the floating tone with the edge and the shadow of what floats. It fades with `reveal`. Its capsules hold what is under them (`occlude`) only while
    /// the rule has it up: one that is going has no hold on the pane, though a button that can still be seen can still be pressed. Nothing is drawn while it is away, so that a click on
    /// its place falls on the pane. A Windows window's pill is the one capsule of the caption's three buttons at the top right (`caption::pill::pill`).
    pub(super) fn render_chrome_pill(&self, frame: Frame, cx: &mut Context<Self>) -> Option<AnyElement> {
        if frame.reveal <= 0.0 {
            return None;
        }
        let theme = self.theme;
        let top = self.chrome_middle() - reveal::CAPSULE / 2.0;
        if crate::caption::windows_window() {
            // The three buttons of the caption in one capsule at the top right, on the middle of the row of the head's own buttons.
            return Some(crate::caption::pill::pill(theme, self.sidebar.chrome.view.active, top, frame.reveal, frame.up));
        }
        let shape = self.chrome_shape();
        let up = frame.up;
        let capsule = |name: &'static str, (left, width): (f32, f32)| {
            div()
                .id(name)
                .absolute()
                .top(px(top))
                .left(px(left))
                .w(px(width))
                .plate(&theme)
                .when(up, |this| this.occlude())
        };
        Some(
            probe::named(
                div()
                    .id("chrome-pill")
                    .absolute()
                    .top_0()
                    .left_0()
                    .opacity(frame.reveal)
                    // The room of the window's own buttons takes the window by a press, as it did in the corner of the head.
                    .when_some(shape.lights, |this, at| {
                        this.child(probe::named(crate::caption::drags_the_window(capsule("chrome-pill-lights", at)), || "chrome-pill-lights".to_string()))
                    })
                    .when_some(shape.buttons, |this, at| {
                        this.child(probe::named(
                            capsule("chrome-pill-buttons", at)
                                .flex()
                                .items_center()
                                .gap(px(reveal::INSIDE))
                                .px(px(reveal::INSIDE))
                                .children(self.pill_buttons(cx)),
                            || "chrome-pill-buttons".to_string(),
                        ))
                    }),
                || "chrome-pill".to_string(),
            )
            .into_any_element(),
        )
    }

    /// What a scripted run reads of the pill (`describe`): None where the key says always (nothing to tell), else whether the buttons are away at rest now and whether the pill
    /// is up, how far in, and how clear the window's own buttons are (a Windows window's: how much room the pill takes).
    pub(super) fn describe_chrome(&self) -> Option<String> {
        if self.config.chrome_when_list_away() != ChromeWhenListAway::Hover {
            return None;
        }
        let chrome = &self.sidebar.chrome;
        let windows = crate::caption::windows_window();
        // The lines of a Windows window are written as the lines of a dump are, with the newline that ends them, which `dump_line` takes off for the caller that ends them: a person never reads them.
        Some(match (chrome.applies, windows) {
            (true, true) => dump_line(format!(
                "chrome: on hover, the caption buttons: pill {} ({:.2}), room {:.0}\n",
                if chrome.pill.is_up() { "up" } else { "down" },
                chrome.shown,
                if chrome.shown > 0.0 { crate::caption::pill::ROOM } else { 0.0 }
            )),
            (true, false) => format!("chrome: on hover, pill {} ({:.2}), lights {:.2}", if chrome.pill.is_up() { "up" } else { "down" }, chrome.shown, chrome.lights),
            (false, true) => dump_line("chrome: on hover, the caption buttons are shown (the window is narrow, maximized or full screen)\n".to_string()),
            (false, false) => "chrome: on hover, the buttons are shown (the list is shown, or the window is narrow or full screen)".to_string(),
        })
    }
}

/// A line of what a script reads, without the newline that its text ends with: the caller of `describe_chrome` ends the line itself.
fn dump_line(line: String) -> String {
    line.trim_end().to_string()
}
