//! The viewport that a person's page is given at the scales of a PC, from the card that the pane draws to the pixels that the web view is fitted to: a page of a chosen width at a zoom, through a refresh, a
//! page that did not load and is tried again (the pane draws no card for it, and draws the card again when it loads), a screen of another scale, and a page that is made again. The web view is a fixture
//! that writes down what it is told; the width (`width::frame`), the placing (`Placing`) and the card's edges in device pixels (`layer::device_bounds`) are the program's own.
//!
//! WHAT THE PAGE READS AS ITS WIDTH. The system lays a page out at its pixels over the scale and the zoom (`pixels / (scale * zoom)`, which the page reads as `innerWidth`). The frame is whole points (the
//! width that was chosen times the zoom, rounded) and its edges are whole pixels, so the width that the page reads is the width that was chosen to within half a point's worth and a pixel's worth of CSS pixels,
//! `0.5 / zoom + 1 / (scale * zoom)`: never more, at any scale and zoom, and none at a zoom of 1 on a scale that is whole. A media query that stands on the very width of a preset (`min-width: 768px`) can be on the
//! other side of it by that much at a zoom or a scale that is not whole; that is what these tests hold the arithmetic to, and what they do not make better.

use super::super::mouse::Message;
use super::*;
use crate::browser::native::model::ZOOM_STEPS;
use crate::browser::native::width::{self, PageWidth};
use gpui_kit::{point, size};

/// The scales that a PC offers: the screens of 100, 125, 150, 175, 200, 250 and 300 percent.
const SCALES: [f32; 7] = [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];

/// A tab's web view as the placing asks it: it has no surface (the window's composition is the system's), and it writes down where it was fitted and whether it was shown.
#[derive(Default)]
struct Eye {
    fits: RefCell<Vec<Fit>>,
    shown: RefCell<Vec<bool>>,
}

impl Eye {
    fn fits(&self) -> Vec<Fit> {
        self.fits.borrow().clone()
    }

    fn shown(&self) -> Vec<bool> {
        self.shown.borrow().clone()
    }
}

impl Leaf for Eye {
    fn surface(&self) -> Option<&dyn PlatformSurfaceAttachment> {
        None
    }

    fn fit(&self, left: i32, top: i32, width: i32, height: i32, scale: f64) -> Result<(), String> {
        self.fits.borrow_mut().push(Fit { left, top, width, height, scale });
        Ok(())
    }

    fn moved(&self) -> Result<(), String> {
        Ok(())
    }

    fn show(&self, shown: bool) -> Result<(), String> {
        self.shown.borrow_mut().push(shown);
        Ok(())
    }

    fn root(&self, _visual: &IUnknown) -> Result<(), String> {
        Ok(())
    }

    fn focus(&self) -> Result<(), String> {
        Ok(())
    }
}

impl Pointed for Eye {
    fn mouse(&self, _message: Message) -> Result<(), String> {
        Ok(())
    }

    fn cursor(&self) -> u32 {
        0
    }
}

/// The card that the pane gives the page: `wide` points across and 400 down, `x` points from the window's left and 40 from its top.
fn card(x: f32, wide: f32) -> Bounds<Pixels> {
    Bounds { origin: point(px(x), px(40.0)), size: size(px(wide), px(400.0)) }
}

/// The rectangle that the pane gives the web view inside the card: this is `narrowed` of the pane (native_pane.rs) as it stands, which is the card itself for the panel's width, and else the chosen width, at the zoom that
/// the page has, in the middle of the card.
fn narrowed(place: Bounds<Pixels>, chosen: PageWidth, zoom: f64) -> Bounds<Pixels> {
    if chosen == PageWidth::Panel {
        return place;
    }
    let frame = width::frame(place.size.width.as_f32(), chosen, zoom);
    Bounds { origin: point(place.origin.x + px(frame.left), place.origin.y), size: size(px(frame.points), place.size.height) }
}

/// A frame of the window as the pane draws it: the canvas of the page places it narrowed to its width in the card, and where no card is drawn (a page that did not load is the pane's own words in its place) the
/// canvas that comes after it places none.
fn frame(placing: &Placing, scale: f32, card: Option<Bounds<Pixels>>, chosen: PageWidth, zoom: f64) {
    placing.place(scale, card.map(|card| narrowed(card, chosen, zoom)));
}

/// A placing with one tab's web view in it, in front.
fn standing() -> (Rc<Placing>, Rc<Eye>) {
    let eye = Rc::new(Eye::default());
    let leaf: Rc<dyn Leaf> = eye.clone();
    let placing = Placing::new(vec![(1, leaf)]);
    placing.select(1);
    (placing, eye)
}

/// The width that was chosen, in CSS pixels.
fn css_of(chosen: PageWidth) -> f64 {
    f64::from(chosen.css().expect("a width that was chosen"))
}

/// What the page reads as its width when it is fitted so and zoomed so: its pixels over the scale and the zoom.
fn css_width(fit: &Fit, zoom: f64) -> f64 {
    f64::from(fit.width) / (fit.scale * zoom)
}

/// How far the width that the page reads can be from the width that was chosen (see the top of the file); the last term is the room that 32-bit pixels leave.
fn rounding(scale: f64, zoom: f64) -> f64 {
    0.5 / zoom + 1.0 / (scale * zoom) + 1e-3
}

#[test]
fn a_page_of_a_chosen_width_reads_that_width_as_its_own_to_the_rounding_of_a_point_and_of_a_pixel_at_every_scale_and_zoom() {
    let mut held = 0;
    for chosen in [PageWidth::Phone, PageWidth::Tablet, PageWidth::Custom(412), PageWidth::Custom(501)] {
        let css = css_of(chosen);
        for scale in SCALES {
            for zoom in ZOOM_STEPS {
                for (x, wide) in [(40.0, 901.0), (47.3, 1200.5), (260.5, 1707.0)] {
                    if width::frame(wide, chosen, zoom).points != (css * zoom).round() as f32 {
                        // The card has no room for the width at this zoom: the page has all of the card, which another test holds.
                        continue;
                    }
                    let (placing, eye) = standing();
                    frame(&placing, scale, Some(card(x, wide)), chosen, zoom);
                    let fits = eye.fits();
                    assert_eq!(fits.len(), 1, "{chosen:?} at {scale}, zoom {zoom}, card {wide} wide from {x}: fitted once");
                    let (read, bound) = (css_width(&fits[0], zoom), rounding(fits[0].scale, zoom));
                    assert!((read - css).abs() <= bound, "{chosen:?} at {scale}, zoom {zoom}, card {wide} wide from {x}: the page reads {read} of {css} CSS pixels, and {bound} is the room that the rounding leaves");
                    held += 1;
                }
            }
        }
    }
    assert!(held > 400, "the grid was walked ({held} places of the page)");
}

#[test]
fn a_page_at_its_own_zoom_on_a_whole_scale_reads_exactly_the_width_that_was_chosen_and_on_any_scale_to_a_pixel() {
    for chosen in [PageWidth::Phone, PageWidth::Tablet, PageWidth::Custom(500), PageWidth::Custom(1001)] {
        let css = css_of(chosen);
        for scale in SCALES {
            let (placing, eye) = standing();
            frame(&placing, scale, Some(card(40.0, 1500.0)), chosen, 1.0);
            let fit = eye.fits()[0];
            let read = css_width(&fit, 1.0);
            assert!((read - css).abs() < 1.0 / f64::from(scale) + 1e-3, "{chosen:?} at {scale}: the page reads {read} of {css} CSS pixels, which is within a pixel");
            if scale.fract() == 0.0 {
                assert_eq!(fit.width, (css * f64::from(scale)) as i32, "{chosen:?} at {scale}: as many pixels as the width asked for has");
                assert!((read - css).abs() < 1e-9, "{chosen:?} at {scale}: exactly the width that was chosen");
            }
        }
    }
}

#[test]
fn a_phone_in_a_card_of_600_points_stands_in_its_middle_at_the_pixels_that_each_scale_makes_of_it() {
    // The frame is 390 points wide and 105 from the card's corner, which is 40 from the window's: the page stands from 145 to 535 points, and from 40 to 440 down.
    let table = [(1.0_f32, 145, 40, 390, 400), (1.25, 181, 50, 488, 500), (1.5, 218, 60, 585, 600), (1.75, 254, 70, 682, 700), (2.0, 290, 80, 780, 800), (2.5, 363, 100, 975, 1000), (3.0, 435, 120, 1170, 1200)];
    for (scale, left, top, wide, high) in table {
        let (placing, eye) = standing();
        frame(&placing, scale, Some(card(40.0, 600.0)), PageWidth::Phone, 1.0);
        assert_eq!(eye.fits(), [Fit { left, top, width: wide, height: high, scale: f64::from(scale) }], "at {scale}");
        let (_, stands) = placing.front_card().expect("the page in front has its card");
        assert_eq!((stands.left, stands.top, stands.width, stands.height, stands.scale), (left, top, wide, high, scale), "at {scale}: the mouse is given the place that the page was fitted to");
    }
}

#[test]
fn a_page_that_has_no_room_for_its_width_or_has_the_panels_has_the_whole_card_at_every_scale() {
    for scale in SCALES {
        for (chosen, zoom, wide) in [(PageWidth::Tablet, 1.0, 500.0_f32), (PageWidth::Phone, 2.0, 700.5), (PageWidth::Panel, 1.0, 900.0), (PageWidth::Panel, 1.5, 801.25)] {
            let (placing, eye) = standing();
            frame(&placing, scale, Some(card(40.0, wide)), chosen, zoom);
            let device = layer::device_bounds(card(40.0, wide), scale);
            let want = Fit { left: device.origin.x.0, top: device.origin.y.0, width: device.size.width.0, height: device.size.height.0, scale: f64::from(scale) };
            assert_eq!(eye.fits(), [want], "{chosen:?} at {scale}, zoom {zoom}, in a card {wide} wide: the whole of the card");
        }
    }
}

#[test]
fn a_refresh_leaves_the_page_where_it_is_and_asks_it_nothing_whatever_the_scale() {
    for scale in SCALES {
        let (placing, eye) = standing();
        let (chosen, zoom) = (PageWidth::Phone, 1.25);
        frame(&placing, scale, Some(card(40.0, 900.0)), chosen, zoom);
        let (first, stands) = (eye.fits(), placing.front_card().map(|(_, stands)| stands));
        // The page loads again, and the pane draws the card in each frame of it: nothing of what the page stands on has changed.
        for _ in 0..4 {
            frame(&placing, scale, Some(card(40.0, 900.0)), chosen, zoom);
        }
        assert_eq!(eye.fits(), first, "at {scale}: a page that loads again is not fitted again");
        assert_eq!(eye.shown(), [true], "at {scale}: and is not shown again");
        assert_eq!(placing.front_card().map(|(_, stands)| stands), stands, "at {scale}: the mouse is given the same place");
    }
}

#[test]
fn a_page_that_did_not_load_is_hidden_and_a_try_again_shows_it_where_it_stood_and_does_not_fit_it_again() {
    for scale in SCALES {
        let (placing, eye) = standing();
        let (chosen, zoom) = (PageWidth::Tablet, 0.9);
        frame(&placing, scale, Some(card(40.0, 1100.0)), chosen, zoom);
        let (first, stands) = (eye.fits(), placing.front_card().map(|(_, stands)| stands));
        // The page did not load: the pane draws no card for it, for as many frames as the person reads the words that stand in its place.
        for _ in 0..3 {
            frame(&placing, scale, None, chosen, zoom);
        }
        assert!(placing.in_front().is_none() && placing.front_card().is_none(), "at {scale}: no page is in front and the mouse is given none");
        // A try again: the page loads, the failure is forgotten, and the pane draws the card.
        frame(&placing, scale, Some(card(40.0, 1100.0)), chosen, zoom);
        assert_eq!(eye.fits(), first, "at {scale}: the page stands where it stood, in the pixels that it was fitted to");
        assert_eq!(eye.shown(), [true, false, true], "at {scale}: it was hidden once and is shown once");
        assert_eq!(placing.front_card().map(|(_, stands)| stands), stands, "at {scale}: and the mouse is given the place that it had");
    }
}

#[test]
fn a_scale_that_comes_while_the_page_is_hidden_or_loading_is_one_fit_when_it_stands_again_and_the_page_reads_the_same_width() {
    let (chosen, zoom) = (PageWidth::Phone, 1.0);
    for (from, to) in [(1.0_f32, 1.25_f32), (1.25, 1.5), (1.5, 2.0), (2.0, 1.0), (1.75, 2.5), (3.0, 1.25)] {
        // The window is dragged to a screen of another scale while the failed page is hidden, and the page is tried again there.
        let (placing, eye) = standing();
        frame(&placing, from, Some(card(40.0, 900.0)), chosen, zoom);
        frame(&placing, from, None, chosen, zoom);
        frame(&placing, to, None, chosen, zoom);
        assert_eq!(eye.fits().len(), 1, "{from} to {to}: a page that is hidden is not fitted");
        frame(&placing, to, Some(card(40.0, 900.0)), chosen, zoom);
        frame(&placing, to, Some(card(40.0, 900.0)), chosen, zoom);
        let fits = eye.fits();
        assert_eq!(fits.len(), 2, "{from} to {to}: fitted once more, where it stands again, and not again after that");
        assert_eq!((fits[0].scale, fits[1].scale), (f64::from(from), f64::from(to)), "{from} to {to}: at the scale that the window has");
        for fit in &fits {
            assert!((css_width(fit, zoom) - css_of(chosen)).abs() <= rounding(fit.scale, zoom), "{from} to {to}: the page reads the width that was chosen at each scale: {fit:?}");
        }
        // The same, while the page loads again and the scale comes with the load: the next frame is the one fit.
        let (placing, eye) = standing();
        frame(&placing, from, Some(card(40.0, 900.0)), chosen, zoom);
        frame(&placing, to, Some(card(40.0, 900.0)), chosen, zoom);
        frame(&placing, to, Some(card(40.0, 900.0)), chosen, zoom);
        assert_eq!(eye.fits().len(), 2, "{from} to {to}: one fit for the new scale");
        assert_eq!(eye.shown(), [true], "{from} to {to}: the page is not shown again");
    }
}

#[test]
fn a_zoom_that_comes_while_the_page_is_hidden_is_one_fit_when_it_stands_again_and_the_page_reads_the_same_width() {
    let chosen = PageWidth::Phone;
    for scale in SCALES {
        for (before, after) in [(1.0, 1.5), (1.5, 0.75), (0.5, 3.0)] {
            let (placing, eye) = standing();
            frame(&placing, scale, Some(card(40.0, 1700.0)), chosen, before);
            frame(&placing, scale, None, chosen, after);
            frame(&placing, scale, Some(card(40.0, 1700.0)), chosen, after);
            let fits = eye.fits();
            assert_eq!(fits.len(), 2, "at {scale}, zoom {before} to {after}: fitted once more");
            assert_eq!(fits[0].scale, fits[1].scale, "at {scale}: the scale is the same");
            assert_ne!(fits[0].width, fits[1].width, "at {scale}, zoom {before} to {after}: the frame is as wide as the width at the new zoom");
            for (fit, zoom) in [(&fits[0], before), (&fits[1], after)] {
                assert!((css_width(fit, zoom) - css_of(chosen)).abs() <= rounding(fit.scale, zoom), "at {scale}, zoom {zoom}: the page reads the width that was chosen: {fit:?}");
            }
        }
    }
}

#[test]
fn a_page_that_is_made_again_is_fitted_once_where_the_one_that_ended_stood_and_the_old_one_is_hidden() {
    for scale in SCALES {
        let (placing, old) = standing();
        let (chosen, zoom) = (PageWidth::Tablet, 0.8);
        frame(&placing, scale, Some(card(40.0, 1300.0)), chosen, zoom);
        // The browser process ended: the page of the tab is let go of, a new one is made for it and joins the placing, and the tab is in front still.
        placing.release(1);
        let new = Rc::new(Eye::default());
        let leaf: Rc<dyn Leaf> = new.clone();
        placing.adopt(1, leaf);
        placing.select(1);
        for _ in 0..3 {
            frame(&placing, scale, Some(card(40.0, 1300.0)), chosen, zoom);
        }
        assert_eq!(new.fits(), old.fits(), "at {scale}: the new page is fitted once, to the place and at the scale that the old one stood");
        assert_eq!((old.shown(), new.shown()), (vec![true, false], vec![true]), "at {scale}: the old page is hidden and the new one is shown");
    }
}
