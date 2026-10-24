//! What each side wrote at a place that clashes: the line of the place, the first lines of each side cut short, no more than a few places
//! for a file, and nothing in it that a card could not show.

use super::*;

#[test]
fn each_place_has_its_line_and_what_the_branch_wrote_and_what_the_base_wrote() {
    let text = b"keep\n<<<<<<< HEAD\nlet x = 1;\n=======\nlet x = 2;\n>>>>>>> main\nkeep\n<<<<<<< HEAD\nfn a() {}\nfn b() {}\nfn c() {}\n=======\nfn z() {}\n>>>>>>> main\n";
    let sides = read_sides(text);
    assert_eq!(sides.len(), 2);
    assert_eq!(sides[0], Sides { line: 2, branch: "let x = 1;".into(), base: "let x = 2;".into() });
    // Only the first lines of a side are carried.
    assert_eq!(sides[1], Sides { line: 8, branch: "fn a() {}\nfn b() {}".into(), base: "fn z() {}".into() });
}

#[test]
fn the_places_are_the_ones_that_are_counted_and_no_more_than_a_few_are_told() {
    let mut text = String::new();
    for ix in 0..(MOST_SIDES + 4) {
        text.push_str(&format!("<<<<<<< HEAD\nours {ix}\n=======\ntheirs {ix}\n>>>>>>> main\n"));
    }
    assert_eq!(count_hunks(text.as_bytes()), MOST_SIDES + 4, "the count is of every place");
    let sides = read_sides(text.as_bytes());
    assert_eq!(sides.len(), MOST_SIDES, "the places that are told are the first few");
    assert_eq!(sides[2].branch, "ours 2");
    assert_eq!(read_sides(b"nothing clashes here\n"), Vec::new());
    assert_eq!(read_sides(b""), Vec::new());
}

#[test]
fn a_place_that_is_cut_or_empty_on_a_side_is_told_with_what_there_is() {
    // One side deleted what the other changed: its side is empty.
    let one = read_sides(b"<<<<<<< HEAD\n=======\nthe base kept this\n>>>>>>> main\n");
    assert_eq!(one, vec![Sides { line: 1, branch: String::new(), base: "the base kept this".into() }]);
    // A file cut before the end of its last place.
    let cut = read_sides(b"<<<<<<< HEAD\nours\n=======\nthe");
    assert_eq!(cut, vec![Sides { line: 1, branch: "ours".into(), base: "the".into() }]);
    // Windows line ends, and the bare markers.
    let windows = read_sides(b"<<<<<<<\r\na\r\n=======\r\nb\r\n>>>>>>>\r\n");
    assert_eq!(windows, vec![Sides { line: 1, branch: "a".into(), base: "b".into() }]);
}

#[test]
fn a_long_line_is_cut_and_a_control_character_of_a_file_never_reaches_a_card() {
    let long = "x".repeat(SIDE_CHARS * 3);
    let text = format!("<<<<<<< HEAD\n{long}\n=======\nred \u{1b}[31mtext\u{7}\there\n>>>>>>> main\n");
    let sides = read_sides(text.as_bytes());
    assert_eq!(sides[0].branch.chars().count(), SIDE_CHARS);
    assert_eq!(sides[0].base, "red [31mtext here", "the escape and the bell are gone, the tab is a space");
    // Bytes that are not text are shown as what a reader would see, not dropped, and never panic.
    let bytes = read_sides(b"<<<<<<< HEAD\n\xff\xfe ok\n=======\n\x00\n>>>>>>> main\n");
    assert_eq!(bytes.len(), 1);
    assert!(bytes[0].branch.ends_with("ok"));
}

#[test]
fn the_sides_travel_through_the_command_line_and_an_older_answer_without_them_is_still_read() {
    let clash = Clash { path: "a.txt".into(), hunks: 1, by: None, sides: vec![Sides { line: 3, branch: "a".into(), base: "b".into() }] };
    let said = serde_json::to_value(&clash).unwrap();
    assert_eq!(said["sides"][0]["line"], 3);
    assert_eq!(serde_json::from_value::<Clash>(said).unwrap(), clash);
    // What the Cursio of another computer said before there were sides.
    let old: Clash = serde_json::from_str(r#"{"path":"a.txt","hunks":2}"#).unwrap();
    assert_eq!(old, Clash { path: "a.txt".into(), hunks: 2, by: None, sides: Vec::new() });
    // And a file with none says nothing of them.
    let bare = serde_json::to_value(Clash { path: "a.txt".into(), hunks: 1, by: None, sides: Vec::new() }).unwrap();
    assert!(bare.get("sides").is_none());
}
