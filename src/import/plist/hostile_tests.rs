//! A property list that a person brings from iTerm or Terminal has names of profiles in it, written in any script:
//! no panic, and what comes out is what the reader says it is.

use super::*;
use crate::testkit::mutate::{INPUTS, run};

fn plists() -> Vec<Vec<u8>> {
    [
        r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>New Bookmarks</key><array><dict><key>Name</key><string>Профиль</string><key>Guid</key><string>g1</string><key>Normal Font</key><string>Menlo-Regular 12</string><key>Background Color</key><dict><key>Red Component</key><real>0.1</real><key>Green Component</key><real>0.2</real><key>Blue Component</key><real>0.3</real></dict></dict></array></dict></plist>"#,
        r#"<plist version="1.0"><dict><key>Window Settings</key><dict><key>Basic</key><dict><key>name</key><string>Basic</string><key>FontAntialias</key><true/><key>columnCount</key><integer>80</integer><key>BackgroundColor</key><data>YnBsaXN0</data></dict></dict></dict></plist>"#,
        "<plist><dict><key>日本語</key><string>値</string><key>n</key><integer>9999999999999999999999</integer><key>f</key><real>1e999</real></dict></plist>",
        "<!-- c --><plist><array><string>a&amp;b&#1087;&#x44f;</string><date>2020-01-01T00:00:00Z</date></array></plist>",
    ]
    .iter()
    .map(|text| text.as_bytes().to_vec())
    .collect()
}

#[test]
fn a_plist_that_is_cut_changed_or_written_in_other_scripts_is_a_value_or_an_error() {
    run("plists", &plists(), INPUTS, 0x9115, |input| {
        let Ok(text) = std::str::from_utf8(input) else { return };
        let _ = parse_plist(text);
        let _ = parse_iterm(text);
        let _ = parse_terminal(text, &|bytes| String::from_utf8(bytes.to_vec()).ok());
    });
}
