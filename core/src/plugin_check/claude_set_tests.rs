//! The scenes that come with the app are the set of the original and no other: the twenty of its scene files and the nine that a program draws, each by day and by night, thirty-eight in all, in the order
//! the original lists them, under its titles, each saying which kind of window it is made for and which scene is its twin for the other kind. Nothing from the other folders of `plugins/` comes with the app.

use crate::testkit::plugin_folders::{manifest_of, plugins, shipped};

/// The set of the original, in its own order: the scene's id here, its title, whether it is made for a dark window, and its twin. The id of Block Clouds is ours (`block-clouds`).
const SET: [(&str, &str, bool, Option<&str>); 38] = [
    ("honu-lagoon", "Honu Lagoon", false, None),
    ("koi-mosaic", "Koi Mosaic", false, None),
    ("halftone-dawn", "Halftone Dawn", false, Some("halftone-dusk")),
    ("halftone-dusk", "Halftone Dusk", true, Some("halftone-dawn")),
    ("plotter-tide", "Plotter Tide", false, Some("plotter-tide-night")),
    ("plotter-tide-night", "Plotter Tide, Night", true, Some("plotter-tide")),
    ("dither-dunes", "Dither Dunes", false, Some("dither-dunes-night")),
    ("dither-dunes-night", "Dither Dunes Night", true, Some("dither-dunes")),
    ("paper-garden", "Paper Garden", false, Some("paper-garden-kraft")),
    ("paper-garden-kraft", "Paper Garden, Kraft", true, Some("paper-garden")),
    ("night-reef", "Night Reef", true, None),
    ("snow-pines", "Snow Pines", true, None),
    ("braille-stars", "Braille Stars", true, None),
    ("block-clouds", "Block Clouds", true, None),
    ("vector-range", "Vector Range", true, None),
    ("departure-board", "Departure Board", true, None),
    ("blueprint", "Blueprint", true, None),
    ("deep-water", "Deep Water", true, None),
    ("aurora", "Aurora", true, None),
    ("ember", "Ember", true, None),
    ("duck-pond", "Duck Pond", false, Some("duck-pond-night")),
    ("duck-pond-night", "Duck Pond, Night", true, Some("duck-pond")),
    ("falling-sand", "Falling Sand", false, Some("falling-sand-night")),
    ("falling-sand-night", "Falling Sand, Night", true, Some("falling-sand")),
    ("field-lines", "Field Lines", false, Some("field-lines-night")),
    ("field-lines-night", "Field Lines, Night", true, Some("field-lines")),
    ("garden-beetles", "Garden Beetles", false, Some("garden-beetles-night")),
    ("garden-beetles-night", "Garden Beetles, Night", true, Some("garden-beetles")),
    ("koi-pond", "Koi Pond", false, Some("koi-pond-night")),
    ("koi-pond-night", "Koi Pond, Night", true, Some("koi-pond")),
    ("ripple-tank", "Ripple Tank", false, Some("ripple-tank-night")),
    ("ripple-tank-night", "Ripple Tank, Night", true, Some("ripple-tank")),
    ("sea-sparkle", "Sea Sparkle", false, Some("sea-sparkle-night")),
    ("sea-sparkle-night", "Sea Sparkle, Night", true, Some("sea-sparkle")),
    ("semicolony", "Semicolony", false, Some("semicolony-night")),
    ("semicolony-night", "Semicolony, Night", true, Some("semicolony")),
    ("star-chart", "Star Chart", false, Some("star-chart-night")),
    ("star-chart-night", "Star Chart, Night", true, Some("star-chart")),
];

#[test]
fn the_app_carries_open_scenes_alone_of_the_folders_that_give_scenes() {
    assert_eq!(shipped(), vec!["open-scenes".to_string()], "the other folders of plugins/ stay in the repository and are not in the app");
}

#[test]
fn open_scenes_lists_the_set_of_the_original_in_its_order_under_its_titles_each_for_one_kind_of_window() {
    let manifest = manifest_of(&plugins().join("open-scenes"));
    let listed: Vec<(&str, &str, Option<bool>, Option<&str>)> =
        manifest.backgrounds.iter().map(|scene| (scene.id.as_str(), scene.name.as_str(), scene.dark, scene.twin.as_deref())).collect();
    let expected: Vec<(&str, &str, Option<bool>, Option<&str>)> = SET.iter().map(|(id, title, dark, twin)| (*id, *title, Some(*dark), *twin)).collect();
    assert_eq!(listed, expected, "thirty-eight scenes, in the order and under the titles of the original, each saying its window and its twin");
}

#[test]
fn a_twin_is_named_back_by_the_scene_it_names_and_is_made_for_the_other_kind_of_window() {
    for (id, _, dark, twin) in SET {
        let Some(twin) = twin else { continue };
        let (_, _, twin_dark, twin_of_twin) = SET.iter().copied().find(|(other, ..)| *other == twin).unwrap_or_else(|| panic!("{id}: the twin {twin} is not in the set"));
        assert_eq!(twin_of_twin, Some(id), "{twin} names {id} back");
        assert_ne!(dark, twin_dark, "{id} and {twin} are made for the two kinds of window");
    }
}

#[test]
fn the_nine_that_a_program_draws_come_by_day_and_by_night_and_each_names_its_program_and_has_its_still_picture() {
    let manifest = manifest_of(&plugins().join("open-scenes"));
    let drawn: Vec<(&str, &str)> = manifest.backgrounds.iter().filter_map(|scene| scene.shader.as_deref().map(|program| (scene.id.as_str(), program))).collect();
    assert_eq!(drawn.len(), 18, "nine programs, each for a light window and for a dark one: {drawn:?}");
    for (id, _, _, _) in &SET[20..] {
        let program = id.strip_suffix("-night").unwrap_or(id);
        assert!(drawn.contains(&(*id, program)), "{id} names the program {program}");
    }
    for scene in manifest.backgrounds.iter().filter(|scene| scene.shader.is_some()) {
        assert_eq!(scene.layers.len(), 1, "{}: a scene that a program draws is one still picture", scene.id);
        assert!(plugins().join("open-scenes").join(&scene.layers[0].picture).is_file(), "{}: the still picture {} is there", scene.id, scene.layers[0].picture);
        assert!(scene.pointer.is_none() && scene.parallax.x == 0.0 && scene.parallax.y == 0.0, "{}: the program answers the hand, so the window adds nothing of its own", scene.id);
    }
}
