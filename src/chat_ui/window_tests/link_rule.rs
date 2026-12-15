//! A link that takes some of the commands that a press tells and refuses others, so that the failure that comes between two commands of one press can be made on purpose, the same
//! way each time. `pretend_link_up` says that the link takes everything or nothing; here a rule is asked for each command, in the moment that `ChatView::tell` is about to send it
//! (`told` calls `before`), and the link is up for that command or it is not. The pane of these windows has no server that reads what is written, so the link is only what the rule says.
//! Use it with a window made with `chat_window(cx, false, ..)` (a session that is let go of): with a live one every command goes, whatever the rule says.

use std::any::Any;
use std::cell::RefCell;

use crate::chat;

type Rule = Box<dyn FnMut(&chat::Input) -> bool>;

thread_local! {
    /// The rule that decides, for each command, whether the link takes it. None: the link is as `pretend_link_up` left it.
    static RULE: RefCell<Option<Rule>> = const { RefCell::new(None) };
    /// The pretended link while the rule has said yes to the command that is being sent: dropped before the next command is asked.
    static UP: RefCell<Option<Box<dyn Any>>> = const { RefCell::new(None) };
}

/// From now on `rule` is asked for each command that the window tells, and the link takes the commands that it says yes to. It ends when the guard is dropped (the rule is that
/// thread's own, as `pretend_link_up` is).
pub(super) fn follow(rule: impl FnMut(&chat::Input) -> bool + 'static) -> impl Drop {
    struct Unfollow;
    impl Drop for Unfollow {
        fn drop(&mut self) {
            RULE.with(|rule| *rule.borrow_mut() = None);
            UP.with(|up| *up.borrow_mut() = None);
        }
    }
    RULE.with(|slot| *slot.borrow_mut() = Some(Box::new(rule)));
    Unfollow
}

/// Called by `told`, before a command is sent: asks the rule, and puts the link up or down for that command.
pub(super) fn before(input: &chat::Input) {
    let Some(takes) = RULE.with(|rule| rule.borrow_mut().as_mut().map(|rule| rule(input))) else { return };
    // The old pretence is let go of before a new one is made: a guard that is dropped after the new one is made would put the link down again.
    UP.with(|up| *up.borrow_mut() = None);
    if takes {
        let up: Box<dyn Any> = Box::new(crate::terminal::pretend_link_up());
        UP.with(|slot| *slot.borrow_mut() = Some(up));
    }
}
