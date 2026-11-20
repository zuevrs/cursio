//! What Tab offers is typed into a shell, and is made of what a folder, a repository and a shell say: a name that a shell reads as more than a name, a list that is
//! long, a link that leads back, a shell that goes on talking. None of them may make the line that is typed say more than the name, or make the asking last for as long
//! as the input is long.

use super::*;

fn words_of(list: &[Candidate]) -> Vec<&str> {
    list.iter().map(|candidate| candidate.word.as_str()).collect()
}

#[test]
fn what_the_script_says_has_no_control_character_in_a_word_and_none_in_a_note() {
    let said = "ok\tfine\t\t-default-\t\n\
        bad\u{1b}[2Jname\tnote\t\t-default-\t\n\
        carriage\rreturn\tnote\t\t\t\n\
        noted\tmade\u{1b}[31mred\u{7}\t\t\t\n";
    let found = parse(said);
    assert_eq!(words_of(&found), ["ok", "noted"], "a name with an escape or a carriage return in it is not offered");
    assert_eq!(found[1].note, "made [31mred");
}
