//! Text that is not ASCII, put through what cuts a value of the page of an agent (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

#[test]
fn a_value_on_the_page_of_an_agent_is_cut_between_letters() {
    hostile::each_cut(0, |text, _| {
        for value in [text.to_string(), text.repeat(50)] {
            let out = cut(&value);
            assert!(out.chars().count() <= MAX_SHOWN + 1, "{} letters", out.chars().count());
            assert!(value.starts_with(out.strip_suffix('\u{2026}').unwrap_or(&out)));
            hostile::assert_cut_whole(&value, MAX_SHOWN + 1, &out);
        }
    });
}

#[test]
fn a_settings_file_with_text_that_is_not_ascii_in_it_is_read_or_refused_with_a_line() {
    let toml = "model = \"gpt-5\"\n# the folder\n[projects.\"/home/user/code\"]\ntrust_level = \"trusted\"\n\n[mcp_servers.docs]\ncommand = \"npx\"\nargs = [\"-y\", \"docs\"]\n";
    parse(toml, FileFormat::Toml).expect("the base is TOML");
    hostile::each_splice(toml, |text| match parse(text, FileFormat::Toml) {
        Ok(_) => {}
        Err(message) => assert!(message.starts_with("Not valid TOML"), "{message}"),
    });
    let json = "{\"a\": [1, 2], // note\n \"b\": \"c\"}";
    parse(json, FileFormat::Jsonc).expect("the base is JSON with a comment");
    hostile::each_splice(json, |text| match parse(text, FileFormat::Jsonc) {
        Ok(_) => {}
        Err(message) => assert!(message.starts_with("Not valid JSON"), "{message}"),
    });
}
