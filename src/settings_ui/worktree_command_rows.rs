//! The two commands of a Worktree, at the end of the Worktrees rows of the Projects page (`worktree_made_command`, `worktree_removed_command`): the one that
//! runs in a new Worktree once it is made, after the project's own setup, and the one that runs in a Worktree just before it is taken away (by Archive task, Remove
//! worktree, `cursio worktree archive` or the clean-up). Each is a field with `Use` and `Reset` and, once a command is set, one quiet line under it that says what it does. What is typed is written as it is, trimmed
//! (`Pick::WorktreeMadeCommand`, `Pick::WorktreeRemovedCommand`); nothing typed takes the key out, which is no command, and what a Worktree always did.
//! What runs it, in which folder and for how long is `worktree::run_own`; the window that calls it is `workspace/isolation.rs` and `workspace/tasks.rs`.

use super::*;
use crate::config_edit::Pick;

/// The title of the card of the two rows, and the words that find them.
pub(super) const COMMANDS_TITLE: &str = tr_const!("Commands of a Worktree");
pub(super) const COMMANDS_WORDS: &str =
    "worktree worktrees command commands run made new task setup install start remove removed archive delete clean stop before after";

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
            let mut field = Field::new(tr!("A command, like docker compose down"), theme, 13.0, window, cx);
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
    fn title(self) -> &'static str {
        match self {
            Which::Made => tr!("Command for a new Worktree"),
            Which::Removed => tr!("Command before a Worktree is removed"),
        }
    }

    /// What is told of the command under its field: when a command is set, when it runs and what a failure of it does. An empty field says nothing: its placeholder shows what to type, and
    /// that nothing runs is what empty means.
    fn says(self, set: bool) -> &'static str {
        match (self, set) {
            (_, false) => "",
            (Which::Made, true) => tr!("Runs in each new Worktree, after the project's own setup. The Worktree is kept if it does not end well."),
            (Which::Removed, true) => tr!("Runs in the Worktree just before it is taken away, by you or by the clean-up. It is taken away if the command does not end well."),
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
    /// The card: the two commands, one over the other.
    pub(super) fn worktree_commands_card(&self, window: &Window, cx: &mut Context<Self>) -> Item {
        let body = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(controls::MD))
            .child(self.worktree_command_line(Which::Made, window, cx))
            .child(self.worktree_command_line(Which::Removed, window, cx));
        Item::Card { label: COMMANDS_TITLE, #[cfg(test)] words: COMMANDS_WORDS, body: body.into_any_element() }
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

    /// One command: its title over its field with `Use` and `Reset`, and, once a command is set, one quiet line under them.
    fn worktree_command_line(&self, which: Which, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let names = which.names();
        let field = self.text_box(names.field, self.worktree_field(which), false, window, cx);
        let buttons = vec![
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
        let says = which.says(self.worktree_command_saved(which).is_some()).to_string();
        named(self.agent_page_field_column(which.title(), field, buttons, says), move || names.line.to_string()).into_any_element()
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
