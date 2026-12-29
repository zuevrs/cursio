//! The two figures that a plugin's document may draw besides its words, its lists and its tables: a `chart` of numbers and a `diagram` of boxes and arrows. What a node says is read here, with its limits,
//! into a plain value, and laid out here as plain numbers; the window draws from those numbers (`tsp_view::plots`), and a test can ask what is taken, what is cut and where each thing stands. Nothing in a
//! node is ever run, fetched or followed: a figure is data, drawn with the window's own painting, and what a plugin gives that is not a number, a word or a name of a box is not a figure.
//!
//! - `chart`: `type` (`bar`, the default, or `line`), the numbers as `values` (one series) or as `series` (each a `name` and its `values`), `labels` for the places along the bottom, and `unit` for the words
//!   after a number. A value that is no number, or is not finite, is a gap. At most `CHART_SERIES` series of `CHART_VALUES` values are drawn; what is more is cut and the figure says so.
//! - `diagram`: `nodes` (each a word, or `{ id, label }`) and `edges` (each `[from, to]` or `[from, to, label]`, or `{ from, to, label }`, from and to being ids), and `direction` (`down`, the default, or
//!   `right`). At most `DIAGRAM_NODES` boxes and `DIAGRAM_EDGES` arrows are drawn. An arrow that names a box that is not there, a second arrow between the same two boxes and an arrow from a box to itself
//!   are no arrows. The boxes stand in ranks, each a step on from the boxes that point to it (a cycle is cut at the arrow that closes it), and their order in a rank is the order of the list, moved only so
//!   that the arrows cross less.

use super::plain;
use crate::graphemes;
use serde_json::{Map, Value};

/// The most series of a chart, values in one series, and arrows and boxes of a diagram that are drawn; the rest is cut.
pub const CHART_SERIES: usize = 6;
pub const CHART_VALUES: usize = 64;
pub const DIAGRAM_NODES: usize = 40;
pub const DIAGRAM_EDGES: usize = 80;
/// The most characters of a name, a label or an id, and of the unit of a chart.
pub const WORD_CHARS: usize = 28;
pub const UNIT_CHARS: usize = 8;
/// The largest number that is drawn: a bigger one is a gap, so that no scale is made of numbers whose range the screen cannot show.
const NUMBER_MOST: f64 = 1e15;

/// The words of a prop, on one line and no longer than `most` characters. A number is its digits: a box that is called `7`, or a label that is a year.
fn words(value: Option<&Value>, most: usize) -> String {
    let text = match value {
        Some(Value::Number(number)) => number.to_string(),
        other => plain(other),
    };
    graphemes::head(text.trim(), most).to_string()
}

// ---- chart -----------------------------------------------------------------------------------------------------------------

/// How the values of a chart are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plot {
    Bars,
    Line,
}

/// A row of numbers with its name. A gap is a place with no number.
#[derive(Clone, Debug, PartialEq)]
pub struct Series {
    pub name: String,
    pub values: Vec<Option<f64>>,
}

/// A `chart`, read.
#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub plot: Plot,
    pub labels: Vec<String>,
    pub series: Vec<Series>,
    pub unit: String,
    /// Whether anything was left out: series, values, or labels.
    pub cut: bool,
}

/// The numbers of a list: those that are numbers and fit, `None` for the rest, and no more than `CHART_VALUES` of them.
fn numbers(value: Option<&Value>, cut: &mut bool) -> Vec<Option<f64>> {
    let Some(list) = value.and_then(Value::as_array) else { return Vec::new() };
    if list.len() > CHART_VALUES {
        *cut = true;
    }
    list.iter().take(CHART_VALUES).map(|item| item.as_f64().filter(|number| number.is_finite() && number.abs() <= NUMBER_MOST)).collect()
}

impl Chart {
    /// What a `chart` node says, or `None` when it has no number to draw.
    pub fn of(props: &Map<String, Value>) -> Option<Chart> {
        let plot = match props.get("type").and_then(Value::as_str) {
            Some("line") => Plot::Line,
            _ => Plot::Bars,
        };
        let mut cut = false;
        let mut series: Vec<Series> = Vec::new();
        if let Some(list) = props.get("series").and_then(Value::as_array) {
            if list.len() > CHART_SERIES {
                cut = true;
            }
            for item in list.iter().take(CHART_SERIES) {
                series.push(Series { name: words(item.get("name").or(item.get("label")), WORD_CHARS), values: numbers(item.get("values"), &mut cut) });
            }
        } else if props.contains_key("values") {
            series.push(Series { name: words(props.get("name"), WORD_CHARS), values: numbers(props.get("values"), &mut cut) });
        }
        series.retain(|one| one.values.iter().any(Option::is_some));
        if series.is_empty() {
            return None;
        }
        let places = series.iter().map(|one| one.values.len()).max().unwrap_or(0);
        let given = props.get("labels").and_then(Value::as_array);
        if given.is_some_and(|list| list.len() > places) {
            cut = true;
        }
        let labels = given.map(|list| list.iter().take(places).map(|label| words(Some(label), WORD_CHARS)).collect()).unwrap_or_default();
        Some(Chart { plot, labels, series, unit: words(props.get("unit"), UNIT_CHARS), cut })
    }

    /// How many places there are along the bottom: the longest series.
    pub fn places(&self) -> usize {
        self.series.iter().map(|one| one.values.len()).max().unwrap_or(0)
    }
}

/// A number in few characters: `1,200` is `1.2K`, `3000000` is `3M`, `0.5` is `0.5`, and nothing is more than two places after the point.
pub fn short(value: f64) -> String {
    let (scaled, mark) = match value.abs() {
        a if a >= 1e9 => (value / 1e9, "G"),
        a if a >= 1e6 => (value / 1e6, "M"),
        a if a >= 1e4 => (value / 1e3, "K"),
        _ => (value, ""),
    };
    let mut text = format!("{scaled:.2}");
    if text.contains('.') {
        text = text.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if text == "-0" {
        text = "0".to_string();
    }
    format!("{text}{mark}")
}

/// What the values of a chart are measured against: the bottom and the top of the plot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    pub lo: f64,
    pub hi: f64,
}

impl Axis {
    /// The range of a chart: bars stand on zero, so zero is in the range; a line is as high and as low as its numbers are, with a little room. A range of nothing is one unit.
    pub fn of(chart: &Chart) -> Axis {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for value in chart.series.iter().flat_map(|one| one.values.iter().flatten()) {
            lo = lo.min(*value);
            hi = hi.max(*value);
        }
        if chart.plot == Plot::Bars {
            lo = lo.min(0.0);
            hi = hi.max(0.0);
        }
        if hi - lo < f64::EPSILON {
            return Axis { lo: lo - 0.5, hi: hi + 0.5 };
        }
        if chart.plot == Plot::Line {
            let room = (hi - lo) * 0.05;
            return Axis { lo: lo - room, hi: hi + room };
        }
        Axis { lo, hi }
    }

    /// How far up the plot a value stands: 0 at the bottom, 1 at the top.
    pub fn at(self, value: f64) -> f32 {
        (((value - self.lo) / (self.hi - self.lo)).clamp(0.0, 1.0)) as f32
    }
}

/// One bar: the series it is of, and its box in the plot (the origin is the top left, and the plot is `width` by `height`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bar {
    pub series: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// A chart laid out in a plot of `width` by `height`.
#[derive(Clone, Debug, PartialEq)]
pub struct Plotted {
    pub axis: Axis,
    /// Where zero is, from the top: the line that bars stand on and that the grid is drawn from.
    pub zero_y: f32,
    pub bars: Vec<Bar>,
    /// For each series, its lines: a run of points that no gap breaks.
    pub lines: Vec<Vec<Vec<(f32, f32)>>>,
}

/// Where everything of a chart stands in a plot of `width` by `height`.
pub fn plot(chart: &Chart, width: f32, height: f32) -> Plotted {
    let axis = Axis::of(chart);
    let (places, count) = (chart.places().max(1), chart.series.len().max(1));
    let group = width / places as f32;
    let y_of = |value: f64| height * (1.0 - axis.at(value));
    let zero_y = height * (1.0 - axis.at(0.0));
    let mut bars = Vec::new();
    let mut lines = vec![Vec::new(); chart.series.len()];
    // The bars of a place stand side by side in seven tenths of it, and a bar is never thinner than a line.
    let each = (group * 0.7 / count as f32).max(1.0);
    for (at, one) in chart.series.iter().enumerate() {
        let mut run: Vec<(f32, f32)> = Vec::new();
        for (place, value) in one.values.iter().enumerate() {
            match (value, chart.plot) {
                (Some(value), Plot::Bars) => {
                    let top = y_of(*value);
                    let (y, h) = if top <= zero_y { (top, zero_y - top) } else { (zero_y, top - zero_y) };
                    // A bar is never thinner than a line and never out of the plot: in a plot too small for what it holds, a bar slides back in.
                    let (w, h) = (each.min(width), h.max(1.0).min(height));
                    let x = (group * place as f32 + (group - each * count as f32) / 2.0 + each * at as f32).clamp(0.0, (width - w).max(0.0));
                    bars.push(Bar { series: at, x, y: y.clamp(0.0, (height - h).max(0.0)), w, h });
                }
                (Some(value), Plot::Line) => run.push((group * (place as f32 + 0.5), y_of(*value))),
                (None, Plot::Line) if !run.is_empty() => lines[at].push(std::mem::take(&mut run)),
                (None, _) => {}
            }
        }
        if !run.is_empty() {
            lines[at].push(run);
        }
    }
    Plotted { axis, zero_y, bars, lines }
}

/// Which of the places along the bottom get a label: about `room` of them, evenly, the first always.
pub fn label_places(places: usize, room: usize) -> Vec<usize> {
    if places == 0 || room == 0 {
        return Vec::new();
    }
    let step = places.div_ceil(room).max(1);
    (0..places).step_by(step).collect()
}

// ---- diagram ---------------------------------------------------------------------------------------------------------------

/// A box of a diagram: what it is called, and what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Boxed {
    pub id: String,
    pub label: String,
}

/// An arrow, from the box at `from` to the box at `to` of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub from: usize,
    pub to: usize,
    pub label: String,
}

/// A `diagram`, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagram {
    pub boxes: Vec<Boxed>,
    pub links: Vec<Link>,
    /// The ranks run from the left to the right (`direction: right`), and not from the top down.
    pub across: bool,
    /// Whether anything was left out: boxes, or arrows.
    pub cut: bool,
}

impl Diagram {
    /// What a `diagram` node says, or `None` when it has no box to draw.
    pub fn of(props: &Map<String, Value>) -> Option<Diagram> {
        let list = props.get("nodes").and_then(Value::as_array)?;
        let mut cut = list.len() > DIAGRAM_NODES;
        let mut boxes: Vec<Boxed> = Vec::new();
        for item in list.iter().take(DIAGRAM_NODES) {
            let (id, label) = match item {
                Value::Object(spec) => {
                    let id = words(spec.get("id"), WORD_CHARS);
                    let label = words(spec.get("label").or(spec.get("text")), WORD_CHARS);
                    let label = if label.is_empty() { id.clone() } else { label };
                    (id, label)
                }
                other => {
                    let word = words(Some(other), WORD_CHARS);
                    (word.clone(), word)
                }
            };
            // A box with no id cannot be pointed at and one with an id that is taken is the first one again: neither is drawn twice.
            if id.is_empty() || boxes.iter().any(|known| known.id == id) {
                continue;
            }
            boxes.push(Boxed { id, label });
        }
        if boxes.is_empty() {
            return None;
        }
        let at = |id: &str| boxes.iter().position(|known| known.id == id);
        let mut links: Vec<Link> = Vec::new();
        let asked = props.get("edges").and_then(Value::as_array);
        if asked.is_some_and(|list| list.len() > DIAGRAM_EDGES) {
            cut = true;
        }
        for item in asked.into_iter().flatten().take(DIAGRAM_EDGES) {
            let (from, to, label) = match item {
                Value::Array(parts) => (words(parts.first(), WORD_CHARS), words(parts.get(1), WORD_CHARS), words(parts.get(2), WORD_CHARS)),
                Value::Object(spec) => (words(spec.get("from"), WORD_CHARS), words(spec.get("to"), WORD_CHARS), words(spec.get("label").or(spec.get("text")), WORD_CHARS)),
                _ => continue,
            };
            let (Some(from), Some(to)) = (at(&from), at(&to)) else { continue };
            if from == to || links.iter().any(|link| link.from == from && link.to == to) {
                continue;
            }
            links.push(Link { from, to, label });
        }
        let across = props.get("direction").and_then(Value::as_str) == Some("right");
        Some(Diagram { boxes, links, across, cut })
    }
}

/// How high a box is, and how wide: a letter is `LETTER` wide, with `BOX_PAD` before and after, no narrower than `BOX_LEAST` and no wider than `BOX_MOST`.
pub const BOX_H: f32 = 28.0;
pub const LETTER: f32 = 6.6;
pub const BOX_PAD: f32 = 10.0;
pub const BOX_LEAST: f32 = 48.0;
pub const BOX_MOST: f32 = 200.0;
/// The room between two ranks, which is where the arrows run, between two boxes of a rank, and at the edge of the figure.
pub const RANK_GAP: f32 = 36.0;
pub const BOX_GAP: f32 = 16.0;
pub const EDGE: f32 = 8.0;

/// The width of a box that says `label`.
pub fn box_width(label: &str) -> f32 {
    (label.chars().count() as f32 * LETTER + 2.0 * BOX_PAD).clamp(BOX_LEAST, BOX_MOST)
}

/// A box in its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// An arrow: where it leaves a box and where it arrives at the other, and whether it runs against the ranks (it closes a cycle).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Route {
    pub link: usize,
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub back: bool,
}

/// A diagram laid out.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub width: f32,
    pub height: f32,
    pub boxes: Vec<Placed>,
    pub routes: Vec<Route>,
    /// The rank of each box.
    pub ranks: Vec<usize>,
}

/// The rank of each box, and which arrows close a cycle. A box is one step on from every box that points to it by an arrow that is not a closing one: the first arrow that leads back to a box that the walk is still in
/// is the one that closes the cycle, and it runs against the ranks. The walk starts at the boxes in the order of the list, and follows the arrows in the order of the list.
fn ranks_of(count: usize, links: &[Link]) -> (Vec<usize>, Vec<bool>) {
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (at, link) in links.iter().enumerate() {
        out[link.from].push(at);
    }
    // 0: not reached, 1: the walk is in it, 2: it is done.
    let mut state = vec![0u8; count];
    let mut back = vec![false; links.len()];
    let mut finished = Vec::with_capacity(count);
    for start in 0..count {
        if state[start] != 0 {
            continue;
        }
        // The walk keeps its own stack: a chain of forty boxes is no depth of the program's.
        let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
        state[start] = 1;
        while let Some(&(node, next)) = stack.last() {
            if let Some(&link) = out[node].get(next) {
                stack.last_mut().expect("the stack has what was read").1 += 1;
                let to = links[link].to;
                match state[to] {
                    0 => {
                        state[to] = 1;
                        stack.push((to, 0));
                    }
                    1 => back[link] = true,
                    _ => {}
                }
            } else {
                state[node] = 2;
                finished.push(node);
                stack.pop();
            }
        }
    }
    let mut rank = vec![0usize; count];
    for &node in finished.iter().rev() {
        for &link in &out[node] {
            if !back[link] {
                let to = links[link].to;
                rank[to] = rank[to].max(rank[node] + 1);
            }
        }
    }
    (rank, back)
}

/// The order of the boxes in each rank: the order of the list, then moved a few times so that each box stands near the middle of the boxes it is joined to in the rank before (and then after) it.
fn order_of(ranks: &[usize], links: &[Link], back: &[bool]) -> Vec<Vec<usize>> {
    let depth = ranks.iter().copied().max().unwrap_or(0) + 1;
    let mut rows: Vec<Vec<usize>> = vec![Vec::new(); depth];
    for (node, rank) in ranks.iter().enumerate() {
        rows[*rank].push(node);
    }
    let mut place = vec![0f32; ranks.len()];
    let settle = |rows: &[Vec<usize>], place: &mut [f32]| {
        for row in rows {
            for (at, node) in row.iter().enumerate() {
                place[*node] = at as f32;
            }
        }
    };
    settle(&rows, &mut place);
    for sweep in 0..4 {
        let down = sweep % 2 == 0;
        let order: Vec<usize> = if down { (1..depth).collect() } else { (0..depth.saturating_sub(1)).rev().collect() };
        for rank in order {
            let mut keyed: Vec<(f32, usize, usize)> = rows[rank]
                .iter()
                .enumerate()
                .map(|(at, &node)| {
                    let near: Vec<f32> = links
                        .iter()
                        .enumerate()
                        .filter(|(index, _)| !back[*index])
                        .filter_map(|(_, link)| match down {
                            true if link.to == node => Some(place[link.from]),
                            false if link.from == node => Some(place[link.to]),
                            _ => None,
                        })
                        .collect();
                    let middle = if near.is_empty() { at as f32 } else { near.iter().sum::<f32>() / near.len() as f32 };
                    (middle, at, node)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
            rows[rank] = keyed.into_iter().map(|(_, _, node)| node).collect();
            settle(&rows, &mut place);
        }
    }
    rows
}

/// Where every box and arrow of a diagram stands. The figure is as wide and as high as its boxes need and no more, and is `EDGE` from them all round.
pub fn lay_out(diagram: &Diagram) -> Drawn {
    let count = diagram.boxes.len();
    let (ranks, back) = ranks_of(count, &diagram.links);
    let rows = order_of(&ranks, &diagram.links, &back);
    let size = |node: usize| (box_width(&diagram.boxes[node].label), BOX_H);
    let across = diagram.across;
    // `main` runs along the ranks and `cross` across them: for a figure that runs down, main is the height.
    let main_of = |node: usize| if across { size(node).0 } else { size(node).1 };
    let cross_of = |node: usize| if across { size(node).1 } else { size(node).0 };
    let gap_cross = if across { BOX_GAP.min(12.0) } else { BOX_GAP };
    let rank_main: Vec<f32> = rows.iter().map(|row| row.iter().map(|&node| main_of(node)).fold(0.0, f32::max)).collect();
    let rank_cross: Vec<f32> = rows.iter().map(|row| row.iter().map(|&node| cross_of(node)).sum::<f32>() + gap_cross * row.len().saturating_sub(1) as f32).collect();
    let cross_all = rank_cross.iter().copied().fold(0.0, f32::max);
    let mut boxes = vec![Placed { x: 0.0, y: 0.0, w: 0.0, h: 0.0 }; count];
    let mut main_at = EDGE;
    for (rank, row) in rows.iter().enumerate() {
        let mut cross_at = EDGE + (cross_all - rank_cross[rank]) / 2.0;
        for &node in row {
            let (w, h) = size(node);
            let main_pos = main_at + (rank_main[rank] - main_of(node)) / 2.0;
            let (x, y) = if across { (main_pos, cross_at) } else { (cross_at, main_pos) };
            boxes[node] = Placed { x, y, w, h };
            cross_at += cross_of(node) + gap_cross;
        }
        main_at += rank_main[rank] + RANK_GAP;
    }
    let main_all = main_at - RANK_GAP + EDGE;
    let (width, height) = if across { (main_all, cross_all + 2.0 * EDGE) } else { (cross_all + 2.0 * EDGE, main_all) };
    let routes = diagram
        .links
        .iter()
        .enumerate()
        .map(|(index, link)| {
            let (a, b) = (boxes[link.from], boxes[link.to]);
            let against = back[index];
            let (from, to) = if across {
                if against { ((a.x, a.y + a.h / 2.0), (b.x + b.w, b.y + b.h / 2.0)) } else { ((a.x + a.w, a.y + a.h / 2.0), (b.x, b.y + b.h / 2.0)) }
            } else if against {
                ((a.x + a.w / 2.0, a.y), (b.x + b.w / 2.0, b.y + b.h))
            } else {
                ((a.x + a.w / 2.0, a.y + a.h), (b.x + b.w / 2.0, b.y))
            };
            Route { link: index, from, to, back: against }
        })
        .collect();
    Drawn { width, height, boxes, routes, ranks }
}

/// The three points of the head of an arrow that ends at `to`, coming from `from`: its tip is `to`, and it is `size` long.
pub fn arrow_head(from: (f32, f32), to: (f32, f32), size: f32) -> [(f32, f32); 3] {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = (dx * dx + dy * dy).sqrt();
    if length < f32::EPSILON {
        return [to, to, to];
    }
    let (ux, uy) = (dx / length, dy / length);
    let base = (to.0 - ux * size, to.1 - uy * size);
    let half = size * 0.45;
    [to, (base.0 - uy * half, base.1 + ux * half), (base.0 + uy * half, base.1 - ux * half)]
}

#[cfg(test)]
mod tests;
