//! The fifth rank of the `/` menu (b3689): the letters of what was typed stand in a name in the order they were typed, though not side by side, so `cpt` finds `compact`. It comes after
//! the four there were (the name is what was typed, begins with it, has it, or what is said of it has it), so no row that was offered before moves, and it is read of the NAME alone:
//! what a command says of itself is read as whole words, as before, and the lists of `@git` and of the symbols keep their four ranks.

use super::*;
use crate::chat::Command;

fn command(name: &str, about: &str) -> Command {
    Command { name: name.into(), about: about.into(), hint: None }
}

fn names(rows: &[Offer]) -> Vec<String> {
    rows.iter().filter_map(|row| if let Offer::Command(command) = row { Some(command.name.clone()) } else { None }).collect()
}

#[test]
fn letters_in_the_order_they_were_typed_are_the_fifth_rank_of_a_name_and_the_four_before_it_stand() {
    assert_eq!(rank_of("compact", "compact", ""), Some(0));
    assert_eq!(rank_of("comp", "compact", ""), Some(1));
    assert_eq!(rank_of("", "compact", ""), Some(1), "nothing typed is every name, as it was");
    assert_eq!(rank_of("pac", "compact", ""), Some(2));
    assert_eq!(rank_of("shrink", "compact", "shrink the context"), Some(3));
    assert_eq!(rank_of("cpt", "compact", ""), Some(4), "c, p and t stand in compact in that order");
    assert_eq!(rank_of("cpt", "Compact", ""), Some(4), "a capital in the name is no obstacle");
    assert_eq!(rank_of("tpc", "compact", ""), None, "the letters have to come in the order that they were typed");
    assert_eq!(rank_of("cpz", "compact", ""), None, "and every one of them has to be there");
    assert_eq!(rank_of("cpt", "model", "compact the context"), None, "what is said of a command is read as whole words, and its letters do not scatter");
    // A letter is used once: `cc` is two c's, and `compact` has two.
    assert_eq!(rank_of("ccc", "compact", ""), None);
    assert_eq!(rank_of("cc", "compact", ""), Some(4));
}

#[test]
fn the_rows_that_matched_before_keep_their_order_and_the_scattered_ones_come_after_them() {
    let list = [command("xcmpx", ""), command("compact", ""), command("cmp", ""), command("cmp-help", ""), command("model", "about cmp")];
    let found = names(&slash(&list, &[], "cmp", 10));
    assert_eq!(found, ["cmp", "cmp-help", "xcmpx", "model", "compact"], "the name, those that begin with it, those that have it, what is said, and then the letters apart");
    // Without the scattered one the list is what it was.
    let before = names(&slash(&list[..1].iter().chain(&list[2..]).cloned().collect::<Vec<_>>(), &[], "cmp", 10));
    assert_eq!(before, ["cmp", "cmp-help", "xcmpx", "model"]);
}

#[test]
fn cpt_finds_compact_and_nothing_that_has_not_those_letters_in_that_order() {
    let list = [command("model", "choose the model"), command("compact", "shrink the context"), command("copy", "copy the last answer"), command("clear", "")];
    assert_eq!(names(&slash(&list, &[], "cpt", 10)), ["compact"]);
    assert_eq!(names(&slash(&list, &[], "CPT", 10)), ["compact"], "capitals typed are small");
    assert_eq!(names(&slash(&list, &[], "cpy", 10)), ["copy"]);
    assert!(slash(&list, &[], "zzz", 10).is_empty());
}
