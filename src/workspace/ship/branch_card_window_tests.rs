//! The popover of the Branch view as a card, in a window (b123, the first point): the block stands in a card with 12 points of room all round,
//! every commit has its age at the right edge, the fork row wears the base's name before its age, and the panel (the same block, wide) has
//! none of these: its rows are what they were, without ages.

#[cfg(unix)]
use super::*;

/// The names of what the card adds, from the boxes that are drawn.
#[cfg(unix)]
fn ages(names: &BTreeMap<String, [f32; 4]>) -> Vec<&String> {
    names.keys().filter(|name| name.starts_with("branch-age-")).collect()
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_popover_is_a_card_with_twelve_points_round_the_block_an_age_at_the_right_of_every_commit_and_the_tag_on_the_fork_row(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("card-popover"), project("card-popover", true));
    gh.view(&view_of(15, "feature", "CONFLICTING", &passed()));
    let scene = scene(cx, (480.0, 700.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);

    show(cx, &scene, "branch-", "branch-view");
    let names = show(cx, &scene, "branch-", "branch-card");
    assert!(cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_some()), "this is the popover");
    let root = folder_of(cx, &scene);
    let plan = cx.update(|cx| scene.workspace.read(cx).branch_plan_of(&root, cx)).expect("a plan");

    // The card is as tall as the block's parts and the room above and below them, and the block stands 12 points in from its edges.
    let (card, block) = (names["branch-card"], names["branch-view"]);
    let told = crate::workspace::card::branch_view::card_height(&plan);
    assert!((card[3] - told).abs() < 1.0, "the card is as tall as the plan says ({told}): {card:?}");
    assert!((block[0] - (card[0] + 12.0)).abs() < 0.6 && (block[1] - (card[1] + 12.0)).abs() < 0.6, "12 points of room above and at the left: {block:?} in {card:?}");
    assert!((block[2] - (card[2] - 24.0)).abs() < 0.6, "and as much at the right: {block:?} in {card:?}");
    assert!((card[1] + card[3] - (block[1] + block[3]) - 12.0).abs() < 0.6, "and at the foot: {block:?} in {card:?}");

    // An age at the right of every commit, flush with the right edge of the verdict's words and of the head's.
    assert_eq!(plan.rows.len(), 3, "the clash, the commit of his, the fork: {:?}", plan.rows);
    let edge = names["branch-verdict"][0] + names["branch-verdict"][2];
    assert_eq!(ages(&names), ["branch-age-0", "branch-age-1", "branch-age-2"], "{:?}", names.keys().collect::<Vec<_>>());
    for ix in 0..3 {
        let (age, row) = (names[&format!("branch-age-{ix}")], names[&format!("branch-row-{ix}")]);
        assert!((age[0] + age[2] - edge).abs() < 0.6, "the age of row {ix} ends at the right edge ({edge}): {age:?}");
        assert!(age[1] >= row[1] - 0.1 && age[1] + age[3] <= row[1] + row[3] + 0.1, "and stands in its own row: {age:?} in {row:?}");
    }

    // The tag is on the fork row only, before its age, and in the row's height.
    let (tag, fork) = (names["branch-tag"], names["branch-row-2"]);
    assert_eq!(names.keys().filter(|name| name.starts_with("branch-tag")).count(), 1, "one tag");
    assert!(tag[1] >= fork[1] && tag[1] + tag[3] <= fork[1] + fork[3], "the tag is on the fork row: {tag:?} in {fork:?}");
    assert!(tag[0] + tag[2] <= names["branch-age-2"][0], "and before the age: {tag:?}");
    assert_eq!(plan.rows[2].tag.as_deref(), Some("main"));
    let _ = fs::remove_dir_all(&repo);
}

#[cfg(unix)]
#[gpui_kit::test]
fn the_panel_draws_the_same_block_without_a_card_without_ages_and_without_the_tag(cx: &mut TestAppContext) {
    let (gh, repo) = (StandIn::new("card-panel"), project("card-panel", true));
    gh.view(&view_of(15, "feature", "CONFLICTING", &passed()));
    let scene = scene(cx, (1280.0, 800.0), &repo, &[PANE], true);
    until(cx, &scene, "the chip never came", |ws| ws.branch_chip_of(PANE).is_some());
    press_chip(cx, &scene);

    show(cx, &scene, "branch-", "branch-view");
    let names = show(cx, &scene, "branch-", "branch-row-2");
    assert!(!cx.update(|cx| scene.workspace.read(cx).files.card.ship.popover.is_some()), "this is the panel");
    assert!(ages(&names).is_empty() && !names.contains_key("branch-tag") && !names.contains_key("branch-card"), "{:?}", names.keys().collect::<Vec<_>>());
    // The block is as tall as it was: the plan's own height, with its gap at the foot.
    let root = folder_of(cx, &scene);
    let plan = cx.update(|cx| scene.workspace.read(cx).branch_plan_of(&root, cx)).expect("a plan");
    let told = crate::workspace::card::branch_view::height(&plan);
    assert!((names["branch-view"][3] - told).abs() < 1.0, "the panel's block is {told} points tall: {:?}", names["branch-view"]);
    // And the plan it was drawn from has the ages and the tag: they are the popover's to draw.
    assert!(plan.rows.iter().all(|line| line.age.is_some()) && plan.rows.iter().filter(|line| line.tag.is_some()).count() == 1, "{:?}", plan.rows);
    let _ = fs::remove_dir_all(&repo);
}
