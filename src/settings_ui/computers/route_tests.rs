//! The lines that say where a file goes (`route_lines`), read before it goes and while it goes: its name and size, and the computer and the whole folder on each side, in the direction it moves.
//! Nothing here pins a word of the window: the lines are looked at for what they name.

use super::*;

fn plan(direction: transfer::Direction, from: &str, to: &str, size: u64) -> transfer::Plan {
    transfer::Plan {
        direction,
        from: from.into(),
        to: to.into(),
        size,
        confirm: Vec::new(),
        seen: None,
        guard: transfer::Guard { who: "devbox|501|/home/me".into(), sum: transfer::Sum::Shasum, place: transfer::Place::Nothing, real: None },
        target: String::new(),
    }
}

#[test]
fn the_lines_name_the_file_its_size_and_both_computers_with_the_whole_folders_each_way() {
    let up = route_lines(&plan(transfer::Direction::Send, "/Users/me/Documents/report.pdf", "/srv/in/report.pdf", 2048), "devbox");
    assert!(up[0].contains("report.pdf") && up[0].contains(&crate::figures::size_words(2048)), "{}", up[0]);
    assert!(up[1].contains(crate::this_computer::in_a_list()) && up[1].contains("/Users/me/Documents") && !up[1].contains("report.pdf"), "{}", up[1]);
    assert!(up[2].contains("devbox") && up[2].contains("/srv/in") && !up[2].contains("report.pdf") && !up[2].contains(crate::this_computer::in_a_list()), "{}", up[2]);
    // Fetched, it is the other way round.
    let down = route_lines(&plan(transfer::Direction::Fetch, "/srv/in/report.pdf", "/Users/me/Downloads/report.pdf", 2048), "devbox");
    assert!(down[1].contains("devbox") && down[1].contains("/srv/in"), "{}", down[1]);
    assert!(down[2].contains(crate::this_computer::in_a_list()) && down[2].contains("/Users/me/Downloads"), "{}", down[2]);
}

#[test]
fn the_name_of_a_computer_is_said_as_a_line_whatever_is_in_it() {
    let lines = route_lines(&plan(transfer::Direction::Send, "/a/b.txt", "/c/b.txt", 1), "dev\nbox\u{7}");
    for line in &lines {
        assert!(!line.contains('\n'), "{line:?}");
    }
    assert!(lines[2].contains("dev"), "{}", lines[2]);
}
