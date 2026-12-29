//! The reading that `test_edges` does, on small texts: what it counts of a test, and what it leaves alone.

use super::test_edges::*;
use super::*;

const CORE_NAMES: &[&str] = &["config", "sessions", "wire"];
const WINDOW_NAMES: &[&str] = &["theme", "widgets", "mark"];
const TEST_MODULES: &[&str] = &["words_test"];

fn kinds(text: &str, whole_test: bool, depth: usize) -> Vec<(usize, Kind)> {
    test_findings_of("src/x.rs", text, whole_test, depth, CORE_NAMES, WINDOW_NAMES, TEST_MODULES).into_iter().map(|finding| (finding.line, finding.kind)).collect()
}

fn words(path: &[&str]) -> Vec<String> {
    path.iter().map(|word| word.to_string()).collect()
}

#[test]
fn a_group_is_as_many_paths_as_it_has_leaves_and_a_rename_and_a_glob_are_read() {
    let text = "use crate::{config::{A, b::C as D}, theme::*, sessions};\nlet x = crate::mark::f::<u8>();\nlet y = my_crate::theme::Z;\n";
    let found: Vec<Vec<String>> = root_paths(text).into_iter().map(|(_, path, _)| path).collect();
    assert_eq!(found, vec![words(&["config", "A"]), words(&["config", "b", "C"]), words(&["theme", "*"]), words(&["sessions"]), words(&["mark", "f"])]);
    // A macro is told from a path by the bang that follows it, and `!=` is no bang.
    let macros = "let a = crate::hint_text!();\nlet b = crate::BUILD != other;\n";
    let found: Vec<(Vec<String>, bool)> = root_paths(macros).into_iter().map(|(_, path, is_macro)| (path, is_macro)).collect();
    assert_eq!(found, vec![(words(&["hint_text"]), true), (words(&["BUILD"]), false)]);
}

#[test]
fn a_super_path_comes_to_the_root_when_it_has_as_many_supers_as_the_place_is_deep() {
    let text = "use super::super::theme::A;\nuse super::super::super::mark::B;\nuse self::super::super::widgets::C;\nmod inner {\n    use super::super::super::theme::D;\n    use super::super::super::super::mark::E;\n}\n";
    // A file two modules deep (`a::tests`): two supers come to the root outside a block, and three inside one.
    let found: Vec<(usize, String)> = super_roots(text, text, 2).into_iter().map(|(at, name)| (text[..at].matches('\n').count() + 1, name)).collect();
    assert_eq!(found, vec![(1, "theme".to_string()), (5, "theme".to_string())]);
    // One `super` is the parent and no more, unless the file is a module of the root itself.
    assert!(super_roots("use super::theme::A;\n", "use super::theme::A;\n", 2).is_empty());
    assert_eq!(super_roots("use super::theme::A;\n", "use super::theme::A;\n", 1).len(), 1);
}

#[test]
fn only_the_items_that_a_test_builds_are_kept_and_every_line_stays_where_it_was() {
    let text = "fn program() { crate::theme::one(); }\n#[cfg(test)]\nmod tests {\n    fn t() { crate::widgets::two(); }\n}\nfn after() { crate::mark::three(); }\n#[cfg(all(test, feature = \"gui\"))]\nfn gated() { crate::mark::four(); }\n";
    let (kept, plain) = mask(text);
    let (kept_tests, plain_tests) = only_test_items(&kept, &plain);
    assert_eq!(plain_tests.len(), text.len());
    assert_eq!(kept_tests.len(), text.len());
    assert_eq!(plain_tests.matches('\n').count(), text.matches('\n').count());
    assert!(plain_tests.contains("crate::widgets::two") && plain_tests.contains("crate::mark::four"), "{plain_tests}");
    assert!(!plain_tests.contains("crate::theme::one") && !plain_tests.contains("crate::mark::three"), "the program is not read: {plain_tests}");
    // And the two halves are the text.
    let (_, program) = without_test_items(&kept, &plain);
    assert!(program.contains("crate::theme::one") && program.contains("crate::mark::three") && !program.contains("two"), "{program}");
}

#[test]
fn a_test_of_the_engine_names_a_module_of_the_window_a_module_of_tests_or_an_item_of_the_root_and_nothing_else() {
    let text = "use crate::config::Config;\nuse crate::theme::Appearance;\nuse crate::words_test::is_test_file;\nlet a = crate::BUILD;\nlet b = crate::testkit::tree::root();\nlet c = crate::hint_text!();\nlet d = crate::mark::auto_logo(\"x\");\nlet e = crate::theme::x() + crate::theme::y();\n";
    assert_eq!(kinds(text, true, 1), vec![(2, Kind::Window), (3, Kind::RootTest), (4, Kind::Root), (7, Kind::Window), (8, Kind::Window)]);
    // A line that names a module twice is one place, a string and a comment are no path.
    let once = "let a = crate::theme::x() + crate::theme::y(); // crate::mark::z\nlet s = \"crate::widgets\";\n";
    assert_eq!(kinds(once, true, 1), vec![(1, Kind::Window)]);
}

#[test]
fn only_the_test_items_of_a_file_are_read_when_the_file_is_not_a_test_by_itself() {
    let text = "fn program() { crate::theme::one(); }\n#[cfg(test)]\nmod tests {\n    use super::super::mark::A;\n    fn t() { crate::widgets::two(); }\n}\n";
    // The file is `a::b`: inside the block `tests` a path that comes to the root has three supers.
    assert_eq!(kinds(text, false, 2), vec![(5, Kind::Window)]);
    assert_eq!(kinds(text.replace("super::super::mark", "super::super::super::mark").as_str(), false, 2), vec![(4, Kind::Window), (5, Kind::Window)]);
    // A file that is a test by itself is read whole.
    assert_eq!(kinds(text, true, 2), vec![(1, Kind::Window), (5, Kind::Window)]);
    // A test item inside a block that the program builds stands one level down, though the head of the block is no test's.
    let inside = "#[cfg(any(windows, test))]\npub(crate) mod loopback {\n    #[cfg(test)]\n    use super::ListenerExt;\n}\n";
    assert!(kinds(inside, false, 1).is_empty());
}

#[test]
fn an_item_at_the_top_of_a_module_says_what_it_is_and_what_it_is_called() {
    let one = |text: &str| names_of_item(text);
    assert_eq!(one("pub fn pane_info_for_test() {}"), ("fn".to_string(), words(&["pane_info_for_test"])));
    assert_eq!(one("pub(crate) const fn limit() -> u8 { 1 }"), ("fn".to_string(), words(&["limit"])));
    assert_eq!(one("const SIZE: usize = 4;"), ("const".to_string(), words(&["SIZE"])));
    assert_eq!(one("pub(super) static mut COUNT: u8 = 0;"), ("static".to_string(), words(&["COUNT"])));
    assert_eq!(one("pub mod fixtures { pub fn x() {} }"), ("mod".to_string(), words(&["fixtures"])));
    assert_eq!(one("mod tests;"), ("mod".to_string(), words(&["tests"])));
    assert_eq!(one("pub unsafe extern fn hook() {}"), ("fn".to_string(), words(&["hook"])));
    assert_eq!(one("macro_rules! sample { () => {} }"), ("macro_rules".to_string(), words(&["sample"])));
    assert_eq!(one("pub use ended::{ended_details_in, state_buttons_of as buttons};"), ("use".to_string(), words(&["ended_details_in", "buttons"])));
    assert_eq!(one("pub use inner::*;"), ("use".to_string(), Vec::new()));
    assert_eq!(one("impl Thing { fn a() {} }"), (String::new(), Vec::new()));
}

fn placed(module: &[&str], whole_test: bool) -> Placed {
    Placed { path: format!("src/{}.rs", module.join("/")), module: words(module), whole_test }
}

#[test]
fn what_only_a_test_builds_is_the_modules_a_test_declares_and_the_items_at_the_top_of_a_file() {
    let mut only = OnlyTests::default();
    let wire = "pub fn built() {}\n#[cfg(test)]\npub fn pane_info_for_test() {}\n#[cfg(test)]\npub mod fixtures {\n    pub fn inside() {}\n}\n#[cfg(test)]\nmod tests;\n#[cfg(test)]\npub use other::{shared, more as renamed};\nfn holder() {\n    #[cfg(test)]\n    fn nested_in_a_function() {}\n}\n";
    only_tests_in(&placed(&["wire"], false), wire, &mut only);
    only_tests_in(&placed(&["wire", "tests"], true), "fn helper() {}\n", &mut only);
    assert_eq!(only.items.get(&words(&["wire"])).map(|names| names.iter().cloned().collect::<Vec<_>>()), Some(words(&["pane_info_for_test", "renamed", "shared"])));
    assert!(only.modules.contains(&words(&["wire", "fixtures"])) && only.modules.contains(&words(&["wire", "tests"])), "{only:?}");
    // The longest start that is only a test's: a module, or an item of a module, whatever follows it.
    assert_eq!(test_only_start(&words(&["wire", "fixtures", "sample", "deep"]), &only), Some(words(&["wire", "fixtures"])));
    assert_eq!(test_only_start(&words(&["wire", "pane_info_for_test"]), &only), Some(words(&["wire", "pane_info_for_test"])));
    assert_eq!(test_only_start(&words(&["wire", "built"]), &only), None);
    assert_eq!(test_only_start(&words(&["sessions", "pane_info_for_test"]), &only), None);
}

#[test]
fn a_test_that_is_not_the_engines_is_found_where_it_names_what_only_a_test_builds_in_the_engine() {
    let mut only = OnlyTests::default();
    only_tests_in(&placed(&["wire"], false), "#[cfg(test)]\npub fn pane_info_for_test() {}\n#[cfg(test)]\npub mod fixtures {}\npub fn built() {}\n", &mut only);
    let text = "use crate::wire::{built, pane_info_for_test};\nlet a = crate::wire::fixtures::sample();\nlet b = crate::wire::built();\nlet c = crate::theme::pane_info_for_test();\nlet d = crate::testkit::wire::pane_info_for_test();\n";
    let found: Vec<(usize, String)> = item_findings_of("src/w.rs", text, true, CORE_NAMES, &only, &BTreeMap::new()).into_iter().map(|finding| (finding.line, finding.item)).collect();
    assert_eq!(found, vec![(1, "wire::pane_info_for_test".to_string()), (2, "wire::fixtures".to_string())]);
}

#[test]
fn the_files_of_a_module_are_its_tests_too_and_each_knows_whether_it_is_a_test_and_where_it_stands() {
    let root = crate::testkit::tree::root();
    let files = placed_files(root, "acp", None, false);
    let tests = files.iter().find(|file| file.path == "core/src/acp/tests/mod.rs").map(|file| (file.module.clone(), file.whole_test));
    assert_eq!(tests, Some((words(&["acp", "tests"]), true)), "{:?}", files.iter().map(|file| &file.path).collect::<Vec<_>>());
    let program = files.iter().find(|file| file.path == "core/src/acp/engine.rs").map(|file| (file.module.clone(), file.whole_test));
    assert_eq!(program, Some((words(&["acp", "engine"]), false)));
    assert!(files.len() > 40, "a module with folders has many files: {}", files.len());
}

#[test]
fn the_use_lines_of_a_file_give_names_to_paths_from_the_root_and_a_glob_takes_the_names_of_a_module() {
    let text = "use crate::vendors::claude;\nuse crate::{wire::{self, tests as wt}, config::Setting as Set};\nuse super::*;\nuse super::theme;\nuse std::fmt;\nuse crate::sessions::*;\n";
    let uses = use_names_of(text, &words(&["workspace", "card"]));
    let named: Vec<(&str, String)> = uses.named.iter().map(|(name, path)| (name.as_str(), path.join("::"))).collect();
    assert_eq!(named, vec![("Set", "config::Setting".to_string()), ("claude", "vendors::claude".to_string()), ("wire", "wire".to_string()), ("wt", "wire::tests".to_string())]);
    assert_eq!(uses.globs, vec![words(&["workspace"]), words(&["sessions"])]);
    assert_eq!(uses.above, vec![("theme".to_string(), words(&["workspace"]))]);
}

#[test]
fn a_file_says_the_names_of_the_modules_above_it_that_it_takes_by_a_glob_or_by_name_and_a_name_of_its_own_wins() {
    let mut uses = BTreeMap::new();
    uses.insert(words(&["workspace"]), use_names_of("use crate::wire;\nuse crate::config::Setting;\n", &words(&["workspace"])));
    uses.insert(words(&["workspace", "tab_tests"]), use_names_of("use super::*;\nuse crate::sessions as wire;\n", &words(&["workspace", "tab_tests"])));
    uses.insert(words(&["workspace", "other_tests"]), use_names_of("use super::Setting;\n", &words(&["workspace", "other_tests"])));
    let paths = |module: &[&str]| -> Vec<(String, String)> { names_visible(&words(module), &uses, 0).into_iter().map(|(name, path)| (name, path.join("::"))).collect() };
    assert_eq!(paths(&["workspace", "tab_tests"]), vec![("Setting".to_string(), "config::Setting".to_string()), ("wire".to_string(), "sessions".to_string())]);
    assert_eq!(paths(&["workspace", "other_tests"]), vec![("Setting".to_string(), "config::Setting".to_string())]);
}

#[test]
fn a_test_that_is_not_the_engines_is_found_where_a_name_from_a_use_reaches_what_only_a_test_builds_in_the_engine() {
    let mut only = OnlyTests::default();
    only_tests_in(&placed(&["wire"], false), "#[cfg(test)]\npub fn pane_info_for_test() {}\n#[cfg(test)]\npub mod fixtures {}\npub fn built() {}\n", &mut only);
    let mut names = BTreeMap::new();
    names.insert("wire".to_string(), words(&["wire"]));
    names.insert("w".to_string(), words(&["wire"]));
    names.insert("theme".to_string(), words(&["theme"]));
    let text = "let a = wire::pane_info_for_test();\nlet b = w::fixtures::sample();\nlet c = wire::built();\nlet d = theme::pane_info_for_test();\nlet e = x.wire::pane_info_for_test();\nlet f = other::wire::pane_info_for_test();\nlet g = wire;\n";
    let found: Vec<(usize, String)> = item_findings_of("src/w.rs", text, true, CORE_NAMES, &only, &names).into_iter().map(|finding| (finding.line, finding.item)).collect();
    assert_eq!(found, vec![(1, "wire::pane_info_for_test".to_string()), (2, "wire::fixtures".to_string())]);
}
