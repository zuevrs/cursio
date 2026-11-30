//! The reader of an `Info.plist` (`plist::string_of`): it answers only for a key that is there once and whose value is a plain string, in the file that `bundle.sh` writes and in the shapes that a
//! tool of Apple writes, and for nothing it is not sure of. What it reads decides whether a copy of the app is the one that was meant, so a doubt is an answer of none.

use super::plist::string_of;

/// The file that `bundle.sh` writes, with its keys.
const BUNDLE_SH: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleLocalizations</key><array><string>en</string><string>ru</string></array>
    <key>CFBundleIdentifier</key><string>dev.cursio.terminal</string>
    <key>CFBundleExecutable</key><string>cursio</string>
    <key>CFBundleShortVersionString</key><string>0.1.0-alpha.5</string>
    <key>CFBundleVersion</key><string>0.1.0-alpha.5</string>
    <key>LSUIElement</key><false/>
</dict>
</plist>
"#;

#[test]
fn the_keys_of_the_file_that_the_bundle_script_writes_are_read() {
    assert_eq!(string_of(BUNDLE_SH, "CFBundleIdentifier").as_deref(), Some("dev.cursio.terminal"));
    assert_eq!(string_of(BUNDLE_SH, "CFBundleExecutable").as_deref(), Some("cursio"));
    assert_eq!(string_of(BUNDLE_SH, "CFBundleShortVersionString").as_deref(), Some("0.1.0-alpha.5"));
    assert_eq!(string_of(BUNDLE_SH, "CFBundleVersion").as_deref(), Some("0.1.0-alpha.5"));
}

#[test]
fn a_key_that_is_not_there_or_is_there_twice_or_holds_no_string_is_none() {
    assert_eq!(string_of(BUNDLE_SH, "CFBundleName"), None, "not there");
    // A key is its whole name: `CFBundleVersion` is not the start of `CFBundleVersionNumber`, and `Version` is not the end of `CFBundleVersion`.
    assert_eq!(string_of("<dict><key>CFBundleVersionNumber</key><string>1</string></dict>", "CFBundleVersion"), None);
    assert_eq!(string_of(BUNDLE_SH, "Version"), None);
    // Twice is a file that cannot be trusted to say which one counts.
    let twice = "<dict><key>CFBundleVersion</key><string>1</string><key>CFBundleVersion</key><string>2</string></dict>";
    assert_eq!(string_of(twice, "CFBundleVersion"), None);
    // A value that is not a string is no string: a boolean, a number, an array, a dictionary.
    for value in ["<false/>", "<true/>", "<integer>6</integer>", "<array><string>en</string></array>", "<dict></dict>", "<data>AAAA</data>"] {
        let text = format!("<dict><key>LSUIElement</key>{value}</dict>");
        assert_eq!(string_of(&text, "LSUIElement"), None, "{value}");
    }
    // The end of the file in the middle of a value.
    assert_eq!(string_of("<dict><key>CFBundleVersion</key><string>0.1.0", "CFBundleVersion"), None);
    assert_eq!(string_of("<dict><key>CFBundleVersion</key>", "CFBundleVersion"), None);
    assert_eq!(string_of("<dict><key>CFBundleVersion</key><string>1</str", "CFBundleVersion"), None);
    assert_eq!(string_of("", "CFBundleVersion"), None);
}

#[test]
fn what_a_tool_of_apple_puts_between_the_key_and_its_value_is_let_by() {
    let text = "<dict>\n\t<key>CFBundleVersion</key>\n\t<!-- a note -->\n\t<string>0.1.0-alpha.5</string>\n</dict>";
    assert_eq!(string_of(text, "CFBundleVersion").as_deref(), Some("0.1.0-alpha.5"));
    // An empty string is a string, written in either way; a string with spaces around its words keeps them.
    assert_eq!(string_of("<key>K</key><string/>", "K").as_deref(), Some(""));
    assert_eq!(string_of("<key>K</key><string></string>", "K").as_deref(), Some(""));
    assert_eq!(string_of("<key>K</key><string> Cursio </string>", "K").as_deref(), Some(" Cursio "));
}

#[test]
fn the_five_names_of_xml_are_read_and_no_other_is() {
    let text = "<key>K</key><string>Tom &amp; Jerry&apos;s &lt;Cursio&gt; &quot;beta&quot;</string>";
    assert_eq!(string_of(text, "K").as_deref(), Some("Tom & Jerry's <Cursio> \"beta\""));
    // A name that is not one of the five, a number that is not one, and an & with no end are doubts: none.
    assert_eq!(string_of("<key>K</key><string>a &nbsp; b</string>", "K"), None);
    assert_eq!(string_of("<key>K</key><string>a &#65; b</string>", "K"), None);
    assert_eq!(string_of("<key>K</key><string>a & b</string>", "K"), None);
    assert_eq!(string_of("<key>K</key><string>a &amp b</string>", "K"), None);
}

#[test]
fn a_file_that_is_not_xml_says_nothing() {
    // The binary form of a plist starts with its own marker, and holds no `<key>` to be found.
    let binary = "bplist00\u{d1}\u{1}\u{2}CFBundleVersion\u{8}";
    assert_eq!(string_of(binary, "CFBundleVersion"), None);
    assert_eq!(string_of("{\"CFBundleVersion\": \"1\"}", "CFBundleVersion"), None);
    // A key that sits inside a comment is not asked of, and a string with a key's look inside it is a string.
    let comment = "<!-- <key>K</key><string>old</string> --><key>K</key><string>new</string>";
    assert_eq!(string_of(comment, "K"), None, "two keys are two, a comment or not");
    assert_eq!(string_of("<key>J</key><string>x <key>K</key><string>y</string></string><key>K</key><string>z</string>", "K"), None);
}

#[test]
fn a_long_value_is_read_whole_and_words_of_every_script_come_back_as_they_are() {
    let long = "a".repeat(100_000);
    assert_eq!(string_of(&format!("<key>K</key><string>{long}</string>"), "K").as_deref(), Some(long.as_str()));
    let words = "Курсио 日本語 🧪";
    assert_eq!(string_of(&format!("<key>K</key><string>{words}</string>"), "K").as_deref(), Some(words));
}
