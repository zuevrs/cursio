//! The `...` in the head of the work panel: what is done to the panel itself and to the project's files and not to one file or change. A new file or folder in the project (the Files
//! tab, a folder of this computer: what the two quiet icons of the head did before the head had room for the tabs and the search only), and the panel over the whole window and back.
//!
//! The menu hangs from the right end of the head, under it, and is the library's (`PopupMenu`) with the lines of the bar's one menu (`controls::menu_line`); it is the window's one tab menu
//! (`show_tab_menu`), so no other menu stays open beside it.

use super::files_choice::Make;
use super::*;
use crate::design;

/// The layer of the menu (what a script and `TabMenu::layer` know it by).
pub(super) const PANEL_MENU: &str = "panel-menu";

/// What a line of the panel's menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PanelDo {
    New(Make),
    /// The panel over the whole window, or put back beside the panes (`toggle_files_fill`).
    Fill,
}

/// A line of the menu: its words, the name a script knows it by, what it does, its picture and the keys that do the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PanelLine {
    /// A hairline stands before this line.
    pub rule: bool,
    pub label: &'static str,
    pub key: &'static str,
    pub what: PanelDo,
    pub icon: &'static str,
    /// The command whose keys are said at the right of the line (`keymap::live::hint`).
    pub command: Option<&'static str>,
}

/// The lines of the menu: a new file and a new folder where the Files tab can make them (`can_make`), then the fill. The Changes tab has the fill only.
pub(super) fn panel_lines(files_tab: bool, can_make: bool, fills: bool) -> Vec<PanelLine> {
    let mut lines = Vec::new();
    if files_tab && can_make {
        lines.push(PanelLine { rule: false, label: tr!("New file"), key: "panel-new-file", what: PanelDo::New(Make::File), icon: assets::FILE_PLUS, command: None });
        lines.push(PanelLine { rule: false, label: tr!("New folder"), key: "panel-new-folder", what: PanelDo::New(Make::Folder), icon: assets::FOLDER_PLUS, command: None });
    }
    lines.push(PanelLine {
        rule: !lines.is_empty(),
        label: if fills { tr!("Put the panel back") } else { tr!("Fill the window") },
        key: "panel-fill",
        what: PanelDo::Fill,
        icon: if fills { assets::MINIMIZE } else { assets::MAXIMIZE },
        command: Some("toggle-files-fill"),
    });
    lines
}

impl Workspace {
    /// The `...` of the head: quiet like the other tools, lit while its menu is open, a stop of the Tab key. `rect` is the panel's box, which the menu hangs from.
    pub(super) fn more_tool(&self, rect: Rect, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let open = self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == PANEL_MENU);
        let button = probe::named(
            controls::icon_button("files-more", assets::MORE, theme)
                .selected(open)
                .tooltip(widgets::tip(tr!("More"), None, None, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.open_panel_menu(rect, window, cx))),
            || "files-more".to_string(),
        );
        self.card_stop("files-more", button, design::Form::Chip.corner(), window, cx, move |this, window, cx| this.open_panel_menu(rect, window, cx)).into_any_element()
    }

    /// Opens the menu under the head of the panel `rect`, its upper right corner at the head's right end (the window keeps it inside). A second press on the button puts it away, as the
    /// bar's menu is.
    pub(super) fn open_panel_menu(&mut self, rect: Rect, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == PANEL_MENU) {
            self.close_tab_menu(window, cx);
            return;
        }
        let lines = panel_lines(self.files.card.view == card::View::Files, self.can_make(), self.files.fills);
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let at = gpui_kit::point(px(rect.x + rect.w - design::SM), px(rect.y + super::files_view::DOCK_HEAD));
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(220.0));
            for line in lines.iter().cloned() {
                let (what, key) = (line.what, line.key);
                let this = this.clone();
                if line.rule {
                    menu = menu.separator();
                }
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(line.icon), keys: line.command.and_then(crate::keymap::live::hint).map(Into::into), ..Default::default() };
                        probe::named(controls::menu_line(line.label, look, true, theme), move || key.to_string())
                    })
                    .on_click(move |_, window, cx| {
                        this.update(cx, |this, cx| this.panel_menu_do(what, window, cx)).ok();
                    }),
                );
            }
            menu
        });
        self.show_tab_menu(PANEL_MENU, None, at, popup, window, cx);
        if let Some(menu) = self.sidebar.menu.as_mut() {
            menu.rises = Some(gpui_kit::Anchor::TopRight);
        }
    }

    /// A line of the menu was picked: the menu goes, and the keyboard with it, and what the line says is done.
    fn panel_menu_do(&mut self, what: PanelDo, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tab_menu(window, cx);
        match what {
            PanelDo::New(make) => self.new_open(make, window, cx),
            PanelDo::Fill => self.toggle_files_fill(window, cx),
        }
    }

    /// The menu of the panel is put away with the panel: it hangs from a head that is no longer there.
    pub(super) fn close_panel_menu(&mut self) {
        if self.sidebar.menu.as_ref().is_some_and(|menu| menu.layer == PANEL_MENU) {
            self.sidebar.menu = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(lines: &[PanelLine]) -> Vec<&'static str> {
        lines.iter().map(|line| line.key).collect()
    }

    #[test]
    fn the_files_tab_of_a_folder_here_can_make_a_file_or_a_folder_and_the_changes_tab_cannot() {
        assert_eq!(keys(&panel_lines(true, true, false)), ["panel-new-file", "panel-new-folder", "panel-fill"]);
        assert_eq!(keys(&panel_lines(false, true, false)), ["panel-fill"]);
        assert_eq!(keys(&panel_lines(true, false, false)), ["panel-fill"], "a folder on another computer is not made in from here");
    }

    #[test]
    fn the_fill_says_which_way_it_goes_and_a_hairline_stands_before_it_only_after_something() {
        let at_rest = panel_lines(true, true, false);
        let filling = panel_lines(true, true, true);
        assert_ne!(at_rest[2].label, filling[2].label, "the one line turns over");
        assert!(at_rest[2].rule && !at_rest[0].rule && !at_rest[1].rule);
        assert!(!panel_lines(false, true, false)[0].rule, "alone it has nothing to be set apart from");
    }
}
