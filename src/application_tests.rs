//! Integration checks that need both the application and engine fixtures.

#[cfg(unix)]
#[path = "../core/src/acp/tests/update_identity.rs"]
mod update_identity;
#[cfg(feature = "gui")]
#[path = "../core/src/assistant_find/history_tests.rs"]
mod history_tests;
#[cfg(feature = "gui")]
#[path = "../core/src/welcome/choice_disk_tests.rs"]
mod choice_disk_tests;
#[cfg(feature = "luau")]
#[path = "../core/src/plugin_check/blocks_example_tests.rs"]
mod blocks_example_tests;

mod child_process_tests;

#[cfg(all(feature = "gui", target_os = "macos"))]
#[test]
fn the_window_can_draw_every_shipped_shader() {
    use crate::testkit::plugin_folders::{manifest_of, plugins, shipped};
    for name in shipped() {
        let dir = plugins().join(&name);
        for scene in crate::plugin_scenes::read_pack(&manifest_of(&dir), &dir).scenes {
            if let Some(shader) = scene.shader.as_deref() {
                assert!(crate::chat_ui::shader_scenes::program(shader).is_some(), "{name}/{}: {shader}", scene.id);
            }
        }
    }
}

#[cfg(feature = "gui")]
#[test]
fn the_code_block_timeout_agrees_with_the_plugin_guide() {
    assert_eq!(crate::chat_ui::visual::fence::Via::Code.wait(), std::time::Duration::from_millis(2500));
}

#[cfg(feature = "gui")]
mod branch_lifecycle_tests;

#[cfg(unix)]
#[test]
fn signed_download_survives_a_failed_install_and_a_second_start() {
    crate::testkit::update_check::check_restart(|root, image, version, fetch| {
        crate::mac_install::kit::restart_after_failure(root, image, version, fetch);
    });
}

#[test]
fn the_chip_of_a_control_and_the_second_line_of_a_helper_say_the_model_and_the_ids_are_as_the_agent_said() {
    use crate::chat_options::footer;
    use crate::testkit::chat_options::fixtures;
    use serde_json::json;
    let names = ["OpenCode Go / Hy4 flash", "OpenCode Go / GLM 5", "OpenCode / Big Pickle"];
    let options: Vec<_> = names.iter().enumerate().map(|(at, name)| json!({"value": format!("opencode-go/m{at}"), "name": name})).collect();
    let said = json!({
        "sessionId": "claude-s4",
        "configOptions": [
            {"id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "opencode-go/m0", "options": options},
        ]
    });
    let footer = footer("Claude", &fixtures::learned(&said));
    let control = footer.model.as_ref().expect("a model chip");
    assert_eq!(control.chip, "Hy4 flash");
    // What the row says whole is still the agent's name, for the tip, and what is sent is still the agent's id: the chip is the only thing that says less.
    assert_eq!(control.name_in_use(), "OpenCode Go / Hy4 flash");
    assert_eq!(control.rows.iter().map(|row| (row.title.as_str(), row.value.as_str())).collect::<Vec<_>>(), [(names[0], "opencode-go/m0"), (names[1], "opencode-go/m1"), (names[2], "opencode-go/m2")]);
    assert_eq!(control.chip_with_room(), None, "the row has nothing more to say of it");
    // The second line of a helper's row is made of the same chip. `family` is the window's, so this one line is read in a build that has a window.
    #[cfg(feature = "gui")]
    assert_eq!(crate::family::how_words(&footer).as_deref(), Some("Hy4 flash"));
}

#[cfg(feature = "gui")]
#[test]
fn search_finds_output_inside_a_fold() {
    let (term, hidden) = crate::testkit::cmdblocks::folded_output();
    let found = crate::search::find_all(&term, "1500", 100);
    assert!(found.matches.iter().any(|hit| hidden.holds(hit.start.line.0)), "{found:?}");
}

#[cfg(feature = "gui")]
#[test]
fn the_prompt_marker_is_not_an_openable_link() {
    use alacritty_terminal::index::{Column, Point};
    let term = crate::testkit::prompt_session();
    let found = crate::marks::marks(&term);
    assert!(crate::links::link_at(&term, Point::new(found[0].line, Column(0))).is_none());
}

#[cfg(feature = "gui")]
mod with_the_keymap_tests;

/// A failed staged write through the settings transfer (`settings_transfer::apply`), which keeps its way back in `edit`, before the writer does anything: a second transfer whose settings file a program holds so that the replacement
/// is refused after a wait, and a program that has the new way back open in that wait. The first transfer's way back is gone, and the refusal says that the one that stays is not the one that it was.
#[cfg(all(windows, feature = "gui"))]
mod through_the_transfer_tests;

/// What the settings transfer does beside an import. The transfer is the app's (its window is behind the `gui` feature), so these are built with it.
#[cfg(feature = "gui")]
mod with_a_transfer_tests;

#[cfg(feature = "gui")]
mod sync_attach_tests;

#[test]
fn the_test_host_supplies_the_services_of_this_build() {
    let found = crate::testkit::host_hooks();
    assert_eq!(found.deterministic_clock.is_some(), cfg!(feature = "gui"));
    assert_eq!(found.say.is_some(), cfg!(feature = "gui"));
    assert_eq!(found.languages.is_some(), cfg!(feature = "gui"));
    assert_eq!(found.matches.is_some(), cfg!(feature = "gui"));
    assert_eq!(found.memory_watch.is_some(), cfg!(feature = "gui"));
    assert_eq!(found.plugin_watch.is_some(), cfg!(feature = "gui"));
    assert_eq!(found.window_note.is_some(), cfg!(feature = "gui"));
    assert_eq!(found.window_log.is_some(), cfg!(feature = "gui"));
    assert_eq!(found.squeeze.is_some(), cfg!(feature = "gui"));
    assert_eq!(found.decoder.is_some(), cfg!(feature = "offscreen"));
}

#[cfg(feature = "gui")]
#[path = "i18n/kit_strings_tests.rs"]
mod kit_strings_tests;
