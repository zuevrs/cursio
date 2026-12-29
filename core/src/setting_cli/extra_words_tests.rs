//! `get ID` and `reset ID` are about one setting. A word after it that is no `--json` is a mistake of the line, said with a two and nothing done: `reset ID 5` was no `set ID 5`, it put
//! the setting back at its default and dropped the 5, and `get ID --jsno` printed text where a program had asked for JSON.

use super::*;

fn said(args: &[&str], file: &Path) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|word| word.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&args, file, &mut out, &mut err);
    (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
}

fn file_in(name: &str) -> std::path::PathBuf {
    let dir = crate::testkit::scratch::fresh(&format!("setting-cli-extra-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("config.toml")
}

#[test]
fn a_word_that_get_has_no_use_for_is_refused_and_not_dropped() {
    let file = file_in("get");
    for (args, extra) in [(&["get", "chain_hints", "extra"][..], "extra"), (&["get", "chain_hints", "--jsno"], "--jsno"), (&["get", "chain_hints", "--json", "twice"], "twice")] {
        let (code, out, err) = said(args, &file);
        assert_eq!((code, out.as_str()), (2, ""), "{args:?}");
        let first = err.lines().next().unwrap_or_default();
        assert!(first.starts_with("cursio setting: ") && first.contains(extra), "{args:?}: {err}");
    }
    assert!(!file.exists());
}

#[test]
fn a_value_after_reset_is_refused_and_the_setting_is_not_put_back() {
    let file = file_in("reset");
    assert_eq!(said(&["set", "chain_hints", "off"], &file).0, 0);
    let written = std::fs::read_to_string(&file).unwrap();
    let (code, out, err) = said(&["reset", "chain_hints", "on"], &file);
    assert_eq!((code, out.as_str()), (2, ""), "{err}");
    assert!(err.contains("reset takes one setting"), "{err}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), written, "nothing was written");
}

#[test]
fn json_after_the_setting_is_still_taken() {
    let file = file_in("json");
    assert!(said(&["get", "chain_hints", "--json"], &file).1.contains("\"value\""));
    assert!(said(&["reset", "chain_hints", "--json"], &file).1.contains("\"wrote\""));
}
