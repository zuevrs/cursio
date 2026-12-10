//! The block `Branch prefix` after the rows of Worktrees on the Projects page (the key `worktree_branch_prefix`): a field that holds what the branch of a new Task begins with, `Use`,
//! `Reset`, and a line that says what a branch is called now. The field shows the prefix that is in use (`cursio/` while the file says none), so that it is changed by editing it; an
//! empty field is the choice of no prefix (the branch is the Task's name alone), and `Reset` takes the key out so that `cursio/` is back. A prefix that git would not take in a branch
//! name (`worktree::prefix_fault`) is refused under the field and nothing is written. How the name itself is made (the first five words of the message) is `worktree::name`'s.

use super::*;
use crate::worktree::{self, PrefixFault};

/// The title of the block, and the words that find it.
pub(super) const BRANCH_TITLE: &str = tr_const!("Branch prefix");
pub(super) const BRANCH_WORDS: &str = "branch prefix name worktree worktrees task tasks git cursio feature called begins start naming";

/// A name that the line under the field shows the prefix before: what the first five words of a message make.
const EXAMPLE_NAME: &str = "fix-the-login-form";

/// What is said under the field when the prefix that is typed cannot be used.
fn fault_words(fault: PrefixFault) -> &'static str {
    match fault {
        PrefixFault::Dash => tr!("A branch cannot begin with a dash"),
        PrefixFault::Edge => tr!("A prefix cannot begin with a slash, nor a part with a dot"),
        PrefixFault::Characters => tr!("Not allowed in a branch name: spaces, ~ ^ : ? * [ \\ .. // .lock"),
    }
}

impl SettingsView {
    /// The block: its title, the field with its two buttons, what is refused, and the line that says what a branch is called now.
    pub(super) fn branch_prefix_block(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let typed = self.fields.branch_prefix.read(cx).text().trim().to_string();
        let refused = worktree::prefix_fault(&typed).map(|fault| SharedString::from(fault_words(fault)));
        let field = self.text_box("branch-prefix-field", &self.fields.branch_prefix, refused.is_some(), window, cx).flex_1();
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::SM))
            // The title says what the field is and the line under the field shows the name it makes, so no sentence stands between them.
            .child(self.block_title(tr!(BRANCH_TITLE), ""))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(field)
                    .child(named(
                        widgets::button("branch-prefix-use", tr!("Use"), Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.use_branch_prefix(window, cx))),
                        || "branch-prefix-use".to_string(),
                    ))
                    .child(named(
                        widgets::button("branch-prefix-reset", tr!("Reset"), Kind::Quiet, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.reset_branch_prefix(window, cx))),
                        || "branch-prefix-reset".to_string(),
                    )),
            )
            .child(self.note_under_field(refused))
            .child(div().px(px(controls::MD)).text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(self.branch_prefix_line())))
    }

    /// What is said under the field: a branch of a new Task as the prefix in use makes it, with the name that the words of a message make.
    pub(super) fn branch_prefix_line(&self) -> String {
        let example = worktree::branch_for(self.config.worktree_branch_prefix.as_deref(), EXAMPLE_NAME);
        tr_f!("A new Task's branch is called, for example, {example}", example = example)
    }

    /// The lines a script reads for the block: the prefix in use, or that there is none, and the prefix that is typed in the field when it is refused.
    pub(super) fn branch_prefix_describe(&self, cx: &gpui_kit::App) -> String {
        let in_use = match worktree::prefix_of(self.config.worktree_branch_prefix.as_deref()) {
            "" => "  worktrees: branch prefix none\n".to_string(),
            prefix => format!("  worktrees: branch prefix {prefix}\n"),
        };
        let typed = self.fields.branch_prefix.read(cx).text().trim().to_string();
        match worktree::prefix_fault(&typed) {
            Some(_) => format!("{in_use}  worktrees: branch prefix typed {typed:?} (refused)\n"),
            None => in_use,
        }
    }

    /// What was typed is the prefix of new Tasks' branches. A prefix that git would not take is refused under the field and nothing is written; one that is what is in use already
    /// writes nothing either (a key that says the default is not asked for by a press that changes nothing).
    pub(super) fn use_branch_prefix(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.fields.branch_prefix.read(cx).text().trim().to_string();
        window.focus(&self.focus, cx);
        if worktree::prefix_fault(&typed).is_none() && typed != worktree::prefix_of(self.config.worktree_branch_prefix.as_deref()) {
            self.pick(Pick::WorktreeBranchPrefix(Some(typed)), cx);
        }
        cx.notify();
    }

    /// Back to `cursio/`: the key is taken out, and the field shows the prefix again.
    pub(super) fn reset_branch_prefix(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fields.branch_prefix.update(cx, |field, cx| field.preset(worktree::BRANCH_PREFIX, window, cx));
        window.focus(&self.focus, cx);
        self.pick(Pick::WorktreeBranchPrefix(None), cx);
    }

    /// Types into the field of the prefix, in place of what was there. Only the window tests type into it: no script step names this field, so it is not built into the app (a method
    /// nobody calls there is a fault of `clippy -D warnings`).
    #[cfg(all(test, feature = "offscreen"))]
    pub fn type_branch_prefix(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.fields.branch_prefix.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(text, window, cx);
        });
    }
}
