//! The list of what a file may carry, held to the reader of `config.toml` and to the words of the window.

use super::allow::{self, Domain, FIELDS, Section, Why};
use crate::config::{self, Config, SCHEME_IDS};
use crate::config_edit;
use toml::Value;

/// Values that a domain takes: its ends, and a few between.
fn samples(domain: Domain) -> Vec<Value> {
    match domain {
        Domain::Words(words) => words.iter().map(|word| Value::String(word.to_string())).collect(),
        Domain::Look { with_auto } => SCHEME_IDS.iter().copied().chain(with_auto.then_some("auto")).map(|id| Value::String(id.to_string())).collect(),
        Domain::Whole(least, most, step) => {
            let mut at = vec![least, most];
            at.extend((least..=most).step_by(step as usize).take(40));
            at.into_iter().map(Value::Integer).collect()
        }
        Domain::Real(least, most) => vec![Value::Float(least), Value::Float(most), Value::Float((least + most) / 2.0), Value::Integer(least.ceil() as i64)],
        Domain::Bool => vec![Value::Boolean(true), Value::Boolean(false)],
        Domain::Family => ["Fira Code", "M+ 1m", "Noto Sans Mono CJK JP", "Iosevka Term SS04", "Source Code Pro"].map(|name| Value::String(name.to_string())).to_vec(),
    }
}

/// Every value that a setting of the list takes is read back by the reader of the file as it stands: none is left out as a value that is not what its key takes, and a setting that is
/// written the way its row writes it comes back as the same value. This is what ties the list to `config.rs`: a word that a setting stops taking, or a range that it narrows, fails here.
#[test]
fn every_value_a_setting_takes_is_read_back_by_the_reader() {
    for field in FIELDS {
        for value in samples(field.domain) {
            let taken = field.domain.accept(&value).unwrap_or_else(|why| panic!("{}: {value} should be taken: {why:?}", field.id));
            let text = config_edit::apply("", &field.changes(&taken)).unwrap_or_else(|said| panic!("{}: {value} could not be written: {said}", field.id));
            let (_, left_out) = Config::parse_keeping_the_good_keys(&text).unwrap_or_else(|error| panic!("{}: {text} does not read: {error}", field.id));
            assert!(left_out.is_empty(), "{}: the reader left out {value}: {left_out:?}", field.id);
        }
    }
}

/// The reader takes some values that the list does not (a word in capitals, an older name of a look): a file has one spelling, so what only the reader forgives is not carried.
#[test]
fn a_file_has_one_spelling_for_each_value() {
    let words = |field: &str, word: &str| allow::field_of(Section::Appearance, field).unwrap().domain.accept(&Value::String(word.to_string()));
    assert_eq!(words("theme", "nord").unwrap(), Value::String("nord".into()));
    assert_eq!(words("theme", "auto").unwrap(), Value::String("auto".into()));
    assert_eq!(words("theme", "Nord"), Err(Why::Said2x));
    assert_eq!(words("theme", "cursio-dark"), Err(Why::Said2x));
    assert_eq!(words("theme_light", "auto"), Err(Why::NotAWord), "the light slot is a named look, never the system's");
    assert_eq!(words("theme", "imported-from-somewhere"), Err(Why::OwnLook));
    assert_eq!(words("interface_style", "Glass"), Err(Why::NotAWord));
    assert_eq!(words("density", "dense"), Err(Why::NotAWord));
    assert_eq!(words("density", ""), Err(Why::NotAWord));
}

#[test]
fn the_reader_spellings_of_a_look_are_brought_to_the_window_words_on_the_way_out() {
    for (said, carried) in [("Nord", "nord"), (" nord ", "nord"), ("cursio-dark", "dark"), ("CURSIO-LIGHT", "light"), ("AUTO", "auto"), ("solarized-dark", "solarized-dark")] {
        assert_eq!(allow::own_look_word(&Value::String(said.into())), Value::String(carried.into()), "{said}");
    }
    // What is no named look is left as it is, so that the list refuses it by its name and not by a guess.
    assert_eq!(allow::own_look_word(&Value::String("mine".into())), Value::String("mine".into()));
    assert_eq!(allow::own_look_word(&Value::Integer(3)), Value::Integer(3));
    // The words that the window writes are the reader's own: a look that the file carries is one that `ThemeChoice` knows by that word.
    for id in SCHEME_IDS {
        assert_eq!(config::ThemeChoice::from_word(id).word(), id);
    }
}

#[test]
fn a_value_of_another_kind_or_range_is_not_taken() {
    let get = |section, id| allow::field_of(section, id).unwrap().domain;
    let (size, scale, amount, scrollback, copy) = (get(Section::Terminal, "font_size"), get(Section::Appearance, "ui_scale"), get(Section::Appearance, "glass_amount"), get(Section::Terminal, "scrollback"), get(Section::Terminal, "copy_on_select"));
    assert_eq!(size.accept(&Value::Float(5.9)), Err(Why::OutOfRange));
    assert_eq!(size.accept(&Value::Float(f64::NAN)), Err(Why::OutOfRange));
    assert_eq!(size.accept(&Value::Float(f64::INFINITY)), Err(Why::OutOfRange));
    assert_eq!(size.accept(&Value::String("13".into())), Err(Why::WrongKind));
    assert!(size.accept(&Value::Integer(14)).is_ok(), "a whole size is a number too");
    assert_eq!(scale.accept(&Value::Integer(87)), Err(Why::OutOfRange), "the interface takes steps of five");
    assert_eq!(scale.accept(&Value::Integer(145)), Err(Why::OutOfRange));
    assert_eq!(scale.accept(&Value::Integer(80)), Err(Why::OutOfRange));
    assert_eq!(scale.accept(&Value::Float(100.0)), Err(Why::WrongKind), "a whole number is written as one");
    assert_eq!(amount.accept(&Value::Integer(5)), Err(Why::OutOfRange));
    assert_eq!(amount.accept(&Value::Integer(-5)), Err(Why::OutOfRange));
    assert!(amount.accept(&Value::Integer(-4)).is_ok());
    assert_eq!(scrollback.accept(&Value::Integer(-1)), Err(Why::OutOfRange));
    assert_eq!(scrollback.accept(&Value::Integer(100_001)), Err(Why::OutOfRange), "the reader keeps at most a hundred thousand lines");
    assert_eq!(copy.accept(&Value::String("true".into())), Err(Why::WrongKind));
    assert_eq!(copy.accept(&Value::Integer(1)), Err(Why::WrongKind));
    assert_eq!(copy.accept(&Value::Array(vec![Value::Boolean(true)])), Err(Why::WrongKind));
    assert_eq!(copy.accept(&Value::Table(toml::Table::new())), Err(Why::WrongKind));
}

/// A font is carried by its family name and nothing that points at a file, a variable, another program or another place: the name is what the other computer looks up, and it never opens it.
#[test]
fn a_family_name_that_points_anywhere_is_not_a_name() {
    let family = Domain::Family;
    for good in ["Fira Code", "JetBrains Mono", "M+ 1m", "Noto Sans Mono CJK JP", "Iosevka Term SS04", "PT Mono", "Menlo", "Source Code Pro", "Roboto Mono", "SF Mono", "\u{0421}\u{043b}\u{043e}\u{0432}\u{043e}"] {
        assert!(family.accept(&Value::String(good.into())).is_ok(), "{good}");
    }
    let long = "x".repeat(65);
    for bad in [
        "", " ", " Fira Code", "Fira Code ", "Fira  Code", "/Library/Fonts/Menlo.ttc", "~/fonts/x.ttf", "C:\\Windows\\Fonts\\x.ttf", "..", "a..b", "${HOME}/x", "%APPDATA%", "$(whoami)", "file:///etc/passwd",
        "http://example.invalid/x", "Fira\tCode", "Fira\nCode", "Fira\u{7}Code", "\"Fira\"", "Fira;Code", "Fira,Code", "Fira|Code", "Fira`Code", "Fira<Code>", long.as_str(),
    ] {
        assert_eq!(family.accept(&Value::String(bad.into())), Err(Why::NotAName), "{bad:?}");
    }
}

#[test]
fn the_list_has_each_setting_once_and_each_key_once() {
    let mut ids: Vec<(Section, &str)> = FIELDS.iter().map(|field| (field.section, field.id)).collect();
    let mut keys: Vec<(&str, &str)> = FIELDS.iter().map(|field| (field.table, field.key)).collect();
    ids.sort_by_key(|(section, id)| (section.word(), *id));
    keys.sort();
    assert!(ids.windows(2).all(|pair| pair[0] != pair[1]), "a setting is in the list twice");
    assert!(keys.windows(2).all(|pair| pair[0] != pair[1]), "a key of `config.toml` is in the list twice");
    assert!(FIELDS.iter().all(|field| field.section != Section::Keys), "the shortcuts have their own list");
    assert!(FIELDS.iter().all(|field| field.id.chars().all(|ch| ch.is_ascii_lowercase() || ch == '_') && !field.title.is_empty()));
}

/// What the list is allowed to hold is held down: no setting of it names a place, a program, a person, a computer or a secret. A setting is added to it by a person who reads this.
#[test]
fn nothing_that_names_a_place_a_program_or_a_secret_is_in_the_list() {
    let keeps_out = [
        "path", "dir", "folder", "file", "root", "home", "command", "cmd", "shell", "program", "exec", "run", "script", "hook", "plugin", "token", "key_", "secret", "password", "login", "account",
        "user", "host", "url", "email", "name", "project", "agents", "computer", "server", "env", "proxy", "editor", "history", "permission", "allow", "deny", "approve",
    ];
    for field in FIELDS {
        let said = format!("{}.{}", field.table, field.key);
        for word in keeps_out {
            assert!(!said.contains(word), "{said} looks like something that stays on the computer ({word})");
        }
        // Only the kinds of value that cannot hold a program, a path or a table: a word of a list, a number, a switch, the name of a look or of a font.
        assert!(matches!(field.domain, Domain::Words(_) | Domain::Look { .. } | Domain::Whole(..) | Domain::Real(..) | Domain::Bool | Domain::Family));
    }
}

/// What the list calls a setting is what the Settings row calls it, so that the preview speaks the page's words and a person finds the row by the name in front of them. The four that are not
/// a row's own are named here: the two looks are the two lines of the row `Color schemes`, and the side and the edge of the tabs are the four places of the row `Tab position`.
#[test]
fn the_titles_are_the_titles_of_rows_of_settings_but_four() {
    let rows = crate::testkit::tree::read("src/settings_ui/rows.tsv");
    let titles: Vec<&str> = rows.lines().filter(|line| !line.starts_with('#')).filter_map(|line| line.split('\t').nth(2)).collect();
    let strangers: Vec<&str> = FIELDS.iter().map(|field| field.title).filter(|title| !titles.contains(title)).collect();
    assert_eq!(strangers, ["Light theme", "Dark theme", "Tab list side", "Tab strip edge"]);
}

#[test]
fn the_interface_style_is_written_as_its_row_writes_it() {
    let field = allow::field_of(Section::Appearance, "interface_style").unwrap();
    for (word, glass) in [("glass", true), ("classic", false)] {
        let text = config_edit::apply("", &field.changes(&Value::String(word.into()))).unwrap();
        let config = Config::parse(&text).unwrap();
        assert_eq!(config.interface_style.word(), word);
        assert_eq!(config.glass, glass, "the older switch is kept equal");
    }
}

#[test]
fn a_setting_is_read_from_its_own_table_and_the_older_glass_switch_says_the_style() {
    let settings: toml::Table = "glass = false\n[font]\nsize = 15\n[terminal]\nscrollback = 500\n".parse().unwrap();
    let get = |id: &str| FIELDS.iter().find(|field| field.id == id).unwrap().read(&settings);
    assert_eq!(get("font_size"), Some(Value::Integer(15)));
    assert_eq!(get("scrollback"), Some(Value::Integer(500)));
    assert_eq!(get("font_family"), None);
    assert_eq!(get("interface_style"), Some(Value::String("classic".into())), "a file with only `glass` says the style by it");
    let both: toml::Table = "interface_style = \"glass\"\nglass = false\n".parse().unwrap();
    assert_eq!(FIELDS.iter().find(|field| field.id == "interface_style").unwrap().read(&both), Some(Value::String("glass".into())), "the style's own word wins");
    // A table that is not a table has nothing in it.
    let odd: toml::Table = "font = 3\n".parse().unwrap();
    assert_eq!(FIELDS.iter().find(|field| field.id == "font_size").unwrap().read(&odd), None);
}

#[test]
fn a_name_from_a_file_is_made_safe_to_show() {
    assert_eq!(allow::tidy("next-tab"), "next-tab");
    assert_eq!(allow::tidy("a\u{202e}b\nc\"d"), "a?b?c?d");
    let long = "w".repeat(100);
    let said = allow::tidy(&long);
    assert!(said.chars().count() <= 41 && said.ends_with('\u{2026}'));
}
