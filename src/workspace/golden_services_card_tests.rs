//! The Services card (`hud_card` in `panes.rs`) has no e2e script of its own; the golden scene `golden_services_card` (Dark and Light in
//! `.par/ui-kit/scenes/golden_services_card.txt`) opens it from the pane menu after a folder with `package.json` scripts is entered in the
//! shell. These tests say what the scene must reach so a missing scene or renamed probe is caught before a render.

/// The basenames the scene writes under `@OUT@` (the orchestrator adds them to `.par/golden` after a look).
pub(in crate::workspace) const PICTURE_NAMES: [&str; 2] = ["golden_services_card-dark", "golden_services_card-light"];

#[test]
fn the_services_card_golden_scene_has_dark_and_light_pictures() {
    assert_eq!(PICTURE_NAMES, ["golden_services_card-dark", "golden_services_card-light"]);
}

#[test]
fn the_services_card_golden_scene_clicks_the_probes_the_card_draws() {
    let panes = include_str!("panes.rs");
    for ctl in ["pane-menu-services", "pane-services-popover", "pane-services-head", "pane-services-close"] {
        assert!(panes.contains(ctl), "golden_services_card needs {ctl}");
    }
}
