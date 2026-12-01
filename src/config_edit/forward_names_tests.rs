//! A `[[forward]]` that a hand wrote without a `name` (`machine`, `local`, `remote` and `label` are the keys that the reference lists for it) is called by the reader the computer and the port here
//! (`box:4000`), and that is the name that Settings holds it by: the switch and the cross of its row ask for the entry by it, and the entry is found.

use super::*;

const BY_HAND: &str = "[[machine]]\nname = \"box\"\nhost = \"me@box\"\n\n[[forward]]\nmachine = \"box\"\nlocal = 4000\n\n[[forward]]\nmachine = \" box \"\nlocal = \"4100\"\nlabel = \"docs\"\n\n[[forward]]\nname = \"web\"\nmachine = \"box\"\nlocal = 4200\n";

fn names(text: &str) -> Vec<String> {
    Config::parse(text).unwrap().forwards.into_iter().map(|one| one.name).collect()
}

#[test]
fn a_forward_without_a_name_is_switched_by_the_name_that_the_reader_gives_it() {
    let shown = names(BY_HAND);
    assert_eq!(shown, ["box:4000", "box:4100", "web"]);
    for name in &shown {
        let off = apply(BY_HAND, &Pick::ForwardOn(name.clone(), false).changes()).unwrap_or_else(|why| panic!("{name}: {why}"));
        let switched: Vec<String> = Config::parse(&off).unwrap().forwards.into_iter().filter(|one| !one.on).map(|one| one.name).collect();
        assert_eq!(switched, [name.as_str()], "{off}");
    }
}

#[test]
fn a_forward_without_a_name_is_taken_out_by_the_name_that_the_reader_gives_it() {
    for name in names(BY_HAND) {
        let after = apply(BY_HAND, &Pick::ForgetForward(name.clone()).changes()).unwrap();
        let left = names(&after);
        assert!(!left.contains(&name) && left.len() == 2, "{name} is still there: {after}");
    }
}
