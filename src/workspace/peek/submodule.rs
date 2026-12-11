//! A change of a submodule, told as one (b5171). Git writes it as a file of one line, `Subproject commit <hash>`: a line that went and a line that came, two hashes in the
//! place where a reader looks for what an agent did. So a change that is nothing more than those lines is drawn as what it is, a card: the commit the submodule was at, the commit
//! it is at, whether what is inside it is not committed, and the files that are changed inside it, each a way in. Inside, the change of a file is the change of that file in the
//! submodule's own folder, and the head has `Exit submodule`, the way back to the card.

use super::*;
use crate::disk::Change;

/// What git said of a submodule: the commit it was at (none for one that is new), the commit it is at (none for one that was taken out) and whether the working tree inside it has
/// changes that are not committed (git writes `-dirty` after the hash).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Told {
    pub(super) from: Option<String>,
    pub(super) to: Option<String>,
    pub(super) dirty: bool,
}

/// The submodule that a change is of: one piece of nothing but the lines `Subproject commit <hash>`, one that went and one that came. Anything else is the change of a file.
pub(super) fn told_of(shown: &diff::Diff) -> Option<Told> {
    let [hunk] = shown.hunks.as_slice() else { return None };
    if hunk.lines.is_empty() || hunk.lines.len() > 2 {
        return None;
    }
    let mut told = Told { from: None, to: None, dirty: false };
    for line in &hunk.lines {
        // What git writes in front of the hash of a submodule's commit.
        let rest = line.text.strip_prefix("Subproject commit ")?;
        let (hash, dirty) = rest.strip_suffix("-dirty").map_or((rest, false), |hash| (hash, true));
        if hash.len() < 7 || !hash.chars().all(|letter| letter.is_ascii_hexdigit()) {
            return None;
        }
        let place = match line.side {
            diff::Side::Removed => &mut told.from,
            diff::Side::Added => &mut told.to,
            _ => return None,
        };
        if place.replace(hash.to_string()).is_some() {
            return None;
        }
        if line.side == diff::Side::Added {
            told.dirty = dirty;
        }
    }
    Some(told)
}

/// The first letters of a hash, as a person says a commit.
pub(super) fn short(hash: &str) -> String {
    hash.chars().take(7).collect()
}

/// Where the way back from a submodule leads: the change that was looked at before it was entered, in the folder it was read in.
#[derive(Clone)]
pub(super) struct Outer {
    pub(super) root: PathBuf,
    pub(super) change: Change,
    pub(super) scope: Option<gitops::Scope>,
}

/// What the card of a submodule knows of what is inside it.
#[derive(Default)]
pub(super) enum Inside {
    #[default]
    Unread,
    Reading,
    Read(Vec<Change>),
    Said(String),
}

/// What a change that is looked at keeps of the submodules: the way back out of the one it is inside (the last of `outer`, with those that it was entered from before it), and what
/// is inside the one that it is the card of.
#[derive(Default)]
pub(super) struct Way {
    pub(super) outer: Vec<Outer>,
    pub(super) inside: Inside,
    pub(super) _reading: Option<Task<()>>,
}

impl Workspace {
    /// The card of a submodule: its commits, in a few words what happened to it, and the files that are changed inside it.
    pub(super) fn peek_submodule_card(&self, peek: &Peek, told: &Told, mono: &SharedString, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let story = match (&told.from, &told.to) {
            (Some(from), Some(to)) if from != to => format!("{} \u{2192} {}", short(from), short(to)),
            (Some(hash), Some(_)) | (Some(hash), None) | (None, Some(hash)) => short(hash),
            (None, None) => String::new(),
        };
        let what = match (&told.from, &told.to) {
            (Some(from), Some(to)) if from != to => tr!("The submodule is at another commit now."),
            (Some(_), Some(_)) => tr!("The submodule is at the same commit."),
            (None, Some(_)) => tr!("A submodule that is new to this project."),
            (Some(_), None) => tr!("A submodule that was taken out of this project."),
            (None, None) => "",
        };
        let inside = match &peek.way.inside {
            Inside::Unread | Inside::Reading => said(tr!("Reading\u{2026}"), theme).into_any_element(),
            Inside::Said(text) => said(text.clone(), theme).into_any_element(),
            Inside::Read(changes) if changes.is_empty() => said(tr!("Nothing is changed inside it."), theme).into_any_element(),
            Inside::Read(changes) => div()
                .flex_none()
                .w_full()
                .flex()
                .flex_col()
                .child(heading(tr!("Changed inside it"), theme))
                .children(changes.iter().enumerate().map(|(ix, change)| self.inside_row(ix, change, mono, cx)))
                .into_any_element(),
        };
        probe::named(
            div()
                .flex_none()
                .w_full()
                .pb(px(controls::MD))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex_none()
                        .w_full()
                        .h(px(controls::ROW))
                        .px(px(controls::MD))
                        .flex()
                        .items_center()
                        .gap(px(controls::SM))
                        .bg(theme.chip)
                        .child(div().flex_none().text_size(px(SECOND)).text_color(theme.text_dim).child(tr!("Submodule")))
                        .child(
                            div().min_w_0().truncate().font_family(mono.clone()).text_size(px(SECOND)).text_color(theme.text).child(SharedString::from(story)),
                        ),
                )
                .child(div().px(px(controls::MD)).pt(px(controls::SM)).text_size(px(SECOND)).text_color(theme.text_dim).child(what))
                .when(told.dirty, |card| {
                    card.child(
                        div()
                            .px(px(controls::MD))
                            .text_size(px(SECOND))
                            .text_color(theme.warn)
                            .child(tr!("Changes inside it are not committed.")),
                    )
                })
                .child(div().pt(px(controls::SM)).child(inside)),
            || "peek-submodule".to_string(),
        )
        .into_any_element()
    }

    /// A file that is changed inside the submodule, as a row that opens its change.
    fn inside_row(&self, ix: usize, change: &Change, mono: &SharedString, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let tint = mark_tint(change.mark, theme);
        let way_in = change.clone();
        probe::named(
            controls::fade_fill(
                div()
                    .id(("peek-submodule-file", ix))
                    .flex_none()
                    .w_full()
                    .h(px(controls::ROW))
                    .px(px(controls::MD))
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .cursor_pointer(),
                theme.pill_hover,
            )
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.peek_submodule_enter(way_in.clone(), window, cx)))
                .child(
                    div()
                        .size(px(16.0))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .shaped(Form::Mark)
                        .bg(tint.opacity(0.16))
                        .text_size(px(10.0))
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(tint)
                        .child(change.mark.letter()),
                )
                .child(div().min_w_0().truncate().font_family(mono.clone()).text_size(px(SECOND)).text_color(theme.text).child(SharedString::from(change.path.clone()))),
            move || format!("peek-submodule-file-{ix}"),
        )
        .into_any_element()
    }

    /// A file inside the submodule is opened: its change, read in the submodule's own folder, with the way back to the card.
    pub(super) fn peek_submodule_enter(&mut self, change: Change, window: &mut Window, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_ref() else { return };
        let mut outer = peek.way.outer.clone();
        outer.push(Outer {
            root: peek.root.clone(),
            change: Change { path: peek.path.clone(), mark: peek.mark, from: peek.from.clone() },
            scope: peek.scope,
        });
        let inner = peek.root.join(peek.path.trim_end_matches('/'));
        self.card_peek_in(inner, change, None, window, cx);
        if let Some(peek) = self.files.card.peek.as_mut() {
            peek.way.outer = outer;
        }
    }

    /// `Exit submodule`: the change that was looked at before the submodule was entered is looked at again.
    pub(super) fn peek_submodule_exit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_ref() else { return };
        let mut outer = peek.way.outer.clone();
        let Some(back) = outer.pop() else { return };
        self.card_peek_in(back.root, back.change, back.scope, window, cx);
        if let Some(peek) = self.files.card.peek.as_mut() {
            peek.way.outer = outer;
        }
    }

    /// The change that is shown may be a submodule's: what is changed inside it is read, out of the way of the window, for the list on its card. A submodule of a project that is on
    /// another computer is not listed from here: its folder is not on this one.
    pub(super) fn peek_submodule_read(&mut self, cx: &mut Context<Self>) {
        let far = self.far.is_some();
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        let Looked::Shown(shown) = &peek.state else { return };
        if told_of(shown).is_none() {
            peek.way.inside = Inside::Unread;
            peek.way._reading = None;
            return;
        }
        if far {
            peek.way.inside = Inside::Said(tr!("What is inside is not listed for a project on another computer.").to_string());
            return;
        }
        if matches!(peek.way.inside, Inside::Unread | Inside::Said(_)) {
            peek.way.inside = Inside::Reading;
        }
        let inner = peek.root.join(peek.path.trim_end_matches('/'));
        let (root, key) = (peek.root.clone(), super::pile::Key { path: peek.path.clone(), part: super::pile::part_of(peek.scope) });
        peek.way._reading = Some(cx.spawn(async move |this, cx| {
            let read = cx.background_executor().spawn(async move { crate::disk::status(&inner) }).await;
            let _ = this.update(cx, |this, cx| {
                let Some(ix) = this.pile_find(&root, &key) else { return };
                this.with_peek_at(ix, |this| {
                    if let Some(peek) = this.files.card.peek.as_mut() {
                        peek.way.inside = match read {
                            Ok(changes) => Inside::Read(changes),
                            Err(why) => Inside::Said(tr_f!("It cannot be read: {why}.", why = why)),
                        };
                    }
                });
                this.pile_remeasure(ix);
                cx.notify();
            });
        }));
    }

    /// The button at the left of the head of a change that is inside a submodule: the way back to the card.
    pub(super) fn peek_submodule_exit_button(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        probe::named(
            small_button("peek-submodule-exit", tr!("Exit submodule"), false, theme)
                .tooltip(widgets::tip(tr!("Exit submodule"), Some(tr!("Back to the change of the submodule")), None, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.peek_submodule_exit(window, cx))),
            || "peek-submodule-exit".to_string(),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "1111111111111111111111111111111111111111";
    const NEW: &str = "2222222222222222222222222222222222222222";

    fn told(text: &str) -> Option<Told> {
        told_of(&diff::parse(&format!("diff --git a/sub b/sub\nindex 111..222 160000\n--- a/sub\n+++ b/sub\n@@ -1 +1 @@\n{text}")))
    }

    #[test]
    fn a_submodule_that_moved_to_another_commit_is_told_with_both_hashes() {
        let moved = told(&format!("-Subproject commit {OLD}\n+Subproject commit {NEW}\n")).expect("a submodule");
        assert_eq!(moved, Told { from: Some(OLD.to_string()), to: Some(NEW.to_string()), dirty: false });
        assert_eq!(short(OLD), "1111111");
    }

    #[test]
    fn a_submodule_with_changes_that_are_not_committed_says_so_and_a_new_or_removed_one_has_one_hash() {
        let dirty = told(&format!("-Subproject commit {OLD}\n+Subproject commit {OLD}-dirty\n")).expect("a submodule");
        assert!(dirty.dirty && dirty.from == dirty.to, "the same commit, dirty: {dirty:?}");
        let added = told(&format!("+Subproject commit {NEW}\n")).expect("a submodule");
        assert_eq!(added, Told { from: None, to: Some(NEW.to_string()), dirty: false });
        let removed = told(&format!("-Subproject commit {OLD}\n")).expect("a submodule");
        assert_eq!(removed, Told { from: Some(OLD.to_string()), to: None, dirty: false });
    }

    #[test]
    fn a_change_that_is_the_change_of_a_file_is_not_taken_for_a_submodule() {
        // Words that look like it among others, a hash that is not one, lines of context, two pieces, two lines that went, and no lines at all.
        assert_eq!(told("-one\n+two\n"), None);
        assert_eq!(told(&format!("-Subproject commit {OLD}\n+Subproject commit {NEW}\n+another line\n")), None);
        assert_eq!(told("-Subproject commit not-a-hash\n"), None);
        assert_eq!(told("-Subproject commit abc\n"), None, "a hash is not shorter than a short one");
        assert_eq!(told(&format!(" Subproject commit {OLD}\n")), None);
        assert_eq!(told(&format!("-Subproject commit {OLD}\n-Subproject commit {NEW}\n")), None);
        assert_eq!(told_of(&diff::Diff::default()), None);
        let two = diff::parse(&format!("@@ -1 +1 @@\n-Subproject commit {OLD}\n@@ -9 +9 @@\n+Subproject commit {NEW}\n"));
        assert_eq!(told_of(&two), None);
    }
}
