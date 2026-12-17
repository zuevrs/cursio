//! The window's drawing of the two figures that a plugin's document may hold, a `chart` and a `diagram` (`tsp::plots` reads and lays them out; this paints what that says). Both are drawn with the window's
//! own painting and its own words and colours: the bars, the lines, the boxes and the arrows are quads and paths of the frame, the numbers and the names are text, and the colours are the theme's
//! (the hues that a person gives a Project are the ones that tell the series apart, and the ink of the words is the ink of the arrows). Nothing in a figure answers a click, loads a file or runs.
//! What is left out of a figure (`Chart::cut`, `Diagram::cut`) is said under it in the quiet words of a table that was cut.

use super::*;
use crate::tsp::plots::{self, Chart, Diagram, Plot};
use gpui_kit::{Bounds, PathBuilder, Pixels, canvas, fill, point, size};

/// How high the plot of a chart is, and how wide the numbers at its left are, in points of design.
const PLOT_H: f32 = 132.0;
const AXIS_W: f32 = 44.0;
/// The size of the head of an arrow, and the width of the lines that are drawn, in points of design.
const HEAD: f32 = 7.0;
const LINE_W: f32 = 1.5;
/// How small a figure's words are.
const FIGURE_TEXT: f32 = 11.0;

/// The colour of the series `at`: the hues that a Project has, in an order that keeps two neighbours apart.
fn series_colour(theme: &Theme, at: usize) -> Hsla {
    const ORDER: [usize; 6] = [5, 1, 4, 6, 2, 7];
    theme.project[ORDER[at % ORDER.len()] % theme.project.len()]
}

/// A line of quiet words in the place of what could not be drawn, or under what was cut.
fn quiet(theme: &Theme, words: String) -> AnyElement {
    div().pt(px(XS)).text_size(px(FIGURE_TEXT)).text_color(theme.text_faint).child(SharedString::from(words)).into_any_element()
}

fn cut_words() -> String {
    tr!("The rest is left out").to_string()
}

/// A point of a figure whose layout is in points of design, in the real place of a canvas.
fn spot(bounds: Bounds<Pixels>, x: f32, y: f32) -> gpui_kit::Point<Pixels> {
    point(bounds.origin.x + crate::scale::px(x), bounds.origin.y + crate::scale::px(y))
}

/// A line of one pixel across the canvas at `y`, which is kept inside it.
fn across(window: &mut Window, bounds: Bounds<Pixels>, y: f32, colour: Hsla) {
    let height = crate::scale::design(f32::from(bounds.size.height));
    let y = y.clamp(0.0, (height - 1.0).max(0.0));
    window.paint_quad(fill(Bounds::new(spot(bounds, 0.0, y), size(bounds.size.width, gpui_kit::px(1.0))), colour));
}

impl Ctx<'_> {
    /// `chart`: bars or a line of numbers, in the hues of the theme, with the range at the left and a few labels under it.
    pub(super) fn chart(&self, id: &str, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let theme = self.theme;
        let Some(chart) = Chart::of(&node.props) else { return quiet(&theme, tr!("Nothing to lay out").to_string()) };
        let axis = plots::Axis::of(&chart);
        let said = |value: f64| format!("{}{}", plots::short(value), chart.unit);
        let named: Vec<(usize, &str)> = chart.series.iter().enumerate().map(|(at, one)| (at, one.name.as_str())).filter(|(_, name)| !name.is_empty()).collect();
        let legend = (!named.is_empty()).then(|| {
            div().w_full().flex().flex_wrap().items_center().gap_x(px(MD)).gap_y(px(XS)).children(named.iter().map(|(at, name)| {
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(XS + 2.0))
                    .child(div().flex_none().size(px(8.0)).shaped(Form::Mark).bg(series_colour(&theme, *at)))
                    .child(div().text_size(px(FIGURE_TEXT)).text_color(theme.text_dim).child(SharedString::from(name.to_string())))
            }))
        });
        let number = |text: String| div().w_full().text_right().text_size(px(FIGURE_TEXT)).text_color(theme.text_dim).truncate().child(SharedString::from(text));
        let axis_column = div()
            .relative()
            .flex_none()
            .w(px(AXIS_W))
            .h(px(PLOT_H))
            .child(div().absolute().top(px(0.0)).w_full().child(number(said(axis.hi))))
            .child(div().absolute().top(px(PLOT_H / 2.0 - 7.0)).w_full().child(number(said((axis.hi + axis.lo) / 2.0))))
            .child(div().absolute().bottom(px(0.0)).w_full().child(number(said(axis.lo))));
        let grid = design::line(&theme, on);
        let zero = theme.text_faint;
        let colours: Vec<Hsla> = (0..chart.series.len()).map(|at| series_colour(&theme, at)).collect();
        let drawn = chart.clone();
        let plot = div().relative().flex_1().min_w(px(96.0)).h(px(PLOT_H)).child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let (w, h) = (crate::scale::design(f32::from(bounds.size.width)), crate::scale::design(f32::from(bounds.size.height)));
                    let laid = plots::plot(&drawn, w, h);
                    for fraction in [0.0, 0.5, 1.0] {
                        across(window, bounds, h * fraction, grid);
                    }
                    if drawn.plot == Plot::Bars {
                        across(window, bounds, laid.zero_y, zero);
                    }
                    for bar in &laid.bars {
                        let area = Bounds::new(spot(bounds, bar.x, bar.y), size(crate::scale::px(bar.w), crate::scale::px(bar.h)));
                        window.paint_quad(fill(area, colours[bar.series % colours.len()]));
                    }
                    for (at, runs) in laid.lines.iter().enumerate() {
                        let colour = colours[at % colours.len()];
                        for run in runs {
                            let points: Vec<_> = run.iter().map(|(x, y)| spot(bounds, *x, *y)).collect();
                            if points.len() >= 2 {
                                let mut path = PathBuilder::stroke(gpui_kit::px(LINE_W));
                                path.move_to(points[0]);
                                for next in &points[1..] {
                                    path.line_to(*next);
                                }
                                if let Ok(path) = path.build() {
                                    window.paint_path(path, colour);
                                }
                            }
                            for (x, y) in run {
                                let dot = Bounds::new(spot(bounds, *x - 1.5, *y - 1.5), size(crate::scale::px(3.0), crate::scale::px(3.0)));
                                window.paint_quad(fill(dot, colour));
                            }
                        }
                    }
                },
            )
            .absolute()
            .size_full(),
        );
        let places = chart.places();
        let along = (!chart.labels.is_empty()).then(|| {
            let at = |place: usize| chart.labels.get(place).cloned().unwrap_or_default();
            let marks: Vec<usize> = if places >= 3 { vec![0, (places - 1) / 2, places - 1] } else { (0..places).collect() };
            div()
                .w_full()
                .pl(px(AXIS_W + SM))
                .flex()
                .justify_between()
                .gap(px(SM))
                .text_size(px(FIGURE_TEXT))
                .text_color(theme.text_dim)
                .children(marks.into_iter().map(|place| div().min_w_0().truncate().child(SharedString::from(at(place)))))
        });
        let body = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(XS))
            .children(legend)
            .child(div().w_full().flex().gap(px(SM)).child(axis_column).child(plot))
            .children(along)
            .when(chart.cut, |this| this.child(quiet(&theme, cut_words())));
        probe::named(body, move || format!("tsp-chart-{id}")).into_any_element()
    }

    /// `diagram`: boxes in ranks with arrows from one to another, as wide and as high as they need, and scrolled sideways where the card is narrower.
    pub(super) fn diagram(&self, id: &str, node: &tsp::SurfaceNode, on: Tone) -> AnyElement {
        let theme = self.theme;
        let Some(diagram) = Diagram::of(&node.props) else { return quiet(&theme, tr!("Nothing to lay out").to_string()) };
        let laid = plots::lay_out(&diagram);
        let ink = theme.text_dim;
        let routes = laid.routes.clone();
        let edges = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                for route in &routes {
                    let (from, to) = (spot(bounds, route.from.0, route.from.1), spot(bounds, route.to.0, route.to.1));
                    let mut path = PathBuilder::stroke(gpui_kit::px(LINE_W));
                    path.move_to(from);
                    path.line_to(to);
                    if let Ok(path) = path.build() {
                        window.paint_path(path, ink);
                    }
                    let head = plots::arrow_head(route.from, route.to, HEAD);
                    let mut tip = PathBuilder::fill();
                    tip.add_polygon(&head.map(|(x, y)| spot(bounds, x, y)), true);
                    if let Ok(path) = tip.build() {
                        window.paint_path(path, ink);
                    }
                }
            },
        )
        .absolute()
        .size_full();
        let boxes = diagram.boxes.iter().zip(&laid.boxes).map(|(one, placed)| {
            div()
                .absolute()
                .left(px(placed.x))
                .top(px(placed.y))
                .w(px(placed.w))
                .h(px(placed.h))
                .px(px(XS))
                .flex()
                .items_center()
                .justify_center()
                .shaped(Form::Chip)
                .tone(&theme, card_tone(on))
                .text_size(px(SMALL))
                .text_color(theme.text)
                .child(div().min_w_0().truncate().child(SharedString::from(one.label.clone())))
        });
        let labels = diagram.links.iter().zip(&laid.routes).filter(|(link, _)| !link.label.is_empty()).map(|(link, route)| {
            let (x, y) = ((route.from.0 + route.to.0) / 2.0, (route.from.1 + route.to.1) / 2.0);
            div()
                .absolute()
                .left(px(x + 4.0))
                .top(px(y - 7.0))
                .px(px(XS))
                .text_size(px(FIGURE_TEXT))
                .text_color(theme.text_dim)
                .child(SharedString::from(link.label.clone()))
        });
        let page = div().relative().flex_none().w(px(laid.width)).h(px(laid.height)).child(edges).children(boxes).children(labels);
        let scroller = div().id(SharedString::from(format!("tsp-diagram-scroll-{id}"))).w_full().overflow_x_scroll().child(page);
        let body = div().w_full().flex().flex_col().child(scroller).when(diagram.cut, |this| this.child(quiet(&theme, cut_words())));
        probe::named(body, move || format!("tsp-diagram-{id}")).into_any_element()
    }
}

#[cfg(test)]
mod tests;
