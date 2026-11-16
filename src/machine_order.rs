//! The order of the Computers. A person sets it by taking a line of Settings, Computers by hand and letting it go on the line of another; it is kept as
//! one key of the config file, `machine_order`, the names in the order they were left in. The `[[machine]]` tables stay as they were written, so a file
//! that is edited by hand loses nothing, and what is put in the order is what the window and the command line work with, when the file is read
//! (`Config::settled`): the list of Settings, the palette and `cursio machine list` follow it without each of them asking.
//!
//! The key is read forgivingly: a name that no computer has is passed over (the computer was taken off, or the line was typed wrong), a name that is there
//! twice counts at its first place, and a computer that the key does not name stands after the ones it names, in the order it had.

/// The most names that the key keeps: far more computers than anyone sets up, and a bound for a file that is not a person's.
const MOST: usize = 256;

/// `items` in the order that `order` names them by `name`: the ones it names first, as it names them, and then the others in the order they had.
pub fn sorted<T>(mut items: Vec<T>, order: &[String], name: impl Fn(&T) -> &str) -> Vec<T> {
    if !order.is_empty() {
        // The sort is stable, and what is not named has the last place, so the ones that are not named keep the order they had among themselves.
        items.sort_by_cached_key(|item| place(order, name(item)).unwrap_or(usize::MAX));
    }
    items
}

/// Where `order` names the computer called `name`: the first line that says it as it is written (the blanks round it do not count), and failing that the
/// first that says it in other capitals, as the config finds a computer by its name (`Config::machine`).
pub fn place(order: &[String], name: &str) -> Option<usize> {
    let name = name.trim();
    order.iter().position(|named| named.trim() == name).or_else(|| order.iter().position(|named| named.trim().eq_ignore_ascii_case(name)))
}

/// The names as they stand once the computer `taken` is let go on the line of `onto`: it takes the place of that one, from above it goes under the line and
/// from below it goes over it, as a project does at the side of the window. None when that is the order they stand in already, which is a drop on its own
/// line or on a name that is not in the list. Only a window moves a line, so a build with no window has no use for it (its tests still do).
#[cfg(any(feature = "gui", test))]
pub fn moved(names: &[String], taken: &str, onto: &str) -> Option<Vec<String>> {
    let at = |name: &str| names.iter().position(|each| each.trim() == name.trim());
    let (from, to) = (at(taken)?, at(onto)?);
    if from == to {
        return None;
    }
    let mut now = names.to_vec();
    let carried = now.remove(from);
    now.insert(to, carried);
    Some(now)
}

/// The names as they stand once the computer `name` is moved one place, up (`up`) or down: what the line's menu does, as the hand does with a drop on the
/// neighbour (`moved`). None at the end it is already at, and for a name that is not in the list.
#[cfg(any(feature = "gui", test))]
pub fn stepped(names: &[String], name: &str, up: bool) -> Option<Vec<String>> {
    let from = names.iter().position(|each| each.trim() == name.trim())?;
    let to = if up { from.checked_sub(1)? } else { Some(from + 1).filter(|&to| to < names.len())? };
    moved(names, name, &names[to])
}

/// What the key may hold: names with no blanks round them, none empty, none with a control character, none twice, and no more than `MOST`.
pub fn tidy(order: &mut Vec<String>) {
    let mut seen = std::collections::HashSet::new();
    order.retain_mut(|name| {
        *name = name.trim().to_string();
        !name.is_empty() && !name.contains(char::is_control) && seen.insert(name.clone())
    });
    order.truncate(MOST);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(of: &[&str]) -> Vec<String> {
        of.iter().map(|word| word.to_string()).collect()
    }

    fn sorted_names(names: &[&str], order: &[&str]) -> Vec<String> {
        sorted(words(names), &words(order), |name| name.as_str())
    }

    #[test]
    fn the_named_computers_come_first_in_the_order_they_are_named_and_the_others_after_them_in_the_order_they_had() {
        assert_eq!(sorted_names(&["a", "b", "c", "d"], &["c", "a"]), ["c", "a", "b", "d"]);
        assert_eq!(sorted_names(&["a", "b", "c", "d"], &["d", "c", "b", "a"]), ["d", "c", "b", "a"]);
        // A computer that the key does not name goes last, and the ones that go last are not shuffled.
        assert_eq!(sorted_names(&["x", "a", "y", "b", "z"], &["b", "a"]), ["b", "a", "x", "y", "z"]);
    }

    #[test]
    fn no_order_leaves_the_list_as_it_is() {
        assert_eq!(sorted_names(&["b", "a", "c"], &[]), ["b", "a", "c"]);
        assert_eq!(sorted_names(&["b", "a", "c"], &["nothing", "of", "theirs"]), ["b", "a", "c"]);
    }

    #[test]
    fn a_name_that_no_computer_has_is_passed_over_and_a_name_that_is_there_twice_counts_at_its_first_place() {
        assert_eq!(sorted_names(&["a", "b", "c"], &["gone", "c", "also gone", "a", "c", "b"]), ["c", "a", "b"]);
        assert_eq!(sorted_names(&["a", "b", "c"], &["b", "a", "b"]), ["b", "a", "c"]);
    }

    #[test]
    fn a_name_is_met_as_it_is_written_first_and_in_other_capitals_when_it_is_not() {
        let order = words(&["box", " Box ", "mini"]);
        assert_eq!(place(&order, "Box"), Some(1), "the blanks round a name in the file do not count, and the capitals that match come first");
        assert_eq!(place(&order, "box"), Some(0));
        assert_eq!(place(&order, "BOX "), Some(0), "none says it so, and the first that says it in other capitals is the place");
        assert_eq!(place(&order, "Mini"), Some(2));
        assert_eq!(place(&order, "other"), None);
        // Two computers whose names differ only in capitals can be put either way round.
        assert_eq!(sorted_names(&["Box", "box"], &["box", "Box"]), ["box", "Box"]);
        assert_eq!(sorted_names(&["Box", "box"], &["Box", "box"]), ["Box", "box"]);
    }

    #[test]
    fn a_computer_that_is_let_go_on_another_takes_its_place_from_above_under_it_and_from_below_over_it() {
        let names = words(&["a", "b", "c", "d"]);
        assert_eq!(moved(&names, "a", "c"), Some(words(&["b", "c", "a", "d"])), "from above it goes under the line it is let go on");
        assert_eq!(moved(&names, "d", "b"), Some(words(&["a", "d", "b", "c"])), "from below it goes over the line it is let go on");
        assert_eq!(moved(&names, "b", "c"), Some(words(&["a", "c", "b", "d"])), "next to each other they change places");
        assert_eq!(moved(&names, "c", "b"), Some(words(&["a", "c", "b", "d"])));
        assert_eq!(moved(&names, "a", "d"), Some(words(&["b", "c", "d", "a"])));
    }

    #[test]
    fn a_computer_moved_by_the_menu_goes_one_place_and_stays_where_it_is_at_an_end() {
        let names = words(&["a", "b", "c"]);
        assert_eq!(stepped(&names, "b", true), Some(words(&["b", "a", "c"])), "up is over the neighbour");
        assert_eq!(stepped(&names, "b", false), Some(words(&["a", "c", "b"])), "down is under it");
        assert_eq!(stepped(&names, "a", true), None, "the first goes no higher");
        assert_eq!(stepped(&names, "c", false), None, "the last goes no lower");
        assert_eq!(stepped(&names, " b ", true), Some(words(&["b", "a", "c"])), "the blanks round a name do not count");
        assert_eq!(stepped(&names, "nothing", true), None, "a name that is not in the list");
        assert_eq!(stepped(&[], "a", false), None);
    }

    #[test]
    fn a_drop_that_changes_nothing_is_none() {
        let names = words(&["a", "b", "c"]);
        assert_eq!(moved(&names, "b", "b"), None, "on its own line");
        assert_eq!(moved(&names, "b", "nothing"), None, "on what is not in the list");
        assert_eq!(moved(&names, "nothing", "b"), None, "a computer that is not in the list");
        assert_eq!(moved(&[], "a", "b"), None);
    }

    #[test]
    fn what_is_let_go_is_the_whole_list_so_that_the_next_reading_gets_the_same_order() {
        let names = words(&["a", "b", "c", "d"]);
        let order = moved(&names, "d", "a").unwrap();
        assert_eq!(sorted_names(&["a", "b", "c", "d"], &order.iter().map(String::as_str).collect::<Vec<_>>()), ["d", "a", "b", "c"]);
        // And a computer that is added afterwards is the last, as it is in the file.
        assert_eq!(sorted_names(&["a", "b", "c", "d", "new"], &order.iter().map(String::as_str).collect::<Vec<_>>()), ["d", "a", "b", "c", "new"]);
    }

    #[test]
    fn the_key_keeps_names_once_with_no_blanks_round_them_and_no_more_than_the_most() {
        let mut order = words(&[" a ", "", "   ", "b\u{7}", "c", "a", "c", "d\tx"]);
        tidy(&mut order);
        assert_eq!(order, ["a", "c"], "a name with a control character in it is no name, and the repeats go");
        let mut many: Vec<String> = (0..MOST + 40).map(|n| format!("computer-{n}")).collect();
        tidy(&mut many);
        assert_eq!(many.len(), MOST);
        assert_eq!(many[MOST - 1], format!("computer-{}", MOST - 1));
    }
}
