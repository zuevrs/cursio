//! What the scenes that ship say of their time, as their manifests give it (not how it looks): the dots of the Halftone scenes swell in waves that run away from the sun (their `halftone-dawn.ts`), and the
//! letters of the departure board turn over one after another (`departure-board.ts`).

use super::*;
use crate::config::Config;
use crate::plugin_host::ApprovalStore;
use crate::plugin_included::{self, Roots};
use crate::testkit::scratch::Scratch;

/// The scene that the app ships under this key, read the way the window reads it.
fn shipped(key: &str) -> SceneData {
    let scratch = Scratch::new("halftone-waves");
    let own = scratch.create().join("own");
    std::fs::create_dir_all(&own).expect("the person's folder");
    let plugins = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins");
    let roots = Roots { own, included: Some(plugins.clone()) };
    let approvals = ApprovalStore::default().with_included(Some(plugins.as_path()));
    let on = plugin_included::on(&Config::parse("").expect("an empty file"), &roots);
    let found = scenes_in(&roots, &on, &approvals, false, &|_| None);
    found.scenes.iter().find(|scene| scene.key() == key).cloned().unwrap_or_else(|| panic!("{key} ships: {:?}", found.skipped))
}

fn opacity_at(layer: &SceneLayer, seconds: f64) -> f32 {
    layer.motion.as_ref().expect("a layer with a table").pose(seconds, layer.rest).opacity
}

/// Their rings of the sun are 12 units wide and a ring is a little later in its loop than the one inside it (`lag = ((band + 0.5) * 12 / 132) % 1` of 24 s), so eleven rings make one wave and those that
/// are eleven apart swell together: the sun is eleven layers, the crest reaches each ring 2.18 seconds after the one inside it, and the rings stand at different places of the loop when the scene begins (those in the trough at nothing).
#[test]
fn the_rings_of_the_sun_swell_one_after_the_other_outward_and_each_ring_begins_at_its_own_place_of_the_wave() {
    for key in ["open-scenes/halftone-dawn", "open-scenes/halftone-dusk"] {
        let scene = shipped(key);
        let swells: Vec<&SceneLayer> = scene.layers.iter().filter(|layer| layer.rest == 0.0 && layer.motion.as_ref().is_some_and(|motion| motion.period == 24.0 && motion.keys.len() > 3)).collect();
        assert_eq!(swells.len(), 11, "{key}: eleven rings of the sun swell");
        let mut crests = Vec::new();
        for (ring, layer) in swells.iter().enumerate() {
            let (mut best, mut at) = (-1.0_f32, 0.0_f64);
            for step in 0..480 {
                let seconds = f64::from(step) * 0.05;
                let opacity = opacity_at(layer, seconds);
                if opacity > best + 1e-4 {
                    (best, at) = (opacity, seconds);
                }
            }
            let due = 24.0 * (ring as f64 + 0.5) / 11.0;
            assert!((at - due).abs() < 0.3, "{key}: the crest reaches ring {ring} at {at:.2} s and should at {due:.2} s");
            assert!(best > 0.95, "{key}: the crest of ring {ring} is the wide drawing whole ({best})");
            crests.push(at);
        }
        assert!(crests.windows(2).all(|pair| pair[1] > pair[0]), "{key}: the wave goes outward: {crests:?}");
        let mut start: Vec<f32> = swells.iter().map(|layer| opacity_at(layer, 0.0)).collect();
        start.sort_by(f32::total_cmp);
        start.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        assert!(start.len() >= 5 && start[start.len() - 1] > 0.9, "{key}: the rings are not at five places of the wave when the scene begins, the nearest of them at its crest ({start:?})");
    }
}

/// The picture of the sun at rest is the sun as it is drawn with the animations off; while the scene moves, the thin sun and the rings are what shows, so that one layer of the sun is put away for as long
/// as the scene moves and comes back when it stands still.
#[test]
fn the_sun_as_drawn_at_rest_is_put_away_while_the_scene_moves_and_is_all_that_shows_where_it_stands_still() {
    for key in ["open-scenes/halftone-dawn", "open-scenes/halftone-dusk"] {
        let scene = shipped(key);
        let away: Vec<usize> = scene
            .layers
            .iter()
            .enumerate()
            .filter(|(_, layer)| layer.rest == 1.0 && layer.motion.is_some() && (0..96).all(|second| opacity_at(layer, f64::from(second) * 0.5) == 0.0))
            .map(|(index, _)| index)
            .collect();
        assert_eq!(away.len(), 1, "{key}: one layer is put away while the scene moves: {away:?}");
        let shown_at_rest: Vec<usize> = scene.layers.iter().enumerate().filter(|(_, layer)| layer.rest > 0.0).map(|(index, _)| index).collect();
        assert!(shown_at_rest.contains(&away[0]), "{key}: and it is one of those that show at rest");
        // The layers that only a moving scene shows: the thin drawings and the rings.
        let moving_only = scene.layers.iter().filter(|layer| layer.rest == 0.0).count();
        assert!(moving_only >= 13, "{key}: {moving_only} layers only a moving scene shows");
    }
}

/// The seconds, in the first loop of `layer`'s table, at which its opacity goes down through one half: when a letter that was there is gone.
fn goes_out_at(layer: &SceneLayer, from: f64, to: f64) -> Vec<f64> {
    let mut found = Vec::new();
    let mut before = opacity_at(layer, from);
    let mut seconds = from;
    while seconds < to {
        seconds += 0.02;
        let now = opacity_at(layer, seconds);
        if before > 0.5 && now <= 0.5 {
            found.push(seconds);
        }
        before = now;
    }
    found
}

/// Their board turns a row over a letter at a time, each 0.4 of a second after the one before it (`flipAt + position * 0.4`), the first row at 13 seconds, so that between 12 and 16 seconds the letters of that row,
/// and no others, go out one after another and the gaps between them are whole numbers of 0.4 of a second (a blank cell has no letter to turn).
#[test]
fn the_letters_of_the_departure_board_turn_over_one_after_another_four_tenths_of_a_second_apart() {
    let scene = shipped("open-scenes/departure-board");
    let mut at: Vec<f64> = scene.layers.iter().filter(|layer| layer.rest == 1.0 && layer.motion.as_ref().is_some_and(|motion| motion.period == 320.0)).flat_map(|layer| goes_out_at(layer, 12.0, 16.0)).collect();
    at.sort_by(f64::total_cmp);
    assert!(at.len() >= 4, "the first row turns over letter by letter: {at:?}");
    for pair in at.windows(2) {
        let steps = (pair[1] - pair[0]) / 0.4;
        assert!((steps - steps.round()).abs() < 0.15 && steps.round() >= 1.0, "letters {:.2} s and {:.2} s apart are not a number of 0.4 s steps: {at:?}", pair[0], pair[1] - pair[0]);
    }
    let layers_that_turn = scene.layers.iter().filter(|layer| layer.motion.as_ref().is_some_and(|motion| motion.period == 320.0)).count();
    assert!(layers_that_turn >= 60, "every letter is a layer of its own, the one that goes out and the one that comes in ({layers_that_turn})");
}
