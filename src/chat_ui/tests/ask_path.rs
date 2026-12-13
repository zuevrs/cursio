//! The card of a permission on a file that the agent worded as a phrase (`fix178`, b628): `Read File?` said nothing of which file, so the card has
//! ONE dim line under the question with the file, the line that the card already has for what an agent adds under it. Pure: the card is made from
//! the ask as the window gets it, no window and no agent.

use crate::chat::{self, Ask, AskKind, Detail};
use crate::chat_ui::ask_card::{Foot, spec_of};

fn ask(title: &str, details: Vec<Detail>, path: Option<&str>) -> Ask {
    Ask {
        id: 5,
        what: AskKind::Permission,
        title: title.into(),
        details,
        offers: vec!["Allow once".into(), "Reject".into()],
        shape: chat::Shape { ways: vec!["allow_once".into(), "reject_once".into()], path: path.map(str::to_string), ..chat::Shape::default() },
        answer: None,
    }
}

#[test]
fn a_permission_with_a_file_that_the_question_does_not_name_says_it_in_one_dim_line_under_the_question() {
    let spec = spec_of(&ask("Read File", vec![], Some("/work/app/src/main.rs")), "read", None, None);
    assert_eq!(spec.question, "Read File?");
    assert_eq!(spec.notes, ["/work/app/src/main.rs".to_string()], "the file, in the dim line of the head");
    assert!(matches!(spec.foot, Foot::Permit { .. }), "it is the same card with the same buttons");
    assert!(spec.code.is_empty(), "no block of lines is made for it");
}

#[test]
fn the_card_of_an_ask_with_no_file_to_add_is_what_it_was() {
    let spec = spec_of(&ask("Read src/main.rs", vec![], None), "read", None, None);
    assert_eq!(spec.question, "Read src/main.rs?");
    assert!(spec.notes.is_empty());
    let spec = spec_of(&ask("Edit src/main.rs", vec![Detail::File("src/main.rs".into()), Detail::Added("x".into())], None), "edit", None, None);
    assert!(spec.notes.is_empty(), "a change shows its file in its block");
    assert_eq!(spec.code.len(), 2);
}

#[test]
fn the_dim_line_is_clean_of_the_characters_that_turn_a_line_round_and_cut_at_a_whole_letter() {
    // A name that reads `notes.txt` from the left and is `txt.seton` where the right-to-left mark turns it.
    let spec = spec_of(&ask("Delete File", vec![], Some("/work/app/\u{202e}txt.seton")), "delete", None, None);
    assert_eq!(spec.notes, ["/work/app/txt.seton".to_string()], "what the card shows is what the shell would get");
    // A path longer than the line is cut where a letter ends, at both ends of the cut: a family of emoji is no half family. (Mended to the new fact: this pin said that the cut is at the END of
    // the path, which hid the file; the cut is now in the middle and the end stays, `a_path_longer_than_the_line_keeps_the_file_at_its_end`.)
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
    let long = format!("/work/{}", family.repeat(200));
    let spec = spec_of(&ask("Delete File", vec![], Some(&long)), "delete", None, None);
    let shown = spec.notes.first().expect("a line");
    assert!(shown.contains('\u{2026}'), "it says that it is cut: {shown:.40}");
    assert!(
        shown.strip_prefix("/work/").is_some_and(|rest| rest.split('\u{2026}').flat_map(|part| part.split(family)).all(str::is_empty)),
        "only whole families are left, at the start and at the end"
    );
}

#[test]
fn a_path_longer_than_the_line_keeps_the_file_at_its_end() {
    let long = format!("/work/{}src/deep/place/.env", "folder/".repeat(60));
    let spec = spec_of(&ask("Delete File", vec![], Some(&long)), "delete", None, None);
    let shown = spec.notes.first().expect("a line");
    assert!(shown.starts_with("/work/folder/") && shown.contains('\u{2026}'), "the start stays and the mark says where the middle went: {shown}");
    assert!(shown.ends_with("/src/deep/place/.env"), "the file that the call is on is not what is cut off: {shown}");
    assert!(shown.chars().count() <= 160, "it is still the one dim line: {}", shown.chars().count());
    // A path that the line holds is said whole.
    let fits = "/work/app/src/deep/place/.env";
    assert_eq!(spec_of(&ask("Delete File", vec![], Some(fits)), "delete", None, None).notes, [fits.to_string()]);
}

#[test]
fn a_path_on_the_ask_is_told_to_a_window_that_has_none_of_the_field_as_none() {
    // An ask from before the field existed parses, and a frame without a path says none.
    let old = r#"{"head":null,"ways":["allow_once"],"call":"c1"}"#;
    let shape: chat::Shape = serde_json::from_str(old).expect("a shape from before the field parses");
    assert_eq!(shape.path, None);
    // A shape with no path is no longer than it was on the wire.
    let told = serde_json::to_string(&chat::Shape { ways: vec!["allow_once".into()], ..chat::Shape::default() }).expect("a shape is told");
    assert!(!told.contains("path"), "{told}");
    let with = serde_json::to_string(&chat::Shape { path: Some("a.rs".into()), ..chat::Shape::default() }).expect("a shape is told");
    assert!(with.contains(r#""path":"a.rs""#), "{with}");
}
