//! Adding a Thread theme from Settings: the sheet that says what a file holds, and what is not in it, before anything is written.
//!
//! A Thread theme is one file of scenes and the pictures they are made of (`thread_theme`). `Import theme` on the Appearance page takes any file, and one that says it is a Thread theme comes here
//! and is not read for colours (`thread_theme::import::claims`). The palette's `Import theme file…` takes any file too, and a Thread theme that it was given comes to the same sheet, over the same page
//! (`show_thread_theme`, by `WorkspaceEvent::ThreadThemeFile`). The file is looked at off the window's thread and in memory (`import::look`), so nothing is written while the sheet asks. What the
//! sheet says is what `cursio plugin theme import` says before it is told `--yes` (`import::preview`): the theme, its scenes and pictures, where it goes (a plugin of its own that starts off), and
//! in lines of their own what is not in it because it needs code, which a theme file does not carry. `Add` is the one press that writes (`import::apply`); `Cancel`, Escape and a press beside the
//! card leave every file as it was. A file that is no theme says why in the sheet and offers `Close` only.
//!
//! The theme is never turned on here: it stands switched off beside the person's own plugins, its scenes are among the scenes of Thread background, and turning it on is the review that any plugin
//! has in Plugins.

use super::transfer_sheet::name_of;
use crate::design::{Form, Shaped};
use gpui_kit::{Image, ImageSource, ObjectFit, StyledImage as _, img};
use std::sync::Arc;
use super::*;
use std::path::Path;
use crate::design::card as anatomy;
use crate::plugin_customize::Places;
use crate::thread_theme::import::{self, Imported, Plan, Preview, Why};

/// How wide the sheet is: as wide as the sheets that bring Cursio in and take it out.
const SHEET_WIDTH: f32 = 440.0;

/// What the sheet says while it is not asking, in the window's own words.
const READING: &str = tr_const!("Reading the file\u{2026}");
const ADDING: &str = tr_const!("Adding the theme\u{2026}");
const NOTHING_YET: &str = tr_const!("Nothing is added until you press Add.");
const WHERE_TO_FIND: &str = tr_const!("Its scenes are under Thread background in Appearance. Turn it on in Plugins.");
const NOTHING_ADDED: &str = tr_const!("Nothing was added.");

/// How far the sheet has come.
enum Stage {
    /// The file is being read and looked over, off the window's thread.
    Reading,
    /// What adding the theme comes to is said, and nothing is written until `Add`.
    Asking { plan: Box<Plan>, preview: Preview, picture: Option<Arc<Image>> },
    /// The theme is being written, off the window's thread.
    Adding,
    /// The theme is in, switched off, under the id it was given.
    Done { id: String },
    /// The file was not taken, or the theme could not be added: why, in words. Nothing was written.
    Refused(String),
}

/// One open sheet.
struct Sheet {
    focus: FocusHandle,
    /// The name of the file as the sheet says it: its own name, never the folder that it lies in.
    file: String,
    stage: Stage,
    /// The job that reads or writes; dropped with the sheet, which cuts a read off.
    task: Option<Task<()>>,
    /// The keyboard goes to the sheet at the next frame (`thread_theme_arrive`): the file panel answers where no window is at hand.
    wants_focus: bool,
}

impl Sheet {
    /// Whether a press of Escape or beside the card puts the sheet away: not while the theme is written, for a job that is cut off half way leaves a folder half made.
    fn can_close(&self) -> bool {
        !matches!(self.stage, Stage::Adding)
    }

    /// Whether the sheet still has its file to answer: it is read, or waits for `Add` or `Cancel`, or is written. A sheet that says the theme is in, or that the file was not taken, has said its last word
    /// about it, and the file that comes after is not turned away because of it.
    fn has_file_to_answer(&self) -> bool {
        !matches!(self.stage, Stage::Done { .. } | Stage::Refused(_))
    }
}

/// What the page keeps of the sheet.
#[derive(Default)]
pub(super) struct ThreadTheme {
    sheet: Option<Sheet>,
    /// Where a theme is added when it is not this computer's own folders: a test gives the page a home of its own, so that none writes in the person's plugins.
    places: Option<Places>,
}

impl ThreadTheme {
    /// Whether the sheet is open.
    pub(super) fn is_open(&self) -> bool {
        self.sheet.is_some()
    }
}

#[cfg(test)]
thread_local! {
    /// The home that a page gets in a test that cannot reach the page before the file comes: the palette's door opens the settings itself when they are shut, and makes the page in the same call that
    /// hands it the file (`SettingsView::give_new_pages_a_home`).
    static HOME_OF_NEW_PAGES: std::cell::RefCell<Option<Places>> = std::cell::RefCell::new(None);
}

impl SettingsView {
    /// Where a theme is read against and added: this computer's places, or the home that a test gave the page.
    fn thread_theme_places(&self) -> Places {
        let places = self.thread_theme.places.clone();
        #[cfg(test)]
        let places = places.or_else(|| HOME_OF_NEW_PAGES.with(|home| home.borrow().clone()));
        #[cfg(test)]
        assert!(places.is_some(), "a test that opens the sheet that adds a Thread theme gives the page a home of its own (`thread_theme_places_under`, or `give_new_pages_a_home` when a door makes the page)");
        places.unwrap_or_else(Places::here)
    }

    /// The home of the pages that a door makes in a test, for the one that starts with the settings shut: the page does not exist until the file comes, so it cannot be given its home first
    /// (`thread_theme_places_under`). The test keeps the home until it ends.
    #[cfg(test)]
    pub(crate) fn give_new_pages_a_home(places: Places) {
        HOME_OF_NEW_PAGES.with(|home| *home.borrow_mut() = Some(places));
    }

    /// The home that the sheet adds a theme to, for a test: folders of its own, so that no theme is written among the person's plugins. The window's tests give it to the page they open the sheet on, and
    /// the shell's give it to the page that a door of a workspace opened.
    #[cfg(test)]
    pub(crate) fn thread_theme_places_under(&mut self, places: Places) {
        self.thread_theme.places = Some(places);
    }

    /// `Import theme file…` of the palette was given a Thread theme: the Appearance page, with the sheet over it that says what the file holds before anything is added. It is the sheet that `Import…` of
    /// that page opens for the same file, with the same words and the same ways out.
    pub fn show_thread_theme(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Appearance, window, cx);
        self.thread_theme_offer(path, cx);
    }

    /// A file that says it is a Thread theme was chosen, on `Import theme` or in the palette: the sheet opens at once and the file is looked at off the window's thread. Nothing is written. A sheet that
    /// still has its file to answer is left as it is (what a person is reading is not taken from under them); one that has said its last word, because the theme is in or the file was not taken, gives way to
    /// the file that came after it.
    pub(super) fn thread_theme_offer(&mut self, path: &Path, cx: &mut Context<Self>) {
        if self.thread_theme.sheet.as_ref().is_some_and(Sheet::has_file_to_answer) {
            return;
        }
        let file = name_of(path);
        let (path, shown, places) = (path.to_path_buf(), file.clone(), self.thread_theme_places());
        let task = cx.spawn(async move |this, cx| {
            let looked = cx.background_executor().spawn(async move {
                import::look_into(&path, &shown, &places).map(|plan| Stage::Asking {
                    picture: crate::chat_ui::scene_card::file_preview(&plan, presets::PICTURE),
                    preview: import::preview(&plan),
                    plan: Box::new(plan),
                })
            }).await;
            let _ = this.update(cx, |this, cx| this.thread_theme_looked(looked, cx));
        });
        self.thread_theme.sheet = Some(Sheet { focus: cx.focus_handle(), file, stage: Stage::Reading, task: Some(task), wants_focus: true });
        cx.notify();
    }

    /// The file was looked at: the sheet says what adding it comes to, or why the file was not taken.
    fn thread_theme_looked(&mut self, looked: Result<Stage, Why>, cx: &mut Context<Self>) {
        let Some(sheet) = self.thread_theme.sheet.as_mut().filter(|sheet| matches!(sheet.stage, Stage::Reading)) else { return };
        sheet.task = None;
        sheet.stage = match looked {
            Ok(stage) => stage,
            Err(why) => Stage::Refused(why.to_string()),
        };
        cx.notify();
    }

    /// `Add`: the theme is written, off the window's thread, as a plugin of its own that starts off. A second press while it is written finds the stage changed and does nothing.
    fn thread_theme_add(&mut self, cx: &mut Context<Self>) {
        let (places, background) = (self.thread_theme_places(), self.config.thread_background.word().to_string());
        let Some(sheet) = self.thread_theme.sheet.as_mut().filter(|sheet| matches!(sheet.stage, Stage::Asking { .. })) else { return };
        let Stage::Asking { plan, .. } = std::mem::replace(&mut sheet.stage, Stage::Adding) else { return };
        sheet.task = Some(cx.spawn(async move |this, cx| {
            let added = cx.background_executor().spawn(async move { import::apply(&plan, &places, &background) }).await;
            let _ = this.update(cx, |this, cx| this.thread_theme_added(added, cx));
        }));
        cx.notify();
    }

    /// The theme was written, or could not be and left nothing: the sheet says which.
    fn thread_theme_added(&mut self, added: Result<Imported, String>, cx: &mut Context<Self>) {
        let Some(sheet) = self.thread_theme.sheet.as_mut().filter(|sheet| matches!(sheet.stage, Stage::Adding)) else { return };
        sheet.task = None;
        sheet.stage = match added {
            Ok(added) => Stage::Done { id: added.id },
            Err(why) => Stage::Refused(why),
        };
        cx.notify();
    }

    /// The sheet is put away, and the keyboard goes back to the page. What was not added is not.
    fn thread_theme_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.thread_theme.sheet.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// A press of Escape or beside the card: the sheet goes where it may.
    fn thread_theme_dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.thread_theme.sheet.as_ref().is_some_and(Sheet::can_close) {
            self.thread_theme_close(window, cx);
        }
    }

    /// Every key while the sheet is open is the sheet's: Escape puts it away, and the page behind hears none of the others. Whether a key was the sheet's.
    pub(super) fn thread_theme_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.thread_theme.is_open() {
            return false;
        }
        if event.keystroke.key == "escape" {
            self.thread_theme_dismiss(window, cx);
        }
        true
    }

    /// Gives the keyboard to a sheet that has just opened, once the frame that draws it is done: the panel that chose the file answers where no window is at hand.
    pub(super) fn thread_theme_arrive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sheet) = self.thread_theme.sheet.as_mut().filter(|sheet| sheet.wants_focus) {
            sheet.wants_focus = false;
            let focus = sheet.focus.clone();
            cx.defer_in(window, move |_, window, cx| window.focus(&focus, cx));
        }
    }

    fn thread_theme_button(&self, id: &'static str, label: impl Into<SharedString>, kind: Kind, cx: &mut Context<Self>, act: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static) -> AnyElement {
        named(
            widgets::button(id, label, kind, self.theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| act(this, window, cx))),
            || id.to_string(),
        )
        .into_any_element()
    }

    /// What the window says of an open sheet, for the scripts: how far it is, the file by its name, and each line that the sheet shows, in the words that it shows them in.
    pub(super) fn thread_theme_describe(&self) -> String {
        let Some(sheet) = self.thread_theme.sheet.as_ref() else { return String::new() };
        let stage = match sheet.stage {
            Stage::Reading => "reading",
            Stage::Asking { .. } => "asking",
            Stage::Adding => "adding",
            Stage::Done { .. } => "done",
            Stage::Refused(_) => "refused",
        };
        let mut out = format!("  thread theme sheet: {stage}; file {}\n", sheet.file);
        match &sheet.stage {
            Stage::Asking { preview, .. } => {
                for line in &preview.lines {
                    out.push_str(&format!("    line: {line}\n"));
                }
                if let Some((heading, items)) = &preview.lost {
                    out.push_str(&format!("    lost: {heading}\n"));
                    for item in items {
                        out.push_str(&format!("    lost item: {item}\n"));
                    }
                }
            }
            Stage::Done { id } => out.push_str(&format!("    added: {id}\n")),
            Stage::Refused(why) => out.push_str(&format!("    refused: {why}\n")),
            Stage::Reading | Stage::Adding => {}
        }
        out
    }

    /// The card of the sheet: its head, what it says and shows, and its foot.
    fn thread_theme_body(&self, sheet: &Sheet, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let say = |ink: Hsla, text: String| anatomy::sub(ink).child(SharedString::from(text));
        let mut subs: Vec<Div> = vec![say(theme.text_faint, sheet.file.clone())];
        let mut middle: Vec<AnyElement> = Vec::new();
        let mut buttons: Vec<AnyElement> = Vec::new();
        match &sheet.stage {
            Stage::Reading => {
                subs.push(say(theme.text_dim, tr!(READING).to_string()));
                buttons.push(self.thread_theme_button("thread-theme-cancel", tr!("Cancel"), Kind::Quiet, cx, |this, window, cx| this.thread_theme_close(window, cx)));
            }
            Stage::Asking { preview, picture, .. } => {
                subs.push(say(theme.text_dim, tr!(NOTHING_YET).to_string()));
                let mut lines = preview.lines.iter().enumerate().map(|(at, line)| {
                    let ink = if at == 0 { theme.text } else { theme.text_dim };
                    named(say(ink, line.clone()), move || format!("thread-theme-line-{at}")).into_any_element()
                });
                if let Some(picture) = picture {
                    let (width, height) = presets::PICTURE;
                    let tile = div().flex_none().w(px(width)).h(px(height)).shaped(Form::Mark).overflow_hidden()
                        .bg(crate::chat_ui::backdrops::ground(&theme))
                        .child(img(ImageSource::Image(picture.clone())).size_full().object_fit(ObjectFit::Cover).shaped(Form::Mark));
                    let summary = div().flex_1().min_w_0().flex().flex_col().gap(px(anatomy::GAP)).children(lines.by_ref().take(3));
                    middle.push(div().flex_none().flex().items_center().gap(px(controls::MD))
                        .child(named(tile, || "thread-theme-preview".to_string())).child(summary).into_any_element());
                }
                middle.extend(lines);
                // What is not in the file is said apart from the rest, as the command says it under its own line, so that a theme that needs code is never taken for one that is whole.
                if let Some((heading, items)) = &preview.lost {
                    middle.push(named(say(theme.warn, heading.clone()), || "thread-theme-lost".to_string()).into_any_element());
                    for (at, item) in items.iter().enumerate() {
                        middle.push(named(say(theme.text_dim, item.clone()).pl(px(controls::MD)), move || format!("thread-theme-lost-{at}")).into_any_element());
                    }
                }
                buttons.push(self.thread_theme_button("thread-theme-cancel", tr!("Cancel"), Kind::Quiet, cx, |this, window, cx| this.thread_theme_close(window, cx)));
                buttons.push(self.thread_theme_button("thread-theme-add", tr!("Add"), Kind::Primary, cx, |this, _, cx| this.thread_theme_add(cx)));
            }
            Stage::Adding => subs.push(say(theme.text_dim, tr!(ADDING).to_string())),
            Stage::Done { id } => {
                subs.push(say(theme.ok, tr_f!("Added as the plugin {id}, switched off.", id = id.as_str())));
                subs.push(say(theme.text_dim, tr!(WHERE_TO_FIND).to_string()));
                buttons.push(self.thread_theme_button("thread-theme-done", tr!("Done"), Kind::Secondary, cx, |this, window, cx| this.thread_theme_close(window, cx)));
            }
            Stage::Refused(why) => {
                subs.push(say(theme.danger, why.clone()));
                subs.push(say(theme.text_dim, tr!(NOTHING_ADDED).to_string()));
                buttons.push(self.thread_theme_button("thread-theme-close", tr!("Close"), Kind::Secondary, cx, |this, window, cx| this.thread_theme_close(window, cx)));
            }
        }
        // The head and the foot keep their places and the middle scrolls: a theme with many scenes is taller than the card in the least window the settings are made at.
        anatomy::sheet_frame(&theme)
            .min_h_0()
            .gap(px(controls::MD))
            .p(px(anatomy::SHEET_PAD))
            .child(anatomy::head(&theme, tr!("Add a Thread theme").to_string(), subs).flex_none())
            .children((!middle.is_empty()).then(|| {
                named(
                    div().id("thread-theme-scroll").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().gap(px(anatomy::GAP)).children(middle),
                    || "thread-theme-scroll".to_string(),
                )
            }))
            .children((!buttons.is_empty()).then(|| anatomy::foot(buttons).flex_none()))
    }

    /// The open sheet over the whole window, on the scrim that takes the press and the keyboard: the card, which the keys of the window do not reach (`thread_theme_key`).
    pub(super) fn thread_theme_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sheet = self.thread_theme.sheet.as_ref()?;
        let theme = self.theme;
        let body = self.thread_theme_body(sheet, cx);
        Some(
            named(
                div()
                    .id("thread-theme-sheet")
                    // The sheet holds Tab (`focus_trap`): its stops go round, and the stops of the page behind it, which nobody can see, are never reached.
                    .focus_trap("thread-theme-trap", &sheet.focus)
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .flex()
                    .justify_center()
                    .items_center()
                    .bg(theme.scrim)
                    // A press beside the card puts it away where it may be. `prevent_default`, for the reason that the sheet that brings Cursio in says: the root of the sheet tracks a focus handle, and
                    // GPUI gives the focus to such an element after its listeners ran, so the keyboard that `thread_theme_close` puts back into the page would go into the handle of the sheet that is gone.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            this.thread_theme_dismiss(window, cx);
                        }),
                    )
                    .child(widgets::arrive(
                        div()
                            .w(px(SHEET_WIDTH))
                            .max_w(gpui_kit::relative(0.94))
                            .max_h(gpui_kit::relative(0.94))
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| cx.stop_propagation())
                            .child(body),
                        "thread-theme-card",
                    )),
                || "thread-theme-sheet".to_string(),
            )
            .into_any_element(),
        )
    }
}
