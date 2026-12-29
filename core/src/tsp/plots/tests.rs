use super::*;
use serde_json::json;

fn props(value: Value) -> Map<String, Value> {
    value.as_object().cloned().expect("a table of props")
}

fn chart(value: Value) -> Option<Chart> {
    Chart::of(&props(value))
}

fn diagram(value: Value) -> Option<Diagram> {
    Diagram::of(&props(value))
}

/// Every number that a layout holds is a real one that stands in the plot.
fn inside(plotted: &Plotted, width: f32, height: f32) {
    let ok = |x: f32, y: f32| x.is_finite() && y.is_finite() && x >= -0.01 && x <= width + 0.01 && y >= -0.01 && y <= height + 0.01;
    for bar in &plotted.bars {
        assert!(ok(bar.x, bar.y) && ok(bar.x + bar.w, bar.y + bar.h), "{bar:?}");
    }
    for run in plotted.lines.iter().flatten() {
        assert!(run.iter().all(|(x, y)| ok(*x, *y)), "{run:?}");
    }
}

#[test]
fn a_chart_reads_one_row_of_numbers_or_a_list_of_series_with_their_names_labels_and_unit() {
    let flat = chart(json!({ "values": [1, 2, 3], "labels": ["a", "b", "c"], "unit": "ms", "name": "p50" })).expect("a chart");
    assert_eq!((flat.plot, flat.series.len(), flat.unit.as_str(), flat.labels.len()), (Plot::Bars, 1, "ms", 3));
    assert_eq!(flat.series[0], Series { name: "p50".into(), values: vec![Some(1.0), Some(2.0), Some(3.0)] });
    assert!(!flat.cut);
    let many = chart(json!({ "type": "line", "series": [{ "name": "a", "values": [1, 2] }, { "label": "b", "values": [3, null, 5] }] })).expect("a chart");
    assert_eq!(many.plot, Plot::Line);
    assert_eq!(many.series[1].name, "b", "`label` names a series as `name` does");
    assert_eq!(many.series[1].values, vec![Some(3.0), None, Some(5.0)], "null is a gap");
    assert_eq!(many.places(), 3, "the longest series sets the places");
    // `series` wins over `values`, and a word that is no type is the bars.
    let both = chart(json!({ "type": "pie", "values": [9], "series": [{ "values": [1] }] })).expect("a chart");
    assert_eq!((both.plot, both.series[0].values.clone()), (Plot::Bars, vec![Some(1.0)]));
}

#[test]
fn what_is_no_number_is_a_gap_and_a_chart_with_no_number_is_no_chart() {
    let odd = chart(json!({ "values": [1, "2", null, true, [3], {"a": 1}, 1e300, -1e300, 4] })).expect("a chart");
    assert_eq!(odd.series[0].values, vec![Some(1.0), None, None, None, None, None, None, None, Some(4.0)]);
    for nothing in [json!({}), json!({ "values": [] }), json!({ "values": [null, "x"] }), json!({ "values": "12345" }), json!({ "series": "x" }), json!({ "series": [1, "a", null] }), json!({ "series": [{ "values": [] }] })] {
        assert!(chart(nothing.clone()).is_none(), "{nothing}");
    }
}

#[test]
fn a_chart_is_cut_at_its_series_and_its_values_and_says_so() {
    let values: Vec<f64> = (0..CHART_VALUES + 36).map(|at| at as f64).collect();
    let long = chart(json!({ "values": values })).expect("a chart");
    assert_eq!(long.series[0].values.len(), CHART_VALUES);
    assert!(long.cut);
    let rows: Vec<Value> = (0..CHART_SERIES + 3).map(|at| json!({ "name": format!("s{at}"), "values": [at] })).collect();
    let wide = chart(json!({ "series": rows })).expect("a chart");
    assert_eq!(wide.series.len(), CHART_SERIES);
    assert!(wide.cut);
    let exact = chart(json!({ "values": (0..CHART_VALUES).collect::<Vec<_>>() })).expect("a chart");
    assert!(!exact.cut, "as many as are drawn is nothing left out");
    let labels = chart(json!({ "values": [1, 2], "labels": ["a", "b", "c", "d"] })).expect("a chart");
    assert_eq!((labels.labels.len(), labels.cut), (2, true), "a label with no place is left out");
}

#[test]
fn the_words_of_a_chart_are_one_line_and_short() {
    let loud = "x".repeat(500);
    let made = chart(json!({ "values": [1], "name": loud, "unit": loud, "labels": [loud] })).expect("a chart");
    assert_eq!(made.series[0].name.chars().count(), WORD_CHARS);
    assert_eq!(made.unit.chars().count(), UNIT_CHARS);
    assert_eq!(made.labels[0].chars().count(), WORD_CHARS);
    let lined = chart(json!({ "values": [1], "name": "a\nb\u{7}c\u{1b}[31m" })).expect("a chart");
    assert!(!lined.series[0].name.contains(['\n', '\u{7}', '\u{1b}']), "{:?}", lined.series[0].name);
}

#[test]
fn a_number_is_said_in_few_characters() {
    for (number, said) in [(0.0, "0"), (-0.0, "0"), (1.0, "1"), (0.5, "0.5"), (12.345, "12.35"), (9999.0, "9999"), (12_000.0, "12K"), (1_250_000.0, "1.25M"), (3e9, "3G"), (-2500.0, "-2500"), (-45_000.0, "-45K"), (0.001, "0")] {
        assert_eq!(short(number), said, "{number}");
    }
}

#[test]
fn the_bars_stand_on_zero_and_a_line_has_the_room_of_its_numbers() {
    let bars = chart(json!({ "values": [2, 4, 8] })).expect("a chart");
    assert_eq!(Axis::of(&bars), Axis { lo: 0.0, hi: 8.0 });
    let down = chart(json!({ "values": [-2, 4] })).expect("a chart");
    assert_eq!(Axis::of(&down), Axis { lo: -2.0, hi: 4.0 });
    let line = chart(json!({ "type": "line", "values": [100, 110] })).expect("a chart");
    let axis = Axis::of(&line);
    assert!(axis.lo < 100.0 && axis.lo > 99.0 && axis.hi > 110.0 && axis.hi < 111.0, "{axis:?}");
    let flat = chart(json!({ "type": "line", "values": [7, 7, 7] })).expect("a chart");
    let axis = Axis::of(&flat);
    assert!(axis.hi - axis.lo >= 0.99, "a range of nothing is a unit: {axis:?}");
    assert_eq!((axis.at(axis.lo - 5.0), axis.at(axis.hi + 5.0)), (0.0, 1.0), "a number that is off the scale is held at its edge");
}

#[test]
fn bars_are_as_high_as_their_numbers_stand_side_by_side_and_below_zero_when_they_are_negative() {
    let made = chart(json!({ "series": [{ "values": [10, -5] }, { "values": [5, 10] }] })).expect("a chart");
    let laid = plot(&made, 200.0, 150.0);
    assert_eq!(laid.bars.len(), 4);
    // The axis runs from -5 to 10: 150 high, so a unit is 10 points and zero is 50 from the bottom, 100 from the top.
    assert!((laid.zero_y - 100.0).abs() < 0.01, "{}", laid.zero_y);
    let first = laid.bars.iter().find(|bar| bar.series == 0 && bar.x < 100.0).expect("the first bar");
    assert!((first.h - 100.0).abs() < 0.01 && (first.y - 0.0).abs() < 0.01, "{first:?}");
    let below = laid.bars.iter().find(|bar| bar.series == 0 && bar.x >= 100.0).expect("the negative bar");
    assert!((below.y - laid.zero_y).abs() < 0.01 && (below.h - 50.0).abs() < 0.01, "{below:?}");
    let (a, b) = (laid.bars[0], laid.bars[1]);
    assert!(a.x + a.w <= b.x + 0.01 || b.x + b.w <= a.x + 0.01 || a.series != b.series, "the bars of a place stand side by side: {a:?} {b:?}");
    let left: Vec<&Bar> = laid.bars.iter().filter(|bar| bar.x < 100.0).collect();
    assert_eq!(left.len(), 2);
    assert!(left[0].x + left[0].w <= left[1].x + 0.01, "{left:?}");
    inside(&laid, 200.0, 150.0);
}

#[test]
fn a_line_is_broken_where_a_number_is_missing_and_stays_in_the_plot() {
    let made = chart(json!({ "type": "line", "values": [1, 2, null, 4, 5, null, null, 8] })).expect("a chart");
    let laid = plot(&made, 160.0, 80.0);
    let runs = &laid.lines[0];
    assert_eq!(runs.iter().map(Vec::len).collect::<Vec<_>>(), [2, 2, 1], "a gap ends a run, a run is as long as the numbers that touch");
    assert!(runs[0][1].0 > runs[0][0].0 && runs[0][1].1 < runs[0][0].1, "a bigger number is higher up");
    inside(&laid, 160.0, 80.0);
}

#[test]
fn nothing_a_plugin_sends_puts_a_bar_or_a_point_out_of_the_plot() {
    let mut rows = Vec::new();
    for at in 0..CHART_SERIES + 2 {
        rows.push(json!({ "values": (0..CHART_VALUES + 10).map(|place| if (place + at) % 7 == 0 { json!(null) } else { json!((place as f64 - 30.0) * 1e12 * (at as f64 + 1.0)) }).collect::<Vec<_>>() }));
    }
    for kind in ["bar", "line"] {
        let made = chart(json!({ "type": kind, "series": rows })).expect("a chart");
        for (width, height) in [(1.0, 1.0), (40.0, 20.0), (900.0, 300.0)] {
            inside(&plot(&made, width, height), width, height);
        }
    }
    let one = chart(json!({ "values": [5] })).expect("a chart");
    inside(&plot(&one, 100.0, 100.0), 100.0, 100.0);
}

#[test]
fn the_labels_that_fit_are_spread_along_the_bottom_and_the_first_is_one() {
    assert_eq!(label_places(5, 8), [0, 1, 2, 3, 4]);
    assert_eq!(label_places(20, 5), [0, 4, 8, 12, 16]);
    assert_eq!(label_places(64, 6), (0..64).step_by(11).collect::<Vec<_>>());
    assert!(label_places(0, 5).is_empty() && label_places(5, 0).is_empty());
}

#[test]
fn a_diagram_reads_its_boxes_and_arrows_and_drops_what_names_nothing() {
    let made = diagram(json!({
        "nodes": ["a", { "id": "b", "label": "Build" }, { "id": "c" }, "a", "", { "label": "no id" }, 7],
        "edges": [["a", "b"], ["b", "c", "ok"], { "from": "a", "to": "c", "label": "skip" }, ["a", "b"], ["b", "b"], ["a", "nowhere"], ["x"], "a->b", 5]
    }))
    .expect("a diagram");
    assert_eq!(made.boxes.iter().map(|one| (one.id.as_str(), one.label.as_str())).collect::<Vec<_>>(), [("a", "a"), ("b", "Build"), ("c", "c"), ("7", "7")]);
    assert_eq!(made.links.iter().map(|link| (link.from, link.to, link.label.as_str())).collect::<Vec<_>>(), [(0, 1, ""), (1, 2, "ok"), (0, 2, "skip")]);
    assert!(!made.across && !made.cut);
    assert!(diagram(json!({ "nodes": ["a"], "direction": "right" })).expect("a diagram").across);
    for nothing in [json!({}), json!({ "nodes": [] }), json!({ "nodes": "a b c" }), json!({ "nodes": ["", null, {}] }), json!({ "edges": [["a", "b"]] })] {
        assert!(diagram(nothing.clone()).is_none(), "{nothing}");
    }
}

#[test]
fn a_diagram_is_cut_at_its_boxes_and_arrows_and_says_so() {
    let nodes: Vec<String> = (0..DIAGRAM_NODES + 5).map(|at| format!("n{at}")).collect();
    let edges: Vec<Value> = (0..DIAGRAM_NODES + 4).map(|at| json!([format!("n{at}"), format!("n{}", at + 1)])).collect();
    let made = diagram(json!({ "nodes": nodes, "edges": edges })).expect("a diagram");
    assert_eq!(made.boxes.len(), DIAGRAM_NODES);
    assert!(made.cut);
    assert!(made.links.iter().all(|link| link.from < DIAGRAM_NODES && link.to < DIAGRAM_NODES), "an arrow to a box that was cut is no arrow");
    let few: Vec<String> = (0..DIAGRAM_NODES).map(|at| format!("n{at}")).collect();
    let all: Vec<Value> = few.iter().flat_map(|from| few.iter().map(move |to| json!([from, to]))).collect();
    let dense = diagram(json!({ "nodes": few, "edges": all })).expect("a diagram");
    assert!(dense.cut && dense.links.len() <= DIAGRAM_EDGES, "{}", dense.links.len());
    assert!(!diagram(json!({ "nodes": few })).expect("a diagram").cut);
}

#[test]
fn the_words_of_a_diagram_are_one_line_and_short() {
    let loud = "w".repeat(400);
    let made = diagram(json!({ "nodes": [{ "id": loud, "label": loud }, "b\nc\u{1b}[2J"], "edges": [[loud, "bc", loud]] })).expect("a diagram");
    assert!(made.boxes[0].id.chars().count() <= WORD_CHARS && made.boxes[0].label.chars().count() <= WORD_CHARS);
    assert!(!made.boxes[1].label.contains(['\n', '\u{1b}']), "{:?}", made.boxes[1].label);
    assert!(made.links.iter().all(|link| link.label.chars().count() <= WORD_CHARS));
}

fn ids(list: &[&str]) -> Vec<Value> {
    list.iter().map(|id| json!(id)).collect()
}

#[test]
fn the_ranks_of_a_chain_a_diamond_and_a_cycle_run_one_step_on_from_what_points_to_them() {
    let chain = diagram(json!({ "nodes": ids(&["a", "b", "c"]), "edges": [["a", "b"], ["b", "c"]] })).expect("a diagram");
    assert_eq!(lay_out(&chain).ranks, [0, 1, 2]);
    let diamond = diagram(json!({ "nodes": ids(&["a", "b", "c", "d"]), "edges": [["a", "b"], ["a", "c"], ["b", "d"], ["c", "d"]] })).expect("a diagram");
    assert_eq!(lay_out(&diamond).ranks, [0, 1, 1, 2]);
    let skip = diagram(json!({ "nodes": ids(&["a", "b", "c"]), "edges": [["a", "b"], ["b", "c"], ["a", "c"]] })).expect("a diagram");
    assert_eq!(lay_out(&skip).ranks, [0, 1, 2], "a box is as far on as its longest way");
    let cycle = diagram(json!({ "nodes": ids(&["a", "b", "c"]), "edges": [["a", "b"], ["b", "c"], ["c", "a"]] })).expect("a diagram");
    let drawn = lay_out(&cycle);
    assert_eq!(drawn.ranks, [0, 1, 2]);
    assert_eq!(drawn.routes.iter().map(|route| route.back).collect::<Vec<_>>(), [false, false, true], "the arrow that closes the cycle runs against the ranks");
    let alone = diagram(json!({ "nodes": ids(&["a", "b"]) })).expect("a diagram");
    assert_eq!(lay_out(&alone).ranks, [0, 0], "boxes that nothing joins are in the first rank");
}

#[test]
fn every_box_stands_inside_the_figure_and_no_two_of_a_rank_touch() {
    let made = diagram(json!({
        "nodes": ids(&["start", "load the configuration", "a", "b", "c", "d", "end"]),
        "edges": [["start", "load the configuration"], ["load the configuration", "a"], ["load the configuration", "b"], ["a", "c"], ["b", "c"], ["b", "d"], ["c", "end"], ["d", "end"], ["end", "start"]]
    }))
    .expect("a diagram");
    for across in [false, true] {
        let mut flat = made.clone();
        flat.across = across;
        let drawn = lay_out(&flat);
        for placed in &drawn.boxes {
            assert!(placed.x >= EDGE - 0.01 && placed.y >= EDGE - 0.01 && placed.x + placed.w <= drawn.width - EDGE + 0.01 && placed.y + placed.h <= drawn.height - EDGE + 0.01, "{placed:?} in {}x{}", drawn.width, drawn.height);
        }
        for (a, one) in drawn.boxes.iter().enumerate() {
            for (b, two) in drawn.boxes.iter().enumerate().skip(a + 1) {
                let apart = one.x + one.w <= two.x || two.x + two.w <= one.x || one.y + one.h <= two.y || two.y + two.h <= one.y;
                assert!(apart, "box {a} and box {b} touch (across: {across}): {one:?} {two:?}");
            }
        }
    }
}

#[test]
fn a_figure_that_runs_down_has_its_ranks_one_under_the_other_and_one_that_runs_right_has_them_side_by_side() {
    let nodes = ids(&["a", "b", "c"]);
    let edges = json!([["a", "b"], ["b", "c"]]);
    let down = lay_out(&diagram(json!({ "nodes": nodes, "edges": edges })).expect("a diagram"));
    assert!(down.boxes[0].y < down.boxes[1].y && down.boxes[1].y < down.boxes[2].y);
    assert!(down.boxes[1].y - (down.boxes[0].y + down.boxes[0].h) >= RANK_GAP - 0.01, "the arrows have their room");
    let right = lay_out(&diagram(json!({ "nodes": nodes, "edges": edges, "direction": "right" })).expect("a diagram"));
    assert!(right.boxes[0].x < right.boxes[1].x && right.boxes[1].x < right.boxes[2].x);
    assert!(right.width > down.width && right.height < down.height);
}

#[test]
fn an_arrow_leaves_one_box_and_arrives_at_the_edge_of_the_other() {
    let made = diagram(json!({ "nodes": ids(&["a", "b"]), "edges": [["a", "b"]] })).expect("a diagram");
    let drawn = lay_out(&made);
    let (a, b, route) = (drawn.boxes[0], drawn.boxes[1], drawn.routes[0]);
    assert_eq!(route.from, (a.x + a.w / 2.0, a.y + a.h), "it leaves the foot of the box it is from");
    assert_eq!(route.to, (b.x + b.w / 2.0, b.y), "and arrives at the head of the one it is to");
    let head = arrow_head(route.from, route.to, 8.0);
    assert_eq!(head[0], route.to, "the tip is where it arrives");
    assert!(head[1].1 < route.to.1 && head[2].1 < route.to.1, "the head is behind the tip, on the side the arrow comes from");
    assert!((head[1].0 - route.to.0).abs() > 1.0 && (head[2].0 - route.to.0).abs() > 1.0);
    assert_eq!(arrow_head((3.0, 3.0), (3.0, 3.0), 8.0), [(3.0, 3.0); 3], "an arrow of no length has no head to speak of");
}

#[test]
fn a_box_is_as_wide_as_its_words_between_a_least_and_a_most() {
    assert_eq!(box_width(""), BOX_LEAST);
    assert_eq!(box_width("ab"), BOX_LEAST);
    assert!(box_width("a longer label than that") > box_width("a label"));
    assert_eq!(box_width(&"w".repeat(400)), BOX_MOST);
}

#[test]
fn the_most_that_can_be_sent_is_laid_out_at_once_and_with_real_numbers() {
    let nodes: Vec<String> = (0..DIAGRAM_NODES).map(|at| format!("box number {at}")).collect();
    let started = std::time::Instant::now();
    let shapes: [Vec<Value>; 4] = [
        // One chain.
        nodes.windows(2).map(|pair| json!([pair[0], pair[1]])).collect(),
        // Every box points at every other one: a cycle everywhere.
        nodes.iter().flat_map(|from| nodes.iter().map(move |to| json!([from, to]))).collect(),
        // One box that points at all the rest.
        nodes.iter().skip(1).map(|to| json!([nodes[0], to])).collect(),
        // A ring.
        (0..DIAGRAM_NODES).map(|at| json!([nodes[at], nodes[(at + 1) % DIAGRAM_NODES]])).collect(),
    ];
    for edges in shapes {
        for direction in ["down", "right"] {
            let made = diagram(json!({ "nodes": nodes, "edges": edges, "direction": direction })).expect("a diagram");
            let drawn = lay_out(&made);
            assert!(drawn.width.is_finite() && drawn.height.is_finite() && drawn.width > 0.0 && drawn.height > 0.0);
            assert!(drawn.boxes.iter().all(|one| one.x.is_finite() && one.y.is_finite()));
            assert!(drawn.routes.iter().all(|route| [route.from.0, route.from.1, route.to.0, route.to.1].iter().all(|n| n.is_finite())));
            assert_eq!(drawn.routes.len(), made.links.len());
        }
    }
    assert!(started.elapsed() < crate::testkit::slack_for(std::time::Duration::from_secs(5)), "the most a plugin may send is laid out at once, not in {:?}", started.elapsed());
}
