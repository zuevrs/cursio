//! What a computer said when it could not be asked is ssh's own words, and they name the computer that a person typed: the line of it that
//! a card or a notice says is cut where a whole cluster ends.

use super::*;
use crate::testkit::hostile;

#[test]
fn the_first_line_of_what_a_computer_said_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(140, "tail", |what, line, kept| {
        assert_eq!(first_line(line), kept, "{what} at the cut");
    });
}

fn said(code: i32, stderr: &str) -> remote::Executed {
    remote::Executed { code, stdout: String::new(), stderr: stderr.to_string() }
}

/// What the card says of an answer that did not get there is the line that `send_by` gives it, cut once to 140 with the exit in it: the card
/// used to cut it a second time, and a first line of 131 letters or more lost the exit that `why_of` had put after it.
#[test]
fn the_exit_of_a_command_that_ended_badly_is_on_the_card_behind_a_first_line_of_any_length() {
    let line = "x".repeat(135);
    let failed = send_by(&mut |_| Ok(said(255, &line)), 7, &FarJob::Stop).unwrap_err();
    assert_eq!(failed.why, format!("{} (exit 255)", "x".repeat(129)), "135 letters and exit 255: the line is cut to leave room for the exit");
    assert!(!failed.away);
    for code in [1, 2, 130, 255, -1] {
        let exit = format!(" (exit {code})");
        let room = 140 - exit.chars().count();
        hostile::each_cluster_at_the_cut(room, "tail", |what, line, kept| {
            assert_eq!(why_of(&said(code, line)), format!("{kept}{exit}"), "{what} at the cut, exit {code}");
            // The same on its way to the card.
            let failed = send_by(&mut |_| Ok(said(code, line)), 7, &FarJob::Text("hi".into())).unwrap_err();
            assert_eq!(failed.why, format!("{kept}{exit}"), "{what} at the cut, exit {code}, as the card is given it");
        });
        for letters in [room - 1, room, room + 1, 140, 141, 600] {
            let why = why_of(&said(code, &"y".repeat(letters)));
            assert!(why.ends_with(&exit) && why.chars().count() <= 140, "{letters} letters, exit {code}: {why:?}");
        }
        // The words of Cursio there come without its name, which is not counted against the room.
        assert_eq!(why_of(&said(code, &format!("cursio: {}", "y".repeat(300)))), format!("{}{exit}", "y".repeat(room)));
    }
    // What a short line says is as it was.
    assert_eq!(why_of(&said(1, "cursio: there is no pane 3\n")), "there is no pane 3 (exit 1)");
    assert_eq!(why_of(&said(2, "")), "it failed without a word (exit 2)");
}

/// A computer that could not be asked at all says why in ssh's own words: the one cut of them is made where `send_by` gives them
/// (`NotSent::away`), and no longer later by the card.
#[test]
fn what_ssh_said_of_a_computer_that_was_not_reached_is_one_line_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(140, "tail", |what, line, kept| {
        let failed = send_by(&mut |_| Err(line.to_string()), 7, &FarJob::Stop).unwrap_err();
        assert_eq!((failed.why.as_str(), failed.away), (kept, true), "{what} at the cut");
        let failed = send_by(&mut |_| Err(format!("ssh: connect to host box port 22: {line}\nmore")), 7, &FarJob::Text("hi".into())).unwrap_err();
        assert_eq!((failed.why.as_str(), failed.away), (kept, true), "{what} at the cut, after ssh's own words");
    });
    let failed = send_by(&mut |_| Err("no answer in 50 s\nsecond line".to_string()), 7, &FarJob::Stop).unwrap_err();
    assert_eq!((failed.why.as_str(), failed.away), ("no answer in 50 s", true));
}
