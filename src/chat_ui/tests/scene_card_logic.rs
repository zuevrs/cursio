//! The card that chooses what stands behind the Threads (A1145, `chat_ui::scene_card`): which kind of look a picture is made for, how the card groups its tiles, where the arrow keys take the pointer, what a
//! choice writes, and what the Threads wear while the card tries one. The logic only; the card in a window is `settings_ui::window_tests::scene_card` and the shell's hold of it `shell::scene_tests`.

use crate::chat_ui::backdrops::{self, LIST};
use crate::chat_ui::scene_card::{COLUMNS, Front, Go, LIGHT_FROM, Line, Made, Scope, captions, changes, forget, line_of, lines, made_for, walk};
use crate::config::ThreadBackground;
use crate::config_edit::Pick;
use gpui_kit::{Hsla, SharedString};

/// A scene of the Open Scenes plugin as a setting: the stand-in for a look that is not the field and not the plain ground.
fn scene(word: &str) -> ThreadBackground {
    ThreadBackground::Scene(format!("open-scenes/{word}"))
}

/// A block of a picture: grey at this brightness (0 to 1), covering this much of it.
fn block(lightness: f32, covers: f32) -> Hsla {
    Hsla { h: 0.0, s: 0.0, l: lightness, a: covers }
}

fn tiles(row: &[usize]) -> Line {
    Line::Tiles(row.to_vec())
}

#[test]
fn a_dark_picture_is_made_for_a_dark_look_and_a_pale_one_for_a_light_look() {
    assert_eq!(made_for(&[block(0.05, 1.0), block(0.1, 1.0)]), Some(Made::ForDark), "a night");
    assert_eq!(made_for(&[block(0.9, 1.0), block(0.85, 1.0)]), Some(Made::ForLight), "a morning");
    assert_eq!(made_for(&[block(0.0, 1.0)]), Some(Made::ForDark), "black is as dark as it goes");
    assert_eq!(made_for(&[block(1.0, 1.0)]), Some(Made::ForLight), "white is as pale as it goes");
}

#[test]
fn a_picture_with_nothing_in_it_is_made_for_no_look_and_what_is_see_through_counts_for_nothing() {
    assert_eq!(made_for(&[]), None, "no blocks at all");
    assert_eq!(made_for(&[block(0.9, 0.0), block(0.9, 0.0)]), None, "blocks the picture does not cover tell nothing");
    // A pale haze over a dark picture: the haze covers one part in twenty and the night covers the rest, so the picture is dark.
    assert_eq!(made_for(&[block(1.0, 0.05), block(0.05, 1.0), block(0.05, 1.0)]), Some(Made::ForDark), "the weight of a block is how much of it the picture covers");
    // And the other way: a dark speck in a pale picture.
    assert_eq!(made_for(&[block(0.0, 0.05), block(0.9, 1.0), block(0.9, 1.0)]), Some(Made::ForLight));
}

#[test]
fn the_line_between_dark_and_light_is_the_middle_of_the_range_of_brightness() {
    assert!((LIGHT_FROM - 128.0).abs() < f32::EPSILON, "the middle of 0 to 255 (the eight scenes that Cursio carries measure under 20 or over 215, so no scene of ours is near it)");
    let just = |luma: f32| {
        let at = luma / 255.0;
        made_for(&[Hsla { h: 0.0, s: 0.0, l: at, a: 1.0 }])
    };
    assert_eq!(just(100.0), Some(Made::ForDark));
    assert_eq!(just(160.0), Some(Made::ForLight));
}

#[test]
fn where_no_plugin_gives_a_scene_the_two_of_ours_stand_in_one_row_with_no_heading() {
    assert_eq!(lines(&[Made::Anywhere; 2]), vec![tiles(&[0, 1])], "two tiles in a row say what they are");
    assert_eq!(lines(&[Made::Anywhere; 5]), vec![tiles(&[0, 1, 2, 3, 4])], "and a group that fills a row is one row");
    assert_eq!(lines(&[]), Vec::<Line>::new(), "no entry, no line");
}

#[test]
fn the_scenes_stand_under_the_kind_of_look_each_is_made_for_after_the_two_of_ours() {
    use Made::*;
    // The two, a night, a morning, a night, a morning: the places 2 and 4 are for a dark look and 3 and 5 for a light one.
    let made = [Anywhere, Anywhere, ForDark, ForLight, ForDark, ForLight];
    assert_eq!(
        lines(&made),
        vec![Line::Heading(Anywhere), tiles(&[0, 1]), Line::Heading(ForDark), tiles(&[2, 4]), Line::Heading(ForLight), tiles(&[3, 5])],
        "a heading over each group, the groups in the order built in, dark, light, and each group in the order of the list"
    );
}

#[test]
fn a_group_that_has_no_entry_has_no_heading_and_no_row_is_laid_across_two_groups() {
    use Made::*;
    let only_dark = [Anywhere, Anywhere, ForDark];
    assert_eq!(lines(&only_dark), vec![Line::Heading(Anywhere), tiles(&[0, 1]), Line::Heading(ForDark), tiles(&[2])], "no heading for light, which has none");
    // Seven for a dark look: a row of five and a row of two, and the row that follows begins on its own line.
    let many: Vec<Made> = (0..5).map(|_| Anywhere).chain((0..7).map(|_| ForDark)).chain([ForLight]).collect();
    let laid = lines(&many);
    assert_eq!(laid[2], Line::Heading(ForDark));
    assert_eq!(laid[3], tiles(&[5, 6, 7, 8, 9]));
    assert_eq!(laid[4], tiles(&[10, 11]));
    assert_eq!(laid[5], Line::Heading(ForLight));
    assert_eq!(laid[6], tiles(&[12]));
    assert!(laid.iter().all(|line| !matches!(line, Line::Tiles(row) if row.len() > COLUMNS)), "a row is five at the most");
}

#[test]
fn every_tile_is_in_exactly_one_row_whatever_the_kinds_are() {
    use Made::*;
    let kinds = [Anywhere, ForLight, ForDark, ForDark, ForLight, ForDark, ForDark, ForDark, ForDark, ForDark, ForDark, Anywhere];
    let laid = lines(&kinds);
    let mut seen: Vec<usize> = laid.iter().filter_map(|line| if let Line::Tiles(row) = line { Some(row.clone()) } else { None }).flatten().collect();
    seen.sort_unstable();
    assert_eq!(seen, (0..kinds.len()).collect::<Vec<_>>(), "no tile is lost and none is drawn twice");
}

#[test]
fn the_row_of_a_tile_is_found_among_the_lines_for_the_card_to_scroll_to_it() {
    let laid = vec![Line::Heading(Made::Anywhere), tiles(&[0, 1, 2]), Line::Heading(Made::ForDark), tiles(&[3, 4])];
    assert_eq!(line_of(&laid, 0), Some(1));
    assert_eq!(line_of(&laid, 2), Some(1));
    assert_eq!(line_of(&laid, 4), Some(3));
    assert_eq!(line_of(&laid, 9), None, "a place on no row");
}

#[test]
fn left_and_right_walk_the_tiles_in_the_order_they_are_read_and_go_on_past_an_end_to_the_other() {
    let laid = vec![Line::Heading(Made::Anywhere), tiles(&[0, 1, 2]), Line::Heading(Made::ForDark), tiles(&[3, 4])];
    assert_eq!(walk(&laid, 0, Go::Right), 1);
    assert_eq!(walk(&laid, 2, Go::Right), 3, "from the end of a row to the start of the next, over the heading");
    assert_eq!(walk(&laid, 4, Go::Right), 0, "past the last to the first");
    assert_eq!(walk(&laid, 3, Go::Left), 2);
    assert_eq!(walk(&laid, 0, Go::Left), 4, "before the first to the last");
}

#[test]
fn up_and_down_keep_the_column_where_the_row_has_it_and_stop_at_the_first_row_and_the_last() {
    let laid = vec![tiles(&[0, 1, 2, 3, 4]), tiles(&[5, 6]), tiles(&[7, 8, 9, 10, 11])];
    assert_eq!(walk(&laid, 1, Go::Down), 6, "the same column");
    assert_eq!(walk(&laid, 4, Go::Down), 6, "a shorter row is entered at its last tile");
    assert_eq!(walk(&laid, 6, Go::Down), 8, "and left by the column that the tile had in it");
    assert_eq!(walk(&laid, 3, Go::Up), 3, "the first row has no row above");
    assert_eq!(walk(&laid, 9, Go::Down), 9, "the last row has no row below");
    assert_eq!(walk(&laid, 8, Go::Up), 6, "up from the third row to the second, at its last tile where it is shorter");
}

#[test]
fn a_place_that_is_on_no_row_stays_where_it_is_under_every_key() {
    let laid = vec![tiles(&[0, 1])];
    for key in [Go::Left, Go::Right, Go::Up, Go::Down] {
        assert_eq!(walk(&laid, 7, key), 7, "{key:?}");
    }
}

#[test]
fn a_choice_writes_the_general_setting_and_nothing_else_where_no_project_is_in_front() {
    for entry in LIST.iter() {
        assert_eq!(changes(entry.setting(), Scope::All, None), Pick::ThreadBackground(entry.setting()).changes(), "{}: the change of the file is the Settings row's own", entry.key);
    }
    let scene = ThreadBackground::Scene("forest/dawn".to_string());
    assert_eq!(changes(scene.clone(), Scope::All, None), Pick::ThreadBackground(scene.clone()).changes(), "a scene is its key");
    assert_eq!(changes(scene.clone(), Scope::This, None), Pick::ThreadBackground(scene).changes(), "with no project there is no choice of one: the general key");
}

fn alpha(own: Option<ThreadBackground>) -> Front {
    Front { name: "alpha".to_string(), folder: "/work/alpha".to_string(), own }
}

#[test]
fn a_choice_for_one_project_writes_its_table_and_a_choice_for_all_takes_the_front_projects_own_key_out() {
    let (none, own) = (alpha(None), alpha(Some(scene("aurora"))));
    let general = Pick::ThreadBackground(scene("dusk")).changes();
    assert_eq!(changes(scene("dusk"), Scope::All, Some(&none)), general, "a project that says nothing has nothing to take out");
    let mut with_reset = general.clone();
    with_reset.extend(forget(&own));
    assert_eq!(changes(scene("dusk"), Scope::All, Some(&own)), with_reset, "the Threads of the project in front would go on wearing its own key, so it goes");
    let for_it = changes(scene("dusk"), Scope::This, Some(&own));
    assert_eq!(for_it, Pick::ThreadBackground(scene("dusk")).changes_for("/work/alpha"));
    assert!(matches!(for_it.as_slice(), [crate::config_edit::Change::SetForProject { folder, key: "thread_background", .. }] if folder == "/work/alpha"), "{for_it:?}");
}

#[test]
fn the_way_back_takes_the_key_out_of_the_table_of_the_project_and_nothing_else() {
    assert_eq!(
        forget(&alpha(Some(scene("aurora")))),
        [crate::config_edit::Change::ResetForProject { folder: "/work/alpha".to_string(), table: "", key: "thread_background" }]
    );
}

#[test]
fn what_the_card_tries_is_worn_over_the_setting_and_the_setting_is_back_when_it_tries_nothing() {
    backdrops::set_preview(None);
    crate::chat_ui::set_thread_background(scene("dusk"));
    assert_eq!(backdrops::worn(), scene("dusk"), "no card: what the setting says");
    backdrops::set_preview(Some(scene("aurora")));
    assert_eq!(backdrops::worn(), scene("aurora"), "a card on Aurora: Aurora, whatever the setting is");
    assert_eq!(backdrops::preview(), Some(scene("aurora")));
    backdrops::set_preview(None);
    assert_eq!(backdrops::worn(), scene("dusk"), "the card put away: the setting again");
    crate::chat_ui::set_thread_background(ThreadBackground::Glyphs);
}

fn words(list: &[&str]) -> Vec<SharedString> {
    list.iter().map(|word| SharedString::from(word.to_string())).collect()
}

#[test]
fn a_tile_says_its_plugin_only_where_another_tile_of_its_own_group_reads_the_same() {
    use Made::*;
    // The two of ours, then a night that is called like one of ours (Plain), two mornings of two plugins that are called alike (Pines), and a morning that is called what no other is.
    let plain = words(&["Glyphs", "Plain", "Plain", "Pines", "Pines", "Dawn"]);
    let long = words(&["Glyphs", "Plain", "Plain (grounds)", "Pines (lake)", "Pines (wood)", "Dawn"]);
    let kinds = [Anywhere, Anywhere, ForDark, ForLight, ForLight, ForLight];
    assert_eq!(
        captions(&plain, &long, &kinds),
        words(&["Glyphs", "Plain", "Plain", "Pines (lake)", "Pines (wood)", "Dawn"]),
        "a scene named like one of ours stands under another heading and keeps its own name, which fits under the tile; two that stand together and read alike say their plugin"
    );
}

#[test]
fn a_caption_is_the_plain_name_where_the_other_lists_are_short() {
    use Made::*;
    // A list that is short of a long name or of a kind must not stop the card: the plain name stands.
    let plain = words(&["Dusk", "Dusk"]);
    assert_eq!(captions(&plain, &[], &[ForDark, ForDark]), plain, "twins with no long names to say: the plain ones");
    assert_eq!(captions(&plain, &words(&["Dusk", "Dusk (grounds)"]), &[ForDark]), plain, "a kind that is not there makes no twin");
}
