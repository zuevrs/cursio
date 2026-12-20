//! How wide a page of the Browser is laid out. By default the page has the whole width of the panel; a person who wants to see how it lays itself out in a narrower window asks for a phone's width,
//! a tablet's, or one that they type. It is a width and nothing else: the page keeps its own user agent, its pixel density and its touch, so nothing here is a device and no word of the window says
//! one. The arithmetic is here, where no window is needed to test it: which widths there are, what a typed one means, where a page of a chosen width stands in its card (the person's pages are
//! the system's view, and the card only gives it a narrower rectangle), and how big the agent's browser is told to make its window (the agent's pages are pictures of it).

use crate::browser::stream;

/// A phone's width in CSS pixels: the width of the phones of today (390 and 393) within a hair.
pub const PHONE: u32 = 390;
/// A tablet's, held upright (an iPad mini's).
pub const TABLET: u32 = 768;
/// The narrowest width that can be asked for, and the widest: outside them a page is a sliver or a wall, and the agent's browser would not make its window that size.
pub const LEAST: u32 = 200;
pub const MOST: u32 = 3000;

/// The shortest page's window that is asked of the agent's browser, in CSS pixels, when a narrow width is chosen in a place that is wider than tall.
const SHORTEST: u32 = 120;

/// The width a page is laid out at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PageWidth {
    /// The panel's own: the page has all the room the card gives it.
    #[default]
    Panel,
    Phone,
    Tablet,
    /// A width that was typed, in CSS pixels, between `LEAST` and `MOST` and not a preset's.
    Custom(u32),
}

/// Why a typed width was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Typed {
    Empty,
    NotANumber,
    TooNarrow,
    TooWide,
}

impl PageWidth {
    /// The width in CSS pixels that was chosen; none for the panel's own.
    pub fn css(self) -> Option<u32> {
        match self {
            PageWidth::Panel => None,
            PageWidth::Phone => Some(PHONE),
            PageWidth::Tablet => Some(TABLET),
            PageWidth::Custom(css) => Some(css),
        }
    }

    /// The chosen width of `css` pixels, kept inside what can be asked for: a preset's own width is the preset (so a typed 390 is the phone's and the menu checks the line that says it).
    pub fn chosen(css: u32) -> PageWidth {
        match css {
            PHONE => PageWidth::Phone,
            TABLET => PageWidth::Tablet,
            _ => PageWidth::Custom(css.clamp(LEAST, MOST)),
        }
    }

    /// What a person typed: digits, with or without `px` after them and with spaces round them. A width outside `LEAST..=MOST` is refused and not moved to the nearest, so that what is shown is
    /// what was asked.
    pub fn parse(typed: &str) -> Result<PageWidth, Typed> {
        let text = typed.trim();
        if text.is_empty() {
            return Err(Typed::Empty);
        }
        let lower = text.to_ascii_lowercase();
        let digits = lower.strip_suffix("px").unwrap_or(&lower).trim();
        if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
            return Err(Typed::NotANumber);
        }
        // Past five digits it is not a width of any page, and it would not fit a `u32` for long: it is too wide all the same.
        let Ok(css) = digits.parse::<u32>() else { return Err(Typed::TooWide) };
        match css {
            css if css < LEAST => Err(Typed::TooNarrow),
            css if css > MOST => Err(Typed::TooWide),
            css => Ok(PageWidth::chosen(css)),
        }
    }
}

/// Where a page of a chosen width stands in its card, and how wide its window is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The page's left edge from the card's left, in points.
    pub left: f32,
    /// Its width in points: the card's own for the panel's width and where the width asked for does not fit.
    pub points: f32,
    /// The width of the page's window in CSS pixels, as the frame tells it and not as a page has read it: the width that was asked where the frame has it (`fits`), and else the width that the frame
    /// makes at the zoom it has. A frame is whole points and the system lays the page out at its own pixels, so what a page reads as its `innerWidth` can be a pixel or two from this; only a page's
    /// own reading (`pick.rs`, the agent's browser) is a measure, and a note keeps that and not this.
    pub css: u32,
    /// Whether the page has the width that was asked, to within a point: false only where the card is narrower than that width.
    pub fits: bool,
}

/// The place of a page in a card `card` points wide, for the width chosen and the zoom of the page (the system lays a page out at its frame's width over its zoom, so the frame is the width
/// asked for times the zoom, and the page's own width does not change when the page is zoomed).
pub fn frame(card: f32, width: PageWidth, zoom: f64) -> Frame {
    let card = if card.is_finite() { card.max(0.0) } else { 0.0 };
    let zoom = if zoom.is_finite() && zoom > 0.0 { zoom } else { 1.0 };
    let css_of = |points: f32| (f64::from(points) / zoom).round() as u32;
    let Some(css) = width.css() else {
        return Frame { left: 0.0, points: card, css: css_of(card), fits: true };
    };
    let want = (f64::from(css) * zoom).round() as f32;
    if want >= card.floor() {
        // The card has no room beyond the width (or too little for it): the page has all of it, and the card says that it is narrower than asked. A frame that has the width to within a point is told as
        // that width, as it is with ground at its sides, so that a card growing across that point does not make the same frame one width and then another.
        let fits = want <= card.ceil();
        return Frame { left: 0.0, points: card, css: if fits { css } else { css_of(card) }, fits };
    }
    Frame { left: ((card - want) / 2.0).floor(), points: want, css, fits: true }
}

/// The line that tells an agent the size of the page's window that a picture is of: in CSS pixels, and the width the person narrowed it to when they did. It says a resize and nothing of a device.
pub fn viewport_line(size: (u32, u32), narrowed_to: Option<u32>) -> String {
    let mut line = format!("Viewport: {} x {} CSS px", size.0, size.1);
    if let Some(css) = narrowed_to {
        line.push_str(&format!(" (the window was narrowed to {css} px)"));
    }
    line
}

/// The width that a note of a picture says its window was narrowed to. The choice is told only where the picture is of a window of that very width: the browser aims at a new size a moment after
/// it is asked, and a view that was opened or opened again begins at the panel's own, so the picture on show can be of another window than the one that is chosen now, and a note that said
/// the size of one and the narrowing of the other would tell an agent of two layouts at once.
pub fn narrowing_told(window: (u32, u32), chosen: PageWidth) -> Option<u32> {
    chosen.css().filter(|css| *css == window.0)
}

/// The size, in CSS pixels, that the agent's browser is asked to make its window for a place of `area` points (wide, tall). The panel's own width is the shape of the place
/// (`stream::viewport_for`). A chosen width is that width exactly, as tall as the place when the place is wider than it (the picture then stands whole in the middle, with the ground at its
/// sides), and as tall as keeps the place's shape when the place is narrower (the picture is made smaller to fit it).
pub fn view_size(area: (f32, f32), width: PageWidth) -> (u32, u32) {
    let Some(css) = width.css() else { return stream::viewport_for(area) };
    let (wide, tall) = (area.0.max(1.0), area.1.max(1.0));
    let height = if wide >= css as f32 { tall } else { css as f32 * tall / wide };
    (css, (height.round() as u32).clamp(SHORTEST, stream::AIM_MOST))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browser::native::model::ZOOM_STEPS;

    #[test]
    fn a_typed_width_is_digits_with_or_without_px_and_is_refused_outside_what_can_be_asked() {
        assert_eq!(PageWidth::parse("412"), Ok(PageWidth::Custom(412)));
        assert_eq!(PageWidth::parse("  412 px "), Ok(PageWidth::Custom(412)));
        assert_eq!(PageWidth::parse("412PX"), Ok(PageWidth::Custom(412)));
        assert_eq!(PageWidth::parse("390"), Ok(PageWidth::Phone), "a preset's width typed is the preset");
        assert_eq!(PageWidth::parse("768px"), Ok(PageWidth::Tablet));
        assert_eq!(PageWidth::parse(""), Err(Typed::Empty));
        assert_eq!(PageWidth::parse("   "), Err(Typed::Empty));
        assert_eq!(PageWidth::parse("px"), Err(Typed::NotANumber));
        assert_eq!(PageWidth::parse("wide"), Err(Typed::NotANumber));
        assert_eq!(PageWidth::parse("4.5"), Err(Typed::NotANumber));
        assert_eq!(PageWidth::parse("-300"), Err(Typed::NotANumber));
        assert_eq!(PageWidth::parse("199"), Err(Typed::TooNarrow));
        assert_eq!(PageWidth::parse("200"), Ok(PageWidth::Custom(LEAST)));
        assert_eq!(PageWidth::parse("3000"), Ok(PageWidth::Custom(MOST)));
        assert_eq!(PageWidth::parse("3001"), Err(Typed::TooWide));
        assert_eq!(PageWidth::parse("99999999999999999999"), Err(Typed::TooWide), "a number past what a width holds is a wall, not a failure to read");
    }

    #[test]
    fn the_panels_width_gives_the_page_the_whole_card_at_any_zoom() {
        let all = frame(800.0, PageWidth::Panel, 1.0);
        assert_eq!((all.left, all.points, all.css, all.fits), (0.0, 800.0, 800, true));
        // A zoomed page is laid out narrower in its own pixels in the same card.
        let big = frame(800.0, PageWidth::Panel, 2.0);
        assert_eq!((big.points, big.css), (800.0, 400));
        let small = frame(800.0, PageWidth::Panel, 0.5);
        assert_eq!((small.points, small.css), (800.0, 1600));
    }

    #[test]
    fn a_chosen_width_stands_in_the_middle_of_the_card_and_keeps_its_own_width_when_the_page_is_zoomed() {
        let phone = frame(800.0, PageWidth::Phone, 1.0);
        assert_eq!((phone.left, phone.points, phone.css, phone.fits), (205.0, 390.0, 390, true));
        // Zoomed in, the frame is wider in points and the page is still 390 of its own pixels wide; zoomed out the other way.
        let zoomed = frame(800.0, PageWidth::Phone, 1.5);
        assert_eq!((zoomed.points, zoomed.css, zoomed.left), (585.0, 390, 107.0));
        let out = frame(800.0, PageWidth::Phone, 0.5);
        assert_eq!((out.points, out.css, out.left), (195.0, 390, 302.0));
        // What is left over is shared, the odd point going to the right: the page never starts on half a point.
        let odd = frame(801.0, PageWidth::Tablet, 1.0);
        assert_eq!((odd.left, odd.points), (16.0, 768.0));
        assert!(odd.left + odd.points <= 801.0);
    }

    #[test]
    fn a_card_narrower_than_the_width_gives_the_page_all_of_itself_and_says_the_width_was_not_met() {
        let squeezed = frame(500.0, PageWidth::Tablet, 1.0);
        assert_eq!((squeezed.left, squeezed.points, squeezed.css, squeezed.fits), (0.0, 500.0, 500, false));
        // Zoomed in, a width that fitted does not: the page has what there is, at the width that the zoom leaves it.
        let zoomed = frame(500.0, PageWidth::Phone, 2.0);
        assert_eq!((zoomed.points, zoomed.css, zoomed.fits), (500.0, 250, false));
        // A card exactly as wide as the width has no ground at the sides and is not a squeeze.
        let exact = frame(390.0, PageWidth::Phone, 1.0);
        assert_eq!((exact.left, exact.points, exact.css, exact.fits), (0.0, 390.0, 390, true));
    }

    /// The widths that a person can choose: the narrow end, a typed one, the phone's, an odd one, the tablet's, a wide one and the wide end.
    fn chosen_widths() -> Vec<PageWidth> {
        [LEAST, 412, PHONE, 501, TABLET, 1280, MOST].into_iter().map(PageWidth::chosen).collect()
    }

    #[test]
    fn one_frame_is_told_as_one_width_whatever_the_card_around_it_and_the_zoom_of_the_page() {
        for chosen in chosen_widths() {
            let asked = chosen.css().expect("a width that was chosen");
            for zoom in ZOOM_STEPS {
                let want = (f64::from(asked) * zoom).round() as f32;
                let mut told: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
                // Every card from a sliver to a few points past the width, by quarters of a point: with ground at the sides, with none, and across the point where the one becomes the other.
                let mut card = 0.0_f32;
                while card <= want + 8.0 {
                    let frame = frame(card, chosen, zoom);
                    let first = *told.entry(frame.points.to_bits()).or_insert(frame.css);
                    assert_eq!(first, frame.css, "{chosen:?} at {zoom}: a frame {} points wide is told as {first} px in one card and {} px in another ({card})", frame.points, frame.css);
                    if frame.fits {
                        assert_eq!(frame.css, asked, "{chosen:?} at {zoom} in {card}: a page that has the width is told as the width asked");
                    } else {
                        assert_eq!(frame.points, card, "{chosen:?} at {zoom} in {card}: a page that has not the width has the whole card");
                        assert_eq!(frame.css, (f64::from(card) / zoom).round() as u32, "{chosen:?} at {zoom} in {card}: and is told as the width that the card makes");
                        assert!(want > card.ceil(), "{chosen:?} at {zoom} in {card}: not a squeeze");
                    }
                    if frame.points == want {
                        // The conversion's own error: a frame is whole points, so the page is laid out within half a point's worth of CSS pixels of the width asked, and exactly at a zoom of 1.
                        let laid = f64::from(want) / zoom;
                        assert!((laid - f64::from(asked)).abs() <= 0.5 / zoom + 1e-9, "{chosen:?} at {zoom}: {want} points make {laid} px of {asked}");
                        assert!(zoom != 1.0 || laid == f64::from(asked), "{chosen:?}: at a zoom of 1 the frame is the width");
                    }
                    card += 0.25;
                }
            }
        }
    }

    #[test]
    fn a_tablets_width_at_a_zoom_of_67_on_a_screen_of_150_is_read_as_769_and_is_within_the_half_point_and_the_pixel_that_the_conversion_and_the_system_keep() {
        // A tablet's width at a zoom of 67 per cent on a screen of 150 per cent, in a card 900 points wide that starts 40 points from the window's left (a PC that read 769.15 for 768).
        let (scale, zoom, x) = (1.5_f32, 0.67_f64, 40.0_f32);
        let frame = frame(900.0, PageWidth::Tablet, zoom);
        // 768 times 0.67 is 514.56 points, which the frame holds as 515; the page is told as the width asked, which is what was chosen and no reading.
        assert_eq!((frame.points, frame.css, frame.fits), (515.0, 768, true));
        // The system lays the card's edges on whole pixels (each edge is its points times the scale, rounded: `windows/layer.rs`, `device_bounds`) and the page reads those pixels over the scale and the zoom.
        let (left, right) = (((x + frame.left) * scale).round(), ((x + frame.left + frame.points) * scale).round());
        let read = f64::from(right - left) / (f64::from(scale) * zoom);
        assert!((read - 769.15).abs() < 0.005, "the reading: {read}");
        // Of the 1.154 px, the frame's whole points are 0.657 and the pixels 0.498; neither is more than its share of the documented bound, and the pixels are the system's to keep or mend.
        let laid = f64::from(frame.points) / zoom;
        assert!((laid - 768.0).abs() <= 0.5 / zoom, "the frame's points: {laid}");
        assert!((read - laid).abs() <= 1.0 / (f64::from(scale) * zoom), "the system's pixels: {read} of {laid}");
        // What a note holds of this page is the reading, and it tells no narrowing that the reading does not show.
        let line = viewport_line((read.round() as u32, 700), narrowing_told((read.round() as u32, 700), PageWidth::Tablet));
        assert_eq!(line, "Viewport: 769 x 700 CSS px");
    }

    #[test]
    fn a_note_of_a_window_that_the_page_read_off_the_width_asked_says_what_it_read_and_no_narrowing() {
        let mut off = 0;
        for chosen in chosen_widths() {
            let asked = chosen.css().expect("a width that was chosen");
            for zoom in ZOOM_STEPS {
                // A card with ground at both sides wherever the width can have it, and the whole width that a page reads as its own, to the whole number that an engine gives it: the nearest, or the one below.
                let frame = frame(10_000.0, chosen, zoom);
                assert!(frame.fits, "{chosen:?} at {zoom}: room enough");
                let laid = f64::from(frame.points) / zoom;
                for read in [laid.round() as u32, (laid + 1e-6).floor() as u32] {
                    let line = viewport_line((read, 700), narrowing_told((read, 700), chosen));
                    assert!(line.starts_with(&format!("Viewport: {read} x 700 CSS px")), "{chosen:?} at {zoom}: the note says what the page read: {line}");
                    assert_eq!(line.contains("narrowed"), read == asked, "{chosen:?} at {zoom}: the page read {read} of {asked} asked: {line}");
                    off += usize::from(read != asked);
                }
            }
        }
        assert!(off > 0, "the zooms of the Browser have pages that read a width other than the one asked");
    }

    #[test]
    fn a_card_or_a_zoom_that_is_nonsense_does_not_make_nonsense_of_the_frame() {
        let none = frame(f32::NAN, PageWidth::Phone, 1.0);
        assert_eq!((none.left, none.points), (0.0, 0.0));
        let negative = frame(-20.0, PageWidth::Panel, 1.0);
        assert_eq!(negative.points, 0.0);
        let broken = frame(800.0, PageWidth::Phone, 0.0);
        assert_eq!((broken.points, broken.css), (390.0, 390), "a zoom of nothing is the page as it is");
    }

    #[test]
    fn the_agents_window_has_the_chosen_width_and_a_height_that_keeps_the_picture_whole_in_its_place() {
        // The panel's own width is what it always was.
        assert_eq!(view_size((900.0, 700.0), PageWidth::Panel), stream::viewport_for((900.0, 700.0)));
        // A phone in a wide place: 390 wide, as tall as the place, so the picture is drawn at its own size with ground at the sides.
        assert_eq!(view_size((900.0, 700.0), PageWidth::Phone), (390, 700));
        // A tablet in a place that is narrower: the window keeps the place's shape so that the picture fills it.
        assert_eq!(view_size((384.0, 600.0), PageWidth::Tablet), (768, 1200));
        // A place with no size yet does not ask for a window of no height.
        let (wide, tall) = view_size((0.0, 0.0), PageWidth::Phone);
        assert_eq!(wide, 390);
        assert!(tall >= SHORTEST);
        // Never taller than the browser makes a window.
        assert_eq!(view_size((250.0, 900.0), PageWidth::Custom(3000)).1, stream::AIM_MOST);
    }

    #[test]
    fn the_viewport_line_says_the_window_and_the_narrowing_and_no_device() {
        assert_eq!(viewport_line((1200, 800), None), "Viewport: 1200 x 800 CSS px");
        assert_eq!(viewport_line((390, 800), Some(390)), "Viewport: 390 x 800 CSS px (the window was narrowed to 390 px)");
        let said = viewport_line((390, 800), Some(390)).to_lowercase();
        assert!(!said.contains("phone") && !said.contains("device") && !said.contains("emulat"), "a resize is no device: {said}");
    }

    #[test]
    fn a_note_tells_the_narrowing_only_of_a_picture_that_is_of_a_window_of_that_width() {
        // The picture is of the window that the choice made.
        assert_eq!(narrowing_told((390, 700), PageWidth::Phone), Some(390));
        assert_eq!(narrowing_told((500, 650), PageWidth::chosen(500)), Some(500));
        // The picture is of another window: the browser has not aimed at the choice yet, or aimed at another before it, or the view began again at the panel's own width.
        assert_eq!(narrowing_told((900, 640), PageWidth::Phone), None);
        assert_eq!(narrowing_told((390, 700), PageWidth::chosen(500)), None);
        // The panel's own width narrows nothing, whatever the window is.
        assert_eq!(narrowing_told((900, 640), PageWidth::Panel), None);
        // Whatever the picture and whatever is chosen, the line names one width: the window's own.
        for window in [(390, 700), (768, 900), (500, 650), (900, 640)] {
            for chosen in [PageWidth::Panel, PageWidth::Phone, PageWidth::Tablet, PageWidth::chosen(500)] {
                let line = viewport_line(window, narrowing_told(window, chosen));
                assert!(line.starts_with(&format!("Viewport: {} x {} CSS px", window.0, window.1)), "{line}");
                assert!(!line.contains("narrowed") || line.ends_with(&format!("narrowed to {} px)", window.0)), "{window:?} {chosen:?}: {line}");
            }
        }
    }

    #[test]
    fn a_point_on_the_picture_of_a_narrowed_page_is_the_same_point_of_the_page_and_the_ground_at_its_sides_is_no_page() {
        // A phone in a wide place: the page's window is 390 wide and as tall as the place, so the picture stands at its own size in the middle.
        let place = (1000.0, 700.0);
        let size = view_size(place, PageWidth::Phone);
        assert_eq!(size, (390, 700));
        assert_eq!(stream::fit(place, (390.0, 700.0)), (305.0, 0.0, 390.0, 700.0));
        assert_eq!(stream::to_page((500.0, 350.0), place, size, false), Some((195.0, 350.0)), "the middle of the picture is the middle of the page");
        assert_eq!(stream::to_page((305.0, 0.0), place, size, false), Some((0.0, 0.0)));
        assert_eq!(stream::to_page((100.0, 350.0), place, size, false), None, "a press on the ground is not on the page");
        assert_eq!(stream::to_page((100.0, 350.0), place, size, true), Some((0.0, 350.0)), "a drag that leaves the page goes on, to its edge");
        assert_eq!(stream::to_panel((195.0, 350.0), place, size), Some((500.0, 350.0)), "and the way back is the same");
        // A place narrower than the width: the window keeps the place's shape and the picture is made smaller, whole, so every point is still the page's own.
        let narrow = (300.0, 700.0);
        let size = view_size(narrow, PageWidth::Phone);
        assert_eq!(size.0, 390);
        let (x, y, w, h) = stream::fit(narrow, (size.0 as f32, size.1 as f32));
        assert!(x.abs() < 0.5 && y.abs() < 0.5 && (w - 300.0).abs() < 1.0 && (h - 700.0).abs() < 1.0, "the picture fills the place: {x}, {y}, {w} x {h}");
        let (px, py) = stream::to_page((150.0, 350.0), narrow, size, false).expect("a point on the picture");
        assert!((px - 195.0).abs() < 1.0 && (py - f64::from(size.1) / 2.0).abs() < 1.0, "the middle of the picture is the middle of the page: {px}, {py}");
    }

    #[test]
    fn what_is_chosen_is_inside_what_can_be_asked() {
        assert_eq!(PageWidth::chosen(10), PageWidth::Custom(LEAST));
        assert_eq!(PageWidth::chosen(10_000), PageWidth::Custom(MOST));
        assert_eq!(PageWidth::chosen(PHONE), PageWidth::Phone);
        assert_eq!(PageWidth::Panel.css(), None);
        assert_eq!(PageWidth::default(), PageWidth::Panel);
    }
}
