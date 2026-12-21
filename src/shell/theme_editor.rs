//! The sheet that edits a colour scheme, as the shell holds it (`build185_rex_theme_editor`, e1). Settings, Appearance, asks for it (`Edit...`,
//! and `+ New` over a strip of looks), and it is the shell's because it is put over the window like the import is, and because the colours it makes are worn by the
//! window in front: the sheet hands each whole colour up as it is typed (`ThemeEditorEvent::Preview`) and the shell has that workspace wear it, the way
//! the picker of schemes has it try one on (`workspace/look_editor.rs`). Closing puts the window back in the look it wore. A save is written by the sheet
//! (`theme::custom::save`, a file of the folder of looks) and the shell only keeps the look it made as the window's own.

use super::*;
use crate::theme::Scheme;
use crate::theme::custom::edit;
use crate::theme_editor_ui::{ThemeEditorEvent, ThemeEditorView};

/// The sheet while it is open: the view, the window it makes the preview in, and what it is listened to by. The workspace is kept because the
/// front machine can be another one by the time the sheet is closed, and the colours were tried on the one that was in front when it opened.
pub(super) struct OpenEditor {
    pub(super) view: Entity<ThemeEditorView>,
    pub(super) on: Entity<Workspace>,
    /// The side that the system turned to while the sheet was open: the window that the sheet tries colours on is not moved from under it, and takes the side up when the sheet is put away.
    pub(super) flipped: Option<crate::theme::Appearance>,
    /// Where the keyboard was when the sheet was opened (a question that waits for the person's answer, the field of a Thread, a Terminal): it goes back there when the sheet is put away.
    back_to: Option<gpui_kit::WeakFocusHandle>,
    _events: Subscription,
}

impl Shell {
    /// Opens the sheet over the window in front, on the look that window keeps: `Edit...` is that look where it stands when it is the
    /// person's own, and a copy of it when it is a built-in one or came from another terminal (no press of a button changes those), and a
    /// new scheme (`new`) is always a copy. With the sheet open already the keyboard comes back to it.
    pub(super) fn open_theme_editor(&mut self, new: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.open_theme_editor_from(new, None, window, cx);
    }

    /// `open_theme_editor` on a look that is asked for (`+ New` over a mode's strip starts from Cursio's own look of that mode), or, where none is, on the look the window keeps.
    pub(super) fn open_theme_editor_from(&mut self, new: bool, start: Option<Scheme>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &self.theme_editor {
            open.view.update(cx, |view, cx| view.take_keyboard(window, cx));
            return;
        }
        self.put_back_the_looks_that_are_tried(window, cx);
        let Some(workspace) = self.workspace() else { return };
        let (theme, base) = {
            let workspace = workspace.read(cx);
            (workspace.theme, start.unwrap_or_else(|| workspace.kept_look()))
        };
        let in_place = !new && edit::editable(base.id);
        // Where the keyboard is, before the sheet takes it.
        let back_to = window.focused(cx).map(|handle| handle.downgrade());
        let view = cx.new(|cx| ThemeEditorView::new(base, in_place, theme, window, cx));
        let events = cx.subscribe_in(&view, window, Self::on_theme_editor);
        self.theme_editor = Some(OpenEditor { view, on: workspace, flipped: None, back_to, _events: events });
        cx.notify();
    }

    /// A theme of VS Code was chosen in Settings (`Import theme`): its colours are put in the sheet over the window in front, which wears them while the sheet is open, and the sheet says what the
    /// file had that a look has no place for. Nothing is written until the person saves the look there; closing puts the window back in the look it wore. A sheet that is open already is not
    /// replaced (what was typed in it is the person's): it has the keyboard back and the settings say why nothing came of the import.
    pub(super) fn open_theme_review(&mut self, reading: crate::import::vscode::Reading, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &self.theme_editor {
            open.view.update(cx, |view, cx| view.take_keyboard(window, cx));
            self.in_settings_window(cx, |settings, _, cx| settings.fail(tr!("Close the scheme editor to import a theme").to_string(), cx));
            return;
        }
        self.put_back_the_looks_that_are_tried(window, cx);
        let Some(workspace) = self.workspace() else { return };
        let (theme, base) = {
            let workspace = workspace.read(cx);
            (workspace.theme, workspace.kept_look())
        };
        // Where the keyboard is, before the sheet takes it.
        let back_to = window.focused(cx).map(|handle| handle.downgrade());
        let view = cx.new(|cx| ThemeEditorView::review(base, reading, theme, window, cx));
        let wanted = view.read(cx).preview();
        let events = cx.subscribe_in(&view, window, Self::on_theme_editor);
        self.theme_editor = Some(OpenEditor { view, on: workspace, flipped: None, back_to, _events: events });
        self.wear_colours(&wanted, window, cx);
        cx.notify();
    }

    /// A look that the settings were still trying on the windows when the sheet is opened is put back on every computer: the keys of the settings leave a look on until Escape or until
    /// the page is left, and while the sheet is open the settings' trying is not worn (`try_looks`), so what it said afterwards to put the windows back would be heard by none, and the
    /// computers that the sheet does not preview in would keep a look that nobody chose. The window the sheet is over goes back to the look the sheet is made on.
    fn put_back_the_looks_that_are_tried(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.try_looks(None, window, cx);
    }

    /// The sheet is put away, and the window it made the preview in goes back to the look it wore before the first colour was tried.
    pub(super) fn close_theme_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.theme_editor.take() else { return };
        open.on.update(cx, |workspace, cx| workspace.put_colours_back(window, cx));
        self.editor_gives_the_keyboard_back(open.back_to, &open.on, window, cx);
        self.take_up_the_side(open.flipped, window, cx);
        self.put_back_the_windows_in_the_colours_of_the_sheet(cx);
        cx.notify();
    }

    /// The windows beside the sheet that wear its colours are put in the look the window is back in: the settings window, the sheet of Customize and the sheets over the first window (the
    /// welcome, the import and the help). A file taken up while the sheet was open dressed them in the colours that were only being tried (`apply_config`), a sheet that was opened meanwhile
    /// was made in them, and a sheet that is put away without a save writes nothing that would take those colours from them. A window that wears any other look is left as it is: something
    /// else dressed it, and this does not know what.
    fn put_back_the_windows_in_the_colours_of_the_sheet(&mut self, cx: &mut Context<Self>) {
        let theme = self.local().read(cx).theme;
        self.in_settings_window(cx, |settings, _, cx| {
            if settings.wears() == edit::TRYING_ID {
                settings.set_theme(theme, cx);
            }
        });
        if let Some(sheet) = &self.customize {
            sheet.update(cx, |sheet, cx| {
                if sheet.wears() == edit::TRYING_ID {
                    sheet.set_theme(theme, cx);
                }
            });
        }
        if let Some(welcome) = &self.welcome {
            welcome.update(cx, |welcome, cx| {
                if welcome.wears() == edit::TRYING_ID {
                    welcome.set_theme(theme, cx);
                }
            });
        }
        if let Some(import) = &self.import {
            import.update(cx, |import, cx| {
                if import.wears() == edit::TRYING_ID {
                    import.set_theme(theme, cx);
                }
            });
        }
        if let Some(help) = &self.help {
            help.view.update(cx, |view, cx| {
                if view.wears() == edit::TRYING_ID {
                    view.set_theme(theme, cx);
                }
            });
        }
    }

    /// A side, light or dark, was picked in a window (`WorkspaceEvent::Appearance`) and the windows of the list wear it now: what is dressed in the first window's colours turns with it, as it
    /// does when the system turns (`system_look_is`) or a file is taken up (`apply_config`), and nothing else would tell it. The settings, the sheet of Customize and the sheets over the first
    /// window are dressed again, and the sheet that edits a look is drawn in what the side made of the colours it is trying. The side that is picked can be the one the first window keeps while its
    /// picker is only trying a look of the other side, and the picker goes on: the settings window beside it and the sheets over it are then dressed in the look that is kept
    /// (`theme_for_the_settings_window`, `theme_for_the_sheets`), since Esc puts back nothing on them. A window that still wears the colours of the sheet (the side picked was the one it
    /// keeps) has nothing new to give them: they are put in the look when the sheet is put away.
    pub(super) fn follow_the_side_picked(&mut self, cx: &mut Context<Self>) {
        let (theme, beside, choice) = {
            let workspace = self.local().read(cx);
            (workspace.theme, workspace.theme_for_the_settings_window(), workspace.theme_choice())
        };
        if theme.scheme == edit::TRYING_ID {
            self.sync_theme_editor(cx);
            return;
        }
        let sheets = self.theme_for_the_sheets(cx);
        let config = self.config.clone();
        let tell = |settings: &mut SettingsView, theme: crate::theme::Theme, cx: &mut Context<SettingsView>| {
            settings.set_theme(theme, cx);
            settings.show(&config, choice, cx);
        };
        self.in_settings_window(cx, |settings, _, cx| tell(settings, beside, cx));
        if let Some(sheet) = self.customize.clone() {
            sheet.update(cx, |sheet, cx| tell(sheet, theme, cx));
        }
        if let Some(welcome) = &self.welcome {
            welcome.update(cx, |welcome, cx| welcome.set_theme(sheets, cx));
        }
        if let Some(import) = &self.import {
            import.update(cx, |import, cx| import.set_theme(sheets, cx));
        }
        if let Some(help) = &self.help {
            help.view.update(cx, |view, cx| view.set_theme(sheets, cx));
        }
        self.sync_theme_editor(cx);
    }

    /// The colours that the first screen, the import and the help are dressed in, when they are made and whenever something dresses them again (a side picked elsewhere, a file taken up, the
    /// system turning): what the first window wears, except while the picker or the settings only try a look on it. The picker moves the window and nothing that is over it, so a look it only
    /// tries is not put on them by something else, where Esc would leave it on them for good: they wear the look the window keeps, as the settings window beside it does
    /// (`theme_for_the_settings_window`). The colours of the sheet that edits a look are the window's to preview, and these wear them as the window does: the sheet puts them back when it is
    /// put away (`put_back_the_windows_in_the_colours_of_the_sheet`).
    pub(super) fn theme_for_the_sheets(&self, cx: &App) -> crate::theme::Theme {
        let workspace = self.local().read(cx);
        if workspace.theme.scheme == edit::TRYING_ID { workspace.theme } else { workspace.kept_theme() }
    }

    /// The keyboard goes back to the place that had it when the sheet was opened, where the window can say that place is still there (a question of an agent that was waiting is not taken
    /// for the field of the Thread it is in), else to the pane that had it (`remark_focus_back` is the same for the sheet of a remark). The window's own handle (`self.focus`) holds
    /// nothing of a window that shows a machine: it is only drawn for a machine that is not up, so it cannot say what the window holds, and the workspace is asked instead.
    fn editor_gives_the_keyboard_back(&mut self, back_to: Option<gpui_kit::WeakFocusHandle>, on: &Entity<Workspace>, window: &mut Window, cx: &mut Context<Self>) {
        let place = back_to.and_then(|weak| weak.upgrade());
        on.update(cx, |workspace, cx| workspace.give_the_keyboard_back(place, window, cx));
    }

    /// The system turned while the sheet was open: the windows are put on the side it is on now, as they would have been.
    fn take_up_the_side(&mut self, side: Option<crate::theme::Appearance>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(side) = side {
            self.system_look_is(side, window, cx);
        }
    }

    fn on_theme_editor(&mut self, _: &Entity<ThemeEditorView>, event: &ThemeEditorEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            ThemeEditorEvent::Close => self.close_theme_editor(window, cx),
            ThemeEditorEvent::Preview(scheme) => self.wear_colours(scheme, window, cx),
            ThemeEditorEvent::Saved(id) => self.keep_saved_scheme(id, window, cx),
        }
    }

    /// The sheet wrote a look: the folder of looks is read again, so that the look is in the list now and not a moment later when the listening to the folder
    /// hears it, the window keeps the look as its own (written in the config, as a choice in the picker is), and the sheet is put away. Where the look
    /// cannot be found after all (its file was taken away in the same moment) the window goes back to the look it wore.
    fn keep_saved_scheme(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.schemes_woken(window, cx);
        let Some(open) = self.theme_editor.take() else { return };
        open.on.update(cx, |workspace, cx| workspace.keep_saved_look(id, window, cx));
        self.editor_gives_the_keyboard_back(open.back_to, &open.on, window, cx);
        self.take_up_the_side(open.flipped, window, cx);
        self.put_back_the_windows_in_the_colours_of_the_sheet(cx);
        cx.notify();
    }

    /// The window the sheet is for wears these colours, and the sheet, which is drawn in the window's colours, is told what they came to.
    fn wear_colours(&mut self, scheme: &Scheme, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = &self.theme_editor else { return };
        let theme = open.on.update(cx, |workspace, cx| {
            workspace.try_colours(scheme, window, cx);
            workspace.theme
        });
        open.view.update(cx, |view, cx| view.set_theme(theme, cx));
    }

    /// The window's colours are what they are now (the config was taken up, the glass changed): the sheet is drawn in them.
    pub(super) fn sync_theme_editor(&mut self, cx: &mut Context<Self>) {
        let Some(open) = &self.theme_editor else { return };
        let theme = open.on.read(cx).theme;
        open.view.update(cx, |view, cx| view.set_theme(theme, cx));
    }

    /// The sheet, while it is open, for a script (`themeeditor`) and for tests.
    pub fn theme_editor_view(&self) -> Option<Entity<ThemeEditorView>> {
        self.theme_editor.as_ref().map(|open| open.view.clone())
    }

    /// What the sheet says of itself, for a script, when it is open.
    pub(super) fn describe_theme_editor(&self, cx: &App) -> String {
        self.theme_editor.as_ref().map(|open| open.view.read(cx).describe()).unwrap_or_default()
    }
}
