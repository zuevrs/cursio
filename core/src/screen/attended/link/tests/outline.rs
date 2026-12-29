use super::super::outline::parse;
use serde_json::json;

const WINDOW: &str = "\
[1] AXWindow \"Notes\" enabled
  [2] AXToolbar enabled at 0,0 400x40
    [3] AXButton \"Save\" enabled at 10,8 60x24
    [4] AXButton \"Delete\" disabled at 80,8 60x24
  [5] AXTextField \"Name\" = \"Ada\" enabled focused at 10,60 200x24
  [6] AXSecureTextField \"Password\" enabled at 10,100 200x24
";

#[test]
fn the_outline_of_a_window_is_read_into_nested_elements_with_their_numbers() {
    let tree = parse(WINDOW, "Notes").expect("a tree");
    assert_eq!((tree["ref"].as_str(), tree["role"].as_str(), tree["name"].as_str()), (Some("1"), Some("AXWindow"), Some("Notes")));
    let toolbar = &tree["children"][0];
    assert_eq!(toolbar["ref"], "2");
    assert_eq!(toolbar["children"][0], json!({ "ref": "3", "role": "AXButton", "name": "Save", "enabled": true }));
    assert_eq!(toolbar["children"][1], json!({ "ref": "4", "role": "AXButton", "name": "Delete", "enabled": false }));
    assert_eq!(tree["children"][1], json!({ "ref": "5", "role": "AXTextField", "name": "Name", "value": "Ada", "enabled": true, "focused": true }));
}

#[test]
fn a_secure_field_says_so_and_a_place_is_never_carried() {
    let tree = parse(WINDOW, "Notes").expect("a tree");
    let password = &tree["children"][2];
    assert_eq!(password["role"], "AXSecureTextField");
    assert_eq!(password["secure"], true);
    let said = tree.to_string();
    for place in ["\"at\"", "rect", "10,8", "60x24"] {
        assert!(!said.contains(place), "{place}: {said}");
    }
}

#[test]
fn several_elements_at_the_top_are_the_children_of_a_window_that_has_the_title() {
    let tree = parse("[1] AXButton \"One\"\n[2] AXButton \"Two\"\n", "Pair").expect("a tree");
    assert_eq!(tree["role"], "window");
    assert_eq!(tree["name"], "Pair");
    assert!(tree.get("ref").is_none(), "the window that holds them is not an element of the Mac's");
    assert_eq!(tree["children"].as_array().map(Vec::len), Some(2));
    assert_eq!(tree["children"][1]["ref"], "2");
}

#[test]
fn an_outline_with_nothing_in_it_is_no_tree() {
    assert!(parse("no elements\n", "Empty").is_none());
    assert!(parse("", "Empty").is_none());
    assert!(parse("some words that are not an outline\n", "Empty").is_none());
}

#[test]
fn what_the_outline_left_out_is_counted() {
    let tree = parse("[1] AXWindow \"Big\"\n  [2] AXButton \"Only\"\n... (12 more elements left out)\n", "Big").expect("a tree");
    assert_eq!(tree["omitted"], 12);
    assert_eq!(tree["children"].as_array().map(Vec::len), Some(1));
}

#[test]
fn a_quote_inside_a_label_is_kept_and_a_label_that_never_closes_still_has_its_number() {
    let tree = parse("[1] AXWindow \"w\"\n  [2] AXButton \"Say \\\"hi\\\"\" enabled\n  [3] AXButton \"C:\\\" enabled\n", "w").expect("a tree");
    assert_eq!(tree["children"][0]["name"], "Say \"hi\"");
    assert_eq!(tree["children"][0]["enabled"], true);
    let broken = &tree["children"][1];
    assert_eq!(broken["ref"], "3");
    assert_eq!(broken["role"], "AXButton");
}

#[test]
fn a_value_that_has_a_quote_in_it_is_read_whole() {
    let tree = parse("[1] AXTextField \"Query\" = \"a \\\"b\\\" c\" enabled\n", "w").expect("a tree");
    assert_eq!(tree["value"], "a \"b\" c");
    assert_eq!(tree["enabled"], true);
}

#[test]
fn an_element_with_no_label_has_a_value_and_no_name() {
    let tree = parse("[1] AXTextField = \"typed\" enabled\n", "w").expect("a tree");
    assert_eq!(tree["value"], "typed");
    assert!(tree.get("name").is_none());
}

#[test]
fn a_level_is_never_more_than_one_below_the_element_before_it() {
    let tree = parse("[1] AXWindow\n      [2] AXGroup\n          [3] AXButton\n  [4] AXButton\n", "w").expect("a tree");
    assert_eq!(tree["children"][0]["ref"], "2");
    assert_eq!(tree["children"][0]["children"][0]["ref"], "3");
    assert_eq!(tree["children"][1]["ref"], "4");
}

#[test]
fn lines_that_are_not_elements_are_not_read_and_are_counted_as_left_out() {
    let tree = parse("[1] AXWindow\n  [x] AXButton\n  [2] \n  [3] AXButton \"Fine\"\n", "w").expect("a tree");
    assert_eq!(tree["children"].as_array().map(Vec::len), Some(1));
    assert_eq!(tree["children"][0]["ref"], "3");
    assert_eq!(tree["omitted"], 2);
}

#[test]
fn a_long_outline_is_cut_at_the_most_elements_there_are() {
    let text: String = (1..=500).map(|number| format!("[{number}] AXButton \"B{number}\" enabled\n")).collect();
    let tree = parse(&text, "Many").expect("a tree");
    assert_eq!(tree["children"].as_array().map(Vec::len), Some(crate::screen::tree::MOST_TREE_ELEMENTS));
    assert!(tree["omitted"].as_u64().is_some_and(|left| left > 0), "{}", tree["omitted"]);
}

#[test]
fn ambiguous_handles_do_not_survive_a_preview_or_poison_the_next_one() {
    let view = "[7] AXButton \"East\"";
    assert!(parse(&format!("{view}\n[7] AXButton \"West\""), "").is_none());
    for invalid in ["0", "+7", "07", "18446744073709551616"] {
        let tree = parse(&format!("{view}\n[{invalid}] AXGroup"), "").unwrap();
        assert_eq!(tree["ref"], "7");
        assert_eq!(tree["omitted"], 1);
    }
    assert_eq!(parse(&view, "").unwrap()["ref"], "7");
}
