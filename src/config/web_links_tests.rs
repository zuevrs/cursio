//! The key `[terminal] web_links`: where a web link that a click opens in a pane goes. `system` (the browser of the system, as a link always went) until the file says
//! otherwise, two words, a word that is none is `system` (with a note: a link is not a reason to refuse the whole file), the template names the key at its default in the
//! table it belongs to, and the reference says what it does. The links that open other programs are the key `app_links`' and stay so.

use super::*;

const REFERENCE: &str = include_str!("../../docs/REFERENCE.md");

#[test]
fn a_file_that_says_nothing_opens_a_web_link_in_the_browser_of_the_system() {
    assert_eq!(Config::default().terminal.web_links, WebLinks::System);
    assert_eq!(Config::parse("").unwrap().terminal.web_links, WebLinks::System);
    assert_eq!(Config::parse("[terminal]\nscrollback = 500\n").unwrap().terminal.web_links, WebLinks::System, "the other keys of the table do not move it");
}

#[test]
fn the_two_words_are_read_in_any_case_and_written_back_by_their_own_word() {
    for (said, setting) in [("system", WebLinks::System), ("SYSTEM", WebLinks::System), ("cursio", WebLinks::Cursio), ("Cursio", WebLinks::Cursio), (" cursio ", WebLinks::Cursio)] {
        let config = Config::parse(&format!("[terminal]\nweb_links = \"{said}\"\n")).unwrap();
        assert_eq!(config.terminal.web_links, setting, "web_links = {said:?}");
    }
    for setting in [WebLinks::System, WebLinks::Cursio] {
        assert_eq!(WebLinks::from_word(setting.word()), Some(setting), "{setting:?} reads back from the word it is written with");
    }
    assert_eq!(WebLinks::from_word("browser"), None);
    assert_eq!(WebLinks::from_word(""), None);
}

#[test]
fn a_word_that_is_none_opens_in_the_browser_of_the_system_and_the_rest_of_the_file_is_kept() {
    for bad in ["\"browser\"", "\"safari\"", "3", "true", "\"\""] {
        let config = Config::parse(&format!("[terminal]\nscrollback = 777\nweb_links = {bad}\ncopy_on_select = true\n")).unwrap();
        assert_eq!(config.terminal.web_links, WebLinks::System, "web_links = {bad}: a link goes where it always went");
        assert_eq!((config.terminal.scrollback, config.terminal.copy_on_select), (777, true), "the other keys are read");
    }
}

#[test]
fn it_is_a_key_of_its_own_and_leaves_the_links_that_open_programs_alone() {
    let config = Config::parse("[terminal]\nweb_links = \"cursio\"\n").unwrap();
    assert_eq!((config.terminal.web_links, config.terminal.app_links), (WebLinks::Cursio, AppLinks::Ask));
    let config = Config::parse("[terminal]\napp_links = \"never\"\n").unwrap();
    assert_eq!((config.terminal.web_links, config.terminal.app_links), (WebLinks::System, AppLinks::Never));
}

#[test]
fn the_template_names_the_key_at_its_default_in_the_terminal_table_and_it_reads_back() {
    let line = "# web_links = \"system\"";
    assert_eq!(TEMPLATE.lines().filter(|template| *template == line).count(), 1, "{line}");
    let config = Config::parse(&format!("[terminal]\n{}\n", &line[2..])).unwrap();
    assert_eq!(config.terminal.web_links, WebLinks::System);
    let at = |key: &str| TEMPLATE.lines().position(|line| line.starts_with(key)).unwrap();
    assert!(at("# [terminal]") < at("# web_links"), "the key is in the terminal table");
    assert!(at("# web_links") < at("# [window]"), "and before the next table");
}

#[test]
fn the_reference_says_what_the_key_does_in_the_row_of_the_terminal_table() {
    let row = REFERENCE.lines().find(|line| line.starts_with("| `[terminal]` |")).expect("the table has a row for [terminal]");
    for word in ["`web_links` (`system` unless the file says otherwise)", "`cursio`", "a tab of Cursio's Browser", "`localhost`"] {
        assert!(row.contains(word), "the row of [terminal] in REFERENCE.md does not say {word}");
    }
    assert!(row.contains("`app_links`, `web_links`"), "the key is in the row's list of keys");
}
