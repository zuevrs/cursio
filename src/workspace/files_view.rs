use super::*;
use crate::controls::{Phase, Room, StateBlock, Way, Why, state_block};
use crate::design::{self, Lit, Surface as _, Tone};
use crate::keymap::live::tip_keys;
use crate::design::{Form, Shaped};
use crate::empty_steps::Empty;

/// How tall the head of the panel at the right is: it is ONE row, the switch between the files and the changes at the left and the tools and the way to put the panel away at the right.
pub(super) const DOCK_HEAD: f32 = 36.0;

/// What the Files tab says while the files are being read, in Cursor's file tree's place for it: a ring over the words, both in the middle of a box that is as wide as the panel and 72
/// points tall at the least, 8 in from its edges and 8 between the ring and the words, the words 13 over 18 in the quiet ink. The state block of the other panels has the ring beside
/// the words, and that is what the Sessions and the Changes keep.
fn files_reading(theme: &crate::theme::Theme, said: String) -> gpui_kit::AnyElement {
    probe::named(
        div()
            .w_full()
            .min_h(px(72.0))
            .p(px(design::SM))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(design::SM))
            .child(widgets::spinner(controls::ICON, theme.text_faint, "files-reading-ring"))
            .child(div().text_size(px(13.0)).line_height(px(18.0)).text_color(theme.text_faint).child(SharedString::from(said))),
        || "state-files-reading".to_string(),
    )
    .into_any_element()
}

impl Workspace {
    /// The folder that the panel waits for: the one of the pane in front when it has not answered where its files are rooted, on this computer (`files_rooted`).
    pub(super) fn files_waiting_for(&self) -> Option<PathBuf> {
        self.files.unanswered.clone().filter(|_| self.machine.is_none())
    }

    /// What the search says when the files of the project could not be read and nothing among those that are known goes with what was typed: that they did not load, what the Computer said, and
    /// `Try again`, which reads them once more. It is not what a project that has no such file says.
    fn files_index_failed(&self, failed: &files_read::IndexFailure, theme: &crate::theme::Theme, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let title = match &self.machine {
            Some(machine) => tr_f!("The files on {machine} did not load", machine = machine),
            None => tr!("The files did not load").to_string(),
        };
        let why = Why::said(&failed.why, SharedString::from(self.config.font.family.clone()));
        let again = Way::retry("files-index-failed-try-again", cx.listener(|this, _: &ClickEvent, _, cx| this.search_again(cx)));
        StateBlock::failed(Room::Panel, title, why, again, theme).named("state-files-index-failed").into_any_element()
    }

    /// What the panel says in place of the files of a folder that has not answered: that it is read, for the first moments, and that it is not answering once it has been out for so long that the window
    /// says it (`stuck_disk::not_answering`), with the folder's name in both. No tree is shown: the one that was is another folder's.
    fn files_unanswered(&self, folder: &Path, theme: &crate::theme::Theme) -> gpui_kit::AnyElement {
        let shown = super::files_panel::said_without_the_disk(folder);
        if crate::stuck_disk::not_answering(folder) {
            // The head of a state is a phrase without a full stop (`states_look_tests`); the toasts that say the same keep theirs.
            state_block(Phase::Empty, Room::Panel, tr_f!("{shown} is not answering", shown = shown), theme).icon(assets::FOLDER).named("state-files-unanswered").into_any_element()
        } else {
            probe::named(
                div().id("files-unanswered").flex_1().min_h_0().child(files_reading(theme, tr_f!("Reading {machine}\u{2026}", machine = shown))),
                || "state-files-unanswered".to_string(),
            )
            .into_any_element()
        }
    }
}

/// How wide and where the side panel's box is drawn when `done` of its `design::motion::SIDEBAR` opening has gone by: it grows
/// from the edge of the window it sits on (`from_left`: the left one, where the list is at the right), while the panes under it are resized once to their final place.
pub(super) fn eased_dock_box(from_left: bool, rect: Rect, done: f32) -> (f32, f32) {
    let way = design::motion::SIDEBAR.curve.at(done);
    let w = (rect.w * way).max(0.0);
    let x = if from_left { rect.x } else { rect.x + rect.w - w };
    (x, w)
}

// What is typed on the Files tree is a word: the letters within half a second of each other are a prefix (b5201).
mod type_ahead;
pub(super) use type_ahead::{TypedAhead, type_ahead_pick};

/// What a key typed in a list that has no field of its own (the Files tree, the Changes list) asks for: the letter, digit or sign that the key typed as the layout under the fingers made it (`key_char`: the
/// Russian layout types `п` where the English one has `g`), a capital with Shift, and with Ctrl and Alt held together, which is how Windows says AltGr (`ł`, `@`, `€`). Ctrl, Alt or the Command key alone is
/// a command of the window and not text; a key that typed nothing (an arrow), a space and an Enter are no letter.
pub(super) fn typed_letter(keystroke: &gpui_kit::Keystroke) -> Option<char> {
    let held = &keystroke.modifiers;
    if held.platform || held.function || held.control != held.alt {
        return None;
    }
    let mut typed = keystroke.key_char.as_deref()?.chars();
    let letter = typed.next().filter(|letter| !letter.is_whitespace() && !letter.is_control())?;
    typed.next().is_none().then_some(letter)
}

/// THE rule of a typed letter in a list that has no field of its own: the first row after `at` whose name begins with `letter`, coming round to the first row and ending at `at` itself (the one row that begins with it keeps
/// the pick). Capital and small are one letter, in any alphabet, and a letter is the same whether the name keeps it whole or as the letter and its mark (a disk may give `й` as `и` and a breve): the first letter of a name
/// is its first cluster, folded as the searches fold (`fold::lower`), and the key is the letter of the folded cluster's first character (a letter whose marks make no one character with it, `क` and a vowel sign, is the key of `क`).
/// `name_of` is the name of a row as it is shown, none for a row that has no name (a stop of the list that is a press and not a file). None when no row begins
/// with it: the pick stays, and the key is left to whoever else may use it.
pub(super) fn jump_to_letter(letter: char, at: usize, count: usize, name_of: impl Fn(usize) -> Option<String>) -> Option<usize> {
    let at = at.min(count.checked_sub(1)?);
    let wanted = crate::fold::lower(letter.encode_utf8(&mut [0; 4])).chars().next()?;
    (1..=count)
        .map(|step| (at + step) % count)
        .find(|&row| name_of(row).is_some_and(|name| crate::graphemes::clusters(&name).next().is_some_and(|(_, first)| crate::fold::lower(first).starts_with(wanted))))
}

/// The row that a key picks in a list that has no field of its own, when the key typed a letter that some row begins with: what the Files tree and the Changes list ask for, whatever the
/// layout under the fingers. `at` is the row that is picked, `name_of` the name of a row as it is shown (`jump_to_letter`).
pub(super) fn letter_pick(keystroke: &gpui_kit::Keystroke, at: usize, count: usize, name_of: impl Fn(usize) -> Option<String>) -> Option<usize> {
    jump_to_letter(typed_letter(keystroke)?, at, count, name_of)
}

/// What the panels beside the panes call the place that the pane in front is in, and which of two words they speak of it with. A place is
/// a project where a repository is, and then it has the project's name; anywhere else it is the folder that the pane's files are shown
/// for. So one folder has one name and one word in the head of the sessions, in the line of the funnel's menu and in the words of its
/// empty line, and in the files: not "No project" in one, "beta" in another, and "This project" in a third.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Place {
    pub(super) name: String,
    /// A repository is there: the place is a project. Else it is a folder (also one that a pane was started in, which is a project of the
    /// kind `Folder` that has no repository).
    pub(super) repository: bool,
}

impl Place {
    /// `found` is what was found for the pane (`projects::find_in`), `folder` the folder that its files are shown for, `label` what a project is called where it is drawn
    /// (`Workspace::folder_label`: `Config::project_label`, and for the folder that Cursio made for one assistant alone what that assistant is called now). Nothing when the window has neither.
    pub(super) fn of(found: Option<&projects::Found>, folder: Option<&Path>, label: impl Fn(&Path) -> String) -> Option<Place> {
        match (found, folder) {
            (Some(found), _) => Some(Place { name: label(&found.root), repository: found.kind == projects::Kind::Git }),
            (None, Some(folder)) => Some(Place { name: label(folder), repository: false }),
            (None, None) => None,
        }
    }

    /// The line of the funnel's menu of the sessions, for the choice of this place.
    pub(super) fn this(&self) -> &'static str {
        if self.repository { tr!("This project") } else { tr!("This folder") }
    }

    /// The empty Sessions list of this place (`empty_steps`).
    pub(super) fn empty(&self) -> crate::empty_steps::Empty {
        if self.repository { crate::empty_steps::Empty::SessionsInProject } else { crate::empty_steps::Empty::SessionsInFolder }
    }
}

/// The well that the name of a file is typed in, under the head: a field's own well (`controls::field_well`), the pocket of every field (`Surface::pocket`: the form fill and the form
/// border, the lit edge, one point and no ring, while the keyboard is in the field).
pub(super) fn search_well(theme: &Theme, focused: bool) -> gpui_kit::Div {
    div()
        .h(px(controls::CONTROL))
        .px(px(design::MD))
        .flex()
        .items_center()
        .gap(px(design::SM))
        .shaped(Form::Control)
        .text_size(px(12.5))
        .pocket(theme, focused)
}

impl Workspace {
    /// What the panels call the project of the pane in front: the name of its folder; the computer, on another computer that
    /// has none yet; and `nothing` where there is no folder to show.
    fn project_name(&self, nothing: &str) -> String {
        match (&self.machine, self.files.tree.as_ref()) {
            (_, Some(tree)) => self.folder_label(tree.root()),
            (Some(machine), None) => machine.clone(),
            (None, None) => nothing.to_string(),
        }
    }

    /// The place that the pane in front is in, as the panels at its sides name it (`Place`).
    pub(super) fn place(&self) -> Option<Place> {
        Place::of(self.focused_pane().and_then(|pane| pane.project.as_ref()), self.files.tree.as_ref().map(|tree| tree.root()), |root| self.folder_label(root))
    }

    /// What the panels call the place of the pane in front, as text for a scripted run: the project that the sessions are of (the sessions have no head of their own since his A1089a; the
    /// head of the files has the switch and the cross only, no name), and what the line of the funnel's menu says for it (`switch` in the text: the name scripts know it by).
    pub(super) fn describe_place(&self) -> String {
        format!("place: {} | switch {}\n", self.sessions_project_name("Sessions"), self.place().map_or("This project", |place| place.this()))
    }

    /// What the sessions call their project: the project of the pane in front (not the folder its files are at, which can
    /// be a folder inside it), the folder where there is no repository (the name that the files give it), the computer where that is
    /// not known (`project_name`), and `nothing` where there is no folder to show. The window's description and the line of its
    /// title both say it, so it is made here once.
    pub(super) fn sessions_project_name(&self, nothing: &str) -> String {
        match (&self.machine, self.files.tree.as_ref()) {
            (None, Some(_)) => self.place().map_or_else(|| projects::NO_PROJECT.to_string(), |place| place.name),
            _ => self.project_name(nothing),
        }
    }

    /// The frame of a panel: a raised tone on the ground, where `rect` is, to be given its head and what it shows.
    pub(super) fn dock_card(&self, id: &'static str, rect: Rect) -> Stateful<gpui_kit::Div> {
        let theme = self.theme;
        // A panel is a card as a pane is (`one_surface.rs`): a line on all four sides and a round corner at all four corners, in either style and on a ground. In the Glass the line is the
        // hairline that Rex has round a card in Dark and none in Light (`card_line`: a card is a fill one step off the ground there), and the panel is no lifted tone either.
        let outlined = self.card_has_outline();
        let floating = (self.files.fills || self.files.fill_glide.is_some()) && id == "files";
        div()
            .id(id)
            .when(floating, |card| card.occlude())
            // What F6 reads to tell which area has the keyboard (`focus_areas.rs`).
            .key_context("FilesPanel")
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .overflow_hidden()
            .flex()
            .flex_col()
            .when(floating, |card| {
                // Floating over panes uses the solid sheet surface and far shadow so glass windows never bleed underlying panes through.
                card.shaped(Form::Panel).sheet_tone(&theme).edge(&theme, Tone::Floating)
            })
            .when(!floating, |card| {
                // A panel is filled as a pane is and casts what a pane's card casts (`controls::card_lift`: Classic's soft shadow, none for the Glass of a Mac).
                card.shaped(Form::Control)
                    .bg(design::fill(&theme, Tone::Panel))
                    .shadow(controls::card_lift(&theme))
                    // The line round a panel is the design's one rim (`design::edge`: 7 per cent of the text mixed into the panel's own fill, one point inside the box) as the line round a pane is, where
                    // a card has one at all (`card_has_outline`). The Glass of a Mac had it and Classic had none (design65, his A949j: one rim, one look for the panes and both panels).
                    .when(outlined, |card| card.edge(&theme, Tone::Panel))
            })
    }

    /// The icon in the head that opens the search of the files: the field is the row under the head (`search_well`), and every key that opened the search before opens it now
    /// (`find_file`). It is lit while that row is open, it is always drawn (on the Changes tab too: it opens the Files tab at the search), and it is a stop of the Tab
    /// key as the field's own place was.
    fn find_tool(&self, open: bool, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let button = probe::named(
            controls::icon_button("files-search", assets::SEARCH, theme)
                .selected(open)
                .tooltip(widgets::tip(tr!("Find a file"), None, tip_keys("find-file", "\u{21e7}\u{2318}B"), theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.find_file(window, cx))),
            || "files-search".to_string(),
        );
        self.card_stop("files-search", button, Form::Chip.corner(), window, cx, |this, window, cx| this.find_file(window, cx)).into_any_element()
    }

    /// The row over the tree: the folder and, faint after it, its branch. It is the first level of the tree (a folder, as its folders are), as tall as every row is, and it folds the
    /// whole tree into itself and opens it again (a click, the arrow, Enter and Space on it). The name of the folder is the tree's own here: the bar, the head of the pane and the panel at the
    /// left say it for the project.
    fn root_row(&self, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let tree = self.files.tree.as_ref()?;
        let theme = self.theme;
        let folded = self.files.card.tree_folded;
        let name = SharedString::from(self.project_name(""));
        let branch = tree.branch().map(|branch| SharedString::from(branch.to_string()));
        let ink = files_list::icon_ink(self.config.file_icons, &name, true, &theme);
        let row = div()
            .id("files-root")
            .h(px(files_list::row_height()))
            .flex_none()
            .mx(px(6.0))
            .px(px(design::SM))
            .flex()
            .items_center()
            .gap(px(design::XS))
            .shaped(Form::of_height(files_list::row_height()))
            .cursor_pointer()
            .group("files-root-row")
            .lit_shaped(&theme, Lit::Row)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.fold_tree(cx)))
            // Its picture is a folder's in the tree: the arrow takes its place while the pointer is on the row, turned down while the tree is open.
            .child(files_list::folder_slot(
                &theme,
                glyph(if folded { assets::FOLDER } else { assets::FOLDER_OPEN }, controls::ICON, ink),
                if folded { 0.0 } else { 1.0 },
                false,
                false,
                SharedString::from("files-root-row"),
                "files-root-ring",
            ))
            .child(div().min_w_0().flex_shrink(1.0).truncate().text_size(px(files_list::NAME_SIZE)).text_color(theme.text).child(name))
            .children(branch.map(|branch| {
                div().min_w_0().flex_shrink(1.0).truncate().ml(px(design::XS)).text_size(px(11.5)).text_color(theme.text_faint).child(branch)
            }));
        let row = probe::named(row, || "files-root".to_string());
        Some(self.card_stop("files-root", row, Form::of_height(files_list::row_height()).corner(), window, cx, |this, _, cx| this.fold_tree(cx)).flex_none().into_any_element())
    }

    /// The tool that shuts every folder of the tree and leaves the rows of its first level (b5191, Cursor's "Collapse all folders"): quiet like the others, two chevrons that point at each other (the
    /// fold sign of the Changes list points one way, and says where a list goes), drawn before the `...` and the second of the tools to give way (the one that fills the window goes first).
    fn collapse_tool(&self, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let button = probe::named(
            controls::icon_button("files-collapse", assets::CHEVRONS_DOWN_UP, theme)
                .tooltip(widgets::tip_for_icon(tr!("Collapse all folders"), None, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.collapse_files_tree(cx))),
            || "files-collapse".to_string(),
        );
        self.card_stop("files-collapse", button, Form::Chip.corner(), window, cx, |this, _, cx| this.collapse_files_tree(cx)).into_any_element()
    }

    pub(super) fn files_close_tool(&self, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        // The cross says what it does and the key that does the same, as the bar's button of the panel does (`bar::files_tip`).
        let close_keys = crate::keymap::live::shown("toggle-files");
        let close_button = probe::named(
            controls::icon_button("files-close", assets::CLOSE, theme)
                .tip(tr!("Hide Files and Changes"), Some(close_keys).filter(|keys| !keys.is_empty()))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_files(window, cx))),
            || "files-close".to_string(),
        );
        self.card_stop("files-close", close_button, Form::Chip.corner(), window, cx,
            |this, window, cx| this.toggle_files(window, cx)).flex_none().into_any_element()
    }

    pub(super) fn files_fill_label(&self) -> &'static str {
        if self.files.fills { tr!("Open in panel") } else { tr!("Float") }
    }

    /// Keep a labelled toggle where room permits and the keyboard stop in both forms.
    pub(super) fn fill_tool(&self, shown: f32, label: Option<&'static str>, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let filling = self.files.fills;
        // Escape puts the panel back only where the keyboard is in it: a plugin's page keeps its own keys.
        let escape = self.escape_puts_the_fill_back().then(|| tr!("Escape does it too"));
        let title = if self.files.card.assistant.is_some() { self.files_fill_label() }
            else { label.unwrap_or_else(|| super::files_fill::fill_words(filling)) };
        let tip = widgets::tip(title, escape, tip_keys("toggle-files-fill", "\u{21e7}\u{2318}M"), theme);
        let toggle = cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_files_fill(window, cx));
        let button = if let Some(label) = label {
            let icon = if !filling { assets::MAXIMIZE } else if self.files.at.get().left() { assets::PANEL_LEFT } else { assets::PANEL_RIGHT };
            controls::chip("files-fill", label, theme).icon(icon).tooltip(tip).on_click(toggle).into_any_element()
        } else {
            controls::icon_button("files-fill", super::files_fill::fill_glyph(filling), theme).tooltip(tip).on_click(toggle).into_any_element()
        };
        let button = probe::named(div().flex_none().child(button), || "files-fill".to_string());
        let stop = self.card_stop("files-fill", button, Form::Chip.corner(), window, cx, |this, window, cx| this.toggle_files_fill(window, cx));
        div().flex_none().opacity(shown).child(stop).into_any_element()
    }

    /// Shuts every folder of the tree but the root, as the tool of the head does: the rows are made again from what each folder had, and the one that was picked stays only if it is still a row.
    pub(super) fn collapse_files_tree(&mut self, cx: &mut Context<Self>) {
        if self.files.tree.as_mut().is_some_and(|tree| tree.collapse_all()) {
            self.sync_files_list(cx);
            cx.notify();
        }
    }

    /// The root row folds the tree into itself, or opens it again.
    pub(super) fn fold_tree(&mut self, cx: &mut Context<Self>) {
        self.files.card.tree_folded = !self.files.card.tree_folded;
        cx.notify();
    }

    /// What a script is told of the root row: the folder, its branch where it is known, and whether the tree is open.
    pub(super) fn root_describe(&self, out: &mut String, cx: &gpui_kit::App) {
        let Some(tree) = self.files.tree.as_ref() else { return };
        let branch = tree.branch().map(|branch| format!(" {branch}")).unwrap_or_default();
        out.push_str(&format!("files root: {}{branch} ({})\n", self.project_name(""), if self.files.card.tree_folded { "folded" } else { "open" }));
        // The tree has a column of its own in the Files tab while no search is on (`files_split`): how wide it is drawn.
        let panel = self.files.drawn.get();
        if panel > 0.0 && self.files_query(cx).is_empty() {
            out.push_str(&format!("files tree: {:.0} wide\n", files_panel::tree_width(self.files.tree_width, panel)));
        }
        // The line of a folder with nothing in it (`empty_folder`), which the body says when there are no rows and no search is on.
        if self.files_query(cx).is_empty() && !self.files.card.tree_folded && !(self.files.list.is_some() && self.files.list_rows > 0) {
            out.push_str(&format!("files state: {}\n", self.empty_folder_words()));
        }
    }

    /// The line under the root row of a folder with nothing to list: that it is empty, or, when the folder is not there or will not be opened, that.
    fn empty_folder_words(&self) -> String {
        match self.files.tree.as_ref().and_then(|tree| tree.root_shut()) {
            Some(std::io::ErrorKind::NotFound) => crate::empty_steps::pair(Empty::FilesGone).said(&[]),
            Some(kind) => files_list::shut_words(kind),
            None => crate::empty_steps::pair(Empty::FilesNothing).said(&[]),
        }
    }

    /// What stands under the root row of a folder with nothing in it: one line, level with the names a tree would have there, and the one action (a pair of `empty_steps`). An empty folder is where a
    /// new file is most wanted; a folder that is gone or did not open offers the way to another project, and a folder on another computer is not made in from here, so there it is the line only.
    fn empty_folder(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let shut = self.files.tree.as_ref().and_then(|tree| tree.root_shut());
        let step = match shut {
            Some(std::io::ErrorKind::NotFound) => self.next_step(Empty::FilesGone, &[], None, cx),
            Some(kind) => self.next_step(Empty::FilesShut, &[], None, cx).says(files_list::shut_words(kind)),
            None if self.machine.is_some() => self.next_step(Empty::FilesNothingElsewhere, &[], None, cx),
            None => self.next_step(Empty::FilesNothing, &[], Some(|this, window, cx| this.new_open(super::files_choice::Make::File, window, cx)), cx),
        };
        step.inset(files_list::INDENT + 2.0).into_any_element()
    }

    /// The files and the changes of the project, a panel at the right of the panes. Its head is the switch between the two (with how
    /// many files have changed beside Changes), the chip of the pull request when the branch has one, and the way to put the panel
    /// away where the bar's Files button is not over the head (`head_row::dock_close_drawn`): no name of the project (the bar, the pane's head and the panel at the left say it), no branch and no second count.
    pub(super) fn render_files(&self, rect: Rect, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        if let Some(panel) = &self.files.card.assistant {
            return self.ease_files_card(self.assistant_files_view(panel, rect, window, cx), rect);
        }
        // While the folder of the pane in front has not answered the panel has no tree to show: the one it holds is the folder's before it, and its files are not this folder's (`files_waiting_for`).
        let waiting_for = self.files_waiting_for();
        let tree = self.files.tree.as_ref().filter(|_| waiting_for.is_none());
        let view = self.files.card.view;
        // Where the Thread in front works in more than one repository a row of words over the body names them and turns the panel to one (`project_repos`); the body has that much less room.
        let repo_row = self.repo_bar(view, window, cx);
        let above = if repo_row.is_some() { project_repos::BAR_HEIGHT } else { 0.0 };
        let body_rect = Rect { h: (rect.h - above).max(0.0), ..rect };
        let query = self.files_query(cx);
        let searching = !query.is_empty();
        // The count of what has changed is the switch's (`Changes 3`). `changed_only` (the tree lists only those files) is set by nothing
        // since the chip of the head went; its readers stay for the quiet text button that may come back for it.
        let changed = tree.map_or(0, |tree| tree.changed());
        let only = self.files.changed_only && changed > 0;
        // What the head has room for at this width (`card::head_fit`): where it is crowded, the words of the chip of the pull request are
        // cut with an ellipsis first, then the count of the changes goes, and last the chip. The way to put the panel away is never clipped.
        // The room is that of the words of the count (`3,000+` where the list was cut), not of the number alone.
        let digits = self.changes_badge().map_or(0, |badge| badge.chars().count());
        // The tabs of plugins that stand in the switch keep their room: the chip and the count give way for them.
        let tabs = self.plugin_tabs();
        // Where the bar's buttons stand over the head of this card (the Glass of a Mac, `head_row.rs`) the head has that much less room, and keeps clear of them: while the panel fills
        // the window too, for the buttons are over the right end of its head as they were over the card's.
        let under_group = self.files_under_the_group(rect);
        // In a window in one row with the panel at the left of the panes it is the first card at the left and wears the window's corner (`corner_of_files`): the room of the window's buttons
        // and the corner's buttons stand before the switch and take that much of the head, a place to take the window by is the room of the buttons, and the head is as tall as a pane's, which is
        // the row the window's buttons are centred in (`note_one_row`).
        let corner = self.corner_of_files();
        // A pane's head stands inside the card's border of one point, and this card draws its line over its box and holds no border: the head that wears the corner takes that point at its top and its left,
        // so the buttons of the corner stand where they stood in the head of the pane that wore it, and pressing one never moves it.
        let rim = if corner.is_some() { design::rhythm::RIM } else { 0.0 };
        let corner_taken = corner.map_or(0.0, |corner| super::one_row::corner_room(corner.pad, design::SM, self.corner_button_count(), design::pane_head().gap) + rim);
        // The bar's Files button, as the last frame left it: where it is not drawn (hidden, or no room for it) the cross is the way to put the panel away.
        let files_away = self.bar_away.borrow().contains(&"files");
        let shown = plugin_panels::tabs_in_switch(rect.w - under_group - corner_taken, &tabs);
        let extra = plugin_panels::switch_extra(&tabs, shown);
        // The tools of the head are the search sign (with a folder to look in), the one that shuts the folders, the one that fills the window and the `...`, quiet icons at its right end. They keep their room
        // before the count and the chip, except the one that fills the window, which is the first of all to give way (`card::head_plan`: the `...` has it as a line); the rest of the head is laid out with
        // what is left, and the switch and the way to put the panel away are never given up for them.
        let in_tree = tree.is_some() && view == card::View::Files;
        // The tool that shuts every folder belongs to the tree of the Files page: the Changes page, and a panel with no folder to look in, ask for fewer. The one that fills the window is not
        // offered where it cannot be had (a window in one row), and while it is had it is the way back and is kept first.
        let filling = self.files.fills;
        let can_fill = filling || !self.one_row(f32::from(crate::scale::viewport(window).width));
        let close_drawn = super::head_row::dock_close_drawn(rect.w, under_group + corner_taken, extra, files_away);
        let page = card::ToolPage { tree: tree.is_some(), folders: in_tree, can_fill, filling };
        let (tools, fit) = card::head_plan(rect.w - under_group - corner_taken, extra, close_drawn, digits, self.files.card.ship.pr().is_some(), page);
        let label = self.files_fill_label();
        let (refresh, words) = card::sheet_tools(rect.w - under_group - corner_taken, extra, tools, fit, digits,
            super::bar::text_width(window, label, 12.5, true));
        let folder = tree.map(|tree| {
            let mut path = self.folder_label(tree.root());
            if view == card::View::Files && let Some(file) = self.preview_path()
                && let Ok(relative) = file.strip_prefix(tree.root()) {
                for part in relative.iter() {
                    path.push_str("  ›  ");
                    path.push_str(&part.to_string_lossy());
                }
            }
            path
        });
        // The search sign is there only where there is a folder to look in.
        let find_drawn = tools.find;
        // The field of the search is the row under the head while it has the keyboard or holds words, and is folded into the icon of the head otherwise.
        let field = self.files.search.clone().filter(|_| in_tree);
        let search_open = field.as_ref().is_some_and(|field| searching || field.read(cx).focus.is_focused(window));
        let corner_buttons = if corner.is_some() { self.corner_buttons(cx) } else { Vec::new() };
        // What waits in the head (`quiet::WAITING`) is brought by the pointer anywhere on the head and by the keyboard on any stop of it, and stays while the panel fills the window, where the one
        // that fills it is the way back.
        let head_pointed = window.use_keyed_state("files-head-pointed", cx, |_, _| false);
        let head_brought = super::quiet::brought(*head_pointed.read(cx), self.head_has_keys(window, cx), filling);
        let fill_in = if super::quiet::waits("files-fill") { super::quiet::reveal(("files-head-shown", 0), head_brought, window, cx) } else { 1.0 };
        let header = div()
            .id("files-head")
            .h(px(if corner.is_some() { design::pane_head().height + rim } else { DOCK_HEAD }))
            .flex_none()
            .relative()
            .pt(px(rim))
            .pl(px(corner.map_or(design::SM, |corner| corner.pad + rim)))
            .pr(px(design::SM + under_group))
            .flex()
            .items_center()
            // The room of the window's buttons takes the window by, then the corner's own buttons stand as they do in the head of a pane, before the switch.
            .children(corner.and_then(|corner| self.corner_drag(corner)))
            .when(!corner_buttons.is_empty(), |header| {
                let gap = design::pane_head().gap;
                header.child(div().flex_none().flex().items_center().gap(px(gap)).mr(px(gap)).children(corner_buttons))
            })
            .child(self.card_switch(fit.count, shown, window, cx))
            // The stretch that no control stands on: a double press on it does what the Fill button does (`head_press`).
            .child(probe::named(
                div().id("files-head-bare").flex_1().min_w_0().h_full().flex().items_center().overflow_hidden()
                    .when_some(folder, |bare, path| bare.child(div().mx(px(design::SM)).min_w_0().truncate()
                        .text_size(px(12.0)).text_color(theme.text_dim).child(path)))
                    .when(can_fill, |bare| Self::fills_on_double_press(bare, cx)),
                || "files-head-bare".to_string(),
            ))
            // The pull request of the branch, when it has one: its number and how its checks stand.
            .children(self.ship_chip(cx).filter(|_| fit.chip))
            // The tools, quiet icons that stand together at the right of the head: find a file, shut the folders, fill the window, and the `...` with what is done to the panel (`panel_menu.rs`).
            .when(tools.count() > 0 || refresh, |header| {
                header.child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .when(tools.find, |row| row.child(self.find_tool(search_open, window, cx)))
                        .when(tools.collapse, |row| row.child(self.collapse_tool(window, cx)))
                        .when(tools.more, |row| row.child(self.more_tool(rect, window, cx)))
                        .when(refresh && view != card::View::Plugin, |row| {
                            let refresh = controls::icon_button("files-refresh", assets::RELOAD, theme).tip(tr!("Refresh"), None)
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.refresh_files_panel(cx)));
                            row.child(self.card_stop("files-refresh", probe::named(refresh, || "files-refresh".to_owned()),
                                Form::Chip.corner(), window, cx, |this, _, cx| this.refresh_files_panel(cx)))
                        })
                        .when(tools.fill, |row| row.child(self.fill_tool(if words { 1.0 } else { fill_in }, words.then_some(label), window, cx))),
                )
            })
            // Not where the bar's Files button is over the head: it puts the panel away from right there, and a cross beside it would be a second way to do one thing (his A899e). Nor where the room is taken
            // (`dock_close_fits`): a button that cannot be pressed is not drawn.
            .when(close_drawn, |header| header.child(div().flex_none().ml(px(design::SM)).child(self.files_close_tool(window, cx))))
            .on_hover(move |now, _, cx| {
                head_pointed.update(cx, |pointed, cx| {
                    if *pointed != *now {
                        *pointed = *now;
                        cx.notify();
                    }
                });
            });
        // Where a file is looked for by a few letters of its name: the field is the row under the head while it has the keyboard or holds words (`search_open`), and the icon of the
        // head (`find_tool`) is all of it otherwise. The line round the well is the ring of the keyboard, drawn while the keyboard is in it and not at rest (design65, his A949j).
        let search = field.filter(|_| search_open).map(|field| {
            let focused = field.read(cx).focus.is_focused(window);
            probe::named(
                search_well(&theme, focused)
                    .id("files-search-row")
                    .mx(px(design::SM))
                    .mb(px(design::SM))
                    .flex_none()
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, window, cx| {
                            this.find_file(window, cx);
                            cx.stop_propagation();
                        }),
                    )
                    .child(glyph(assets::SEARCH, controls::ICON, theme.text_faint))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                                this.search_key(event, window, cx);
                            }))
                            .child(field),
                    )
                    .when(searching, |row| {
                        row.child(probe::named(
                            controls::small_button("files-search-clear", assets::CLOSE, theme)
                                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.end_search(window, cx))),
                            || "files-search-clear".to_string(),
                        ))
                    }),
                || "files-search-field".to_string(),
            )
        });
        // What went wrong in reaching the other computer: what it is, what the computer said in a line under it, and the button that
        // mends it (to ask again now, to sign in by hand where a login was refused, or to update the Cursio over there).
        let mono = SharedString::from(self.config.font.family.clone());
        let trouble = self.files.trouble.as_ref().map(|trouble| {
            let why = Why::said(trouble, mono.clone());
            let failed = if self.machine.is_some() && crate::far::is_older(trouble) {
                // It answered: it is the Cursio there that is older, and no asking again mends that. Putting this one there does.
                let title = match self.machine.as_deref() {
            Some(machine) => tr_f!("The Cursio on {machine} is older than this one", machine = machine),
            None => tr!("The Cursio on that computer is older than this one").to_string(),
        };
                let update = Way::new("files-update-there", tr!("Update Cursio"), cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.computer_do(crate::settings_ui::Computing::Update, cx)
                }));
                StateBlock::failed(Room::Panel, title, why, update, &theme)
            } else {
                let title = match &self.machine {
                    Some(machine) => tr_f!("The files on {machine} did not load", machine = machine),
                    None => tr!("The files did not load").to_string(),
                };
                if self.files_ask_a_login(trouble) {
                    // A login that is refused to the files alone: they have a connection of their own, so the Thread can be well and the heading of the Computer, which speaks for the Thread, offers nothing.
                    // The line that signs in by hand is offered here as the heading offers it, and `Try again` stays for the person who signed in some other way.
                    let sign_in = Way::new("files-set-up", tr!("Set up in a Terminal tab"), cx.listener(|this, _: &ClickEvent, _, cx| this.files_sign_in(cx)));
                    StateBlock::failed(Room::Panel, title, why, sign_in, &theme).also(
                        "files-try-again",
                        tr!(controls::RETRY),
                        cx.listener(|this, _: &ClickEvent, _, cx| this.files_again(cx)),
                    )
                } else {
                    let again = Way::retry("files-try-again", cx.listener(|this, _: &ClickEvent, _, cx| this.files_again(cx)));
                    StateBlock::failed(Room::Panel, title, why, again, &theme)
                }
            };
            failed.named("state-files-failed")
        });
        // A floating list uses the whole card. Only keep a second column when there is a file to read.
        let wide = filling && in_tree && self.previewing() && rect.w >= files_fill::SHEET_SPLIT;
        let split = wide || (!filling && in_tree && !searching);
        let file_open = view == card::View::Files && self.previewing() && (!searching || wide);
        let columns = if split {
            files_panel::files_columns(rect.w, self.files.tree_width, file_open)
        } else if file_open {
            files_panel::Columns::File
        } else {
            files_panel::Columns::Tree
        };
        let tree_w = match columns {
            files_panel::Columns::Both(width) => width,
            _ => rect.w,
        };
        let read_room = match columns {
            files_panel::Columns::Both(width) => rect.w - width,
            _ => rect.w,
        };
        // What the file was drawn as, for the scripted runs and for the keyboard that it holds (`file_is_in_panel`); none where no file is drawn.
        let seen = |tree: f32| files_panel::ReadSeen { panel: rect.w, tree, file: read_room };
        let read = file_open.then(|| self.render_preview(Rect::new(0.0, 0.0, read_room, (body_rect.h - DOCK_HEAD).max(0.0)), window, cx));
        self.files.read_seen.set(None);
        let body = match tree {
            _ if view == card::View::Plugin => self.plugin_body(cx),
            _ if waiting_for.is_some() => self.files_unanswered(waiting_for.as_deref().unwrap_or(Path::new("")), &theme),
            _ if view == card::View::Changes => self.changes_body(body_rect, window, cx),
            None => match (&self.machine, &self.files.trouble) {
                (Some(machine), None) if self.far.is_some() => files_reading(&theme, tr_f!("Reading {machine}\u{2026}", machine = machine)),
                (Some(machine), None) => card::computer_gone(machine, "files", "files-open-computers", theme, cx).into_any_element(),
                (Some(_), Some(_)) => div().flex_1().min_h_0().children(trouble).into_any_element(),
                (None, _) => self.next_step(Empty::FilesNoFolder, &[], None, cx).into_any_element(),
            },
            Some(tree) if searching => {
                // The files of the project are read out of the way of the window, and what is found while they are is of what has
                // been read so far: the panel says so.
                let whole = matches!(&self.files.index, Some(index) if index.root == tree.root() && !index.partial);
                // The files that could not be read are not on their way and are not none: the panel says so, with why and `Try again`, and what is found among the files that were known stays listed.
                let failed = self.files.index_failed.clone().filter(|failed| !whole && failed.root == tree.root());
                let reading = !whole && failed.is_none();
                let list = if self.files.found.is_empty() {
                    div()
                        .flex_1()
                        .min_h_0()
                        .child(if let Some(failed) = &failed {
                            self.files_index_failed(failed, &theme, cx)
                        } else if reading {
                            // A read that stands still (a disk that does not answer) says so after a while and has `Try again`, which lets it go and reads the files once more.
                            match self.files.reading.as_ref().and(self.files.reading_slow.as_ref()).filter(|watch| watch.is_slow()) {
                                Some(watch) => {
                                    let again = || Way::retry("files-index-try-again", cx.listener(|this, _: &ClickEvent, _, cx| this.search_again(cx)));
                                    controls::waiting_block(Some(watch), Room::Panel, tr!("Reading the files\u{2026}"), again, &theme)
                                        .named("state-files-index-reading")
                                        .into_any_element()
                                }
                                None => files_reading(&theme, tr!("Reading the files\u{2026}").to_string()),
                            }
                        } else {
                            self.next_step(Empty::FilesNoMatch, &[("query", &query)], Some(Self::end_search), cx).into_any_element()
                        })
                        .into_any_element()
                } else {
                    let index = self.files.index.as_ref();
                    let cut = index.is_some_and(|index| !index.partial && crate::disk::index_is_full(index.files.len()));
                    let mut list = div()
                        .id("files-found")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(&self.files.results)
                        .px(px(6.0))
                        .pb(px(8.0))
                        .flex()
                        .flex_col();
                    for (ix, at) in self.files.found.iter().enumerate() {
                        if let Some(relative) = index.and_then(|index| index.files.get(*at)) {
                            list = list.child(self.found_row(ix, relative, tree.root(), &query, cx));
                        }
                    }
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .child(probe::named(
                            div()
                                .id("files-count")
                                .flex_none()
                                .px(px(14.0))
                                .pb(px(4.0))
                                .text_size(px(11.0))
                                .text_color(theme.text_faint)
                                .child(SharedString::from(if failed.is_some() {
                                    found_failed_said(self.files.found_all, cut)
                                } else {
                                    found_said(self.files.found.len(), self.files.found_all, reading, cut)
                                })),
                            || "files-count".to_string(),
                        ))
                        .child(widgets::scrolling(list, &self.files.results))
                        .into_any_element()
                };
                // The keys are the table's (`design::keys_line`, and the act has the one name here too: `card::ADD_TO_PROMPT`); on another computer the computer is
                // the first thing the line says.
                let keys = design::keys_line::words(design::keys_line::FILES);
                let keys = match &self.machine {
                    Some(machine) => format!("{machine} \u{b7} {keys}"),
                    None => keys,
                };
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(list)
                    .children(self.choice_bar(cx))
                    .child(design::keys_line::foot(&theme, Tone::Panel, |line| line.child(SharedString::from(keys))))
                    .into_any_element()
            }
            Some(tree) => match self.files.list.clone() {
                Some(list) if self.files.list_rows > 0 => {
                    // A weak handle: the tree keeps the closure that draws its rows (`Tree::item` puts it into the tree's state, which
                    // `files.list` holds), and these two closures are in what that one holds. A strong handle made a ring of the window,
                    // the list and the closures, and a window whose files had been drawn was never let go of when it was closed.
                    let this = cx.entity().downgrade();
                    let tree_focus = self.card_stop_handle("files-tree", cx);
                    let tree_focused = tree_focus.is_focused(window);
                    // A folder that is opening or shutting is drawn again as soon as this frame is done, for as long as its move lasts.
                    if self.files.moving.is_some() && !widgets::step_mode() {
                        window.request_animation_frame();
                    }
                    let shown = files_list::Shown {
                        theme,
                        root: tree.root().to_path_buf(),
                        listed: only,
                        looks: self.files.looks.clone(),
                        chosen: Rc::new(self.files.card.chosen.iter().cloned().collect()),
                        focused: tree_focused,
                        menu_open: self.files_menu.is_some(),
                        // A click reads the file; one with ⌘ held picks it with others to be sent to the agent together, and one with
                        // Shift held picks the run of files from the one that was clicked last.
                        clicked: Rc::new({
                            let this = this.clone();
                            move |path, click, window, cx| {
                                let path = path.to_path_buf();
                                this.update(cx, |this, cx| match click {
                                    files_list::Click::Pick => this.file_chosen(&path, cx),
                                    files_list::Click::Range => this.file_ranged(&path, cx),
                                    files_list::Click::Read => {
                                        this.file_anchored(&path);
                                        this.file_clicked(&path, false, window, cx);
                                    }
                                    // The copy of an open folder that sticks to the top of the list: it shuts the folder as the folder's own row does, and the list comes back to its row.
                                    files_list::Click::Fold => this.files_fold_from_top(&path, window, cx),
                                })
                                .ok();
                            }
                        }),
                        menu: Rc::new(move |path, dir, at, window, cx| {
                            this.update(cx, |this, cx| this.open_files_menu(path, dir, at, window, cx)).ok();
                        }),
                        width: if split { tree_w } else { rect.w },
                        icons: self.config.file_icons,
                        moving: self.files.moving.clone(),
                    };
                    let tree_box = div()
                        .id("files-tree-stop")
                        .key_context(controls::stop_context("files-tree"))
                        .track_focus(&tree_focus)
                        .tab_stop(true)
                        .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                            this.files_tree_key(event, window, cx);
                        }))
                        .flex_1()
                        .min_h_0()
                        .px(px(6.0))
                        .pb(px(8.0))
                        .child(files_list::view(&list, shown, window, cx));
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .children(trouble)
                        // The root row is the first level of the tree; the line that a new file or folder is named in stands under it, near the buttons that ask for it (they are in the head,
                        // and the foot is gone). A tree folded into its root row has no body.
                        .children(self.root_row(window, cx))
                        .children(self.new_row(window, cx))
                        .children((!self.files.card.tree_folded).then_some(tree_box))
                        .children(self.choice_bar(cx))
                        .into_any_element()
                }
                // An empty folder is where a new file is most wanted: under the root row it says so in one faint line and has the one quiet action, "New file".
                _ => div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .children(self.root_row(window, cx))
                    .children(self.new_row(window, cx))
                    .children((!self.files.card.tree_folded).then(|| self.empty_folder(cx)))
                    .into_any_element(),
            },
        };
        let body = match (split, columns, read) {
            (true, files_panel::Columns::Both(width), read) => {
                self.files.read_seen.set(read.is_some().then(|| seen(width)));
                self.files_split(body, width, read, cx)
            }
            (true, files_panel::Columns::File, Some(read)) | (false, _, Some(read)) => {
                self.files.read_seen.set(Some(seen(0.0)));
                self.files_read_alone(read)
            }
            _ => body,
        };
        let mut body_box = div().flex_1().min_h_0().flex().flex_col().child(body);
        // Where the Changes view says one sentence in place of its list, the body of the card holds the list's keyboard handle, and Escape gives the
        // keyboard back to the pane. A handle that no element holds is no keyboard at all (the window has no key context and every key of it is
        // dead until a click: the window monkey, seed 1010), and the key of the panel takes the handle at once, before git has answered too.
        if view == card::View::Changes && !self.changes_list_is_drawn() {
            let handle = self.card_stop_handle("changes-list", cx);
            body_box = body_box.key_context(crate::controls::stop_context("changes-list")).track_focus(&handle).on_key_down(cx.listener(
                |this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        this.escape_from_the_panel(event, window, cx);
                    }
                },
            ));
        }
        // Where there is no room for the find tool (the narrowest panel under the bar's buttons) its stop is not drawn, and F6 puts the keyboard where the tool would have been
        // (`focus_files_panel`, for a folder with no rows): the body holds the handle then, a stop of no Tab, and Enter or Space on it finds a file as the tool does. Only while it is
        // the one that has the keyboard: a key of the field that is typed in is not for it.
        if in_tree && !find_drawn {
            let handle = self.card_stop_handle("files-search", cx);
            body_box = body_box.key_context(controls::stop_context("files-search")).track_focus(&handle).on_key_down(cx.listener({
                let handle = handle.clone();
                move |this, event: &KeyDownEvent, window, cx| {
                    if !handle.is_focused(window) || event.keystroke.modifiers.platform || event.keystroke.modifiers.control || event.keystroke.modifiers.alt {
                        return;
                    }
                    match event.keystroke.key.as_str() {
                        "enter" | "space" => {
                            this.find_file(window, cx);
                            cx.stop_propagation();
                        }
                        "escape" => {
                            this.escape_from_the_panel(event, window, cx);
                            cx.stop_propagation();
                        }
                        _ => {}
                    }
                }
            }));
        }
        let card = self
            .dock_card("files", rect)
            .child(header)
            .children(repo_row)
            .children(search)
            // Another view comes in with a short fade where motion is wanted; where it is not, this is the body as it is.
            .child(widgets::eased(
                widgets::moves(),
                body_box,
                ("card-body", view as usize),
                widgets::Motion::FAST,
                |body: gpui_kit::Div, done| body.opacity(done),
            ))
            // The checks of the pull request and the sheet that makes one lie over the panel.
            .children(self.ship_overlays(rect, cx));
        self.ease_files_card(card, rect)
    }

    fn ease_files_card(&self, card: Stateful<gpui_kit::Div>, rect: Rect) -> gpui_kit::AnyElement {
        // Both views grow from the edge that holds the dock.
        let grows_from_left = self.files.at.get().left();
        widgets::eased(
            widgets::moves() && !self.files.resizing && !self.files.fills,
            card,
            "dock-width-files",
            design::motion::SIDEBAR.time,
            move |card, done| {
                let (x, w) = eased_dock_box(grows_from_left, rect, done);
                card.left(px(x)).w(px(w))
            },
        )
    }

    /// The Files tab at rest: the tree in a column of its own at the left, `width` wide, with the edge that is taken to make the column wider or narrower (`render_tree_edge`), and the rest
    /// of the tab at its right, where the file is read (`read`: `render_preview`); the part is empty while no file is open.
    pub(super) fn files_split(&self, tree: gpui_kit::AnyElement, width: f32, read: Option<gpui_kit::AnyElement>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        div()
            .flex_1()
            .min_h_0()
            .relative()
            .flex()
            .flex_row()
            .child(div().w(px(width)).flex_none().min_h_0().flex().flex_col().child(tree))
            .child(self.render_tree_edge(width, cx))
            .child(probe::named(div().id("files-read").flex_1().min_w_0().min_h_0().flex().flex_col().children(read), || "files-read".to_string()))
            .into_any_element()
    }

    /// The file that is read in all the width of the tab: a tab too narrow for the tree beside it, or a project that has no tree. The cross of the file's head puts it away and the tree is there again.
    fn files_read_alone(&self, read: gpui_kit::AnyElement) -> gpui_kit::AnyElement {
        probe::named(div().id("files-read").flex_1().min_h_0().min_w_0().flex().flex_col().child(read), || "files-read".to_string()).into_any_element()
    }

    /// The edge of the tree inside the Files tab, one hairline between the tree and the rest of the tab that thickens when it is pointed at or taken: it is taken to make the tree wider
    /// or narrower (`drag_tree`, between `TREE_LEAST` and `TREE_MOST`), and clicked twice to give it its width back.
    fn render_tree_edge(&self, width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let (name, resizing) = ("files-tree-edge", self.files.tree_resizing);
        let group = SharedString::from(name);
        probe::named(
            div()
                .id(name)
                .group(group.clone())
                .absolute()
                .left(px(width - 5.0))
                .top_0()
                .w(px(10.0))
                .h_full()
                .flex()
                .justify_center()
                .cursor_col_resize()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        if event.click_count >= 2 {
                            this.files.tree_width = None;
                            this.files.tree_resizing = false;
                            this.touch(cx);
                        } else {
                            this.files.tree_resizing = true;
                        }
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .w(px(if resizing { 3.0 } else { 1.0 }))
                        .h_full()
                        .shaped(Form::Round)
                        .bg(if resizing { theme.text_faint } else { design::line(&theme, Tone::Panel) })
                        .group_hover(group, |style| style.w(px(3.0)).bg(theme.text_faint)),
                ),
            move || name.to_string(),
        )
    }

    /// What the panel of the files and the changes is in the window's layers, and whether it is to be laid over the panes. At the right of the panes it is painted before them, and Tab goes
    /// by what was painted first: its stops would come between the tab strip and the head of the pane (from the far right back to the middle). A group of its own, one step later than the
    /// rest, puts them where the panel is on the screen, after the panes, and paints nothing differently. At the left of the panes it is the first card on the screen and the order of the
    /// paint is the screen's, so it needs none. While it crosses to the other edge (`files_panel::Crossing`) it is drawn over the panes, which are laid out where they end, and glides from
    /// where it stood to where it stands for the time the panes' own slide takes, its edge to drag not drawn until it is there. The same while it goes back from the room it filled to its card
    /// (`files_fill::follow_files_fill`): it is drawn over the panes the way it was while it filled the window, until it is in its card.
    pub(super) fn render_files_layers(&self, rect: Rect, window: &mut Window, cx: &mut Context<Self>) -> (Vec<gpui_kit::AnyElement>, bool) {
        if self.fill_glide_box(rect).is_some() {
            return (self.render_files_fill(rect, window, cx), true);
        }
        let at = self.files.at.get();
        let layer = div().absolute().top_0().left_0().size_full();
        let layer = if at.left() { layer } else { layer.tab_group().tab_index(1) };
        let layer = layer.child(self.render_files(rect, window, cx));
        if self.files.card.assistant.is_none() && let Some(crossing) = self.crossing_now() {
            let (from, to) = (crossing.from, rect.x);
            let glide = widgets::eased(true, layer, ("files-crossing", crossing.serial), widgets::MOTION, move |layer: gpui_kit::Div, done| {
                layer.left(px(tabs_side::crossing_x(from, to, done) - to))
            });
            return (vec![glide], true);
        }
        (vec![layer.into_any_element(), self.render_dock_edge(rect, cx).into_any_element()], false)
    }

    /// The edge of the panel that faces the panes, which is taken to make the panel wider or narrower, and clicked twice to give
    /// it its width back.
    pub(super) fn render_dock_edge(&self, rect: Rect, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let (name, resizing) = ("files-edge", self.files.resizing);
        // The left of the panel at the right: across the gap that is between the panel and the panes (8 points in the Glass as on a ground). The files and
        // the changes stand at the left of the panes where the list is at the right (`tabs_side::FilesAt`), and their handle is on their right then.
        let at = tabs_side::dock_edge_x(rect, self.files.at.get().left());
        let group = SharedString::from(name);
        probe::named(
            div()
                .id(name)
                .group(group.clone())
                .absolute()
                .left(px(at))
                .top(px(rect.y))
                .w(px(10.0))
                .h(px(rect.h))
                .flex()
                .items_center()
                .justify_center()
                .cursor_col_resize()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                        if event.click_count >= 2 {
                            this.files.width = None;
                            this.files.resizing = false;
                            this.touch(cx);
                        } else {
                            this.files.resizing = true;
                        }
                        cx.notify();
                    }),
                )
                .child(
                    // A hairline all along the panel, over the border it has, which thickens when it is pointed at or taken.
                    div()
                        .w(px(if resizing { 3.0 } else { 1.0 }))
                        .h(px((rect.h - 2.0 * Form::Card.corner().points()).max(0.0)))
                        .shaped(Form::Round)
                        .bg(if resizing { theme.text_faint } else { gpui_kit::transparent_black() })
                        .group_hover(group, |style| style.w(px(3.0)).bg(theme.text_faint)),
                ),
            move || name.to_string(),
        )
    }

    /// One line of what was found for what was typed: the name of the file,
    /// and the folders it is in.
    fn found_row(&self, index: usize, relative: &str, root: &Path, query: &str, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (folders, name) = relative.rsplit_once('/').unwrap_or(("", relative));
        // The letters of the query in the name are the strong ones; in the folders, which are quiet, a little less so.
        let marked = files::marks(relative, query);
        let name_first = if folders.is_empty() { 0 } else { folders.chars().count() + 1 };
        let strong = gpui_kit::HighlightStyle {
            font_weight: Some(gpui_kit::FontWeight::BOLD),
            ..Default::default()
        };
        let kept = gpui_kit::HighlightStyle { color: Some(theme.text_dim), ..Default::default() };
        let in_name: Vec<_> = files::marked_ranges(name, name_first, &marked).into_iter().map(|range| (range, strong)).collect();
        let in_folders: Vec<_> = files::marked_ranges(folders, 0, &marked).into_iter().map(|range| (range, kept)).collect();
        let (clicked, menu) = (root.join(relative), root.join(relative));
        // A file that is picked to be sent with others (clicked with ⌘ or Shift held) has a tick where its picture is.
        let chosen = self.files.card.chosen.contains(&clicked);
        let line = div()
            .id(("found", index))
            .w_full()
            .h(px(files_list::row_height()))
            .flex_none()
            .px(px(design::SM))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .cursor_pointer()
            .lit(&theme, Lit::Row)
            .when(index == self.files.pick || chosen, |this| this.selected_tone(&theme, Tone::Raised))
            .child(if chosen {
                glyph(assets::CHECK, controls::ICON, theme.text)
            } else {
                glyph(files_list::icon_of(name, false, false), controls::ICON, files_list::icon_ink(self.config.file_icons, name, false, &theme))
            })
            .child(
                div()
                    .flex_none()
                    .max_w(px(150.0))
                    .truncate()
                    .text_size(px(12.5))
                    .text_color(theme.text)
                    .child(gpui_kit::StyledText::new(SharedString::from(name.to_string())).with_highlights(in_name)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.0))
                    .text_color(theme.text_faint)
                    .child(gpui_kit::StyledText::new(SharedString::from(folders.to_string())).with_highlights(in_folders)),
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| match files_list::Click::of(event.modifiers(), cx) {
                files_list::Click::Pick => this.file_chosen(&clicked, cx),
                files_list::Click::Range => this.file_ranged(&clicked, cx),
                files_list::Click::Read => {
                    this.file_anchored(&clicked);
                    this.found_clicked(&clicked, window, cx);
                }
                // `Click::of` never says it: a folder's copy at the top of the tree is pressed in the tree only.
                files_list::Click::Fold => {}
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_files_menu(menu.clone(), false, event.position, window, cx);
                }),
            );
        probe::named(line, || format!("files-found-{}", probe::slug(relative, || index.to_string()))).into_any_element()
    }
}

/// What the line above the rows of what was found says: how many files go with what was typed, that the rows are the best of
/// more, and that the rest of the project is still being read.
fn found_said(shown: usize, all: usize, reading: bool, cut: bool) -> String {
    // Of a list that is as long as it gets (`disk::index_is_full`) what was found is at least that many (`4,213+`), and the noun is the many form.
    let form = |count: usize| if cut { usize::MAX } else { count };
    let files = |count: usize| tr_n!(form(count), "{count} file", "{count} files", count = crate::diff::at_least(count, cut));
    let (shown_said, all_said) = (crate::diff::thousands(shown), crate::diff::at_least(all, cut));
    match (shown < all, reading) {
        (false, false) => files(all),
        // The noun goes with the whole, so it is the whole that picks the form (`of 1,021 files` is `из 1 021 файла` in Russian).
        (true, false) => tr_n!(form(all), "The best {shown_said} of {n} file", "The best {shown_said} of {n} files", shown_said = shown_said, n = all_said),
        (false, true) => tr_f!("{files} so far \u{b7} reading the rest\u{2026}", files = files(all)),
        (true, true) => tr_f!("The best {shown_said} of {all_said} so far \u{b7} reading the rest\u{2026}", shown_said = shown_said, all_said = all_said),
    }
}

/// The line over what was found when the rest of the project could not be read: what is listed is among the files that were known, and it says so. `all` is how many of them went with what was typed.
fn found_failed_said(all: usize, cut: bool) -> String {
    let files = tr_n!(if cut { usize::MAX } else { all }, "{count} file", "{count} files", count = crate::diff::at_least(all, cut));
    tr_f!("{files} so far \u{b7} the rest did not load", files = files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_of_more_files_take_their_noun_from_the_total_in_each_language() {
        crate::testkit::small::the_noun_follows_the_count(|all| found_said(1, all, false, false), &[2, 5, 11, 21, 22, 31]);
    }

    #[test]
    fn the_line_over_what_was_found_counts_them_and_says_when_they_are_the_best_of_more_or_not_all_there_is() {
        assert_eq!(found_said(1, 1, false, false), "1 file");
        assert_eq!(found_said(12, 12, false, false), "12 files");
        // Mended to the new fact of b205 over this line: it pinned `The best 200 of 1432 files`; a count from 1,000 has its thousands told apart,
        // as every count of the window has.
        assert_eq!(found_said(200, 1432, false, false), "The best 200 of 1,432 files");
        assert_eq!(found_said(1432, 1432, false, false), "1,432 files");
        assert_eq!(found_said(200, 1432, true, false), "The best 200 of 1,432 so far \u{b7} reading the rest\u{2026}");
        assert_eq!(found_said(1432, 1432, true, false), "1,432 files so far \u{b7} reading the rest\u{2026}");
        assert_eq!(found_said(200, 999, false, false), "The best 200 of 999 files");
        assert_eq!(found_said(3, 3, true, false), "3 files so far \u{b7} reading the rest\u{2026}");
        assert_eq!(found_said(1, 1, true, false), "1 file so far \u{b7} reading the rest\u{2026}");
        assert_eq!(found_said(200, 900, true, false), "The best 200 of 900 so far \u{b7} reading the rest\u{2026}");
    }

    /// A list that is as long as it gets may be the start of a bigger project, so what is found in it is at least that many: it takes the plus of every count that is cut, and the noun of the many form,
    /// for one found as for a hundred thousand.
    #[test]
    fn what_is_found_in_a_list_that_is_as_long_as_it_gets_is_at_least_that_many_in_each_language() {
        for (shown, all, reading, words) in [
            (100_000, 100_000, false, "100,000+ files"),
            (200, 100_000, false, "The best 200 of 100,000+ files"),
            (1, 1, false, "1+ files"),
            (12, 12, true, "12+ files so far \u{b7} reading the rest\u{2026}"),
            (200, 4_213, true, "The best 200 of 4,213+ so far \u{b7} reading the rest\u{2026}"),
        ] {
            assert_eq!(found_said(shown, all, reading, true), words, "{shown} of {all}, reading {reading}");
        }
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        for (shown, all, words) in [(100_000, 100_000, "100\u{a0}000+ файлов"), (2, 21, "Лучшие 2 из 21+ файлов"), (1, 1, "1+ файлов")] {
            assert_eq!(found_said(shown, all, false, true), words, "{shown} of {all}");
        }
    }

    /// After `из` the whole count is in the genitive, so the noun takes the form of the total: one for a total that ends in 1 (and not in 11), the other for every other total.
    #[test]
    fn the_line_over_what_was_found_gives_the_file_the_form_of_the_whole_count_in_russian() {
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        for (shown, all, words) in [
            (1, 2, "Лучшие 1 из 2 файлов"),
            (3, 5, "Лучшие 3 из 5 файлов"),
            (10, 11, "Лучшие 10 из 11 файлов"),
            (20, 21, "Лучшие 20 из 21 файла"),
            (21, 22, "Лучшие 21 из 22 файлов"),
            (200, 1_001, "Лучшие 200 из 1\u{a0}001 файла"),
        ] {
            assert_eq!(found_said(shown, all, false, false), words, "{shown} of {all}");
        }
    }

    #[test]
    fn one_place_has_one_name_and_one_word_in_every_panel_whether_or_not_a_repository_is_there() {
        let repository = projects::Found::new("/work/alpha".into(), Some("main".to_string()));
        let bare = projects::Found::new("/srv/git/delta.git".into(), None);
        let started_in = projects::Found { root: "/work/gamma".into(), branch: None, kind: projects::Kind::Folder, copy: None };
        // the funnel's menu (build4_left_sidebar): the switch has no tip of going back any more, the line of the menu is the way back.
        let project = ("This project", "No sessions in this project");
        let folder = ("This folder", "No sessions in this folder");
        // What was found for the pane, the folder that its files are at, and then the name, the word of the line, and the empty line.
        let table = [
            (Some(&repository), Some("/work/alpha"), Some(("alpha", project))),
            // The files can be at a folder inside the project: the project is still the place.
            (Some(&repository), Some("/work/alpha/src"), Some(("alpha", project))),
            (Some(&bare), Some("/srv/git/delta.git"), Some(("delta", project))),
            // A folder that has no repository, one that a pane was started in or not: its own name, and "folder" for the word.
            (None, Some("/work/beta"), Some(("beta", folder))),
            (Some(&started_in), Some("/work/gamma"), Some(("gamma", folder))),
            (None, None, None),
        ];
        for (found, files, want) in table {
            let place = Place::of(found, files.map(Path::new), projects::name_of);
            let got = place.as_ref().map(|place| (place.name.as_str(), (place.this(), crate::i18n::text(crate::empty_steps::pair(place.empty()).says))));
            assert_eq!(got, want, "found {found:?}, files at {files:?}");
        }
        // The files call a folder what the head of the sessions calls it.
        let beta = Path::new("/work/beta");
        assert_eq!(Place::of(None, Some(beta), projects::name_of).map(|place| place.name), Some(projects::name_of(beta)));
    }

    /// A key as the window hears it: what it is called, what it typed, and what is held with it.
    fn keystroke(key: &str, typed: Option<&str>, control: bool, alt: bool, shift: bool, platform: bool) -> gpui_kit::Keystroke {
        gpui_kit::Keystroke { modifiers: gpui_kit::Modifiers { control, alt, shift, platform, ..gpui_kit::Modifiers::none() }, key: key.to_string(), key_char: typed.map(str::to_string) }
    }

    #[test]
    fn a_typed_letter_is_what_the_key_typed_and_a_command_or_a_key_that_typed_nothing_is_none() {
        // The key and the text are two things: the Russian layout has `g` on the key that types `п`, and AltGr is Ctrl and Alt together.
        let cases = [
            (keystroke("m", Some("m"), false, false, false, false), Some('m')),
            (keystroke("m", Some("M"), false, false, true, false), Some('M')),
            (keystroke("g", Some("п"), false, false, false, false), Some('п')),
            (keystroke("2", Some("2"), false, false, false, false), Some('2')),
            (keystroke("-", Some("-"), false, false, false, false), Some('-')),
            (keystroke("q", Some("@"), true, true, false, false), Some('@')),
            (keystroke("e", Some("€"), true, true, false, false), Some('€')),
            (keystroke("l", Some("l"), false, true, false, false), None),
            (keystroke("l", Some("l"), true, false, false, false), None),
            (keystroke("l", None, true, false, false, false), None),
            (keystroke("l", Some("l"), false, false, false, true), None),
            (keystroke("down", None, false, false, false, false), None),
            (keystroke("space", Some(" "), false, false, false, false), None),
            (keystroke("enter", Some("\r"), false, false, false, false), None),
            (keystroke("escape", Some("\u{1b}"), false, false, false, false), None),
            (keystroke("a", Some("ab"), false, false, false, false), None),
            (keystroke("a", Some(""), false, false, false, false), None),
        ];
        for (key, want) in cases {
            assert_eq!(typed_letter(&key), want, "{key:?}");
        }
    }

    #[test]
    fn a_typed_letter_goes_to_the_next_row_that_begins_with_it_and_comes_round() {
        let names = ["apple.txt", "Banana.txt", "blueberry.txt", "cherry.txt", ".gitignore", "подарок.txt"];
        let of = |letter: char, at: usize| jump_to_letter(letter, at, names.len(), |row| names.get(row).map(|name| name.to_string()));
        assert_eq!(of('c', 0), Some(3));
        assert_eq!(of('b', 0), Some(1));
        assert_eq!(of('b', 1), Some(2), "the next one that begins with it");
        assert_eq!(of('b', 2), Some(1), "from the last of them, round to the first");
        assert_eq!(of('B', 0), Some(1), "a capital and a small letter are one");
        assert_eq!(of('C', 4), Some(3), "a pick below the row comes round to it");
        assert_eq!(of('a', 0), Some(0), "the only row that begins with it keeps the pick");
        assert_eq!(of('a', 5), Some(0));
        assert_eq!(of('.', 0), Some(4), "a sign is a letter too: the files that begin with a dot");
        assert_eq!(of('П', 0), Some(5), "in any alphabet, a capital for a small letter");
        assert_eq!(of('z', 0), None, "no row begins with it: the pick stays");
        assert_eq!(of('a', 99), Some(0), "a pick past the end is the last row");
    }

    #[test]
    fn a_typed_letter_finds_no_row_in_an_empty_list_and_passes_the_rows_that_have_no_name() {
        assert_eq!(jump_to_letter('a', 0, 0, |_| Some("a".to_string())), None);
        let named = |row: usize| (row == 2).then(|| "alpha".to_string());
        assert_eq!(jump_to_letter('a', 0, 3, named), Some(2), "a row with no name begins with nothing");
        assert_eq!(jump_to_letter('a', 0, 3, |_| Some(String::new())), None, "nor does a name that is empty");
    }

    #[test]
    fn side_panel_box_eases_from_its_outer_edge_to_full_width() {
        let left_rect = Rect { x: 8.0, y: 40.0, w: 240.0, h: 600.0 };
        assert_eq!(eased_dock_box(true, left_rect, 0.0), (8.0, 0.0));
        assert_eq!(eased_dock_box(true, left_rect, 1.0), (8.0, 240.0));

        let right_rect = Rect { x: 952.0, y: 40.0, w: 240.0, h: 600.0 };
        assert_eq!(eased_dock_box(false, right_rect, 0.0), (1192.0, 0.0));
        assert_eq!(eased_dock_box(false, right_rect, 1.0), (952.0, 240.0));
        let (mid_x, mid_w) = eased_dock_box(false, right_rect, 0.5);
        assert!(mid_w > 120.0 && mid_w < 240.0);
        assert!((mid_x + mid_w - 1192.0).abs() < 1e-3);
    }
}

#[cfg(test)]
mod text_folding_tests;

#[cfg(test)]
mod found_tests;
