//! What a list of six hundred models draws (b4282): no more than `MOST_DRAWN` of them, the model in use and the starred ones wherever they stand, and a last line that says how many were left
//! out. A list that has no more than that is drawn whole, as it always was. These are logic, not look: the plan is plain data.
use super::*;
use chat_options::{ModelControl, ModelRow};

/// `count` models of `groups` groups, in the order an agent lists them: `g0/m000`, `g0/m001` … The one at `current` is the model in use.
fn models(count: usize, groups: usize, current: Option<usize>) -> Vec<ModelRow> {
    (0..count)
        .map(|at| {
            let group = at * groups / count;
            ModelRow {
                value: format!("g{group}/m{at:03}"),
                title: format!("Model {at:03}"),
                tip: None,
                thinks: false,
                group: format!("Group {group}"),
                current: current == Some(at),
            }
        })
        .collect()
}

fn control(rows: Vec<ModelRow>) -> ModelControl {
    ModelControl {
        id: "model".into(),
        chip: String::new(),
        level: None,
        mark: String::new(),
        searchable: true,
        rows,
        levels_id: None,
        levels_title: "Thinking".into(),
        levels: Vec::new(),
        levels_note: None,
        fast: None,
        context: None,
        forced: None,
        ran: None,
        recommended: Vec::new(),
        efforts: Vec::new(),
    }
}

fn drawn(lines: &[Line<'_>]) -> Vec<String> {
    lines.iter().filter_map(|line| if let Line::Model(row) = line { Some(row.value.clone()) } else { None }).collect()
}

fn labels(lines: &[Line<'_>]) -> Vec<String> {
    lines.iter().filter_map(|line| if let Line::Group(name) = line { Some(name.to_string()) } else { None }).collect()
}

fn in_use(row: &ModelRow) -> bool {
    row.current
}

#[test]
fn a_list_of_no_more_than_the_most_is_drawn_whole() {
    for count in [0, 1, MOST_DRAWN - 1, MOST_DRAWN] {
        let control = control(models(count, 3, None));
        let whole = plan(&control, "");
        let (kept, left) = capped(plan(&control, ""), &in_use);
        assert_eq!(left, 0, "{count} models");
        assert_eq!(kept, whole, "{count} models: the lines are the same ones, in the same order");
    }
}

#[test]
fn a_list_of_more_draws_the_first_rows_and_counts_the_rest() {
    let control = control(models(600, 5, None));
    let (kept, left) = capped(plan(&control, ""), &in_use);
    let shown = drawn(&kept);
    assert_eq!(shown.len(), MOST_DRAWN);
    assert_eq!(left, 600 - MOST_DRAWN);
    assert_eq!(shown.first().map(String::as_str), Some("g0/m000"), "the list opens as the agent listed it");
    assert_eq!(shown.last(), Some(&format!("g0/m{:03}", MOST_DRAWN - 1)), "and the rows that are drawn are the first ones");
    assert_eq!(labels(&kept), ["Group 0"], "a group that has no row drawn has no label: the rows that are drawn are all in the first of five groups of 120");
}

#[test]
fn the_model_in_use_stays_in_the_list_wherever_it_stood() {
    let control = control(models(600, 5, Some(437)));
    let (kept, left) = capped(plan(&control, ""), &in_use);
    let shown = drawn(&kept);
    assert_eq!(shown.len(), MOST_DRAWN + 1, "the first rows and the one that is in use");
    assert_eq!(shown.last().map(String::as_str), Some("g3/m437"));
    assert_eq!(left, 600 - MOST_DRAWN - 1);
    // Its label goes with it, so that the row is not read as a member of the group above.
    assert_eq!(labels(&kept).last().map(String::as_str), Some("Group 3"));
    assert!(matches!(kept[kept.len() - 2], Line::Group("Group 3")), "the label is the line before the row");
    // And the walk to it is the rows that are drawn, not the six hundred.
    assert_eq!(presses_to_in_use(&kept), Some(MOST_DRAWN + 2));
}

#[test]
fn a_starred_model_stays_wherever_it_stood_and_the_rest_are_counted() {
    let control = control(models(600, 5, None));
    let starred = ["g2/m250".to_string(), "g4/m599".to_string()];
    let (kept, left) = capped(plan(&control, ""), &|row| starred.contains(&row.value));
    let shown = drawn(&kept);
    assert_eq!(shown.len(), MOST_DRAWN + 2);
    assert!(shown.contains(&"g2/m250".to_string()) && shown.contains(&"g4/m599".to_string()));
    assert_eq!(left, 600 - MOST_DRAWN - 2);
}

#[test]
fn a_search_that_still_leaves_too_many_is_cut_in_the_same_way() {
    let control = control(models(600, 1, None));
    // `model` is in every title, so a query of it leaves all six hundred; a longer one leaves fewer than the most.
    let (kept, left) = capped(plan(&control, "model"), &in_use);
    assert_eq!((drawn(&kept).len(), left), (MOST_DRAWN, 600 - MOST_DRAWN));
    let few = control.rows.iter().filter(|row| matches(row, &words_of("model 05"))).count();
    assert!(few > 0 && few < MOST_DRAWN, "{few} models have `05` in them");
    let (kept, left) = capped(plan(&control, "model 05"), &in_use);
    assert_eq!((drawn(&kept).len(), left), (few, 0), "no cut where the rows are few");
}

#[test]
fn the_line_that_says_what_was_left_out_names_the_count_with_its_thousands() {
    assert!(more_words(480).contains("480"));
    assert!(more_words(1_200).contains("1,200"), "{}", more_words(1_200));
}
