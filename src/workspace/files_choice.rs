//! Picking several files in the Files panel to hand their names to an agent together, and making a new file there.
//!
//! What the panel keeps for them is in `Card` (`chosen`, `new_file`). This draws the bar that offers to send the files that
//! are picked, the button of the new file and the line it is named in, and does what they ask where the window can be asked: the
//! agent that takes the names, the folder that the file is made in.

use super::card::small_button;
use super::*;
use std::path::Component;

/// The line in which the name of a new file is typed, and why the last name that was typed was refused.
pub(super) struct NewFile {
    pub(super) field: Entity<Field>,
    pub(super) trouble: Option<String>,
}

/// The files that are picked once `path` is clicked with the secondary key (⌘, or Ctrl elsewhere): it joins them, or leaves
/// them when it was one of them. They stay in the order they were picked in, which is the order their names go on the line.
fn toggled(chosen: &[PathBuf], path: &Path) -> Vec<PathBuf> {
    if chosen.iter().any(|known| known == path) {
        chosen.iter().filter(|known| known.as_path() != path).cloned().collect()
    } else {
        let mut next = chosen.to_vec();
        next.push(path.to_path_buf());
        next
    }
}

/// What the button of the bar says: how many files it sends.
fn send_words(count: usize) -> String {
    format!("Send {count} file{} to Agent", if count == 1 { "" } else { "s" })
}

/// Where a file that is named in the panel is made, or why it cannot be. The name is from the folder of the project, with the
/// folders it is in when it has them (`src/notes.md`); it may not leave the project, nor name a folder, nor a file that is
/// there already.
fn new_file_path(root: &Path, typed: &str) -> Result<PathBuf, String> {
    let name = typed.trim();
    if name.is_empty() {
        return Err("Type a name for the file".to_string());
    }
    if name.chars().any(char::is_control) {
        return Err("A name has no control characters in it".to_string());
    }
    if name.ends_with('/') {
        return Err("That names a folder: add the name of the file".to_string());
    }
    let named = Path::new(name);
    if named.is_absolute() || name == "~" || name.starts_with("~/") {
        return Err("Name it from the folder of the project".to_string());
    }
    let mut path = root.to_path_buf();
    for part in named.components() {
        match part {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            _ => return Err("The file has to stay inside the project".to_string()),
        }
    }
    if path == root {
        return Err("Type a name for the file".to_string());
    }
    if path.symlink_metadata().is_ok() {
        return Err("There is something with that name already".to_string());
    }
    Ok(path)
}

/// Makes the file, empty, and the folders it is in that are not there yet. The first folder on the way that is there decides
/// where the file would land, links followed, and it has to be in the project; and a name that was taken in the meantime is
/// not written over (`create_new` refuses it).
fn make_file(root: &Path, path: &Path) -> Result<(), String> {
    let parent = path.parent().ok_or_else(|| "There is no folder to make it in".to_string())?;
    let mut here = parent;
    while !here.exists() {
        here = here.parent().ok_or_else(|| "There is no folder to make it in".to_string())?;
    }
    let inside = match (root.canonicalize(), here.canonicalize()) {
        (Ok(root), Ok(here)) => here.starts_with(root),
        _ => false,
    };
    if !inside {
        return Err("That folder leads out of the project".to_string());
    }
    std::fs::create_dir_all(parent).map_err(|error| format!("Could not make the folder: {error}"))?;
    std::fs::OpenOptions::new().write(true).create_new(true).open(path).map(drop).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            "There is something with that name already".to_string()
        } else {
            format!("Could not make the file: {error}")
        }
    })
}

impl Workspace {
    // ---- the files that are picked -----------------------------------------------------------

    /// The files that are picked in the project that is shown: what was picked in another project is not offered.
    pub(super) fn files_chosen(&self) -> Vec<PathBuf> {
        let Some(tree) = self.files.tree.as_ref() else { return Vec::new() };
        self.files.card.chosen.iter().filter(|path| path.starts_with(tree.root())).cloned().collect()
    }

    /// A file was clicked with the secondary key: it is picked to be sent with others, or let go.
    pub(super) fn file_chosen(&mut self, path: &Path, cx: &mut Context<Self>) {
        let here = self.files_chosen();
        self.files.card.chosen = toggled(&here, path);
        cx.notify();
    }

    /// Nothing is picked any more.
    pub(super) fn choice_clear(&mut self, cx: &mut Context<Self>) {
        if !self.files.card.chosen.is_empty() {
            self.files.card.chosen.clear();
            cx.notify();
        }
    }

    /// The names of the files that are picked go on the line of the agent, as `@a @b `: the one the keyboard is in, the only
    /// one there is, or one that is picked from a list. With no agent they go on the line of the pane in front, as a shell is
    /// told them. What was picked is let go of once it is sent.
    pub(super) fn choice_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.files_chosen();
        if chosen.is_empty() {
            return;
        }
        let (who, _) = self.who(cx);
        let sent = if who == Who::Nobody {
            self.mention_paths(&chosen, window, cx)
        } else {
            let base = self.current_directory(cx).unwrap_or_default();
            self.send_to_agent(Send::Ask(files::mentions(&chosen, &base, true)), window, cx)
        };
        if sent {
            self.files.card.chosen.clear();
        }
        cx.notify();
    }

    /// `mention_path` for several files: their names on the line of the pane the keyboard is in, a space after the last, and
    /// the keyboard back there. Whether a pane took them.
    fn mention_paths(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) -> bool {
        let base = self.current_directory(cx).unwrap_or_default();
        let text = format!("{} ", files::mentions(paths, &base, self.focused_runs_agent(cx)));
        let chat = self.focused_pane().filter(|pane| pane.shows_chat()).and_then(|pane| pane.chat.clone());
        let taken = if let Some(chat) = chat {
            chat.update(cx, |chat, cx| chat.add_text(&text, window, cx));
            true
        } else {
            self.paste_into_focused(&text, cx)
        };
        if taken {
            self.focus_current(window, cx);
        }
        taken
    }

    /// The bar under the files while some are picked: one button that sends them all to the agent, and one that lets them go.
    pub(super) fn choice_bar(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let count = self.files_chosen().len();
        if count == 0 {
            return None;
        }
        let theme = self.theme;
        Some(
            div()
                .id("files-choice")
                .flex_none()
                .mx(px(8.0))
                .mb(px(6.0))
                .p(px(4.0))
                .flex()
                .items_center()
                .gap(px(6.0))
                .rounded_full()
                .bg(theme.card)
                .border_1()
                .border_color(theme.accent.opacity(0.45))
                .shadow(soft_shadow(theme.card_shadow, 10.0))
                .child(probe::named(
                    small_button("files-send-agent", send_words(count), true, theme)
                        .flex_1()
                        .justify_center()
                        .tooltip(widgets::tip(
                            "Put their names on the line of the agent",
                            Some("Click files with \u{2318} held to pick more"),
                            None,
                            theme,
                        ))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.choice_send(window, cx))),
                    || "files-send-agent".to_string(),
                ))
                .child(probe::named(
                    round_button("files-choice-clear", assets::CLOSE, theme, 22.0)
                        .tooltip(widgets::tip("Let go of them", None, None, theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.choice_clear(cx))),
                    || "files-choice-clear".to_string(),
                ))
                .into_any_element(),
        )
    }

    // ---- a new file --------------------------------------------------------------------------

    /// The button in the foot of the files that makes a new file in the project. Not on another computer: what is over there is
    /// not made from here.
    pub(super) fn new_file_button(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if self.machine.is_some() || self.files.tree.is_none() {
            return None;
        }
        let theme = self.theme;
        let open = self.files.card.new_file.is_some();
        let tint = if open { theme.text } else { theme.text_dim };
        Some(
            probe::named(
                widgets::pill(
                    "files-new-file",
                    20.0,
                    widgets::Colours {
                        fill: if open { theme.pill_active } else { theme.chip },
                        text: tint,
                        hover: theme.pill_hover,
                        press: theme.pill_active,
                    },
                )
                .px(px(8.0))
                .text_size(px(11.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .child(glyph(assets::PLUS, controls::ICON_SMALL, tint))
                .child("New File")
                .tooltip(widgets::tip("Make a new file in this project", Some("Name it from the project folder: src/notes.md"), None, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.new_file_open(window, cx))),
                || "files-new-file".to_string(),
            )
            .into_any_element(),
        )
    }

    /// The line where the name of the new file is typed, under the files, with why a name was refused when one was.
    pub(super) fn new_file_row(&self, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let open = self.files.card.new_file.as_ref()?;
        let theme = self.theme;
        let focused = open.field.read(cx).focus.is_focused(window);
        Some(
            div()
                .flex_none()
                .mx(px(10.0))
                .mb(px(6.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(probe::named(
                    div()
                        .id("files-new-name")
                        .h(px(28.0))
                        .px(px(9.0))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .rounded(px(widgets::RADIUS))
                        .bg(theme.chip)
                        .border_1()
                        .border_color(if open.trouble.is_some() {
                            theme.danger
                        } else if focused {
                            theme.accent
                        } else {
                            gpui_kit::transparent_black()
                        })
                        .child(glyph(assets::FILE, controls::ICON, theme.text_dim))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.new_file_key(event, window, cx)))
                                .child(open.field.clone()),
                        ),
                    || "files-new-name".to_string(),
                ))
                .children(open.trouble.as_ref().map(|trouble| {
                    probe::named(
                        div().px(px(4.0)).text_size(px(11.0)).text_color(theme.danger).child(SharedString::from(trouble.clone())),
                        || "files-new-trouble".to_string(),
                    )
                }))
                .into_any_element(),
        )
    }

    /// The button of the new file was clicked: the line for its name opens with the keyboard in it, or is put away.
    pub(super) fn new_file_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() || self.files.tree.is_none() {
            return;
        }
        if self.files.card.new_file.is_some() {
            self.new_file_close(window, cx);
            return;
        }
        let theme = self.theme;
        let field = cx.new(|cx| Field::new("Name it, like src/notes.md", theme, 12.5, window, cx));
        // A refusal is about the name that was typed: it goes when another is.
        cx.subscribe_in(&field, window, |this, _, _: &FieldEvent, _, cx| {
            if let Some(open) = this.files.card.new_file.as_mut() {
                open.trouble = None;
            }
            cx.notify();
        })
        .detach();
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.files.card.new_file = Some(NewFile { field, trouble: None });
        cx.notify();
    }

    /// The line for the name is put away, and the keyboard goes back to the pane.
    pub(super) fn new_file_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.new_file.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// A key in the line for the name that is not for the text: Enter makes the file, and Esc puts the line away.
    pub(super) fn new_file_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => self.new_file_close(window, cx),
            "enter" => self.new_file_make(window, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// The file is made from the name that was typed, in the project of the files. It is shown in its place, and picked, so that
    /// the bar offers to send it to the agent (to write in); a name that cannot be made says why under the line.
    fn new_file_make(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else { return };
        let Some(typed) = self.files.card.new_file.as_ref().map(|open| open.field.read(cx).text().to_string()) else { return };
        let made = new_file_path(&root, &typed).and_then(|path| make_file(&root, &path).map(|()| path));
        match made {
            Err(trouble) => {
                if let Some(open) = self.files.card.new_file.as_mut() {
                    open.trouble = Some(trouble);
                }
            }
            Ok(path) => {
                // The list that shows only what has changed would not show it until git has looked.
                self.files.changed_only = false;
                if let Some(tree) = self.files.tree.as_mut() {
                    tree.reveal(&path);
                    tree.refresh();
                }
                if let Some(line) = self.files.tree.as_ref().and_then(|tree| tree.line_of(&path)) {
                    self.scroll_files_to(line, cx);
                }
                self.files.card.chosen = vec![path];
                self.files.card.new_file = None;
                self.focus_current(window, cx);
            }
        }
        cx.notify();
    }

    /// What the panel says of the files that are picked and of the new file, in words, for the harness.
    pub(super) fn choice_describe(&self, out: &mut String) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let chosen = self.files_chosen();
        if !chosen.is_empty() {
            let told: Vec<String> =
                chosen.iter().map(|path| path.strip_prefix(tree.root()).unwrap_or(path).to_string_lossy().into_owned()).collect();
            out.push_str(&format!("files picked: {}: {}\n", chosen.len(), told.join(", ")));
        }
        if let Some(open) = &self.files.card.new_file {
            match &open.trouble {
                Some(trouble) => out.push_str(&format!("new file: naming, refused: {trouble}\n")),
                None => out.push_str("new file: naming\n"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(|name| PathBuf::from(format!("/work/app/{name}"))).collect()
    }

    #[test]
    fn a_click_with_the_secondary_key_picks_a_file_and_a_second_one_lets_it_go_and_the_order_is_kept() {
        let none: Vec<PathBuf> = Vec::new();
        let one = toggled(&none, Path::new("/work/app/a.rs"));
        assert_eq!(one, paths(&["a.rs"]));
        let two = toggled(&one, Path::new("/work/app/b.rs"));
        let three = toggled(&two, Path::new("/work/app/c.rs"));
        assert_eq!(three, paths(&["a.rs", "b.rs", "c.rs"]));
        // The one in the middle goes, and the others keep their places.
        assert_eq!(toggled(&three, Path::new("/work/app/b.rs")), paths(&["a.rs", "c.rs"]));
        // A file that was let go and is picked again goes last: it is the last that was picked.
        assert_eq!(toggled(&toggled(&three, Path::new("/work/app/a.rs")), Path::new("/work/app/a.rs")), paths(&["b.rs", "c.rs", "a.rs"]));
        assert!(toggled(&one, Path::new("/work/app/a.rs")).is_empty());
    }

    #[test]
    fn the_button_of_the_bar_says_how_many_files_it_sends() {
        assert_eq!(send_words(1), "Send 1 file to Agent");
        assert_eq!(send_words(2), "Send 2 files to Agent");
        assert_eq!(send_words(12), "Send 12 files to Agent");
    }

    #[test]
    fn a_new_file_is_named_from_the_folder_of_the_project_and_stays_inside_it() {
        let root = std::env::temp_dir().join(format!("cursio-new-file-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/taken.rs"), "").unwrap();
        let path = |typed: &str| new_file_path(&root, typed);
        assert_eq!(path("notes.md"), Ok(root.join("notes.md")));
        assert_eq!(path("  notes.md  "), Ok(root.join("notes.md")), "the blanks around a name are not part of it");
        assert_eq!(path("src/new.rs"), Ok(root.join("src/new.rs")));
        assert_eq!(path("docs/deep/er/page.md"), Ok(root.join("docs/deep/er/page.md")), "folders that are not there yet are made later");
        assert_eq!(path("./here.txt"), Ok(root.join("here.txt")));
        assert_eq!(path("my notes.md"), Ok(root.join("my notes.md")));
        // What is not a name, or not a file.
        for refused in ["", "   ", ".", "./", "src/", "docs/"] {
            assert!(path(refused).is_err(), "{refused:?}");
        }
        // What would leave the project: a way up, from the root of the disk, or from the home folder.
        for out in ["../x.rs", "src/../../x.rs", "src/..", "/etc/x", "~", "~/x.rs"] {
            assert!(path(out).is_err(), "{out:?}");
        }
        // A control character in a name would reach the disk as part of it.
        assert!(path("a\nb.rs").is_err());
        assert!(path("a\u{7f}b.rs").is_err());
        // What is there already, a file or a folder, is not made again.
        assert!(path("src/taken.rs").unwrap_err().contains("already"));
        assert!(path("src").unwrap_err().contains("already"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_is_made_with_the_folders_it_is_in_and_what_is_there_is_not_written_over() {
        let root = std::env::temp_dir().join(format!("cursio-new-file-make-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = new_file_path(&root, "docs/deep/page.md").unwrap();
        assert_eq!(make_file(&root, &path), Ok(()));
        assert!(path.is_file());
        assert_eq!(std::fs::read(&path).unwrap(), Vec::<u8>::new(), "it is made empty");
        // The same name once more: refused, and what was in the file stays.
        std::fs::write(&path, "kept").unwrap();
        assert!(make_file(&root, &path).unwrap_err().contains("already"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "kept");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_project_that_leads_out_of_it_is_not_a_way_to_make_a_file_outside() {
        let base = std::env::temp_dir().join(format!("cursio-new-file-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (root, outside) = (base.join("project"), base.join("outside"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("out")).unwrap();
        let path = new_file_path(&root, "out/sub/x.txt").unwrap();
        assert!(make_file(&root, &path).unwrap_err().contains("out of the project"));
        assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0, "nothing was made on the other side of the link");
        // A link that stays inside is fine.
        std::fs::create_dir_all(root.join("real")).unwrap();
        std::os::unix::fs::symlink(root.join("real"), root.join("alias")).unwrap();
        let inside = new_file_path(&root, "alias/y.txt").unwrap();
        assert_eq!(make_file(&root, &inside), Ok(()));
        assert!(root.join("real/y.txt").is_file());
        let _ = std::fs::remove_dir_all(&base);
    }
}
