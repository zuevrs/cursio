//! The question that a task of the Jump List asks of the window that runs (`Asked::Dock`, b2579): one word and a number, and nothing else is a question of this kind.

use super::*;

#[test]
fn the_question_of_a_task_of_the_jump_list_reads_back_as_the_same_number() {
    for number in [0, 1, 7, 255, usize::MAX] {
        let line = question(&Asked::Dock(number));
        assert!(!line.contains('\n'), "{line:?}");
        assert_eq!(parse(&line), Some(Asked::Dock(number)), "{line:?}");
    }
}

#[test]
fn a_dock_question_with_no_number_or_with_something_that_is_not_one_is_no_question() {
    for line in ["dock", "dock ", "dock x", "dock -1", "dock 1 2", "dock 1.5", "dock 99999999999999999999999", "docks 1", "Dock 1"] {
        assert_eq!(parse(line), None, "{line:?}");
    }
}
