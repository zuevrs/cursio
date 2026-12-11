//! The two commands of a Worktree, at the end of the Worktrees rows of the Projects page (`worktree_made_command`, `worktree_removed_command`): the one that
//! runs in a new Worktree once it is made, after the project's own setup, and the one that runs in a Worktree just before it is taken away (by Archive task, Remove
//! worktree, `cursio worktree archive` or the clean-up). Each is a field with `Use` and `Reset` and, once a command is set, one quiet line under it that says what it does. What is typed is written as it is, trimmed
//! (`Pick::WorktreeMadeCommand`, `Pick::WorktreeRemovedCommand`); nothing typed takes the key out, which is no command, and what a Worktree always did.
//! What runs it, in which folder and for how long is `worktree::run_own`; the window that calls it is `workspace/isolation.rs` and `workspace/tasks.rs`.

use super::*;
use crate::config_edit::Pick;

/// The words that find the two rows, besides their titles.
pub(super) const COMMANDS_WORDS: &str =
    "worktree worktrees command commands run made new task setup install start remove removed archive delete clean stop before after";

/// The names of the two rows.
pub(super) const MADE_TITLE: &str = tr_const!("New Worktree command");
pub(super) const REMOVED_TITLE: &str = tr_const!("Removal command");

/// Which of the two commands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Which {
    /// The one that runs in a Worktree that was just made.
    Made,
    /// The one that runs in a Worktree that is about to be taken away.
    Removed,
}

/// The names that the parts of a command's line are known by to a script and a test.
#[derive(Clone, Copy)]
struct Names {
    field: &'static str,
    use_it: &'static str,
    reset: &'static str,
    line: &'static str,
}

/// The two fields: the text of each command as it is typed.
pub(in crate::settings_ui) struct WorktreeCommands {
    pub(in crate::settings_ui) made: Entity<Field>,
    pub(in crate::settings_ui) removed: Entity<Field>,
}

impl WorktreeCommands {
    /// The fields, with the commands that the file says in them.
    pub(in crate::settings_ui) fn new(config: &Config, theme: Theme, window: &mut Window, cx: &mut Context<SettingsView>) -> WorktreeCommands {
        let made = cx.new(|cx| {
            let mut field = Field::new(tr!("A command, like npm install"), theme, 13.0, window, cx);
            field.preset(config.worktree_made_command.as_deref().unwrap_or_default(), window, cx);
            field
        });
        let removed = cx.new(|cx| {
            let mut field = Field::new(tr!("A command, like make clean"), theme, 13.0, window, cx);
            field.preset(config.worktree_removed_command.as_deref().unwrap_or_default(), window, cx);
            field
        });
        WorktreeCommands { made, removed }
    }

    /// Both fields, for what is done to every field of the window (its theme).
    pub(in crate::settings_ui) fn fields(&self) -> [&Entity<Field>; 2] {
        [&self.made, &self.removed]
    }
}

impl Which {
    /// The name of the row: what runs, and where.
    pub(super) fn title(self) -> &'static str {
        match self {
            Which::Made => tr!(MADE_TITLE),
            Which::Removed => tr!(REMOVED_TITLE),
        }
    }

    /// The line under the name: when the command runs and what a failure of it does.
    pub(super) fn says(self) -> &'static str {
        match self {
            Which::Made => tr!("Runs in each new Worktree after the project's setup; it stays if this fails"),
            Which::Removed => tr!("Runs before a Worktree is taken away; it is taken away even if this fails"),
        }
    }

    fn names(self) -> Names {
        match self {
            Which::Made => Names { field: "worktree-made-field", use_it: "worktree-made-use", reset: "worktree-made-reset", line: "worktree-made-line" },
            Which::Removed => Names { field: "worktree-removed-field", use_it: "worktree-removed-use", reset: "worktree-removed-reset", line: "worktree-removed-line" },
        }
    }
}

impl SettingsView {
    /// The two commands, a row each: they stand with the other rows of the Worktrees, behind the fold of that name.
    pub(super) fn worktree_command_rows(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        vec![self.worktree_command_row(Which::Made, window, cx), self.worktree_command_row(Which::Removed, window, cx)]
    }

    /// The field of the command that `which` says.
    fn worktree_field(&self, which: Which) -> &Entity<Field> {
        match which {
            Which::Made => &self.worktree_commands.made,
            Which::Removed => &self.worktree_commands.removed,
        }
    }

    /// The command that the file says now, if it says one.
    fn worktree_command_saved(&self, which: Which) -> Option<&str> {
        match which {
            Which::Made => self.config.worktree_made_command.as_deref(),
            Which::Removed => self.config.worktree_removed_command.as_deref(),
        }
    }

    /// One command: its name and what it does, and at the right its field with `Use` and `Reset`.
    fn worktree_command_row(&self, which: Which, window: &Window, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let names = which.names();
        let field = self.text_box(names.field, self.worktree_field(which), false, window, cx);
        let acts = vec![
            named(
                widgets::button(names.use_it, tr!("Use"), Kind::Secondary, theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.use_worktree_command(which, window, cx))),
                move || names.use_it.to_string(),
            )
            .into_any_element(),
            named(
                widgets::button(names.reset, tr!("Reset"), Kind::Quiet, theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.clear_worktree_command(which, window, cx))),
                move || names.reset.to_string(),
            )
            .into_any_element(),
        ];
        match self.calm_field(which.title(), Some((which.says().to_string(), theme.text_dim)), COMMANDS_WORDS, field, acts) {
            Item::Row(row) => Item::Row(super::Row { detail_name: Some(names.line), ..row }),
            other => other,
        }
    }

    /// What was typed is the command; nothing typed is no command.
    pub(super) fn use_worktree_command(&mut self, which: Which, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.worktree_field(which).read(cx).text().trim().to_string();
        window.focus(&self.focus, cx);
        self.pick(
            match which {
                Which::Made => Pick::WorktreeMadeCommand(typed),
                Which::Removed => Pick::WorktreeRemovedCommand(typed),
            },
            cx,
        );
    }

    /// Back to no command: the field is emptied and the key goes.
    pub(super) fn clear_worktree_command(&mut self, which: Which, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.worktree_field(which).clone();
        field.update(cx, |field, cx| field.clear(window, cx));
        window.focus(&self.focus, cx);
        self.pick(
            match which {
                Which::Made => Pick::WorktreeMadeCommand(String::new()),
                Which::Removed => Pick::WorktreeRemovedCommand(String::new()),
            },
            cx,
        );
    }

    /// Whether the keyboard is in one of the two fields.
    pub(super) fn worktree_commands_has_keyboard(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.worktree_commands.fields().into_iter().any(|field| field.read(cx).focus.is_focused(window))
    }

    /// Enter in a field writes what is typed in it.
    pub(super) fn worktree_commands_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for which in [Which::Made, Which::Removed] {
            if self.worktree_field(which).read(cx).focus.is_focused(window) {
                self.use_worktree_command(which, window, cx);
                return;
            }
        }
    }

    /// What the two commands say, for a script and a test: none, or the command as the file says it.
    pub(super) fn worktree_commands_describe(&self) -> String {
        let say = |which: Which, title: &str| match self.worktree_command_saved(which) {
            Some(command) => format!("  worktrees: {title} runs {command}\n"),
            None => format!("  worktrees: {title} runs nothing\n"),
        };
        format!("{}{}", say(Which::Made, "when made"), say(Which::Removed, "before removed"))
    }

    /// Types into the field of a command, in place of what was there. Only the window tests type into them: no script step names these fields, so it is not built into
    /// the app (a method nobody calls there is a fault of `clippy -D warnings`).
    #[cfg(all(test, feature = "offscreen"))]
    pub(in crate::settings_ui) fn type_worktree_command(&mut self, which: Which, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.worktree_field(which).clone();
        field.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(text, window, cx);
        });
    }
}
