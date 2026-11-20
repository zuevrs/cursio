//! The icon when Explorer makes the bar anew and the new bar is not ready to take it: it is still the icon of this program, put back by the next word of the bar
//! and taken off at the end.

use super::{Icon, Shelf};

/// The bar as a recorder: what it was asked, and whether it refuses to take the icon.
#[derive(Default)]
struct Recorder {
    calls: Vec<&'static str>,
    refuse: bool,
}

impl Shelf for Recorder {
    fn add(&mut self) -> Result<(), String> {
        self.calls.push("add");
        if self.refuse { Err("the taskbar would not take the icon".to_string()) } else { Ok(()) }
    }

    fn delete(&mut self) {
        self.calls.push("delete");
    }
}

#[test]
fn an_icon_that_the_new_bar_would_not_take_is_put_back_by_the_next_word_of_the_bar_and_taken_off_at_the_end() {
    let mut icon = Icon::new(Recorder::default());
    icon.put().unwrap();
    // The bar that Explorer made is not ready for icons yet.
    icon.shelf.refuse = true;
    icon.taskbar_made_again();
    assert_eq!(icon.shelf.calls, ["add", "add"]);
    // It says so again when it is.
    icon.shelf.refuse = false;
    icon.taskbar_made_again();
    assert_eq!(icon.shelf.calls, ["add", "add", "add"], "the icon that was refused once is asked for again, and is not forgotten");
    icon.take_down();
    icon.take_down();
    assert_eq!(icon.shelf.calls, ["add", "add", "add", "delete"], "it is taken off once");
}
