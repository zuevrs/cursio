//! A program whose path has a blank is one word of a command line when it is quoted (b4837). A person's folder on a PC can be `C:\Users\Jane Doe\...`, and the line that starts a Thread through
//! Cursio then names a path with a blank in it, which `catalogue::shell_word_on` writes in quotes. `acp_command_of` cut that line at the blank, so the first word was half a path, no Thread
//! started and the pane was a plain shell, and `asked::words_of` took the backslashes of a path in double quotes away. One rule reads both: a pair of quotes holds a word whole, and inside double
//! quotes a backslash escapes `"`, `\`, `$` and a backtick and is a letter before any other, as a shell reads it.

use super::*;
use crate::testkit::scratch::Scratch;

/// The path of a program called `cursio` (found by its name: it need not be there) in a folder with a blank in its name, as the folder of a person who has a first name and a last name is.
fn spaced_program(scratch: &Scratch) -> String {
    let program = scratch.join("Jane Doe").join("cursio").display().to_string();
    assert!(program.contains(' '), "{program}");
    program
}

#[test]
fn a_quoted_program_with_a_blank_in_its_path_starts_a_thread_in_both_kinds_of_quotes() {
    let scratch = Scratch::new("agents-spaced-program");
    let program = spaced_program(&scratch);
    for word in [format!("'{program}'"), format!("\"{program}\"")] {
        let line = format!("{word} acp --name \"omp\" -- omp acp");
        assert_eq!(acp_command_of(&line), Some("omp acp"), "{line}");
        assert_eq!(form_of(&line), Form::Chat, "{line}");
        // What is made of the line keeps it a Thread's.
        assert_eq!(form_of(&with_chat_tools(&line, ChatTools::Panes)), Form::Chat, "{line}");
        let fresh = fresh_chat_command(&format!("{word} acp --resume abc-123 -- omp acp")).expect("a Thread's line has a fresh one");
        assert_eq!(acp_command_of(&fresh), Some("omp acp"), "{fresh}");
        // An assignment in front of it is the shell's way to set what the program runs with.
        assert_eq!(acp_command_of(&format!("FOO=1 {line}")), Some("omp acp"), "{line}");
    }
}

#[test]
fn a_program_with_a_blank_that_is_not_quoted_is_two_words_and_no_thread() {
    let scratch = Scratch::new("agents-spaced-unquoted");
    let line = format!("{} acp -- omp acp", spaced_program(&scratch));
    assert_eq!(acp_command_of(&line), None, "a shell runs the half of the path before the blank: {line}");
    assert_eq!(form_of(&line), Form::Terminal);
}

#[test]
fn a_quoted_program_that_is_not_cursio_is_not_made_one_by_its_quotes_and_the_next_word_is_still_acp() {
    let scratch = Scratch::new("agents-spaced-stranger");
    let stranger = scratch.join("Jane Doe").join("not-cursio").display().to_string();
    for word in [format!("'{stranger}'"), format!("\"{stranger}\"")] {
        assert_eq!(acp_command_of(&format!("{word} acp -- omp acp")), None, "{word}");
    }
    let program = spaced_program(&scratch);
    assert_eq!(acp_command_of(&format!("'{program}' ps -- omp acp")), None);
    assert_eq!(acp_command_of(&format!("'{program}' -- omp acp")), None);
}
