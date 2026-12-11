//! `cursio setting set` and `reset` of a setting that took the place of older keys (`thread_calls`, `font.stroke_weight`, `font.bold_italic`, `terminal.cursor_blink_interval`) or that is read under an older
//! name too (`terminal.terminal_min_contrast`, `min_contrast`): what they write is what
//! the row of Settings writes, the older keys taken out of the file with it, so that the reader reads what was set and a reset is not an older word coming back.

use super::*;
use crate::config::{BoldItalic, Config, StrokeWeight, ThreadCalls};
use crate::config_edit::Pick;
use std::path::PathBuf;

fn said(args: &[&str], file: &Path) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|word| word.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args, file, &mut out, &mut err);
    (code, String::from_utf8_lossy(&out).into_owned(), String::from_utf8_lossy(&err).into_owned())
}

/// A config file of its own that says `text`.
fn file_saying(name: &str, text: &str) -> PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("setting-cli-older-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("config.toml");
    std::fs::write(&file, text).unwrap();
    file
}

/// One setting that has older keys: its id, the value to set it to, the pick of Settings that writes the same, the keys that the row of Settings puts back to default, and a file that still says
/// the older keys (the reader reads them where the key says nothing, and over `grouped`, `both` and a time for these).
struct Case {
    id: &'static str,
    value: &'static str,
    pick: Pick,
    row: Vec<(&'static str, &'static str)>,
    before: &'static str,
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            id: "thread_calls",
            value: "grouped",
            pick: Pick::ThreadCalls(ThreadCalls::Grouped),
            row: vec![("", "thread_calls"), ("", "show_thoughts"), ("", "hide_calls")],
            before: "show_thoughts = false\nhide_calls = \"all\"\n",
        },
        Case {
            id: "font.stroke_weight",
            value: "normal",
            pick: Pick::StrokeWeight(StrokeWeight::Normal),
            row: vec![("font", "stroke_weight"), ("font", "weight"), ("font", "thicken"), ("font", "thin")],
            before: "[font]\nweight = \"medium\"\nthicken = \"strong\"\nthin = \"light\"\n",
        },
        Case {
            id: "font.bold_italic",
            value: "both",
            pick: Pick::FontBoldItalic(BoldItalic::Both),
            row: vec![("font", "bold_italic"), ("font", "force_styles")],
            before: "[font]\nforce_styles = true\n",
        },
        Case {
            id: "terminal.cursor_blink_interval",
            value: "400",
            pick: Pick::CursorBlinkInterval(400),
            row: vec![("terminal", "cursor_blink_interval"), ("terminal", "cursor_blink_speed")],
            before: "[terminal]\ncursor_blink_speed = \"fast\"\n",
        },
        Case {
            id: "terminal.terminal_min_contrast",
            value: "false",
            pick: Pick::TerminalMinContrast(false),
            row: vec![("terminal", "terminal_min_contrast"), ("terminal", "min_contrast")],
            before: "[terminal]\nmin_contrast = true\n",
        },
    ]
}

/// What the reader makes of a file, for the answers that the older keys of the setting change.
fn read_as(id: &str, text: &str) -> String {
    let config = Config::parse(text).unwrap_or_else(|error| panic!("{id}: {error}\n{text}"));
    match id {
        "thread_calls" => format!("{:?} {:?} {}", config.thread_calls(), config.hide_calls(), config.show_thoughts()),
        "font.stroke_weight" => format!("{:?}", config.font.stroke()),
        "font.bold_italic" => format!("{:?}", config.font.faces()),
        "terminal.terminal_min_contrast" => config.terminal.terminal_min_contrast.to_string(),
        _ => config.terminal.blink_half_ms().to_string(),
    }
}

#[test]
fn a_set_writes_what_the_row_of_settings_writes_and_the_older_keys_do_not_stay() {
    let mut problems = Vec::new();
    for case in cases() {
        let file = file_saying(&case.id.replace('.', "-"), case.before);
        let (code, out, err) = said(&["set", case.id, case.value], &file);
        if (code, err.as_str()) != (0, "") {
            problems.push(format!("{}: set was refused: {out}{err}", case.id));
            continue;
        }
        let after = std::fs::read_to_string(&file).unwrap();
        let by_settings = crate::config_edit::apply(case.before, &case.pick.changes()).unwrap();
        if after != by_settings {
            problems.push(format!("{}: the file is not what the row of Settings leaves\n--- set\n{after}--- row\n{by_settings}", case.id));
        }
        let only_the_key = crate::config_edit::apply("", &case.pick.changes()).unwrap();
        if read_as(case.id, &after) != read_as(case.id, &only_the_key) {
            problems.push(format!("{}: the reader does not read what was set: {} for {}\n{after}", case.id, read_as(case.id, &after), read_as(case.id, &only_the_key)));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn a_reset_takes_the_older_keys_out_with_the_key_as_the_row_of_settings_does() {
    let mut problems = Vec::new();
    for case in cases() {
        let file = file_saying(&format!("reset-{}", case.id.replace('.', "-")), case.before);
        let (code, out, err) = said(&["--json", "reset", case.id], &file);
        if (code, err.as_str()) != (0, "") {
            problems.push(format!("{}: reset was refused: {out}{err}", case.id));
            continue;
        }
        let said_so: serde_json::Value = serde_json::from_str(&out).unwrap();
        if said_so["wrote"] != json!(true) {
            problems.push(format!("{}: the file says an older key and the reset says it wrote nothing: {out}", case.id));
        }
        let after = std::fs::read_to_string(&file).unwrap();
        let by_settings = crate::config_edit::apply(case.before, &Pick::ResetRow(case.row.clone()).changes()).unwrap();
        if after != by_settings {
            problems.push(format!("{}: the file is not what the row of Settings leaves\n--- reset\n{after}--- row\n{by_settings}", case.id));
        }
        if read_as(case.id, &after) != read_as(case.id, "") {
            problems.push(format!("{}: after a reset the reader does not read the default: {} for {}\n{after}", case.id, read_as(case.id, &after), read_as(case.id, "")));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The ids of the older keys that a case's file says: its row of Settings begins with the setting's own key, and every other key of it is an older one.
fn older_ids(case: &Case) -> Vec<String> {
    case.row[1..].iter().map(|&(table, key)| if table.is_empty() { key.to_string() } else { format!("{table}.{key}") }).collect()
}

#[test]
fn a_get_lists_the_older_keys_that_the_file_still_says_and_keeps_the_value_alone_on_its_line() {
    let mut problems = Vec::new();
    for case in cases() {
        let file = file_saying(&format!("get-{}", case.id.replace('.', "-")), case.before);
        let older = older_ids(&case);
        let (code, out, err) = said(&["get", case.id], &file);
        if code != 0 || out.trim().lines().count() != 1 {
            problems.push(format!("{}: the value is not alone on its line: {code} {out:?} {err:?}", case.id));
        }
        for id in &older {
            if !err.contains(id.as_str()) {
                problems.push(format!("{}: `get` does not name the older key {id}: {err:?}", case.id));
            }
        }
        let (code, out, err) = said(&["--json", "get", case.id], &file);
        let got: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|error| panic!("{}: {error}: {out}", case.id));
        if (code, err.as_str()) != (0, "") || got["older_keys"] != json!(older) {
            problems.push(format!("{}: the json of `get` does not list {older:?}: {code} {out} {err:?}", case.id));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn a_get_of_a_setting_whose_file_has_no_older_key_says_nothing_more() {
    for case in cases() {
        let file = file_saying(&format!("get-plain-{}", case.id.replace('.', "-")), "");
        let (code, _, err) = said(&["get", case.id], &file);
        assert_eq!((code, err.as_str()), (0, ""), "{}", case.id);
        let (_, out, err) = said(&["--json", "get", case.id], &file);
        let got: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert!(got.get("older_keys").is_none() && err.is_empty(), "{}: nothing to list: {out}{err}", case.id);
        // Once the setting itself is written the older keys are gone from the file, and so from the answer.
        assert_eq!(said(&["set", case.id, case.value], &file).0, 0, "{}", case.id);
        let (_, out, _) = said(&["--json", "get", case.id], &file);
        assert!(serde_json::from_str::<serde_json::Value>(&out).unwrap().get("older_keys").is_none(), "{}: {out}", case.id);
    }
}

#[test]
fn a_file_without_the_older_keys_is_written_and_put_back_as_it_was() {
    for case in cases() {
        let file = file_saying(&format!("plain-{}", case.id.replace('.', "-")), "");
        assert_eq!(said(&["set", case.id, case.value], &file).0, 0, "{}", case.id);
        let after = std::fs::read_to_string(&file).unwrap();
        assert_eq!(after, crate::config_edit::apply("", &case.pick.changes()).unwrap(), "{}: the key alone", case.id);
        let (code, out, _) = said(&["--json", "reset", case.id], &file);
        assert_eq!(code, 0, "{}", case.id);
        let said_so: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(said_so["wrote"], json!(true), "{}: the key was in the file", case.id);
        let (_, out, _) = said(&["--json", "reset", case.id], &file);
        let said_so: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(said_so["wrote"], json!(false), "{}: and a second reset has nothing to do", case.id);
    }
}
