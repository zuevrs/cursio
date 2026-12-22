//! Choosing a part of a picture to comment on: the sheet of the picture (`picture_viewer`) in a third way, opened from the menu of a picture in a Thread. A drag over the picture sets a
//! rectangle, kept in the PICTURE's own pixels so that it is where it was laid at every zoom; when the person is done the part inside it is kept as a picture of its own (a PNG, in the
//! folder of the pasted pictures) and the window is told where it is (`Cropped`), which writes it into the words of the draft at the caret. The picture that it was cut from is never touched.
//!
//! A picture is only pixels: the sheet says so in its bar (`NOTE`), and what goes to the agent is the part and no more. Nothing of what is under the part, no page and no element, is read or
//! sent, because there is none: a part of a screenshot is a part of an image.
//!
//! What a part is and how it is cut are plain functions with tests; the sheet's part (the bar, the drag, the paint) is here too, as methods of the viewer.

use super::markup::{kept_on, on_picture};
use super::*;
use gpui_kit::{ContentMask, KeyDownEvent, MouseDownEvent, MouseMoveEvent, Pixels, Window, fill, point, px};

/// What the sheet tells whoever holds it when the person is done: the chosen part as a picture of its own, a file of this computer.
#[derive(Clone, Debug, PartialEq)]
pub struct Cropped(pub PathBuf);

impl EventEmitter<Cropped> for PictureViewer {}

/// The least that a chosen part is on a side, in pixels of the picture: a click, or a slip of the hand, is no part. A picture that is smaller than this is chosen whole.
pub(crate) const LEAST_SIDE: u32 = 8;

/// What the bar says of the sheet that is for choosing a part: what is chosen is of an image, with no page or element behind it.
pub(super) fn note() -> &'static str {
    tr!("An image: no page or element behind it")
}

/// A part of a picture, in its pixels: its top left corner and its size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

/// The part that two corners make (points of the picture, in either order), held in the picture. None where the corners are not numbers, or the part is less than `LEAST_SIDE` on a side.
pub(crate) fn part_between(pixels: (u32, u32), a: (f32, f32), b: (f32, f32)) -> Option<Part> {
    if pixels.0 == 0 || pixels.1 == 0 || ![a.0, a.1, b.0, b.1].iter().all(|value| value.is_finite()) {
        return None;
    }
    let (a, b) = (kept_on(pixels, a), kept_on(pixels, b));
    let (left, right) = (a.0.min(b.0).floor() as u32, (a.0.max(b.0).ceil() as u32).min(pixels.0));
    let (top, bottom) = (a.1.min(b.1).floor() as u32, (a.1.max(b.1).ceil() as u32).min(pixels.1));
    let (width, height) = (right.saturating_sub(left), bottom.saturating_sub(top));
    (width >= LEAST_SIDE.min(pixels.0) && height >= LEAST_SIDE.min(pixels.1) && width > 0 && height > 0).then_some(Part { x: left, y: top, width, height })
}

/// The part of a picture of `size` pixels (`bgra` as the graphics card holds them: blue, green, red, alpha) as a PNG of its own.
pub(crate) fn cropped_png(bgra: &[u8], size: (u32, u32), part: Part) -> Result<Vec<u8>, String> {
    let wrong = || tr!("This part of the picture cannot be kept.").to_string();
    let (width, height) = size;
    let fits = part.width > 0 && part.height > 0 && part.x.checked_add(part.width).is_some_and(|end| end <= width) && part.y.checked_add(part.height).is_some_and(|end| end <= height);
    if width == 0 || height == 0 || !fits || bgra.len() != width as usize * height as usize * 4 {
        return Err(wrong());
    }
    let mut pixels = Vec::with_capacity(part.width as usize * part.height as usize * 4);
    for row in part.y..part.y + part.height {
        let start = (row as usize * width as usize + part.x as usize) * 4;
        pixels.extend_from_slice(&bgra[start..start + part.width as usize * 4]);
    }
    // A PNG is red, green, blue, alpha.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let image = image::RgbaImage::from_raw(part.width, part.height, pixels).ok_or_else(wrong)?;
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).map_err(|_| tr!("This part of the picture cannot be kept.").to_string())?;
    Ok(png.into_inner())
}

/// The chosen part of the picture that the sheet shows, kept as a pasted picture is (`keep_picture`): its path. Off the thread that draws.
fn keep_cropped(image: &RenderImage, part: Part) -> Result<PathBuf, String> {
    let size = image.size(0);
    let bytes = image.as_bytes(0).ok_or_else(|| tr!("This part of the picture cannot be kept.").to_string())?;
    let png = cropped_png(bytes, (u32::from(size.width), u32::from(size.height)), part)?;
    keep_picture(&Picture { bytes: png, extension: "png" }, &pasted_dir()).map_err(|error| tr_f!("The part was not kept: {}", crate::io_words::why(&error)))
}

// ---- the sheet -------------------------------------------------------------------------------------------------------------

/// What the sheet keeps while it is for choosing a part: the corners (points of the picture) where the pointer went down and where it is, whether it is still down, whether the part is
/// being kept, and why one was not kept.
#[derive(Default)]
pub(super) struct Cut {
    corners: Option<((f32, f32), (f32, f32))>,
    down: bool,
    saving: bool,
    problem: Option<String>,
}

impl Cut {
    /// The corners that the paint draws the rectangle between, if a part is set.
    pub(super) fn corners(&self) -> Option<((f32, f32), (f32, f32))> {
        self.corners
    }
}

impl PictureViewer {
    /// A sheet of this picture for choosing a part of it to comment on: `Comment on a part` of the menu of a picture opens it.
    pub fn for_region(picture: ThreadPicture, theme: Theme, back_to: Option<FocusHandle>, cx: &mut Context<Self>) -> Self {
        let mut viewer = PictureViewer::new(picture, theme, back_to, cx);
        viewer.region = Some(Cut::default());
        viewer
    }

    /// What a script reads of the part: its place and size in the picture's pixels, or `none`, and whether it is being kept. `None` for a sheet that is not for choosing.
    pub(super) fn region_said(&self) -> Option<String> {
        let cut = self.region.as_ref()?;
        let part = match (&self.load, cut.corners) {
            (Load::Ready { pixels, .. }, Some((a, b))) => part_between(*pixels, a, b),
            _ => None,
        };
        let part = part.map_or("none".to_string(), |part| format!("{} {} {} {}", part.x, part.y, part.width, part.height));
        Some(format!("picture viewer region: {part} saving {}\n", cut.saving))
    }

    /// A press of the left button: a new part begins where the picture is. A press beside the picture sets nothing.
    pub(super) fn cut_press(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some((at, pixels)) = self.point_under(event.position) else { return };
        let Some(cut) = self.region.as_mut() else { return };
        if cut.saving || !on_picture(pixels, at) {
            return;
        }
        cut.problem = None;
        cut.corners = Some((at, at));
        cut.down = true;
        cx.notify();
    }

    /// The pointer moves with the button down: the other corner follows it, along the edge where it leaves the picture. The button let go somewhere else ends the part.
    pub(super) fn cut_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.region.as_ref().is_some_and(|cut| cut.down) {
            return;
        }
        if event.pressed_button != Some(gpui_kit::MouseButton::Left) {
            self.cut_release(cx);
            return;
        }
        let Some((at, pixels)) = self.point_under(event.position) else { return };
        if let Some(cut) = self.region.as_mut()
            && let Some((from, _)) = cut.corners
        {
            cut.corners = Some((from, kept_on(pixels, at)));
            cx.notify();
        }
    }

    pub(super) fn cut_release(&mut self, cx: &mut Context<Self>) {
        if let Some(cut) = self.region.as_mut()
            && cut.down
        {
            cut.down = false;
            cx.notify();
        }
    }

    /// `Clear`: the part is taken back, to choose another.
    pub(super) fn clear_region(&mut self, cx: &mut Context<Self>) {
        if let Some(cut) = self.region.as_mut()
            && !cut.saving
            && cut.corners.is_some()
        {
            cut.corners = None;
            cut.down = false;
            cut.problem = None;
            cx.notify();
        }
    }

    /// `Attach`: the part is kept as a picture of its own, off the thread that draws, and the window is told where it is (`Cropped`); then the sheet goes. No part is no picture: the bar says so
    /// and the sheet stays, to choose one. A part that could not be kept is said in the bar and stays chosen, to be tried again.
    pub(super) fn finish_region(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cut) = self.region.as_mut() else { return };
        if cut.saving {
            return;
        }
        cut.down = false;
        let Load::Ready { image, pixels, .. } = &self.load else { return };
        let part = cut.corners.and_then(|(a, b)| part_between(*pixels, a, b));
        let Some(part) = part else {
            cut.problem = Some(tr!("Drag over the part to comment on").to_string());
            cx.notify();
            return;
        };
        let size = image.size(0);
        if (u32::from(size.width), u32::from(size.height)) != *pixels {
            // A picture that the reader turned (its own note of how it is held) is not the picture that the header describes: the part would be where it is not.
            cut.problem = Some(tr!("This part of the picture cannot be kept.").to_string());
            cx.notify();
            return;
        }
        let image = image.clone();
        cut.saving = true;
        cut.problem = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let made = cx.background_executor().spawn(async move { keep_cropped(&image, part) }).await;
            this.update_in(cx, |this, window, cx| match made {
                Ok(path) => {
                    cx.emit(Cropped(path));
                    this.close(window, cx);
                }
                Err(words) => {
                    if let Some(cut) = this.region.as_mut() {
                        cut.saving = false;
                        cut.problem = Some(words);
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The key that a sheet for choosing a part has besides the zoom and the pan: Return is Attach. Whether the key was it.
    pub(super) fn region_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.region.is_none() {
            return false;
        }
        let modifiers = event.keystroke.modifiers;
        if event.keystroke.key == "enter" && !modifiers.platform && !modifiers.control && !modifiers.alt {
            self.finish_region(window, cx);
            return true;
        }
        false
    }

    /// What the bar of a sheet for choosing a part has before the close button (which is `Cancel` there): what the sheet is of, why the part was not kept, Clear and Attach.
    pub(super) fn region_controls(&self, theme: Theme, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(cut) = &self.region else { return Vec::new() };
        let this = cx.entity();
        let (empty, saving) = (cut.corners.is_none(), cut.saving);
        let said = |id: &'static str, words: String, color: gpui_kit::Hsla| crate::probe::named(div().flex_none().max_w(px(260.0)).truncate().text_size(px(THREAD_META)).text_color(color).child(SharedString::from(words)), move || id.to_string()).into_any_element();
        let mut controls = vec![said("viewer-region-note", note().to_string(), dim(theme))];
        if let Some(problem) = cut.problem.clone() {
            controls.push(said("viewer-region-problem", problem, theme.danger));
        }
        let clear = {
            let this = this.clone();
            crate::probe::named(
                crate::controls::icon_button("viewer-region-clear", assets::TRASH, theme)
                    .tip(tr!("Clear the part"), None)
                    .disabled(empty || saving)
                    .on_click(move |_: &ClickEvent, _, cx| this.update(cx, |this, cx| this.clear_region(cx))),
                || "viewer-region-clear".to_string(),
            )
            .into_any_element()
        };
        let attach = crate::probe::named(
            crate::controls::chip("viewer-region-done", if saving { tr!("Keeping\u{2026}") } else { tr!("Attach") }, theme)
                .icon(assets::CHECK)
                .bright(true)
                .on_click(move |_: &ClickEvent, window, cx| this.update(cx, |this, cx| this.finish_region(window, cx))),
            || "viewer-region-done".to_string(),
        )
        .into_any_element();
        controls.extend([clear, attach]);
        controls
    }
}

/// Paints the part over the picture as it stands on the screen: what is outside it is dimmed and its edge is drawn. `origin` is the window's point of the picture's top left corner, `scale` how
/// many points a pixel of the picture is, `clip` the part of the window that the picture is shown in.
pub(super) fn paint(corners: ((f32, f32), (f32, f32)), pixels: (u32, u32), origin: (f32, f32), scale: f32, clip: gpui_kit::Bounds<Pixels>, theme: Theme, window: &mut Window) {
    // accent: transient — the same selection ink marks the drag and its final outline
    let selection = theme.accent;
    let Some(part) = part_between(pixels, corners.0, corners.1) else {
        // A drag that has not gone far enough is shown as the line of a rectangle, so that the pointer is seen to be doing something.
        let (a, b) = corners;
        let (left, top, right, bottom) = (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1));
        let bounds = gpui_kit::Bounds::new(point(px(origin.0 + left * scale), px(origin.1 + top * scale)), gpui_kit::size(px(((right - left) * scale).max(1.0)), px(((bottom - top) * scale).max(1.0))));
        window.with_content_mask(Some(ContentMask { bounds: clip }), |window| window.paint_quad(fill(bounds, selection.opacity(0.25))));
        return;
    };
    let place = |x: f32, y: f32| point(px(origin.0 + x * scale), px(origin.1 + y * scale));
    let (left, top) = (place(part.x as f32, part.y as f32), place((part.x + part.width) as f32, (part.y + part.height) as f32));
    let inside = gpui_kit::Bounds::from_corners(left, top);
    let dim = gpui_kit::Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.5 };
    window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
        // Four bars round the part: above, below, left and right of it, over the whole of the clip.
        let (c0, c1) = (clip.origin, point(clip.origin.x + clip.size.width, clip.origin.y + clip.size.height));
        for bars in [
            gpui_kit::Bounds::from_corners(c0, point(c1.x, inside.origin.y)),
            gpui_kit::Bounds::from_corners(point(c0.x, inside.origin.y + inside.size.height), c1),
            gpui_kit::Bounds::from_corners(point(c0.x, inside.origin.y), point(inside.origin.x, inside.origin.y + inside.size.height)),
            gpui_kit::Bounds::from_corners(point(inside.origin.x + inside.size.width, inside.origin.y), point(c1.x, inside.origin.y + inside.size.height)),
        ] {
            window.paint_quad(fill(bars, dim));
        }
        let edge = px(2.0);
        let outline = gpui_kit::Bounds::new(point(inside.origin.x - edge, inside.origin.y - edge), gpui_kit::size(inside.size.width + edge * 2.0, inside.size.height + edge * 2.0));
        window.paint_quad(gpui_kit::quad(outline, px(0.0), gpui_kit::transparent_black(), edge, selection, gpui_kit::BorderStyle::Solid));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of this size, one colour all over, as BGRA.
    fn flat(size: (u32, u32), bgra: [u8; 4]) -> Vec<u8> {
        (0..size.0 * size.1).flat_map(|_| bgra).collect()
    }

    #[test]
    fn two_corners_make_the_part_whichever_corner_came_first_and_it_is_held_in_the_picture() {
        let size = (100, 60);
        let part = Part { x: 10, y: 20, width: 30, height: 20 };
        assert_eq!(part_between(size, (10.0, 20.0), (40.0, 40.0)), Some(part));
        assert_eq!(part_between(size, (40.0, 40.0), (10.0, 20.0)), Some(part), "from the far corner it is the same part");
        assert_eq!(part_between(size, (40.0, 20.0), (10.0, 40.0)), Some(part), "and from the other two");
        // A fraction of a pixel takes the whole pixel it touches.
        assert_eq!(part_between(size, (10.4, 20.6), (39.2, 39.1)), Some(Part { x: 10, y: 20, width: 30, height: 20 }));
        // A drag that went past the edge stops at the edge.
        assert_eq!(part_between(size, (90.0, 50.0), (400.0, 900.0)), Some(Part { x: 90, y: 50, width: 10, height: 10 }));
        assert_eq!(part_between(size, (-50.0, -50.0), (30.0, 30.0)), Some(Part { x: 0, y: 0, width: 30, height: 30 }));
    }

    #[test]
    fn a_click_or_a_sliver_is_no_part_and_a_small_picture_is_chosen_whole() {
        let size = (100, 60);
        assert_eq!(part_between(size, (20.0, 20.0), (20.0, 20.0)), None, "a click");
        assert_eq!(part_between(size, (20.0, 20.0), (60.0, 24.0)), None, "four pixels high is a slip of the hand");
        assert_eq!(part_between(size, (20.0, 20.0), (27.0, 50.0)), None, "and so is seven wide");
        assert!(part_between(size, (20.0, 20.0), (28.0, 28.0)).is_some(), "eight on a side is a part");
        assert_eq!(part_between((5, 5), (0.0, 0.0), (5.0, 5.0)), Some(Part { x: 0, y: 0, width: 5, height: 5 }), "a picture smaller than the least is chosen whole");
        assert_eq!(part_between((0, 0), (0.0, 0.0), (5.0, 5.0)), None);
        assert_eq!(part_between(size, (f32::NAN, 0.0), (20.0, 20.0)), None, "a corner that is no number is no corner");
        assert_eq!(part_between(size, (0.0, 0.0), (f32::INFINITY, 20.0)), None);
    }

    #[test]
    fn the_part_is_a_png_of_its_own_size_with_the_pixels_of_that_part_and_the_colours_in_their_places() {
        let size = (20, 10);
        let mut bgra = flat(size, [10, 20, 30, 255]);
        // The pixel at (5, 3) is told apart: blue 1, green 2, red 3.
        let at = (3 * 20 + 5) * 4;
        bgra[at..at + 4].copy_from_slice(&[1, 2, 3, 255]);
        let png = cropped_png(&bgra, size, Part { x: 4, y: 2, width: 8, height: 6 }).expect("a PNG");
        let read = image::load_from_memory_with_format(&png, image::ImageFormat::Png).expect("it reads back").into_rgba8();
        assert_eq!((read.width(), read.height()), (8, 6));
        assert_eq!(read.get_pixel(1, 1).0, [3, 2, 1, 255], "red, green, blue: the order of a PNG, and the pixel that was at (5, 3) is at (1, 1)");
        assert_eq!(read.get_pixel(0, 0).0, [30, 20, 10, 255]);
        assert_eq!(read.get_pixel(7, 5).0, [30, 20, 10, 255]);
    }

    #[test]
    fn a_part_that_is_not_in_the_picture_or_a_picture_that_is_not_its_size_makes_nothing() {
        let size = (20, 10);
        let bgra = flat(size, [0, 0, 0, 255]);
        assert!(cropped_png(&bgra, size, Part { x: 15, y: 0, width: 8, height: 4 }).is_err(), "past the right edge");
        assert!(cropped_png(&bgra, size, Part { x: 0, y: 8, width: 4, height: 4 }).is_err(), "past the bottom");
        assert!(cropped_png(&bgra, size, Part { x: 0, y: 0, width: 0, height: 4 }).is_err(), "nothing wide");
        assert!(cropped_png(&bgra, size, Part { x: u32::MAX, y: 0, width: 8, height: 4 }).is_err(), "a corner that overflows");
        assert!(cropped_png(&bgra[..40], size, Part { x: 0, y: 0, width: 8, height: 4 }).is_err(), "pixels that are not the size");
        assert!(cropped_png(&[], (0, 0), Part { x: 0, y: 0, width: 1, height: 1 }).is_err());
    }
}
