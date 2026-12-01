//! A layer whose motion says `like = N` plays the table of an earlier layer of its scene (`backgrounds::share_tables`), so that the many pieces of one koi that follow one path a few seconds apart cost one
//! table in a manifest and not a hundred keys each. The tests hold what it takes to be hostile: a layer that is like itself, like a later one, like one that has no table, a number that is not one, and a
//! manifest of thousands of layers that are all like the first (nothing is copied for it, it is refused for its layers).

use super::*;

fn engines() -> String {
    format!("[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n")
}

/// A manifest with no program that gives one scene whose layers are `layers`.
fn scene_of(layers: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\n{}[[backgrounds]]\nid = \"koi\"\nname = \"Koi\"\ncanvas = 1.7778\n{layers}", engines())
}

fn parsed(raw: &str) -> PluginManifest {
    parse_manifest(raw, "demo").unwrap_or_else(|why| panic!("{why}"))
}

fn refused(raw: &str) -> String {
    parse_manifest(raw, "demo").expect_err("a manifest that is refused")
}

/// A layer with a picture and the `motion` line `motion`.
fn layer(picture: &str, motion: &str) -> String {
    format!("[[backgrounds.layers]]\npicture = \"{picture}\"\n{motion}\n")
}

const TABLE: &str = "motion = { period = 40, ease = \"linear\", alternate = true, phase = 0.1, keys = [ { at = 0.0, x = 0.0 }, { at = 0.5, x = 0.25, y = 0.125 }, { at = 1.0, x = 0.0 } ] }";

#[test]
fn a_layer_that_is_like_an_earlier_one_plays_its_table_with_a_phase_of_its_own() {
    let manifest = parsed(&scene_of(&format!("{}{}", layer("a.png", TABLE), layer("b.png", "motion = { like = 0, phase = 0.25 }"))));
    let layers = &manifest.backgrounds[0].layers;
    let (first, second) = (layers[0].motion.as_ref().expect("a table"), layers[1].motion.as_ref().expect("the same table"));
    assert_eq!(second.keys, first.keys, "every key of the table is copied");
    assert_eq!((second.period, second.ease, second.alternate), (first.period, first.ease, first.alternate));
    assert_eq!((first.phase, second.phase), (0.1, 0.25), "and the phase is the layer's own");
}

#[test]
fn what_the_layer_says_besides_replaces_what_was_copied() {
    let own = "motion = { like = 0, period = 20, pivot = [0.5, 0.25] }";
    let manifest = parsed(&scene_of(&format!("{}{}", layer("a.png", TABLE), layer("b.png", own))));
    let second = manifest.backgrounds[0].layers[1].motion.as_ref().expect("a table");
    assert_eq!((second.period, second.pivot), (20.0, Some([0.5, 0.25])));
    assert_eq!(second.keys.len(), 3);
    assert_eq!(second.phase, 0.1, "what it did not say is what the table of the first said");
}

#[test]
fn a_layer_may_be_like_one_that_is_like_another() {
    let layers = format!("{}{}{}", layer("a.png", TABLE), layer("b.png", "motion = { like = 0, phase = 0.3 }"), layer("c.png", "motion = { like = 1, phase = 0.6, period = 10 }"));
    let manifest = parsed(&scene_of(&layers));
    let third = manifest.backgrounds[0].layers[2].motion.as_ref().expect("a table");
    assert_eq!((third.period, third.phase, third.keys.len()), (10.0, 0.6, 3));
}

#[test]
fn a_node_that_carries_other_layers_may_be_the_one_that_has_the_table() {
    // The pieces of a koi that follow the head: a layer with no picture holds the table, and the others are like it.
    let layers = format!("[[backgrounds.layers]]\npicture = \"\"\n{TABLE}\n{}", layer("b.png", "motion = { like = 0, phase = 0.4 }"));
    let manifest = parsed(&scene_of(&layers));
    let second = manifest.backgrounds[0].layers[1].motion.as_ref().expect("a table");
    assert_eq!((second.keys.len(), second.phase), (3, 0.4));
}

#[test]
fn a_like_that_cannot_be_followed_is_refused_in_the_words_of_the_manifest_with_the_line_of_its_scene() {
    let itself = refused(&scene_of(&format!("{}{}", layer("a.png", TABLE), layer("b.png", "motion = { like = 1 }"))));
    assert!(itself.starts_with("line ") && itself.contains("background `koi`") && itself.contains("layer 2 says `like = 1`, which is not before it"), "{itself}");
    let later = refused(&scene_of(&format!("{}{}", layer("a.png", "motion = { like = 1 }"), layer("b.png", TABLE))));
    assert!(later.contains("layer 1 says `like = 1`, which is not before it"), "{later}");
    let none = refused(&scene_of(&format!("{}{}", layer("a.png", ""), layer("b.png", "motion = { like = 0 }"))));
    assert!(none.contains("layer 2 says `like = 0`, and that layer has no table of motion to play"), "{none}");
    for odd in ["-1", "\"a\"", "1.5", "true", "[0]"] {
        let said = refused(&scene_of(&format!("{}{}", layer("a.png", TABLE), layer("b.png", &format!("motion = {{ like = {odd} }}")))));
        assert!(said.contains("layer 2 says `like` of something that is not the number of an earlier layer"), "{odd}: {said}");
    }
}

#[test]
fn a_manifest_of_thousands_of_layers_that_are_all_like_the_first_is_refused_for_its_layers_and_nothing_is_copied_for_it() {
    let many: String = (0..4000).map(|number| layer(&format!("p{number}.png"), "motion = { like = 0 }")).collect();
    let said = refused(&scene_of(&format!("{}{many}", layer("a.png", TABLE))));
    assert!(said.contains("4001 layers (at most"), "{said}");
}

#[test]
fn the_most_layers_that_the_host_reads_may_all_be_like_the_first() {
    let many: String = (1..MAX_BACKGROUND_LAYERS).map(|number| layer(&format!("p{number}.png"), &format!("motion = {{ like = 0, phase = {} }}", number as f32 / 100.0))).collect();
    let manifest = parsed(&scene_of(&format!("{}{many}", layer("a.png", TABLE))));
    let layers = &manifest.backgrounds[0].layers;
    assert_eq!(layers.len(), MAX_BACKGROUND_LAYERS);
    assert!(layers.iter().all(|layer| layer.motion.as_ref().is_some_and(|motion| motion.keys.len() == 3)));
    assert_eq!(layers[95].motion.as_ref().map(|motion| motion.phase), Some(0.95));
}

#[test]
fn a_table_of_more_keys_than_the_host_reads_is_refused_where_it_stands_and_no_layer_is_made_like_it() {
    let keys: String = (0..=crate::plugin_proto::MAX_MOTION_KEYS).map(|key| format!("{{ at = {}, x = 0.01 }}, ", key as f32 / 200.0)).collect();
    let fat = format!("motion = {{ period = 40, ease = \"linear\", keys = [ {keys}{{ at = 1.0, x = 0.0 }} ] }}");
    let said = refused(&scene_of(&format!("{}{}", layer("a.png", &fat), layer("b.png", "motion = { like = 0 }"))));
    assert!(said.contains("layer 2 says `like = 0`, and that layer has no table of motion to play") || said.contains("keys"), "{said}");
}

#[test]
fn a_scene_that_says_nothing_of_like_is_read_as_it_was() {
    let plain = scene_of(&format!("{}{}", layer("a.png", TABLE), layer("b.png", TABLE)));
    let manifest = parsed(&plain);
    let layers = &manifest.backgrounds[0].layers;
    assert_eq!(layers[0].motion, layers[1].motion);
}
