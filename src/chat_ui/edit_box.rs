//! What editing his message where it stands takes (`transcript_edit_box`), as plain data and plain functions with no window, so that
//! it is tested without one: whether a message can be opened as an edit box, and what saying it again would cut from the list and
//! ask about the files. The window's side (the click, the box, what Send does) is `ChatView` in `chat_ui.rs`.

use super::ChatView;
use crate::chat::Item;
use crate::chat_checkpoint::Turn;
use crate::chat_msgs::Now;

/// What sending an edited message does to the conversation and to the files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct EditPlan {
    /// How many items stay: the ones before the message. The message itself and all that came after it are cut.
    pub keep: usize,
    /// The turns whose files would go back to how they were before the message, oldest first: what the question about the files is
    /// asked of. None when nothing was kept, and none on a computer that is not this one (no file there is touched from here).
    pub files_at_stake: Vec<Turn>,
}

/// Whether the message `item` can be opened as an edit box now.
pub(super) fn editable(item: &Item, _now: &Now) -> bool {
    matches!(item, Item::User { .. })
}

/// What sending an edit of the message at `ix` would cut and ask: the plan, from the items.
pub(super) fn edit_plan(items: &[Item], ix: usize, _local: bool) -> EditPlan {
    let _ = ChatView::turn_keep_for_revert;
    EditPlan { keep: ix, files_at_stake: Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::How;
    use crate::chat_msgs::{Action, actions};
    use std::path::PathBuf;

    fn said(text: &str) -> Item {
        Item::User { text: text.to_string(), queued: false, files: Vec::new() }
    }
    fn waiting(text: &str) -> Item {
        Item::User { text: text.to_string(), queued: true, files: Vec::new() }
    }
    fn with_files(text: &str, files: &[&str]) -> Item {
        Item::User { text: text.to_string(), queued: false, files: files.iter().map(|file| file.to_string()).collect() }
    }
    fn answer(text: &str) -> Item {
        Item::Said(text.to_string())
    }
    fn footer() -> Item {
        Item::Footer { how: How::Fine, words: String::new(), secs: 3 }
    }
    /// The line under the footer of a turn that was kept: it changed `files` files of the project in `root`.
    fn kept(turn: u32, files: usize) -> Item {
        Item::Checkpoint { turn, scope: "chat".to_string(), root: "/work/project".to_string(), files }
    }
    fn turn(n: u32) -> Turn {
        Turn { root: PathBuf::from("/work/project"), scope: "chat".to_string(), n }
    }
    fn idle() -> Now {
        Now { open: true, busy: false, can_fork: false }
    }
    /// Three turns, each kept and each having changed files: his messages are at 0, 4 and 8.
    fn three_turns() -> Vec<Item> {
        vec![
            said("first"),
            answer("one"),
            footer(),
            kept(1, 2),
            said("second"),
            answer("two"),
            footer(),
            kept(2, 1),
            said("third"),
            answer("three"),
            footer(),
            kept(3, 3),
        ]
    }

    #[test]
    fn a_message_of_his_with_words_can_be_edited_while_the_agent_is_idle() {
        assert!(editable(&said("fix the build"), &idle()));
    }

    #[test]
    fn nothing_is_edited_while_the_agent_works_or_is_not_up() {
        let item = said("fix the build");
        assert!(!editable(&item, &Now { busy: true, ..idle() }), "the agent is at work, or a question waits");
        assert!(!editable(&item, &Now { open: false, ..idle() }), "the agent is not up to hear it");
    }

    #[test]
    fn a_message_that_waits_for_its_turn_is_not_edited_here() {
        assert!(!editable(&waiting("and then this"), &idle()), "it has not been said yet: the line over the field is where it is changed");
    }

    #[test]
    fn a_message_of_files_alone_can_be_edited_and_one_of_nothing_cannot() {
        assert!(editable(&with_files("", &["/work/a.png"]), &idle()));
        assert!(!editable(&said("   \n"), &idle()), "no words and no files: there is nothing to say again");
    }

    #[test]
    fn what_is_no_message_of_his_is_not_edited() {
        assert!(!editable(&answer("done"), &idle()));
        assert!(!editable(&footer(), &idle()));
    }

    #[test]
    fn the_box_and_the_arrow_back_agree_on_what_can_be_edited() {
        let items = [said("words"), with_files("", &["/work/a.png"]), said(" "), waiting("later"), answer("done"), footer()];
        for item in &items {
            for open in [false, true] {
                for busy in [false, true] {
                    let now = Now { open, busy, can_fork: false };
                    assert_eq!(editable(item, &now), actions(item, false, now).contains(&Action::Revert), "{item:?} with {now:?}");
                }
            }
        }
    }

    #[test]
    fn the_last_message_of_three_turns_cuts_from_itself_and_asks_about_its_own_turn() {
        let items = three_turns();
        assert_eq!(edit_plan(&items, 8, true), EditPlan { keep: 8, files_at_stake: vec![turn(3)] });
    }

    #[test]
    fn a_message_in_the_middle_of_three_turns_cuts_it_and_the_turns_after_it_and_asks_about_both() {
        let items = three_turns();
        let plan = edit_plan(&items, 4, true);
        assert_eq!(plan.keep, 4, "his second message and all after it go: the first turn stays");
        assert_eq!(plan.files_at_stake, vec![turn(2), turn(3)], "the files of the second and of the third turn, oldest first");
    }

    #[test]
    fn the_first_message_cuts_everything() {
        let items = three_turns();
        let plan = edit_plan(&items, 0, true);
        assert_eq!((plan.keep, plan.files_at_stake), (0, vec![turn(1), turn(2), turn(3)]));
    }

    #[test]
    fn a_turn_that_changed_no_file_asks_nothing() {
        let mut items = three_turns();
        items[7] = kept(2, 0);
        items[11] = kept(3, 0);
        assert_eq!(edit_plan(&items, 4, true).files_at_stake, Vec::new());
        assert_eq!(edit_plan(&items, 4, true).keep, 4);
    }

    #[test]
    fn a_remote_chat_cuts_the_list_and_touches_no_file() {
        let items = three_turns();
        let plan = edit_plan(&items, 4, false);
        assert_eq!(plan.keep, 4, "the list is cut as on this computer");
        assert_eq!(plan.files_at_stake, Vec::new(), "the files are on another computer: nothing is put back from here, and nothing is asked");
    }

    #[test]
    fn the_plan_and_the_arrow_back_agree_on_what_is_before_the_message() {
        let items = three_turns();
        for ix in [0, 4, 8] {
            let keep = ChatView::turn_keep_for_revert(&items, ix);
            assert_eq!(edit_plan(&items, ix, true).keep, keep);
            assert_eq!(edit_plan(&items, ix, true).files_at_stake, crate::chat_checkpoint::turns_to_undo(&items, keep));
        }
    }
}
