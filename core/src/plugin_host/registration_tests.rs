//! The registrations of the list at the side and of the sections of the Board (`[[sidebar_lists]]`, `[[board_sections]]`): what a manifest must say for them, what refuses it, the words that a plugin
//! declares for each (kept by Cursio), the functions that answer them, and what a person's file chooses. Each is its own surface: a plugin that has one has not the other.

use super::needs;
use super::*;
use super::{board_sections, registration, sidebar_list};

const SINCE: &str = sidebar_list::SINCE;

fn luau(extra: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nkind = \"luau\"\nengines = {{ cursio = \"{SINCE}\" }}\n{extra}")
}

const LIST: &str = "capabilities = [\"sidebar.list\"]\n[[sidebar_lists]]\nid = \"waiting-first\"\ntitle = \"Waiting first\"\ndescription = \"Waits on top\"\napi = 1\n";
const SECTION: &str = "capabilities = [\"board.sections\"]\n[[board_sections]]\nid = \"waiting\"\ntitle = \"Waiting\"\napi = 1\n";

fn parsed(extra: &str) -> PluginManifest {
    parse_manifest(&luau(extra), "demo").unwrap_or_else(|why| panic!("{extra:?}: {why}"))
}

fn refused(raw: &str) -> String {
    parse_manifest(raw, "demo").expect_err(raw)
}

const BOTH: &str = "capabilities = [\"sidebar.list\", \"board.sections\"]\n[[sidebar_lists]]\nid = \"waiting-first\"\ntitle = \"Waiting first\"\napi = 1\n[[board_sections]]\nid = \"waiting\"\ntitle = \"Waiting\"\napi = 1\n";

#[test]
fn a_list_and_a_section_are_read_from_their_own_tables() {
    let manifest = parsed(BOTH);
    assert_eq!(manifest.sidebar_lists[0].id, "waiting-first");
    assert_eq!(manifest.sidebar_lists[0].title, "Waiting first");
    assert_eq!((manifest.board_sections[0].id.as_str(), manifest.board_sections[0].api), ("waiting", 1));
    assert!(manifest.unknown.is_empty(), "both tables are read, none is ignored: {:?}", manifest.unknown);
    assert_eq!(sidebar_list::offered(&manifest).len(), 1);
    assert_eq!(board_sections::offered(&manifest).len(), 1);
}

#[test]
fn a_plugin_with_one_surface_has_not_the_other() {
    let list = parsed(LIST);
    assert!(sidebar_list::declares(&list) && !board_sections::declares(&list));
    assert!(board_sections::offered(&list).is_empty() && sidebar_list::allows(&list, "waiting-first"));
    assert!(!board_sections::allows(&list, "waiting-first"), "a list is not a section");
    let section = parsed(SECTION);
    assert!(board_sections::allows(&section, "waiting") && !sidebar_list::allows(&section, "waiting"));
}

#[test]
fn only_the_ids_that_the_manifest_registers_are_allowed() {
    let list = parsed(LIST);
    assert!(sidebar_list::allows(&list, "waiting-first"));
    for other in ["", "waiting", "waiting_first", "Waiting-first", "waiting-first "] {
        assert!(!sidebar_list::allows(&list, other), "{other:?}");
    }
}

#[test]
fn the_function_that_answers_is_named_from_the_surface_and_the_id() {
    assert_eq!(sidebar_list::function_of("waiting-first"), "sidebar_waiting_first");
    assert_eq!(sidebar_list::function_of("a"), "sidebar_a");
    assert_eq!(board_sections::function_of("waiting"), "board_waiting");
    assert_eq!(board_sections::function_of("by-project-2"), "board_by_project_2");
}

#[test]
fn an_id_is_a_plain_word_and_an_underscore_is_not_one_because_two_ids_would_make_one_function() {
    for good in ["a", "0", "waiting-first", "a-b-c", &"x".repeat(40)] {
        assert!(registration::is_plain_id(good), "{good}");
    }
    for bad in ["", "-a", "A", "a_b", "a b", "a.b", "é", &"x".repeat(41)] {
        assert!(!registration::is_plain_id(bad), "{bad:?}");
    }
}

#[test]
fn the_two_words_are_kept_by_cursio_and_are_not_said_as_words_that_are_only_declared() {
    for word in ["sidebar.list", "board.sections"] {
        assert!(needs::is_enforced(word), "{word} is a word that Cursio keeps");
        assert!(needs::is_capability_word(word));
    }
    assert!(needs::declares_line(&parsed(LIST)).is_none(), "a word that is kept is not said to be unkept");
    let with_other = parsed(&LIST.replace("[\"sidebar.list\"]", "[\"sidebar.list\", \"panes.read\"]"));
    assert_eq!(needs::declares_line(&with_other).as_deref(), Some("Declares: panes.read"), "only the word that is not kept is said so");
}

#[test]
fn a_registration_without_the_word_the_luau_kind_or_the_cursio_that_reads_it_refuses_the_manifest() {
    let no_word = refused(&luau("[[sidebar_lists]]\nid = \"a\"\ntitle = \"A\"\napi = 1\n"));
    assert!(no_word.contains("needs `capabilities = [\"sidebar.list\"]`") && no_word.starts_with("line "), "{no_word}");
    let other_word = refused(&luau(&format!("capabilities = [\"board.sections\"]\n{}", LIST.replace("capabilities = [\"sidebar.list\"]\n", ""))));
    assert!(other_word.contains("sidebar.list"), "the word of the other surface does not do: {other_word}");

    let program = refused(&format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\", \"x.sh\"]\n{LIST}"));
    assert!(program.contains("is for a plugin of kind `luau`"), "{program}");

    let none = refused(&format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nkind = \"luau\"\nengines = {{ cursio = \"{}\" }}\n{LIST}", crate::plugin_proto::LUAU_SINCE));
    assert!(none.contains(&format!("needs `engines.cursio = \"{SINCE}\"` or newer")), "an engine that is older than the table: {none}");
    let silent = refused(&format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nkind = \"luau\"\n{LIST}"));
    assert!(silent.contains("or newer") || silent.contains("engines.cursio"), "{silent}");
}

#[test]
fn each_registration_is_a_plain_id_once_with_a_title_and_the_contract_of_this_cursio() {
    let list = |entry: &str| luau(&format!("capabilities = [\"sidebar.list\"]\n[[sidebar_lists]]\n{entry}"));
    let said = |entry: &str| refused(&list(entry));
    assert!(said("id = \"a_b\"\ntitle = \"T\"\napi = 1\n").contains("must match"), "an underscore");
    assert!(said("id = \"A\"\ntitle = \"T\"\napi = 1\n").contains("must match"));
    assert!(said("id = \"a\"\ntitle = \" \"\napi = 1\n").contains("has no `title`"));
    assert!(said("id = \"a\"\ntitle = \"T\"\n").contains("says no `api`"), "a list that names no contract cannot say which Cursio it was written for");
    assert!(said("id = \"a\"\ntitle = \"T\"\napi = 2\n").contains("written for api 2") && said("id = \"a\"\ntitle = \"T\"\napi = 2\n").contains("speaks api 1"));
    let twice = refused(&list("id = \"a\"\ntitle = \"T\"\napi = 1\n[[sidebar_lists]]\nid = \"a\"\ntitle = \"U\"\napi = 1\n"));
    assert!(twice.contains("duplicate list id `a`"), "{twice}");
    let mut many = String::new();
    for at in 0..=sidebar_list::MOST {
        many.push_str(&format!("[[sidebar_lists]]\nid = \"l{at}\"\ntitle = \"T\"\napi = 1\n"));
    }
    let many = refused(&luau(&format!("capabilities = [\"sidebar.list\"]\n{many}")));
    assert!(many.contains("at most 4 allowed"), "{many}");
}

#[test]
fn a_key_that_a_later_cursio_adds_to_an_entry_is_ignored_and_a_manifest_without_either_table_is_as_it_was() {
    let manifest = parsed(&LIST.replace("api = 1\n", "api = 1\nfuture = \"x\"\n"));
    assert_eq!(manifest.sidebar_lists.len(), 1, "an older entry is read by a later table's reader and the other way round");
    let plain = parsed("");
    assert!(plain.sidebar_lists.is_empty() && plain.board_sections.is_empty());
    assert_eq!((sidebar_list::line(&plain), board_sections::line(&plain)), (None, None));
}

#[test]
fn the_turn_on_says_what_a_plugin_may_give_and_nothing_where_it_gives_nothing() {
    assert_eq!(sidebar_list::line(&parsed(LIST)).as_deref(), Some("Thread list: Waiting first"));
    assert_eq!(board_sections::line(&parsed(SECTION)).as_deref(), Some("Board: Waiting"));
    assert_eq!(sidebar_list::line(&parsed(SECTION)), None);
}

#[test]
fn the_summary_that_the_window_reads_carries_the_registrations_of_a_plugin_that_declared_the_word() {
    let dir = crate::testkit::scratch::Scratch::new("registration-summary");
    dir.create();
    std::fs::write(dir.join("plugin.toml"), luau(LIST)).unwrap();
    std::fs::write(dir.join("init.luau"), "return 1").unwrap();
    let found = discover_one("demo", &dir);
    let mut engine = Engine::new(Budgets::default(), dir.join("data"), None, false);
    engine.sync(vec![found], &HashSet::new(), &ApprovalStore::default(), &BTreeMap::new(), Instant::now());
    let summary = engine.slots["demo"].summary();
    assert_eq!(summary.sidebar_lists.iter().map(|list| list.id.as_str()).collect::<Vec<_>>(), ["waiting-first"]);
    assert!(summary.board_sections.is_empty());
    assert!(summary.capabilities.contains(&"sidebar.list".to_string()));
}

fn config(text: &str) -> crate::config::Config {
    crate::config::Config::parse(text).expect("a config")
}

#[test]
fn the_file_chooses_a_list_by_the_plugin_that_has_it_and_only_by_a_plain_id() {
    assert!(sidebar_list::chosen(&config("")).is_empty(), "nothing chooses a list by itself");
    let file = config("[plugin.b]\nsidebar_list = \"later\"\n[plugin.a]\nsidebar_list = \"first\"\n[plugin.c]\nsidebar_list = \"\"\n[plugin.d]\nsidebar_list = 3\n[plugin.e]\nsidebar_list = \"A b\"\n");
    let chosen = sidebar_list::chosen(&file);
    assert_eq!(chosen.iter().map(|one| (one.plugin.as_str(), one.list.as_str())).collect::<Vec<_>>(), [("a", "first"), ("b", "later")], "in the order of the plugins' ids; an empty, a number and a bad id choose nothing");
}

#[test]
fn the_file_chooses_sections_of_the_board_once_each() {
    assert!(board_sections::chosen(&config("")).is_empty());
    let file = config("[plugin.a]\nboard_sections = [\"waiting\", \"waiting\", \"late\", \"Bad one\", 3]\n[plugin.b]\nboard_sections = \"waiting\"\n");
    let chosen = board_sections::chosen(&file);
    assert_eq!(chosen.iter().map(|one| (one.plugin.as_str(), one.section.as_str())).collect::<Vec<_>>(), [("a", "waiting"), ("a", "late")], "a text where a list goes is no choice");
}

#[test]
fn putting_the_list_aside_writes_an_empty_choice_and_leaves_the_sections_of_the_plugin_alone() {
    let scratch = crate::testkit::scratch::Scratch::new("put-aside");
    let path = scratch.create().join("config.toml");
    std::fs::write(&path, "[plugin.demo]\nsidebar_list = \"waiting-first\"\nboard_sections = [\"waiting\"]\n").unwrap();
    let change = crate::config_edit::Change::SetPluginSetting { id: "demo".into(), key: sidebar_list::CHOICE_KEY.into(), value: crate::config_edit::Setting::Text(String::new()) };
    crate::config_edit::save_in(&path, &[change]).expect("written");
    let file = config(&std::fs::read_to_string(&path).unwrap());
    assert!(sidebar_list::chosen(&file).is_empty(), "an empty text chooses nothing");
    assert_eq!(board_sections::chosen(&file).len(), 1, "the sections of the same plugin are as they were");
}
