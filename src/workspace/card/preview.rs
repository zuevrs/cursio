//! A file of the project, read over the panes. A click on a file in the Files panel that has not changed opens it here, in the
//! place where a change is looked at (`render_peek`): the name and the folder, how big it is, and the text with the numbers
//! of its lines in the mono font. It is only read: the head has what can be done with the file (open it in an editor, put its
//! name in the prompt, show it in Finder, copy its path), and Esc, or the cross, puts it away.
//!
//! What is read is bounded (`disk::glance`): the first 2 MB, and of them the first 20,000 lines, with a line that says so. A
//! picture is shown as one, on this computer. What is not text is a card with what is known of it. On another computer the
//! file is read there, and the text comes over the connection.

use super::*;
use crate::disk::{self, Glance};
use gpui_kit::{ObjectFit, ScrollStrategy, StyledImage as _, UniformListScrollHandle, img, uniform_list};

/// What is known of the file that is looked at.
pub(super) enum Shown {
    Reading,
    /// It could not be read, and why.
    Said(String),
    /// The text, a line to a string, and how many lines the file has when it is shown to its end.
    Text { lines: Arc<Vec<SharedString>>, count: usize, cut: bool },
    /// A picture, on this computer.
    Image,
    /// Not text.
    Binary,
}

/// The file that is looked at.
pub(super) struct Preview {
    root: PathBuf,
    path: PathBuf,
    size: u64,
    shown: Shown,
    scroll: UniformListScrollHandle,
    /// The file is on another computer.
    far: bool,
    _reading: Option<Task<()>>,
}

/// How a byte count is said: `812 B`, `14.2 KB`, `3.1 MB`.
pub(super) fn size_said(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    let size = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if size < KB * KB {
        format!("{:.1} KB", size / KB)
    } else if size < KB * KB * KB {
        format!("{:.1} MB", size / (KB * KB))
    } else {
        format!("{:.1} GB", size / (KB * KB * KB))
    }
}

/// Whether a file is a picture that can be drawn, by what its name ends in.
pub(super) fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ["png", "jpg", "jpeg", "gif", "webp", "bmp", "ico"].iter().any(|known| ext.eq_ignore_ascii_case(known)))
}

/// The text of a file as lines to show: tabs are four spaces, and a line break of the Windows kind is not a character.
fn lines_of(text: &str) -> Vec<SharedString> {
    text.lines().map(|line| SharedString::from(line.replace('\t', "    "))).collect()
}

/// What is read of a file, made into what is shown of it.
fn shown_of(glance: Glance) -> (u64, Shown) {
    match glance.text {
        None => (glance.size, Shown::Binary),
        Some(text) => (glance.size, Shown::Text { lines: Arc::new(lines_of(&text)), count: glance.lines, cut: glance.cut }),
    }
}

/// How the file is opened to be worked on: in an app of the Mac, in the editor of a terminal in a tab of its own, or as the
/// Mac would open it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Editing {
    App(String),
    Terminal(String),
    Default,
}

/// Which editor is meant: the one the config names (`editor`), else `$VISUAL`, else `$EDITOR`, else the Mac's own choice. A name that is
/// one of the editors that have an app is that app (`code`, `cursor`, `zed`, `subl`, or the name of the app itself); any other
/// is a program for a terminal.
pub(super) fn editing(config: Option<&str>, visual: Option<&str>, editor: Option<&str>) -> Editing {
    let given = [config, visual, editor].into_iter().flatten().map(str::trim).find(|text| !text.is_empty());
    let Some(given) = given else { return Editing::Default };
    let program = given.split_whitespace().next().unwrap_or(given);
    let name = program.rsplit('/').next().unwrap_or(program).to_ascii_lowercase();
    let app = match name.as_str() {
        "code" | "visual studio code" => Some("Visual Studio Code"),
        "cursor" => Some("Cursor"),
        "zed" => Some("Zed"),
        "subl" | "sublime text" | "sublime" => Some("Sublime Text"),
        "textedit" => Some("TextEdit"),
        "xcode" => Some("Xcode"),
        _ => None,
    };
    match app {
        Some(app) => Editing::App(app.to_string()),
        // What the config names with a space or a capital is an app, as `open -a` has it ("Nova", "BBEdit"); what is found in
        // the environment is a program.
        None if config.map(str::trim) == Some(given) && given.chars().next().is_some_and(char::is_uppercase) => {
            Editing::App(given.to_string())
        }
        None => Editing::Terminal(given.to_string()),
    }
}

/// What is typed into the shell of a tab to work on a file in an editor of a terminal, with the line break that sends it. None
/// when the name of the file holds a control character (see `view::shell_quote`): nothing is typed for it.
fn editor_line(command: &str, path: &Path) -> Option<String> {
    let inside = crate::view::shell_quote(&path.to_string_lossy())?;
    Some(format!("{command} {inside}\r"))
}

/// An app's name that is to be given to `files::open` for the run of the program: kept once for each name.
fn app_name(app: &str) -> &'static str {
    static KEPT: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let Ok(mut kept) = KEPT.lock() else { return "TextEdit" };
    if let Some(known) = kept.iter().find(|known| **known == app) {
        return known;
    }
    let leaked: &'static str = Box::leak(app.to_string().into_boxed_str());
    kept.push(leaked);
    leaked
}

impl Workspace {
    /// Whether a file is looked at, for the render.
    pub(in crate::workspace) fn previewing(&self) -> bool {
        self.files.card.preview.is_some()
    }

    /// Opens a file of the project to be read. What is read is read out of the way of the window; until it has come the place says so.
    pub(in crate::workspace) fn preview_open(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.files.tree.as_ref().map(|tree| tree.root().to_path_buf()) else { return };
        let Ok(rel) = path.strip_prefix(&root) else { return };
        let rel = rel.to_string_lossy().into_owned();
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        let far = self.far.clone();
        let (path, remote) = (path.to_path_buf(), far.is_some());
        let picture = !remote && is_image(&path);
        let (shown, size, reading) = if picture {
            let size = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
            (Shown::Image, size, None)
        } else {
            let (asked_root, asked_rel, kept) = (root.clone(), rel, path.clone());
            let task = cx.spawn(async move |this, cx| {
                let read = cx
                    .background_executor()
                    .spawn(async move {
                        let glance = match far {
                            Some(far) => far
                                .ask(Question::Glance { root: far::text_of(&asked_root), path: asked_rel })
                                .map_err(|why| far::explained(&why, far.host()))
                                .and_then(|told| told.glance.ok_or_else(|| "The other computer did not say what is in it.".to_string())),
                            None => disk::glance(&asked_root, &asked_rel, disk::GLANCE_BYTES, disk::GLANCE_LINES),
                        };
                        glance.map(shown_of)
                    })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if let Some(preview) = this.files.card.preview.as_mut().filter(|preview| preview.path == kept) {
                        match read {
                            Ok((size, shown)) => {
                                preview.size = size;
                                preview.shown = shown;
                            }
                            Err(why) => preview.shown = Shown::Said(why),
                        }
                        cx.notify();
                    }
                });
            });
            (Shown::Reading, 0, Some(task))
        };
        self.files.card.put_away();
        self.files.card.preview =
            Some(Preview { root, path, size, shown, scroll: UniformListScrollHandle::new(), far: remote, _reading: reading });
        self.files_menu = None;
        window.focus(&self.peek_focus, cx);
        cx.notify();
    }

    /// The file is put away, and the keyboard goes back to the pane.
    pub(super) fn preview_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.preview.take().is_some() {
            self.focus_current(window, cx);
            cx.notify();
        }
    }

    /// The name of the file goes where the keyboard was, as a click on a file did before there was a place to read it.
    fn preview_mention(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.files.card.preview.as_ref().map(|preview| preview.path.clone()) else { return };
        self.preview_close(window, cx);
        self.mention_path(&path, window, cx);
    }

    /// The file is opened to be worked on: by the editor that was asked for in the config, or that the environment names, or as
    /// the Mac would open it. An editor of a terminal is run in a tab of its own.
    fn preview_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, root)) = self.files.card.preview.as_ref().map(|preview| (preview.path.clone(), preview.root.clone())) else {
            return;
        };
        let visual = std::env::var("VISUAL").ok();
        let editor = std::env::var("EDITOR").ok();
        match editing(self.config.editor.as_deref(), visual.as_deref(), editor.as_deref()) {
            Editing::App(app) => files::open(&path, files::Open::With(app_name(&app))),
            Editing::Default => files::open(&path, files::Open::Default),
            Editing::Terminal(command) => {
                let Some(line) = editor_line(&command, &path) else {
                    self.say_here(crate::view::NOT_TYPED.to_string(), true, cx);
                    return;
                };
                self.preview_close(window, cx);
                self.open_tab(Some(root), Some(line), window, cx);
            }
        }
    }

    /// The path of the file goes on the clipboard.
    fn preview_copy(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.files.card.preview.as_ref().map(|preview| preview.path.clone()) else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(path.to_string_lossy().into_owned()));
        cx.emit(WorkspaceEvent::Tell("Copied the path".to_string()));
    }

    /// The keys of the place: Esc puts the file away, the arrows and the page keys scroll it, Home and End go to its ends.
    pub(super) fn preview_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(preview) = self.files.card.preview.as_ref() else { return };
        let count = match &preview.shown {
            Shown::Text { lines, .. } => lines.len(),
            _ => 0,
        };
        let by: isize = match event.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                self.preview_close(window, cx);
                return;
            }
            "down" => 1,
            "up" => -1,
            "pagedown" | "space" => 24,
            "pageup" => -24,
            "home" => isize::MIN / 2,
            "end" => isize::MAX / 2,
            _ => return,
        };
        cx.stop_propagation();
        if count == 0 {
            return;
        }
        // Where the list is: the first line that shows, from how far it is scrolled.
        let handle = preview.scroll.clone();
        let (offset, row) = {
            let state = handle.0.borrow();
            (f32::from(state.base_handle.offset().y), state.last_item_size.map(|size| f32::from(size.item.height)))
        };
        let row = row.filter(|row| *row > 0.0).unwrap_or(18.0);
        let top = ((-offset) / row).round().max(0.0) as isize;
        let next = top.saturating_add(by).clamp(0, count as isize - 1) as usize;
        handle.scroll_to_item(next, ScrollStrategy::Top);
        cx.notify();
    }

    /// What the harness says of the file that is looked at.
    pub(in crate::workspace) fn preview_describe(&self, out: &mut String) {
        let Some(preview) = self.files.card.preview.as_ref() else { return };
        let shown = match &preview.shown {
            Shown::Reading => "reading".to_string(),
            Shown::Said(why) => format!("not shown: {why}"),
            Shown::Text { lines, count, cut } => {
                format!("text, {count} lines, {} drawn{}", lines.len(), if *cut { ", cut" } else { "" })
            }
            Shown::Image => "image".to_string(),
            Shown::Binary => "binary".to_string(),
        };
        out.push_str(&format!(
            "preview: {} ({}) {shown}{}\n",
            preview.path.strip_prefix(&preview.root).unwrap_or(&preview.path).display(),
            size_said(preview.size),
            if preview.far { ", on another computer" } else { "" },
        ));
    }

    /// One button of the head: a picture and a word, or the picture alone where the place is narrow.
    fn preview_button(
        &self,
        (id, icon, label, hint): (&'static str, &'static str, &'static str, &'static str),
        compact: bool,
        act: fn(&mut Workspace, &mut Window, &mut Context<Workspace>),
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        if compact {
            probe::named(
                round_button(id, icon, theme, 24.0)
                    .tooltip(widgets::tip(label, Some(hint), None, theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| act(this, window, cx))),
                move || id.to_string(),
            )
            .into_any_element()
        } else {
            probe::named(
                small_action(id, icon, label, theme)
                    .tooltip(widgets::tip(label, Some(hint), None, theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| act(this, window, cx))),
                move || id.to_string(),
            )
            .into_any_element()
        }
    }

    /// The place a file is read in, over the panes where a change is looked at.
    pub(in crate::workspace) fn render_preview(&self, area: Rect, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(preview) = self.files.card.preview.as_ref() else {
            return div().into_any_element();
        };
        let mono = SharedString::from(self.config.font.family.clone());
        let size = (self.font_size - 1.0).clamp(10.5, 14.0);
        let inside = preview.path.strip_prefix(&preview.root).unwrap_or(&preview.path);
        let name = inside.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let folders = inside.parent().filter(|dir| !dir.as_os_str().is_empty()).map(|dir| format!("{}/", dir.display())).unwrap_or_default();
        let details = match &preview.shown {
            Shown::Text { count, cut, .. } => Some(format!(
                "{} \u{b7} {}{} line{}",
                size_said(preview.size),
                if *cut { "first " } else { "" },
                diff::thousands(*count),
                if *count == 1 { "" } else { "s" }
            )),
            Shown::Image | Shown::Binary => Some(size_said(preview.size)),
            Shown::Reading | Shown::Said(_) => None,
        };
        let compact = area.w < 620.0;
        let show_esc_hint = area.w >= 420.0;
        let local = !preview.far;
        let header = div()
            .flex_none()
            .h(px(40.0))
            .overflow_hidden()
            .px(px(14.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .border_b_1()
            .border_color(theme.overlay_border)
            .child(glyph(assets::FILE_TEXT, controls::ICON, theme.text_dim))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .flex()
                    .items_baseline()
                    .gap(px(6.0))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.5))
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .text_color(theme.text)
                            .child(SharedString::from(name.clone())),
                    )
                    .child(div().min_w_0().truncate().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(folders))),
            )
            .child(div().flex_1())
            .children(details.filter(|_| !compact).map(|details| {
                div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(details))
            }))
            .child(self.preview_button(
                (
                    "preview-open-editor",
                    assets::OPEN,
                    "Open in editor",
                    "Opens the file in the editor from the config (editor), or $VISUAL or $EDITOR, or as the Mac opens it",
                ),
                compact,
                Workspace::preview_edit,
                cx,
            ))
            .child(self.preview_button(
                ("preview-mention", assets::SEND, "Add to the chat", "Puts the name of the file in the prompt of the pane in front"),
                compact,
                Workspace::preview_mention,
                cx,
            ))
            .when(local, |header| {
                header.child(self.preview_button(
                    ("preview-reveal", assets::FOLDER, "Reveal in Finder", "Shows the file in Finder"),
                    true,
                    |this, _, cx| {
                        if let Some(preview) = this.files.card.preview.as_ref() {
                            files::open(&preview.path, files::Open::Show);
                        }
                        cx.notify();
                    },
                    cx,
                ))
            })
            .child(self.preview_button(
                ("preview-copy", assets::FILE, "Copy path", "Puts the whole path of the file on the clipboard"),
                true,
                |this, _, cx| this.preview_copy(cx),
                cx,
            ))
            .when(show_esc_hint, |header| {
                header.child(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child("Esc closes"))
            })
            .child(probe::named(
                round_button("preview-close", assets::CLOSE, theme, 24.0)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.preview_close(window, cx))),
                || "preview-close".to_string(),
            ));
        let card = |icon: &'static str, title: String, line: String| {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .child(glyph(icon, 30.0, theme.text_faint))
                .child(div().text_size(px(13.5)).font_weight(gpui_kit::FontWeight::MEDIUM).text_color(theme.text).child(SharedString::from(title)))
                .child(div().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(line)))
                .into_any_element()
        };
        let body: gpui_kit::AnyElement = match &preview.shown {
            Shown::Reading => div().p(px(8.0)).child(said("Reading\u{2026}", theme)).into_any_element(),
            Shown::Said(text) => div().p(px(8.0)).child(said(text.clone(), theme)).into_any_element(),
            Shown::Binary => card(
                assets::FILE,
                name.clone(),
                format!("Not text \u{b7} {}. Open it in an editor, or show it in Finder.", size_said(preview.size)),
            ),
            Shown::Image if local => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.0))
                .p(px(16.0))
                .child(probe::named(
                    div().flex_1().min_h_0().w_full().flex().items_center().justify_center().child(
                        img(preview.path.clone()).max_w_full().max_h_full().object_fit(ObjectFit::Contain),
                    ),
                    || "preview-image".to_string(),
                ))
                .child(div().flex_none().text_size(px(12.0)).text_color(theme.text_faint).child(SharedString::from(format!(
                    "{} \u{b7} {}",
                    inside.extension().map(|ext| ext.to_string_lossy().to_uppercase()).unwrap_or_default(),
                    size_said(preview.size)
                ))))
                .into_any_element(),
            Shown::Image => card(assets::FILE_IMAGE, name.clone(), format!("A picture \u{b7} {}", size_said(preview.size))),
            Shown::Text { lines, count, cut } => {
                if lines.is_empty() {
                    div().p(px(8.0)).child(said("The file is empty.", theme)).into_any_element()
                } else {
                    let row = (size * 1.5).round();
                    let digits = lines.len().to_string().len().max(2) as f32;
                    let gutter = digits * size * 0.62 + 6.0;
                    let shown = lines.clone();
                    let list = uniform_list("preview-lines", shown.len(), move |range, _, _| {
                        range
                            .map(|ix| {
                                div()
                                    .h(px(row))
                                    .w_full()
                                    .px(px(14.0))
                                    .flex()
                                    .items_center()
                                    .gap(px(14.0))
                                    .font_family(mono.clone())
                                    .text_size(px(size))
                                    .child(
                                        div()
                                            .w(px(gutter))
                                            .flex_none()
                                            .flex()
                                            .justify_end()
                                            .text_color(theme.text_faint.opacity(0.8))
                                            .child(SharedString::from((ix + 1).to_string())),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_color(theme.text)
                                            .child(shown[ix].clone()),
                                    )
                            })
                            .collect::<Vec<_>>()
                    })
                    .track_scroll(&preview.scroll)
                    .flex_1()
                    .min_h_0()
                    .w_full();
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .child(probe::named(div().flex_1().min_h_0().flex().flex_col().py(px(6.0)).child(list), || "preview-text".to_string()))
                        .when(*cut, |column| {
                            column.child(
                                div()
                                    .flex_none()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .border_t_1()
                                    .border_color(theme.overlay_border)
                                    .text_size(px(11.5))
                                    .text_color(theme.text_faint)
                                    .child(probe::named(
                                        div().child(SharedString::from(format!(
                                            "Showing the first {} lines. The rest is not shown here: open the file in an editor.",
                                            diff::thousands(*count)
                                        ))),
                                        || "preview-cut".to_string(),
                                    )),
                            )
                        })
                        .into_any_element()
                }
            }
        };
        div()
            .id("preview")
            .absolute()
            .left(px(area.x))
            .top(px(area.y))
            .w(px(area.w))
            .h(px(area.h))
            .occlude()
            .track_focus(&self.peek_focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.preview_key(event, window, cx)))
            .child(widgets::arrive(
                widgets::card(theme).size_full().flex().flex_col().child(header).child(body),
                "preview-card",
            ))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_is_said_in_the_unit_that_it_fits() {
        assert_eq!(size_said(0), "0 B");
        assert_eq!(size_said(812), "812 B");
        assert_eq!(size_said(1024), "1.0 KB");
        assert_eq!(size_said(14_540), "14.2 KB");
        assert_eq!(size_said(3 * 1024 * 1024 + 100_000), "3.1 MB");
        assert_eq!(size_said(5 << 30), "5.0 GB");
    }

    #[test]
    fn a_picture_is_known_by_the_end_of_its_name() {
        assert!(is_image(Path::new("a/b/logo.PNG")));
        assert!(is_image(Path::new("shot.jpeg")));
        assert!(!is_image(Path::new("notes.md")));
        assert!(!is_image(Path::new("png")));
    }

    #[test]
    fn the_lines_of_a_file_have_no_tabs_and_no_carriage_returns() {
        let lines = lines_of("fn main() {\r\n\tlet x = 1;\r\n}\n");
        assert_eq!(lines.iter().map(|line| line.to_string()).collect::<Vec<_>>(), ["fn main() {", "    let x = 1;", "}"]);
        assert!(lines_of("").is_empty());
    }

    #[test]
    fn the_editor_is_the_one_the_config_names_then_visual_then_editor_and_a_terminal_one_runs_in_a_tab() {
        let app = |name: &str| Editing::App(name.to_string());
        let term = |name: &str| Editing::Terminal(name.to_string());
        assert_eq!(editing(None, None, None), Editing::Default);
        assert_eq!(editing(Some("  "), Some(""), None), Editing::Default);
        // The config comes first, and an app of the Mac is named as such.
        assert_eq!(editing(Some("Zed"), Some("vim"), Some("nano")), app("Zed"));
        assert_eq!(editing(Some("Visual Studio Code"), None, None), app("Visual Studio Code"));
        assert_eq!(editing(Some("BBEdit"), None, None), app("BBEdit"));
        // The environment names a program: a known one that has an app is that app, another is run in a terminal.
        assert_eq!(editing(None, Some("code --wait"), Some("vim")), app("Visual Studio Code"));
        assert_eq!(editing(None, None, Some("/usr/local/bin/subl -w")), app("Sublime Text"));
        assert_eq!(editing(None, Some("nvim"), Some("code")), term("nvim"));
        assert_eq!(editing(None, None, Some("emacs -nw")), term("emacs -nw"));
        // A program named in the config, in lower case, is run as one.
        assert_eq!(editing(Some("hx"), None, None), term("hx"));
    }

    #[test]
    fn an_editor_of_a_terminal_is_typed_the_file_quoted_and_not_a_file_whose_name_holds_a_control_character() {
        assert_eq!(editor_line("nvim", Path::new("/p/src/a.rs")).as_deref(), Some("nvim /p/src/a.rs\r"));
        assert_eq!(editor_line("emacs -nw", Path::new("/p/my notes.md")).as_deref(), Some("emacs -nw '/p/my notes.md'\r"));
        for name in ["/p/a\nb", "/p/a\rb", "/p/\u{1b}[2J", "/p/a\u{3}", "/p/a\u{7f}"] {
            assert_eq!(editor_line("vim", Path::new(name)), None, "{name:?}");
        }
    }

    #[test]
    fn an_app_name_is_kept_once_for_the_run_of_the_program() {
        let first = app_name("Nova");
        let again = app_name("Nova");
        assert_eq!(first, "Nova");
        assert!(std::ptr::eq(first, again));
    }
}
