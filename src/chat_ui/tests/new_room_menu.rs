//! Where a menu of the footer opens while the field of an empty Thread stands in the middle of the pane (`newroom::menu_place`, `build115` t1),
//! and how tall each menu is by its plan (`newroom::menus`): the rule that keeps the field where it is when a menu opens, the one pane height
//! at which it has to come down after all, and the arithmetic of the plans.

use crate::chat_options::{self, OtherControl, OtherKind, ValueRow};
#[cfg(unix)]
use crate::chat_options::{ModeControl, ModeRow};
use crate::chat_ui::field::{self, Shape};
use crate::chat_ui::newroom::{covers_head, menu_list_for, menu_place, menus, MenuPlace, MENU_HIGH, MENU_OVER_CHIP, MENU_UNDER_CHIP};
use gpui_kit::Anchor;

/// How far under the top of the card the chips of the foot line stand in a shape of the card: the line is right under the card (the owner's A910, way C: no gap), so 72 under the
/// top of the stacked card and 40 under the one row's (they were 80 and 44 before the card's controls were 24 and its first line 8 under its top; the model's chip is in the card:
/// `field::model_under`).
fn chip_under(shape: Shape) -> f32 {
    field::chip_under(shape)
}

/// How high the block of the room is in the middle of the pane when the card is `shape`: the card and the foot row under it, which holds its room whether anything stands in it
/// or not (`field::FOOT_ROW`, 24 since the owner's A910 and 20 since the line under the field is 20 high; 92 in all with the stacked card of 72, and the one row, 60, is 32 less). Nothing stands over the card: the foot line says where
/// the Thread works at every width, and the row over the field is the room's only for a Thread with no agent.
pub(super) fn block_of(shape: Shape) -> f32 {
    field::rest_height(shape) + field::FOOT_ROW
}

/// How far under the top of a pane `height` points tall the card of the field stands, with the block of the room (the card and its foot row)
/// in the middle of it: the same arithmetic as `the_rule_that_brings_the_field_down_is_the_height_of_the_list_and_the_room_over_the_field`.
pub(super) fn card_under_top(height: f32, shape: Shape) -> f32 {
    (height - block_of(shape)) / 2.0
}

/// How far the foot of that pane is under the top of the card.
fn foot_under_card(height: f32, shape: Shape) -> f32 {
    height - card_under_top(height, shape)
}

fn place_in(height: f32, menu: f32, shape: Shape) -> MenuPlace {
    menu_place(card_under_top(height, shape), foot_under_card(height, shape), menu, chip_under(shape))
}

/// The pane height from which a menu `menu` tall has its place over its chip, for a shape of the card: the room over the chip is the card's
/// distance from the top of the pane (the block is in the middle) and the chip's own, less the four that a menu ends over it. The chips are under the card now, so the
/// stacked card is `2 * menu - 44` (it was `2 * menu - 48` with the card of 80 and the line of 24, and `2 * menu - 29` with the chips in the card) and the one row, whose chips are nearer the
/// card's top, is `2 * menu - 12`: the one row's block and its chips both lost 4 (the card 44 to 40 and the line 24 to 20), which the arithmetic takes twice and once, so it did not move.
fn from_height(menu: f32, shape: Shape) -> f32 {
    2.0 * menu + block_of(shape) - 2.0 * (chip_under(shape) - MENU_OVER_CHIP)
}

/// A menu that fits between the chip and the head opens over the chip, one that does not but fits between the chip and the foot opens under it,
/// and one that fits in neither brings the field down. The edges are whole: a menu as tall as the room is in it.
#[test]
fn a_menu_opens_over_its_chip_where_it_clears_the_head_else_under_it_where_it_clears_the_foot_else_the_field_comes_down() {
    // The chip stands `chip` under the card's top (72 in the stacked card and 40 in the one row) and a menu ends 4 over it. A card 300 under the
    // top: `300 + chip` over the chip's top, less the 4.
    for shape in [Shape::Stacked, Shape::OneRow] {
        let chip = chip_under(shape);
        // The foot is 300 under the chip's own place, so the room under the chip is 300 less the chip's own height and the 4 it keeps: less than over it. (The chips of the foot line are
        // `field::FOOT_CHIP` high, 20: mended with build305, which had the 28 of the card's controls here, and again with the line of 20 that was 24.)
        let foot = chip + field::FOOT_CHIP + MENU_UNDER_CHIP + 300.0;
        assert_eq!(menu_place(300.0, foot, 200.0, chip), MenuPlace::Above, "{shape:?}");
        assert_eq!(menu_place(300.0, foot, chip + 300.0 - MENU_OVER_CHIP, chip), MenuPlace::Above, "{shape:?}: as tall as the room over the chip: it is in it");
        assert_eq!(menu_place(300.0, foot, chip + 300.0 - MENU_OVER_CHIP + 1.0, chip), MenuPlace::Glide, "{shape:?}: a point more, and the room under it is less");
        // The card is near the top (100): `100 + chip - 4` over the chip, and 500 from the card's top to the foot leaves 500 - chip - 20 - 4 under it.
        let under = 500.0 - chip - field::FOOT_CHIP - MENU_UNDER_CHIP;
        let over = 100.0 + chip - MENU_OVER_CHIP;
        let between = (over + 1.0).min(under);
        assert_eq!(menu_place(100.0, 500.0, between, chip), MenuPlace::Below, "{shape:?}");
        assert_eq!(menu_place(100.0, 500.0, under, chip), MenuPlace::Below, "{shape:?}");
        assert_eq!(menu_place(100.0, 500.0, under + 1.0, chip), MenuPlace::Glide, "{shape:?}: a point more and neither has room");
        assert_eq!(menu_place(100.0, 150.0, 200.0, chip), MenuPlace::Glide, "{shape:?}");
        assert_eq!(menu_place(0.0, 0.0, 0.0, chip), MenuPlace::Above, "{shape:?}: no menu is in no one's way");
    }
    // Mended to the new fact (build305, the owner's A910, and the composer's new numbers): the chips of the foot line are RIGHT under the card, with no gap (the line is 20
    // and its chips are 20), so 72 under the top of the stacked card (it was 80, and 84 before the line stood under the card) and 40 under the one row's (it was 44, and 48), and the model's chip is
    // in the card: 40 and 8 under its top (it was 44 and 8). A menu of 336 ends over the chip of the one row exactly where the room over it ends (300 + 40 - 4), as 340 did over its 44.
    assert_eq!(chip_under(Shape::Stacked), 72.0);
    assert_eq!(chip_under(Shape::OneRow), 40.0);
    assert_eq!(field::model_under(Shape::Stacked), 40.0);
    assert_eq!(field::model_under(Shape::OneRow), 8.0);
    assert_eq!(menu_place(300.0, 400.0, 336.0, 40.0), MenuPlace::Above);
    assert_eq!(menu_place(100.0, 500.0, 200.0, 40.0), MenuPlace::Below);
}

/// A menu that clears the head is the same fact as a list of its reach that does not cover it (`covers_head`): the field is brought down for a
/// menu by the rule that brings it down for a list of offers, so the two cannot disagree.
#[test]
fn a_menu_clears_the_head_exactly_where_the_list_of_its_reach_does() {
    for shape in [Shape::Stacked, Shape::OneRow] {
        let chip = chip_under(shape);
        for anchor in (0..=700).step_by(7) {
            for menu in (0..=360).step_by(5) {
                let (anchor, menu) = (anchor as f32, menu as f32);
                let clears = menu_place(anchor, 10_000.0, menu, chip) == MenuPlace::Above;
                assert_eq!(clears, !covers_head(anchor, 0.0, menu_list_for(menu, chip)), "{shape:?}: card {anchor} under the top, menu {menu} tall");
            }
        }
    }
}

/// The chips of the footer stand under the middle of the pane (the card is 72 tall or 40 and its chips are near its foot), so the room under a chip is
/// always less than the room over it, and a menu that has no room over its chip has none under it either: `Below` is a place for a field that is
/// not in the middle, and the empty Thread never needs it.
#[test]
fn the_room_under_a_chip_is_never_more_than_the_room_over_it() {
    for shape in [Shape::Stacked, Shape::OneRow] {
        let chip = chip_under(shape);
        for height in 300..=1200 {
            let height = height as f32;
            let over = card_under_top(height, shape) + chip - MENU_OVER_CHIP;
            let under = foot_under_card(height, shape) - chip - field::FOOT_CHIP - MENU_UNDER_CHIP;
            assert!(under < over, "{shape:?} at {height}: {under} under the chip, {over} over it");
            for menu in (0..=360).step_by(10) {
                assert_ne!(place_in(height, menu as f32, shape), MenuPlace::Below, "{shape:?} at {height} a menu of {menu}");
            }
        }
    }
}

/// The table: a menu of 100, 230 and 360 points (a short mode menu, the model's first menu with its block, the most any menu is) over the heights of
/// a pane from 300 to 1200. A menu has its place over its chip from `2 * menu - 44` points of pane in the stacked card and from `2 * menu - 12` in the
/// one row (A868 to A874: the chips are under the card, so there is the card's own height more over them than there was): the block of the room is 32 lower, so the card
/// stands 16 lower in the pane, and the chips stand 32 nearer the card's top, so the room over a chip is 16 less, which is 32 more of pane. It never goes back to
/// bringing the field down as the pane grows, and a pane under that brings it down.
#[test]
fn a_menu_has_its_place_over_its_chip_from_the_pane_height_that_its_reach_needs_and_never_loses_it_again() {
    // Mended to the new fact: the stacked rule was `2 * menu - 48` (the card of 80 and the line of 24, so a block of 104 and chips 80 under the top) and is `- 44` with the card of 72 and the
    // line of 20 (a block of 92, chips 72 under the top): 92 - 2 * (72 - 4). The one row's is the same `- 12` as before: 60 - 2 * (40 - 4).
    assert_eq!(from_height(100.0, Shape::Stacked), 2.0 * 100.0 - 44.0, "the stacked card's rule has the chips under the card");
    assert_eq!(from_height(100.0, Shape::OneRow), 2.0 * 100.0 - 12.0, "and the one row's is 32 more of pane");
    for shape in [Shape::Stacked, Shape::OneRow] {
        for menu in [100.0f32, 230.0, MENU_HIGH] {
            let from = from_height(menu, shape);
            let mut had = false;
            for height in (300..=1200).step_by(25) {
                let height = height as f32;
                let place = place_in(height, menu, shape);
                assert_eq!(place == MenuPlace::Above, height >= from, "{shape:?}: a menu of {menu} in a pane of {height} (from {from}): {place:?}");
                assert_eq!(place == MenuPlace::Glide, height < from, "{shape:?}: a menu of {menu} in a pane of {height} (from {from}): {place:?}");
                if place == MenuPlace::Above {
                    had = true;
                }
                assert!(!had || place == MenuPlace::Above, "{shape:?}: the place is kept as the pane grows: {height}");
            }
        }
    }
    // The old rule took every menu for 360: a pane under 691 brought the field down for every one of them, and a 230 one has room from 416 now (it was 412 with the card of 80 and the line of 24,
    // and 431 before). Mended to the new fact: the two figures at 414 and 418 were 410 and 414.
    assert_eq!(place_in(560.0, MENU_HIGH, Shape::Stacked), MenuPlace::Glide);
    assert_eq!(place_in(560.0, 230.0, Shape::Stacked), MenuPlace::Above, "the model's menu in a pane of 560 does not move the field any more");
    assert_eq!(place_in(414.0, 230.0, Shape::Stacked), MenuPlace::Glide);
    assert_eq!(place_in(418.0, 230.0, Shape::Stacked), MenuPlace::Above);
    // The one row: a 230 menu has room from 448, and the model's menu in a pane of 560 still does not move the field.
    assert_eq!(place_in(560.0, 230.0, Shape::OneRow), MenuPlace::Above);
    assert_eq!(place_in(446.0, 230.0, Shape::OneRow), MenuPlace::Glide);
    assert_eq!(place_in(450.0, 230.0, Shape::OneRow), MenuPlace::Above);
}

/// A menu opens over its chip (its foot held at the chip) or under it (its top held at the chip); the field coming down puts it over its chip at the
/// foot of the pane.
#[test]
fn the_corner_that_is_held_at_the_chip_is_the_foot_over_it_and_the_top_under_it() {
    assert_eq!(MenuPlace::Above.anchor(), Anchor::BottomLeft);
    assert_eq!(MenuPlace::Below.anchor(), Anchor::TopLeft);
    assert_eq!(MenuPlace::Glide.anchor(), Anchor::BottomLeft);
}

#[cfg(unix)]
fn mode_of(rows: &[(&str, &str)]) -> ModeControl {
    ModeControl {
        id: "mode".into(),
        chip: "Plan".into(),
        bar: "Plan".into(),
        rows: rows.iter().map(|(title, note)| ModeRow { value: title.to_lowercase(), title: title.to_string(), note: note.to_string(), current: false }).collect(),
        name: "Mode".into(),
        usual: false,
    }
}

fn values_of(rows: usize, note: Option<&str>) -> OtherControl {
    OtherControl {
        id: "sandbox".into(),
        name: "Sandbox".into(),
        kind: OtherKind::Values,
        note: note.map(str::to_string),
        rows: (0..rows).map(|n| ValueRow { value: format!("v{n}"), title: format!("Value {n}"), note: None, current: n == 0 }).collect(),
        chip: Some("workspace-write".into()),
        marked: false,
    }
}

/// The arithmetic of the plan of the mode's menu: the library's air (10), a row of 30 where the value has no note and one of 30 and the lines of its
/// note (14 each) where it has, two between rows. Mended for design39: a row of the menu is a row of the kit of cards, which has 6 points above and under its
/// words where it had 4, so a note of one line makes a row of 44 and not 41.
#[cfg(unix)]
#[test]
fn the_mode_menu_is_the_air_of_the_library_and_a_row_for_each_value_and_a_note_adds_its_lines() {
    assert_eq!(menus::mode(&mode_of(&[("Default", ""), ("Plan", ""), ("Auto", "")]), None), 10.0 + 3.0 * 30.0 + 2.0 * 2.0);
    // A note of one short line: 12 of padding, 18 for the name and 14.
    let one = menus::mode(&mode_of(&[("Plan", "Drafts a plan first")]), None);
    assert_eq!(one, 10.0 + 12.0 + 18.0 + 14.0);
    // A long note is counted in more lines, never fewer: 140 letters in 46 a line (the note stands under the picture and has the width of the row).
    let long = "x".repeat(140);
    let many = menus::mode(&mode_of(&[("Plan", long.as_str())]), None);
    assert_eq!(many, 10.0 + 12.0 + 18.0 + 4.0 * 14.0);
    assert!(many > one);
    // Eight rows with two lines each are more than a menu is let be: the menu scrolls past 360 and is taken as 360.
    let two_lines = "y".repeat(60);
    let tall = mode_of(&[("A", two_lines.as_str()); 8]);
    assert_eq!(menus::mode(&tall, None), MENU_HIGH);
}

/// b973: in a pane under 300 points the menu of a chip is as wide as the pane's room (`model_menu::room_of`), so its notes wrap sooner and the plan counts them in
/// more lines, at what is left of the room (the room less the padding, the dot and the gap), never at the width of a menu that is not drawn.
#[cfg(unix)]
#[test]
fn a_menu_that_is_as_wide_as_a_narrow_panes_room_counts_its_notes_in_more_lines() {
    let note = "z".repeat(60);
    // A note of the mode is 308 points wide in the widest menu: 46 letters of the small print (6.6 points each) a line, two lines for sixty; in a room of 218
    // points it is 174, 26 letters a line, three lines.
    let plan = mode_of(&[("Plan", note.as_str())]);
    assert_eq!(menus::mode(&plan, None), 10.0 + 12.0 + 18.0 + 2.0 * 14.0);
    assert_eq!(menus::mode(&plan, Some(218.0)), 10.0 + 12.0 + 18.0 + 3.0 * 14.0);
    // A room that the widest menu fits in changes nothing, and a room that is smaller never makes a plan shorter.
    assert_eq!(menus::mode(&plan, Some(352.0)), menus::mode(&plan, None));
    let mut last = menus::mode(&plan, Some(1200.0));
    for room in (120..400).rev().map(|room| room as f32) {
        let now = menus::mode(&plan, Some(room));
        assert!(now >= last, "a room of {room} points has a plan of {now}, which a room of {} did not: {last}", room + 1.0);
        last = now;
    }
    // An option's menu says the same: the note of a choice is 276 points wide (320 less the padding) and 174 in a room of 218, a switch's note 240 and 138.
    let long = "q".repeat(120);
    let choice = values_of(2, Some(long.as_str()));
    assert!(menus::other(&choice, Some(218.0)) > menus::other(&choice, None), "a note of a choice is in more lines in a narrow room");
    let switch = OtherControl { kind: OtherKind::Switch { on: false, on_value: "on".into(), off_value: "off".into() }, rows: Vec::new(), ..values_of(2, Some(long.as_str())) };
    assert!(menus::other(&switch, Some(218.0)) > menus::other(&switch, None), "and so is the note of a switch");
}

/// Hostile plans: no rows, a note of nothing, a note of lines, family emoji, a flag, accents and right-to-left words (counted as letters, which
/// is never fewer than the lines they take), a huge note. None is NaN, none is under the air of the library, none is over what a menu is let be.
#[cfg(unix)]
#[test]
fn a_plan_that_is_empty_or_odd_has_a_height_that_is_a_number_between_the_air_and_the_most_a_menu_is() {
    assert_eq!(menus::mode(&mode_of(&[]), None), 10.0, "no rows: the air alone");
    let huge = "w".repeat(100_000);
    let words = ["", " ", "\n", "a\nb\nc", "👨‍👩‍👧‍👦 family", "🇸🇪🇳🇴 flags", "é́é́é́ accents", "שלום עולם כולם", huge.as_str()];
    for note in words {
        let height = menus::mode(&mode_of(&[("Plan", note)]), None);
        assert!((10.0..=MENU_HIGH).contains(&height) && height.is_finite(), "{note:?}: {height}");
        let other = menus::other(&values_of(2, Some(note)), None);
        assert!((10.0..=MENU_HIGH).contains(&other) && other.is_finite(), "{note:?}: {other}");
    }
    assert!(menus::mode(&mode_of(&[("Plan", "a\nb\nc")]), None) > menus::mode(&mode_of(&[("Plan", "a")]), None), "a line break is a line");
}

/// Chinese, Japanese, Korean and emoji are as wide as two letters of the small print: a note in them takes more lines than as many letters of
/// Latin, and never fewer than it takes when it is drawn (one em a letter, about twice the width the count takes a Latin letter to be).
#[cfg(unix)]
#[test]
fn a_note_in_wide_letters_is_counted_in_more_lines_than_the_same_number_of_narrow_ones() {
    let latin = "a".repeat(40);
    let wide = "漢".repeat(40);
    let narrow = menus::mode(&mode_of(&[("Plan", latin.as_str())]), None);
    let broad = menus::mode(&mode_of(&[("Plan", wide.as_str())]), None);
    assert!(broad > narrow, "forty wide letters ({broad}) take more lines than forty narrow ones ({narrow})");
    assert!(broad <= MENU_HIGH && broad.is_finite());
    let kana = menus::other(&values_of(2, Some("これは、設定の説明です。長い文章でも、行の数は少なく数えません。")), None);
    assert!(kana > menus::other(&values_of(2, None), None), "{kana}");
}

/// The menu of an option that is chosen among values has the name at its head, what the option is for under it, and a row for each value; a
/// switch is one row with its note under its name.
#[test]
fn the_menu_of_an_option_is_its_name_its_note_and_a_row_for_each_value_and_a_switch_is_one_row() {
    assert_eq!(menus::other(&values_of(3, None), None), 10.0 + 4.0 * 30.0 + 3.0 * 2.0, "the name and three values");
    let noted = menus::other(&values_of(3, Some("How the agent is fenced")), None);
    assert_eq!(noted, 10.0 + 4.0 * 30.0 + 30.0 + 4.0 * 2.0, "and the note, a row as high as the others where it is one line");
    let switch = OtherControl {
        id: "fast".into(),
        name: "Fast mode".into(),
        kind: OtherKind::Switch { on: false, on_value: "true".into(), off_value: "false".into() },
        note: Some("Faster, at twice the price".into()),
        rows: Vec::new(),
        chip: None,
        marked: false,
    };
    assert_eq!(menus::other(&switch, None), 10.0 + 8.0 + 18.0 + 15.0);
}

/// The first menu: a row of 30 for each part and each row below the second hairline, a hairline of 5 where `render` puts one (over the model
/// where it is not the first row, over the rows below it, over the block), two between children, the block of the levels where the agent has an
/// order for them (and then no row of `Effort`), and the row of the agent at its head where the window can switch it.
#[test]
fn the_first_menu_counts_its_rows_its_hairlines_and_the_block_of_the_levels() {
    let words = ["low", "medium", "high", "xhigh", "max"];
    let model = |levels: usize, models: usize| chat_options::ModelControl {
        id: "model".into(),
        chip: "Alpha".into(),
        level: None,
        mark: "Claude".into(),
        searchable: false,
        rows: (0..models)
            .map(|n| chat_options::ModelRow { value: format!("m{n}"), title: format!("M{n}"), tip: None, thinks: false, group: String::new(), current: n == 0 })
            .collect(),
        levels_id: (levels > 0).then(|| "effort".to_string()),
        levels_title: "Effort".into(),
        levels: (0..levels)
            .map(|n| chat_options::LevelRow { value: words[n].into(), label: words[n].into(), tip: None, current: n == 0 })
            .collect(),
        levels_note: None,
        fast: None,
        context: None,
        forced: None,
        ran: None,
        recommended: Vec::new(),
    };
    // One model row and nothing else: the air and the row.
    assert_eq!(menus::first(&model(0, 3), 0, false), 10.0 + 30.0);
    // Two levels are no track: the row of Effort and the row of Model, and the hairline over the model.
    assert_eq!(menus::first(&model(2, 3), 0, false), 10.0 + 2.0 * 30.0 + 5.0 + 2.0 * 2.0);
    // Five levels are a block: no row of Effort, the model, a hairline, the block (the thin strip of 66 where the agent words none of its levels, and two lines of the small
    // print more where it words them; a window test holds it to the block drawn).
    assert!(crate::chat_ui::effort_card::takes_a_card(&model(5, 3)), "five levels in order are a block");
    let block = menus::first(&model(5, 3), 0, false);
    assert_eq!(block, 10.0 + 30.0 + 5.0 + crate::chat_ui::effort_card::STRIP_BLOCK + 2.0 * 2.0 + 0.0, "the model, a hairline and the block: three children, so two gaps");
    let mut worded = model(5, 3);
    worded.levels[2].tip = Some("what it does at this level".into());
    assert_eq!(menus::first(&worded, 0, false), block + 2.0 * 15.0, "one word of a level keeps two lines under the track for all of them");
    // The row of the agent at its head, and the rows below the second hairline, each add a row, and the hairline over the last.
    let more = menus::first(&model(0, 3), 2, true);
    assert_eq!(more, 10.0 + 4.0 * 30.0 + 2.0 * 5.0 + 5.0 * 2.0, "the agent, the model, two rows more: a hairline over the model and one over the two, six children");
}
