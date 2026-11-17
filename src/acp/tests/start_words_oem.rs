//! The words that a program prints in the code page of a Russian Windows (b2243): what the system's own command interpreter says of a command that is not there is
//! bytes of the OEM code page (866), which are not UTF-8, and a start that failed told them as replacement characters in `the first it printed was: ...` and in Details.
//! A program that prints UTF-8 is told as it said it.

#[cfg(windows)]
use super::start_words_run::{red_words, told_by};
use super::*;

/// The sentence of the system as a Russian Windows says it, and as the OEM code page 866 has its bytes.
const RUSSIAN: &str = "Системе не удается найти указанный путь.";
const IN_866: &[u8] = b"\x91\xa8\xe1\xe2\xa5\xac\xa5 \xad\xa5 \xe3\xa4\xa0\xa5\xe2\xe1\xef \xad\xa0\xa9\xe2\xa8 \xe3\xaa\xa0\xa7\xa0\xad\xad\xeb\xa9 \xaf\xe3\xe2\xec.";

/// What a script prints on its error output, as the bytes are given: the script types a file that the test wrote, so that a line is what the test says and not what the
/// language of this computer makes of a message of the system.
#[cfg(windows)]
fn printed_by_a_script(bytes: &[u8]) -> Vec<Ev> {
    let scratch = crate::testkit::scratch::Scratch::new("start-words-oem");
    let folder = scratch.create();
    std::fs::write(folder.join("said.txt"), [bytes, b"\r\n"].concat()).expect("a file");
    let script = folder.join("agent.cmd");
    std::fs::write(&script, "@type \"%~dp0said.txt\" 1>&2\r\n@exit /b 3\r\n").expect("a script");
    super::start_words_run::heard_of(&[script.to_string_lossy().as_ref()])
}

/// The lines that came on its error output.
#[cfg(windows)]
fn talk_lines(heard: &[Ev]) -> Vec<String> {
    heard.iter().filter_map(|ev| if let Ev::Log(line) = ev { Some(line.clone()) } else { None }).collect()
}

#[cfg(windows)]
#[test]
fn a_line_that_the_system_printed_in_its_code_page_is_read_in_it_and_a_line_of_utf8_stays_so() {
    let heard = printed_by_a_script(IN_866);
    let lines = talk_lines(&heard);
    assert_eq!(lines.len(), 1, "{heard:?}");
    // Where the page of this computer is the one the bytes are in, they are the sentence; in any page they are letters, and not replacement characters.
    if cli::oem_page() == Some(866) {
        assert_eq!(lines, [RUSSIAN]);
    }
    assert!(cli::oem_page().is_none() || !lines[0].contains('\u{fffd}'), "letters that UTF-8 has no place for came out as replacement characters: {:?}", lines[0]);
    // The Thread that is told it says the same words after the code, and not the garbage.
    let talk = told_by(heard);
    let words = red_words(&talk);
    assert_eq!(words.len(), 1, "{:?}", talk.chat);
    assert_eq!(words[0], format!("the agent ended (exit code 3); the first it printed was: {}", lines[0]), "{words:?}");
    // What was UTF-8 is as it was said.
    assert_eq!(talk_lines(&printed_by_a_script(RUSSIAN.as_bytes())), [RUSSIAN]);
}

#[test]
fn text_that_is_not_utf8_is_read_in_the_page_it_is_given_and_where_there_is_none_it_is_as_it_was() {
    // UTF-8 is as it is, with a page and with none.
    assert_eq!(cli::line_text(RUSSIAN.as_bytes(), Some(866)), RUSSIAN);
    assert_eq!(cli::line_text(RUSSIAN.as_bytes(), None), RUSSIAN);
    // What is not UTF-8 is the sentence in the page that has its letters (Windows has it; Unix has no page and keeps `\u{fffd}` as `each_line` has it).
    let damaged = String::from_utf8_lossy(IN_866).into_owned();
    assert!(damaged.contains('\u{fffd}'));
    assert_eq!(cli::line_text(IN_866, Some(866)), if cfg!(windows) { RUSSIAN.to_string() } else { damaged.clone() });
    assert_eq!(cli::line_text(IN_866, None), damaged);
    if !cfg!(windows) {
        assert_eq!(cli::oem_page(), None, "no code page of a console where there is no Windows");
    }
}
