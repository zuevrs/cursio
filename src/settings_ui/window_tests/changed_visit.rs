//! What this visit to Settings has changed, as the window shows it and puts it back: no strip while nothing was changed, one that lists a change the writer took and puts it back through the
//! same writer, and one that says why where it will not (the file says something else now, the save did not go through). The shell is a stand-in on a settings file in memory: it answers a
//! choice (`Pick`) or an Undo (`Restore`) as `Shell::write_changes` does, by the writer on the text and then a word to the window, or the reason why not. Nothing is read from a disk or
//! written to one, and what is checked is what the window says and what it asks to be written, never how it looks.

use super::agent_list::scrolled_to;
use super::rows_keyboard::{keyboard_is, tap};
use super::*;
use crate::config_edit::{self, Change, Setting};
use crate::settings_ui::changed;
use crate::settings_ui::visits::changes::{Scope, SettingId};

/// The shell, standing in: the settings file in memory, and what it does with the choices and the Undos of the window.
pub(super) struct Standing {
    pub(super) file: Rc<RefCell<String>>,
    /// The disk's refusal, in its own words, while there is one.
    pub(super) refuse: Rc<RefCell<Option<String>>>,
    /// Every save that went through, as the changes it made.
    wrote: Rc<RefCell<Vec<Vec<Change>>>>,
    view: Entity<SettingsView>,
    _listening: gpui_kit::Subscription,
}

/// What `Shell::write_changes` does: the writer on the text, and then the window is told what went through (and the file is read again), or why it did not.
fn write(standing: (&Rc<RefCell<String>>, &Rc<RefCell<Option<String>>>, &Rc<RefCell<Vec<Vec<Change>>>>), view: &Entity<SettingsView>, changes: Vec<Change>, cx: &mut gpui_kit::App) {
    let (file, refuse, wrote) = standing;
    if let Some(why) = refuse.borrow().clone() {
        view.update(cx, |view, cx| view.fail(why, cx));
        return;
    }
    let before = file.borrow().clone();
    match config_edit::apply(&before, &changes) {
        Ok(after) => {
            *file.borrow_mut() = after.clone();
            changed::set_test_file(Some(after.clone()));
            wrote.borrow_mut().push(changes.clone());
            let config = Config::parse_keeping_the_good_keys(&after).map(|(config, _)| config).unwrap_or_default();
            view.update(cx, |view, cx| {
                view.saved(&before, &after, &changes, cx);
                view.show(&config, ThemeChoice::Auto, cx);
            });
        }
        Err(why) => view.update(cx, |view, cx| view.fail(why, cx)),
    }
}

impl Standing {
    pub(super) fn on(cx: &mut TestAppContext, view: &Entity<SettingsView>, file: &str) -> Standing {
        let file = Rc::new(RefCell::new(file.to_string()));
        changed::set_test_file(Some(file.borrow().clone()));
        let refuse = Rc::new(RefCell::new(None::<String>));
        let wrote = Rc::new(RefCell::new(Vec::<Vec<Change>>::new()));
        let listening = {
            let (file, refuse, wrote, target) = (file.clone(), refuse.clone(), wrote.clone(), view.clone());
            cx.update(|cx| {
                cx.subscribe(view, move |_, event: &SettingsEvent, cx| {
                    let changes = match event {
                        SettingsEvent::Pick(pick) => pick.changes(),
                        SettingsEvent::Restore(changes) => changes.clone(),
                        // A project's own setting that is taken out of its table (`Shell`: `ResetForProject`).
                        SettingsEvent::ResetForProject { folder, key } => {
                            let row = key.row();
                            vec![Change::ResetForProject { folder: folder.clone(), table: row.table, key: row.name }]
                        }
                        _ => return,
                    };
                    write((&file, &refuse, &wrote), &target, changes, cx);
                })
            })
        };
        Standing { file, refuse, wrote, view: view.clone(), _listening: listening }
    }

    /// A save that Settings asks for, written as the shell writes it.
    fn save(&self, cx: &mut TestAppContext, changes: Vec<Change>) {
        cx.update(|cx| write((&self.file, &self.refuse, &self.wrote), &self.view, changes, cx));
    }

    /// A hand, or another window, writes the file: no save of Settings is behind it, and the window is not told until the shell takes the file up (`taken_up`).
    pub(super) fn edit(&self, change: impl FnOnce(&str) -> String) {
        let text = change(&self.file.borrow());
        *self.file.borrow_mut() = text.clone();
        changed::set_test_file(Some(text));
    }

    /// The shell has read the file again, as it does when it sees the file change.
    pub(super) fn taken_up(&self, cx: &mut TestAppContext) {
        let config = Config::parse_keeping_the_good_keys(&self.file.borrow()).map(|(config, _)| config).unwrap_or_default();
        cx.update(|cx| self.view.update(cx, |view, cx| view.show(&config, ThemeChoice::Auto, cx)));
    }

    pub(super) fn saves(&self) -> usize {
        self.wrote.borrow().len()
    }

    pub(super) fn last(&self) -> Vec<Change> {
        self.wrote.borrow().last().cloned().unwrap_or_default()
    }

    pub(super) fn says(&self, word: &str) -> bool {
        self.file.borrow().contains(word)
    }
}

/// A window on General with the keys of the app bound and the keyboard in the window, and a shell on a settings file that says `file`.
fn opened(cx: &mut TestAppContext, file: &str) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>, Standing) {
    let config = Config::parse(file).expect("a settings file that reads");
    let (guard, handle, view) = settings_window(cx, Page::General, &config);
    cx.update(crate::app::bind_keys);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).expect("the window is open");
    drawn(cx, handle);
    let shell = Standing::on(cx, &view, file);
    (guard, handle, view, shell)
}

fn key(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx);
    })
    .expect("the window is open");
    drawn(cx, handle);
}

/// What the strip of the window says, as the window tells a script: the count (and whether the tray is open), each change as `name | from -> to`, and what was said last.
pub(super) fn strip_says(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<String> {
    let text = said(cx, view);
    let mut lines = text.lines().peekable();
    let mut out = Vec::new();
    while let Some(line) = lines.next() {
        if line.starts_with("  changed: ") {
            out.push(line.trim().to_string());
            while let Some(row) = lines.next_if(|row| row.starts_with("    ")) {
                out.push(row.trim().to_string());
            }
        } else if line.starts_with("  change note: ") {
            out.push(line.trim().to_string());
        }
    }
    out
}

/// The names of the controls of the strip that are drawn now.
fn strip_boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    drawn(cx, handle).0.keys().filter(|name| name.starts_with("settings-changed")).cloned().collect()
}

fn awake(word: &str) -> Vec<Change> {
    vec![Change::Set { table: "", key: "keep_awake", value: Setting::Text(word.to_string()) }]
}

fn status_bar(on: bool) -> Vec<Change> {
    vec![Change::Set { table: "", key: "show_status_bar", value: Setting::Bool(on) }]
}

#[gpui_kit::test]
fn a_visit_that_changed_nothing_has_no_strip_and_a_row_that_was_pressed_is_listed_with_an_undo(cx: &mut TestAppContext) {
    let (_guard, handle, view, shell) = opened(cx, "");
    assert_eq!(strip_boxes(cx, handle), Vec::<String>::new(), "no footer where nothing was changed");
    assert_eq!(strip_says(cx, &view), Vec::<String>::new());

    scrolled_to(cx, handle, &view, "keep-awake-off");
    click(cx, handle, "keep-awake-while-agents-work");
    assert!(shell.says("keep_awake = \"while_working\""), "the press was written: {}", shell.file.borrow());
    // Mended to the new fact: a press on a word of a choice is told in the words of the row (`Off`, `While agents work`), where the file's own are `default` and `while_working`.
    assert_eq!(strip_says(cx, &view), ["changed: 1", "Keep awake | Off -> While agents work"], "the first value is the one the row showed, and the last is the one it shows");
    let boxes = strip_boxes(cx, handle);
    assert!(boxes.contains(&"settings-changed-undo".to_string()) && boxes.contains(&"settings-changed-open".to_string()), "{boxes:?}");
}

#[gpui_kit::test]
fn the_undo_of_the_strip_is_written_by_the_one_writer_and_the_entry_and_the_word_go(cx: &mut TestAppContext) {
    let (_guard, handle, view, shell) = opened(cx, "");
    shell.save(cx, awake("while_working"));
    drawn(cx, handle);
    click(cx, handle, "settings-changed-undo");

    assert_eq!(shell.saves(), 2, "the Undo is a save like any other");
    assert_eq!(shell.last(), [Change::Unset { table: "", key: "keep_awake" }], "it takes out the key that this visit put in, and nothing else");
    assert!(!shell.says("keep_awake"), "the file is as it was: {}", shell.file.borrow());
    assert_eq!(strip_says(cx, &view), ["changed: 0", "change note: Undone: Keep awake"], "nothing is listed any more, and what was done is said");
    let boxes = strip_boxes(cx, handle);
    assert!(!boxes.contains(&"settings-changed-undo".to_string()) && boxes.contains(&"settings-changed-note".to_string()), "{boxes:?}");

    // What was said stays a little while and goes: the strip is gone with it, as it was before the change.
    cx.executor().advance_clock(std::time::Duration::from_secs(7));
    cx.run_until_parked();
    assert_eq!(strip_says(cx, &view), Vec::<String>::new());
    assert_eq!(strip_boxes(cx, handle), Vec::<String>::new());
}

#[gpui_kit::test]
fn a_change_put_back_by_the_next_save_is_no_change_and_the_strip_goes_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, shell) = opened(cx, "");
    shell.save(cx, status_bar(false));
    assert_eq!(strip_says(cx, &view), ["changed: 1", "Show status bar | default -> Off"]);
    shell.save(cx, vec![Change::Unset { table: "", key: "show_status_bar" }]);
    assert_eq!(strip_says(cx, &view), Vec::<String>::new(), "the value this visit began from is the value it has: nothing to list, and nothing was said");
    assert_eq!(strip_boxes(cx, handle), Vec::<String>::new());
}

#[gpui_kit::test]
fn an_undo_is_refused_where_the_file_says_something_else_than_this_visit_left_and_nothing_is_written(cx: &mut TestAppContext) {
    let (_guard, handle, view, shell) = opened(cx, "");
    shell.save(cx, awake("while_working"));
    shell.edit(|text| text.replace("while_working", "off"));
    drawn(cx, handle);

    click(cx, handle, "settings-changed-undo");
    assert_eq!(shell.saves(), 1, "the hand's value is not written over");
    assert!(shell.says("keep_awake = \"off\""), "and the file is as the hand left it: {}", shell.file.borrow());
    assert_eq!(
        strip_says(cx, &view),
        ["changed: 1", "Keep awake | default -> while working | file moved", "change note: Not undone, the file says something else now: Keep awake"],
        "the change stays listed, marked, and the strip says why"
    );

    // The button is off now, where it would be refused again.
    drawn(cx, handle);
    click(cx, handle, "settings-changed-undo");
    assert_eq!(shell.saves(), 1);
}

#[gpui_kit::test]
fn the_tray_lists_the_newest_first_each_with_an_undo_of_its_own_that_puts_back_that_one_only(cx: &mut TestAppContext) {
    let (_guard, handle, view, shell) = opened(cx, "");
    shell.save(cx, awake("while_working"));
    shell.save(cx, status_bar(false));
    drawn(cx, handle);
    click(cx, handle, "settings-changed-open");
    assert_eq!(strip_says(cx, &view), ["changed: 2 (tray open)", "Show status bar | default -> Off", "Keep awake | default -> while working"]);
    let boxes = strip_boxes(cx, handle);
    assert!(boxes.contains(&"settings-changed-undo-0".to_string()) && boxes.contains(&"settings-changed-undo-1".to_string()), "{boxes:?}");

    click(cx, handle, "settings-changed-undo-1");
    assert_eq!(shell.last(), [Change::Unset { table: "", key: "keep_awake" }], "the older change is put back and not the newer");
    assert!(shell.says("show_status_bar = false") && !shell.says("keep_awake"), "{}", shell.file.borrow());
    assert_eq!(strip_says(cx, &view), ["changed: 1 (tray open)", "Show status bar | default -> Off", "change note: Undone: Keep awake"]);
}

#[gpui_kit::test]
fn the_tray_marks_what_the_file_has_moved_on_from_when_it_is_taken_up_and_offers_no_undo_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, view, shell) = opened(cx, "");
    shell.save(cx, awake("while_working"));
    shell.save(cx, status_bar(false));
    drawn(cx, handle);
    click(cx, handle, "settings-changed-open");
    assert_eq!(strip_says(cx, &view)[1..3], ["Show status bar | default -> Off", "Keep awake | default -> while working"], "nothing is marked while the file is as the visit left it");

    shell.edit(|text| text.replace("show_status_bar = false", "show_status_bar = true"));
    shell.taken_up(cx);
    drawn(cx, handle);
    assert_eq!(
        strip_says(cx, &view)[1..3],
        ["Show status bar | default -> Off | file moved", "Keep awake | default -> while working"],
        "only the one that the file does not agree with is marked"
    );
    click(cx, handle, "settings-changed-undo-0");
    assert_eq!(shell.saves(), 2, "a row that would be refused has no Undo to press");
    click(cx, handle, "settings-changed-undo-1");
    assert_eq!(shell.last(), [Change::Unset { table: "", key: "keep_awake" }], "and the other still has");
}

#[gpui_kit::test]
fn a_projects_own_change_is_put_back_in_that_project_and_never_in_the_general_settings(cx: &mut TestAppContext) {
    let (_guard, handle, view, shell) = opened(cx, "");
    shell.save(cx, vec![Change::Set { table: "", key: "checkpoints", value: Setting::Bool(false) }]);
    shell.save(cx, vec![Change::SetForProject { folder: "/work/a".to_string(), table: "", key: "checkpoints", value: Setting::Bool(true) }]);
    drawn(cx, handle);
    let said = strip_says(cx, &view);
    assert_eq!(said.len(), 3, "the same key in two scopes is two changes: {said:?}");

    click(cx, handle, "settings-changed-undo");
    assert_eq!(
        shell.last(),
        [Change::ResetForProject { folder: "/work/a".to_string(), table: "", key: "checkpoints" }],
        "the project's own value goes, and the general one is not touched to do it"
    );
    assert!(shell.says("checkpoints = false") && !shell.says("checkpoints = true"), "the general value is still there, and the project's own is gone: {}", shell.file.borrow());
    let said = strip_says(cx, &view);
    assert_eq!(said[..2], ["changed: 1", "Checkpoints | default -> Off"], "the general change is the one that is left: {said:?}");
}

#[gpui_kit::test]
fn a_save_that_does_not_go_through_keeps_the_entry_and_says_why_and_the_next_try_works(cx: &mut TestAppContext) {
    let (_guard, handle, view, shell) = opened(cx, "");
    shell.save(cx, awake("while_working"));
    drawn(cx, handle);

    *shell.refuse.borrow_mut() = Some("the disk is full".to_string());
    click(cx, handle, "settings-changed-undo");
    assert_eq!(shell.saves(), 1, "nothing was written");
    assert_eq!(
        strip_says(cx, &view),
        ["changed: 1", "Keep awake | default -> while working", "change note: Keep awake was not undone: the disk is full"],
        "the list still agrees with the file, and the writer's words are said"
    );

    *shell.refuse.borrow_mut() = None;
    drawn(cx, handle);
    click(cx, handle, "settings-changed-undo");
    assert_eq!(shell.last(), [Change::Unset { table: "", key: "keep_awake" }]);
    assert_eq!(strip_says(cx, &view), ["changed: 0", "change note: Undone: Keep awake"]);
}

#[gpui_kit::test]
fn escape_puts_away_the_tray_first_and_then_what_was_said(cx: &mut TestAppContext) {
    let (_guard, handle, view, shell) = opened(cx, "");
    shell.save(cx, awake("while_working"));
    drawn(cx, handle);
    click(cx, handle, "settings-changed-open");
    assert_eq!(strip_says(cx, &view)[0], "changed: 1 (tray open)");

    // The window's keyboard is the page's, not a button's, so that the key goes to the window.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).expect("the window is open");
    key(cx, handle, "escape");
    assert_eq!(strip_says(cx, &view)[0], "changed: 1", "the tray is put away");

    shell.edit(|text| text.replace("while_working", "off"));
    click(cx, handle, "settings-changed-undo");
    assert!(strip_says(cx, &view).iter().any(|line| line.starts_with("change note: ")));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| window.focus(&view.focus, cx))).expect("the window is open");
    key(cx, handle, "escape");
    assert!(!strip_says(cx, &view).iter().any(|line| line.starts_with("change note: ")), "and then what was said");
    assert_eq!(strip_says(cx, &view)[0], "changed: 1", "the change is still listed");
}

#[gpui_kit::test]
fn the_buttons_of_the_strip_are_stops_of_the_keyboard_and_return_presses_the_one_it_is_on(cx: &mut TestAppContext) {
    let (_guard, handle, view, shell) = opened(cx, "");
    shell.save(cx, awake("while_working"));
    drawn(cx, handle);

    let mut seen = Vec::new();
    for _ in 0..150 {
        tap(cx, handle, "tab");
        let (name, _) = keyboard_is(cx, &view);
        if name == "changed-undo" {
            break;
        }
        seen.push(name);
    }
    assert_eq!(keyboard_is(cx, &view).0, "changed-undo", "Tab comes to the Undo of the strip; it went by {seen:?}");
    assert!(keyboard_is(cx, &view).1, "and a key put the keyboard there, so its ring is drawn");
    // A key is a press when it comes up, so Return is a whole tap.
    tap(cx, handle, "enter");
    assert_eq!(shell.last(), [Change::Unset { table: "", key: "keep_awake" }], "Return puts the setting back");
}

#[gpui_kit::test]
fn a_visit_that_is_left_is_forgotten_with_the_tray_and_what_was_said(cx: &mut TestAppContext) {
    let (_guard, handle, view, shell) = opened(cx, "");
    shell.save(cx, awake("while_working"));
    drawn(cx, handle);
    click(cx, handle, "settings-changed-open");
    assert_eq!(strip_says(cx, &view)[0], "changed: 1 (tray open)");

    cx.update(|cx| view.update(cx, |view, cx| view.leave_visit(cx)));
    drawn(cx, handle);
    assert_eq!(strip_says(cx, &view), Vec::<String>::new(), "nothing is listed, the tray is shut and nothing is said");
    assert_eq!(strip_boxes(cx, handle), Vec::<String>::new());
}

#[gpui_kit::test]
fn a_frame_does_not_look_at_the_file_and_a_window_opened_again_lists_nothing(cx: &mut TestAppContext) {
    {
        let (_guard, handle, view, shell) = opened(cx, "");
        shell.save(cx, awake("while_working"));
        shell.save(cx, status_bar(false));
        drawn(cx, handle);
        click(cx, handle, "settings-changed-open");
        let looked = changed::reads_made();
        for _ in 0..5 {
            drawn(cx, handle);
        }
        assert_eq!(changed::reads_made(), looked, "the file is looked at when the tray opens, and when it is taken up, and never while a frame is drawn");
        assert_eq!(strip_says(cx, &view)[0], "changed: 2 (tray open)");
        cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    }
    // The window was put away and is opened again: it starts with nothing, whatever the last visit changed.
    let (_guard, handle, view, _shell) = opened(cx, "keep_awake = \"while_working\"\n");
    assert_eq!(strip_says(cx, &view), Vec::<String>::new());
    assert_eq!(strip_boxes(cx, handle), Vec::<String>::new());
}

#[test]
fn a_setting_is_named_by_its_key_spelled_out_and_by_its_table_where_the_key_does_not_say_it() {
    let id = |table: &'static str, key: &'static str| SettingId { scope: Scope::General, table, key };
    assert_eq!(changed::name_of(&id("", "keep_awake")), "Keep awake");
    assert_eq!(changed::name_of(&id("font", "size")), "Font size");
    assert_eq!(changed::name_of(&id("terminal", "terminal_min_contrast")), "Terminal min contrast");
    assert_eq!(changed::name_of(&id("notifications", "bell")), "Notifications bell");
    assert_eq!(changed::name_of(&id("", "ui_scale")), "UI scale", "a word that is letters is said as capitals");
    assert_eq!(changed::name_of(&id("terminal", "display_p3")), "Terminal display P3");
}

#[test]
fn a_value_is_said_in_words_a_switch_as_on_or_off_and_a_key_the_file_leaves_out_as_the_default() {
    assert_eq!(changed::words_of(&None), "default");
    assert_eq!(changed::words_of(&Some(Setting::Bool(true))), "On");
    assert_eq!(changed::words_of(&Some(Setting::Bool(false))), "Off");
    assert_eq!(changed::words_of(&Some(Setting::Int(4))), "4");
    assert_eq!(changed::words_of(&Some(Setting::Text(String::new()))), "Empty");
    assert_eq!(changed::words_of(&Some(Setting::Text("while_working".to_string()))), "while working", "a word of the file with an underscore is read as two");
    assert_eq!(changed::words_of(&Some(Setting::List(Vec::new()))), "None");
    assert_eq!(changed::words_of(&Some(Setting::List(vec!["a".to_string(), "b".to_string()]))), "a, b");
}

#[gpui_kit::test]
fn with_the_tray_open_the_strip_does_not_say_the_last_change_again_and_the_rows_have_the_undo(cx: &mut TestAppContext) {
    let (_guard, handle, view, shell) = opened(cx, "");
    shell.save(cx, awake("while_working"));
    drawn(cx, handle);
    assert!(strip_boxes(cx, handle).contains(&"settings-changed-undo".to_string()), "the strip has an Undo while the tray is shut");
    assert!(!cx.update(|cx| view.read(cx).changed_words().0).is_empty(), "and says the last change");
    click(cx, handle, "settings-changed-open");
    let open = strip_boxes(cx, handle);
    assert!(!open.contains(&"settings-changed-undo".to_string()), "the rows of the tray have the Undo, and the strip keeps only the button that puts the tray away: {open:?}");
    assert!(open.contains(&"settings-changed-undo-0".to_string()) && open.contains(&"settings-changed-open".to_string()), "{open:?}");
    assert_eq!(cx.update(|cx| view.read(cx).changed_words().0), "", "the list says what the strip would say");
    click(cx, handle, "settings-changed-undo-0");
    drawn(cx, handle);
    assert!(!cx.update(|cx| view.read(cx).changed_words().0).is_empty(), "what an Undo says is still said under the list");
}

#[gpui_kit::test]
fn a_setting_is_named_by_the_row_it_is_changed_from_and_by_its_own_words_where_no_row_answers(cx: &mut TestAppContext) {
    let (_guard, _handle, view, _shell) = opened(cx, "");
    let titled = |cx: &mut TestAppContext, key: &'static str| cx.update(|cx| view.read(cx).row_title_of(&SettingId { scope: Scope::General, table: "", key }));
    assert_eq!(titled(cx, "keep_awake"), Some("Keep awake"), "a key that is the English title of a row is that row");
    assert_eq!(titled(cx, "hide_private"), Some("Hide private info"), "and so is one that the title of one row begins with");
    assert_eq!(titled(cx, "no_row_reads_like_this"), None, "a key that no row answers to has no title: it goes by its own words");
}

#[gpui_kit::test]
fn in_a_window_that_speaks_russian_a_setting_is_called_by_the_russian_title_of_its_row(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let (_guard, _handle, view, _shell) = opened(cx, "");
    let title = cx.update(|cx| view.read(cx).row_title_of(&SettingId { scope: Scope::General, table: "", key: "keep_awake" }));
    assert_eq!(title, Some(crate::i18n::text("Keep awake")), "the title of the row is the one the page draws it by");
    assert_ne!(title, Some("Keep awake"), "so it is not the English words of the key");
}

#[gpui_kit::test]
fn in_a_window_that_speaks_russian_a_pressed_choice_is_told_in_the_words_of_its_row(cx: &mut TestAppContext) {
    let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
    let (_guard, handle, view, _shell) = opened(cx, "");
    scrolled_to(cx, handle, &view, "keep-awake-off");
    click(cx, handle, "keep-awake-while-agents-work");
    let (name, was, now) = (crate::i18n::text("Keep awake"), crate::i18n::text("Off"), crate::i18n::text("While agents work"));
    assert_eq!(strip_says(cx, &view), ["changed: 1".to_string(), format!("{name} | {was} -> {now}")], "the name of the row and the two words of its choice, as the window says them");
    assert_ne!(name, "Keep awake", "and they are not the English words of the key");
}

#[gpui_kit::test]
fn a_choice_that_was_taken_back_and_pressed_again_is_told_in_the_words_of_its_row_again(cx: &mut TestAppContext) {
    let (_guard, handle, view, shell) = opened(cx, "");
    scrolled_to(cx, handle, &view, "keep-awake-off");
    click(cx, handle, "keep-awake-while-agents-work");
    assert_eq!(strip_says(cx, &view)[1], "Keep awake | Off -> While agents work");
    click(cx, handle, "settings-changed-undo");
    assert_eq!(strip_says(cx, &view)[0], "changed: 0", "the Undo took it out: {}", said(cx, &view));
    assert!(!shell.says("keep_awake"), "and the file is as it was: {}", shell.file.borrow());
    click(cx, handle, "keep-awake-while-agents-work");
    assert_eq!(strip_says(cx, &view)[1], "Keep awake | Off -> While agents work", "pressed again, it is told as it was the first time");
    assert!(shell.says("keep_awake = \"while_working\""), "{}", shell.file.borrow());
}
