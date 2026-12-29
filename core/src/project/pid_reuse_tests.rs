//! What runs under the program of a pane is read from the list that Windows gives, which names for each program the number of the one that started it. A number is given to another program when one
//! ends, and a program whose parent has ended goes on naming that number, so a program that began before the one it names is not that one's child, and is not to be listed or stopped as one.

use super::*;

fn list(rows: &[(u32, u32, &str)]) -> Vec<(u32, u32, String)> {
    rows.iter().map(|(pid, parent, name)| (*pid, *parent, name.to_string())).collect()
}

#[test]
fn a_program_that_began_before_the_one_it_names_as_its_parent_is_not_its_child() {
    let rows = list(&[(10, 4, "shell"), (11, 10, "node"), (12, 10, "left_over"), (13, 10, "same_second"), (14, 10, "not_asked"), (15, 11, "esbuild")]);
    // The shell, 10, began at 1000. 12 began a hundred seconds before it: it was started by the program that had the number 10 before. 14 is one that the system will not say a time of.
    let began = |pid: u32| -> Option<u64> {
        match pid {
            10 => Some(1000),
            11 => Some(1005),
            12 => Some(900),
            13 => Some(1000),
            15 => Some(1006),
            _ => None,
        }
    };
    assert_eq!(children_in_time(&rows, 10, began), vec![11, 13, 14], "what 10 started, and not what began before 10 did");
    assert_eq!(children_in_time(&rows, 11, began), vec![15]);
}

#[test]
fn a_parent_that_the_system_will_not_say_a_time_of_is_believed() {
    let rows = list(&[(10, 4, "shell"), (11, 10, "node"), (12, 10, "left_over")]);
    let began = |pid: u32| -> Option<u64> { (pid == 12).then_some(900) };
    assert_eq!(children_in_time(&rows, 10, began), vec![11, 12]);
}
