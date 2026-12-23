//! The settings file: made from a person's own settings, and read back from a file that anyone may have written.

use super::allow::{Place, Section, Why};
use super::file::{self, Document, MOST_BYTES, Refusal};
use super::{Platform, fixtures_tests as fixtures};
use toml::Value;

fn export_all(config: &str, from: Platform) -> file::Made {
    file::export(Some(config), from, &Section::ALL).expect("the fixture exports")
}

fn carried(doc: &Document) -> Vec<(&'static str, Value)> {
    doc.values.iter().map(|(field, value)| (field.id, value.clone())).collect()
}

fn text(word: &str) -> Value {
    Value::String(word.to_string())
}

/// A file that heads correctly, with `rest` after it.
fn headed(rest: &str) -> String {
    format!("format = \"cursio-settings\"\nversion = 1\nfrom = \"mac\"\n{rest}")
}

fn unsupported(doc: &Document) -> Vec<(String, Why)> {
    let mut list: Vec<(String, Why)> = doc
        .unsupported
        .iter()
        .map(|one| (match &one.place { Place::Setting(field) => field.id.to_string(), Place::Named(name) => name.clone() }, one.why))
        .collect();
    list.sort_by(|a, b| a.0.cmp(&b.0));
    list
}

#[test]
fn a_mac_persons_settings_are_exported_by_the_list_and_nothing_else() {
    let made = export_all(fixtures::MAC, Platform::Mac);
    let doc = file::read(&made.text).expect("what was made is read");
    assert_eq!(doc.from, Platform::Mac);
    assert_eq!(
        carried(&doc),
        [
            ("theme", text("nord")),
            ("theme_light", text("solarized-light")),
            ("interface_style", text("glass")),
            ("glass_amount", Value::Integer(2)),
            ("pane_glass", Value::Boolean(true)),
            ("animation_style", text("natural")),
            ("agent_icons", text("colour")),
            ("density", text("compact")),
            ("ui_scale", Value::Integer(110)),
            ("tabs", text("vertical")),
            ("tabs_side", text("right")),
            ("tabs_hide", text("auto")),
            ("list_rows", text("with_model")),
            ("chrome", text("hover")),
            ("language", text("ru")),
            ("font_family", text("JetBrains Mono")),
            ("font_size", Value::Float(13.5)),
            ("font_line_height", Value::Float(1.4)),
            ("font_ligatures", Value::Boolean(true)),
            ("cursor_shape", text("bar")),
            ("cursor_blink", text("on")),
            ("copy_on_select", Value::Boolean(true)),
            ("option_as_meta", Value::Boolean(true)),
            ("scrollback", Value::Integer(20000)),
        ]
    );
    let mut keys: Vec<(&str, Vec<String>)> = doc.keys.iter().map(|entry| (entry.id, entry.chords.iter().map(|key| key.word()).collect())).collect();
    keys.sort();
    assert_eq!(keys.len(), 4);
    assert_eq!(made.counts, [(Section::Appearance, 15), (Section::Terminal, 9), (Section::Keys, 4)]);
    assert_eq!(made.carries(), 28);
    assert!(doc.unsupported.is_empty(), "what a file made here says, it takes: {:?}", doc.unsupported);
}

/// The word that would give a thing away is in the person's settings in every place a person or a later Cursio may put it: at the top, in a table the list does not name, in a table it does
/// one level down, in a list, in an array of tables, in a key that is not on the list of keys. None of it is in what the file says, and nothing of it is read to be left out.
#[test]
fn nothing_that_is_not_on_the_list_gets_out_however_deep_it_is() {
    for (config, from) in [(fixtures::MAC, Platform::Mac), (fixtures::WINDOWS, Platform::Windows)] {
        let made = export_all(config, from);
        assert!(!made.text.contains(fixtures::SENTINEL), "something got out:\n{}", made.text);
        for what in ["/Users", "example", "key_run", "agents", "computers", "folders", "editor", "api_key", "history", "shell", "fallback", "login", "host", "token", "TOKEN"] {
            assert!(!made.text.contains(what), "{what} got out:\n{}", made.text);
        }
        assert!(made.text.lines().all(|line| line.starts_with('#') || line.starts_with('[') || line.contains(" = ") || line.is_empty()), "{}", made.text);
    }
}

#[test]
fn what_stays_behind_is_said_with_the_reason() {
    let made = export_all(fixtures::MAC, Platform::Mac);
    let own_look = made.left.iter().find(|one| matches!(&one.place, Place::Setting(field) if field.id == "theme_dark")).expect("the look of the person's own stays");
    assert_eq!(own_look.why, Why::OwnLook);
    assert!(made.left.iter().filter(|one| matches!(one.place, Place::Setting(_))).count() == 1, "{:?}", made.left);
    let named: Vec<&Place> = made.left.iter().map(|one| &one.place).filter(|place| matches!(place, Place::Named(_))).collect();
    assert_eq!(named.len(), 5, "five shortcuts stay: {named:?}");
}

#[test]
fn the_same_settings_make_the_same_file_and_it_reads_back_whole() {
    for (config, from) in [(fixtures::MAC, Platform::Mac), (fixtures::WINDOWS, Platform::Windows)] {
        let first = export_all(config, from);
        let second = export_all(config, from);
        assert_eq!(first.text, second.text);
        let doc = file::read(&first.text).unwrap();
        assert_eq!(doc.from, from);
        assert_eq!(doc.values.len() + doc.keys.len(), first.carries());
    }
}

#[test]
fn a_font_family_at_the_character_limit_survives_the_exchange_in_utf8() {
    let family = "\u{20000}".repeat(super::allow::MOST_FAMILY_LETTERS);
    let config = format!("[font]\nfamily = \"{family}\"\n");
    for from in [Platform::Mac, Platform::Windows] {
        let made = export_all(&config, from);
        let doc = file::read(&made.text).unwrap();
        assert_eq!(carried(&doc), [("font_family", text(&family))]);
        assert!(doc.unsupported.is_empty());
    }
    let too_long = headed(&format!("[terminal]\nfont_family = \"{family}x\"\n"));
    assert_eq!(unsupported(&file::read(&too_long).unwrap()), [("font_family".to_string(), Why::OutOfRange)]);
}

#[test]
fn the_file_of_a_pc_says_so_and_carries_what_a_pc_has() {
    let made = export_all(fixtures::WINDOWS, Platform::Windows);
    assert!(made.text.contains("from = \"windows\""));
    let doc = file::read(&made.text).unwrap();
    assert_eq!(doc.from, Platform::Windows);
    let values = carried(&doc);
    assert!(values.contains(&("theme", text("auto"))));
    assert!(values.contains(&("theme_dark", text("tokyo-night"))));
    assert!(values.contains(&("font_size", Value::Integer(12))), "a whole size stays a whole number");
    assert!(values.contains(&("font_ligatures", Value::Boolean(false))), "a switch that is off is carried as off");
    assert_eq!(made.counts, [(Section::Appearance, 4), (Section::Terminal, 7), (Section::Keys, 2)]);
    assert_eq!(made.left.len(), 1, "the one key of the Windows key stays: {:?}", made.left);
}

#[test]
fn a_file_of_a_part_has_only_that_part() {
    let only = |sections: &[Section]| file::export(Some(fixtures::MAC), Platform::Mac, sections).unwrap();
    let keys = only(&[Section::Keys]);
    assert_eq!(keys.counts, [(Section::Keys, 4)]);
    assert!(!keys.text.contains("[appearance]") && !keys.text.contains("[terminal]"), "{}", keys.text);
    let look = only(&[Section::Appearance]);
    assert!(look.text.contains("[appearance]") && !look.text.contains("[keys]") && !look.text.contains("[terminal]"));
    let none = only(&[]);
    assert!(none.counts.is_empty() && none.carries() == 0);
    assert!(file::read(&none.text).unwrap().values.is_empty(), "an empty file is still a file");
}

#[test]
fn a_person_with_no_settings_file_or_an_untouched_one_carries_nothing() {
    for config in [None, Some(""), Some("# only comments\n"), Some("\u{feff}\n")] {
        let made = file::export(config, Platform::Mac, &Section::ALL).unwrap();
        assert_eq!(made.carries(), 0, "{config:?}");
        assert!(made.left.is_empty());
    }
}

#[test]
fn settings_with_a_mistake_are_not_exported_and_the_line_is_told() {
    let broken = "theme = \"nord\"\n\nfont = [\n";
    match file::export(Some(broken), Platform::Mac, &Section::ALL) {
        Err(Refusal::Unreadable { line }) => assert!(matches!(line, Some(3..=4)), "{line:?}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_value_the_reader_would_keep_but_a_file_does_not_stays_behind() {
    let odd = "ui_scale = 87\nglass_amount = 9\nanimation_style = \"Natural\"\n[font]\nfamily = \"/Library/Fonts/x.ttf\"\nsize = \"big\"\n[terminal]\nscrollback = 5000000\ncopy_on_select = \"yes\"\n";
    let made = file::export(Some(odd), Platform::Mac, &Section::ALL).unwrap();
    assert_eq!(made.carries(), 0, "{}", made.text);
    let mut why: Vec<(&str, Why)> = made.left.iter().filter_map(|one| if let Place::Setting(field) = &one.place { Some((field.id, one.why)) } else { None }).collect();
    why.sort_by(|a, b| a.0.cmp(b.0));
    assert_eq!(
        why,
        [
            ("animation_style", Why::NotAWord),
            ("copy_on_select", Why::WrongKind),
            ("font_family", Why::NotAName),
            ("font_size", Why::WrongKind),
            ("glass_amount", Why::OutOfRange),
            ("scrollback", Why::OutOfRange),
            ("ui_scale", Why::OutOfRange),
        ]
    );
}

#[test]
fn a_file_that_is_not_ours_or_not_of_a_shape_this_cursio_reads_is_refused_whole() {
    let cases: [(&str, Refusal); 14] = [
        ("", Refusal::NotOurs),
        ("theme = \"dark\"\n", Refusal::NotOurs),
        ("format = \"something-else\"\nversion = 1\nfrom = \"mac\"\n", Refusal::NotOurs),
        ("format = 3\nversion = 1\nfrom = \"mac\"\n", Refusal::NotOurs),
        ("format = \"cursio-settings\"\nfrom = \"mac\"\n", Refusal::Heading),
        ("format = \"cursio-settings\"\nversion = \"1\"\nfrom = \"mac\"\n", Refusal::Heading),
        ("format = \"cursio-settings\"\nversion = 0\nfrom = \"mac\"\n", Refusal::Heading),
        ("format = \"cursio-settings\"\nversion = -1\nfrom = \"mac\"\n", Refusal::Heading),
        ("format = \"cursio-settings\"\nversion = 1.0\nfrom = \"mac\"\n", Refusal::Heading),
        ("format = \"cursio-settings\"\nversion = 1\n", Refusal::Heading),
        ("format = \"cursio-settings\"\nversion = 1\nfrom = \"linux\"\n", Refusal::Heading),
        ("format = \"cursio-settings\"\nversion = 1\nfrom = \"Mac\"\n", Refusal::Heading),
        ("format = \"cursio-settings\"\nversion = 2\nfrom = \"mac\"\n", Refusal::Newer(2)),
        ("format = \"cursio-settings\"\nversion = 9999999999\nfrom = \"mac\"\n", Refusal::Newer(9999999999)),
    ];
    for (text, refusal) in cases {
        assert_eq!(file::read(text).err(), Some(refusal.clone()), "{text:?}");
    }
}

#[test]
fn a_file_that_is_not_toml_or_has_a_name_twice_is_refused_with_its_line() {
    for (text, line) in [
        (headed("theme = \n"), 4),
        (headed("[appearance]\ntheme = \"a\"\ntheme = \"b\"\n"), 6),
        (headed("[appearance]\n[appearance]\n"), 5),
        (headed("not toml at all\n"), 4),
        (headed("[appearance]\ntheme = \"nord\u{7}\"\n"), 5),
    ] {
        match file::read(&text) {
            Err(Refusal::Unreadable { line: Some(at) }) => assert!(at == line || at == line + 1 || at + 1 == line, "{text:?}: line {at}, wanted about {line}"),
            other => panic!("{text:?}: {other:?}"),
        }
    }
    assert!(matches!(file::read("\u{0}\u{1}binary"), Err(Refusal::Unreadable { .. })));
}

#[test]
fn a_file_that_is_too_big_or_has_too_many_entries_is_refused_before_it_is_used() {
    let big = format!("{}# {}\n", headed(""), "x".repeat(MOST_BYTES));
    assert_eq!(file::read(&big).err(), Some(Refusal::TooBig));
    let just = headed(&format!("# {}\n", "x".repeat(MOST_BYTES - 200)));
    assert!(file::read(&just).is_ok(), "a file as big as the most is read");
    let many: String = (0..401).map(|number| format!("n{number} = {number}\n")).collect();
    assert_eq!(file::read(&headed(&format!("[appearance]\n{many}"))).err(), Some(Refusal::TooMany));
    let many_tables: String = (0..401).map(|number| format!("[t{number}]\n")).collect();
    assert_eq!(file::read(&headed(&many_tables)).err(), Some(Refusal::TooMany));
}

#[test]
fn a_table_or_a_list_inside_an_entry_is_refused_whole() {
    for rest in [
        "[appearance]\ntheme = { nested = \"x\" }\n",
        "[appearance.deeper]\ntheme = \"nord\"\n",
        "[terminal]\nfont_family = [[\"a\"]]\n",
        "[keys]\nnext-tab = [[\"primary-t\"]]\n",
        "[keys]\nnext-tab = [{ a = 1 }]\n",
        "[keys.next-tab]\na = 1\n",
    ] {
        assert_eq!(file::read(&headed(rest)).err(), Some(Refusal::Nested), "{rest}");
    }
    // Nested a long way down is refused by the reader of TOML itself, before anything here looks at it.
    let deep = format!("{}a = {}1{}\n", headed("[appearance]\n"), "[".repeat(300), "]".repeat(300));
    assert!(file::read(&deep).is_err());
    // A table the list does not name is only named, and what is in it is not looked at.
    let other = file::read(&headed("[agents.a.b.c]\nx = 1\n")).unwrap();
    assert_eq!(unsupported(&other), [("agents".to_string(), Why::NotCarried)]);
}

#[test]
fn a_value_that_is_doubtful_is_left_behind_and_the_rest_is_taken() {
    let file = headed(
        "[appearance]\ntheme = \"nord\"\ntheme_light = \"my-own-look\"\ntheme_dark = \"include:/etc/passwd\"\nui_scale = 87\nglass_amount = 2.0\ndensity = \"Compact\"\nagent_icons = [\"plain\"]\n\
         pane_glass = \"true\"\nanimation_style = \"\"\nnot_a_setting = 1\n[terminal]\nfont_family = \"${HOME}/x\"\nfont_size = 14\nscrollback = -3\ncopy_on_select = false\n",
    );
    let doc = file::read(&file).unwrap();
    assert_eq!(carried(&doc), [("theme", text("nord")), ("font_size", Value::Integer(14)), ("copy_on_select", Value::Boolean(false))]);
    assert_eq!(
        unsupported(&doc),
        [
            ("agent_icons".to_string(), Why::WrongKind),
            ("animation_style".to_string(), Why::NotAWord),
            ("density".to_string(), Why::NotAWord),
            ("font_family".to_string(), Why::NotAName),
            ("glass_amount".to_string(), Why::WrongKind),
            ("not_a_setting".to_string(), Why::NotCarried),
            ("pane_glass".to_string(), Why::WrongKind),
            ("scrollback".to_string(), Why::OutOfRange),
            ("theme_dark".to_string(), Why::UnknownLook),
            ("theme_light".to_string(), Why::UnknownLook),
            ("ui_scale".to_string(), Why::OutOfRange),
        ]
    );
}

#[test]
fn a_shortcut_is_read_in_the_one_spelling_and_the_rest_is_left_behind() {
    let file = headed(
        "[keys]\nnext-tab = [\"primary-shift-]\", \"alt-pagedown\"]\nprevious-tab = \"primary-shift-[\"\nsplit-right = [\"cmd-d\"]\nfind = [\"primary-f\", \"primary-f\"]\n\
         copy = [\"primary-c\", \"primary-x\", \"primary-y\", \"primary-z\", \"primary-w\"]\nquit = [\"primary-q\"]\nsend-ctrl-u = [\"control-u\"]\nfind-next = [3]\ngo-back = []\n",
    );
    let doc = file::read(&file).unwrap();
    let keys: Vec<(&str, usize)> = doc.keys.iter().map(|entry| (entry.id, entry.chords.len())).collect();
    assert_eq!(keys, [("next-tab", 2), ("go-back", 0)]);
    assert_eq!(
        unsupported(&doc),
        [
            ("copy".to_string(), Why::OutOfRange),
            ("find".to_string(), Why::Said2x),
            ("find-next".to_string(), Why::WrongKind),
            ("previous-tab".to_string(), Why::WrongKind),
            ("quit".to_string(), Why::NotCarried),
            ("send-ctrl-u".to_string(), Why::NotCarried),
            ("split-right".to_string(), Why::NotOneKey),
        ]
    );
}

#[test]
fn what_a_later_cursio_adds_is_named_and_never_taken() {
    let file = headed("[appearance]\nsparkle = \"max\"\n[sidebar]\nwidth = 300\n[terminal]\ncursor_shape = \"bar\"\n[keys]\nnew-future-command = [\"primary-j\"]\n");
    let doc = file::read(&file).unwrap();
    assert_eq!(carried(&doc), [("cursor_shape", text("bar"))]);
    assert!(doc.keys.is_empty());
    assert_eq!(
        unsupported(&doc),
        [("new-future-command".to_string(), Why::NotCarried), ("sidebar".to_string(), Why::NotCarried), ("sparkle".to_string(), Why::NotCarried)]
    );
}

#[test]
fn a_name_in_a_file_is_made_safe_before_it_is_kept_to_be_shown() {
    let file = headed("[appearance]\n\"a\\u202eb\" = 1\n\"line\\nbreak\" = 2\n[\"top\\u0000level\"]\nx = 1\n");
    let doc = file::read(&file).unwrap();
    for one in &doc.unsupported {
        if let Place::Named(name) = &one.place {
            assert!(name.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.' | ' ' | '?' | '\u{2026}')), "{name:?}");
        }
    }
    assert_eq!(doc.unsupported.len(), 3);
}

#[test]
fn crlf_and_a_byte_order_mark_are_read_like_any_other() {
    let made = export_all(fixtures::MAC, Platform::Mac);
    let plain = file::read(&made.text).unwrap();
    let crlf = file::read(&made.text.replace('\n', "\r\n")).unwrap();
    let marked = file::read(&format!("\u{feff}{}", made.text)).unwrap();
    assert_eq!(plain, crlf);
    assert_eq!(plain, marked);
}

#[test]
fn what_a_file_points_at_is_never_opened_and_a_file_is_a_function_of_its_text() {
    let scratch = crate::testkit::scratch::fresh("settings-transfer-points");
    let canary = scratch.join("canary.txt");
    std::fs::write(&canary, "untouched").unwrap();
    let path = canary.to_string_lossy().replace('\\', "/");
    let before = std::fs::metadata(&canary).unwrap().modified().unwrap();
    let file = headed(&format!(
        "[appearance]\ntheme = \"{path}\"\ntheme_dark = \"file://{path}\"\n[terminal]\nfont_family = \"{path}\"\nfont_size = \"{path}\"\n[keys]\nnext-tab = [\"{path}\"]\n[include]\nfile = \"{path}\"\n"
    ));
    let doc = file::read(&file).unwrap();
    assert!(doc.values.is_empty() && doc.keys.is_empty(), "{doc:?}");
    assert_eq!(doc.unsupported.len(), 6);
    assert_eq!(std::fs::read_to_string(&canary).unwrap(), "untouched");
    assert_eq!(std::fs::metadata(&canary).unwrap().modified().unwrap(), before);
    assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 1, "nothing was made beside it");
}

/// The words a refusal says are for a person, who is told what is wrong with the file and what to do; none is the name of something inside.
#[test]
fn a_refusal_says_what_is_wrong_in_words() {
    for refusal in [Refusal::TooBig, Refusal::Unreadable { line: Some(7) }, Refusal::Unreadable { line: None }, Refusal::NotOurs, Refusal::Newer(2), Refusal::Heading, Refusal::Nested, Refusal::TooMany] {
        let words = refusal.words();
        assert!(words.len() > 20 && words.ends_with(|ch: char| ch != ':'), "{refusal:?}: {words}");
    }
    assert!(Refusal::Unreadable { line: Some(7) }.words().contains('7'));
}
