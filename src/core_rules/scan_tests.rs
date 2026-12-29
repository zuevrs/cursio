//! The reading that `core_rules` does, on small texts: what it counts, and what it leaves alone.

use super::*;

const CORE_NAMES: &[&str] = &["config", "sessions"];
const WINDOW_NAMES: &[&str] = &["theme", "widgets", "mark"];

fn kinds(text: &str) -> Vec<(usize, Kind)> {
    findings_of("src/x.rs", text, CORE_NAMES, WINDOW_NAMES).into_iter().map(|finding| (finding.line, finding.kind)).collect()
}

#[test]
fn a_mask_blanks_comments_and_the_text_of_strings_and_keeps_every_line_where_it_was() {
    let text = "let a = 1; // crate::theme\n/* gpui\n /* nested */ still */ let b = \"crate::mark\";\nlet c = '\"'; let d: &'a str = r#\"gpui \"quoted\" \"#;\n";
    let (kept, plain) = mask(text);
    assert_eq!(kept.len(), text.len());
    assert_eq!(plain.len(), text.len());
    assert_eq!(kept.matches('\n').count(), text.matches('\n').count());
    assert_eq!(plain.matches('\n').count(), text.matches('\n').count());
    assert!(!kept.contains("crate::theme") && !plain.contains("crate::theme"), "a line comment is blanked in both");
    assert!(!kept.contains("gpui\n") && !kept.contains("nested"), "a block comment, a nested one too, is blanked in both");
    assert!(kept.contains("\"crate::mark\"") && !plain.contains("crate::mark"), "a string is kept in one and blanked in the other");
    assert!(kept.contains("gpui \"quoted\"") && !plain.contains("gpui"), "a raw string is kept in one and blanked in the other");
    assert!(plain.contains("let d: &'a str"), "a lifetime is not the start of a character, and the text after it is read");
    assert!(plain.contains("let c =") && plain.contains("let d"), "the character that is a quote does not open a string");
}

#[test]
fn a_path_to_a_module_of_the_window_is_found_and_a_path_to_one_of_the_engine_is_not() {
    let text = "use crate::config::Config;\nuse crate::theme::Appearance;\nfn f() { crate::sessions::list(); crate::widgets::moves(); }\n";
    assert_eq!(kinds(text), vec![(2, Kind::Window), (3, Kind::Window)]);
    // A group names each module once, however deep its items go.
    let grouped = "use crate::{config::Config, theme::{Appearance, Scheme}, sessions};\n";
    assert_eq!(kinds(grouped), vec![(1, Kind::Window)]);
    // A string, a comment and a longer word are no path.
    let none = "let a = \"crate::theme\"; // crate::mark\nlet b = my_crate::theme::X;\n";
    assert!(kinds(none).is_empty());
}

#[test]
fn a_name_that_main_holds_and_a_macro_of_the_root_are_kinds_of_their_own() {
    let text = "let a = crate::BUILD;\nlet b = crate::BUILD != other;\nconst T: &str = crate::cursio_hint_text!();\nmacro_rules! m { () => { $crate::cursio_hint_where_line!() } }\n";
    assert_eq!(kinds(text), vec![(1, Kind::Root), (2, Kind::Root), (3, Kind::Macro), (4, Kind::Macro)]);
}

#[test]
fn an_item_of_a_test_is_not_read_wherever_it_stands_and_the_program_after_it_is() {
    let text = "\
fn program() { crate::theme::one(); }
#[cfg(test)]
mod tests {
    use crate::mark::X;
    fn t() { crate::widgets::y(); }
}
impl Thing {
    #[cfg(all(test, feature = \"gui\"))]
    fn only_in_a_test() -> u8 { crate::theme::two() }
    fn kept() -> u8 { crate::theme::three() }
    fn schemes_dir() {
        #[cfg(all(test, feature = \"gui\"))]
        if let Some(dir) = crate::theme::custom::own_dir() {
            return dir;
        }
        crate::theme::four();
    }
}
#[cfg(test)]
use crate::mark::{A, B};
#[cfg(any(test, feature = \"gui\"))]
fn also_for_the_window() { crate::widgets::five(); }
#[cfg(not(test))]
fn for_the_program() { crate::widgets::six(); }
";
    let found = kinds(text);
    let windows: Vec<usize> = found.iter().filter(|(_, kind)| *kind == Kind::Window).map(|(line, _)| *line).collect();
    assert_eq!(windows, vec![1, 10, 16, 22, 24], "{found:?}");
    // The one gate that is read is the `any(test, ..)` one: it builds the item in the window's shape too.
    let gates: Vec<usize> = found.iter().filter(|(_, kind)| *kind == Kind::Gate).map(|(line, _)| *line).collect();
    assert_eq!(gates, vec![21]);
}

#[test]
fn a_test_predicate_is_one_that_only_the_tests_build_with() {
    for yes in ["test", "any(test, test_support)", "all(test, feature = \"gui\")", "all(windows, test)", "any(test, test)", " test "] {
        assert!(is_test_only(yes), "{yes}");
    }
    for no in ["not(test)", "any(test, feature = \"gui\")", "feature = \"gui\"", "windows", "all(unix, windows)", "any()", "all()", "all(not(test), unix)"] {
        assert!(!is_test_only(no), "{no}");
    }
}

#[test]
fn a_gate_is_a_feature_of_the_window_in_an_attribute_and_a_read_is_the_same_in_cfg_macro() {
    let text = "\
#[cfg(feature = \"gui\")]
fn a() {}
#[cfg(not(feature = \"offscreen\"))]
fn b() {}
#[cfg_attr(not(feature = \"gui\"), allow(unused_imports))]
use x::y;
#[cfg(feature = \"native-browser\")]
fn c() {}
fn d() -> bool { cfg!(test) || cfg!(feature = \"offscreen\") }
fn e() -> &'static str { \"feature = \\\"gui\\\"\" }
// #[cfg(feature = \"gui\")]
";
    assert_eq!(kinds(text), vec![(1, Kind::Gate), (3, Kind::Gate), (5, Kind::Gate), (9, Kind::GateRead)]);
}

#[test]
fn a_line_that_names_gpui_is_one_finding_however_many_times_it_says_it_and_a_longer_word_is_none() {
    let text = "use gpui_kit::{Bounds, Pixels};\nlet x = gpui::px(1.0) + gpui::px(2.0);\nlet gpuis = 1; // gpui\nlet s = \"gpui\";\nlet my_gpui_kit = 2;\n";
    assert_eq!(kinds(text), vec![(1, Kind::Gpui), (2, Kind::Gpui)]);
}

#[test]
fn the_number_of_the_build_and_the_place_of_the_package_are_found_where_the_code_asks_for_them() {
    let text = "let a = env!(\"CURSIO_BUILD\");\nlet b = option_env!(\"CURSIO_BUILD\").unwrap_or(\"dev\");\nlet c = env!(\"CARGO_MANIFEST_DIR\");\nlet d = env!(\"CARGO_PKG_VERSION\");\nlet e = \"CURSIO_BUILD\";\n";
    assert_eq!(kinds(text), vec![(1, Kind::Env), (2, Kind::Env), (3, Kind::Env)]);
}

#[test]
fn the_modules_that_a_file_declares_carry_their_attributes() {
    let text = "\
mod plain;
#[cfg(test)]
mod tests_only;
// words in between do not part an attribute from its module
#[cfg(feature = \"gui\")]
pub mod gated;
#[cfg(all(test, feature = \"gui\"))]
#[path = \"elsewhere/by_path.rs\"]
pub(crate) mod by_path;
mod inline { fn f() {} }
";
    let (kept, plain) = mask(text);
    let found = declarations(&kept, &plain);
    let summary: Vec<(&str, bool, Option<&str>)> = found.iter().map(|d| (d.name.as_str(), d.test_only, d.path.as_deref())).collect();
    assert_eq!(summary, vec![("plain", false, None), ("tests_only", true, None), ("gated", false, None), ("by_path", true, Some("elsewhere/by_path.rs"))]);
}

#[test]
fn the_files_of_a_module_are_the_ones_that_a_build_outside_the_tests_reads() {
    let root = crate::testkit::tree::root();
    let files = module_files(root, "sessions");
    assert!(files.contains(&"core/src/sessions.rs".to_string()), "{files:?}");
    assert!(files.iter().all(|file| !file.ends_with("fuzz.rs") && !is_test_file(file)), "a test's file is not read: {files:?}");
    assert!(files.len() > 5, "a module with folders has more than its first file: {files:?}");
}
