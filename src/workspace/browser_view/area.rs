//! The Area button of the browser: a rectangle is dragged over the page, and the part of the picture that it covers goes to the agent
//! as a PNG, with the address of the page and what its console said. What is here is arithmetic on points and pixels and the words of
//! the message and which page the part is said to be of, so that it can be tested without a window; the mouse, the frame drawn over the
//! page and the delivery are in `browser_view`.

use super::*;
use crate::browser::stream;
use std::path::{Path, PathBuf};

/// A live stream chooses its recipient on release. A frozen page keeps the choice from the initial press,
/// including the absence of a Thread, even if a different Thread becomes active before the drag ends.
pub(super) fn same_destination<T: Eq>(frozen: Option<&Option<T>>, current: &Option<T>) -> bool {
    frozen.is_none_or(|held| held == current)
}

/// The least part of the picture, in pixels each way, that is worth sending: a click that moved a little is not a pick.
const LEAST: u32 = 8;

/// A rectangle: left, top, width, height.
pub(super) type Rect4 = (f32, f32, f32, f32);

/// A part of a picture in its own pixels: left, top, width, height.
pub(super) type Crop = (u32, u32, u32, u32);

/// What the Area button is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Pick {
    /// Not asked for.
    #[default]
    Off,
    /// Asked for: the next drag over the page picks a part of it.
    Armed,
    /// The pointer is down: where it went down and where it is now, in points from the top left of the page's place.
    Dragging { from: (f32, f32), to: (f32, f32) },
}

impl Pick {
    pub(super) fn is_on(self) -> bool {
        self != Pick::Off
    }

    pub(super) fn is_dragging(self) -> bool {
        matches!(self, Pick::Dragging { .. })
    }

    /// The pointer goes down at `at`: a rectangle begins there, when the button was asked for.
    pub(super) fn press(self, at: (f32, f32)) -> Pick {
        match self {
            Pick::Off => Pick::Off,
            Pick::Armed | Pick::Dragging { .. } => Pick::Dragging { from: at, to: at },
        }
    }

    /// The pointer moves to `at`: the rectangle follows it.
    pub(super) fn drag(self, at: (f32, f32)) -> Pick {
        match self {
            Pick::Dragging { from, .. } => Pick::Dragging { from, to: at },
            other => other,
        }
    }

    /// The rectangle that is dragged, whichever way it was dragged.
    pub(super) fn rect(self) -> Option<Rect4> {
        match self {
            Pick::Dragging { from, to } => Some((from.0.min(to.0), from.1.min(to.1), (from.0 - to.0).abs(), (from.1 - to.1).abs())),
            _ => None,
        }
    }
}

/// Where a rectangle that was picked on the page's place is in the pixels of the picture. `place` is the size of the place, and
/// the picture is drawn whole in the middle of it, as large as fits (`stream::fit`): what was picked in the bars at its sides is
/// left off, and so is anything outside the place. `None` when less than `LEAST` pixels are left each way.
pub(super) fn pixels_of(picked: Rect4, place: (f32, f32), pixels: (u32, u32)) -> Option<Crop> {
    let (shown_x, shown_y, shown_w, shown_h) = stream::fit(place, (pixels.0 as f32, pixels.1 as f32));
    if shown_w <= 0.0 || shown_h <= 0.0 {
        return None;
    }
    let left = (picked.0 - shown_x).clamp(0.0, shown_w);
    let top = (picked.1 - shown_y).clamp(0.0, shown_h);
    let right = (picked.0 + picked.2 - shown_x).clamp(0.0, shown_w);
    let bottom = (picked.1 + picked.3 - shown_y).clamp(0.0, shown_h);
    let (scale_x, scale_y) = (pixels.0 as f32 / shown_w, pixels.1 as f32 / shown_h);
    let x0 = ((left * scale_x).floor() as u32).min(pixels.0);
    let y0 = ((top * scale_y).floor() as u32).min(pixels.1);
    let x1 = ((right * scale_x).ceil() as u32).min(pixels.0);
    let y1 = ((bottom * scale_y).ceil() as u32).min(pixels.1);
    let (w, h) = (x1.saturating_sub(x0), y1.saturating_sub(y0));
    (w >= LEAST && h >= LEAST).then_some((x0, y0, w, h))
}

/// The bytes of a part of a picture as a PNG of three channels holds them (red, green, blue), out of a picture of `size` pixels
/// that is held as the window holds pictures (blue, green, red, alpha). `None` when the part is not in the picture.
pub(super) fn crop_rgb(bgra: &[u8], size: (u32, u32), crop: Crop) -> Option<Vec<u8>> {
    let (x, y, w, h) = crop;
    let (width, height) = (size.0 as usize, size.1 as usize);
    let fits = w > 0 && h > 0 && x as usize + w as usize <= width && y as usize + h as usize <= height;
    if !fits || bgra.len() < width * height * 4 {
        return None;
    }
    let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
    for row in y as usize..(y + h) as usize {
        let start = (row * width + x as usize) * 4;
        for pixel in bgra[start..start + w as usize * 4].as_chunks::<4>().0 {
            rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
        }
    }
    Some(rgb)
}

/// Cuts `crop` out of the picture and keeps it as a PNG in the folder of pictures of the browser (the user's alone). What
/// comes back is where the file is and how large the picture is.
pub(super) fn keep(image: &RenderImage, crop: Crop) -> Result<(PathBuf, (u32, u32)), String> {
    let size = image.size(0);
    let (width, height) = (u32::try_from(size.width.0).unwrap_or(0), u32::try_from(size.height.0).unwrap_or(0));
    let bytes = image.as_bytes(0).ok_or("there is no picture of the page")?;
    let rgb = crop_rgb(bytes, (width, height), crop).ok_or("the part is not in the picture")?;
    let png = crate::term_images::encode_uncompressed_png(crop.2, crop.3, 2, &rgb).ok_or("the part is too large to keep")?;
    let path = crate::browser::keep_picture(&png)?;
    Ok((path, (crop.2, crop.3)))
}

/// Whether an address says which page it is: a blank one, or none, does not (the line that `merge_frame_at` draws too).
fn told(url: &str) -> bool {
    !url.is_empty() && url != "about:blank"
}

/// An address without its fragment: a move inside the page (`#section`, the route that a page keeps after a `#`) is not another page, and the browser says the two
/// forms of an address at different moments.
fn page_address(url: &str) -> &str {
    url.split_once('#').map_or(url, |(page, _)| page)
}

/// Whether the page has nothing drawn: no address, and none being loaded. The picture of a page before it is kept but not shown then (`browser_page`), so there is
/// nothing on show to pick a part of.
pub(super) fn blank(at: &At) -> bool {
    !at.loading && !told(&at.url)
}

/// What a part of the picture on show is said to be of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Source {
    pub url: String,
    pub title: String,
    /// Whether what the console has said is of this page: the console is the one of the page that the window holds.
    pub console: bool,
}

/// The page that a part of the picture on show is of. The state of the page runs ahead of its picture: a page that was navigated to, gone back to or brought to the
/// front shows its address (`now`) at once and its first picture later, and until that comes the picture on show is of the page before. The part is said to be of the
/// page that the picture was taken of, as the browser said it with the picture (`shown`), and the console, which is the page that the window holds, is told only of
/// that page. Where either address is not told (a blank page, a picture that came with none) the two are not told apart, and the part is of the page that the window
/// holds.
pub(super) fn source(shown: Option<&At>, now: &At) -> Source {
    match shown {
        Some(shown) if told(&shown.url) && told(&now.url) && (shown.tab, page_address(&shown.url)) != (now.tab, page_address(&now.url)) => {
            Source { url: shown.url.clone(), title: shown.title.clone(), console: false }
        }
        _ => Source { url: now.url.clone(), title: now.title.clone(), console: true },
    }
}

/// Whether the picture on show was taken of the page at `url`, which is what a part of the page that answered is cut from: it was, or neither says which page it is.
pub(super) fn shown_is_of(shown: Option<&At>, url: &str) -> bool {
    shown.is_none_or(|shown| !told(&shown.url) || !told(url) || page_address(&shown.url) == page_address(url))
}

/// What the page is called in the message: its title and its address, as far as there are both. The address goes to an agent as every address of the
/// browser does: without its sign-in, its tokens or the query of its route.
fn page_words(url: &str, title: &str) -> String {
    let url = crate::browser::annotate::safe_url(url);
    match (title.trim().is_empty(), url.trim().is_empty()) {
        (false, false) => format!("\"{}\" ({})", title.trim(), url.trim()),
        (true, false) => url.trim().to_string(),
        (false, true) => format!("\"{}\"", title.trim()),
        (true, true) => String::new(),
    }
}

/// The page's window that a picture is of, in CSS pixels, and the width that the person narrowed it to when they did (a phone's, a tablet's, one they typed): what an agent needs to read
/// the part against the layout that was on the screen, which the picture's own size (in device pixels, of the part alone) does not say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Viewed {
    pub size: (u32, u32),
    pub narrowed_to: Option<u32>,
}

fn screenshot(size: (u32, u32)) -> String {
    format!("Browser screenshot of part of the page ({} x {} px)", size.0, size.1)
}

/// The message that goes to the agent: where the picture of the part is, which page it is of, the size of the page's window when it is known, and the errors the console of the
/// page has said, when it has said any.
pub(super) fn report(path: &Path, size: (u32, u32), url: &str, title: &str, viewed: Option<Viewed>, errors: &[String]) -> String {
    let text = format!("{}: {}", screenshot(size), path.display());
    describe(text, url, title, viewed, errors)
}

/// The Terminal and clipboard still need the path. A Thread can carry the actual pixels beside the page description.
pub(super) fn picked(
    path: PathBuf, size: (u32, u32), url: &str, title: &str, viewed: Option<Viewed>, errors: &[String], recipient: Option<AreaRecipient>,
) -> Handed {
    let words = report(&path, size, url, title, viewed, errors);
    let element = PickedElement {
        words: describe(screenshot(size), url, title, viewed, errors),
        name: format!("{} × {}", size.0, size.1),
        url: crate::browser::annotate::safe_url(url).to_string(),
        picture: Some(ElementShot { path, size }),
    };
    Handed::Area { words, element, recipient }
}

fn describe(mut text: String, url: &str, title: &str, viewed: Option<Viewed>, errors: &[String]) -> String {
    let page = page_words(url, title);
    if !page.is_empty() {
        text.push_str(&format!("\nPage: {page}"));
    }
    if let Some(viewed) = viewed.filter(|viewed| viewed.size.0 > 0 && viewed.size.1 > 0) {
        // The page was laid out in a window of this width and nothing else of a device was set: a resize, and the message says no more of it.
        text.push_str(&format!("\n{}", crate::browser::native::width::viewport_line(viewed.size, viewed.narrowed_to)));
    }
    if let Some(errors) = format_console_errors_for_agent(url, title, errors) {
        text.push_str("\n\n");
        text.push_str(&errors);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frozen_page_cannot_be_redirected_to_a_new_thread() {
        assert!(same_destination(None, &Some(2)));
        assert!(same_destination(Some(&Some(1)), &Some(1)));
        assert!(!same_destination(Some(&Some(1)), &Some(2)));
        assert!(!same_destination(Some(&None), &Some(2)));
        assert!(!same_destination(Some(&Some(1)), &None));
    }

    #[test]
    fn the_rectangle_follows_the_pointer_whichever_way_it_is_dragged() {
        assert_eq!(Pick::Off.press((5.0, 5.0)), Pick::Off, "a press does nothing until the button was asked for");
        let armed = Pick::Armed;
        assert!(armed.is_on() && !armed.is_dragging());
        assert_eq!(armed.rect(), None);
        let down = armed.press((100.0, 80.0));
        assert!(down.is_dragging());
        assert_eq!(down.rect(), Some((100.0, 80.0, 0.0, 0.0)));
        assert_eq!(down.drag((160.0, 120.0)).rect(), Some((100.0, 80.0, 60.0, 40.0)));
        assert_eq!(down.drag((40.0, 30.0)).rect(), Some((40.0, 30.0, 60.0, 50.0)), "dragged up and to the left");
        assert_eq!(Pick::Armed.drag((1.0, 1.0)), Pick::Armed, "a move with nothing down is not a rectangle");
    }

    #[test]
    fn a_picked_rectangle_is_the_pixels_under_it_and_nothing_of_the_bars_round_the_picture() {
        // A picture of the shape of the place fills it: points are pixels halved.
        assert_eq!(pixels_of((100.0, 150.0, 200.0, 150.0), (800.0, 600.0), (400, 300)), Some((50, 75, 100, 75)));
        // A square picture in a wide place has 200 points of bar at each side.
        assert_eq!(pixels_of((0.0, 0.0, 300.0, 100.0), (800.0, 400.0), (400, 400)), Some((0, 0, 100, 100)));
        assert_eq!(pixels_of((0.0, 0.0, 150.0, 400.0), (800.0, 400.0), (400, 400)), None, "only bar was picked");
        // What is picked past the edges of the place is left off.
        assert_eq!(pixels_of((-50.0, -50.0, 1000.0, 1000.0), (800.0, 600.0), (400, 300)), Some((0, 0, 400, 300)));
        // A click that moved a little is not a pick; nor is a place with nothing in it.
        assert_eq!(pixels_of((10.0, 10.0, 5.0, 5.0), (800.0, 600.0), (400, 300)), None);
        assert_eq!(pixels_of((0.0, 0.0, 100.0, 100.0), (0.0, 0.0), (400, 300)), None);
        assert_eq!(pixels_of((0.0, 0.0, 100.0, 100.0), (800.0, 600.0), (0, 0)), None);
    }

    /// A picture of 4 x 3 pixels in which each pixel says where it is: blue is its number, green and red come after it.
    fn picture() -> Vec<u8> {
        let mut bgra = Vec::new();
        for y in 0..3_u8 {
            for x in 0..4_u8 {
                let n = x + 10 * y;
                bgra.extend_from_slice(&[n, 100 + n, 200 + n, 255]);
            }
        }
        bgra
    }

    #[test]
    fn a_part_of_the_picture_comes_out_as_red_green_blue_row_by_row() {
        let rgb = crop_rgb(&picture(), (4, 3), (1, 1, 2, 2)).expect("a part");
        // Pixels 11, 12, 21, 22: red 200 + n, green 100 + n, blue n.
        assert_eq!(rgb, vec![211, 111, 11, 212, 112, 12, 221, 121, 21, 222, 122, 22]);
        assert_eq!(crop_rgb(&picture(), (4, 3), (0, 0, 4, 3)).map(|all| all.len()), Some(36));
        assert_eq!(crop_rgb(&picture(), (4, 3), (3, 0, 2, 1)), None, "past the right edge");
        assert_eq!(crop_rgb(&picture(), (4, 3), (0, 2, 1, 2)), None, "past the bottom");
        assert_eq!(crop_rgb(&picture(), (4, 3), (0, 0, 0, 1)), None, "nothing in it");
        assert_eq!(crop_rgb(&picture()[..20], (4, 3), (0, 0, 1, 1)), None, "the bytes are fewer than the size says");
    }

    #[test]
    fn a_part_becomes_a_png_of_its_own_size() {
        let rgb = crop_rgb(&picture(), (4, 3), (1, 0, 3, 2)).expect("a part");
        let png = crate::term_images::encode_uncompressed_png(3, 2, 2, &rgb).expect("a png");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[16..24], &[0, 0, 0, 3, 0, 0, 0, 2], "the width and the height are in the header");
    }

    // Mended to the new fact: the message also says the size of the page's window (`Viewed`), between the page and the errors, where it is known.
    #[test]
    fn the_message_has_the_file_the_page_the_window_and_the_errors_when_there_are_any() {
        let path = Path::new("/tmp/cursio-browser-501/shot-1.png");
        let plain = report(path, (412, 236), "https://example.com/app", "Demo App", None, &[]);
        assert_eq!(
            plain,
            "Browser screenshot of part of the page (412 x 236 px): /tmp/cursio-browser-501/shot-1.png\nPage: \"Demo App\" (https://example.com/app)"
        );
        let broken = report(path, (412, 236), "https://example.com/app", "", None, &["Uncaught TypeError: bad".to_string()]);
        assert!(broken.starts_with("Browser screenshot of part of the page (412 x 236 px): /tmp/cursio-browser-501/shot-1.png\nPage: https://example.com/app\n\n"));
        assert!(broken.contains("Browser console errors on https://example.com/app (1 error):\n1. Uncaught TypeError: bad"), "{broken}");
        let blank = report(path, (10, 10), "", "", None, &[]);
        assert_eq!(blank, "Browser screenshot of part of the page (10 x 10 px): /tmp/cursio-browser-501/shot-1.png");
    }

    #[test]
    fn the_message_says_the_size_of_the_window_the_page_was_laid_out_in_and_that_it_was_narrowed_only_when_it_was() {
        let path = Path::new("/tmp/cursio-browser-501/shot-2.png");
        let wide = report(path, (412, 236), "https://example.com/app", "", Some(Viewed { size: (1280, 720), narrowed_to: None }), &[]);
        assert_eq!(
            wide,
            "Browser screenshot of part of the page (412 x 236 px): /tmp/cursio-browser-501/shot-2.png\nPage: https://example.com/app\nViewport: 1280 x 720 CSS px"
        );
        let phone = report(path, (390, 200), "", "", Some(Viewed { size: (390, 700), narrowed_to: Some(390) }), &["Uncaught TypeError: bad".to_string()]);
        assert!(phone.contains("\nViewport: 390 x 700 CSS px (the window was narrowed to 390 px)\n\nBrowser console errors"), "the window comes before the errors: {phone}");
        // A window that has no size yet is no window to tell of.
        let none = report(path, (10, 10), "", "", Some(Viewed { size: (0, 0), narrowed_to: None }), &[]);
        assert!(!none.contains("Viewport"), "{none}");
    }

    fn at(tab: usize, url: &str, title: &str) -> At {
        At { tab, url: url.into(), title: title.into(), loading: false }
    }

    #[test]
    fn a_part_is_of_the_page_its_picture_was_taken_of_and_not_of_the_address_that_ran_ahead_of_it() {
        let a = at(1, "https://example.com/a", "Page A");
        let b = at(1, "https://example.com/b", "Page B");
        // The same page: the window's own words are told, the console with them, and a title that came after the picture is the one told.
        let renamed = At { title: "Page A, renamed".into(), ..a.clone() };
        assert_eq!(source(Some(&a), &renamed), Source { url: a.url.clone(), title: "Page A, renamed".into(), console: true });
        // From A to B while the picture of A is on show, and back from B to A while the picture of B is: the part is of the picture's page, and the console is not told of it.
        assert_eq!(source(Some(&a), &b), Source { url: a.url.clone(), title: "Page A".into(), console: false });
        assert_eq!(source(Some(&b), &a), Source { url: b.url.clone(), title: "Page B".into(), console: false });
        // Another tab has come to the front and its picture has not: the picture is of the tab before it, whatever the address.
        assert!(!source(Some(&a), &at(2, "https://example.com/a", "Page A")).console);
        // A move inside the page is no other page.
        assert!(source(Some(&a), &at(1, "https://example.com/a#pricing", "Page A")).console);
        assert!(source(Some(&at(1, "https://example.com/a#pricing", "Page A")), &a).console);
    }

    #[test]
    fn a_part_is_of_the_page_the_window_holds_where_either_address_does_not_say_which_page_it_is() {
        let a = at(1, "https://example.com/a", "Page A");
        let held = Source { url: a.url.clone(), title: "Page A".into(), console: true };
        for shown in [at(1, "", ""), at(1, "about:blank", "Blank")] {
            assert_eq!(source(Some(&shown), &a), held, "a picture that came with the address {:?}", shown.url);
        }
        assert_eq!(source(None, &a), held, "a picture that was not told at all");
        for now in [at(1, "", "Page A"), at(1, "about:blank", "Page A")] {
            assert_eq!(source(Some(&a), &now), Source { url: now.url.clone(), title: "Page A".into(), console: true }, "the page's address is {:?}", now.url);
        }
    }

    #[test]
    fn the_picture_on_show_is_of_the_page_that_answered_when_it_says_so_or_says_nothing() {
        let a = at(1, "https://example.com/a", "Page A");
        assert!(shown_is_of(Some(&a), "https://example.com/a"));
        assert!(shown_is_of(Some(&a), "https://example.com/a#pricing"), "a move inside the page is the page");
        assert!(!shown_is_of(Some(&a), "https://example.com/b"), "the picture of the page before");
        assert!(shown_is_of(Some(&a), ""), "an answer with no address is not told apart");
        assert!(shown_is_of(None, "https://example.com/b"), "a picture that was not told");
        assert!(shown_is_of(Some(&at(1, "about:blank", "")), "https://example.com/b"), "a picture that came with a blank address");
    }

    #[test]
    fn a_page_with_no_address_and_none_loading_has_nothing_on_show() {
        assert!(blank(&at(1, "", "")));
        assert!(blank(&at(1, "about:blank", "")));
        assert!(!blank(&At { loading: true, ..at(1, "about:blank", "") }), "a page that is loading is drawn with the picture it has");
        assert!(!blank(&at(1, "https://example.com/a", "")));
    }
}
