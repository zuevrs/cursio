//! What a Manager may do with a computer of the list: whether its NEW workers may be put on it, how many at once, and the folders there that hold a clone of a project (`[[orchestration.computer]]`,
//! `config_edit::computer_work`). It stands under the line of a computer that is pressed open, where its picture and `Show in the tab list` stand (`computer_looks_rows`), and only while the workers are on
//! (the master of remote control and `[orchestration] enabled`, which the other rows of the workers hang on in `teach_page`: a row that hangs on a switch is not drawn while it is off).
//!
//! It is the person's word and nobody else's. A computer is on no list until `Allow new work…` is pressed for it and a folder is typed: nothing here lists one by itself, not for a computer that is added, renamed
//! or found, and a computer that is taken off the list takes its entry with it. The switch takes a computer back without losing what it was given (`workers = 0` keeps the entry and its folders), and a Thread that
//! already runs on a computer is never moved by any of it: the file is read only when new work is placed. A folder that is typed is looked for on that computer as it stands, with no `~`, and the form keeps what was
//! typed for another try when the write fails (`Extras::allow_last`).

use super::computers::UNDER_NAME;
use super::*;

/// What the rows say of a computer that no entry lists.
const NO_WORK: &str = tr_const!("No Manager puts new work on it until you allow it");

/// How many workers one computer may be given with the buttons: the cap of the same kind for one Manager is twelve (`teach_page`), and a computer is shared by all the Managers.
const WORKERS: (u32, u32) = (1, 16);

/// How many folders of a computer are used: the dispatch reads the first sixteen (`dispatch::real`) and no more, so no more are taken here.
const FOLDERS_MOST: usize = 16;

/// What a folder that was typed is made of, or why it is not taken. The folder is kept as it was typed, without the blanks round it: it is looked for on that computer as it stands (a `~` is not looked up
/// there), and the same folder is not listed twice.
pub(super) fn work_folder_to_add(typed: &str, listed: &[String]) -> Result<String, String> {
    let folder = typed.trim();
    if folder.is_empty() {
        return Err(tr!("Type a folder on that computer").to_string());
    }
    if folder.starts_with('~') {
        return Err(tr!("Type the whole path: a leading ~ is not looked up there").to_string());
    }
    let bare = |path: &str| path.trim().trim_end_matches(['/', '\\']).to_string();
    let kept: Vec<&String> = listed.iter().filter(|one| !one.trim().is_empty()).collect();
    if kept.iter().any(|one| bare(one) == bare(folder)) {
        return Err(tr!("That folder is listed already").to_string());
    }
    if kept.len() >= FOLDERS_MOST {
        return Err(tr!("Sixteen folders are the most that are used").to_string());
    }
    Ok(folder.to_string())
}

impl SettingsView {
    /// What the file lists of a computer: its first entry, found as the dispatch finds it (`dispatch::real::allowances`: the name without the blanks round it, in whatever case of its letters).
    pub(super) fn work_entry(&self, name: &str) -> Option<&config::ComputerForWorkers> {
        self.config.orchestration.computers.iter().find(|entry| entry.name.trim().eq_ignore_ascii_case(name.trim()))
    }

    /// Under the line of a computer that is pressed open: whether new work of a Manager may be put on it, and how and where. None where the workers are off.
    pub(super) fn computer_work_rows(&self, ix: usize, name: &str, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        if !(self.config.remote_control && self.config.orchestration.enabled) {
            return None;
        }
        let theme = self.theme;
        let line_of = |text: &'static str, color: Hsla| div().text_size(px(12.0)).line_height(px(17.0)).text_color(color).child(SharedString::from(text));
        let column = div().flex_none().flex().flex_col().gap(px(controls::SM)).pl(px(UNDER_NAME)).pr(px(controls::MD)).pb(px(controls::MD));
        let forming = self.computers.allowing.as_deref() == Some(name);
        let Some(entry) = self.work_entry(name) else {
            // Nothing lists it: no Manager puts new work on it, and the one way in is the form that asks for a folder there.
            let opens = name.to_string();
            let allow = named(
                widgets::button(("machine-work-allow", ix), tr!("Allow new work…"), Kind::Secondary, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.work_form_open(&opens, window, cx))),
                move || format!("machine-work-allow-{ix}"),
            );
            let note = named(line_of(tr!(NO_WORK), theme.text_dim), move || format!("machine-work-note-{ix}"));
            let below = if forming { self.work_form(true, window, cx) } else { div().flex().child(allow) };
            return Some(column.child(note).child(below));
        };
        let (workers, listed) = (entry.workers, entry.folders.clone());
        let on = workers > 0;
        let who = name.to_string();
        let switch = self.switched(
            ("machine-work", ix).into(),
            format!("machine-work-{ix}"),
            on,
            move |this: &mut Self, now: bool, cx: &mut Context<Self>| this.work_switched(&who, now, cx),
            cx,
        );
        let head = div()
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .child(switch)
            .child(named(line_of(tr!("New work from Managers"), theme.text), move || format!("machine-work-label-{ix}")));
        let mut column = column.child(head);
        column = if on {
            column.child(div().flex().items_center().gap(px(controls::SM)).child(self.work_stepper(ix, name, workers, cx)).child(line_of(tr!("workers at once"), theme.text)))
        } else {
            column.child(named(line_of(tr!("Taken back: nothing new starts there, and its folders stay listed"), theme.text_dim), move || format!("machine-work-note-{ix}")))
        };
        column = column.child(line_of(tr!("Project folders on it"), theme.text_dim));
        let mono = SharedString::from(self.config.font.family.clone());
        for (at, folder) in listed.iter().enumerate().filter(|(_, folder)| !folder.trim().is_empty()) {
            // Taking one out writes the whole list without it: what is not this one stays as it was written.
            let rest: Vec<String> = listed.iter().enumerate().filter(|(other, _)| *other != at).map(|(_, one)| one.clone()).collect();
            let who = name.to_string();
            let words = div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(12.0))
                .line_height(px(17.0))
                .font_family(mono.clone())
                .text_color(theme.text)
                .child(SharedString::from(folder.trim().to_string()));
            let take_out = controls::icon_button(("machine-work-folder-drop", ix * 1000 + at), assets::CLOSE, theme)
                .on(Tone::Card)
                .tooltip(widgets::tip(tr!("Take this folder out"), None, None, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.pick(Pick::ComputerForWork { name: who.clone(), workers: None, folders: Some(rest.clone()) }, cx)
                }));
            column = column.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .child(named(words, move || format!("machine-work-folder-{ix}-{at}")))
                    .child(named(take_out, move || format!("machine-work-folder-drop-{ix}-{at}"))),
            );
        }
        // A computer that is allowed and lists no folder is chosen for no project: the reason a Manager would wait is said here, where it is mended.
        if on && listed.iter().all(|folder| folder.trim().is_empty()) {
            column = column.child(named(line_of(tr!("No folder is listed, so a Manager finds no project there"), theme.warn), move || format!("machine-work-none-{ix}")));
        }
        let below = if forming {
            self.work_form(false, window, cx)
        } else {
            let opens = name.to_string();
            div().flex().child(named(
                widgets::button(("machine-work-add-open", ix), tr!("Add a folder…"), Kind::Secondary, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.work_form_open(&opens, window, cx))),
                move || format!("machine-work-add-open-{ix}"),
            ))
        };
        Some(column.child(below))
    }

    /// The number of workers that may be at once on a computer, with the two buttons that take one away and add one. Each press is one choice that writes the number and nothing else of the entry.
    fn work_stepper(&self, ix: usize, name: &str, workers: u32, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let to = |count: u32| Pick::ComputerForWork { name: name.to_string(), workers: Some(count), folders: None };
        let (down, up) = ((workers > WORKERS.0).then(|| to(workers - 1)), (workers < WORKERS.1).then(|| to(workers + 1)));
        let button = |which: usize, icon: &'static str, pick: Option<Pick>, cx: &mut Context<Self>| {
            named(
                controls::icon_button(("machine-work-workers", ix * 2 + which), icon, theme)
                    .on(Tone::Card)
                    .disabled(pick.is_none())
                    .when_some(pick, |button, pick| button.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick.clone(), cx)))),
                move || format!("machine-work-workers-{ix}-{}", if which == 0 { "down" } else { "up" }),
            )
        };
        let number = div()
            .w(px(54.0))
            .flex()
            .justify_center()
            .text_size(px(13.0))
            .font_weight(crate::theme::medium())
            .text_color(theme.text)
            .child(SharedString::from(workers.to_string()));
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(controls::XS))
            .child(button(0, assets::MINUS, down, cx))
            .child(named(number, move || format!("machine-work-count-{ix}")))
            .child(button(1, assets::PLUS, up, cx))
    }

    /// The switch of a computer that has an entry: off takes it back (the entry and its folders stay written, with no workers) and on allows it again with the number it had before it was taken back,
    /// which the window remembers for as long as it is open (the file says `0` meanwhile), or one.
    pub(super) fn work_switched(&mut self, name: &str, on: bool, cx: &mut Context<Self>) {
        let Some(had) = self.work_entry(name).map(|entry| entry.workers) else { return };
        if !on && had > 0 {
            self.computers.work_before.insert(name.to_string(), had);
        }
        let workers = if on { self.computers.work_before.get(name).copied().unwrap_or(1) } else { 0 };
        self.pick(Pick::ComputerForWork { name: name.to_string(), workers: Some(workers), folders: None }, cx);
    }

    /// The form that takes a folder: the box with `Cancel` and the word of the press inside it, and under it the one line that says why what was typed is not taken. For a computer that lists nothing the press
    /// is `Allow` (the computer is allowed with its first folder); for one that has an entry it is `Add`.
    fn work_form(&self, first: bool, window: &Window, cx: &mut Context<Self>) -> Div {
        let typed = !self.computers.allow.read(cx).text().trim().is_empty();
        let acts = vec![
            self.form_act("machine-work-cancel", tr!("Cancel"), form::Act::Reset, false, Self::work_form_close, cx),
            self.form_act("machine-work-add", if first { tr!("Allow") } else { tr!("Add") }, form::Act::Use, typed, Self::work_folder_add, cx),
        ];
        let note = self.computers.allow_note.clone().map(SharedString::from);
        div()
            .flex_none()
            .flex()
            .flex_col()
            .child(self.form_well("machine-work-folder", &self.computers.allow, note.is_some(), acts, window, cx))
            .child(named(self.note_under_field(note), || "machine-work-folder-note".to_string()))
    }

    /// `Allow new work…` or `Add a folder…`: the form opens for this computer with the keyboard in it. It is empty, unless the folder that was sent from it for this computer a moment ago did not get written (the
    /// problem is on the page): that one is put back, so that another press tries it again and nothing is typed twice.
    pub(super) fn work_form_open(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let listed = self.work_entry(name).map(|entry| entry.folders.clone()).unwrap_or_default();
        let again = self
            .computers
            .allow_last
            .take()
            .filter(|(who, typed)| who == name && !listed.iter().any(|folder| folder.trim() == typed.trim()))
            .map(|(_, typed)| typed)
            .unwrap_or_default();
        self.computers.allowing = Some(name.to_string());
        self.computers.allow_note = None;
        let field = self.computers.allow.clone();
        field.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(&again, window, cx);
        });
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The box is put away, empty, and the keyboard is back on the page. Nothing was written, and none is put back at the next press.
    pub(super) fn work_form_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.computers.allow_last = None;
        self.work_form_put_away(window, cx);
    }

    fn work_form_put_away(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.computers.allowing = None;
        self.computers.allow_note = None;
        self.computers.allow.update(cx, |field, cx| field.clear(window, cx));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Return in the box, or `Allow` / `Add`: the folder that was typed is added to what the computer lists, or the box says why it is not taken. A computer that lists nothing is allowed with it, for one worker.
    /// The form goes away with the press and the file is written; the folder is remembered until the file says it has it, so that a write that fails (the page says why) is one press away from being tried again.
    pub(super) fn work_folder_add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.computers.allowing.clone() else { return };
        let typed = self.computers.allow.read(cx).text().to_string();
        let entry = self.work_entry(&name).map(|entry| (entry.workers, entry.folders.clone()));
        let known = entry.as_ref().map(|(_, folders)| folders.clone()).unwrap_or_default();
        match work_folder_to_add(&typed, &known) {
            Err(note) => {
                self.computers.allow_note = Some(note);
                cx.notify();
            }
            Ok(folder) => {
                let mut folders = known;
                folders.push(folder.clone());
                // Adding a folder does not allow a computer that was taken back: that is the switch's. A computer that lists nothing is allowed by the first folder that is typed for it.
                let workers = entry.is_none().then_some(1);
                self.computers.allow_last = Some((name.clone(), folder));
                self.work_form_put_away(window, cx);
                self.pick(Pick::ComputerForWork { name, workers, folders: Some(folders) }, cx);
            }
        }
    }
}
