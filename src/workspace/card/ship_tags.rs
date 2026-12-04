//! The tags of the project in the foot of the Changes panel (`ship_depth` is the rest of what the foot says beside the commit): the line `Tags` of the menu behind
//! the three dots opens a section with a field for the name of a new tag (Enter makes it at the commit the folder is on, Escape puts the section away) and
//! the tags under it, the newest first. A press on one opens its menu: its name is copied, or it is deleted, which asks once. What a tag is, and the checks
//! on its name, are `gitops::tags`; this is only what the window shows of it and asks of it, out of the way of the window, through `cursio git tag`.

use super::ship_depth::{BELIEVED_HERE, BELIEVED_THERE, Line, Listed, ROW, SHOWN, quoted};
use super::ship_view::{foot_button, notice};
use super::*;
use crate::design::{self, Tone};
use crate::gitops::{self, Oid, Tag};
use crate::workspace::ship::{self, Do, ask, field};
use serde_json::Value;
use crate::design::{Form, Shaped};

/// What the panel keeps of the tags: whether the section is open, the list that was read, the field of the name and the question that Delete asks.
#[derive(Default)]
pub(in crate::workspace) struct Tags {
    pub open: bool,
    pub list: Option<Listed<Vec<Tag>>>,
    pub reading: Option<Task<()>>,
    /// The field that the name of a new tag is typed in, made when the section is first opened, and what listens to it.
    pub name: Option<(Entity<Field>, Subscription)>,
    /// The tag that "Delete tag?" is asked of, by its name.
    pub deleting: Option<String>,
}

/// What the note under the facts says after a tag was made or taken away.
pub(in crate::workspace) fn note_of(what: &Do, value: &Value) -> Option<String> {
    match what {
        Do::TagNew(_) => field::<Tag>(value, "tag").map(|tag| tr_f!("Tagged {name} on {commit}", name = quoted(&tag.name), commit = tag.short)),
        Do::TagDelete(_) => field::<Tag>(value, "deleted").map(|tag| tr_f!("Deleted the tag {name}; the commit stays", name = quoted(&tag.name))),
        _ => None,
    }
}

/// The lines of the menu of a tag: the words, the name that the scripts know it by, and whether it can be chosen now (one thing is done at a time; a name
/// can always be copied).
pub(in crate::workspace) fn tag_lines(name: &str, idle: bool) -> Vec<(Line, &'static str, &'static str, bool)> {
    vec![(Line::CopyTag(name.to_string()), tr!("Copy name"), "ship-tag-copy", true), (Line::DeleteTag(name.to_string()), tr!("Delete\u{2026}"), "ship-tag-delete", idle)]
}

impl Workspace {
    /// Reads the tags while the section is open (`depth_follow`): when there is no list of this project, or the commit that the folder is on has moved, or the
    /// list is old, and never while a look is under way.
    pub(in crate::workspace) fn depth_follow_tags(&mut self, root: &Path, place: &ship::Place, cx: &mut Context<Self>) {
        let ship = &self.files.card.ship;
        let Some(read) = ship.read.as_ref().filter(|read| read.root == root) else { return };
        let tags = &ship.depth.tags;
        if !tags.open {
            return;
        }
        let believed = if matches!(place, ship::Place::There(_)) { BELIEVED_THERE } else { BELIEVED_HERE };
        let fresh = tags.list.as_ref().is_some_and(|listed| listed.root == root && listed.key.0 == read.status.branch.oid && listed.at.elapsed() < believed);
        if tags.reading.is_none() && !fresh {
            let key = (read.status.branch.oid.clone(), read.status.files.len());
            let (asked, there) = (root.to_path_buf(), place.clone());
            self.files.card.ship.depth.tags.reading = Some(cx.spawn(async move |this, cx| {
                let at = asked.clone();
                let said = cx.background_executor().spawn(async move { ask(&there, &at, &Do::Tags) }).await;
                let _ = this.update(cx, |this, cx| this.depth_tags_read(asked, key, said, cx));
            }));
        }
    }

    fn depth_tags_read(&mut self, root: PathBuf, key: (Option<Oid>, usize), said: Result<Value, gitops::Error>, cx: &mut Context<Self>) {
        let tags = &mut self.files.card.ship.depth.tags;
        tags.reading = None;
        let said = said.map(|value| field::<Vec<Tag>>(&value, "tags").unwrap_or_default());
        let news = tags.list.as_ref().map(|listed| (&listed.root, &listed.said)) != Some((&root, &said));
        tags.list = Some(Listed { root, key, at: Instant::now(), said });
        if news {
            cx.notify();
        }
    }

    /// The section of the tags, when it is open: the field for a new name, and the list.
    pub(in crate::workspace) fn tags_view(&self, shown: &Path, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        let ship = &self.files.card.ship;
        let tags = &ship.depth.tags;
        if !tags.open {
            return None;
        }
        let idle = ship.busy.is_none();
        let mut column = div()
            .flex_none()
            .flex()
            .flex_col()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.depth_tag_key(event, window, cx)))
            .child(popover_kit::caption(tr!("Tags"), theme));
        if let Some((name, _)) = &tags.name {
            column = column.child(div().flex_none().px(px(design::SM)).pb(px(design::XS)).child(probe::named(
                popover_kit::well(theme).id("ship-tag-input").child(name.clone()),
                || "ship-tag-input".to_string(),
            )));
        }
        match tags.list.as_ref().filter(|listed| listed.root == shown).map(|listed| &listed.said) {
            None => column = column.child(said(tr!("Reading\u{2026}"), theme)),
            Some(Err(error)) => column = column.child(said(tr_f!("Tags did not load: {why}", why = ship::explain(error).0), theme)),
            Some(Ok(all)) if all.is_empty() => column = column.child(said(tr!("No tag yet"), theme)),
            Some(Ok(all)) => {
                let mono = SharedString::from(self.config.font.family.clone());
                let mut rows = div().id("ship-tag-rows").flex_none().flex().flex_col().max_h(px(ROW * SHOWN as f32)).overflow_y_scroll();
                for (ix, tag) in all.iter().enumerate() {
                    let name = tag.name.clone();
                    let hint = format!("{} {}", tag.short, tag.subject).trim().to_string();
                    rows = rows.child(probe::named(
                        div()
                            .id(("ship-tag", ix))
                            .flex_none()
                            .h(px(ROW))
                            .px(px(design::SM))
                            .flex()
                            .items_center()
                            .gap(px(design::SM))
                            .shaped(Form::Chip)
                            .cursor_pointer()
                            .eased_hover_tone(&theme, Tone::Raised)
                            .tooltip(widgets::tip_with(tag.name.clone(), hint, theme))
                            .child(div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(theme.text).child(SharedString::from(tag.name.clone())))
                            .children(tag.here.then(|| div().flex_none().text_size(px(10.5)).text_color(theme.text_faint).child("here")))
                            .child(div().flex_none().font_family(mono.clone()).text_size(px(10.5)).text_color(theme.text_faint).child(SharedString::from(tag.short.clone())))
                            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| this.open_tag_menu(name.clone(), event.position(), window, cx))),
                        move || format!("ship-tag-{ix}"),
                    ));
                }
                column = column.child(rows);
            }
        }
        if let Some(name) = tags.deleting.as_deref() {
            column = column.child(
                notice(theme, true)
                    .child(SharedString::from(tr_f!("Delete the tag {name}? The commit stays, and so does any copy of the tag on a remote.", name = quoted(name))))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(design::SM))
                            .child(probe::named(
                                foot_button("ship-tag-delete-yes", tr!("Delete it"), true, idle, theme)
                                    .when(idle, |button| button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.depth_untag(window, cx)))),
                                || "ship-tag-delete-yes".to_string(),
                            ))
                            .child(probe::named(
                                foot_button("ship-tag-delete-no", tr!("Keep it"), false, true, theme)
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.ship_cancel(window, cx))),
                                || "ship-tag-delete-no".to_string(),
                            )),
                    ),
            );
        }
        Some(column.into_any_element())
    }

    /// The line `Tags` of the menu: the section opens with the keyboard in the field of the name, or it is put away and the keyboard goes back to the pane.
    pub(in crate::workspace) fn depth_toggle_tags(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.files.card.ship.depth.tags.open {
            let tags = &mut self.files.card.ship.depth.tags;
            tags.open = false;
            tags.deleting = None;
            self.focus_current(window, cx);
            cx.notify();
            return;
        }
        if self.files.card.ship.depth.tags.name.is_none() {
            let theme = self.theme;
            let name = cx.new(|cx| Field::new(tr!("Name a new tag at this commit"), theme, 12.0, window, cx));
            let typing = cx.subscribe_in(&name, window, |_, _, _: &FieldEvent, _, cx| cx.notify());
            self.files.card.ship.depth.tags.name = Some((name, typing));
        }
        let keys = self.files.card.ship.depth.tags.name.as_ref().map(|(name, _)| name.read(cx).focus.clone());
        self.files.card.ship.depth.tags.open = true;
        if let Some(keys) = keys {
            window.focus(&keys, cx);
        }
        cx.notify();
    }

    /// The keys of the section that its field leaves to it: Enter makes the tag, Escape puts the section away.
    fn depth_tag_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                self.depth_toggle_tags(window, cx);
            }
            "enter" => {
                cx.stop_propagation();
                self.depth_tag_new(window, cx);
            }
            _ => {}
        }
    }

    /// Enter in the field: the tag of that name is made at the commit that the folder is on. A name that is nothing makes nothing.
    fn depth_tag_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.files.card.ship.depth.tags.name.as_ref().map(|(name, _)| name.read(cx).text().trim().to_string()).unwrap_or_default();
        if !typed.is_empty() {
            self.ship_run(Do::TagNew(typed), window, cx);
        }
    }

    /// "Delete it": the tag that was asked about goes.
    pub(in crate::workspace) fn depth_untag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self.files.card.ship.depth.tags.deleting.take() else { return };
        self.ship_run(Do::TagDelete(name), window, cx);
    }

    /// A press on a tag of the list: its menu, where the press fell.
    pub(in crate::workspace) fn open_tag_menu(&mut self, name: String, at: gpui_kit::Point<gpui_kit::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let lines = tag_lines(&name, self.files.card.ship.busy.is_none());
        self.open_depth_menu(lines, at, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(name: &str) -> Tag {
        Tag { name: name.to_string(), oid: "abcdef0123456789".to_string(), short: "abcdef0".to_string(), annotated: false, subject: "Subject".to_string(), time: 1, here: true }
    }

    #[test]
    fn what_was_done_to_a_tag_is_said_in_a_note_and_the_answer_of_another_word_is_no_note() {
        let made = serde_json::json!({ "ok": true, "tag": tag("v1") });
        assert_eq!(note_of(&Do::TagNew("v1".to_string()), &made).as_deref(), Some("Tagged \u{201c}v1\u{201d} on abcdef0"));
        let gone = serde_json::json!({ "ok": true, "deleted": tag("v1") });
        assert_eq!(note_of(&Do::TagDelete("v1".to_string()), &gone).as_deref(), Some("Deleted the tag \u{201c}v1\u{201d}; the commit stays"));
        assert_eq!(note_of(&Do::TagNew("v1".to_string()), &gone), None);
        assert_eq!(note_of(&Do::Pull, &made), None);
    }

    #[test]
    fn the_command_line_of_a_tag_names_it_after_two_dashes_and_delete_always_says_yes_because_the_window_asked_first() {
        assert_eq!(Do::Tags.words(), ["tag", "list"]);
        assert_eq!(Do::TagNew("v1".to_string()).words(), ["tag", "new", "--", "v1"]);
        assert_eq!(Do::TagNew("-x".to_string()).words(), ["tag", "new", "--", "-x"], "after the dashes it is a name, whatever it begins with");
        assert_eq!(Do::TagDelete("v1".to_string()).words(), ["tag", "delete", "--yes", "--", "v1"]);
    }

    #[test]
    fn the_menu_of_a_tag_copies_its_name_always_and_deletes_it_only_when_nothing_else_is_being_done() {
        let lines = tag_lines("v1", true);
        assert_eq!(lines.iter().map(|line| (line.1, line.2, line.3)).collect::<Vec<_>>(), [("Copy name", "ship-tag-copy", true), ("Delete\u{2026}", "ship-tag-delete", true)]);
        assert_eq!(lines[0].0, Line::CopyTag("v1".to_string()));
        assert_eq!(lines[1].0, Line::DeleteTag("v1".to_string()));
        let busy = tag_lines("v1", false);
        assert!(busy[0].3 && !busy[1].3, "a name can be copied while something is done, and a tag is not deleted then");
    }
}
