//! What a window makes of the list of programs that an agent left running and that it was told (`listed`, `label`, `stop_of`): the one reading that the tray,
//! the line of a pane's menu, the card of the pane and the card of its tab share, so that no place counts a program that another does not (b2647).

use super::*;

fn left(pid: i32, since: u64, name: &str) -> Left {
    Left { pid, name: name.into(), folder: None, since, tail: Vec::new(), stop: StopState::Running }
}

#[test]
fn a_list_is_read_once_oldest_first_and_without_a_number_that_is_no_program() {
    let told = [
        left(30, 3, "c"),
        left(10, 1, "a"),
        left(0, 1, "zero"),
        left(-1, 1, "minus one"),
        left(10, 1, "a again"),
        left(20, 2, "b"),
        left(10, 9, "a number that another program was given later"),
        left(i32::MIN, 1, "the smallest number"),
    ];
    let read = listed(&told);
    assert_eq!(read.iter().map(|one| (one.pid, one.since)).collect::<Vec<_>>(), [(10, 1), (20, 2), (30, 3), (10, 9)], "once, by the second it began in, and none that is no program");
    assert_eq!(read[0].name, "a", "the first telling of a program is the one that stands");
    assert!(listed(&[]).is_empty());
    assert!(listed(&[left(0, 5, "x"), left(-7, 5, "y")]).is_empty(), "a list of numbers that are no programs is no list");
    let together = [left(30, 7, "c"), left(10, 7, "a"), left(20, 7, "b")];
    let same_second = listed(&together);
    assert_eq!(same_second.iter().map(|one| one.pid).collect::<Vec<_>>(), [10, 20, 30], "by the number for the same second");
}

#[test]
fn a_label_is_one_plain_line_cut_whole_and_none_where_nothing_is_left() {
    assert_eq!(label(&left(1, 1, "npm run dev")).as_deref(), Some("npm run dev"));
    let long = label(&left(1, 1, &"a".repeat(10_000))).expect("a name");
    assert_eq!(long.chars().count(), LABEL_MOST, "cut to the count, the ellipsis is one of the letters");
    assert!(long.ends_with('\u{2026}'));
    // A family of emoji that does not fit whole is not there at all: half a family is worse than none.
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    assert_eq!(label(&left(2, 1, &format!("{}{family}", "a".repeat(LABEL_MOST - 4)))), Some(format!("{}\u{2026}", "a".repeat(LABEL_MOST - 4))));
    let turned = label(&left(3, 1, "npm\u{202e}run\ndev\u{7}\r\ttwo")).expect("a name");
    assert!(!turned.contains(['\n', '\r', '\t', '\u{202e}', '\u{7}']), "one plain line: {turned:?}");
    for nothing in ["", "   ", "\n\t\r", "\u{7}\u{1b}\u{202e}"] {
        assert_eq!(label(&left(4, 1, nothing)), None, "nothing is left of {nothing:?}");
    }
}

#[test]
fn what_a_stop_has_come_to_keeps_its_state_and_makes_the_reason_plain() {
    let mut one = left(1, 1, "npm run dev");
    for state in [StopState::Running, StopState::Asked, StopState::Stuck] {
        one.stop = state.clone();
        assert_eq!(stop_of(&one), state);
    }
    one.stop = StopState::Failed { why: "permission\ndenied\u{202e}\u{7}".into() };
    let StopState::Failed { why } = stop_of(&one) else { panic!("a failed stop stays one") };
    assert_eq!(why, "permission denied");
    one.stop = StopState::Failed { why: "w".repeat(10_000) };
    let StopState::Failed { why } = stop_of(&one) else { panic!("a failed stop stays one") };
    assert_eq!(why.chars().count(), WHY_MOST);
    one.stop = StopState::Failed { why: "\n".into() };
    assert_eq!(stop_of(&one), StopState::Failed { why: String::new() }, "a reason with nothing in it is none");
}
