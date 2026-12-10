//! A file that an agent writes in place is empty for a moment between its emptying and its writing (Claude Code's `~/.claude.json`), and a read in that moment must not take the file for none: it is
//! looked at again a few times before it is believed to be empty, so that the Library does not write its list of servers over the text that the agent is about to put there. The wait between two looks
//! is handed in, so that nothing here sleeps and the agent's write happens at the look that the test says.

use super::*;

fn file_in(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-library-empty-moment-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("claude.json")
}

#[test]
fn a_file_that_is_empty_for_a_moment_is_read_again_and_is_the_text_it_became() {
    let file = file_in("became");
    std::fs::write(&file, "").unwrap();
    let mut waits = 0;
    let read = read_agent_file_pausing(&file, &mut || {
        waits += 1;
        std::fs::write(&file, "{\"numStartups\": 3}\n").unwrap();
    });
    assert_eq!(read, Ok(Some("{\"numStartups\": 3}\n".to_string())), "the second look finds what the agent wrote");
    assert_eq!(waits, 1, "and nothing was waited for after it");
}

#[test]
fn a_file_that_stays_empty_is_looked_at_a_few_times_and_is_then_an_empty_file() {
    let file = file_in("stays");
    for text in ["", "  \n"] {
        std::fs::write(&file, text).unwrap();
        let mut waits = 0;
        let read = read_agent_file_pausing(&file, &mut || waits += 1);
        assert_eq!(read, Ok(Some(text.to_string())), "{text:?} stays what it is");
        assert_eq!(waits, EMPTY_LOOKS, "{text:?} was looked at again {EMPTY_LOOKS} times");
    }
}

#[test]
fn a_file_with_text_and_a_file_that_is_not_there_are_read_at_once() {
    let file = file_in("at-once");
    let mut waits = 0;
    assert_eq!(read_agent_file_pausing(&file, &mut || waits += 1), Ok(None), "no file is no file");
    std::fs::write(&file, "{}").unwrap();
    assert_eq!(read_agent_file_pausing(&file, &mut || waits += 1), Ok(Some("{}".to_string())));
    assert_eq!(waits, 0, "neither was waited for");
}
