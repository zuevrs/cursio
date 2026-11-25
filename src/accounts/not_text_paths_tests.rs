//! The fourth pass of the audit `night_hostile_sessions`: the structs that a command gives back with a `PathBuf` in them and that are written as JSON
//! (`account list --json`, `git clone --json`, the plan of a rotation). `serde` writes no path that is not UTF-8, so one folder that is not text made the
//! whole of a list an error; the folder of a layout is written in its lossy form (`config::folder_as_text`), and so is the folder of these.

use super::*;
use crate::gitops::clone::Cloned;
use crate::library::{NativeItem, NativeKind, NativeSource};

/// A name that is not text: half of a pair of UTF-16 letters where a Windows has one (its names are 16-bit), bytes of no letter where a Unix has.
fn not_text() -> std::ffi::OsString {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt as _;
        std::ffi::OsString::from_wide(&[0x68, 0xD800, 0x69])
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt as _;
        std::ffi::OsString::from_vec(b"h\xff\xfei".to_vec())
    }
}

fn folder() -> PathBuf {
    Path::new("base").join(not_text()).join("work")
}

fn profile() -> ProfileInfo {
    ProfileInfo {
        product: "claude".into(),
        agent: "Claude Code".into(),
        profile: "work".into(),
        active: true,
        dir: folder(),
        env_var: "CLAUDE_CONFIG_DIR".into(),
        status: QuotaStatus::Ok,
        five_hour_pct: None,
        seven_day_pct: None,
        exhausted_at: None,
    }
}

/// What every one of them says for the folder: its lossy form, which has the replacement letter where the name is not text.
fn is_the_lossy_folder(said: &serde_json::Value, tail: &str) {
    let text = said.as_str().unwrap_or_else(|| panic!("no text in {said}"));
    assert!(text.contains('\u{fffd}') && text.ends_with(tail), "the folder is its lossy form: {text:?}");
}

#[test]
fn a_profile_whose_folder_is_not_text_is_written_as_json_with_the_folder_in_its_lossy_form() {
    let json = serde_json::to_value(profile()).expect("one folder that is not text must not make the list of accounts an error");
    is_the_lossy_folder(&json["dir"], "work");
    assert_eq!(json["profile"], "work");
    let listed = to_json_line(&vec![profile(), ProfileInfo { profile: "second".into(), dir: Path::new("base").join("second"), ..profile() }]);
    let listed = listed.expect("`account list --json` with one folder that is not text");
    assert!(listed.contains("second"), "the other profile is in the list: {listed}");
}

#[test]
fn a_rotation_whose_folder_is_not_text_is_written_as_json_with_the_folder_in_its_lossy_form() {
    let outcome = RateLimitOutcome {
        product: "claude".into(),
        exhausted_profile: "work".into(),
        next_profile: Some(profile()),
        auto_rotated: true,
        handoff_env: Some(("CLAUDE_CONFIG_DIR".into(), folder())),
        not_saved: None,
    };
    let json = serde_json::to_value(&outcome).expect("one folder that is not text must not make the outcome of a rotation an error");
    is_the_lossy_folder(&json["next_profile"]["dir"], "work");
    assert_eq!(json["handoff_env"][0], "CLAUDE_CONFIG_DIR");
    is_the_lossy_folder(&json["handoff_env"][1], "work");
}

#[test]
fn a_native_item_whose_file_is_not_text_is_written_as_json_with_the_file_in_its_lossy_form() {
    let item = NativeItem {
        name: "x".into(),
        description: "d".into(),
        kind: NativeKind::Command,
        source: NativeSource::Claude,
        project_scoped: false,
        path: Path::new("base").join(not_text()).join("x.md"),
    };
    let json = serde_json::to_value(&item).expect("one file that is not text must not make a native item an error");
    is_the_lossy_folder(&json["path"], "x.md");
}

#[test]
fn a_clone_whose_folder_is_not_text_is_written_as_json_with_the_folder_in_its_lossy_form() {
    let cloned = Cloned { path: folder(), branch: Some("main".into()) };
    let json = serde_json::to_value(&cloned).expect("one folder that is not text must not make what a clone made an error");
    is_the_lossy_folder(&json["path"], "work");
    assert_eq!(json["branch"], "main");
}

#[test]
fn the_pair_of_a_handoff_is_written_as_a_list_of_the_name_and_the_folder_as_it_was_and_is_read_back_the_same() {
    let dir = Path::new("base").join("работа");
    let mut outcome = RateLimitOutcome {
        product: "claude".into(),
        exhausted_profile: "work".into(),
        next_profile: None,
        auto_rotated: false,
        handoff_env: Some(("CLAUDE_CONFIG_DIR".into(), dir.clone())),
        not_saved: None,
    };
    let json = serde_json::to_value(&outcome).unwrap();
    assert_eq!(json["handoff_env"], serde_json::json!(["CLAUDE_CONFIG_DIR", dir.to_string_lossy()]));
    assert_eq!(serde_json::from_value::<RateLimitOutcome>(json).unwrap(), outcome);
    outcome.handoff_env = None;
    assert!(serde_json::to_value(&outcome).unwrap().get("handoff_env").is_none(), "no pair is no key");
}

#[test]
fn a_folder_that_is_text_is_written_as_it_was() {
    let json = serde_json::to_value(ProfileInfo { dir: Path::new("base").join("работа"), ..profile() }).unwrap();
    assert_eq!(json["dir"], Path::new("base").join("работа").to_string_lossy().as_ref());
}
