//! Drawing on a picture before it goes with a message (Cursor's `PromptInputImageAnnotation`, its `Drawing actions`): the sheet of the picture
//! (`picture_viewer`) in a second mode, opened by the pencil on the thumbnail of an attached picture. A drag lays a pen mark over the
//! picture and does not move it; the wheel and the keys still zoom and pan, so that a small thing is marked from near. The marks are kept in
//! the PICTURE's own pixels, so that they are where they were laid at every zoom, and when the person is done they are burnt into a copy of the
//! picture (a PNG, in the folder of the pasted pictures) that goes along in place of the one that was drawn on: the original file is never
//! touched, it may be the person's own.
//!
//! What a mark is, where a point of the screen falls on the picture and how a mark lands in pixels are plain functions with tests; the sheet's
//! part (the bar, the drag, the paint) is here too, as methods of the viewer, which keeps `picture_viewer` itself as it was.

use super::*;
use gpui_kit::{ContentMask, KeyDownEvent, MouseDownEvent, MouseMoveEvent, PathBuilder, Pixels, Window, fill, point, px};

/// The ink of the pen: a red that shows on a screenshot of any colour.
const INK: [u8; 3] = [0xE5, 0x39, 0x35];

/// The most marks that a picture takes, and the most points of one: a hand makes some dozens of strokes of some hundreds of points, and more than this is a scribble that
/// would only cost time (500 by 4,000 points are 16 MB at the very most).
const MOST_MARKS: usize = 500;
const MOST_POINTS: usize = 4_000;
/// How far (in pixels of the picture) a point of a mark is from the one before it, at least: a pointer that has not gone anywhere makes no point.
const LEAST_STEP: f32 = 0.75;

/// What the sheet tells whoever holds it when the person is done drawing: the copy of the picture with its marks burnt in, which is a file of this computer.
#[derive(Clone, Debug, PartialEq)]
pub struct Marked(pub PathBuf);

impl EventEmitter<Marked> for PictureViewer {}

// ---- the marks -------------------------------------------------------------------------------------------------------------

/// One stroke of the pen, as points in pixels of the picture (from its top left corner).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Stroke {
    pub(crate) points: Vec<(f32, f32)>,
}

/// What was drawn on a picture: the strokes that are done, and the one that the pointer is drawing now.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Marks {
    done: Vec<Stroke>,
    open: Option<Stroke>,
}

impl Marks {
    /// The pen goes down at this point of the picture. A picture takes only so many strokes (`MOST_MARKS`): the one that is over the cap is not drawn.
    pub(crate) fn begin(&mut self, at: (f32, f32)) {
        self.end();
        if self.done.len() < MOST_MARKS {
            self.open = Some(Stroke { points: vec![at] });
        }
    }

    /// The pen moves to this point: it is a point of the stroke when it is `LEAST_STEP` from the last one, and while the stroke has room (`MOST_POINTS`).
    pub(crate) fn extend(&mut self, at: (f32, f32)) {
        let Some(stroke) = self.open.as_mut() else { return };
        let Some(last) = stroke.points.last() else { return };
        let far = (at.0 - last.0).hypot(at.1 - last.1) >= LEAST_STEP;
        if far && stroke.points.len() < MOST_POINTS {
            stroke.points.push(at);
        }
    }

    /// The pen is lifted: the stroke is done (a stroke of one point is a dot).
    pub(crate) fn end(&mut self) {
        if let Some(stroke) = self.open.take() {
            self.done.push(stroke);
        }
    }

    /// Takes back the last stroke (the one that is being drawn, if there is one): whether there was anything to take back.
    pub(crate) fn undo(&mut self) -> bool {
        self.open.take().is_some() || self.done.pop().is_some()
    }

    pub(crate) fn clear(&mut self) {
        self.done.clear();
        self.open = None;
    }

    /// How many strokes there are, the one being drawn too.
    pub(crate) fn count(&self) -> usize {
        self.done.len() + usize::from(self.open.is_some())
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// Every stroke, in the order that they were drawn.
    pub(crate) fn all(&self) -> impl Iterator<Item = &Stroke> {
        self.done.iter().chain(self.open.iter())
    }
}

/// How thick the pen is, in pixels of the picture: a hundred and sixtieth of its longer side, so that a mark shows as much on a screenshot of a Retina screen as on a picture
/// of some hundreds of pixels (about four points when the picture is fitted), and never under 3 pixels or over 32.
pub(crate) fn pen_width(pixels: (u32, u32)) -> f32 {
    (pixels.0.max(pixels.1) as f32 / 160.0).clamp(3.0, 32.0)
}

// ---- where the pointer is on the picture ---------------------------------------------------------------------------------

/// The point of the picture (in its pixels, from its top left corner) that lies at `from_middle`, which is where the pointer is in points from the middle of the area: what
/// `Frame` and `Place` say of how large the picture is and where its middle is.
pub(crate) fn at_picture(frame: Frame, place: Place, from_middle: (f32, f32)) -> (f32, f32) {
    let place = frame.reached(place);
    let scale = frame.scale(place).max(f32::MIN_POSITIVE);
    ((from_middle.0 - place.shift.0) / scale + frame.pixels.0 as f32 / 2.0, (from_middle.1 - place.shift.1) / scale + frame.pixels.1 as f32 / 2.0)
}

/// Whether a point (in pixels of the picture) is on the picture.
pub(crate) fn on_picture(pixels: (u32, u32), at: (f32, f32)) -> bool {
    at.0 >= 0.0 && at.1 >= 0.0 && at.0 <= pixels.0 as f32 && at.1 <= pixels.1 as f32
}

/// A point brought onto the picture: a stroke that goes off its edge goes on along the edge.
pub(crate) fn kept_on(pixels: (u32, u32), at: (f32, f32)) -> (f32, f32) {
    (at.0.clamp(0.0, pixels.0 as f32), at.1.clamp(0.0, pixels.1 as f32))
}

// ---- the pixels ------------------------------------------------------------------------------------------------------------

/// Lays the marks over `bgra`, the pixels of a picture of `size` as the graphics card holds them (blue, green, red, alpha, not premultiplied: how `Image::to_image_data` leaves a
/// picture that is read). A mark is the path of its points drawn with a round pen of `pen_width`, its edge one pixel soft.
pub(crate) fn burn(bgra: &mut [u8], size: (u32, u32), marks: &Marks) {
    if bgra.len() < size.0 as usize * size.1 as usize * 4 {
        return;
    }
    let radius = pen_width(size) / 2.0;
    for stroke in marks.all() {
        match stroke.points.as_slice() {
            [] => {}
            [only] => lay(bgra, size, *only, *only, radius),
            points => {
                for pair in points.windows(2) {
                    lay(bgra, size, pair[0], pair[1], radius);
                }
            }
        }
    }
}

/// One piece of a mark: the pen's disc carried from `from` to `to`.
fn lay(bgra: &mut [u8], (width, height): (u32, u32), from: (f32, f32), to: (f32, f32), radius: f32) {
    let reach = radius + 1.0;
    let first = |value: f32, most: u32| (value - reach).floor().clamp(0.0, most as f32) as usize;
    let last = |value: f32, most: u32| ((value + reach).ceil().clamp(0.0, most as f32) as usize).min(most as usize);
    let (x0, x1) = (first(from.0.min(to.0), width), last(from.0.max(to.0), width));
    let (y0, y1) = (first(from.1.min(to.1), height), last(from.1.max(to.1), height));
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length_squared = dx * dx + dy * dy;
    for y in y0..y1 {
        for x in x0..x1 {
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let along = if length_squared <= f32::EPSILON { 0.0 } else { (((cx - from.0) * dx + (cy - from.1) * dy) / length_squared).clamp(0.0, 1.0) };
            let (off_x, off_y) = (from.0 + along * dx - cx, from.1 + along * dy - cy);
            let coverage = (radius + 0.5 - off_x.hypot(off_y)).clamp(0.0, 1.0);
            if coverage > 0.0 {
                let at = (y * width as usize + x) * 4;
                over(&mut bgra[at..at + 4], coverage);
            }
        }
    }
}

/// The ink over one pixel, by how much of the pixel it covers (alpha compositing of an opaque colour, the pixel's own alpha counted).
fn over(pixel: &mut [u8], coverage: f32) {
    let below = f32::from(pixel[3]) / 255.0;
    let alpha = coverage + below * (1.0 - coverage);
    let mix = |ink: u8, under: u8| ((f32::from(ink) * coverage + f32::from(under) * below * (1.0 - coverage)) / alpha).round().clamp(0.0, 255.0) as u8;
    pixel[0] = mix(INK[2], pixel[0]);
    pixel[1] = mix(INK[1], pixel[1]);
    pixel[2] = mix(INK[0], pixel[2]);
    pixel[3] = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
}

/// The picture with its marks burnt in, as a PNG: `bgra` as `burn` has it.
pub(crate) fn marked_png(bgra: &[u8], size: (u32, u32), marks: &Marks) -> Result<Vec<u8>, String> {
    if bgra.len() != size.0 as usize * size.1 as usize * 4 || size.0 == 0 || size.1 == 0 {
        return Err(tr!("This picture cannot be drawn on.").to_string());
    }
    let mut pixels = bgra.to_vec();
    burn(&mut pixels, size, marks);
    // A PNG is red, green, blue, alpha.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let image = image::RgbaImage::from_raw(size.0, size.1, pixels).ok_or_else(|| tr!("This picture cannot be drawn on.").to_string())?;
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).map_err(|_| tr!("The marked picture could not be made.").to_string())?;
    Ok(png.into_inner())
}

/// The marked copy of a picture that the sheet shows, kept as a pasted picture is (`keep_picture`): its path. Off the thread that draws.
fn keep_marked(image: &RenderImage, marks: &Marks) -> Result<PathBuf, String> {
    let size = image.size(0);
    let bytes = image.as_bytes(0).ok_or_else(|| tr!("This picture cannot be drawn on.").to_string())?;
    let png = marked_png(bytes, (u32::from(size.width), u32::from(size.height)), marks)?;
    keep_picture(&Picture { bytes: png, extension: "png" }, &pasted_dir()).map_err(|error| tr_f!("The marked picture was not kept: {}", crate::io_words::why(&error)))
}

// ---- the sheet -------------------------------------------------------------------------------------------------------------

/// What the sheet keeps while it is for drawing: the marks, whether a stroke is being drawn, whether the copy is being made, and why one was not made.
#[derive(Default)]
pub(super) struct Pen {
    pub(super) marks: Marks,
    down: bool,
    saving: bool,
    problem: Option<String>,
}

impl PictureViewer {
    /// A sheet of this picture that is for drawing on it: the pencil of a thumbnail in the field opens it.
    pub fn for_marking(picture: ThreadPicture, theme: Theme, back_to: Option<FocusHandle>, cx: &mut Context<Self>) -> Self {
        let mut viewer = PictureViewer::new(picture, theme, back_to, cx);
        viewer.marking = Some(Pen::default());
        viewer
    }

    /// What a script reads of the marks, as a line of its own under the sheet's: how many strokes there are, and whether the copy is being made. `None` for a sheet that is not for drawing.
    pub(super) fn marks_said(&self) -> Option<String> {
        self.marking.as_ref().map(|pen| format!("picture viewer marks: {} saving {}\n", pen.marks.count(), pen.saving))
    }

    /// The point of the picture that the pointer is on, for a sheet that shows it.
    pub(super) fn point_under(&self, at: gpui_kit::Point<Pixels>) -> Option<((f32, f32), (u32, u32))> {
        let frame = self.frame()?;
        Some((at_picture(frame, self.place, self.offset_from_middle(at)), frame.pixels))
    }

    /// A press of the left button: the pen goes down where the picture is. A press beside the picture draws nothing.
    pub(super) fn pen_press(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some((at, pixels)) = self.point_under(event.position) else { return };
        let Some(pen) = self.marking.as_mut() else { return };
        if pen.saving || !on_picture(pixels, at) {
            return;
        }
        pen.problem = None;
        pen.marks.begin(at);
        pen.down = pen.marks.count() > 0;
        cx.notify();
    }

    /// The pointer moves with the button down: the stroke goes on, along the edge where the pointer leaves the picture. The button let go somewhere else ends it.
    pub(super) fn pen_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.marking.as_ref().is_some_and(|pen| pen.down) {
            return;
        }
        if event.pressed_button != Some(gpui_kit::MouseButton::Left) {
            self.pen_release(cx);
            return;
        }
        let Some((at, pixels)) = self.point_under(event.position) else { return };
        if let Some(pen) = self.marking.as_mut() {
            pen.marks.extend(kept_on(pixels, at));
            cx.notify();
        }
    }

    pub(super) fn pen_release(&mut self, cx: &mut Context<Self>) {
        if let Some(pen) = self.marking.as_mut()
            && pen.down
        {
            pen.down = false;
            pen.marks.end();
            cx.notify();
        }
    }

    /// Takes the last stroke back.
    pub(super) fn undo_mark(&mut self, cx: &mut Context<Self>) {
        if let Some(pen) = self.marking.as_mut()
            && !pen.saving
            && pen.marks.undo()
        {
            pen.down = false;
            pen.problem = None;
            cx.notify();
        }
    }

    /// Takes every stroke back.
    pub(super) fn clear_marks(&mut self, cx: &mut Context<Self>) {
        if let Some(pen) = self.marking.as_mut()
            && !pen.saving
            && !pen.marks.is_empty()
        {
            pen.down = false;
            pen.problem = None;
            pen.marks.clear();
            cx.notify();
        }
    }

    /// `Done`: the marks are burnt into a copy of the picture, off the thread that draws, and the window is told where the copy is (`Marked`), which puts it where the picture was;
    /// then the sheet goes. Nothing drawn is no copy: the sheet only goes. A copy that could not be made is said in the bar and the marks stay, to be tried again.
    pub(super) fn finish_marks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pen) = self.marking.as_mut() else { return };
        if pen.saving {
            return;
        }
        pen.down = false;
        pen.marks.end();
        if pen.marks.is_empty() {
            self.close(window, cx);
            return;
        }
        let Load::Ready { image, pixels, .. } = &self.load else { return };
        let size = image.size(0);
        if (u32::from(size.width), u32::from(size.height)) != *pixels {
            // A picture that the reader turned (its own note of how it is held) is not the picture that the header describes: the marks would be laid where it is not.
            pen.problem = Some(tr!("This picture cannot be drawn on.").to_string());
            cx.notify();
            return;
        }
        let (image, marks) = (image.clone(), pen.marks.clone());
        pen.saving = true;
        pen.problem = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let made = cx.background_executor().spawn(async move { keep_marked(&image, &marks) }).await;
            this.update_in(cx, |this, window, cx| match made {
                Ok(path) => {
                    cx.emit(Marked(path));
                    this.close(window, cx);
                }
                Err(words) => {
                    if let Some(pen) = this.marking.as_mut() {
                        pen.saving = false;
                        pen.problem = Some(words);
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The keys that a sheet for drawing has besides the zoom and the pan: Command and Z (Control and Z on a PC, where the Windows key is the system's own: `windows::secondary_alone`) take the
    /// last stroke back, Return is Done. Whether the key was one of them.
    pub(super) fn marking_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.marking.is_none() {
            return false;
        }
        let (key, modifiers) = (event.keystroke.key.as_str(), event.keystroke.modifiers);
        match key {
            "z" if crate::keymap::windows::secondary_alone(&modifiers) => self.undo_mark(cx),
            "enter" if !modifiers.platform && !modifiers.control && !modifiers.alt => self.finish_marks(window, cx),
            _ => return false,
        }
        true
    }

    /// The controls that a sheet for drawing has in its bar, before the close button (which is `Cancel` there): why the copy was not made, Undo, Clear and Done.
    pub(super) fn marking_controls(&self, theme: Theme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(pen) = &self.marking else { return Vec::new() };
        let this = cx.entity();
        let (empty, saving) = (pen.marks.is_empty(), pen.saving);
        let problem = pen.problem.clone().map(|words| {
            crate::probe::named(div().flex_none().max_w(px(260.0)).truncate().text_size(px(THREAD_META)).text_color(theme.danger).child(SharedString::from(words)), || "viewer-mark-problem".to_string())
                .into_any_element()
        });
        let button = |id: &'static str, icon: &'static str, tip: &'static str, then: fn(&mut PictureViewer, &mut Context<PictureViewer>)| {
            let this = this.clone();
            crate::probe::named(
                crate::controls::icon_button(id, icon, theme).tip(tip, None).disabled(empty || saving).on_click(move |_: &ClickEvent, _, cx| this.update(cx, then)),
                move || id.to_string(),
            )
            .into_any_element()
        };
        let done = {
            let this = this.clone();
            crate::probe::named(
                crate::controls::chip("viewer-mark-done", if saving { tr!("Keeping\u{2026}") } else { tr!("Done") }, theme)
                    .icon(assets::CHECK)
                    .bright(true)
                    .on_click(move |_: &ClickEvent, window, cx| this.update(cx, |this, cx| this.finish_marks(window, cx))),
                || "viewer-mark-done".to_string(),
            )
            .into_any_element()
        };
        problem
            .into_iter()
            .chain([button("viewer-mark-undo", assets::UNDO, tr!("Undo"), |this, cx| this.undo_mark(cx)), button("viewer-mark-clear", assets::TRASH, tr!("Clear marks"), |this, cx| this.clear_marks(cx)), done])
            .collect()
    }
}

/// Paints the marks over the picture as it stands on the screen: `origin` is the window's point of the picture's top left corner, `scale` how many points a pixel of the
/// picture is, `clip` the part of the window that the picture is shown in. A stroke is a path with a round dot at each end, which is what a single click leaves.
pub(super) fn paint(marks: &Marks, pixels: (u32, u32), origin: (f32, f32), scale: f32, clip: gpui_kit::Bounds<Pixels>, window: &mut Window) {
    let ink = gpui_kit::Hsla::from(gpui_kit::rgb(u32::from(INK[0]) << 16 | u32::from(INK[1]) << 8 | u32::from(INK[2])));
    let width = (pen_width(pixels) * scale).max(1.0);
    let place = |(x, y): (f32, f32)| point(px(origin.0 + x * scale), px(origin.1 + y * scale));
    window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
        let dot = |window: &mut Window, at: (f32, f32)| {
            let middle = place(at);
            let radius = px(width / 2.0);
            let bounds = gpui_kit::Bounds::new(point(middle.x - radius, middle.y - radius), gpui_kit::size(radius * 2.0, radius * 2.0));
            window.paint_quad(fill(bounds, ink).corner_radii(gpui_kit::Corners::all(radius)));
        };
        for stroke in marks.all() {
            let (Some(first), Some(last)) = (stroke.points.first(), stroke.points.last()) else { continue };
            dot(window, *first);
            if stroke.points.len() > 1 {
                dot(window, *last);
                let mut path = PathBuilder::stroke(px(width));
                for (at, mark) in stroke.points.iter().enumerate() {
                    if at == 0 {
                        path.move_to(place(*mark));
                    } else {
                        path.line_to(place(*mark));
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, ink);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(pixels: (u32, u32), area: (f32, f32)) -> Frame {
        Frame { area, ratio: 1.0, pixels }
    }

    /// A picture of this size that is one colour all over, as BGRA.
    fn flat(size: (u32, u32), bgra: [u8; 4]) -> Vec<u8> {
        (0..size.0 * size.1).flat_map(|_| bgra).collect()
    }

    fn at(bgra: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
        let from = (y * width + x) as usize * 4;
        [bgra[from], bgra[from + 1], bgra[from + 2], bgra[from + 3]]
    }

    fn stroke(from: (f32, f32), to: (f32, f32)) -> Marks {
        let mut marks = Marks::default();
        marks.begin(from);
        marks.extend(to);
        marks.end();
        marks
    }

    #[test]
    fn a_point_of_the_screen_is_a_point_of_the_picture_whatever_the_zoom_and_the_place_and_back_again_to_the_same_point() {
        let f = frame((1600, 1000), (800.0, 456.0));
        // Fitted, the middle of the area is the middle of the picture, and a point right of it is that far right in pixels, over the scale.
        assert_eq!(at_picture(f, Place::FIT, (0.0, 0.0)), (800.0, 500.0));
        let scale = f.fit();
        let (x, y) = at_picture(f, Place::FIT, (100.0, -40.0));
        assert!((x - (800.0 + 100.0 / scale)).abs() < 1e-3 && (y - (500.0 - 40.0 / scale)).abs() < 1e-3, "{x} {y}");
        // Zoomed about a point and pushed aside: the point under the pointer is the same point of the picture before and after the zoom.
        let about = (120.0, 30.0);
        let before = at_picture(f, Place::FIT, about);
        let zoomed = f.zoomed(Place::FIT, 3.0, about);
        let after = at_picture(f, zoomed, about);
        assert!((before.0 - after.0).abs() < 0.05 && (before.1 - after.1).abs() < 0.05, "{before:?} {after:?}");
        // A picture that is smaller than the area is held in the middle however far it was pushed, and the point is read where it is drawn.
        let small = frame((200, 100), (800.0, 456.0));
        let pushed = Place { zoom: Some(1.0), shift: (9_999.0, 9_999.0) };
        assert_eq!(at_picture(small, pushed, (0.0, 0.0)), (100.0, 50.0));
    }

    #[test]
    fn a_stroke_has_a_point_only_where_the_pen_went_and_is_taken_back_by_the_stroke() {
        let mut marks = Marks::default();
        assert!(marks.is_empty() && !marks.undo(), "nothing to take back");
        marks.begin((10.0, 10.0));
        marks.extend((10.2, 10.1));
        marks.extend((14.0, 10.0));
        marks.extend((14.0, 10.0));
        assert_eq!(marks.all().next().unwrap().points, vec![(10.0, 10.0), (14.0, 10.0)], "a move of less than the step makes no point");
        assert_eq!(marks.count(), 1, "the stroke that is being drawn counts");
        marks.end();
        marks.begin((1.0, 1.0));
        marks.end();
        assert_eq!(marks.count(), 2, "a click is a stroke of one point: a dot");
        assert!(marks.undo());
        assert_eq!(marks.all().next().unwrap().points.len(), 2, "the dot went, and the line stays");
        assert!(marks.undo() && marks.is_empty());
        marks.begin((2.0, 2.0));
        marks.end();
        marks.begin((3.0, 3.0));
        marks.clear();
        assert!(marks.is_empty(), "clear takes the open stroke too");
        marks.extend((9.0, 9.0));
        assert!(marks.is_empty(), "a pointer that moves with no stroke open draws nothing");
    }

    #[test]
    fn a_picture_takes_only_so_many_strokes_and_a_stroke_only_so_many_points() {
        let mut marks = Marks::default();
        for at in 0..MOST_MARKS + 20 {
            marks.begin((at as f32, 0.0));
            marks.end();
        }
        assert_eq!(marks.count(), MOST_MARKS);
        let mut long = Marks::default();
        long.begin((0.0, 0.0));
        for step in 1..MOST_POINTS + 50 {
            long.extend((step as f32, 0.0));
        }
        assert_eq!(long.all().next().unwrap().points.len(), MOST_POINTS);
    }

    #[test]
    fn a_pen_is_thick_by_the_picture_but_never_a_hair_and_never_a_brush() {
        assert_eq!(pen_width((10, 10)), 3.0);
        assert_eq!(pen_width((1600, 1000)), 10.0);
        assert_eq!(pen_width((8192, 8192)), 32.0);
        assert!(on_picture((100, 50), (0.0, 50.0)) && !on_picture((100, 50), (100.5, 10.0)) && !on_picture((100, 50), (-1.0, 10.0)));
        assert_eq!(kept_on((100, 50), (130.0, -4.0)), (100.0, 0.0));
    }

    #[test]
    fn a_mark_is_ink_where_the_pen_went_soft_at_its_edge_and_the_picture_everywhere_else() {
        let size = (40, 20);
        let mut picture = flat(size, [10, 20, 30, 255]);
        // From x 8 to x 30 along the line y 10: the pen is 3 pixels thick (the least), a radius of 1.5.
        burn(&mut picture, size, &stroke((8.0, 10.0), (30.0, 10.0)));
        assert_eq!(at(&picture, 40, 20, 9), [INK[2], INK[1], INK[0], 255], "the middle of the line is ink (blue, green, red)");
        assert_eq!(at(&picture, 40, 20, 10), [INK[2], INK[1], INK[0], 255]);
        assert_eq!(at(&picture, 40, 20, 5), [10, 20, 30, 255], "a pixel far from the line is the picture's");
        assert_eq!(at(&picture, 40, 2, 10), [10, 20, 30, 255], "and so is one that is past the end of it");
        let rim = at(&picture, 40, 20, 11);
        assert!(rim[2] > 30 && rim[2] < INK[0], "the edge is a mix of the ink and the picture: {rim:?}");
        assert_eq!(rim[3], 255, "an opaque picture stays opaque");
        // A click is a round dot of the pen's width.
        let mut dotted = flat(size, [0, 0, 0, 255]);
        let mut marks = Marks::default();
        marks.begin((20.0, 10.0));
        marks.end();
        burn(&mut dotted, size, &marks);
        assert_eq!(at(&dotted, 40, 20, 10), [INK[2], INK[1], INK[0], 255]);
        assert_eq!(at(&dotted, 40, 25, 10), [0, 0, 0, 255]);
        // A picture that has holes in it is as opaque as the ink where the ink is, and as clear as it was beside it.
        let mut clear = flat(size, [0, 0, 0, 0]);
        burn(&mut clear, size, &stroke((8.0, 10.0), (30.0, 10.0)));
        assert_eq!(at(&clear, 40, 20, 9), [INK[2], INK[1], INK[0], 255]);
        assert_eq!(at(&clear, 40, 20, 3), [0, 0, 0, 0]);
        // Pixels that are not there for a picture of this size are not written past.
        let mut short = vec![9u8; 8];
        burn(&mut short, size, &stroke((1.0, 1.0), (3.0, 3.0)));
        assert_eq!(short, vec![9u8; 8]);
    }

    #[test]
    fn a_mark_that_goes_past_the_edge_of_the_picture_is_cut_there_and_writes_nothing_outside() {
        let size = (16, 16);
        let mut picture = flat(size, [200, 200, 200, 255]);
        burn(&mut picture, size, &stroke((-30.0, 8.0), (60.0, 8.0)));
        assert_eq!(at(&picture, 16, 0, 8), [INK[2], INK[1], INK[0], 255]);
        assert_eq!(at(&picture, 16, 15, 8), [INK[2], INK[1], INK[0], 255]);
        assert_eq!(picture.len(), 16 * 16 * 4);
    }

    #[test]
    fn the_marked_picture_is_a_png_of_the_same_size_with_the_colours_in_their_places() {
        let size = (24, 12);
        let mut bgra = flat(size, [10, 20, 30, 255]);
        // Pixel (0, 0) is told apart from the rest: blue 1, green 2, red 3.
        bgra[..4].copy_from_slice(&[1, 2, 3, 255]);
        let png = marked_png(&bgra, size, &stroke((8.0, 6.0), (20.0, 6.0))).expect("a PNG");
        let read = image::load_from_memory_with_format(&png, image::ImageFormat::Png).expect("it reads back").into_rgba8();
        assert_eq!((read.width(), read.height()), size);
        assert_eq!(read.get_pixel(0, 0).0, [3, 2, 1, 255], "red, green, blue: the order of a PNG");
        assert_eq!(read.get_pixel(1, 1).0, [30, 20, 10, 255]);
        assert_eq!(read.get_pixel(14, 6).0, [INK[0], INK[1], INK[2], 255], "the mark is in it");
        // Pixels that do not make the size it is told are no picture.
        assert!(marked_png(&bgra[..40], size, &Marks::default()).is_err());
        assert!(marked_png(&[], (0, 0), &Marks::default()).is_err());
    }
}
