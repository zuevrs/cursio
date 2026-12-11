//! A Project's colour (`build100_g3`, t3). The person picks one of eight in the menu that a right click opens on a project's name (the chip in
//! the bar, the group's name in the list of tabs) and it shows as a small mark on the chip, a mark after the group's name and a thin edge at the
//! left of each of the project's tabs. It tells WHICH project and nothing else: how an agent stands has its own colours (`waiting`, `done`,
//! `danger`) and is never drawn with one of these. The colours are `Theme::project`, each read 4.5 to 1 on every surface it is drawn on, in every
//! look. It is kept for the project's folder (`State::project_colours`) whether or not a tab of the project is open, as the lock is.

use super::*;
use crate::design::{Surface, Tone};
use crate::theme::{PROJECT_COLOURS, PROJECT_NAMES};
use std::collections::BTreeMap;
use crate::design::{Form, Shaped};

/// The colours the person gave, by the root folder of each project, as places in `Theme::project`.
#[derive(Default)]
pub(super) struct Colours {
    by_root: HashMap<PathBuf, usize>,
}

/// The place of a colour's word among the swatches: none for a word that this build does not know (a newer build had more of them).
pub(super) fn index_of(word: &str) -> Option<usize> {
    PROJECT_NAMES.iter().position(|known| *known == word)
}

/// The name of a colour as the menu and the tips say it.
pub(super) fn words_of(ix: usize) -> &'static str {
    [tr!("Red"), tr!("Orange"), tr!("Yellow"), tr!("Green"), tr!("Teal"), tr!("Blue"), tr!("Purple"), tr!("Pink")].get(ix).copied().unwrap_or("")
}

/// The colour that pressing the row of the menu with the keyboard gives next: the first, then each in turn, and after the last none.
pub(super) fn next_after(now: Option<usize>) -> Option<usize> {
    match now {
        None => Some(0),
        Some(ix) if ix + 1 < PROJECT_COLOURS => Some(ix + 1),
        Some(_) => None,
    }
}

/// What a press on a swatch gives: the swatch's colour, or none when the project has that one already (a colour chosen again is taken off,
/// as a mark's colour is in the menu of a pane's mark).
pub(super) fn after_press(now: Option<usize>, pressed: Option<usize>) -> Option<usize> {
    if pressed.is_some() && pressed == now { None } else { pressed }
}

impl Colours {
    /// The colours that stand when a window comes up: those of the layout whose word is one of this build's, and whose folder is there (`there`
    /// says so; a project that was removed or renamed has nothing behind its colour, and a Computer's folders cannot be looked at from here).
    pub(super) fn load(saved: &BTreeMap<String, String>, there: impl Fn(&Path) -> bool) -> Colours {
        let by_root = saved
            .iter()
            .filter_map(|(root, word)| {
                let (root, ix) = (PathBuf::from(root), index_of(word)?);
                there(&root).then_some((root, ix))
            })
            .collect();
        Colours { by_root }
    }

    /// The colour the project with this root has, when it has one.
    pub(super) fn get(&self, root: &Path) -> Option<usize> {
        self.by_root.get(root).copied()
    }

    /// Gives the project a colour, or takes it off (`None`). False when it had that one already.
    pub(super) fn set(&mut self, root: PathBuf, colour: Option<usize>) -> bool {
        match colour {
            Some(ix) => self.by_root.insert(root, ix) != Some(ix),
            None => self.by_root.remove(&root).is_some(),
        }
    }

    /// The colours as they are written down: by folder, each as its word, so that the same colours are the same file.
    pub(super) fn saved(&self) -> BTreeMap<String, String> {
        self.by_root
            .iter()
            .filter_map(|(root, ix)| Some((root.to_string_lossy().into_owned(), (*PROJECT_NAMES.get(*ix)?).to_string())))
            .collect()
    }

    /// Lets go of the colours of the folders that are gone, on this Mac. The folders are asked of the disk together, on a thread of its own and waited for a blink (`stuck_disk`): a folder on a mount that does
    /// not answer is not known to be gone, so its colour stays.
    pub(super) fn drop_gone(&mut self) {
        let roots: Vec<PathBuf> = self.by_root.keys().cloned().collect();
        let Some(there) = crate::stuck_disk::dirs_among("layout", &roots) else { return };
        let gone: std::collections::HashSet<PathBuf> = roots.into_iter().zip(there).filter(|(_, there)| !there).map(|(root, _)| root).collect();
        if !gone.is_empty() {
            self.by_root.retain(|root, _| !gone.contains(root));
        }
    }

    /// How many projects have a colour.
    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.by_root.len()
    }
}

/// The side of a swatch in the menu (with its ring) and of the colour in it.
const SWATCH: f32 = 24.0;
const SWATCH_INNER: f32 = 16.0;
/// The mark on the chip and in the list: as small as the dots that say a state, and no bigger.
const MARK: f32 = 7.0;
/// The thin edge at the left of a tab, and how far it keeps from the top and the bottom of the row.
const EDGE: f32 = 2.5;
const EDGE_INSET: f32 = 9.0;

impl Workspace {
    /// The colour the project with this root has (a place in `Theme::project`), when the person gave it one.
    pub(super) fn project_colour(&self, root: &Path) -> Option<usize> {
        self.colours.get(root)
    }

    /// What the project's colour is drawn with, in this look: none for no project, and none for one with no colour.
    pub(super) fn project_ink(&self, root: Option<&Path>) -> Option<Hsla> {
        let ix = self.colours.get(root?)?;
        self.theme.project.get(ix).copied()
    }

    /// The small mark of a project's colour, after its name on the chip and in the list; none where it has no colour.
    pub(super) fn project_mark(&self, root: Option<&Path>, name: String) -> Option<gpui_kit::AnyElement> {
        let ink = self.project_ink(root)?;
        Some(probe::named(widgets::dot(ink, MARK), move || name.clone()).into_any_element())
    }

    /// The thin edge at the left of a tab of a coloured project, to be laid in a row that is `relative`; none for a tab of no project or of one
    /// with no colour.
    pub(super) fn project_edge(&self, tab: &Tab, name: String) -> Option<gpui_kit::AnyElement> {
        let ink = self.project_ink(self.tab_group(tab))?;
        Some(
            probe::named(
                div().absolute().left_0().top(px(EDGE_INSET)).bottom(px(EDGE_INSET)).w(px(EDGE)).bg(ink),
                move || name.clone(),
            )
            .into_any_element(),
        )
    }

    /// What `describe` says of a tab's project colour: its word, when the project has one.
    pub(super) fn project_colour_word(&self, tab: &Tab) -> Option<&'static str> {
        let ix = self.colours.get(self.tab_group(tab)?)?;
        PROJECT_NAMES.get(ix).copied()
    }

    /// Lets go of the colours of the folders that are gone, on this Mac (a Computer's folders cannot be looked at from here).
    pub(super) fn drop_gone_colours(&mut self) {
        if self.machine.is_none() {
            self.colours.drop_gone();
        }
    }

    /// Gives the project with this root a colour, or takes it off. False when it was so already.
    pub(super) fn set_project_colour(&mut self, root: PathBuf, colour: Option<usize>, cx: &mut Context<Self>) -> bool {
        let changed = self.colours.set(root, colour);
        if changed {
            self.touch(cx);
            cx.notify();
        }
        changed
    }

    /// A swatch of the project's menu (or its row, with the keyboard) was pressed: the menu goes, and the colour is given.
    pub(super) fn project_colour_pick(&mut self, root: PathBuf, colour: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar.menu = None;
        self.focus_current(window, cx);
        let colour = after_press(self.colours.get(&root), colour);
        self.set_project_colour(root, colour, cx);
    }

    /// The row of the project's menu that gives it a colour: the word and what it is now over the eight swatches, and `No colour` to take it off.
    /// A press on a swatch gives that colour; the row itself, reached by the keys of the menu, gives the next one (`next_after`).
    pub(super) fn project_colour_row(root: PathBuf, now: Option<usize>, theme: Theme, this: gpui_kit::WeakEntity<Workspace>) -> gpui_kit::Div {
        let pick = {
            let (this, root) = (this.clone(), root.clone());
            move |colour: Option<usize>, window: &mut Window, cx: &mut gpui_kit::App| {
                let root = root.clone();
                this.update(cx, |this, cx| this.project_colour_pick(root, colour, window, cx)).ok();
            }
        };
        let swatches = (0..PROJECT_COLOURS).map(|ix| {
            let chosen = now == Some(ix);
            let pick = pick.clone();
            probe::named(
                div()
                    .id(("project-colour", ix))
                    .size(px(SWATCH))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .shaped(Form::Chip)
                    .cursor_pointer()
                    .border_2()
                    .border_color(if chosen { theme.text } else { gpui_kit::transparent_black() })
                    .when(!chosen, |this| controls::fade_fill(this, controls::hover_fill(&theme)))
                    .child(div().size(px(SWATCH_INNER)).shaped(Form::Mark).bg(theme.project[ix]))
                    .tooltip(widgets::tip_of(words_of(ix).to_string(), None, theme))
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        pick(Some(ix), window, cx);
                    }),
                move || format!("project-colour-{}", PROJECT_NAMES[ix]),
            )
            .into_any_element()
        });
        let none = {
            let pick = pick.clone();
            probe::named(
                div()
                    .id("project-colour-none")
                    .h(px(controls::HIT))
                    .px(px(controls::SM))
                    .flex()
                    .items_center()
                    .shaped(Form::Chip)
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .text_color(if now.is_some() { theme.text_dim } else { theme.text_faint })
                    .eased_hover_tone(&theme, Tone::Floating)
                    .child(tr!("No color"))
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        pick(None, window, cx);
                    }),
                || "project-colour-none".to_string(),
            )
        };
        div()
            .w_full()
            .py(px(controls::XS))
            .flex()
            .flex_col()
            .gap(px(controls::XS))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(12.5)).text_color(theme.text).child(tr!("Color")))
                    .child(none),
            )
            .child(div().flex().items_center().justify_between().children(swatches))
    }
}
