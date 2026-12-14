//! The sections of the list of tabs at the side (`crate::list_memory`): a person makes a section, names it in the place of its heading, puts tabs in it, puts the sections in the order they
//! like and takes one away. The model keeps the names and who is in which; `sidebar::sections_in` makes a section a group with a heading of its own; this is what the window does about it: the
//! heading, its menu, the lines that a tab's menu has for it, and what a drop does.

use super::sidebar::{HEADING, HEADING_TOP, SIDE};
use super::*;
use crate::design::{self, Tone};
use crate::sidebar as model;
use crate::design::{Form, Shaped};

/// A section carried by its heading, to be let go on the heading of another, which it takes the place of.
#[derive(Clone)]
pub(super) struct DraggedSection {
    pub(super) name: String,
    pub(super) label: SharedString,
}

/// What a line of the menu of a section's heading does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SectionDo {
    Rename,
    Up,
    Down,
    Delete,
}

impl Workspace {
    /// Makes a section called `Section` (`Section 2` ... where that is taken) at the end of the sections and, with a tab, puts the tab in it. The name is asked at once, in the place of its
    /// heading, with the word selected: the person types over it, or leaves it as it is.
    pub(super) fn section_new(&mut self, tab: Option<u64>, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.list.fresh_name(tr!("Section"));
        let Some(name) = self.list.add(&typed) else { return };
        if let Some(tab) = tab {
            self.list.put(tab, Some(&name));
        }
        self.touch(cx);
        self.start_section_rename(&name, window, cx);
        cx.notify();
    }

    /// The tab goes into the section `name`, or out of the section it is in (`None`).
    pub(super) fn section_put(&mut self, tab: u64, name: Option<&str>, cx: &mut Context<Self>) {
        if self.list.put(tab, name) {
            self.touch(cx);
            cx.notify();
        }
    }

    /// A line of the section block of a tab's menu was picked: the tab goes into that section, and out of it when it was in it.
    pub(super) fn section_choose(&mut self, tab: u64, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        let taken = self.list.section_of(tab) == Some(name);
        self.section_put(tab, if taken { None } else { Some(name) }, cx);
    }

    /// The section is taken away: its tabs go back to the projects they are in.
    pub(super) fn section_delete(&mut self, name: &str, cx: &mut Context<Self>) {
        if self.renaming.as_ref().is_some_and(|renaming| renaming.section.as_deref() == Some(name)) {
            self.renaming = None;
        }
        if self.list.delete(name) {
            self.touch(cx);
            cx.notify();
        }
    }

    /// A section was let go on the heading of `target`: it takes that one's place, from above it goes under it and from below it goes over it, as a project does (`project_move`).
    pub(super) fn section_drop(&mut self, carried: &DraggedSection, target: &str, cx: &mut Context<Self>) {
        let order = self.list.names().to_vec();
        let Some(new_order) = project_move::reordered(&order, &carried.name, &target.to_string()) else { return };
        let before = project_move::follows(&new_order, &carried.name).cloned();
        if self.list.move_before(&carried.name, before.as_deref()) {
            self.touch(cx);
            cx.notify();
        }
    }

    /// A tab that was let go on a row of the list takes the section of that row, and none where that row is in none: a tab is dropped into a section among its rows and out of it among the
    /// others.
    pub(super) fn follow_section_of(&mut self, tab: u64, row: u64, cx: &mut Context<Self>) {
        if self.list.names().is_empty() {
            return;
        }
        let section = self.list.section_of(row).map(str::to_string);
        self.section_put(tab, section.as_deref(), cx);
    }

    /// The name that was typed for the section `old` is kept: the section is called so from now on and its tabs stay in it. A name that has nothing in it is no name, and one that another
    /// section has is said and not taken.
    pub(super) fn section_renamed(&mut self, old: &str, typed: &str, cx: &mut Context<Self>) {
        let Some(wanted) = crate::list_memory::clean(typed) else { return };
        if wanted == old {
            return;
        }
        match self.list.rename(old, &wanted) {
            Some(kept) => {
                // The tabs that were closed in it come back in it under its new name (`ClosedTab::section`).
                for closed in self.closed.iter_mut().filter(|closed| closed.section.as_deref() == Some(old)) {
                    closed.section = Some(kept.clone());
                }
                self.touch(cx);
            }
            None => cx.emit(WorkspaceEvent::Tell(tr_f!("A section named {name} is there already", name = wanted))),
        }
    }

    /// The name of a section is being typed, in the place of its heading.
    pub(super) fn start_section_rename(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.renaming.as_ref().is_some_and(|renaming| renaming.section.as_deref() == Some(name)) {
            return;
        }
        // One at a time.
        self.finish_rename(true, false, window, cx);
        let theme = self.theme;
        let field = cx.new(|cx| {
            let mut field = Field::new(tr!("Section name"), theme, 12.5, window, cx);
            field.preset(name, window, cx);
            field
        });
        field.update(cx, |field, cx| field.select_all(window, cx));
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        self.renaming = Some(Renaming { tab: u64::MAX, section: Some(name.to_string()), field, was: name.to_string() });
        cx.notify();
    }

    /// The heading of a section: its name over its tabs, in the type of the headings of the projects. Two presses on the name rename it in its place; a right press opens its menu; the
    /// heading is carried onto another to take its place, and a tab let go on it goes into the section. `at` is the number of the heading in the list, which scripts know it by.
    pub(super) fn section_heading(&self, group: &model::Group, at: usize, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let name = group.section.clone().unwrap_or_default();
        let field = self.renaming.as_ref().filter(|renaming| renaming.section.as_deref() == Some(name.as_str())).map(|renaming| renaming.field.clone());
        let renaming = field.is_some();
        let label = SharedString::from(name.clone());
        let carried = DraggedSection { name: name.clone(), label: label.clone() };
        let (rename_name, menu_name, section_target, tab_target) = (name.clone(), name.clone(), name.clone(), name);
        let heading = div()
            .id(("side-section", at))
            .relative()
            .mx(px(SIDE))
            // The name starts where the marks of the rows do.
            .px(px(super::card::calm::ROW_INSET))
            .h(px(HEADING))
            .pt(px(if renaming { 2.0 } else { HEADING_TOP }))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(design::XS))
            .text_size(px(11.0))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .text_color(theme.text_faint)
            .shaped(Form::Card)
            // A section or a tab that is carried over the heading lights it: that is where it would go.
            .drag_over::<DraggedSection>(move |style, _, _, _| style.bg(design::selected(&theme, Tone::Ground)))
            .drag_over::<DraggedTab>(move |style, _, _, _| style.bg(design::selected(&theme, Tone::Ground)))
            .child(match field {
                Some(field) => div()
                    .flex_1()
                    .min_w_0()
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| match event.keystroke.key.as_str() {
                        "enter" => {
                            cx.stop_propagation();
                            this.finish_rename(true, true, window, cx);
                        }
                        "escape" => {
                            cx.stop_propagation();
                            this.finish_rename(false, true, window, cx);
                        }
                        _ => {}
                    }))
                    .child(field)
                    .into_any_element(),
                None => div().min_w_0().truncate().child(label).into_any_element(),
            })
            .when(!renaming, |heading| {
                heading.cursor_pointer().on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    if event.click_count() >= 2 {
                        this.start_section_rename(&rename_name, window, cx);
                    }
                }))
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_section_menu(menu_name.clone(), event.position, window, cx);
                }),
            )
            .on_drag(carried, {
                let list = self.sidebar.scroll.clone();
                move |carried, grab, _, cx| {
                    let (label, grab) = (carried.label.clone(), (f32::from(grab.x), f32::from(grab.y)));
                    cx.new(|_| tab_hook::HookGhost::new(label, theme, grab, Default::default()).held_in(&list))
                }
            })
            .on_drop(cx.listener(move |this, carried: &DraggedSection, _, cx| {
                cx.stop_propagation();
                this.section_drop(carried, &section_target, cx);
            }))
            .on_drop(cx.listener(move |this, carried: &DraggedTab, _, cx| {
                cx.stop_propagation();
                this.section_put(carried.id, Some(tab_target.as_str()), cx);
            }));
        probe::named(heading, move || format!("side-section-{at}")).into_any_element()
    }

    /// The menu of a section's heading, open where it was asked for: Rename, the two lines that move the section, and Delete under a hairline. A line that has nowhere to go is shown and
    /// not pressed, as the lines that move a tab are.
    pub(super) fn open_section_menu(&mut self, name: String, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let place = self.list.names().iter().position(|have| *have == name);
        let (up, down) = (place.is_some_and(|place| place > 0), place.is_some_and(|place| place + 1 < self.list.names().len()));
        let lines: [(&'static str, &'static str, SectionDo, bool); 4] = [
            (tr!("Rename section"), "rename", SectionDo::Rename, true),
            (tr!("Move section up"), "move-up", SectionDo::Up, up),
            (tr!("Move section down"), "move-down", SectionDo::Down, down),
            (tr!("Delete section"), "delete", SectionDo::Delete, true),
        ];
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(200.0));
            for (label, key, what, enabled) in lines {
                if what == SectionDo::Delete {
                    menu = menu.separator();
                }
                let (line_this, line_name) = (this.clone(), name.clone());
                let icon = match what {
                    SectionDo::Rename => assets::PENCIL,
                    SectionDo::Up => assets::CHEVRON_UP,
                    SectionDo::Down => assets::CHEVRON_DOWN,
                    SectionDo::Delete => assets::TRASH,
                };
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let look = controls::MenuLook { icon: Some(icon), destructive: what == SectionDo::Delete, ..Default::default() };
                        probe::named(controls::menu_line(label, look, enabled, theme), move || format!("section-menu-{key}"))
                    })
                    .on_click(move |_, window, cx| {
                        line_this.update(cx, |this, cx| this.section_menu_do(what, &line_name, window, cx)).ok();
                    })
                    .disabled(!enabled),
                );
            }
            menu
        });
        self.show_tab_menu("section-menu", None, at, popup, window, cx);
    }

    /// Does what was picked in the menu of a section's heading, and closes the menu.
    fn section_menu_do(&mut self, what: SectionDo, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        match what {
            SectionDo::Rename => self.start_section_rename(name, window, cx),
            SectionDo::Up | SectionDo::Down => {
                if self.list.shift(name, if what == SectionDo::Up { -1 } else { 1 }) {
                    self.touch(cx);
                }
            }
            SectionDo::Delete => self.section_delete(name, cx),
        }
        cx.notify();
    }
}

/// The lines of the menu of a tab that have to do with sections: a caption, one line for each section (the one the tab is in ticked: pressing it takes the tab out) and
/// `New section`, which makes one with the tab in it. `sections` are the names with whether the tab is in each. They are one group of the menu (`sidebar::TAB_MENU_SECTIONS`).
pub(super) fn section_lines(sections: &[(String, bool)], tab: u64, this: gpui_kit::WeakEntity<Workspace>, theme: Theme) -> Vec<gpui_kit::component::menu::PopupMenuItem> {
    let mut lines = Vec::new();
    if !sections.is_empty() {
        lines.push(crate::controls::menu_item(move |_, _| probe::named(super::popover_kit::caption(tr!("Section"), theme), || "tab-menu-section-heading".to_string())).disabled(true));
    }
    for (index, (name, ticked)) in sections.iter().cloned().enumerate() {
        let line_this = this.clone();
        let chosen = name.clone();
        lines.push(
            crate::controls::menu_item(move |_, _| {
                let look = controls::MenuLook { icon: Some(if ticked { assets::CHECK } else { assets::BLANK }), ..Default::default() };
                probe::named(controls::menu_line(SharedString::from(name.clone()), look, true, theme), move || format!("tab-menu-section-{index}"))
            })
            .on_click(move |_, window, cx| {
                line_this.update(cx, |this, cx| this.section_choose(tab, &chosen, window, cx)).ok();
            }),
        );
    }
    let line_this = this;
    lines.push(
        crate::controls::menu_item(move |_, _| {
            let look = controls::MenuLook { icon: Some(assets::PLUS), ..Default::default() };
            probe::named(controls::menu_line(tr!("New section\u{2026}"), look, true, theme), || "tab-menu-section-new".to_string())
        })
        .on_click(move |_, window, cx| {
            line_this
                .update(cx, |this, cx| {
                    this.sidebar.menu = None;
                    this.focus_current(window, cx);
                    this.section_new(Some(tab), window, cx);
                })
                .ok();
        }),
    );
    lines
}
