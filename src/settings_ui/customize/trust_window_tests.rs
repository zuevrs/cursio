//! The card of the hooks that Codex skips, in the open row of their event (`customize/trust.rs`): the command of each program and a Trust, a press that tells Codex to trust what was
//! shown and nothing else, and a row that has nothing skipped having no card. The home is a folder that the test made (`Stand`), never the person's, and no agent runs.

use super::*;
use crate::settings_ui::window_tests::{click, drawn, said, settings_window};
use gpui_kit::TestAppContext;

const HOOKS: &str = r#"{"hooks": {
  "UserPromptSubmit": [{"hooks": [{"type": "command", "command": "sh -c 'echo fired'", "timeout": 10}]}],
  "Stop": [{"hooks": [{"type": "command", "command": "notify"}, {"type": "command", "command": "clean-up"}]}]
}}"#;

fn slug(event: &str) -> String {
    crate::probe::slug(event, || "thing".to_string())
}

/// The window on Customize with the pill of hooks picked and the row of `event` open.
fn opened(cx: &mut TestAppContext, stand: &Stand, event: &str) -> (gpui_kit::AnyWindowHandle, Entity<SettingsView>, crate::probe::WindowGuard) {
    stand.file(".codex/hooks.json", HOOKS);
    stand.file(".codex/config.toml", "model = \"o3\"\n");
    let (guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-pill-hooks");
    drawn(cx, handle);
    click(cx, handle, &format!("customize-row-hooks-{}", slug(event)));
    (handle, view, guard)
}

#[gpui_kit::test]
fn the_open_row_of_an_event_that_codex_skips_shows_each_program_with_a_trust_and_a_press_tells_codex_to_trust_it(cx: &mut TestAppContext) {
    let stand = Stand::new("trust-card");
    let (handle, view, _guard) = opened(cx, &stand, "UserPromptSubmit");
    let boxes = drawn(cx, handle);
    let card = format!("customize-trust-{}", slug("UserPromptSubmit"));
    assert!(boxes.has(&card) && boxes.has(&format!("{card}-1")), "the card, and a Trust for its one program: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has(&format!("{card}-all")), "one program has no Trust all");
    let seen = said(cx, &view);
    assert!(seen.contains("customize trust: UserPromptSubmit new \"sh -c 'echo fired'\""), "{seen}");

    click(cx, handle, &format!("{card}-1"));
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("customize trust said: Codex trusts it now"), "{seen}");
    assert!(!seen.contains("customize trust: UserPromptSubmit"), "it is trusted, so it is not listed any more: {seen}");
    let config = std::fs::read_to_string(stand.home().join(".codex/config.toml")).expect("the config");
    assert!(config.starts_with("model = \"o3\"\n") && config.contains("trusted_hash = \"sha256:"), "{config}");
    assert!(config.contains(":user_prompt_submit:0:0\"]"), "under Codex's own name for the hook: {config}");
    assert!(!config.contains(":stop:"), "the other event was not told anything: {config}");
}

#[gpui_kit::test]
fn an_event_with_two_skipped_programs_has_a_trust_for_each_and_a_trust_all_that_tells_codex_about_both(cx: &mut TestAppContext) {
    let stand = Stand::new("trust-card-all");
    let (handle, view, _guard) = opened(cx, &stand, "Stop");
    let boxes = drawn(cx, handle);
    let card = format!("customize-trust-{}", slug("Stop"));
    assert!(boxes.has(&format!("{card}-1")) && boxes.has(&format!("{card}-2")) && boxes.has(&format!("{card}-all")), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let seen = said(cx, &view);
    assert!(seen.contains("customize trust: Stop new \"notify\"") && seen.contains("customize trust: Stop new \"clean-up\""), "{seen}");

    click(cx, handle, &format!("{card}-all"));
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    let seen = said(cx, &view);
    assert!(seen.contains("customize trust said: Codex trusts 2 programs now"), "{seen}");
    let config = std::fs::read_to_string(stand.home().join(".codex/config.toml")).expect("the config");
    assert!(config.contains(":stop:0:0\"]") && config.contains(":stop:0:1\"]"), "{config}");
}

#[gpui_kit::test]
fn a_row_of_another_kind_and_an_event_with_nothing_skipped_have_no_card(cx: &mut TestAppContext) {
    let stand = Stand::new("trust-card-none");
    stand.skill(".codex", "review", "Reads a change");
    stand.file(".codex/hooks.json", r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "notify"}]}]}}"#);
    // Codex was told to trust it, in the home of this run, under the key of its real file.
    let hooks = stand.home().join(".codex/hooks.json");
    let entry = serde_json::json!({"hooks": [{"type": "command", "command": "notify"}]});
    let hash = crate::codex_hooks::hash_of("Stop", &entry, &entry["hooks"][0]);
    let real = crate::os_fs::canonical(&hooks).expect("the file is there");
    stand.file(".codex/config.toml", &format!("[hooks.state.\"{}:stop:0:0\"]\ntrusted_hash = \"{hash}\"\n", real.display()));
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-row-skills-review");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-detail") && !boxes.0.keys().any(|name| name.starts_with("customize-trust")), "a skill has no card");
    click(cx, handle, "customize-pill-hooks");
    drawn(cx, handle);
    click(cx, handle, &format!("customize-row-hooks-{}", slug("Stop")));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-detail") && !boxes.0.keys().any(|name| name.starts_with("customize-trust")), "what Codex was told to trust has no card: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!said(cx, &view).contains("customize trust"));
}
