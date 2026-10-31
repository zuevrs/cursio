//! The switches of the lenses over a command block's output, `[terminal] lens_json`, `lens_stacktrace` and `lens_long`: all on for a file that says
//! nothing (the doors that blocks have always had), each read as it is written, a value of the wrong type costing only its key, and the lines of the
//! template being valid when they are turned on.

use super::*;
use crate::atomic_file::kit;

#[test]
fn a_file_that_says_nothing_has_every_door_as_it_always_was() {
    for text in ["", "[terminal]\nscrollback = 500\n", TEMPLATE] {
        let terminal = Config::parse(text).unwrap().terminal;
        assert_eq!(LensDoors::of(&terminal), LensDoors { json: true, stacktrace: true, long: true }, "{text:?}");
    }
    assert_eq!(LensDoors::default(), LensDoors::of(&Config::default().terminal));
}

#[test]
fn each_key_turns_its_own_door_and_no_other() {
    let doors = |text: &str| LensDoors::of(&Config::parse(text).unwrap().terminal);
    assert_eq!(doors("[terminal]\nlens_json = false\n"), LensDoors { json: false, stacktrace: true, long: true });
    assert_eq!(doors("[terminal]\nlens_stacktrace = false\n"), LensDoors { json: true, stacktrace: false, long: true });
    assert_eq!(doors("[terminal]\nlens_long = false\n"), LensDoors { json: true, stacktrace: true, long: false });
    assert_eq!(doors("[terminal]\nlens_json = false\nlens_stacktrace = false\nlens_long = false\n"), LensDoors { json: false, stacktrace: false, long: false });
    assert_eq!(doors("[terminal]\nlens_json = true\nlens_long = true\n"), LensDoors::default());
}

#[test]
fn a_value_of_the_wrong_type_costs_that_key_and_not_the_rest_of_the_file() {
    for key in ["lens_json", "lens_stacktrace", "lens_long"] {
        for wrong in ["\"off\"", "0", "[true]"] {
            let dir = kit::folder("lens-doors-wrong");
            let path = dir.join("config.toml");
            std::fs::write(&path, format!("[terminal]\n{key} = {wrong}\ncopy_on_select = true\n")).unwrap();
            let (config, problem) = Config::load_from(&path);
            let _ = std::fs::remove_dir_all(&dir);
            assert_eq!(LensDoors::of(&config.terminal), LensDoors::default(), "{key} = {wrong}: the key has its default");
            assert!(config.terminal.copy_on_select, "{key} = {wrong}: the key beside it is used");
            assert!(problem.is_some_and(|line| line.contains(&format!("terminal.{key}"))), "{key} = {wrong}: the mistake is told");
        }
    }
}

#[test]
fn the_lines_of_the_template_are_valid_when_they_are_turned_on() {
    for key in ["lens_json", "lens_stacktrace", "lens_long"] {
        let line = TEMPLATE.lines().find(|line| line.starts_with(&format!("# {key} = "))).unwrap_or_else(|| panic!("{key} is in the template"));
        let config = Config::parse(&format!("[terminal]\n{}\n", &line[2..])).unwrap();
        assert_eq!(LensDoors::of(&config.terminal), LensDoors::default(), "{line}");
    }
}
