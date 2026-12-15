//! What a number that is not an option says: the count of the options is said with its noun and its verb, `there is 1 option` for a menu
//! of one and `there are 3 options` for the others, and the number that is one of them is taken as it is.

use super::*;

fn list(options: &[&str]) -> menu::Menu {
    menu::Menu { kind: menu::Kind::List, question: None, options: options.iter().map(|option| (*option).to_string()).collect(), cursor: None, more: false }
}

#[test]
fn a_number_that_is_not_an_option_says_how_many_options_there_are_in_the_number_of_them() {
    assert_eq!(choice_of("7", &list(&["only"])), Err("there is 1 option, and 7 is not one of them".to_string()));
    assert_eq!(choice_of("7", &list(&["a", "b", "c"])), Err("there are 3 options, and 7 is not one of them".to_string()));
    assert_eq!(choice_of("0", &list(&["a", "b"])), Err("there are 2 options, and 0 is not one of them".to_string()));
    assert_eq!(choice_of("1", &list(&["only"])), Ok(1));
}
