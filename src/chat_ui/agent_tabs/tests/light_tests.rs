//! What keeps the light of a tab's list on the row that was pointed at, the order of the rows while words are typed, and where the first arrow lands: the plan is data, so none of it needs a window.

use super::*;

fn who(name: &str, own: bool) -> Who {
    Who { id: crate::catalogue::slug(name), name: name.into(), key: crate::vendors::by_name(name).map(|vendor| vendor.spec().key), own, command: String::new() }
}

fn row(value: &str, title: &str, current: bool) -> ModelRow {
    ModelRow { value: value.into(), title: title.into(), tip: None, thinks: false, group: String::new(), current }
}

fn model(who: &Who, row: &ModelRow) -> Entry {
    Entry::Model(pick_of(who, row))
}

#[test]
fn a_row_is_known_by_its_agent_and_its_value_and_a_line_that_is_no_row_is_known_by_nothing() {
    let (claude, codex) = (who("Claude Code", true), who("Codex", false));
    let (a, b) = (row("a", "A", false), row("b", "B", false));
    assert_eq!(identity(&model(&claude, &a)), identity(&model(&claude, &a)));
    assert_ne!(identity(&model(&claude, &a)), identity(&model(&claude, &b)), "another value is another row");
    assert_ne!(identity(&model(&claude, &a)), identity(&model(&codex, &a)), "and so is the same value of another agent");
    assert_eq!(identity(&model(&claude, &row("a", "Another title", true))), identity(&model(&claude, &a)), "a title, or the mark of what is in use, does not make another row");
    for line in [Entry::Rule, Entry::Nothing, Entry::Group("x".into()), Entry::Reading, Entry::Quiet("q")] {
        assert_eq!(identity(&line), None, "{line:?} is no row");
    }
    assert!(identity(&Entry::Fast).is_some() && identity(&Entry::Continue(codex)).is_some());
}

#[test]
fn the_light_follows_the_row_it_was_on_when_the_list_changes_around_it() {
    let claude = who("Claude Code", true);
    let plan = |values: &[&str]| -> Vec<Entry> { values.iter().map(|value| model(&claude, &row(value, value, false))).collect() };
    let find = |plan: &[Entry], was: &Option<String>| plan.iter().position(|entry| identity(entry) == *was);
    let was = identity(&plan(&["a", "b", "c"])[1]);
    assert_eq!(find(&plan(&["x", "a", "b", "c"]), &was), Some(2), "a model that comes in above does not move the light off its row");
    assert_eq!(find(&plan(&["c", "b", "a"]), &was), Some(1));
    assert_eq!(find(&plan(&["a", "c"]), &was), None, "a row that went leaves none lit: nobody takes a model they did not point at");
}

#[test]
fn rows_keep_the_order_they_had_while_the_catalogue_is_told_again_and_new_rows_come_last() {
    let values = |rows: &[ModelRow]| rows.iter().map(|row| row.value.clone()).collect::<Vec<_>>();
    let before = vec![row("a", "A", false), row("b", "B", false), row("c", "C", false)];
    let now = vec![row("c", "C", true), row("x", "X", false), row("a", "A", false), row("b", "B", false), row("y", "Y", false)];
    let kept = keep_order(&before, now);
    assert_eq!(values(&kept), ["a", "b", "c", "x", "y"], "the rows that were there stand as they stood, the new ones after them in the order they were told");
    assert!(kept[2].current, "what the agent says of a row is what it says now, wherever the row stands");
    assert_eq!(values(&keep_order(&before, vec![row("c", "C", false), row("a", "A", false)])), ["a", "c"], "a row that went is gone");
    assert_eq!(values(&keep_order(&[], vec![row("q", "Q", false), row("p", "P", false)])), ["q", "p"], "with nothing before, the order is the one told");
    assert_eq!(keep_order(&before, kept.clone()), kept, "an order that was kept is kept, so that a list that is told again and again is not a change each time");
}

#[test]
fn the_first_arrow_lands_on_the_model_in_use_where_nothing_is_lit_or_typed() {
    let claude = who("Claude Code", true);
    let plan = vec![Entry::Group("g".into()), model(&claude, &row("a", "A", false)), model(&claude, &row("b", "B", true)), model(&claude, &row("c", "C", false))];
    assert_eq!(first_arrow(&plan, None, ""), Some(2));
    assert_eq!(first_arrow(&plan, None, "   "), Some(2), "spaces are nothing typed");
    assert_eq!(first_arrow(&plan, Some(1), ""), None, "a row that is lit is walked from");
    assert_eq!(first_arrow(&plan, None, "c"), None, "with words typed the walk is the list's own: the first row that is left is lit already");
    let none = vec![model(&claude, &row("a", "A", false))];
    assert_eq!(first_arrow(&none, None, ""), None, "no model is in use here: the arrow goes where it always went");
}
