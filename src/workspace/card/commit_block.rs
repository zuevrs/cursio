//! The page of a commit drawn (its plan is `commit_page`): in the panel's Branch scope, where it stands in place of the Branch view, and in the card of the popover over the field of a
//! Thread. The head has the way back; under it stand who made the commit and how long ago, a row for each file (its letter in the colour that the rows of git have, its name, and how
//! many lines it took in and out: in the panel a press looks at that commit's own diff of the file, in the card the rows are only listed) and one line with what the commit came to. Every part has
//! one height (`commit_page::height` is the height the block takes) and every line is cut with an ellipsis, as the Branch view's are.
//!
//! The menu of the branches that the Branch view can be compared with is here too: it is the panel's one popup (`session_menu_layer`), opened where `Into main` of the verdict row was pressed.

use super::*;
use crate::gitops::Kind;
use crate::workspace::card::branch_view::Plan;
use crate::workspace::card::commit_page::{self, Asked, Body, File, Page};
use crate::workspace::card::session_rows::SessionMenu;
use crate::workspace::ship;
use gpui_kit::Focusable as _;

/// What a row of a file looks at when it is pressed in the panel: what one commit did to the file, or what separates two commits in it.
#[derive(Clone, Copy)]
pub(super) enum Looks<'a> {
    Commit(&'a str),
    Compare(&'a str, &'a str),
}

/// `Looks` kept past the frame, for the listener of a press.
enum Opened {
    Commit(String),
    Compare(String, String),
}

impl Looks<'_> {
    fn owned(self) -> Opened {
        match self {
            Looks::Commit(oid) => Opened::Commit(oid.to_string()),
            Looks::Compare(from, to) => Opened::Compare(from.to_string(), to.to_string()),
        }
    }
}

impl Workspace {
    /// The page of the commit that a person opened in the Branch view of `root`, as the window knows it now: none where no commit is open. The head is what the graph said of the commit
    /// (a hash the graph no longer shows has its first letters and no words); `most` is how many files it lists (none: all of them).
    pub(in crate::workspace) fn commit_page_of(&self, root: &Path, plan: &Plan, most: Option<usize>) -> Option<Page> {
        let viewing = self.files.card.ship.folders.get(root)?.commit.as_ref()?;
        let line = plan.rows.iter().find(|line| line.oid == viewing.oid);
        let short = line.map_or_else(|| viewing.oid.chars().take(7).collect(), |line| line.short.clone());
        let subject = line.map(|line| line.subject.clone()).unwrap_or_default();
        // The clock of the window: the one that a scripted run freezes, as the plan of the view takes it.
        let now = crate::sessions::wall_now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX));
        let asked = Asked { oid: &viewing.oid, short: &short, subject: &subject, got: viewing.got.as_ref() };
        Some(commit_page::page(&asked, |error| ship::explain(error).0, now, most))
    }

    /// One file of the page: how the commit changed it (a quiet letter in the colour of its kind), its name with the folders in a fainter ink, and what it came to. In the panel
    /// a press looks at what the commit did to it (`card_peek_commit`); in the card there is no panel to look from, so the row is only a line.
    pub(super) fn commit_file_row(&self, ix: usize, file: &File, looks: Looks, root: &Path, in_popover: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let tint = match file.kind {
            Kind::Deleted => theme.danger,
            Kind::Added => theme.ok,
            Kind::Renamed | Kind::Copied => theme.text_dim,
            Kind::Modified | Kind::TypeChanged => theme.warn,
        };
        let (name, rest) = commit_page::words_of(file);
        let line = if in_popover {
            div().id(("commit-file", ix)).w_full().flex_none().h(px(commit_page::FILE)).flex().items_center().gap(px(design::SM))
        } else {
            calm::list_row(("commit-file", ix), commit_page::FILE, theme)
        };
        let (opened_root, opened_path, kind) = (root.to_path_buf(), file.path.clone(), file.kind);
        let opened = looks.owned();
        let row = line
            .child(
                div()
                    .w(px(12.0))
                    .flex_none()
                    .flex()
                    .justify_center()
                    .text_size(px(11.0))
                    .font_weight(crate::theme::medium())
                    .text_color(tint)
                    .child(commit_page::mark(file.kind).letter().to_string()),
            )
            // The name and its folders are ONE size on a line (`name_and_rest`, as every such row of the window): the fainter ink tells the folders from the name.
            .child(
                crate::workspace::name_and_rest::name_and_rest(
                    12.5,
                    design::XS,
                    (SharedString::from(name), theme.text, gpui_kit::FontWeight::NORMAL),
                    rest.map(|rest| (SharedString::from(rest), theme.text_faint)),
                    ("commit-file", ix),
                )
                .flex_1(),
            )
            .children(counts_text(file.count.as_ref(), theme))
            .when(!in_popover, |row| {
                row.on_click(cx.listener(move |this, _: &ClickEvent, window, cx| match &opened {
                    Opened::Commit(oid) => this.card_peek_commit(&opened_root, oid, &opened_path, kind, window, cx),
                    Opened::Compare(from, to) => this.card_peek_compare(&opened_root, from, to, &opened_path, kind, window, cx),
                }))
            });
        probe::named(row, move || format!("commit-file-{ix}")).into_any_element()
    }

    /// The page of a commit as a block that stands where the Branch view's block stands. `in_popover` is for the room at the sides (the card has its own, the panel's block keeps
    /// the gap below) and for what a file's row can do.
    pub(in crate::workspace) fn commit_block(&self, page: &Page, root: &Path, in_popover: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let edge = if in_popover { 0.0 } else { design::SM };
        let back = {
            let root = root.to_path_buf();
            probe::named(
                controls::icon_button("commit-back", assets::ARROW_LEFT, theme)
                    .tooltip(widgets::tip(tr!("Back to the branch"), None, None, theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.branch_commit_close(&root, cx))),
                || "commit-back".to_string(),
            )
        };
        let head = div()
            .flex_none()
            .h(px(commit_page::HEAD))
            .px(px(edge))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(back)
            .child(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(page.short.clone())))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.5))
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(SharedString::from(page.subject.clone())),
            );
        // Who made it and how long ago, as the card's rows tell an age (`22m`): nothing until git has said.
        let who = [page.who.clone(), page.age.clone()].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ");
        let meta = div()
            .flex_none()
            .h(px(commit_page::META))
            .px(px(edge))
            .flex()
            .items_center()
            .child(div().min_w_0().truncate().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(who)));
        // A line of plain words, as tall as every such line of the page.
        let words = |text: String, size: f32, ink: gpui_kit::Hsla, inset: f32| {
            div().flex_none().h(px(commit_page::LINE)).px(px(inset)).flex().items_center().child(div().min_w_0().truncate().text_size(px(size)).text_color(ink).child(SharedString::from(text)))
        };
        let below = if in_popover { 0.0 } else { branch_view::GAP };
        let mut block = div()
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .pb(px(below))
            .child(probe::named(head, || "commit-head".to_string()))
            .child(probe::named(meta, || "commit-meta".to_string()));
        match &page.body {
            Body::Reading => block = block.child(probe::named(words(tr!("Reading the commit\u{2026}").to_string(), 11.5, theme.text_dim, edge), || "commit-reading".to_string())),
            Body::Said(said) => block = block.child(probe::named(words(said.clone(), 11.5, theme.text_dim, edge), || "commit-said".to_string())),
            Body::Files { rows, left } => {
                for (ix, file) in rows.iter().enumerate() {
                    block = block.child(self.commit_file_row(ix, file, Looks::Commit(&page.oid), root, in_popover, cx));
                }
                if *left > 0 {
                    let text = tr_n!(*left, "{n} more file", "{n} more files");
                    block = block.child(probe::named(words(text, 11.0, theme.text_faint, edge + if in_popover { 0.0 } else { design::SM }), || "commit-left".to_string()));
                }
            }
        }
        if let Some(foot) = page.foot {
            let counted = tr_n!(foot.files, "{n} file changed", "{n} files changed");
            let text = if foot.merge { tr_f!("{counted}, what the merge brought in", counted = counted) } else { counted };
            let lines = foot.lines.map(|(added, removed)| diff::Count { added, removed, binary: false });
            block = block.child(probe::named(
                div()
                    .flex_none()
                    .h(px(commit_page::LINE))
                    .px(px(edge))
                    .flex()
                    .items_center()
                    .gap(px(design::SM))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(text)))
                    .children(counts_text(lines.as_ref(), theme)),
                || "commit-foot".to_string(),
            ));
        }
        probe::named(block, || "commit-page".to_string()).into_any_element()
    }

    /// The menu of the branches that the Branch view can be compared with, open where `Into main` was pressed: the lines are `commit_page::base_lines`. It is the menu of a session's
    /// row again, the panel's one popup, closed by a click beside it or by Esc.
    pub(in crate::workspace) fn open_base_menu(&mut self, root: PathBuf, lines: Vec<commit_page::BaseLine>, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let (theme, this) = (self.theme, cx.entity().downgrade());
        let popup = crate::controls::build_menu(window, cx, None, move |mut menu, _, _| {
            menu = menu.min_w(px(180.0));
            for (ix, line) in lines.into_iter().enumerate() {
                let commit_page::BaseLine { words: label, pick, enabled } = line;
                let (this, root) = (this.clone(), root.clone());
                menu = menu.item(
                    crate::controls::menu_item(move |_, _| {
                        let ink = if enabled { theme.text } else { theme.text_faint };
                        probe::named(
                            div().w_full().child(div().w_full().h(px(controls::MENU_ROW)).flex().items_center().text_size(px(12.5)).text_color(ink).child(SharedString::from(label.clone()))),
                            move || format!("branch-base-{ix}"),
                        )
                    })
                    .disabled(!enabled)
                    .on_click(move |_, window, cx| {
                        let (root, pick) = (root.clone(), pick.clone());
                        this.update(cx, |this, cx| {
                            this.files.card.menu = None;
                            this.focus_current(window, cx);
                            this.branch_base_pick(&root, pick, cx);
                        })
                        .ok();
                    }),
                );
            }
            menu
        });
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_session_menu(window, cx));
        let focus = popup.focus_handle(cx);
        window.defer(cx, {
            let focus = focus.clone();
            move |window, cx| window.focus(&focus, cx)
        });
        let card = &mut self.files.card;
        card.menu_focus = Some(focus);
        card.menu = Some(SessionMenu { at: (f32::from(at.x), f32::from(at.y)), popup, _let_go: let_go });
        self.files_menu = None;
        cx.notify();
    }
}
