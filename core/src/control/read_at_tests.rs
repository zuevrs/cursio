//! What the command line says of `cursio read PANE --at 10m`: the times that it takes and refuses before any server is asked, what it asks of the
//! server for them, and that a server from before it is told in words. The server's side is `server_read_at_tests.rs`; the tape is `pane_tape_tests.rs`.

use super::*;

fn args(words: &[&str]) -> Args {
    let items: Vec<String> = words.iter().map(|word| word.to_string()).collect();
    Args::read(&items, &[], &["-n", "--lines", "--at"]).expect("words that the command reads")
}

#[test]
fn a_time_is_asked_for_in_seconds_minutes_and_hours_and_is_the_same_time_in_milliseconds() {
    for (said, ms) in [("10m", 600_000), ("90s", 90_000), ("2h", 7_200_000), ("1h30m", 5_400_000), ("1 hour 5 minutes", 3_900_000)] {
        assert_eq!(read_ago(&args(&["3", "--at", said])), Ok(Some(ms)), "{said}");
    }
    assert_eq!(read_ago(&args(&["3", "--at=10m"])), Ok(Some(600_000)), "the value may come with an equals sign");
    assert_eq!(read_ago(&args(&["3"])), Ok(None), "no --at is the plain read");
    assert_eq!(read_ago(&args(&["3", "-n", "20"])), Ok(None), "and so is --lines");
}

#[test]
fn a_time_that_is_no_time_and_a_count_of_lines_with_it_are_refused_before_a_server_is_asked() {
    for said in ["", "10", "ten minutes", "0s", "-5m", "5x", "m10", "99999999999999999999h"] {
        let wrong = read_ago(&args(&["3", "--at", said])).expect_err(said);
        assert!(wrong.contains("not a time"), "{said:?}: {wrong}");
    }
    let both = read_ago(&args(&["3", "--at", "10m", "-n", "20"])).expect_err("a time and a count of lines");
    assert!(both.contains("--at") && both.contains("-n"), "{both}");
    // The whole command stops at the same words, with no connection made: no session server is needed (nor started) to read them.
    for words in [vec!["3", "--at", "soon"], vec!["3", "--at", "10m", "--lines", "5"], vec!["--at"]] {
        let items: Vec<String> = words.iter().map(|word| word.to_string()).collect();
        assert!(read(&items).is_err(), "{words:?}");
    }
}

#[test]
fn the_usage_and_the_skill_say_the_time_and_where_the_screen_comes_from() {
    let usage: String = USAGE.lines().skip_while(|line| !line.contains("cursio read PANE")).take(4).collect::<Vec<_>>().join(" ");
    let usage = usage.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(usage.contains("--at AGO") && usage.contains("from the tape"), "{usage}");
    let skill = SKILL_MARKDOWN.lines().find(|line| line.starts_with("- `cursio read ")).expect("the line of read in the skill");
    assert!(skill.contains("--at <ago>") && skill.contains("last hour"), "{skill}");
    assert!(OLDER_SERVER_FOR_READ_AT.contains("`read --at`") && OLDER_SERVER_FOR_READ_AT.contains("Quit and End All Panes"), "{OLDER_SERVER_FOR_READ_AT}");
}
