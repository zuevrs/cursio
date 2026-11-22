//! The word that is typed against the names that Tab offers.
//!
//! A name is offered the way it is quoted for the shell (`file\(1\).txt`), and a word that is typed with a mark bare in it (`file(1`) is still the beginning of that name: the typed word is put the way a name is
//! quoted (`escape_shell_word`, the one function of both) before it is matched, so the list does not empty at the first `(` that is typed (b3124).

use super::*;

/// The names as they are offered for a word: quoted as `complete_paths` quotes the name of a file.
fn offered(names: &[&str]) -> Vec<Candidate> {
    arrange(names.iter().map(|name| Candidate::new(&escape_shell_word(name), "")).collect())
}

/// The words that are left of a list, as the person is shown them.
fn left(choices: &Choices) -> Vec<String> {
    choices.shown().iter().map(|candidate| candidate.word.clone()).collect()
}

/// The list that was made for the word `typed`, then `more` typed after it, as the keys of the person go on: whether the list is still for the line, and the words that are left of it.
fn after_typing(names: &[&str], typed: &str, more: &str) -> (bool, Vec<String>) {
    let mut choices = Choices::new(offered(names), typed);
    let open = choices.type_text(more);
    (open, left(&choices))
}

#[test]
fn a_word_typed_with_a_paren_bare_in_it_still_has_the_names_that_quote_it() {
    let names = ["file(1).txt", "file(2).txt", "other.txt"];
    let (open, rest) = after_typing(&names, "file", "(1");
    assert!(open, "the list is still for the line");
    assert_eq!(rest, [escape_shell_word("file(1).txt")]);
    let (open, rest) = after_typing(&names, "file", "(");
    assert!(open);
    assert_eq!(rest, [escape_shell_word("file(1).txt"), escape_shell_word("file(2).txt")]);
    let (open, rest) = after_typing(&names, "file", "(3");
    assert!(!open && rest.is_empty(), "a word that no name begins with is on no list: {rest:?}");
}

#[test]
fn a_word_typed_with_a_bracket_bare_in_it_still_has_the_names_that_quote_it() {
    // The names are quoted as `escape_shell_word` quotes them, whatever it quotes (a bracket is among its marks or it is not), and the typed word is put the same way: so the two meet either way.
    let names = ["file[1].txt", "file[2].txt", "other.txt"];
    let (open, rest) = after_typing(&names, "file", "[1");
    assert!(open);
    assert_eq!(rest, [escape_shell_word("file[1].txt")]);
    let (open, rest) = after_typing(&names, "file", "[");
    assert!(open);
    assert_eq!(rest, [escape_shell_word("file[1].txt"), escape_shell_word("file[2].txt")]);
}

#[test]
fn a_space_that_the_person_quotes_with_a_backslash_goes_on_with_the_word_and_the_names_that_have_it() {
    let names = ["my file.txt", "my folder/", "myfile.txt"];
    let (open, rest) = after_typing(&names, "my", "\\");
    assert!(open);
    assert_eq!(rest, ["my\\ file.txt", "my\\ folder/"], "a backslash that ends the word is the first half of a quoted mark: only the names that have one there are left");
    // The space after it is the other half: it does not end the word.
    let mut choices = Choices::new(offered(&names), "my");
    assert!(choices.type_text("\\"));
    assert!(choices.type_text(" "), "a space that is quoted does not end the word");
    assert!(choices.type_text("fi"));
    assert_eq!(left(&choices), ["my\\ file.txt"]);
    // A space with no backslash before it ends the word, as ever.
    let mut bare = Choices::new(offered(&names), "my");
    assert!(!bare.type_text(" "));
    // The word as the person typed it in whole.
    assert_eq!(after_typing(&names, "my\\ f", "i").1, ["my\\ file.txt"]);
}

#[test]
fn a_word_typed_with_a_quote_bare_in_it_still_has_the_names_that_quote_it() {
    let names = ["it's.txt", "it\"s.txt", "its.txt"];
    let (open, rest) = after_typing(&names, "it", "'s");
    assert!(open);
    assert_eq!(rest, [escape_shell_word("it's.txt")]);
    let (open, rest) = after_typing(&names, "it", "\"s");
    assert!(open);
    assert_eq!(rest, [escape_shell_word("it\"s.txt")]);
}

#[test]
fn what_matched_the_typed_word_before_it_was_put_as_a_name_is_is_matched_still() {
    // A word that was typed with its marks quoted already, a parameter, a flag, and a path: none of them is changed by the way names are quoted.
    assert_eq!(after_typing(&["file(1).txt", "file(2).txt"], "file\\(", "1").1, [escape_shell_word("file(1).txt")]);
    let parameters = vec![Candidate::new("$HOME/", ""), Candidate::new("$HOSTNAME", ""), Candidate::new("$PATH", "")];
    assert_eq!(left(&Choices::new(parameters, "$HO")), ["$HOME/", "$HOSTNAME"]);
    let flags = vec![Candidate::new("--author=", ""), Candidate::new("--amend", "")];
    assert_eq!(left(&Choices::new(flags, "--au")), ["--author="]);
    assert_eq!(after_typing(&["src/main.rs", "src/lib.rs"], "src/", "m").1, ["src/main.rs"]);
}

#[test]
fn a_name_that_is_taken_by_a_word_with_a_bare_mark_replaces_the_word_whole() {
    let mut choices = Choices::new(offered(&["file(1).txt", "file(2).txt"]), "file");
    assert!(choices.type_text("(1"));
    // The shell has `file(1` on its line: it is erased and the name is typed as it is quoted, since the one is not the beginning of the other.
    assert_eq!(choices.take().as_deref(), Some("\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}\u{7f}file\\(1\\).txt "));
}
