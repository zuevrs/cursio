//! The viewer of a picture of the Thread (`t4` of `build98_g2_threads_small_hands`): a sheet over the window that shows one picture as large
//! as the window lets it, and zooms and pans it. The wheel zooms where the pointer is, a drag pans, a double click fits the picture to the
//! window again; `+` and `-` zoom, `0` fits, the arrows pan and Escape closes. The Thread opens it with a double click on a picture (a press
//! on the picture of a tool's card or of a question, which used to open the file, opens it too), and the Files preview with a click.
//!
//! The picture is read and decoded off the thread that draws, and only when its header says that it is a picture of a size that a screen
//! and a card can hold (`MOST_SIDE`, `MOST_PIXELS`): a drawing of 20,000 by 20,000 pixels is never decoded, and the sheet says so, with a
//! way to open the file in the program that the system keeps for it. A picture of more than one frame (a GIF that moves) shows its first
//! frame, and the sheet says that. It is painted with `paint_image` at the very place and size that the zoom says, over a clip of the
//! area, so that at 100% a pixel of the picture is a pixel of the screen. A zoom that a button or a key sets glides to its size in `GLIDE` (b3409), and the sheet fades in as it opens
//! (`BACKDROP_IN`, `FRAME_IN`, `BAR_IN`, b3410); the wheel's zoom, a drag and the arrows do not glide, and the sheet goes at once. A window that asks for less motion has the whole step of a
//! zoom in the next frame and keeps the fades, which are not a move (`widgets::fades`).

use super::picture_menu::{Of, ThreadPicture};
use super::*;
use gpui_kit::{Bounds, Corners, CursorStyle, RenderImage, ScrollEvent};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

// Drawing on the picture before it goes with a message: the sheet's second mode (`markup`).
mod markup;
pub use markup::Marked;
mod region;
pub use region::Cropped;
use crate::design::{Form, Shaped};

/// The most pixels along a side that the viewer decodes: well inside what the graphics card holds of one texture (16,384), so that a
/// picture that is shown is a picture that can be drawn.
pub(crate) const MOST_SIDE: u32 = 8_192;
/// The most pixels in all that the viewer decodes (40 million: 160 MiB of pixels, and about as much again while they are made).
pub(crate) const MOST_PIXELS: u64 = 40_000_000;
/// How many points a picture that is smaller than this is shown at least: a picture of one pixel is a dot that can be found.
const LEAST_SHOWN: f32 = 96.0;
/// The most that a zoom may go to, in pixels of the screen for a pixel of the picture, and the least, as a part of the fit.
const MOST_ZOOM: f32 = 32.0;
const LEAST_ZOOM: f32 = 0.25;
/// The least a picture is shown at whatever it is, in points for a pixel (a picture of 20,000 pixels is still 40 points wide).
const FLOOR: f32 = 0.002;
/// One press of `+` or `-`: a fifth more or less. The wheel is `WHEEL` of a factor for each point it turns.
const STEP: f32 = 1.25;
const WHEEL: f32 = 0.0025;
/// How far an arrow key pans, in points, and how far a picture may be pulled past the edge of the area.
const NUDGE: f32 = 48.0;
const SLACK: f32 = 48.0;
/// A line of a wheel that turns by lines, in points.
const LINE: f32 = 40.0;
/// How long a zoom that a button or a key sets takes to arrive (b3409): the picture glides from the size it is drawn at to the new one. Cursor's takes 200 ms; the wheel's zoom, a drag and an arrow have
/// no glide, since what a hand moves is not waited for.
const GLIDE: Duration = Duration::from_millis(150);
/// How long the sheet takes to come up (b3410): its backdrop fades in over `BACKDROP_IN`, its frame (the bar and the picture) over `FRAME_IN`, and the bar has a fade of its own over `BAR_IN` on top of that.
const BACKDROP_IN: Duration = Duration::from_millis(200);
const FRAME_IN: Duration = Duration::from_millis(300);
const BAR_IN: Duration = Duration::from_millis(150);
/// The room the bar over the picture takes, and the room it leaves at its left for the traffic lights of a Mac's window.
pub(super) const BAR_H: f32 = 44.0;
const LIGHTS: f32 = 84.0;

/// The room the bar leaves clear at its left end and at its right end, in points. A Mac's window has its lights at the left end, so the bar keeps `LIGHTS` clear there and has the
/// margin at the right. A window of Windows has its three buttons at the right end (`caption_room`: what `caption::room` says they take now) and nothing at the left, so the bar has
/// the margin at the left and keeps the room of the buttons clear at the right.
pub(super) fn bar_room(windows: bool, caption_room: f32) -> (f32, f32) {
    if windows { (design::MD, design::SM + caption_room) } else { (LIGHTS, design::SM) }
}

// ---- where the picture stands -----------------------------------------------------------------------------------------------

/// What a paint knows of the area it paints in: its size in points and how many pixels of the screen a point is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Frame {
    pub(crate) area: (f32, f32),
    pub(crate) ratio: f32,
    /// The picture, in its own pixels.
    pub(crate) pixels: (u32, u32),
}

impl Frame {
    /// Points for a pixel of the picture at which all of it is in the area, and no larger than the picture is on the screen: a pixel of
    /// the picture is not made more than a pixel of the screen, except that a picture that would be smaller than `LEAST_SHOWN` points is
    /// shown that large, so that a picture of one pixel is not a speck.
    pub(crate) fn fit(&self) -> f32 {
        let (width, height) = (self.pixels.0.max(1) as f32, self.pixels.1.max(1) as f32);
        let to_fit = (self.area.0.max(1.0) / width).min(self.area.1.max(1.0) / height);
        let actual = 1.0 / self.ratio.max(1.0);
        to_fit.min(actual.max(LEAST_SHOWN / width.max(height)))
    }

    /// The least and the most points for a pixel that a zoom goes to.
    pub(crate) fn limits(&self) -> (f32, f32) {
        let fit = self.fit();
        ((fit * LEAST_ZOOM).max(FLOOR), (MOST_ZOOM / self.ratio.max(1.0)).max(fit * 8.0))
    }

    /// Points for a pixel at a place.
    pub(crate) fn scale(&self, place: Place) -> f32 {
        place.zoom.map_or(self.fit(), |zoom| zoom.clamp(self.limits().0, self.limits().1))
    }

    /// The size of the picture in points at a place.
    pub(crate) fn size_in_points(&self, place: Place) -> (f32, f32) {
        let scale = self.scale(place);
        (self.pixels.0 as f32 * scale, self.pixels.1 as f32 * scale)
    }

    /// The place with its shift brought back to where the picture can be: a picture that is smaller than the area (in one direction) stays
    /// in the middle in that direction, and one that is larger can be pulled to its edge, and a little past it, and no further.
    pub(crate) fn reached(&self, place: Place) -> Place {
        let (width, height) = self.size_in_points(place);
        let along = |shift: f32, picture: f32, area: f32| {
            let over = (picture - area) / 2.0;
            if over <= 0.0 { 0.0 } else { shift.clamp(-over - SLACK, over + SLACK) }
        };
        Place { zoom: place.zoom, shift: (along(place.shift.0, width, self.area.0), along(place.shift.1, height, self.area.1)) }
    }

    /// The place after a zoom by `factor` that keeps the point of the picture that lies under `about` (points from the middle of the area)
    /// where it is. The fit size is the fit again, in the middle.
    pub(crate) fn zoomed(&self, place: Place, factor: f32, about: (f32, f32)) -> Place {
        let (least, most) = self.limits();
        let now = self.scale(place);
        let next = (now * factor).clamp(least, most);
        if (next - now).abs() <= f32::EPSILON * now.max(1.0) {
            return self.reached(place);
        }
        if (next - self.fit()).abs() <= self.fit() * 1e-3 {
            return Place::FIT;
        }
        let k = next / now;
        let shift = (about.0 - (about.0 - place.shift.0) * k, about.1 - (about.1 - place.shift.1) * k);
        self.reached(Place { zoom: Some(next), shift })
    }

    /// What the zoom says in words: the pixels of the picture on the pixels of the screen, `100%` where they are one for one.
    pub(crate) fn percent(&self, place: Place) -> String {
        format!("{}%", (self.scale(place) * self.ratio.max(1.0) * 100.0).round() as i64)
    }
}

/// Where the picture is in the area: how large (`None` is the fit, whatever the area is) and where its middle is, in points from the
/// middle of the area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    pub(crate) zoom: Option<f32>,
    pub(crate) shift: (f32, f32),
}

impl Place {
    pub(crate) const FIT: Place = Place { zoom: None, shift: (0.0, 0.0) };
}

/// The size (points for a pixel) and the shift that are drawn when `done` of the time of a glide from `from` to `to` is gone: quick at first and settling (`widgets::settle`), the start at 0 and
/// exactly the end from 1 on. A size is a factor and not a length, so it goes by that factor (from 50% to 100% takes as long as from 100% to 200%); the shift goes along a straight line. A size
/// that is no size (none to be a factor of) is the end.
pub(crate) fn glided(from: (f32, (f32, f32)), to: (f32, (f32, f32)), done: f32) -> (f32, (f32, f32)) {
    if done >= 1.0 || !(from.0 > 0.0 && to.0 > 0.0) {
        return to;
    }
    if done <= 0.0 {
        return from;
    }
    let way = widgets::settle(done);
    let shift = (from.1.0 + (to.1.0 - from.1.0) * way, from.1.1 + (to.1.1 - from.1.1) * way);
    (from.0 * (to.0 / from.0).powf(way), shift)
}

/// A zoom on its way: the size and the shift that the picture was drawn at when a button or a key set the new place, and when that was.
#[derive(Clone, Copy, Debug)]
struct Glide {
    from: (f32, (f32, f32)),
    began: Instant,
}

impl Glide {
    /// How much of its time is gone at `now`.
    fn done(&self, now: Instant) -> f32 {
        now.saturating_duration_since(self.began).as_secs_f32() / GLIDE.as_secs_f32()
    }
}

/// The place that is drawn at `now`: the one that was set, or, while a glide is on its way to it, where the picture is on that way.
fn drawn_place(frame: &Frame, set: Place, glide: Option<Glide>, now: Instant) -> Place {
    let set = frame.reached(set);
    let Some(glide) = glide else { return set };
    let done = glide.done(now);
    if done >= 1.0 {
        return set;
    }
    let (scale, shift) = glided(glide.from, (frame.scale(set), set.shift), done);
    Place { zoom: Some(scale), shift }
}

/// Where the picture is drawn at `place`: the rectangle of the window that it fills, with its corner on a pixel of the screen so that a picture at 100% is not drawn between two. `origin` is
/// the point of the window that the area starts at. It is in REAL points, the window's own, as the area, the pointer and the part are (`Frame`, `at_picture`): not in the points of the
/// interface (`scale::px` is for the chrome, and it follows the size that the person chose for the interface). A picture that went through it was drawn larger than every hit on it is laid out
/// for, and a part that was chosen on it was not the part that was seen.
pub(crate) fn picture_bounds(frame: &Frame, place: Place, origin: (f32, f32)) -> Bounds<gpui_kit::Pixels> {
    let (width, height) = frame.size_in_points(place);
    let (x, y) = (origin.0 + frame.area.0 / 2.0 + place.shift.0 - width / 2.0, origin.1 + frame.area.1 / 2.0 + place.shift.1 - height / 2.0);
    let snap = |value: f32| (value * frame.ratio).round() / frame.ratio;
    Bounds::new(gpui_kit::point(gpui_kit::px(snap(x)), gpui_kit::px(snap(y))), gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)))
}

/// The pointer's place and the picture's when a drag began.
#[derive(Clone, Copy)]
struct Drag {
    from: (f32, f32),
    shift: (f32, f32),
}

/// What a paint saw: where the area is and what it is made of, for the events that come between two frames.
#[derive(Clone, Copy, Default)]
struct Seen {
    origin: (f32, f32),
    area: (f32, f32),
    ratio: f32,
}

// ---- what is read ---------------------------------------------------------------------------------------------------------

/// How far the reading of the picture has come.
enum Load {
    Reading,
    /// `animated`: the picture has more than one frame, and the first is what is shown.
    Ready { image: Arc<RenderImage>, pixels: (u32, u32), animated: bool },
    /// It cannot be shown: what is said in its place.
    Failed(String),
}

/// A GIF cut after its first picture, and whether another one follows it: the viewer shows the first frame of an animation and says so,
/// and it never decodes the others (a GIF of ten thousand frames is more pixels than there is memory for). None for bytes that are not
/// laid out as a GIF, or are cut short before the end of the first picture.
fn first_frame_of(bytes: &[u8]) -> Option<(Vec<u8>, bool)> {
    if !(bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")) {
        return None;
    }
    // After the header and the screen's description comes its colour table, if it has one: 2 to the power of (size + 1) entries of three bytes.
    let table = |flags: u8| if flags & 0x80 != 0 { 3 * (2usize << (flags & 7)) } else { 0 };
    // The end of a run of sub-blocks (a size, then that many bytes, up to a size of 0), from where it starts.
    let blocks = |mut at: usize| -> Option<usize> {
        loop {
            let size = usize::from(*bytes.get(at)?);
            at += 1 + size;
            if size == 0 {
                return Some(at);
            }
        }
    };
    let mut at = 13 + table(*bytes.get(10)?);
    let mut first_ends = None;
    loop {
        match *bytes.get(at)? {
            // An extension: its label, then its blocks.
            0x21 => at = blocks(at + 2)?,
            // A picture: its place and size (9 bytes), its own colour table, the least size of a code, its blocks.
            0x2C => {
                let flags = *bytes.get(at + 9)?;
                at = blocks(at + 10 + table(flags) + 1)?;
                match first_ends {
                    Some(end) => return Some((cut_after(bytes, end), true)),
                    None => first_ends = Some(at),
                }
            }
            // The end of the file.
            0x3B => return first_ends.map(|end| (cut_after(bytes, end), false)),
            _ => return None,
        }
    }
}

/// The bytes up to `end` and the byte that ends a GIF.
fn cut_after(bytes: &[u8], end: usize) -> Vec<u8> {
    let mut cut = bytes[..end.min(bytes.len())].to_vec();
    cut.push(0x3B);
    cut
}

/// What `prepare` gives: the pixels, the size that the picture's header says, and whether they came in more than one frame.
type Prepared = (Arc<RenderImage>, (u32, u32), bool);

/// What the viewer decodes of a picture, read off the thread that draws: the picture's own bytes, the size that its header says (a
/// header that says more than `MOST_SIDE` or `MOST_PIXELS` is not decoded, nor is one that says nothing), the pixels, and whether they
/// came in more than one frame (only the first is decoded). The words of a picture that cannot be shown are its error.
fn prepare(picture: &ThreadPicture, svg: gpui_kit::SvgRenderer) -> Result<Prepared, String> {
    let image = picture.read().map_err(|error| tr_f!("The picture could not be opened: {}.", crate::io_words::why(&error)))?;
    let Some((width, height)) = pictures::pixels_of(&image.bytes) else {
        return Err(tr!("This picture is too large to be shown here, or it cannot be read.").to_string());
    };
    if width > MOST_SIDE || height > MOST_SIDE || u64::from(width) * u64::from(height) > MOST_PIXELS {
        return Err(tr_f!("This picture is too large to be shown here ({width} \u{d7} {height} pixels).", width = width, height = height));
    }
    // A picture that moves is shown by its first frame: the others are not decoded.
    let (image, animated) = match (image.format, first_frame_of(&image.bytes)) {
        (gpui_kit::ImageFormat::Gif, Some((first, animated))) => (gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Gif, first), animated),
        (gpui_kit::ImageFormat::Gif, None) => return Err(tr!("This picture cannot be read.").to_string()),
        (_, _) => (image, false),
    };
    let data = image.to_image_data(svg).map_err(|_| tr!("This picture cannot be read.").to_string())?;
    Ok((data, (width, height), animated))
}

// ---- the viewer ------------------------------------------------------------------------------------------------------------

pub struct PictureViewer {
    picture: ThreadPicture,
    theme: Theme,
    focus: FocusHandle,
    /// Where the keyboard was when the sheet opened, to give it back.
    back_to: Option<FocusHandle>,
    load: Load,
    place: Place,
    /// A zoom that a button or a key set, on its way to `place` (b3409). What is SAID of the sheet (`describe`) is `place`; what is drawn is `drawn_place`.
    glide: Option<Glide>,
    drag: Option<Drag>,
    seen: Rc<Cell<Seen>>,
    /// Set while the sheet is for drawing on the picture (`PictureViewer::for_marking`): a drag draws and does not pan.
    marking: Option<markup::Pen>,
    /// Set while the sheet is for choosing a part of the picture to comment on (`PictureViewer::for_region`): a drag sets the part and does not pan.
    region: Option<region::Cut>,
    _reading: gpui_kit::Task<()>,
    /// When the read began: a file that takes longer than `controls::SLOW_AFTER` to be read is said to, with a button that asks again (`read_again`).
    watch: crate::controls::SlowWatch,
}

impl EventEmitter<gpui_kit::DismissEvent> for PictureViewer {}

impl gpui_kit::Focusable for PictureViewer {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PictureViewer {
    /// A viewer of this picture, reading it now. The sheet takes the keyboard when it is first drawn (`render_sheet` of the window).
    pub fn new(picture: ThreadPicture, theme: Theme, back_to: Option<FocusHandle>, cx: &mut Context<Self>) -> Self {
        let reading = Self::read(picture.clone(), cx);
        let watch = crate::controls::SlowWatch::begin(cx);
        PictureViewer { picture, theme, focus: cx.focus_handle(), back_to, load: Load::Reading, place: Place::FIT, glide: None, drag: None, seen: Rc::new(Cell::new(Seen::default())), marking: None, region: None, _reading: reading, watch }
    }

    /// The read of the picture, off the thread that draws: what it finds is what the sheet shows.
    fn read(picture: ThreadPicture, cx: &mut Context<Self>) -> gpui_kit::Task<()> {
        let svg = cx.svg_renderer();
        cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { prepare(&picture, svg) }).await;
            this.update(cx, |this, cx| {
                this.load = match read {
                    Ok((image, pixels, animated)) => Load::Ready { image, pixels, animated },
                    Err(words) => Load::Failed(words),
                };
                cx.notify();
            })
            .ok();
        })
    }

    /// `Try again` of a file that takes too long to read (a disk that does not answer): the read that stands still is let go of and the file is asked for once more.
    fn read_again(&mut self, cx: &mut Context<Self>) {
        self._reading = Self::read(self.picture.clone(), cx);
        self.watch = crate::controls::SlowWatch::begin(cx);
        self.load = Load::Reading;
        cx.notify();
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    /// Takes the keyboard, so that the keys of the sheet are the ones it gets.
    pub fn take_keyboard(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }

    /// Puts the sheet away: the texture of the picture is given back to the graphics card (GPUI keeps it until it is told to let go), the
    /// keyboard goes back to where it was, and whoever holds the sheet is told by its `DismissEvent`.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Load::Ready { image, .. } = std::mem::replace(&mut self.load, Load::Reading) {
            cx.drop_image(image, Some(window));
        }
        if let Some(back) = self.back_to.take() {
            window.focus(&back, cx);
        }
        cx.emit(gpui_kit::DismissEvent);
    }

    /// What the frame of the last paint was, for the events between two frames.
    fn frame(&self) -> Option<Frame> {
        let Load::Ready { pixels, .. } = &self.load else { return None };
        let seen = self.seen.get();
        (seen.ratio > 0.0).then_some(Frame { area: seen.area, ratio: seen.ratio, pixels: *pixels })
    }

    fn zoom_by(&mut self, factor: f32, about: (f32, f32), cx: &mut Context<Self>) {
        if let Some(frame) = self.frame() {
            self.place = frame.zoomed(self.place, factor, about);
            cx.notify();
        }
    }

    /// The size and the shift that are drawn now, for a glide to begin from: where the picture is on its way, if it is on one. None before the first paint.
    fn drawn_now(&self) -> Option<(f32, (f32, f32))> {
        let frame = self.frame()?;
        let place = drawn_place(&frame, self.place, self.glide, widgets::now());
        Some((frame.scale(place), place.shift))
    }

    /// A glide from `from` to the place that was just set, where a window shows motion; none where it does not, and the next frame has the whole step.
    fn begin_glide(&mut self, from: Option<(f32, (f32, f32))>) {
        self.glide = from.filter(|_| widgets::moves()).map(|from| Glide { from, began: widgets::now() });
    }

    /// A glide that is on its way stops where the picture is, and what a hand does next (the wheel, a drag, an arrow) goes on from there and not from the place the glide was going to.
    fn freeze(&mut self) {
        let Some(glide) = self.glide.take() else { return };
        if let Some(frame) = self.frame() {
            self.place = drawn_place(&frame, self.place, Some(glide), widgets::now());
        }
    }

    /// A zoom that a button or a key sets: one step about the middle, and the picture glides to its new size (b3409).
    fn zoom_step(&mut self, factor: f32, cx: &mut Context<Self>) {
        let (from, before) = (self.drawn_now(), self.place);
        self.zoom_by(factor, (0.0, 0.0), cx);
        if self.place != before {
            self.begin_glide(from);
        }
    }

    fn fit(&mut self, cx: &mut Context<Self>) {
        let (from, before) = (self.drawn_now(), self.place);
        self.place = Place::FIT;
        self.drag = None;
        if self.place != before {
            self.begin_glide(from);
        }
        cx.notify();
    }

    fn pan_by(&mut self, (x, y): (f32, f32), cx: &mut Context<Self>) {
        self.freeze();
        if let Some(frame) = self.frame() {
            let place = Place { zoom: self.place.zoom, shift: (self.place.shift.0 + x, self.place.shift.1 + y) };
            self.place = frame.reached(place);
            cx.notify();
        }
    }

    /// A point of the window, as points from the middle of the area.
    fn offset_from_middle(&self, at: gpui_kit::Point<gpui_kit::Pixels>) -> (f32, f32) {
        let seen = self.seen.get();
        (f32::from(at.x) - seen.origin.0 - seen.area.0 / 2.0, f32::from(at.y) - seen.origin.1 - seen.area.1 / 2.0)
    }

    fn on_key(&mut self, event: &gpui_kit::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (key, typed, modifiers) = (event.keystroke.key.as_str(), event.keystroke.key_char.as_deref().unwrap_or(""), event.keystroke.modifiers);
        // A sheet for drawing has Undo (Command and Z, Control and Z on a PC) and Done (Return) of its own; every other key is the sheet's as it was.
        if self.marking_key(event, window, cx) || self.region_key(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        // What a key with Command or Control on it asks is the window's, not the sheet's.
        if modifiers.platform || modifiers.control || modifiers.alt {
            return;
        }
        match (key, typed) {
            ("escape", _) => self.close(window, cx),
            ("=" | "+", _) | (_, "+") => self.zoom_step(STEP, cx),
            ("-" | "_", _) | (_, "-") => self.zoom_step(1.0 / STEP, cx),
            ("0", _) => self.fit(cx),
            ("left", _) => self.pan_by((NUDGE, 0.0), cx),
            ("right", _) => self.pan_by((-NUDGE, 0.0), cx),
            ("up", _) => self.pan_by((0.0, NUDGE), cx),
            ("down", _) => self.pan_by((0.0, -NUDGE), cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn on_wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        self.freeze();
        let delta = event.delta.pixel_delta(px(LINE));
        let up = f32::from(delta.y);
        if up != 0.0 {
            let about = self.offset_from_middle(event.position);
            self.zoom_by((up * WHEEL).exp(), about, cx);
        }
        cx.stop_propagation();
    }

    fn on_press(&mut self, event: &gpui_kit::MouseDownEvent, cx: &mut Context<Self>) {
        self.freeze();
        // A sheet for drawing does not pan with a drag, and a double click draws a dot and does not fit. One for choosing a part sets the part the same way.
        if self.marking.is_some() {
            self.pen_press(event, cx);
            return;
        }
        if self.region.is_some() {
            self.cut_press(event, cx);
            return;
        }
        if event.click_count >= 2 {
            self.fit(cx);
            return;
        }
        self.drag = Some(Drag { from: (f32::from(event.position.x), f32::from(event.position.y)), shift: self.place.shift });
        cx.notify();
    }

    fn on_move(&mut self, event: &gpui_kit::MouseMoveEvent, cx: &mut Context<Self>) {
        if self.marking.is_some() {
            self.pen_move(event, cx);
            return;
        }
        if self.region.is_some() {
            self.cut_move(event, cx);
            return;
        }
        let Some(drag) = self.drag else { return };
        if event.pressed_button != Some(gpui_kit::MouseButton::Left) {
            self.drag = None;
            cx.notify();
            return;
        }
        let by = (f32::from(event.position.x) - drag.from.0, f32::from(event.position.y) - drag.from.1);
        if let Some(frame) = self.frame() {
            self.place = frame.reached(Place { zoom: self.place.zoom, shift: (drag.shift.0 + by.0, drag.shift.1 + by.1) });
            cx.notify();
        }
    }

    fn on_release(&mut self, cx: &mut Context<Self>) {
        if self.marking.is_some() {
            self.pen_release(cx);
            return;
        }
        if self.region.is_some() {
            self.cut_release(cx);
            return;
        }
        if self.drag.take().is_some() {
            cx.notify();
        }
    }

    /// What a script reads of the sheet: the picture's size, how it is zoomed and where it is.
    pub fn describe(&self) -> String {
        match (&self.load, self.frame()) {
            (Load::Reading, _) if self.watch.is_slow() => format!("picture viewer: reading, {}\n", crate::controls::TAKING_LONGER.to_lowercase()),
            (Load::Reading, _) => "picture viewer: reading\n".to_string(),
            (Load::Failed(words), _) => format!("picture viewer: failed, {words}\n"),
            (Load::Ready { pixels, animated, .. }, Some(frame)) => {
                let line = format!(
                    "picture viewer: {} x {}, zoom {}, {}, shift {} {}{}\n",
                    pixels.0,
                    pixels.1,
                    frame.percent(self.place),
                    if self.place.zoom.is_none() { "fit" } else { "zoomed" },
                    self.place.shift.0.round(),
                    self.place.shift.1.round(),
                    if *animated { ", first frame of an animation" } else { "" },
                );
                // A sheet for drawing says its marks on a line of its own.
                line + &self.marks_said().unwrap_or_default() + &self.region_said().unwrap_or_default()
            }
            (Load::Ready { pixels, .. }, None) => format!("picture viewer: {} x {}, not drawn yet\n", pixels.0, pixels.1),
        }
    }

    /// How large the picture is drawn now, in percent of the screen's pixels: what the next paint uses, which is not the size that the sheet has set while a zoom is on its way.
    #[cfg(test)]
    pub fn painted_percent(&self) -> Option<f32> {
        let (scale, _) = self.drawn_now()?;
        Some(scale * self.seen.get().ratio.max(1.0) * 100.0)
    }

    /// The name of what is shown, for the bar: the file's own name, or the words that the picture was given.
    fn title(&self) -> String {
        let name = match &self.picture.of {
            Of::File(path) => path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
            Of::Bytes(_) => self.picture.alt.trim().to_string(),
        };
        let name = if name.is_empty() { tr!("Picture").to_string() } else { name };
        crate::graphemes::head(&name, 60).to_string()
    }
}

impl Render for PictureViewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let narrow = f32::from(window.viewport_size().width) < 520.0;
        // A zoom on its way asks for the next frame; one that is over is let go of.
        if self.glide.is_some_and(|glide| glide.done(widgets::now()) >= 1.0) {
            self.glide = None;
        }
        if self.glide.is_some() && !widgets::step_mode() {
            window.request_animation_frame();
        }
        let glide = self.glide;
        let this = cx.entity();
        let close = {
            let this = this.clone();
            move |window: &mut Window, cx: &mut App| this.update(cx, |this, cx| this.close(window, cx))
        };

        let (words, details) = match &self.load {
            Load::Ready { pixels, .. } => (self.title(), format!("{} \u{d7} {}", pixels.0, pixels.1)),
            _ => (self.title(), String::new()),
        };
        let choosing = self.region.is_some();
        let marking = self.marking.is_some() || choosing;
        let words = if self.marking.is_some() {
            format!("{}  \u{b7}  {words}", tr!("Draw on the picture"))
        } else if choosing {
            format!("{}  \u{b7}  {words}", tr!("Comment on a part of the picture"))
        } else {
            words
        };
        let marking_controls = self.marking_controls(theme, cx).into_iter().chain(self.region_controls(theme, cx)).collect::<Vec<_>>();
        let zoom_words = self.frame().map(|frame| frame.percent(self.place));
        let button = |id: &'static str, icon: &'static str, tip: &'static str, then: fn(&mut PictureViewer, &mut Context<PictureViewer>)| {
            let this = this.clone();
            crate::probe::named(
                crate::controls::icon_button(id, icon, theme)
                    .tip(tip, None)
                    .on_click(move |_: &ClickEvent, _, cx| this.update(cx, then)),
                move || id.to_string(),
            )
        };
        let fit_chip = {
            let this = this.clone();
            crate::probe::named(
                crate::controls::chip("viewer-fit", tr!("Fit"), theme).on_click(move |_: &ClickEvent, _, cx| this.update(cx, |this, cx| this.fit(cx))),
                || "viewer-fit".to_string(),
            )
        };
        let open_chip = match &self.picture.of {
            Of::File(path) if !narrow && !marking && crate::links::is_picture_file(path) => {
                let path = path.clone();
                Some(crate::probe::named(
                    crate::controls::chip("viewer-open", tr!("Open in default app"), theme).on_click(move |_: &ClickEvent, _, _| crate::links::open_picture(&path)),
                    || "viewer-open".to_string(),
                ))
            }
            _ => None,
        };
        let close_button = {
            let close = close.clone();
            crate::probe::named(
                crate::controls::icon_button("viewer-close", assets::CLOSE, theme)
                    // A sheet for drawing is left by this button without the marks: the copy is made by `Done`.
                    // The plain preview says what it closes, as Cursor's does (b3377).
                    .tip(if marking { tr!("Cancel") } else { tr!("Close preview") }, Some(tr!("Esc")))
                    .on_click(move |_: &ClickEvent, window, cx| close(window, cx)),
                || "viewer-close".to_string(),
            )
        };
        let (room_left, room_right) = bar_room(crate::caption::windows_window(), crate::caption::room(window));
        let bar = div()
            .w_full()
            .h(px(BAR_H))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(design::SM))
            .pl(px(room_left))
            .pr(px(room_right))
            .border_b_1()
            .border_color(theme.overlay_border)
            .when(!narrow, |bar| {
                bar.child(crate::probe::named(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(THREAD_META))
                        .text_color(dim(theme))
                        .child(SharedString::from(if details.is_empty() { words.clone() } else { format!("{words}  \u{b7}  {details}") })),
                    || "viewer-title".to_string(),
                ))
            })
            .when(narrow, |bar| bar.child(div().flex_1()))
            .child(button("viewer-zoom-out", assets::MINUS, tr!("Zoom out"), |this, cx| this.zoom_step(1.0 / STEP, cx)))
            .children(zoom_words.map(|zoom| {
                crate::probe::named(
                    div().w(px(44.0)).flex_none().text_center().text_size(px(THREAD_META)).text_color(dim(theme)).child(SharedString::from(zoom)),
                    || "viewer-zoom".to_string(),
                )
            }))
            .child(button("viewer-zoom-in", assets::PLUS, tr!("Zoom in"), |this, cx| this.zoom_step(STEP, cx)))
            .child(fit_chip)
            .children(open_chip)
            .children(marking_controls)
            .child(close_button);

        let body: AnyElement = match &self.load {
            Load::Reading => {
                // A file that stands still says so after a while and has `Try again`, which asks for it once more.
                let again = || crate::controls::Way::retry("viewer-read-again", cx.listener(|this, _: &ClickEvent, _, cx| this.read_again(cx)));
                let block = crate::controls::waiting_block(Some(&self.watch), crate::controls::Room::Page, tr!("Reading\u{2026}"), again, &theme);
                div().size_full().flex().items_center().justify_center().child(block).into_any_element()
            }
            Load::Failed(words) => {
                let again = match &self.picture.of {
                    Of::File(path) if crate::links::is_picture_file(path) => {
                        let path = path.clone();
                        Some(crate::probe::named(
                            crate::controls::chip("viewer-open", tr!("Open in default app"), theme).on_click(move |_: &ClickEvent, _, _| crate::links::open_picture(&path)),
                            || "viewer-open".to_string(),
                        ))
                    }
                    _ => None,
                };
                crate::probe::named(
                    div()
                        .size_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(design::SM))
                        .px(px(design::LG))
                        .text_size(px(THREAD_ROW))
                        .text_color(dim(theme))
                        .child(div().max_w(px(480.0)).text_center().child(SharedString::from(words.clone())))
                        .children(again),
                    || "viewer-failed".to_string(),
                )
                .into_any_element()
            }
            Load::Ready { image, pixels, animated } => {
                let (image, pixels, place, seen) = (image.clone(), *pixels, self.place, self.seen.clone());
                let marks = self.marking.as_ref().map(|pen| pen.marks.clone());
                let part = self.region.as_ref().and_then(|cut| cut.corners());
                let area = gpui_kit::canvas(
                    move |bounds, window, _| {
                        seen.set(Seen {
                            origin: (f32::from(bounds.origin.x), f32::from(bounds.origin.y)),
                            area: (f32::from(bounds.size.width), f32::from(bounds.size.height)),
                            ratio: window.scale_factor(),
                        });
                        bounds
                    },
                    move |_, bounds, window, _| {
                        let ratio = window.scale_factor();
                        let frame = Frame { area: (f32::from(bounds.size.width), f32::from(bounds.size.height)), ratio, pixels };
                        let place = drawn_place(&frame, place, glide, widgets::now());
                        let image_bounds = picture_bounds(&frame, place, (f32::from(bounds.origin.x), f32::from(bounds.origin.y)));
                        let corner = (f32::from(image_bounds.origin.x), f32::from(image_bounds.origin.y));
                        window.paint_image(bounds, image_bounds, Corners::default(), image.clone(), 0, false).ok();
                        // The pen marks, over the picture and not past its edge.
                        if let Some(marks) = &marks {
                            markup::paint(marks, pixels, corner, frame.scale(place), image_bounds, window);
                        }
                        // The part that is being chosen: what is outside it dimmed, its edge drawn.
                        if let Some(corners) = part {
                            region::paint(corners, pixels, corner, frame.scale(place), image_bounds, theme, window);
                        }
                    },
                )
                .size_full();
                let this = this.clone();
                let dragging = self.drag.is_some();
                let area = div()
                    .id("viewer-area")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .cursor(if marking {
                        CursorStyle::Crosshair
                    } else if dragging {
                        CursorStyle::ClosedHand
                    } else {
                        CursorStyle::OpenHand
                    })
                    .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| this.on_wheel(event, cx)))
                    .on_mouse_down(gpui_kit::MouseButton::Left, cx.listener(|this, event: &gpui_kit::MouseDownEvent, _, cx| this.on_press(event, cx)))
                    .on_mouse_move(cx.listener(|this, event: &gpui_kit::MouseMoveEvent, _, cx| this.on_move(event, cx)))
                    .on_mouse_up(gpui_kit::MouseButton::Left, cx.listener(|this, _: &gpui_kit::MouseUpEvent, _, cx| this.on_release(cx)))
                    .on_mouse_up_out(gpui_kit::MouseButton::Left, cx.listener(|this, _: &gpui_kit::MouseUpEvent, _, cx| this.on_release(cx)))
                    .child(area);
                let _ = this;
                let note = (*animated).then(|| {
                    crate::probe::named(
                        div()
                            .absolute()
                            .bottom(px(design::MD))
                            .left_0()
                            .right_0()
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .px(px(design::SM))
                                    .py(px(design::XS))
                                    .shaped(Form::Chip)
                                    .bg(theme.overlay)
                                    .edge(&theme, Tone::Floating)
                                    .text_size(px(THREAD_META))
                                    .text_color(dim(theme))
                                    .child(tr!("This picture moves: the first frame is shown")),
                            ),
                        || "viewer-note".to_string(),
                    )
                });
                crate::probe::named(div().relative().size_full().flex().flex_col().child(area).children(note), || "viewer-picture".to_string()).into_any_element()
            }
        };

        // The sheet comes up (b3410): the backdrop fades in over `BACKDROP_IN`, the frame (the bar and the picture) over `FRAME_IN` and the bar over `BAR_IN` as well, where a fade is wanted. A fade is
        // not a move: a window that asked for less motion keeps it. The sheet goes at once, as it did.
        let fade = widgets::fades();
        let fade_in = |element: Div, id: &'static str, time: Duration| widgets::eased(fade, element, id, time, |element: Div, done| element.opacity(widgets::settle(done)));
        let backdrop = fade_in(
            crate::probe::named(div().absolute().top_0().left_0().size_full().bg(theme.overlay), || "viewer-backdrop".to_string()),
            "viewer-backdrop-in",
            BACKDROP_IN,
        );
        let bar = fade_in(crate::probe::named(bar, || "viewer-bar".to_string()), "viewer-bar-in", BAR_IN);
        let frame = fade_in(
            crate::probe::named(
                div().relative().size_full().flex().flex_col().child(bar).child(div().relative().flex_1().min_h_0().w_full().child(body)),
                || "viewer-frame".to_string(),
            ),
            "viewer-frame-in",
            FRAME_IN,
        );
        crate::probe::named(
            div()
                .id("viewer")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .track_focus(&self.focus)
                .key_context("PictureViewer")
                .on_key_down(cx.listener(|this, event: &gpui_kit::KeyDownEvent, window, cx| this.on_key(event, window, cx)))
                // The keys of bigger and smaller text (Command and `=`, `+` or `-`, which the numeric pad has too) are the window's own, and the key map sends them there before a key of the sheet is read:
                // while the sheet has the keyboard they zoom the picture, as `+` and `-` do, and the size of the window's text is left as it is.
                .on_action(cx.listener(|this, _: &crate::actions::IncreaseFontSize, _, cx| this.zoom_by(STEP, (0.0, 0.0), cx)))
                .on_action(cx.listener(|this, _: &crate::actions::DecreaseFontSize, _, cx| this.zoom_by(1.0 / STEP, (0.0, 0.0), cx)))
                .child(backdrop)
                .child(frame),
            || "viewer".to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(pixels: (u32, u32), area: (f32, f32), ratio: f32) -> Frame {
        Frame { area, ratio, pixels }
    }

    #[test]
    fn a_picture_is_fitted_to_the_area_and_never_made_larger_than_the_screen_has_pixels_for() {
        // Larger than the area: fitted by its longer side.
        let f = frame((2000, 1000), (1000.0, 800.0), 2.0);
        assert!((f.fit() - 0.5).abs() < 1e-6, "{}", f.fit());
        // Smaller than the area on a screen of two pixels to a point: a pixel is a pixel, which is half a point.
        let f = frame((400, 300), (1000.0, 800.0), 2.0);
        assert!((f.fit() - 0.5).abs() < 1e-6);
        assert_eq!(f.percent(Place::FIT), "100%");
        // On a screen of one pixel to a point it is a point.
        let f = frame((400, 300), (1000.0, 800.0), 1.0);
        assert!((f.fit() - 1.0).abs() < 1e-6);
        // A picture of one pixel is shown at LEAST_SHOWN points, so that it is not a speck, and an area of no size still has a fit.
        let f = frame((1, 1), (1000.0, 800.0), 2.0);
        assert!((f.fit() - LEAST_SHOWN).abs() < 1e-3, "{}", f.fit());
        let f = frame((1, 1), (0.0, 0.0), 2.0);
        assert!(f.fit() > 0.0 && f.fit().is_finite());
        // 20,000 by 20,000 pixels in a small area is a small picture and a finite one.
        let f = frame((20_000, 20_000), (300.0, 300.0), 2.0);
        assert!((f.fit() - 0.015).abs() < 1e-6);
        assert!(f.limits().0 >= FLOOR && f.limits().1 >= f.fit());
    }

    #[test]
    fn a_zoom_keeps_the_point_under_the_pointer_where_it_is_and_the_fit_size_is_the_fit_again() {
        let f = frame((1000, 1000), (500.0, 500.0), 1.0);
        assert!((f.fit() - 0.5).abs() < 1e-6);
        // Zoom in twice about a point right of the middle: the point of the picture under it stays under it.
        let about = (100.0, 40.0);
        let place = f.zoomed(Place::FIT, 2.0, about);
        let scale = f.scale(place);
        assert!((scale - 1.0).abs() < 1e-6);
        // The picture point under the pointer before: (about - shift) / scale = (100, 40) / 0.5 = (200, 80) from the middle in pixels.
        let before = ((about.0 - 0.0) / 0.5, (about.1 - 0.0) / 0.5);
        let after = ((about.0 - place.shift.0) / scale, (about.1 - place.shift.1) / scale);
        assert!((before.0 - after.0).abs() < 1e-3 && (before.1 - after.1).abs() < 1e-3, "{before:?} {after:?}");
        // Back down to the fit size: the fit, in the middle, whatever the shift was.
        assert_eq!(f.zoomed(place, 0.5, (0.0, 0.0)), Place::FIT);
        // Not past the most, not under the least.
        let mut place = Place::FIT;
        for _ in 0..200 {
            place = f.zoomed(place, 1.25, (0.0, 0.0));
        }
        assert!((f.scale(place) - f.limits().1).abs() < 1e-3, "{}", f.scale(place));
        let mut place = Place::FIT;
        for _ in 0..200 {
            place = f.zoomed(place, 0.8, (0.0, 0.0));
        }
        assert!(f.scale(place) >= f.limits().0 - 1e-6 && f.scale(place) <= f.fit());
        assert_eq!(f.limits().0, f.fit() * LEAST_ZOOM);
    }

    #[test]
    fn a_picture_smaller_than_the_area_stays_in_the_middle_and_a_larger_one_is_kept_in_reach() {
        let f = frame((400, 300), (1000.0, 800.0), 1.0);
        let zoomed = Place { zoom: Some(1.0), shift: (300.0, -300.0) };
        assert_eq!(f.reached(zoomed).shift, (0.0, 0.0), "400 by 300 in 1000 by 800 is in the middle, however it was pushed");
        // 4000 by 3000 at 100% in the same area: it may be pulled until its edge is at the edge of the area, and SLACK past it.
        let f = frame((4000, 3000), (1000.0, 800.0), 1.0);
        let place = Place { zoom: Some(1.0), shift: (99_999.0, -99_999.0) };
        let reached = f.reached(place);
        assert_eq!(reached.shift, ((4000.0 - 1000.0) / 2.0 + SLACK, -((3000.0 - 800.0) / 2.0 + SLACK)));
        // Panned inside the room it has, it is where it was put.
        let inside = Place { zoom: Some(1.0), shift: (120.0, -30.0) };
        assert_eq!(f.reached(inside), inside);
        // The fit is never moved.
        assert_eq!(f.reached(Place { zoom: None, shift: (50.0, 50.0) }).shift, (0.0, 0.0));
    }

    /// A GIF of 2 by 2 pixels with this many pictures, each with a control extension before it: only its layout matters here.
    fn gif(frames: usize) -> Vec<u8> {
        let mut gif = b"GIF89a".to_vec();
        gif.extend([2, 0, 2, 0, 0x80, 0, 0]);
        gif.extend([0, 0, 0, 255, 255, 255]);
        for _ in 0..frames {
            gif.extend([0x21, 0xF9, 4, 0, 10, 0, 0, 0]);
            gif.extend([0x2C, 0, 0, 0, 0, 2, 0, 2, 0, 0]);
            gif.extend([2, 2, 0x44, 0x01, 0]);
        }
        gif.push(0x3B);
        gif
    }

    #[test]
    fn a_gif_is_cut_after_its_first_picture_and_says_whether_it_moves() {
        assert_eq!(first_frame_of(&gif(1)), Some((gif(1), false)), "one picture is the whole file");
        assert_eq!(first_frame_of(&gif(2)), Some((gif(1), true)));
        assert_eq!(first_frame_of(&gif(5_000)), Some((gif(1), true)), "ten thousand frames are never walked: the second picture ends the look");
        // What is not laid out as a GIF, or ends before its first picture does, is none.
        let whole = gif(1);
        for cut in [0, 5, 6, 12, 13, 17, 19, 25, 30, whole.len() - 2] {
            assert_eq!(first_frame_of(&whole[..cut]), None, "cut at {cut}");
        }
        assert_eq!(first_frame_of(b"\x89PNG\r\n\x1a\n"), None);
        assert_eq!(first_frame_of(b""), None);
        let mut odd = gif(1);
        odd[19] = 0x99;
        assert_eq!(first_frame_of(&odd), None, "a block that no GIF has");
        // A GIF that holds extensions and no picture is none.
        let mut empty = b"GIF89a".to_vec();
        empty.extend([2, 0, 2, 0, 0, 0, 0, 0x21, 0xF9, 4, 0, 10, 0, 0, 0, 0x3B]);
        assert_eq!(first_frame_of(&empty), None);
    }

    #[test]
    fn a_glide_starts_where_the_picture_was_ends_where_it_goes_and_never_goes_back_on_the_way() {
        let (from, to) = ((0.5, (0.0, 0.0)), (1.0, (40.0, -20.0)));
        assert_eq!(glided(from, to, 0.0), from);
        assert_eq!(glided(from, to, 1.0), to);
        assert_eq!(glided(from, to, 1.7), to, "past the end is the end");
        assert_eq!(glided(from, to, -0.3), from, "before the start is the start");
        let mut last = from.0;
        for step in 1..=20 {
            let (scale, shift) = glided(from, to, step as f32 / 20.0);
            assert!(scale >= last && scale <= to.0, "a size that goes up only goes up: {last} then {scale}");
            assert!((0.0..=40.0).contains(&shift.0) && (-20.0..=0.0).contains(&shift.1), "the shift stays between its ends: {shift:?}");
            last = scale;
        }
        // Down is the same way the other way: it never goes under where it is going.
        let mut last = to.0;
        for step in 1..=20 {
            let (scale, _) = glided(to, from, step as f32 / 20.0);
            assert!(scale <= last && scale >= from.0, "a size that goes down only goes down: {last} then {scale}");
            last = scale;
        }
        // A size is a factor: from 50% to 100% and from 100% to 200% are the same share of the way at the same moment.
        let (a, _) = glided((0.5, (0.0, 0.0)), (1.0, (0.0, 0.0)), 0.3);
        let (b, _) = glided((1.0, (0.0, 0.0)), (2.0, (0.0, 0.0)), 0.3);
        assert!((a / 0.5 - b).abs() < 1e-4, "the same factor at the same moment: {a} and {b}");
        // A size that is no size cannot be a factor of anything: it is the end.
        assert_eq!(glided((0.0, (0.0, 0.0)), to, 0.5), to);
    }

    #[test]
    fn the_zoom_is_said_in_pixels_of_the_screen_for_a_pixel_of_the_picture() {
        let f = frame((1000, 1000), (500.0, 500.0), 2.0);
        // Fitted: a half point for a pixel is 100%? No: 500 points hold 1000 pixels at half a point, which is the screen's own pixel.
        assert_eq!(f.percent(Place::FIT), "100%");
        assert_eq!(f.percent(Place { zoom: Some(1.0), shift: (0.0, 0.0) }), "200%");
        assert_eq!(f.percent(Place { zoom: Some(0.25), shift: (0.0, 0.0) }), "50%");
    }

    /// The places that the picture is drawn at in the checks below: the fit, zoomed in past the edges of the area (twice and eight times), and zoomed out.
    fn places_of(f: &Frame) -> [Place; 4] {
        [
            Place::FIT,
            Place { zoom: Some(f.fit() * 2.0), shift: (37.0, -21.0) },
            Place { zoom: Some(f.fit() * 8.0), shift: (-300.0, 120.0) },
            Place { zoom: Some(f.fit() * 0.5), shift: (50.0, 50.0) },
        ]
    }

    #[test]
    fn the_picture_is_drawn_where_the_pointer_finds_it_at_every_scale_of_the_screen_and_of_the_interface() {
        use crate::config::{Density, UiScale};
        // The area does not begin at the corner of the window: a bar comes before it.
        let origin = (13.0, 44.4);
        for percent in [85, 100, 125, 140] {
            crate::scale::set(UiScale(percent), Density::Comfortable);
            for ratio in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
                for (pixels, area) in [((1600, 1000), (800.0, 456.0)), ((3840, 2160), (1280.0, 700.0)), ((640, 480), (1900.0, 1000.0)), ((97, 61), (400.0, 300.0))] {
                    let f = frame(pixels, area, ratio);
                    for place in places_of(&f) {
                        let place = f.reached(place);
                        let scale = f.scale(place);
                        let drawn = picture_bounds(&f, place, origin);
                        let (left, top) = (f32::from(drawn.origin.x), f32::from(drawn.origin.y));
                        let (wide, high) = (f32::from(drawn.size.width), f32::from(drawn.size.height));
                        let said = format!("{percent}% interface, {ratio} to the point, {pixels:?} pixels in {area:?} at {place:?}");
                        // As large as the zoom says, in the points of the window: the size that the person chose for the interface does not make a picture larger.
                        let (want_wide, want_high) = (pixels.0 as f32 * scale, pixels.1 as f32 * scale);
                        assert!((wide - want_wide).abs() <= 1e-3 + 1e-6 * want_wide && (high - want_high).abs() <= 1e-3 + 1e-6 * want_high, "{said}: drawn {wide} by {high} for {scale} to the pixel");
                        // What is hit at the corners of the drawing is the corners of the picture, to the half pixel of the screen that the corner was put on.
                        let middle = (origin.0 + area.0 / 2.0, origin.1 + area.1 / 2.0);
                        let hit = |x: f32, y: f32| markup::at_picture(f, place, (x - middle.0, y - middle.1));
                        let slack = 0.5 / (ratio * scale) + 2e-3;
                        let (first, last) = (hit(left, top), hit(left + wide, top + high));
                        assert!(first.0.abs() <= slack && first.1.abs() <= slack, "{said}: the top left of the drawing is hit at {first:?}");
                        assert!((last.0 - pixels.0 as f32).abs() <= slack && (last.1 - pixels.1 as f32).abs() <= slack, "{said}: the bottom right of the drawing is hit at {last:?}");
                    }
                }
            }
        }
        crate::scale::set(UiScale::default(), Density::Comfortable);
    }

    /// A picture of this size as the graphics card holds it (blue, green, red, alpha) in which every pixel tells where it is: the column is its red and the high half of its green, the row is its
    /// blue and the low half of its green. What is cut out of it says where it was cut from.
    fn placed(size: (u32, u32)) -> Vec<u8> {
        let mut bgra = Vec::with_capacity(size.0 as usize * size.1 as usize * 4);
        for row in 0..size.1 {
            for column in 0..size.0 {
                bgra.extend([(row & 0xFF) as u8, (((column >> 8) << 4) | (row >> 8)) as u8, (column & 0xFF) as u8, 255]);
            }
        }
        bgra
    }

    /// The column and the row that a pixel of a PNG (red, green, blue, alpha) of `placed` says it was at.
    fn was_at(rgba: [u8; 4]) -> (u32, u32) {
        (u32::from(rgba[0]) | (u32::from(rgba[1] >> 4) << 8), u32::from(rgba[2]) | (u32::from(rgba[1] & 0xF) << 8))
    }

    /// The part of `placed(size)` that `cropped_png` makes is as large as the part, and the pixels of it (the first and the last row and column, and the rest at a stride) are the pixels of the picture
    /// that are at their places in the part and in no place outside it.
    fn assert_cut(bgra: &[u8], size: (u32, u32), part: region::Part, said: &str) {
        let png = region::cropped_png(bgra, size, part).unwrap_or_else(|error| panic!("{said}: {part:?} is cut: {error}"));
        let read = image::load_from_memory_with_format(&png, image::ImageFormat::Png).expect("it reads back").into_rgba8();
        assert_eq!((read.width(), read.height()), (part.width, part.height), "{said}: the size of the part");
        for row in (0..part.height).filter(|row| row % 7 == 0 || row + 1 == part.height) {
            for column in (0..part.width).filter(|column| column % 11 == 0 || column + 1 == part.width) {
                assert_eq!(was_at(read.get_pixel(column, row).0), (part.x + column, part.y + row), "{said}: ({column}, {row}) of {part:?}");
            }
        }
    }

    #[test]
    fn what_is_cut_is_what_was_dragged_over_at_every_scale_of_the_screen_at_every_zoom_and_up_to_the_edge_of_the_picture() {
        let origin = (13.0, 44.4);
        // The pictures: the last is only laid out, for a cut of it would be 33 million pixels for each of the places.
        for (pixels, area, cut) in [((1600, 1000), (800.0, 456.0), true), ((640, 480), (1900.0, 1000.0), true), ((3840, 2160), (1280.0, 700.0), false)] {
            let bgra = if cut { placed(pixels) } else { Vec::new() };
            for ratio in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
                let f = frame(pixels, area, ratio);
                for place in places_of(&f) {
                    let place = f.reached(place);
                    let scale = f.scale(place);
                    let drawn = picture_bounds(&f, place, origin);
                    let (left, top) = (f32::from(drawn.origin.x), f32::from(drawn.origin.y));
                    let middle = (origin.0 + area.0 / 2.0, origin.1 + area.1 / 2.0);
                    // What the person sees at a point of the window is the pixel of the picture that is drawn there, held to the picture; what the sheet hits is `at_picture`.
                    let held = |at: (f32, f32)| (((at.0 - left) / scale).clamp(0.0, pixels.0 as f32), ((at.1 - top) / scale).clamp(0.0, pixels.1 as f32));
                    let hit = |at: (f32, f32)| markup::at_picture(f, place, (at.0 - middle.0, at.1 - middle.1));
                    let slack = 0.5 / (ratio * scale) + 2e-3;
                    // Three drags that stay in the area: inside it, from its middle to its far corner (past the edge of a picture that is smaller than the area), and from its near corner to its middle.
                    let (near, far) = ((origin.0 + 1.0, origin.1 + 1.0), (origin.0 + area.0 - 1.0, origin.1 + area.1 - 1.0));
                    let inside = ((middle.0 - area.0 * 0.2, middle.1 - area.1 * 0.2), (middle.0 + area.0 * 0.15, middle.1 + area.1 * 0.15));
                    for (from, to) in [inside, (middle, far), (near, middle)] {
                        let said = format!("{pixels:?} pixels in {area:?}, {ratio} to the point, {place:?}, dragged from {from:?} to {to:?}");
                        let (a, b) = (hit(from), hit(to));
                        // A press beside the picture sets nothing.
                        if !markup::on_picture(pixels, a) {
                            continue;
                        }
                        let (sa, sb) = (held(from), held(to));
                        let (x0, x1, y0, y1) = (sa.0.min(sb.0), sa.0.max(sb.0), sa.1.min(sb.1), sa.1.max(sb.1));
                        match region::part_between(pixels, a, markup::kept_on(pixels, b)) {
                            None => assert!(x1 - x0 < region::LEAST_SIDE as f32 + 2.0 * slack || y1 - y0 < region::LEAST_SIDE as f32 + 2.0 * slack, "{said}: no part of {x0}..{x1} by {y0}..{y1}"),
                            Some(part) => {
                                let (px0, px1, py0, py1) = (part.x as f32, (part.x + part.width) as f32, part.y as f32, (part.y + part.height) as f32);
                                // It holds all that was dragged over, and is no more than a pixel past it (the half of a pixel of the screen that the picture was put on, too).
                                assert!(px0 <= x0 + slack && px1 >= x1 - slack && py0 <= y0 + slack && py1 >= y1 - slack, "{said}: {part:?} does not hold {x0}..{x1} by {y0}..{y1}");
                                assert!(px0 >= x0 - slack - 1.0 && px1 <= x1 + slack + 1.0 && py0 >= y0 - slack - 1.0 && py1 <= y1 + slack + 1.0, "{said}: {part:?} is past {x0}..{x1} by {y0}..{y1}");
                                assert!(part.x + part.width <= pixels.0 && part.y + part.height <= pixels.1, "{said}: {part:?} is in the picture");
                                if cut {
                                    assert_cut(&bgra, pixels, part, &said);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
