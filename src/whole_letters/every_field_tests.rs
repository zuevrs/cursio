//! Every text field of the app goes by whole letters (`whole_letters`). A field that is made with `Textarea::new` or `Input::new` has, in the same file, the call that takes the keys of a letter
//! of several chars (`whole_letters_of`, or `whole_letters_of_line` for a line), one for each field. A field made without it takes a family of emoji, a flag or a letter with its accents in
//! pieces, which five fields did until this test counted them: the message of a commit and the body of a pull request in the Changes view, the custom instructions and the words of the asks
//! in Settings, and a field of a form that a Terminal program draws.

use crate::inbound_doors_tests::code;

/// How many times `needle` stands in `line` where no letter of a longer name stands before it (`TextInput::new(` is none of `Input::new(`).
fn standing(line: &str, needle: &str) -> usize {
    line.match_indices(needle).filter(|(at, _)| !line[..*at].chars().next_back().is_some_and(|before| before.is_alphanumeric() || before == '_')).count()
}

#[test]
fn a_count_of_a_name_leaves_out_the_longer_names_that_end_in_it() {
    assert_eq!(standing("Textarea::new(&a)", "Textarea::new("), 1);
    assert_eq!(standing("TextareaState::new(window, cx)", "Textarea::new("), 0);
    assert_eq!(standing("gpui_kit::component::input::Input::new(&a)", "Input::new("), 1);
    assert_eq!(standing("TextInput::new(&a) + Input::new(&b)", "Input::new("), 1);
}

#[test]
fn every_text_field_of_the_app_takes_the_keys_of_a_whole_letter() {
    let mut owed = Vec::new();
    for (file, lines) in code() {
        let fields: usize = lines.iter().map(|line| standing(line, "Textarea::new(") + standing(line, "Input::new(")).sum();
        let carried: usize = lines.iter().map(|line| line.matches(".whole_letters_of(").count() + line.matches(".whole_letters_of_line(").count()).sum();
        if fields > carried {
            owed.push(format!("{file}: {fields} fields, {carried} of them go by whole letters"));
        }
    }
    assert!(owed.is_empty(), "a field that is made here takes `whole_letters_of` (a text area) or `whole_letters_of_line` (a line) on the element that holds it: {owed:#?}");
}
