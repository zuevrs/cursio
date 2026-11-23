//! The text fields of the blocks that a page has beside its switches and choices: the one place that makes them, gives them the look, and says whether one has the keyboard, so that a
//! block of this kind adds a field here and a line to `fields_enter`, and the window has no member for each. The block that holds a field, what it says and what it picks are the
//! block's own file (`branch_prefix_row.rs`).

use super::*;

pub(super) struct Fields {
    /// The prefix of the branch of a new Task (`branch_prefix_row.rs`, the key `worktree_branch_prefix`): what is in use, so that it can be changed by editing it.
    pub(super) branch_prefix: Entity<Field>,
}

impl Fields {
    /// The fields, with what the config says in them.
    pub(super) fn new(config: &Config, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> Fields {
        let branch_prefix = cx.new(|cx| {
            let mut field = Field::new(tr!("A prefix, like feature/"), theme, 13.0, window, cx);
            field.preset(crate::worktree::prefix_of(config.worktree_branch_prefix.as_deref()), window, cx);
            field
        });
        Fields { branch_prefix }
    }

    pub(super) fn all(&self) -> [&Entity<Field>; 1] {
        [&self.branch_prefix]
    }

    /// Whether one of them has the keyboard.
    pub(super) fn has_keyboard(&self, window: &Window, cx: &Context<SettingsView>) -> bool {
        self.all().iter().any(|field| field.read(cx).focus.is_focused(window))
    }
}

impl SettingsView {
    /// Enter in one of the fields does what the block of that field does with what is typed.
    pub(super) fn fields_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.fields.branch_prefix.read(cx).focus.is_focused(window) {
            self.use_branch_prefix(window, cx);
        }
    }
}
