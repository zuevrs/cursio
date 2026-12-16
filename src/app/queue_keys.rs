//! The keys of the lines that wait for their turn, while the keyboard is among them (`chat_ui::view_strips::queue_walk`), as Cursor has them for the rows of its queue: Up and Down walk the lines,
//! Escape goes back to the field,
//! Right changes the line,
//! Command-Backspace (Control-Backspace on a PC) takes the line out of the queue,
//! Shift-Up and Shift-Down move it one place up or down (the menu of the line has the same two),
//! X picks it to be combined with the lines next to it, C combines the lines that are picked and U splits a combination (`Select` and `Split apart` in its menu),
//! and Enter and Space say it now.
//! They are bound in the context of the card that holds the lines, which only the handle of the lines has the keyboard in: no text field has this context, so the arrows of the field and its Enter are not in
//! the way, and the lines' keys are nowhere else.

use gpui_kit::KeyBinding;

/// A key of the lines, bound in the context of the card of the queue, which its wrapper in `chat_ui::view_strips::queue_walk` names.
fn on_the_lines(keys: &'static str, action: impl gpui_kit::Action) -> KeyBinding {
    KeyBinding::new(keys, action, Some("QueueRows"))
}

/// The keys of the lines for a window of a PC (`pc`) or not, so that a test says both: Command's is Control's on a PC.
pub(super) fn queue_keys_as(pc: bool) -> Vec<KeyBinding> {
    vec![
        on_the_lines("up", crate::actions::QueueRowUp),
        on_the_lines("down", crate::actions::QueueRowDown),
        on_the_lines("escape", crate::actions::QueueRowExit),
        on_the_lines("right", crate::actions::QueueRowEdit),
        on_the_lines(if pc { "ctrl-backspace" } else { "cmd-backspace" }, crate::actions::QueueRowRemove),
        on_the_lines("enter", crate::actions::QueueRowSend),
        on_the_lines("space", crate::actions::QueueRowSend),
        on_the_lines("shift-up", crate::actions::QueueRowMoveUp),
        on_the_lines("shift-down", crate::actions::QueueRowMoveDown),
        on_the_lines("x", crate::actions::QueueRowPick),
        on_the_lines("c", crate::actions::QueueRowCombine),
        on_the_lines("u", crate::actions::QueueRowSplit),
    ]
}

#[cfg(all(test, feature = "offscreen"))]
mod tests {
    use super::super::layout_keys_tests::{bound, runs};
    use super::*;
    use gpui_kit::{Action, TestAppContext};

    /// What the keymap runs for the chord `words` in `context`.
    fn pressed(cx: &mut TestAppContext, words: &str, context: &str) -> Option<Box<dyn Action>> {
        let press = crate::testkit::keys::parse(words).expect("a chord that GPUI reads");
        runs(cx, &press, context)
    }

    /// Only the keys of the lines are bound, as a Mac's or a PC's.
    fn bound_as(cx: &mut TestAppContext, pc: bool) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            cx.bind_keys(queue_keys_as(pc));
        });
    }

    fn is_a_key_of_the_lines(ran: &dyn Action) -> bool {
        ran.name().contains("QueueRow")
    }

    #[gpui_kit::test]
    fn each_key_of_the_lines_runs_its_action_in_the_card_of_the_queue(cx: &mut TestAppContext) {
        bound_as(cx, false);
        for (words, action) in [
            ("up", crate::actions::QueueRowUp.boxed_clone()),
            ("down", crate::actions::QueueRowDown.boxed_clone()),
            ("escape", crate::actions::QueueRowExit.boxed_clone()),
            ("right", crate::actions::QueueRowEdit.boxed_clone()),
            ("cmd-backspace", crate::actions::QueueRowRemove.boxed_clone()),
            ("enter", crate::actions::QueueRowSend.boxed_clone()),
            ("space", crate::actions::QueueRowSend.boxed_clone()),
            ("shift-up", crate::actions::QueueRowMoveUp.boxed_clone()),
            ("shift-down", crate::actions::QueueRowMoveDown.boxed_clone()),
            ("x", crate::actions::QueueRowPick.boxed_clone()),
            ("c", crate::actions::QueueRowCombine.boxed_clone()),
            ("u", crate::actions::QueueRowSplit.boxed_clone()),
        ] {
            let ran = pressed(cx, words, "QueueRows").unwrap_or_else(|| panic!("{words} is bound in the card of the queue"));
            assert!(ran.partial_eq(action.as_ref()), "{words} runs {} and not {}", ran.name(), action.name());
        }
    }

    #[gpui_kit::test]
    fn no_field_and_no_terminal_has_them(cx: &mut TestAppContext) {
        bound(cx);
        for words in [
            "up",
            "down",
            "escape",
            "right",
            "cmd-backspace",
            "enter",
            "space",
            "shift-up",
            "shift-down",
            "x",
            "c",
            "u",
        ] {
            for context in ["Composer > Input", "Offering > Input", "Input", "Terminal", "Workspace"] {
                assert!(!pressed(cx, words, context).is_some_and(|ran| is_a_key_of_the_lines(ran.as_ref())), "{words} is not a key of the lines in {context}");
            }
        }
    }

    #[gpui_kit::test]
    fn on_a_pc_command_is_control(cx: &mut TestAppContext) {
        bound_as(cx, true);
        let ran = pressed(cx, "ctrl-backspace", "QueueRows").expect("ctrl-backspace is bound in the card of the queue on a PC");
        assert!(ran.partial_eq(&crate::actions::QueueRowRemove), "ctrl-backspace runs {}", ran.name());
        assert!(pressed(cx, "cmd-backspace", "QueueRows").is_none(), "Command's is not a PC's");
    }
}
