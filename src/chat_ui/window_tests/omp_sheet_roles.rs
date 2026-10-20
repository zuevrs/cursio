//! The five roles of omp's models at the head of the Model tab of its sheet: what each row shows, how one is picked (from the models the
//! Thread offers, or typed where it offers none), and that what the sheet writes is what `/role`, `/smol`, `/slow` and the Preset chip
//! of a Thread read afterwards, because it goes into the profile's `config.yml` by the call that those commands make.

use super::omp_sheet_kit::*;
use super::*;
use crate::acp::omp_rpc::{OmpModelConfig, with_test_omp_agent_dir};
use crate::chat_ui::omp_settings::forget_tabs;
use crate::probe::slug;

const OPUS: &str = "anthropic/claude-opus-4-6";
const SONNET: &str = "anthropic/claude-sonnet-4-5";
const HAIKU: &str = "anthropic/claude-haiku-4-5";
const CODEX: &str = "openai/gpt-5.3-codex";

/// A profile that names two of the roles, and two presets of models (one of which is what the roles are now).
const PROFILE: &str = "modelRoles:
  default: anthropic/claude-opus-4-6
  smol: anthropic/claude-sonnet-4-5
modelPresets:
  fast:
    default: anthropic/claude-sonnet-4-5
    smol: anthropic/claude-haiku-4-5
    slow: openai/gpt-5.3-codex
    plan: anthropic/claude-opus-4-6
  deep:
    default: anthropic/claude-opus-4-6
    smol: anthropic/claude-sonnet-4-5
";

/// An omp Thread that offers these models.
fn omp_offering(models: &[&str]) -> Vec<Event> {
    vec![Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("s-omp".into()) }, offering(models)]
}

/// The name of a choice in the menu of a role's row.
fn choice_of(role: &str, model: &str) -> String {
    format!("omp-set-modelroles-{role}-{}", slug(model, || "value".to_string()))
}

/// Which Preset a Thread that starts now over this profile would show in its footer, and what the profile says of the roles.
fn preset_chip(dir: &Path, model_in_use: &str) -> String {
    with_test_omp_agent_dir(dir, || {
        let mut settings = vec![crate::chat::Setting {
            id: "model".into(),
            name: "Model".into(),
            category: "model".into(),
            current: model_in_use.into(),
            choices: Vec::new(),
            note: String::new(),
        }];
        crate::vendors::VendorId::Omp.spec().acp_quirks.learn_vendor_settings(&mut settings, &mut Vec::new());
        settings.iter().find(|setting| setting.id == "omp_preset").map(|setting| setting.current.clone()).unwrap_or_default()
    })
}

/// What one of omp's role commands says, run over this profile.
fn said_by(dir: &Path, line: &str) -> String {
    with_test_omp_agent_dir(dir, || crate::vendors::omp::try_omp_role_slash(line).expect("a role command of omp's").note)
}

#[gpui_kit::test]
fn five_role_rows_head_the_model_tab_with_what_the_profile_names_and_not_set_for_the_rest(cx: &mut TestAppContext) {
    forget_tabs();
    let dir = a_profile("rows", "modelRoles:\n  default: anthropic/claude-opus-4-5\n  smol: openai/gpt-5-mini\n");
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    as_omp(cx, handle, &terminal);
    open_sheet_over(cx, handle, &view, &dir, StandInOmp::new().runner());

    let said = report(cx, handle, &view);
    assert!(said.contains("omp settings: ready, tab model,"), "the Model tab is where the roles are:\n{said}");
    for (role, label, shown) in [
        ("default", "Default", "anthropic/claude-opus-4-5"),
        ("smol", "Smol", "openai/gpt-5-mini"),
        ("slow", "Slow", "Not set"),
        ("plan", "Plan", "Not set"),
        ("commit", "Commit", "Not set"),
    ] {
        assert!(said.contains(&format!("omp role {role}: {shown}\n")), "{role} shows {shown}:\n{said}");
        assert!(said.contains(&format!("omp row modelRoles.{role}: {label} = ")), "{role} is a row, called {label}:\n{said}");
    }
    let (first_role, first_setting) = (said.find("omp row modelRoles.default").unwrap(), said.find("omp row defaultThinkingLevel").unwrap());
    assert!(first_role < first_setting, "the roles come before the settings that omp lists:\n{said}");
    assert!(said.contains("Model 2,"), "the tab still counts the settings that omp lists, and not the roles:\n{said}");
    assert!(drawn(cx, handle, "omp-roles-head") && drawn(cx, handle, "omp-settings-head"), "a small word heads the roles, and another the settings");
    assert!(drawn(cx, handle, "omp-set-modelroles-slow"), "a role is a control of its own, which a script can name");

    // Not a tab of its own, and not on the other tabs.
    click(cx, handle, "omp-tab-shell");
    let other = report(cx, handle, &view);
    assert!(!other.contains("modelRoles") && !drawn(cx, handle, "omp-roles-head"), "the Shell tab has no roles:\n{other}");
    std::fs::remove_dir_all(&dir).ok();
}

#[gpui_kit::test]
fn a_role_picked_from_the_menu_is_what_role_smol_slow_and_the_preset_chip_read_afterwards(cx: &mut TestAppContext) {
    forget_tabs();
    let dir = a_profile("picked", PROFILE);
    let (_guard, handle, _terminal, view) = chat_window(cx, true, omp_offering(&[OPUS, SONNET, HAIKU, CODEX]));
    assert_eq!(preset_chip(&dir, OPUS), "deep", "before: the roles are what the preset deep says");
    let omp = StandInOmp::new();
    open_sheet_over(cx, handle, &view, &dir, omp.runner());
    assert!(report(cx, handle, &view).contains(&format!("omp role default: {OPUS}\n")));

    // The row's button opens the models the Thread offers; one of them is picked.
    click(cx, handle, "omp-set-modelroles-default");
    for model in [OPUS, SONNET, HAIKU, CODEX] {
        assert!(drawn(cx, handle, &choice_of("default", model)), "the menu offers {model}");
    }
    click(cx, handle, &choice_of("default", SONNET));
    // The keyboard does it as well: the click left the arrows on Default, so one arrow down is Smol, and Enter opens its menu.
    cx.update_window(handle, |_, window, cx| {
        window.press("down", cx);
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .unwrap();
    click(cx, handle, &choice_of("smol", HAIKU));

    let said = report(cx, handle, &view);
    assert!(said.contains(&format!("omp row modelRoles.default: Default = {SONNET:?}, saved")), "the row says it was saved:\n{said}");
    assert!(said.contains(&format!("omp row modelRoles.smol: Smol = {HAIKU:?}, saved")), "the second too:\n{said}");
    assert!(omp.calls().iter().all(|call| call.get(1).map(String::as_str) != Some("set")), "no role is `omp config set`: {:?}", omp.calls());

    // It is in the profile's file, with what was there before it.
    let config = OmpModelConfig::load_from_dir(&dir);
    assert_eq!((config.roles.get("default").map(String::as_str), config.roles.get("smol").map(String::as_str)), (Some(SONNET), Some(HAIKU)));
    assert_eq!(config.presets.len(), 2, "the presets are as they were");

    // What /role, /smol and /slow say is what the sheet wrote, and a Thread that starts now has the Preset that goes with it.
    assert_eq!(said_by(&dir, "/smol"), format!("Model role smol: {HAIKU}"));
    assert_eq!(said_by(&dir, "/slow"), "Model role slow: unset");
    assert_eq!(said_by(&dir, "/role default"), format!("Model role default: {SONNET}"));
    let roles = said_by(&dir, "/role");
    assert!(roles.contains(&format!("default={SONNET}, smol={HAIKU}")), "/role lists them: {roles}");
    assert_eq!(preset_chip(&dir, SONNET), "fast", "after: the roles are those of the preset fast");
    std::fs::remove_dir_all(&dir).ok();
}

#[gpui_kit::test]
fn where_the_thread_offers_no_models_a_role_is_typed_and_a_model_it_does_not_know_is_kept(cx: &mut TestAppContext) {
    forget_tabs();
    // The keys of the field (Backspace) are bound by the app.
    cx.update(crate::app::bind_keys);
    let dir = a_profile("typed", "modelRoles:\n  default: anthropic/claude-opus-4-6\n  commit: local/home-grown\n");
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    as_omp(cx, handle, &terminal);
    open_sheet_over(cx, handle, &view, &dir, StandInOmp::new().runner());
    assert!(report(cx, handle, &view).contains("omp role commit: local/home-grown\n"), "a model that nothing offers is shown by its id, as it is");

    // A click opens a field with what is there selected; what is typed replaces it, and Enter writes it.
    click(cx, handle, "omp-set-modelroles-plan");
    cx.update_window(handle, |_, window, cx| {
        let sheet = view.read(cx).omp_sheet.as_ref().expect("the sheet is open").sheet.clone();
        sheet.update(cx, |sheet, cx| sheet.type_text("openai/gpt-5-mini", window, cx));
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.run_until_parked();

    let said = report(cx, handle, &view);
    assert!(said.contains("omp row modelRoles.plan: Plan = \"openai/gpt-5-mini\", saved"), "the typed id was written:\n{said}");
    let config = OmpModelConfig::load_from_dir(&dir);
    assert_eq!(config.roles.get("plan").map(String::as_str), Some("openai/gpt-5-mini"));
    assert_eq!(config.roles.get("commit").map(String::as_str), Some("local/home-grown"), "the model that was not offered is still the role's");
    assert_eq!(config.roles.get("default").map(String::as_str), Some(OPUS));
    assert_eq!(said_by(&dir, "/role plan"), "Model role plan: openai/gpt-5-mini");

    // A role is not emptied: what was there stays, and the row says so.
    click(cx, handle, "omp-set-modelroles-plan");
    // Each key is an update of its own, as it is for a hand: the field has what Backspace left of its text when Enter is read.
    for key in ["backspace", "enter"] {
        cx.update_window(handle, |_, window, cx| {
            window.press(key, cx);
            window.render_frame(cx);
        })
        .unwrap();
    }
    cx.run_until_parked();
    let said = report(cx, handle, &view);
    assert!(said.contains("omp row modelRoles.plan: Plan = \"openai/gpt-5-mini\", failed"), "an emptied role stays and says why:\n{said}");
    assert_eq!(OmpModelConfig::load_from_dir(&dir).roles.get("plan").map(String::as_str), Some("openai/gpt-5-mini"));
    std::fs::remove_dir_all(&dir).ok();
}

#[gpui_kit::test]
fn a_role_that_could_not_be_written_goes_back_and_says_so_and_a_thread_on_another_computer_has_no_role_rows(cx: &mut TestAppContext) {
    forget_tabs();
    // A profile folder that cannot be made: a file stands where its parent should be.
    let blocker = std::env::temp_dir().join(format!("cursio-omp-sheet-{}-blocker", std::process::id()));
    std::fs::write(&blocker, "not a folder").unwrap();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, omp_offering(&[OPUS, SONNET]));
    open_sheet_over(cx, handle, &view, &blocker.join("agent"), StandInOmp::new().runner());
    click(cx, handle, "omp-set-modelroles-slow");
    click(cx, handle, &choice_of("slow", SONNET));
    let said = report(cx, handle, &view);
    assert!(said.contains("omp row modelRoles.slow: Slow = \"\", failed omp's config.yml was not updated"), "the row is back to not set, with the reason:\n{said}");
    assert!(said.contains("omp role slow: Not set\n"));
    std::fs::remove_file(&blocker).ok();

    // On another computer the profile is that computer's: no row is drawn that this window could not write.
    close_sheet(cx, handle, &view);
    let dir = a_profile("remote", "modelRoles:\n  default: anthropic/claude-opus-4-6\n");
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.local = false)).unwrap();
    open_sheet_over(cx, handle, &view, &dir, StandInOmp::new().runner());
    let remote = report(cx, handle, &view);
    assert!(remote.contains("omp settings: ready, tab model,") && !remote.contains("modelRoles"), "no role rows over ssh:\n{remote}");
    assert!(!drawn(cx, handle, "omp-roles-head"));
    std::fs::remove_dir_all(&dir).ok();
}
