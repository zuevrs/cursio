//! A diagram as a picture to keep (b3398): `Expand` in the head of its card opens the whole diagram in the viewer of pictures, where it can be zoomed and moved, and the line `Copy diagram
//! as image` of the menu of the message puts it on the clipboard.
//!
//! A diagram is drawn from its SVG, and what the viewer and the clipboard take is pixels, so the SVG is drawn again at twice its size (sharp where the viewer zooms in and where a document
//! scales it down) and kept as a PNG. That is done off the thread that draws the window: a large diagram takes a moment, and the window does not wait for it.

use super::picture_menu::ThreadPicture;
use super::picture_viewer::{MOST_PIXELS, MOST_SIDE};
use super::visual::Figure;
use super::*;
use gpui_kit::{Image, ImageFormat};

/// How large the renderer is asked to draw a drawing of `size` points. The renderer draws at twice the size that it is asked for (its own smoothing), so a scale of one is two pixels for each
/// point, which keeps a drawing sharp where the viewer zooms in. The viewer shows no picture of more than `MOST_SIDE` a side or `MOST_PIXELS` in all, so a drawing that would be more than that
/// is drawn at the scale that fits, a hair under it for the rounding.
fn scale_for(size: (f32, f32)) -> f32 {
    let (width, height) = (size.0.max(1.0), size.1.max(1.0));
    let by_side = MOST_SIDE as f32 / 2.0 / width.max(height);
    let by_pixels = (MOST_PIXELS as f32 / (4.0 * width * height)).sqrt();
    let fits = by_side.min(by_pixels);
    if fits >= 1.0 { 1.0 } else { fits * 0.99 }
}

/// The PNG of a drawing: its SVG drawn at twice the size that it has (`size`, in points), as far as the viewer can show it, with the colours as a PNG keeps them. None where the SVG cannot be
/// drawn or the picture cannot be kept.
pub(super) fn png_of(svg: &str, size: (f32, f32), renderer: &gpui_kit::SvgRenderer) -> Option<Vec<u8>> {
    // The renderer panics on a few shapes that nobody draws, and this is done on a thread of GPUI's, where a panic ends the app: such a drawing is not made into a picture.
    let drawn = crate::window_log::catch_quietly(std::panic::AssertUnwindSafe(|| renderer.render_single_frame(svg.as_bytes(), scale_for(size)))).ok()?.ok()?;
    let side = drawn.size(0);
    let (width, height) = (u32::try_from(side.width.0).ok()?, u32::try_from(side.height.0).ok()?);
    let pixels = drawn.as_bytes(0)?;
    // The renderer gives blue, green, red and alpha with each colour already multiplied by the alpha; a PNG has red, green, blue and alpha as they are.
    let mut straight = Vec::with_capacity(pixels.len());
    for pixel in pixels.as_chunks::<4>().0 {
        let alpha = u32::from(pixel[3]);
        let unmultiplied = |part: u8| (u32::from(part) * 255 + alpha / 2).checked_div(alpha).map_or(0, |value| value.min(255) as u8);
        straight.extend_from_slice(&[unmultiplied(pixel[2]), unmultiplied(pixel[1]), unmultiplied(pixel[0]), pixel[3]]);
    }
    let buffer = image::RgbaImage::from_raw(width, height, straight)?;
    let mut png = std::io::Cursor::new(Vec::new());
    buffer.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

/// The diagram as a picture of the Thread, for the viewer and for a file that is saved from it.
fn picture_of(png: Vec<u8>, words: &str) -> ThreadPicture {
    ThreadPicture::bytes(Arc::new(Image::from_bytes(ImageFormat::Png, png)), words)
}

impl ChatView {
    /// The `Expand` of a diagram's card: its picture is made off the thread that draws and handed to the viewer, which opens over the window (`ChatEvent::ViewPicture`). `words` say what it is, as
    /// the head of the card does. Where the picture cannot be made, the Thread says so.
    pub(super) fn expand_diagram(&mut self, figure: Arc<Figure>, words: String, cx: &mut Context<Self>) {
        let renderer = cx.svg_renderer();
        cx.spawn(async move |this, cx| {
            let made = cx.background_executor().spawn(async move { png_of(&figure.svg, (figure.width, figure.height), &renderer) }).await;
            this.update(cx, |this, cx| match made {
                Some(png) => this.view_picture(picture_of(png, &words), cx),
                None => this.picture_note(tr!("The diagram could not be drawn as a picture").to_string(), cx),
            })
            .ok();
        })
        .detach();
    }
}

/// The line `Copy diagram as image` of the menu: the picture is made off the thread that draws and put on the clipboard as an image, and a note in the Thread says where that was not done. `door`
/// is the Thread that the diagram is in.
pub(super) fn copy_diagram(figure: Arc<Figure>, door: WeakEntity<ChatView>, cx: &mut App) {
    let renderer = cx.svg_renderer();
    cx.spawn(async move |cx| {
        let made = cx.background_executor().spawn(async move { png_of(&figure.svg, (figure.width, figure.height), &renderer) }).await;
        match made {
            Some(png) => {
                cx.update(|cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Png, png))));
            }
            None => {
                door.update(cx, |this, cx| this.picture_note(tr!("The diagram was not copied: it could not be drawn as a picture").to_string(), cx)).ok();
            }
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A drawing of 40 by 20 points with a solid half and a see-through half.
    const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20" viewBox="0 0 40 20"><rect x="0" y="0" width="20" height="20" fill="#336699"/></svg>"##;

    fn renderer() -> gpui_kit::SvgRenderer {
        gpui_kit::SvgRenderer::new(Arc::new(()))
    }

    /// The pixels of a PNG as red, green, blue and alpha, with its width and height.
    fn decoded(png: &[u8]) -> (u32, u32, Vec<u8>) {
        let picture = image::load_from_memory_with_format(png, image::ImageFormat::Png).expect("a PNG").to_rgba8();
        (picture.width(), picture.height(), picture.into_raw())
    }

    #[test]
    fn a_drawing_is_kept_as_a_png_with_its_colours_whole_and_its_empty_part_clear() {
        let png = png_of(SVG, (40.0, 20.0), &renderer()).expect("the drawing is drawn");
        assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A], "it is a PNG");
        let (width, height, pixels) = decoded(&png);
        assert!(width > 40 && height > 20 && width == 2 * height, "it is drawn larger than its size in points, in the same proportions: {width} x {height}");
        let at = |x: u32, y: u32| -> [u8; 4] { pixels[((y * width + x) * 4) as usize..][..4].try_into().expect("a pixel") };
        assert_eq!(at(width / 4, height / 2), [0x33, 0x66, 0x99, 0xFF], "the solid part keeps its colour as it was written, not darkened by its alpha");
        assert_eq!(at(3 * width / 4, height / 2)[3], 0, "the part that nothing draws on is clear");
    }

    #[test]
    fn a_drawing_that_cannot_be_read_is_no_picture() {
        assert!(png_of("this is not a drawing", (10.0, 10.0), &renderer()).is_none());
        assert!(png_of("", (0.0, 0.0), &renderer()).is_none());
    }

    #[test]
    fn a_drawing_is_made_at_twice_its_size_unless_the_viewer_could_not_show_that() {
        assert_eq!(scale_for((600.0, 400.0)), 1.0, "an ordinary diagram is sharp at twice its size");
        assert_eq!(scale_for((0.0, 0.0)), 1.0, "a drawing with no size is not a sum that fails");
        let (long_w, long_h) = (6000.0, 100.0);
        let drawn = 2.0 * scale_for((long_w, long_h)) * long_w;
        assert!((1.0..=MOST_SIDE as f32).contains(&drawn), "a long drawing is not wider than the viewer shows: {drawn}");
        let (big_w, big_h) = (4000.0, 4000.0);
        let scale = scale_for((big_w, big_h));
        assert!(scale < 1.0, "a very large drawing is made smaller");
        assert!((2.0 * scale * big_w) * (2.0 * scale * big_h) <= MOST_PIXELS as f32, "and the viewer takes the pixels it comes to");
    }
}
