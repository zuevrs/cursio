//! The keys that the copies of a layer's motion (`like = N`) may make (b4902): a manifest is refused over `MAX_COPIED_KEYS` of them, counted over all its scenes, where it took 379 MiB to read.

use super::backgrounds::{share_tables_within, MAX_COPIED_KEYS};
use super::*;

/// A table of motion with `keys` keys from 0 to 1 that ends as it began.
fn table_of(keys: usize) -> String {
    let rows: Vec<String> = (0..keys).map(|n| format!("{{ at = {:.6}, x = {:.3} }}", n as f64 / (keys - 1) as f64, if n == 0 || n + 1 == keys { 0.0 } else { 0.01 * (n % 10) as f64 })).collect();
    format!("motion = {{ period = 40, ease = \"linear\", alternate = true, keys = [ {} ] }}", rows.join(", "))
}

fn layer(motion: &str) -> String {
    format!("[[backgrounds.layers]]\npicture = \"a.png\"\n{motion}\n")
}

/// A manifest with no program and `scenes` scenes, each of a layer that has a table of `keys` keys and `likes` layers that are like it.
fn copies(scenes: usize, likes: usize, keys: usize) -> String {
    let mut raw = format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nprotocol = 1\n[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n");
    for scene in 0..scenes {
        raw.push_str(&format!("[[backgrounds]]\nid = \"s{scene}\"\nname = \"S{scene}\"\ncanvas = 1.7778\n"));
        raw.push_str(&layer(&table_of(keys)));
        for _ in 0..likes {
            raw.push_str(&layer("motion = { like = 0 }"));
        }
    }
    raw
}

/// What `share_tables_within` says to the tables of `raw`, with a bound of `most` keys.
fn shared(raw: &str, most: usize) -> Result<(), String> {
    let mut table: toml::map::Map<String, toml::Value> = toml::from_str(raw).expect("the text is a table");
    share_tables_within(&mut table, raw, most)
}

#[test]
fn the_copies_of_one_scene_are_counted_in_keys_and_the_one_that_goes_over_is_refused_where_it_stands() {
    // Ten keys a copy and thirty allowed: three layers that are like the first are let through, the fourth is refused, and the words name its layer (the fifth of the scene).
    assert_eq!(shared(&copies(1, 3, 10), 30), Ok(()));
    let refused = shared(&copies(1, 4, 10), 30).expect_err("a fourth copy of ten keys is over thirty");
    assert!(refused.contains("background `s0`") && refused.contains("layer 5") && refused.contains("like = 0") && refused.contains("30"), "{refused}");
    assert!(refused.starts_with("line "), "in the words of the other refusals: {refused}");
}

#[test]
fn the_keys_are_counted_over_every_scene_of_the_manifest_and_not_for_each_alone() {
    // Two scenes of two copies of ten keys each are forty keys: allowed at forty, refused at thirty-nine in the second scene.
    assert_eq!(shared(&copies(2, 2, 10), 40), Ok(()));
    let refused = shared(&copies(2, 2, 10), 39).expect_err("forty keys are over thirty-nine");
    assert!(refused.contains("background `s1`") && refused.contains("layer 3"), "the second scene's last copy is the one that goes over: {refused}");
}

#[test]
fn a_table_with_no_keys_counts_for_one_as_its_copy_costs_that_much() {
    let raw = format!(
        "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\n[engines]\ncursio = \"{BACKGROUNDS_SINCE}\"\n[[backgrounds]]\nid = \"s\"\nname = \"S\"\n{}{}{}{}",
        layer("motion = { period = 40 }"),
        layer("motion = { like = 0 }"),
        layer("motion = { like = 0 }"),
        layer("motion = { like = 0 }")
    );
    assert_eq!(shared(&raw, 3), Ok(()));
    assert!(shared(&raw, 2).is_err(), "the third copy is the third key");
}

#[test]
fn the_manifest_that_took_379_mib_is_refused_and_one_a_third_as_big_is_read_with_all_its_copies() {
    assert_eq!(MAX_COPIED_KEYS, 40_000, "the number that the head of the host's file says");
    // Four scenes of ninety-five copies of a table of a hundred and twenty-eight keys are 48,640 keys; three are 36,480.
    let refused = parse_manifest(&copies(4, 95, 128), "demo").expect_err("over forty thousand keys of copies");
    assert!(refused.contains("background `s3`") && refused.contains("40000"), "{refused}");
    let manifest = parse_manifest(&copies(3, 95, 128), "demo").expect("thirty-six thousand keys of copies are within the bound");
    let last = manifest.backgrounds[2].layers.last().and_then(|layer| layer.motion.as_ref()).expect("the last layer plays the table that it is like");
    assert_eq!(last.keys.len(), 128, "the copy is the whole table");
}
