//! Text that is not ASCII, put through what reads the manifest of a plugin (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

const BASE: &str = "id = \"linear-tasks\"\nname = \"Linear Tasks\"\nversion = \"0.1.0\"\ndescription = \"Show the issue.\"\nprotocol = 1\nrun = [\"bin/plugin\", \"--serve\"]\n\n[[commands]]\nid = \"sync\"\ntitle = \"Linear: Sync\"\nkeywords = [\"linear\"]\n\n[[settings]]\nkey = \"team\"\nkind = \"text\"\ntitle = \"Team key\"\ndefault = \"ENG\"\n";

#[test]
fn a_manifest_that_has_text_that_is_not_ascii_anywhere_in_it_is_read_or_refused_with_a_line() {
    parse_manifest(BASE, "linear-tasks").expect("the base is a manifest");
    hostile::each_splice(BASE, |text| {
        if let Err(message) = parse_manifest(text, "linear-tasks") {
            assert!(!message.is_empty(), "an error with nothing said");
            if let Some(line) = message.strip_prefix("line ").and_then(|rest| rest.split(':').next()).and_then(|n| n.parse::<usize>().ok()) {
                assert!(line >= 1 && line <= text.lines().count() + 1, "{message}");
            }
        }
    });
}

#[test]
fn a_folder_name_in_any_script_is_refused_or_taken_and_never_a_panic() {
    hostile::each_cut(0, |name, _| {
        let _ = parse_manifest(BASE, name);
    });
}
