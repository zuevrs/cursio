//! Three places make a file or a task name from words: the name of a task (`worktree::name_from_prompt`), the name that an exported Thread is offered under (`thread_file::file_name`) and the file that a
//! plan is offered to be saved as (`default_path`). A letter written whole (the keyboard's `й`) and the same letter written as a letter and its mark (a name pasted from a zip or an older disk) are
//! one letter to each: they make one name, and the mark is not taken for the end of a word and turned into a dash. A new maker of a name from words is put in the first test, with the same pairs.

use super::*;

/// The same words written whole and with each accented letter in two parts, and the file name that a plan makes of them.
const PAIRS: [(&str, &str, &str); 4] = [
    ("\u{439}\u{43e}\u{433}\u{430} \u{43f}\u{43e}\u{440}\u{442}", "\u{438}\u{306}\u{43e}\u{433}\u{430} \u{43f}\u{43e}\u{440}\u{442}", "\u{439}\u{43e}\u{433}\u{430}-\u{43f}\u{43e}\u{440}\u{442}"),
    ("\u{451}\u{436}\u{438}\u{43a}", "\u{435}\u{308}\u{436}\u{438}\u{43a}", "\u{451}\u{436}\u{438}\u{43a}"),
    ("Fix the Caf\u{e9}", "Fix the Cafe\u{301}", "fix-the-caf\u{e9}"),
    ("\u{d55c}\u{ae00} \u{c774}\u{b984}", "\u{1112}\u{1161}\u{11ab}\u{1100}\u{1173}\u{11af} \u{110b}\u{1175}\u{1105}\u{1173}\u{11b7}", "\u{d55c}\u{ae00}-\u{c774}\u{b984}"),
];

#[test]
fn every_maker_of_a_name_from_words_takes_the_two_spellings_of_a_letter_for_one() {
    for (whole, parts, _) in PAIRS {
        assert_ne!(whole, parts, "the pair is two spellings");
        assert_eq!(crate::worktree::name_from_prompt(parts), crate::worktree::name_from_prompt(whole), "the name of a task: {parts:?}");
        assert_eq!(crate::chat::thread_file::file_name(parts), crate::chat::thread_file::file_name(whole), "the file of an exported Thread: {parts:?}");
        assert_eq!(crate::chat::thread_file::markdown_name(parts), crate::chat::thread_file::markdown_name(whole), "the markdown of an exported Thread: {parts:?}");
        assert_eq!(default_path(&format!("# {parts}\n\nsteps")), default_path(&format!("# {whole}\n\nsteps")), "the file of a saved plan: {parts:?}");
    }
}

#[test]
fn the_name_of_a_plan_is_the_letters_of_its_title_in_one_form() {
    for (whole, parts, name) in PAIRS {
        assert_eq!(slug(whole), name);
        assert_eq!(slug(parts), name, "{parts:?}");
        assert_eq!(default_path(&format!("# {parts}\n\nsteps")), format!("{DIR}/{name}.md"));
    }
}
