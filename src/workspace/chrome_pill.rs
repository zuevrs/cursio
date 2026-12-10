//! The window's side of the top buttons that show only under the pointer while the tab list is away (`chrome = "hover"`, design40, the owner's A759: Rex
//! draws its chrome only while the pointer is over it). `crate::sidebar::reveal` is the one rule that says whether the pill is up; this feeds it the pointer, the clock and what
//! the window knows, draws the pill over the panes, and does what its answer asks.
//!
//! With the key on, the tabs in a list that is put away and a window that is wide enough (`reveal::NARROW`) and not in full screen, the one row (`one_row.rs`) draws no button
//! at its corner: the window's own buttons, the way back for the list and Sessions are not drawn and take no press, so the place where they stood is empty. The head of the
//! first card keeps that place clear all the same (`head_padding`: its mark and its name begin `HEAD_CLEARANCE` right of the pill's right edge, fix390, A786), so that the pill, when
//! it comes, lies over nothing but the empty place and nothing in the head moves. They come over the top left corner bare, as the corner draws them at rest and as the head draws its own tools (b4484:
//! Rex's toolbar of the sidebar layout has no capsule behind a group, and the one plate in it is the wash under the icon that the pointer is on), the window's own buttons and the other two after
//! them, while the pointer is in the band along the top of the window (as wide as the window, down to the foot of the row of the buttons); it stays while the pointer is in that band or in the
//! margin under it or a menu of the corner is open, and goes the moment the pointer is past the margin: it fades and slides eight points as it comes and goes (`reveal::lift`), and
//! nothing waits. The cards do not move for it: nothing is laid out again when it comes. The keys and the commands that bring the list back work as they did.
//!
//! The title row of a list that is SHOWN is never hidden (his A1283i: the lights were harder to bring and were drawn over the chip of the projects; before it, his A1065a had the row come over the
//! list by the pointer at the top and his A1234c found the chip running away from the pointer that came for it): the window's own buttons, the button that puts the list away, the chip of the
//! projects and the search stand in that one row at the places the head gives them, drawn all the time and over nothing (`sidebar.rs`, `side_column`). The key says nothing of that row any
//! more: only the corner of a list that is put away and the caption of a Windows window come and go.
//!
//! The window's own buttons are the system's views (GPUI moves them and does not hide them): `macos::set_lights_alpha` makes them as clear as the pill is, and hides them when it is
//! away, so that they take no press either. A window that is not a Mac's has none, and what it shows is the caption's three buttons, with no capsule.
//!
//! The drawer of a list at the LEFT edge lies over the same corner with a head of its own: the pin that holds it and the search stand where the second capsule would be, and
//! a pill over them took the press of the pin for the door of the list (`pack_tab_list_one_rule_1202`, his A1212c: «кнопка при этом там ничего не регулирует»). So while the drawer is drawn the
//! pill is the window's own buttons alone (`drawer_has_the_corner`); the door and the plus come back with the pill when the drawer is gone, and the drawer's own foot has a plus.
//!
//! A window of Windows does the same at the other corner, with the same rule (his A979b of 2026-11-17: «светофор с другой стороны и его бы тоже как-то прятать»): the three buttons of its
//! caption (minimize, maximize, close) are drawn by the app (`caption.rs`), so there are none to hide at rest and they come at the top RIGHT corner, flush as the bar draws them (`caption::pill`), while the
//! pointer is there; they fade as they come and go and do not slide, the system's buttons do not float. The key means those three buttons there, whatever the tabs are (a list at the side or the strip along the top: the head's own buttons stand at the right edge in
//! either), and the window that keeps them drawn is the one the key says `always` for and one under `reveal::NARROW`. A window that is maximized is the same as a window (his A1159e of
//! 2026-11-28: with the key at `hover` it kept the buttons drawn for ever): the three are away until the pointer reaches the top right corner, which is the corner of the screen, and the pill
//! comes there as it does in a window. The pointer at the very edge counts, since the band is measured from the right corner and holds that pixel (Fitts: the corner is the easiest place
//! to hit). A window in full screen has no buttons to hide or to bring: the bar draws none of the three there (`caption::rules::room`), the platform has no caption to answer their presses,
//! and the pill holds nothing else, so it brings no pill and keeps no room (`chrome_hovers`). At rest the
//! bar and the heads keep no room for them, so the head's own buttons stand at the edge; while the pill is shown they keep clear of it (`caption::room`: the pill's room, which the window
//! says to the shell in each frame, `caption::pill::tell`). The strip that brings the pill is the free band along the top edge above the head's buttons (they are where the pointer
//! goes for them, and must not give way when it only comes near); the strip that holds it is the pill and a margin round it. The pointer is measured from the right corner. It goes
//! the moment the pointer is past that margin, as the Mac's does.
//!
//! The ears are one layer of the frame that paints nothing and hears the pointer in the capture phase, as the drawer's do (`sidebar_hide.rs`): no pane and no card that occludes
//! can hide the pointer from it, and it stops nothing. With the key off there is no layer at all.

use super::*;
use alacritty_terminal::term::TermMode;
use crate::config::ChromeShows;
use crate::design;
use crate::sidebar::reveal::{self, Glide, Moment, Pill, Shape, Zone};
use gpui_kit::{AnyElement, MouseExitEvent, Pixels, Point};

/// How far clear of the pill's right edge the mark and the name of the first head begin (fix390, A786): the room that is left between the buttons and the words.
pub(super) const HEAD_CLEARANCE: f32 = 8.0;

/// How far from the left edge of its head the first mark or control of the first card stands while the pill can come: clear of the pill's right edge (`pill_right`, design points
/// from the window's left edge) by `HEAD_CLEARANCE`, less the `margin` that the card has at the left and the border `edge` (real points, so it is `edge / scale` of them) that the head
/// stands inside, and never less than the head's own padding `own`. It is the same at rest and with the pill up, so nothing in the head moves when the pill comes. The room is the pill's or
/// the list's own button's, whichever ends later: that button stands in the head of the list where the window's own buttons are and is still on its way out of that place while the list goes and
/// the card slides in, whether the pill has a capsule for the window's buttons or not.
pub(super) fn head_padding(pill_right: f32, scale: f32, own: f32, margin: f32, edge: f32) -> f32 {
    (pill_right.max(list_button_right(scale)) + HEAD_CLEARANCE - margin - edge / scale).max(own)
}

/// Where the list's own button ends, in design points from the window's left edge: the head of the list keeps `left_room_for` at its left for the window's own buttons, and the button
/// stands after it.
fn list_button_right(scale: f32) -> f32 {
    left_room_for(false, false, scale) + design::rhythm::CONTROL
}

/// What the last pointer event or frame knew of the window that the next pointer event and the next frame need again.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct View {
    /// The window is in front.
    active: bool,
    /// How wide the window is, in design points: a Windows window measures the pointer from its right corner.
    width: f32,
    /// The window is maximized: the maximize button of the pill shows the restore picture then, as the bar's would.
    maximized: bool,
}

/// What one frame decided about the pill, for what draws it: how far in it is, and whether the rule has it up (it takes the presses of its place then).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    pub reveal: f32,
    pub up: bool,
}

/// The corner's set of buttons that are away at rest and come under the pointer, with what the window keeps of it between frames: the rule's state, whether the last frame drew it hidden,
/// whether it was up then, the glide of its last change and how far in it was (`Chrome`).
#[derive(Clone, Copy, Debug)]
struct Revealed {
    /// The rule's state: whether it is up, where the pointer is.
    pill: Pill,
    /// Whether the last frame drew the window with these buttons away at rest.
    applies: bool,
    /// Whether the last frame drew them as up.
    was_up: bool,
    glide: Option<Glide>,
    /// How far in they were in the last frame, 0 to 1: 1 while the buttons are not hidden.
    shown: f32,
}

impl Revealed {
    fn new() -> Self {
        Revealed { pill: Pill::default(), applies: false, was_up: false, glide: None, shown: 1.0 }
    }

    /// Everything that belongs to buttons that are not hidden now: the rule's state and the glide. Where the pointer is stays known.
    fn let_go(&mut self) {
        self.pill.forget();
        self.was_up = false;
        self.glide = None;
        self.shown = 1.0;
        self.applies = false;
    }

    /// One frame of it, `moment` being what the window knows now: the rule's answer and the glide that carries the buttons in or out. The first frame of buttons that are hidden has them
    /// away, or, where the pointer is in the band, where they were (nothing blinks). A window that does not move (reduced motion, a scripted run) glides for nothing. While a glide runs, the
    /// next frame is asked for.
    fn frame(&mut self, moment: &Moment, now: Instant, moves: bool, window: &mut Window) -> Frame {
        let up = self.pill.settle(moment);
        if !self.applies {
            self.applies = true;
            self.was_up = up;
            self.glide = None;
            self.shown = if up { 1.0 } else { 0.0 };
        }
        if up != self.was_up {
            let from = self.glide.map_or(self.shown, |glide| glide.at(now));
            self.was_up = up;
            self.glide = moves.then(|| Glide::new(from, if up { 1.0 } else { 0.0 }, now));
        }
        let mut asks = false;
        let reveal = match self.glide {
            Some(glide) if moves => {
                if glide.over(now) {
                    self.glide = None;
                } else {
                    asks = true;
                }
                glide.at(now)
            }
            _ if up => 1.0,
            _ => 0.0,
        };
        if asks && !widgets::step_mode() {
            window.request_animation_frame();
        }
        self.shown = reveal;
        Frame { reveal, up }
    }
}

/// What the window keeps of the buttons that come under the pointer between frames.
pub(super) struct Chrome {
    /// The pill over the corner of the window in one row (the list is put away), or the three buttons of a Windows window's caption.
    corner: Revealed,
    view: View,
    /// A button was down at the last event of the pointer.
    pressed: bool,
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
        Chrome { corner: Revealed::new(), view: View::default(), pressed: false, lights: 1.0 }
    }

    /// Whether the last frame was drawn with the window's top buttons away at rest, as the pill has them (the list is put away, or the window is a Windows one). The title row of a list that is
    /// shown has its buttons drawn all the time.
    pub(super) fn applies(&self) -> bool {
        self.corner.applies
    }

    /// Whether the rule has the pill up.
    #[cfg(test)]
    pub(super) fn is_up(&self) -> bool {
        self.corner.pill.is_up()
    }

    /// Whether the window's buttons are drawn as a pill that is up in the last frame. The pill lies over the first head, so the pointer that is on its buttons is not on the head, and the
    /// frame in which it goes is one that the heads must not take for the pointer's own move (`heads_still.rs`).
    pub(super) fn pill_is_up(&self) -> bool {
        self.corner.applies && self.corner.pill.is_up()
    }

    /// Whether the last frame drew the buttons away at rest and the rule has no pill up for them: what a glance at the bar has to bring (`glance.rs`).
    pub(super) fn is_away(&self) -> bool {
        self.corner.applies && !self.corner.pill.is_up()
    }

    /// A key asked for a glance at the bar: the buttons that are away come, and the glance holds them (`chrome_is_held`).
    pub(super) fn glance(&mut self) {
        if self.corner.applies && !self.corner.pill.is_up() {
            self.corner.pill.glance();
        }
    }

    /// How far in the pill was in the last frame (1 where the buttons are not hidden).
    pub(super) fn shown(&self) -> f32 {
        self.corner.shown
    }

    /// How clear the window's own buttons were last asked to be.
    #[cfg(test)]
    pub(super) fn lights(&self) -> f32 {
        self.lights
    }

    /// How far toward the window's top edge the buttons that come stand in the last frame, as a distance to add to their top (`reveal::lift`): the window's own buttons, which the system draws,
    /// are put where the pill's capsule is, so they take this too. None while the buttons are not hidden.
    pub(super) fn lift(&self) -> f32 {
        reveal::lift(self.corner.shown)
    }

    /// Everything that belongs to buttons that are not hidden: the rule's state and the glide. Where the pointer is stays known.
    fn let_go(&mut self) {
        self.corner.let_go();
    }
}

/// What the window says of itself to the ear. Whether it is in front is what `notify::window_active` says, which a script's `active yes` can turn on: a window of an
/// offscreen run is never in front by itself.
fn view_of(window: &Window) -> View {
    View { active: crate::notify::window_active(window), width: f32::from(crate::scale::viewport(window).width), maximized: crate::caption::maximized(window) }
}

/// Whether a window hides its top buttons at rest, to bring them as a pill: the key says `hover` or `hidden` and the window is `window_width` design points wide (not under `reveal::NARROW`), and then a
/// Mac's is the window in one row (`one_row`: the list put away) that is not in full screen (its menu bar hosts the lights there, `fullscreen_host.rs`), while a Windows window (`windows`)
/// hides its three buttons whatever the tabs are and whatever the window is doing: in a window, maximized and in full screen the top is the same at rest, the buttons away until the pointer
/// reaches the top right corner (his A1159e of 2026-11-28; a maximized window was once left out, because the system's own buttons stand in its corner, and a window in full screen because
/// it has none). So whether the window is maximized is not an input of the rule any more: it no longer keeps the buttons drawn. Whether the pill then comes is `chrome_hovers`: not in full
/// screen, where the window has no buttons to bring.
pub(super) fn hides_at_rest(key: ChromeShows, windows: bool, window_width: f32, fullscreen: bool, row: bool) -> bool {
    if !key.conceals() || window_width < reveal::NARROW {
        return false;
    }
    windows || (row && !fullscreen)
}

/// Where the pointer is for the rule, in design points from the corner that the pill is at: the window's top left one on a Mac, its top right one on Windows.
fn chrome_place(at: Point<Pixels>, view: View) -> (f32, f32) {
    let (x, y) = (crate::scale::design(f32::from(at.x)), crate::scale::design(f32::from(at.y)));
    if crate::caption::windows_window() { (view.width - x, y) } else { (x, y) }
}

impl Workspace {
    /// Whether the window draws its top buttons only under the pointer now, as a pill: the key says so (`hides_at_rest`), in a window that is wide enough, and the pill has buttons to hold. A Mac's
    /// is the window with the list put away (one row) that is not in full screen; a Windows window hides its three buttons whatever the tabs are, in a window and maximized. Everything else, a
    /// window under `reveal::NARROW` points and a Mac's window in full screen, keeps them drawn as they always were. A Windows window in full screen hides them too (there is nothing of the caption
    /// to see) but has no pill: the bar draws none of the three there and the platform answers none of their presses, and they are all that the Windows pill holds. A Mac's window with the list
    /// SHOWN has no pill: the lights and the buttons of the list's title row are drawn all the time.
    pub(super) fn chrome_hovers(&self, window_width: f32, fullscreen: bool) -> bool {
        let windows = crate::caption::windows_window();
        // A Mac's window has a row to conceal when its list is put away (the heads are the row) and when its list is shown at the left (the list's title row is, `list_head_concealed`).
        let row = self.one_row(window_width) || (!windows && self.bar_goes_over_the_heads(window_width));
        hides_at_rest(self.config.chrome_shows(), windows, window_width, fullscreen, row) && !(windows && fullscreen)
    }

    /// Whether the title row of the list that stands at the left (a Mac's window with the list in the layout) is concealed at rest in this frame: the lights, the list's toggle and search and the chip
    /// of the projects come OVER the first rows of the list when the pointer reaches the top, and the list's stack begins `design::list_rest` from the window's edge whether they are in or not.
    pub(super) fn list_head_concealed(&self, window_width: f32) -> bool {
        self.sidebar.chrome.applies() && !crate::caption::windows_window() && self.bar_goes_over_the_heads(window_width)
    }

    /// Whether the pointer is over something that takes presses, below the gutter above the cards, in a window whose top row is concealed: the row would come over its first lines, so a pointer that
    /// only passes over them brings nothing, and the row comes from the gutter along the window's edge alone (a row that is up already is not asked).
    fn program_keeps_the_pointer(&self, cx: &gpui_kit::App) -> bool {
        self.top_row_concealed() && self.sidebar.chrome.corner.pill.at().is_some_and(|place| place.1 >= design::GLASS_GUTTER && self.presses_under(place, cx))
    }

    /// Whether something that takes presses is under the pointer at `place`, design points from the window's top left corner: a row of the list that stands at the left, a Thread, or a program that
    /// asked for the mouse (vim, tmux with `mouse on`). Plain text is not: the row comes over the first lines of a shell and nothing is lost.
    fn presses_under(&self, place: (f32, f32), cx: &gpui_kit::App) -> bool {
        if self.list_head_concealed(self.sidebar.chrome.view.width) && place.0 < self.list_edges(self.sidebar.chrome.view.width).left {
            return true;
        }
        self.layout
            .panes
            .iter()
            .find(|(_, rect)| place.0 >= rect.x && place.0 <= rect.right() && place.1 >= rect.y && place.1 <= rect.bottom())
            .and_then(|(id, _)| self.panes.get(id))
            .is_some_and(|pane| pane.shows_chat() || pane.terminal.read(cx).mode().intersects(TermMode::MOUSE_MODE))
    }

    /// Whether the window listens for the pointer in the strip: the key says hover and, on a Mac, the tabs are in a list, in a window that has a one row at all. It listens before the
    /// list is put away too, so that a list put away with the pointer in the strip has the pill up from its first frame, as it was in the strip. A Windows window listens whenever the key says hover.
    fn chrome_listens(&self) -> bool {
        let windows = crate::caption::windows_window();
        // Zen mode is drawn in one row whatever the tabs are, so a Mac's window in it listens as one whose list is put away does (`zen.rs`).
        self.config.chrome_shows().conceals() && (windows || ((self.vertical() || self.zen_on()) && super::one_row::one_row_allowed(false)))
    }

    /// How many buttons the pill's second capsule holds: the way back for the list, and the new tab's plus unless the person hid it (`pill_buttons`).
    pub(super) fn pill_button_count(&self) -> usize {
        // The first button is the list's door, and with the list at the right the door to Files and Changes, which the person may have hidden (`corner_files_door`).
        let first = if self.corner_files_door() { usize::from(!self.config.bar_buttons().has("files")) } else { 1 };
        // Zen mode keeps the way out and nothing else in the corner (`zen.rs`).
        first + usize::from(!self.zen_on() && !self.config.bar_buttons().has("new-tab"))
    }

    /// Where the capsules stand, at the interface scale there is now. The capsule of the window's own buttons is as wide as the size the system draws them (`lights_fit`), so that they
    /// stand in the middle of it: what a window that has not read that size yet (the first frame, before `chrome_frame`) says is the usual one.
    pub(super) fn chrome_shape(&self) -> Shape {
        let scale = crate::scale::factor();
        let lights = cfg!(target_os = "macos").then(|| self.sidebar.one_row.lights_size().capsule());
        let count = self.pill_button_count();
        let mut shape = reveal::shape(scale, count, lights);
        // The corner's buttons stand where the corner puts them at rest (b4484): after the room of the window's own buttons, whatever the system draws those at, a button's width and the head's gap apart. The
        // pill ends where the last of them does, so the head keeps the same room clear of it as it does at rest.
        if count > 0 {
            let (left, width) = (left_room_for(false, false, scale), count as f32 * design::rhythm::PLATE_DISC + (count - 1) as f32 * design::pane_head().gap);
            shape.buttons = Some((left, width));
            shape.right = left + width;
        }
        shape
    }

    /// The band that brings the pill: as wide as the window and as high as the row of the window's buttons, or down to the foot of the capsules if they stand lower than the row, so that a
    /// pointer on the lowest edge of a capsule is still in the band, with the margin under it that keeps a pill that is up (`Zone::across`).
    pub(super) fn chrome_zone(&self) -> Zone {
        if crate::caption::windows_window() {
            return self.caption_zone(self.sidebar.chrome.corner.pill.is_up());
        }
        let foot = self.chrome_middle() + reveal::CAPSULE / 2.0;
        Zone::across(self.sidebar.chrome.view.width, bar_row().max(foot))
    }

    /// The strip of a Windows window, measured from its top right corner (`chrome_place`): while the pill is away, the free band along the top edge above the buttons of the row, so that the
    /// head's own buttons, which stand at the right edge at rest, are not covered when the pointer only comes near them; while it is up, the pill and a margin round it, down to its foot
    /// and at least the row, so that a pointer on any edge of a button is still in the strip that holds it.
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
        design::GLASS_GUTTER + design::pane_head().height / 2.0
    }

    /// Whether something belongs to the pill, so that it stays: the menu of one line that a right press on one of its buttons opens (`Hide this button`), a glance that a key asked for (`glance.rs`),
    /// and a menu or a card that hangs from the head of a card at the window's top (`heads_menu_holds`): that head is drawn with the pill (`top_room.rs`), so the menu that opens under it, where
    /// the pointer goes next, is the pill's too, and moving from the head into its menu loses neither (his A1374).
    fn chrome_is_held(&self) -> bool {
        self.sidebar.menu.is_some() || self.bar_glance_holds() || self.heads_menu_holds()
    }

    /// Whether the keyboard is in a field of the row: a tab's name or a pane's name being typed. It keeps the pill as a menu does (`reveal::Moment::focus`).
    fn chrome_has_focus(&self) -> bool {
        self.renaming.is_some() || self.pane_naming.is_some()
    }

    /// The question of the rule for the pill, with what the window knows now.
    fn chrome_moment(&self, cx: &gpui_kit::App) -> Moment {
        self.chrome_moment_in(self.chrome_zone(), cx)
    }

    /// The question of the rule, with what the window knows now, for the band `zone`.
    fn chrome_moment_in(&self, zone: Zone, cx: &gpui_kit::App) -> Moment {
        let chrome = &self.sidebar.chrome;
        Moment {
            zone,
            // The strip is the window's own row, the head of the first card: no program has the mouse there. A pointer brings it only with `hover`: with `hidden` it waits for a hand (`glance.rs`).
            free: chrome.view.active && !cx.has_active_drag() && self.config.chrome_shows().pointer_brings() && !self.program_keeps_the_pointer(cx),
            pressed: chrome.pressed,
            held: self.chrome_is_held(),
            focus: self.chrome_has_focus(),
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
        chrome.corner.pill.point(place);
        self.settle_the_pill(cx);
    }

    /// A button went down: a press anywhere but in the strip puts the pill away at once. The press goes on to what is under it.
    fn hear_chrome_press(&mut self, at: Point<Pixels>, view: View, cx: &mut Context<Self>) {
        // A press ends a glance at the bar, so that what it brought goes as the pill goes that the pointer brought (`glance.rs`).
        self.end_the_bar_glance();
        let chrome = &mut self.sidebar.chrome;
        chrome.view = view;
        chrome.corner.pill.point(Some(chrome_place(at, view)));
        if self.sidebar.chrome.corner.applies {
            let moment = self.chrome_moment(cx);
            let was = self.sidebar.chrome.corner.pill.is_up();
            self.sidebar.chrome.corner.pill.press(&moment);
            if was != self.sidebar.chrome.corner.pill.is_up() {
                cx.notify();
            }
        }
    }

    /// The rule asked again, after a pointer event: the window is drawn again when what is on show changes. Nothing is asked of a window that does not
    /// hide its buttons now: the pointer's place is kept and that is all.
    fn settle_the_pill(&mut self, cx: &mut Context<Self>) {
        let mut changed = false;
        if self.sidebar.chrome.corner.applies {
            let moment = self.chrome_moment(cx);
            let was = self.sidebar.chrome.corner.pill.is_up();
            changed |= self.sidebar.chrome.corner.pill.settle(&moment) != was;
        }
        if changed {
            cx.notify();
        }
    }

    /// The key `chrome` was changed: what the old way had (a pill that was up, the window's buttons that were hidden) is let go, and the
    /// next frame draws the window as the new way has it.
    pub(super) fn chrome_changed(&mut self, cx: &mut Context<Self>) {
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
        self.sidebar.chrome.view = View { active, width, maximized: crate::caption::maximized(window) };
        let fullscreen = window.is_fullscreen();
        if !self.chrome_listens() {
            // Nobody hears the pointer now (the key says always, or the tabs are along the top): where it was last heard is no longer where it is.
            self.sidebar.chrome.corner.pill.point(None);
        }
        if !self.chrome_hovers(width, fullscreen) {
            // The buttons are where they always were: whatever the pill had is let go, and the window's own buttons are as clear as they are. That is the whole of a list that is shown: its row and
            // the lights in it are drawn all the time.
            self.sidebar.chrome.corner.let_go();
            if windows {
                // The three buttons of the caption are drawn as the window's own, and the bar and the heads keep their room (`caption::room`).
                crate::caption::pill::tell(window, None);
            } else if !self.lights_go_with_the_row() {
                // A row that goes with the strip has the buttons in its row, and says how clear they are itself (`strip_hide.rs`, in the frame before this one).
                self.show_the_lights(1.0, window);
            }
            return None;
        }
        if !active {
            // A window that is behind has no pointer in it.
            self.sidebar.chrome.corner.pill.point(None);
        }
        let moment = self.chrome_moment(cx);
        let frame = self.sidebar.chrome.corner.frame(&moment, widgets::now(), widgets::moves(), window);
        if windows {
            // The buttons are not drawn at rest and the bar keeps no room for them; while the pill is shown (and while it fades) it keeps the room of the pill. Said before the bar and the
            // heads are made, which read it in this frame.
            crate::caption::pill::tell(window, Some(if frame.reveal > 0.0 { crate::caption::pill::ROOM } else { 0.0 }));
        } else {
            self.show_the_lights(frame.reveal, window);
        }
        Some(frame)
    }

    /// The window's own buttons are as clear as `alpha` says (hidden at 0), when that is not what they were last asked to be. Only a Mac's window has them to ask.
    pub(super) fn show_the_lights(&mut self, alpha: f32, window: &Window) {
        if !self.sidebar.note_lights(alpha) {
            return;
        }
        #[cfg(target_os = "macos")]
        crate::macos::set_lights_alpha(window, alpha);
        #[cfg(not(target_os = "macos"))]
        let _ = window;
    }

    /// Whether the head of a drawer stands where the corner's buttons would: the drawer of a list at the left edge is drawn now (up, or gliding in or out). The buttons are left out of
    /// the picture while it is (the shape, which the first head keeps its room by, is not changed), so the pin, the clock and the search of the drawer's head can be pressed.
    fn drawer_has_the_corner(&self) -> bool {
        self.drawer_is_drawn() && !self.list_at_right()
    }

    /// The corner's buttons over the panes, as the head draws them at rest and with no capsule behind any (b4484, Rex Beta's own: its toolbar of the sidebar layout is bare, and the one plate there is
    /// the wash under the icon that the pointer is on, which each button has). The window's own buttons are the system's and stand bare on the head's empty place; the way back for the list and the
    /// new tab's plus stand where the corner puts them at rest, a button's width and the head's gap apart, so the key `hover` differs from `always` only in that they come and go. Two boxes
    /// hold what is under them (`occlude`) while the rule has the pill up: the room of the window's buttons, which also takes the window by a press, and the row of the corner's. A pill that is
    /// going holds nothing of the pane, though a button that can still be seen can still be pressed. Nothing is drawn while it is away, so that a click on its place falls on the pane. It fades
    /// with `reveal` and stands `reveal::lift` above its place while it comes and goes: eight points at rest, none when it is all in. A Windows window's is the caption's three buttons, flush at the
    /// top right corner as the bar draws them, fading in and out without a slide (`caption::pill::pill`).
    pub(super) fn render_chrome_pill(&self, frame: Frame, cx: &mut Context<Self>) -> Option<AnyElement> {
        if frame.reveal <= 0.0 {
            return None;
        }
        let theme = self.theme;
        let top = self.chrome_middle() - reveal::CAPSULE / 2.0;
        if crate::caption::windows_window() {
            // The three buttons of the caption at the top right corner, as the bar draws them; a maximized window's shows the restore picture, as its bar's would.
            let view = self.sidebar.chrome.view;
            return Some(crate::caption::pill::pill(theme, view.active, view.maximized, frame.reveal, frame.up));
        }
        // The list that is shown at the left draws what comes itself: its title row lies over its first rows (`side_column`), and the bar's buttons over the heads come with the same reveal.
        if self.list_head_concealed(self.sidebar.chrome.view.width) {
            return None;
        }
        let shape = self.chrome_shape();
        let up = frame.up;
        // The buttons are left out of the picture while a drawer's head stands in their place (`drawer_has_the_corner`).
        let buttons = shape.buttons.filter(|_| !self.drawer_has_the_corner());
        let place = |name: &'static str| div().id(name).absolute().top(px(top)).h(px(reveal::CAPSULE)).when(up, |this| this.occlude());
        // The buttons stand where the corner puts them at rest (`chrome_shape`), on the middle line of the head's content, inside the card's border (`GLASS_GUTTER` and `RIM` down).
        let head = design::pane_head();
        let buttons_top = design::GLASS_GUTTER + design::rhythm::RIM + (head.height - design::rhythm::PLATE_DISC) / 2.0;
        Some(
            probe::named(
                div()
                    .id("chrome-pill")
                    .absolute()
                    .top(px(reveal::lift(frame.reveal)))
                    .left_0()
                    .opacity(frame.reveal)
                    // The soft tone under the buttons, so that they read over any pane (`chrome_scrim.rs`, b3303): the first child, so it is painted before them.
                    .child(super::chrome_scrim::scrim(&theme, self.sidebar.chrome.view.width, super::chrome_scrim::height(bar_row(), top + reveal::CAPSULE), reveal::lift(frame.reveal)))
                    // The room of the window's own buttons takes the window by a press, as it did in the corner of the head. It draws nothing: the buttons are the system's.
                    .when_some(shape.lights, |this, (left, width)| {
                        this.child(probe::named(crate::caption::drags_the_window(place("chrome-pill-lights").left(px(left)).w(px(width))), || "chrome-pill-lights".to_string()))
                    })
                    .when_some(buttons, |this, (left, width)| {
                        this.child(probe::named(
                            place("chrome-pill-buttons")
                                .top(px(buttons_top))
                                .h(px(design::rhythm::PLATE_DISC))
                                .left(px(left))
                                .w(px(width))
                                .flex()
                                .items_center()
                                .gap(px(head.gap))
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
        let way = self.config.chrome_shows();
        if !way.conceals() {
            return None;
        }
        let way = way.word();
        let chrome = &self.sidebar.chrome;
        let windows = crate::caption::windows_window();
        // The lines of a Windows window are written as the lines of a dump are, with the newline that ends them, which `dump_line` takes off for the caller that ends them: a person never reads them.
        Some(match (chrome.corner.applies, windows) {
            (true, true) => dump_line(format!(
                "chrome: {way}, the caption buttons: pill {} ({:.2}), room {:.0}\n",
                if chrome.corner.pill.is_up() { "up" } else { "down" },
                chrome.corner.shown,
                if chrome.corner.shown > 0.0 { crate::caption::pill::ROOM } else { 0.0 }
            )),
            (true, false) => format!(
                "chrome: {way}, pill {} ({:.2}), lights {:.2}",
                if chrome.corner.pill.is_up() { "up" } else { "down" },
                chrome.corner.shown,
                chrome.lights
            ),
            (false, true) => dump_line(format!("chrome: {way}, the caption buttons are shown (the window is narrow or in full screen)\n")),
            // The list is shown (or the window is narrow, or in full screen): the lights and the buttons of the title row are drawn all the time, and the line says how clear the lights are asked to be.
            (false, false) => format!("chrome: {way}, the buttons are shown (the list is shown, or the window is narrow or in full screen), lights {:.2}", chrome.lights),
        })
    }
}

/// A line of what a script reads, without the newline that its text ends with: the caller of `describe_chrome` ends the line itself.
fn dump_line(line: String) -> String {
    line.trim_end().to_string()
}
