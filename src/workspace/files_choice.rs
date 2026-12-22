//! Picking several files in the Files panel to hand their names to an agent together, and making a new file or folder there.
//!
//! What the panel keeps for them is in `Card` (`chosen`, `anchor`, `new_entry`). This draws the bar that offers to add the files
//! that are picked to a prompt, the buttons that make something new and the line it is named in, and does what they ask where the window can be
//! asked: the agent that takes the names, the folder that the new file or folder is made in.

use super::card::small_button;
use crate::design::{Surface as _, Tone};
use super::*;
use std::collections::{HashMap, HashSet};
use std::path::Component;
use crate::design::{Form, Shaped};

/// What the line in the foot of the files makes when Enter is pressed in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Make {
    File,
    Folder,
}

impl Make {
    /// What it makes, in a word.
    fn word(self) -> &'static str {
        match self {
            Make::File => "file",
            Make::Folder => "folder",
        }
    }

    /// What the empty line says: an example of a name.
    fn example(self) -> &'static str {
        match self {
            Make::File => tr!("Name it, like src/notes.md"),
            Make::Folder => tr!("Name it, like src/utils"),
        }
    }
}

/// The line in which the name of a new file or folder is typed, what it makes, and why the last name that was typed was refused.
pub(super) struct NewEntry {
    pub(super) field: Entity<Field>,
    pub(super) trouble: Option<String>,
    pub(super) make: Make,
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

/// The files that are picked once `to` is clicked with Shift held: those that were, and then the files of `shown` from `anchor` to
/// `to`, both included, whichever of the two is higher, in the order they are listed in (which is the order their names go on the
/// line, wherever the range was dragged from). A range only adds: a file that is picked stays picked, and the one click does not
/// let go of what the others picked. With no `anchor` among `shown` (nothing was clicked yet, or it is in a folder that is shut now)
/// the range is `to` alone.
fn ranged(chosen: &[PathBuf], shown: &[PathBuf], anchor: Option<&Path>, to: &Path) -> Vec<PathBuf> {
    let at = |path: &Path| shown.iter().position(|file| file == path);
    let alone = [to.to_path_buf()];
    let run: &[PathBuf] = match (anchor.and_then(at), at(to)) {
        (Some(from), Some(until)) => &shown[from.min(until)..=from.max(until)],
        _ => &alone,
    };
    // A set, for a range over the whole of a long list: a look through what is picked for each file of it would be a square.
    let mut have: HashSet<&Path> = chosen.iter().map(PathBuf::as_path).collect();
    let mut next = chosen.to_vec();
    for file in run {
        if have.insert(file.as_path()) {
            next.push(file.clone());
        }
    }
    next
}

/// The files among the rows of the tree, in the order the rows stand in. A folder is not a file to pick, and what stands for more
/// than is listed, or for what has not come yet, is neither.
fn files_in(rows: &[files::Row]) -> Vec<PathBuf> {
    rows.iter()
        .filter_map(|row| match row {
            files::Row::Item { entry, .. } if !entry.dir => Some(entry.path.clone()),
            _ => None,
        })
        .collect()
}

/// The files among `picked` that are not on the disk any more: a name that is no file of its folder now, or a folder above it that is gone. A reading of the open folders asks it of what was picked when
/// it began, as a move to the Trash does of what it moved, so that the bar does not offer the name of a file that another program renamed or removed. A file that cannot be asked about (a folder that is shut
/// to this person, a disk that does not answer) is not said to be gone. It is asked of the disk, so it is not for the thread that draws the window.
pub(super) fn gone_among(picked: Vec<PathBuf>) -> HashSet<PathBuf> {
    picked.into_iter().filter(|path| path.symlink_metadata().is_err_and(|error| matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory))).collect()
}

/// The files among `picked` that are gone from another computer: one that sits in a folder which has just said what it has (`read`: each folder that answered, with what it said), to its end, and does not name it, and that the
/// computer says is not on its disk (`absent`: what it said in the same asking as the folders (`Question::Gone`), and not what the tree holds of an asking before, which may be older than they are). What a folder says is no proof of
/// that alone: it leaves out what the ignore files leave out, so a file whose line was added since it was picked is not in it and is still there, and a folder that could not be opened is told as one with nothing in it. What git says of a
/// file is none either: it says "deleted" of one that was only taken out of the index, and says nothing of one that it never knew. A folder that said nothing (it is shut in the tree, or it did not answer), one whose names stop short
/// of its end (`Listing::more`: a file that is back may be past them) and one that says it could not be opened (`Listing::shut`) tell nothing either, so what is picked there stays picked. It is what `gone_among` is for a computer that
/// cannot be asked of one file at a time: nothing here asks a disk.
pub(super) fn gone_from_far<'a, 'b>(
    picked: &[PathBuf],
    read: impl IntoIterator<Item = (&'a Path, &'b crate::disk::Listing)>,
    absent: impl Fn(&Path) -> bool,
) -> HashSet<PathBuf> {
    let mut gone = HashSet::new();
    if picked.is_empty() {
        return gone;
    }
    // What is picked, by the folder it is in: each folder that answered is looked at once with what is picked in it, and not once for every pick.
    let mut sitting: HashMap<&Path, Vec<&Path>> = HashMap::new();
    for file in picked {
        if let Some(folder) = file.parent() {
            sitting.entry(folder).or_default().push(file.as_path());
        }
    }
    for (folder, listing) in read {
        if listing.more > 0 || listing.shut.is_some() {
            continue;
        }
        let Some(files) = sitting.get(folder) else { continue };
        let named: HashSet<&Path> = listing.entries.iter().map(|entry| entry.path.as_path()).collect();
        gone.extend(files.iter().filter(|file| !named.contains(**file) && absent(**file)).map(|file| file.to_path_buf()));
    }
    gone
}

/// How long what the other computer says of the files that are picked may be on its way, from the folders being asked to the last answer being in, for it to let a pick go: its word is of some moment in that time, and a file that was
/// made again after it is no longer gone. A slow asking has the longest time for that, so it lets nothing go, and the next reading, which is soon, asks again.
pub(super) const FRESH_FOR: std::time::Duration = std::time::Duration::from_secs(3);

/// The files among `picked` that the other computer is asked to look for on its disk (`Question::Gone`) in the same breath as the folders `dirs`: those that sit in one of them, since only then can a pick be let go of
/// (`gone_from_far`), by their paths from the root of the project as git spells them, in the order they were picked in, and no more than it looks at (`far::MOST_GONE`): what is past them stays picked. A file that is not in the project
/// is not asked about.
pub(super) fn names_to_look_for(root: &Path, picked: &[PathBuf], dirs: &[PathBuf]) -> Vec<String> {
    picked
        .iter()
        .filter(|file| file.parent().is_some_and(|folder| dirs.iter().any(|dir| dir.as_path() == folder)))
        .filter_map(|file| file.strip_prefix(root).ok().map(crate::os_fs::git_name))
        .take(far::MOST_GONE)
        .collect()
}

/// What the other computer is asked in one reading of the project at `root`: what each of the folders `dirs` has, the branch, and, last and only when a file among `picked` sits in one of those folders, which of those files are not on
/// its disk (`Question::Gone`). The answer to that one comes after the branch's (`Workspace::far_read`).
pub(super) fn far_questions(root: &Path, dirs: &[PathBuf], picked: &[PathBuf]) -> Vec<Question> {
    let mut questions: Vec<Question> = dirs.iter().map(|dir| Question::List { dir: far::text_of(dir) }).collect();
    questions.push(Question::Branch { root: far::text_of(root) });
    let names = names_to_look_for(root, picked, dirs);
    if !names.is_empty() {
        questions.push(Question::Gone { root: far::text_of(root), names });
    }
    questions
}

/// The key that is held to pick more files: the library's secondary key (`Modifiers::secondary`, which the list reads), as the keys of the system say it: Command on a Mac and Control on a PC.
fn pick_more_key() -> String {
    crate::keymap::chord::Mods::secondary(crate::keymap::windows::windows_keys()).glyphs()
}

/// What the button of the bar says: how many files it adds to a prompt (nothing is sent: the person adds the question and sends it).
fn send_words(count: usize) -> String {
    // The one name of the act (`card::ADD_TO_PROMPT`), with how many files it adds in the middle of it.
    tr_n!(count, "Add {files} file to prompt", "Add {files} files to prompt", files = crate::diff::thousands(count))
}

/// Where a file or folder that is named in the panel is made, or why it cannot be. The name is from the folder of the project, with
/// the folders it is in when it has them (`src/notes.md`); it may not leave the project, nor be taken, and a file may not be named
/// as a folder is (with a slash at its end). A folder may be, which is how a folder is usually told. On Windows a name is refused that the system would keep as another one or as no
/// file at all, and the words say why (`files::names::why_not`, the same that the plan's Save to file reads): a colon in it, a name of a device, or a dot or a blank at the end of any part of it.
fn new_path(root: &Path, typed: &str, make: Make) -> Result<PathBuf, String> {
    let name = typed.trim();
    if name.is_empty() {
        return Err(type_a_name(make));
    }
    if name.chars().any(char::is_control) {
        return Err(tr!("A name has no control characters in it").to_string());
    }
    if Path::new(name).is_absolute() || name == "~" || crate::os_paths::tilde_below(name).is_some() {
        return Err(tr!("Name it from the folder of the project").to_string());
    }
    let name = match make {
        Make::File if name.ends_with(crate::os_paths::separators()) => return Err(tr!("That names a folder: add the name of the file").to_string()),
        Make::File => name,
        Make::Folder => name.trim_end_matches(crate::os_paths::separators()),
    };
    let mut path = root.to_path_buf();
    for part in Path::new(name).components() {
        match part {
            Component::Normal(part) => {
                if let Some(why) = crate::files::names::why_not(&part.to_string_lossy()) {
                    return Err(not_made(make, &why));
                }
                path.push(part)
            }
            Component::CurDir => {}
            _ => return Err(must_stay_inside(make)),
        }
    }
    if path == root {
        return Err(type_a_name(make));
    }
    if path.symlink_metadata().is_ok() {
        return Err(tr!("There is something with that name already").to_string());
    }
    Ok(path)
}

/// The three lines that name a file or a folder, each a whole sentence for the one and for the other, so that a language is free to
/// say the noun in the case its sentence needs.
fn type_a_name(make: Make) -> String {
    match make {
        Make::File => tr!("Type a name for the file").to_string(),
        Make::Folder => tr!("Type a name for the folder").to_string(),
    }
}

fn must_stay_inside(make: Make) -> String {
    match make {
        Make::File => tr!("The file has to stay inside the project").to_string(),
        Make::Folder => tr!("The folder has to stay inside the project").to_string(),
    }
}

fn not_made(make: Make, why: &str) -> String {
    match make {
        Make::File => tr_f!("The file was not made: {why}", why = why),
        Make::Folder => tr_f!("The folder was not made: {why}", why = why),
    }
}

/// The folder that `path` is made in, when it may be made there. The first folder on the way that is there decides where it would
/// land, links followed, and it has to be in the project: a link in the project that leads out of it is no way to make something
/// outside.
fn folder_inside<'a>(root: &Path, path: &'a Path) -> Result<&'a Path, String> {
    let parent = path.parent().ok_or_else(|| tr!("There is no folder to make it in").to_string())?;
    let mut here = parent;
    while !here.exists() {
        here = here.parent().ok_or_else(|| tr!("There is no folder to make it in").to_string())?;
    }
    let inside = match (crate::os_fs::canonical(root), crate::os_fs::canonical(here)) {
        (Ok(root), Ok(here)) => crate::os_fs::is_within(&here, &root),
        _ => false,
    };
    if inside { Ok(parent) } else { Err(tr!("That folder leads out of the project").to_string()) }
}

/// Makes the file, empty, or the folder, and the folders it is in that are not there yet. A name that was taken in the meantime is
/// not written over: `create_new` and `create_dir` refuse it.
fn make_entry(root: &Path, path: &Path, make: Make) -> Result<(), String> {
    let parent = folder_inside(root, path)?;
    std::fs::create_dir_all(parent).map_err(|error| not_made(Make::Folder, &crate::io_words::why_at(parent, &error)))?;
    let made = match make {
        Make::File => std::fs::OpenOptions::new().write(true).create_new(true).open(path).map(drop),
        Make::Folder => std::fs::create_dir(path),
    };
    made.map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            tr!("There is something with that name already").to_string()
        } else {
            not_made(make, &crate::io_words::why_at(path, &error))
        }
    })
}

/// `new_path` and `make_entry` as the disk answers them: asked on a thread of its own and waited for a moment (`stuck_disk::PATIENCE_ASKED`), so that a project on a mount that does not answer is told
/// to be one that does not, and holds no press of Enter. None when the disk did not answer; what was asked of it may still be done when it does.
fn made_within(root: &Path, typed: &str, make: Make) -> Option<Result<PathBuf, String>> {
    let (root_asked, typed_asked) = (root.to_path_buf(), typed.to_string());
    crate::stuck_disk::within(root, crate::stuck_disk::PATIENCE_ASKED, move || {
        new_path(&root_asked, &typed_asked, make).and_then(|path| make_entry(&root_asked, &path, make).map(|()| path))
    })
}

/// What the harness is told of the line that names something new: what it makes, and why the last name was refused.
fn naming_said(make: Make, trouble: Option<&str>) -> String {
    match trouble {
        Some(trouble) => format!("new {}: naming, refused: {trouble}\n", make.word()),
        None => format!("new {}: naming\n", make.word()),
    }
}

impl Workspace {
    // ---- the files that are picked -----------------------------------------------------------

    /// The files that are picked in the project that is shown: what was picked in another project is not offered.
    pub(super) fn files_chosen(&self) -> Vec<PathBuf> {
        let Some(tree) = self.files.tree.as_ref() else { return Vec::new() };
        self.files.card.chosen.iter().filter(|path| path.starts_with(tree.root())).cloned().collect()
    }

    /// The files that the panel lists now, in the order they are listed in: what was found for what was typed, or the rows of the tree
    /// (only the files that have changed, when it lists those).
    fn files_shown(&self, cx: &gpui_kit::App) -> Vec<PathBuf> {
        let Some(tree) = self.files.tree.as_ref() else { return Vec::new() };
        if !self.files_query(cx).is_empty() {
            let Some(index) = self.files.index.as_ref() else { return Vec::new() };
            return self.files.found.iter().filter_map(|at| index.files.get(*at)).map(|relative| tree.root().join(relative)).collect();
        }
        let only = self.files.changed_only && tree.changed() > 0;
        files_in(&if only { tree.changed_rows() } else { tree.rows() })
    }

    /// A file was clicked to be read: a range with Shift held begins from it.
    pub(super) fn file_anchored(&mut self, path: &Path) {
        self.files.card.anchor = Some(path.to_path_buf());
    }

    /// A file was clicked with the secondary key: it is picked to be added to a prompt with others, or let go. A range begins from it.
    pub(super) fn file_chosen(&mut self, path: &Path, cx: &mut Context<Self>) {
        let here = self.files_chosen();
        self.files.card.chosen = toggled(&here, path);
        self.file_anchored(path);
        cx.notify();
    }

    /// A file was clicked with Shift held: it is picked, with the files between it and the one that was clicked last, as they are
    /// listed. The next range goes on from it.
    pub(super) fn file_ranged(&mut self, path: &Path, cx: &mut Context<Self>) {
        let shown = self.files_shown(cx);
        let here = self.files_chosen();
        self.files.card.chosen = ranged(&here, &shown, self.files.card.anchor.as_deref(), path);
        self.file_anchored(path);
        cx.notify();
    }

    /// ⌘A on the tree: every file that it lists is picked, in the order the rows stand in (a folder is no file to pick). The anchor of a range stays where it was.
    pub(super) fn files_pick_all(&mut self, cx: &mut Context<Self>) {
        let shown = self.files_shown(cx);
        if shown.is_empty() {
            return;
        }
        self.files.card.chosen = shown;
        cx.notify();
    }

    /// Shift+End and Shift+Home on the tree: the files from the anchor to the last (or the first) file that is listed are picked, as a Shift-click picks a range. `picked` is the file
    /// that the pick stands on, which is where the range begins when nothing was clicked or chosen before. The anchor is kept, so that the next Shift+Home or Shift+End goes on from the same row.
    pub(super) fn files_pick_to_end(&mut self, picked: Option<PathBuf>, last: bool, cx: &mut Context<Self>) {
        let shown = self.files_shown(cx);
        let Some(to) = (if last { shown.last() } else { shown.first() }).cloned() else { return };
        let anchor = self.files.card.anchor.clone().filter(|anchor| shown.contains(anchor)).or(picked.filter(|file| shown.contains(file)));
        let here = self.files_chosen();
        self.files.card.chosen = ranged(&here, &shown, anchor.as_deref(), &to);
        self.files.card.anchor = anchor.or(Some(to));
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
    /// told them. What was picked is let go of once it is added.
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

    /// The bar under the files while some are picked: one button that adds them all to the prompt of an agent, and one that lets them go.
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
                .shaped(Form::Control)
                // It floats over the files: opaque, a shadow and no line.
                .tone(&theme, Tone::Floating)
                .child(probe::named(
                    small_button("files-send-agent", send_words(count), true, theme)
                        .flex_1()
                        .justify_center()
                        .tooltip(widgets::tip_rows_of(
                            vec![(SharedString::from(tr!("Add their names to the prompt")), None)],
                            Some(SharedString::from(tr_f!("Hold {key} to pick more, Shift for a run", key = pick_more_key()))),
                            theme,
                        ))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.choice_send(window, cx))),
                    || "files-send-agent".to_string(),
                ))
                .child(probe::named(
                    controls::icon_button("files-choice-clear", assets::CLOSE, theme)
                        .on(Tone::Floating)
                        .tooltip(widgets::tip(tr!("Let go of them"), None, None, theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.choice_clear(cx))),
                    || "files-choice-clear".to_string(),
                ))
                .into_any_element(),
        )
    }

    // ---- a new file or folder ----------------------------------------------------------------

    /// Whether the panel can make a file or a folder: here, in a project that has its files, and not on another computer, where what is over there is not made from here.
    pub(super) fn can_make(&self) -> bool {
        self.machine.is_none() && self.files.tree.is_some()
    }

    /// The line where the name of the new file or folder is typed, under the files, with why a name was refused when one was.
    pub(super) fn new_row(&self, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let open = self.files.card.new_entry.as_ref()?;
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
                    controls::field_well(
                        &theme,
                        if open.trouble.is_some() {
                            controls::FieldState::Refused
                        } else if focused {
                            controls::FieldState::Focused
                        } else {
                            controls::FieldState::Rest
                        },
                    )
                        .id("files-new-name")
                        .child(glyph(
                            match open.make {
                                Make::File => assets::FILE,
                                Make::Folder => assets::FOLDER,
                            },
                            controls::ICON,
                            theme.text_dim,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.new_key(event, window, cx)))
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

    /// A button that makes something was clicked: the line for its name opens with the keyboard in it, or is put away when it is
    /// open for the same thing. When it is open for the other, it stays, with what was typed in it, and makes this one.
    pub(super) fn new_open(&mut self, make: Make, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() || self.files.tree.is_none() {
            return;
        }
        match self.files.card.new_entry.as_ref().map(|open| open.make) {
            Some(now) if now == make => {
                self.new_close(window, cx);
                return;
            }
            Some(_) => {
                let Some(open) = self.files.card.new_entry.as_mut() else { return };
                // A refusal is about the name and what it was to make: it goes with a change of either.
                (open.make, open.trouble) = (make, None);
                let field = open.field.clone();
                field.update(cx, |field, cx| field.set_placeholder(make.example(), window, cx));
                let focus = field.read(cx).focus.clone();
                window.focus(&focus, cx);
                cx.notify();
                return;
            }
            None => {}
        }
        let theme = self.theme;
        let field = cx.new(|cx| Field::new(make.example(), theme, 12.5, window, cx));
        // A refusal is about the name that was typed: it goes when another is.
        cx.subscribe_in(&field, window, |this, _, _: &FieldEvent, _, cx| {
            if let Some(open) = this.files.card.new_entry.as_mut() {
                open.trouble = None;
            }
            cx.notify();
        })
        .detach();
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.files.card.new_entry = Some(NewEntry { field, trouble: None, make });
        cx.notify();
    }

    /// The line for the name is put away, and the keyboard goes back to the pane.
    pub(super) fn new_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.new_entry.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// A key in the line for the name that is not for the text: Enter makes what is named, and Esc puts the line away.
    pub(super) fn new_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => self.new_close(window, cx),
            "enter" => self.new_make(window, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// What is named is made, in the project of the files. It is shown in its place; a file is picked as well, so that the bar
    /// offers to add it to a prompt (to write in), and a folder is not (it is no file to add). A name that cannot be made says
    /// why under the line.
    fn new_make(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else { return };
        let Some((typed, make)) = self.files.card.new_entry.as_ref().map(|open| (open.field.read(cx).text().to_string(), open.make))
        else {
            return;
        };
        let made = made_within(&root, &typed, make)
            .unwrap_or_else(|| Err(tr_f!("{shown} is not answering.", shown = projects::shown(&root, crate::procinfo::home().as_deref()))));
        match made {
            Err(trouble) => {
                if let Some(open) = self.files.card.new_entry.as_mut() {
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
                if make == Make::File {
                    self.file_anchored(&path);
                    self.files.card.chosen = vec![path];
                }
                self.files.card.new_entry = None;
                self.focus_current(window, cx);
            }
        }
        cx.notify();
    }

    /// What the panel says of the files that are picked and of the new file or folder, in words, for the harness.
    pub(super) fn choice_describe(&self, out: &mut String) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let chosen = self.files_chosen();
        if !chosen.is_empty() {
            let told: Vec<String> =
                chosen.iter().map(|path| path.strip_prefix(tree.root()).unwrap_or(path).to_string_lossy().into_owned()).collect();
            out.push_str(&format!("files picked: {}: {}\n", chosen.len(), told.join(", ")));
        }
        if let Some(open) = &self.files.card.new_entry {
            out.push_str(&naming_said(open.make, open.trouble.as_deref()));
        }
    }
}

#[cfg(test)]
#[path = "files_choice/text_folding_tests.rs"]
mod text_folding_tests;

#[cfg(test)]
#[path = "files_choice/windows_names_tests.rs"]
mod windows_names_tests;

#[cfg(test)]
#[path = "files_choice/stuck_tests.rs"]
mod stuck_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(|name| PathBuf::from(format!("/work/app/{name}"))).collect()
    }

    #[test]
    fn a_file_or_folder_that_the_disk_will_not_make_says_why_in_plain_words() {
        let root = std::env::temp_dir().join(format!("cursio-make-entry-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        // A name that is longer than any disk takes is told in the same words on every system: a Unix gives it a number of its own (`ENAMETOOLONG`, which was told as the system's `File name too long`
        // before it had words here), and Windows gives it no kind of its own (error 123), so the path says it.
        let long = "n".repeat(300);
        let words = "the name is too long";
        assert_eq!(make_entry(&root, &root.join(&long), Make::File), Err(format!("The file was not made: {words}")));
        assert_eq!(make_entry(&root, &root.join(&long), Make::Folder), Err(format!("The folder was not made: {words}")));
        // A file where the folders have to be made.
        std::fs::write(root.join("in-the-way"), "x").unwrap();
        let said = make_entry(&root, &root.join("in-the-way").join("a").join("b.rs"), Make::File);
        assert_eq!(said, Err("The folder was not made: part of the path is not a folder".to_string()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[cfg(windows)]
    fn a_windows_name_with_a_backslash_at_its_end_names_a_folder_and_is_not_made_a_file() {
        let root = Path::new(r"C:\cursio-no-such-project\app");
        assert_eq!(new_path(root, r"docs\", Make::File), Err("That names a folder: add the name of the file".to_string()));
        assert_eq!(new_path(root, "docs/", Make::File), Err("That names a folder: add the name of the file".to_string()));
        assert_eq!(new_path(root, r"docs\", Make::Folder), Ok(root.join("docs")));
        assert_eq!(new_path(root, r"docs\a.md", Make::File), Ok(root.join("docs").join("a.md")));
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
    fn a_click_with_shift_picks_the_files_from_the_one_clicked_last_to_this_one_both_included() {
        let shown = paths(&["a.rs", "b.rs", "c.rs", "d.rs", "e.rs", "f.rs"]);
        let from = |chosen: &[&str], anchor: Option<&str>, to: &str| {
            let anchor = anchor.map(|name| PathBuf::from(format!("/work/app/{name}")));
            ranged(&paths(chosen), &shown, anchor.as_deref(), Path::new(&format!("/work/app/{to}")))
        };
        // Down the list, and up it: the files go on the line in the order they are listed in, not the way the range was dragged.
        assert_eq!(from(&[], Some("b.rs"), "d.rs"), paths(&["b.rs", "c.rs", "d.rs"]));
        assert_eq!(from(&[], Some("e.rs"), "b.rs"), paths(&["b.rs", "c.rs", "d.rs", "e.rs"]));
        // The same file twice is that file.
        assert_eq!(from(&[], Some("c.rs"), "c.rs"), paths(&["c.rs"]));
        // The whole list.
        assert_eq!(from(&[], Some("a.rs"), "f.rs"), shown);
    }

    #[test]
    fn a_range_adds_to_what_is_picked_and_picks_nothing_twice() {
        let shown = paths(&["a.rs", "b.rs", "c.rs", "d.rs", "e.rs"]);
        let anchor = Path::new("/work/app/b.rs");
        // What was picked stays, in its place, and the range comes after it.
        assert_eq!(ranged(&paths(&["e.rs", "a.rs"]), &shown, Some(anchor), Path::new("/work/app/c.rs")), paths(&["e.rs", "a.rs", "b.rs", "c.rs"]));
        // A file of the range that was picked already is not picked again: it keeps the place it had.
        assert_eq!(ranged(&paths(&["c.rs"]), &shown, Some(anchor), Path::new("/work/app/d.rs")), paths(&["c.rs", "b.rs", "d.rs"]));
        // A range over what is all picked changes nothing.
        let all = paths(&["b.rs", "c.rs", "d.rs"]);
        assert_eq!(ranged(&all, &shown, Some(anchor), Path::new("/work/app/d.rs")), all);
    }

    #[test]
    fn a_range_with_no_place_to_begin_from_is_the_file_that_was_clicked() {
        let shown = paths(&["a.rs", "b.rs", "c.rs"]);
        let to = Path::new("/work/app/c.rs");
        // Nothing was clicked before.
        assert_eq!(ranged(&[], &shown, None, to), paths(&["c.rs"]));
        // What was clicked last is not in the list (it is in a folder that is shut now, or in the other list).
        assert_eq!(ranged(&[], &shown, Some(Path::new("/work/app/gone.rs")), to), paths(&["c.rs"]));
        // And what was picked is kept.
        assert_eq!(ranged(&paths(&["a.rs"]), &shown, None, to), paths(&["a.rs", "c.rs"]));
        // A file that is not in the list at all is still only itself.
        assert_eq!(ranged(&[], &shown, Some(Path::new("/work/app/a.rs")), Path::new("/work/app/z.rs")), paths(&["z.rs"]));
        assert_eq!(ranged(&[], &[], Some(Path::new("/work/app/a.rs")), to), paths(&["c.rs"]));
    }

    #[test]
    fn a_range_over_a_long_list_that_is_mostly_picked_is_made_at_once() {
        let names: Vec<String> = (0..30_000).map(|n| format!("f{n:05}.rs")).collect();
        let shown: Vec<PathBuf> = names.iter().map(|name| PathBuf::from("/work/app").join(name)).collect();
        let chosen: Vec<PathBuf> = shown.iter().step_by(2).cloned().collect();
        let next = ranged(&chosen, &shown, Some(&shown[0]), &shown[29_999]);
        assert_eq!(next.len(), shown.len(), "every file once");
        assert_eq!(&next[..chosen.len()], &chosen[..], "what was picked keeps its place");
    }

    #[test]
    fn the_files_of_the_rows_are_the_rows_that_are_not_folders_in_their_order() {
        let item = |path: &str, dir: bool| files::Row::Item {
            entry: files::Entry { path: PathBuf::from(path), name: path.rsplit('/').next().unwrap().to_string(), dir, link: false, target: None, ignored: false },
            depth: 0,
            open: dir,
        };
        let rows = vec![
            item("/p/src", true),
            item("/p/src/main.rs", false),
            files::Row::More { count: 40, depth: 1 },
            item("/p/docs", true),
            files::Row::Waiting { depth: 1 },
            item("/p/Cargo.toml", false),
        ];
        assert_eq!(files_in(&rows), [PathBuf::from("/p/src/main.rs"), PathBuf::from("/p/Cargo.toml")]);
        assert!(files_in(&[]).is_empty());
    }

    #[test]
    fn the_button_of_the_bar_says_how_many_files_it_adds_to_the_prompt() {
        assert_eq!(send_words(1), "Add 1 file to prompt");
        assert_eq!(send_words(2), "Add 2 files to prompt");
        assert_eq!(send_words(12), "Add 12 files to prompt");
        // b205: a count from 1,000 has its thousands told apart, as every count of the window has.
        assert_eq!(send_words(1234), "Add 1,234 files to prompt");
    }

    #[test]
    fn the_files_that_were_picked_and_are_not_on_the_disk_any_more_are_told_and_no_other() {
        let root = std::env::temp_dir().join(format!("cursio-picks-gone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        // Forty folders of fifteen files, every file of them picked, as the key that picks them all does.
        let name = |dir: usize, file: usize| root.join(format!("d{dir:02}")).join(format!("f{file:02}.rs"));
        let mut picked = Vec::new();
        for dir in 0..40 {
            std::fs::create_dir_all(root.join(format!("d{dir:02}"))).unwrap();
            for file in 0..15 {
                std::fs::write(name(dir, file), "x\n").unwrap();
                picked.push(name(dir, file));
            }
        }
        assert!(gone_among(picked.clone()).is_empty(), "every file is there: none is told");
        assert!(gone_among(Vec::new()).is_empty(), "nothing picked, nothing told");
        // What another program does in bulk: one file in five is removed and the one after it is renamed (the name that was picked is gone, and the new one was never picked), and two folders go with
        // what is in them.
        let mut gone = HashSet::new();
        for dir in 0..38 {
            for file in (0..15).step_by(5) {
                std::fs::remove_file(name(dir, file)).unwrap();
                gone.insert(name(dir, file));
                std::fs::rename(name(dir, file + 1), name(dir, file + 1).with_extension("moved")).unwrap();
                gone.insert(name(dir, file + 1));
            }
        }
        for dir in 38..40 {
            std::fs::remove_dir_all(root.join(format!("d{dir:02}"))).unwrap();
            gone.extend((0..15).map(|file| name(dir, file)));
        }
        assert_eq!(gone.len(), 38 * 6 + 2 * 15);
        assert_eq!(gone_among(picked.clone()), gone, "the files that are not there are told, and the ones that are there are not");
        // Only what is given is asked about: a file that is there, and one that is not, among others that were never picked.
        let asked = vec![name(0, 2), name(0, 0), name(1, 7)];
        assert_eq!(gone_among(asked), HashSet::from([name(0, 0)]));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_new_file_is_named_from_the_folder_of_the_project_and_stays_inside_it() {
        let root = std::env::temp_dir().join(format!("cursio-new-file-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/taken.rs"), "").unwrap();
        let path = |typed: &str| new_path(&root, typed, Make::File);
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
    fn a_new_folder_is_named_like_a_file_and_may_end_in_the_slash_a_folder_is_told_by() {
        let root = std::env::temp_dir().join(format!("cursio-new-folder-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/taken.rs"), "").unwrap();
        let path = |typed: &str| new_path(&root, typed, Make::Folder);
        assert_eq!(path("utils"), Ok(root.join("utils")));
        assert_eq!(path("  utils  "), Ok(root.join("utils")));
        assert_eq!(path("utils/"), Ok(root.join("utils")), "the slash at its end is how a folder is told");
        assert_eq!(path("src/utils/"), Ok(root.join("src/utils")));
        assert_eq!(path("docs/deep/er"), Ok(root.join("docs/deep/er")), "the folders on the way are made too");
        assert_eq!(path("./here/"), Ok(root.join("here")));
        assert_eq!(path("src//twice"), Ok(root.join("src/twice")));
        // What is not a name.
        for refused in ["", "   ", ".", "./", "./."] {
            assert!(path(refused).is_err(), "{refused:?}");
        }
        // Whatever leaves the project is refused for a folder as it is for a file, with or without the slash.
        for out in ["../x", "../x/", "src/../../x", "src/..", "/etc/x", "/", "//", "~", "~/x", "~/x/"] {
            assert!(path(out).is_err(), "{out:?}");
        }
        assert!(path("a\nb").is_err());
        assert!(path("a\u{7f}b/").is_err());
        // What is there, a file or a folder, is not made again, and the words are of what was asked for.
        assert!(path("src").unwrap_err().contains("already"));
        assert!(path("src/taken.rs").unwrap_err().contains("already"));
        assert!(path("").unwrap_err().contains("folder"));
        assert!(new_path(&root, "", Make::File).unwrap_err().contains("file"));
        assert!(path("../x").unwrap_err().contains("folder"));
        assert!(new_path(&root, "../x", Make::File).unwrap_err().contains("file"));
        // A file is not named as a folder is.
        assert!(new_path(&root, "utils/", Make::File).unwrap_err().contains("folder: add the name of the file"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_file_is_made_with_the_folders_it_is_in_and_what_is_there_is_not_written_over() {
        let root = std::env::temp_dir().join(format!("cursio-new-file-make-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = new_path(&root, "docs/deep/page.md", Make::File).unwrap();
        assert_eq!(make_entry(&root, &path, Make::File), Ok(()));
        assert!(path.is_file());
        assert_eq!(std::fs::read(&path).unwrap(), Vec::<u8>::new(), "it is made empty");
        // The same name once more: refused, and what was in the file stays.
        std::fs::write(&path, "kept").unwrap();
        assert!(make_entry(&root, &path, Make::File).unwrap_err().contains("already"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "kept");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folder_is_made_empty_with_the_folders_it_is_in_and_what_is_there_is_not_made_over() {
        let root = std::env::temp_dir().join(format!("cursio-new-folder-make-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let path = new_path(&root, "docs/deep/er/", Make::Folder).unwrap();
        assert_eq!(make_entry(&root, &path, Make::Folder), Ok(()));
        assert!(path.is_dir());
        assert_eq!(std::fs::read_dir(&path).unwrap().count(), 0, "it is made empty");
        // The same name once more, after something was put in it: refused, and what was in it stays.
        std::fs::write(path.join("kept.txt"), "kept").unwrap();
        assert!(make_entry(&root, &path, Make::Folder).unwrap_err().contains("already"));
        assert_eq!(std::fs::read_to_string(path.join("kept.txt")).unwrap(), "kept");
        // A name that was taken between the asking and the making, by a file, is not made over either way.
        let taken = root.join("taken");
        std::fs::write(&taken, "a file").unwrap();
        assert!(make_entry(&root, &taken, Make::Folder).unwrap_err().contains("already"));
        assert!(make_entry(&root, &taken, Make::File).unwrap_err().contains("already"));
        assert_eq!(std::fs::read_to_string(&taken).unwrap(), "a file");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_project_that_leads_out_of_it_is_not_a_way_to_make_a_file_or_a_folder_outside() {
        let base = std::env::temp_dir().join(format!("cursio-new-file-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (root, outside) = (base.join("project"), base.join("outside"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("out")).unwrap();
        for make in [Make::File, Make::Folder] {
            let path = new_path(&root, "out/sub/x", make).unwrap();
            assert!(make_entry(&root, &path, make).unwrap_err().contains("out of the project"), "{make:?}");
            assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0, "nothing was made on the other side of the link: {make:?}");
        }
        // The link itself as the new folder's own name, which is taken, and one that leads nowhere: both are names in use.
        assert!(new_path(&root, "out", Make::Folder).unwrap_err().contains("already"));
        std::os::unix::fs::symlink(base.join("nowhere"), root.join("dangling")).unwrap();
        assert!(new_path(&root, "dangling", Make::Folder).unwrap_err().contains("already"));
        assert!(new_path(&root, "dangling", Make::File).unwrap_err().contains("already"));
        // A link that stays inside is fine, for either.
        std::fs::create_dir_all(root.join("real")).unwrap();
        std::os::unix::fs::symlink(root.join("real"), root.join("alias")).unwrap();
        let inside = new_path(&root, "alias/y.txt", Make::File).unwrap();
        assert_eq!(make_entry(&root, &inside, Make::File), Ok(()));
        assert!(root.join("real/y.txt").is_file());
        let inside = new_path(&root, "alias/more", Make::Folder).unwrap();
        assert_eq!(make_entry(&root, &inside, Make::Folder), Ok(()));
        assert!(root.join("real/more").is_dir());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn the_harness_is_told_what_the_line_makes_and_why_a_name_was_refused() {
        assert_eq!(naming_said(Make::File, None), "new file: naming\n");
        assert_eq!(naming_said(Make::Folder, None), "new folder: naming\n");
        assert_eq!(naming_said(Make::Folder, Some("There is something with that name already")), "new folder: naming, refused: There is something with that name already\n");
        assert_eq!(naming_said(Make::File, Some("x")), "new file: naming, refused: x\n");
    }

    /// b2467: a folder deep in the project has a real path that is more than 259 letters long, which `canonical` says with the `\\?\` in front; the project, which is short, has none. What a person
    /// made there was refused as outside the project.
    #[cfg(windows)]
    #[test]
    fn a_file_is_made_in_a_folder_of_the_project_that_is_deep_though_the_system_spells_its_real_path_in_the_long_way() {
        let odd = crate::testkit::odd::Odd::new("make-deep");
        let root = odd.path().join("app");
        let deep = odd.deep_in(&root, 300);
        let real = crate::os_fs::canonical(&deep).unwrap();
        assert!(real.to_string_lossy().starts_with(r"\\?\"), "the path is long enough to be spelled in the long way: {}", real.display());
        assert_eq!(make_entry(&root, &deep.join("new.txt"), Make::File), Ok(()));
        assert!(deep.join("new.txt").is_file());
        // A deep folder that is not in the project is still no place to make something.
        let outside = odd.deep_in(&odd.path().join("elsewhere"), 300);
        assert_eq!(make_entry(&root, &outside.join("new.txt"), Make::File), Err("That folder leads out of the project".to_string()));
        assert!(!outside.join("new.txt").exists());
    }

    /// design65 (his A949j): the foot of the files, with its hint and its two buttons (`foot_with_new`, `HINT_FROM`), is gone. Mended to the new fact (his A1089a, rule 8): the head has two tools,
    /// find a file and the `...` (a new file and a new folder are lines of its menu), and both are there at the least the panel is made (`PANEL_LEAST`).
    #[test]
    fn the_head_of_the_panel_holds_both_its_tools_at_the_least_the_panel_is_made() {
        assert_eq!(card::head_tools(PANEL_LEAST, 0.0, card::HEAD_TOOLS, true), card::HEAD_TOOLS);
        assert_eq!(card::head_tools(card::HEAD_BARE, 0.0, card::HEAD_TOOLS, true), 0, "with room for the switch and the cross only, no tool is drawn");
    }
}
