//! `Rename` and `Remove` on the line of each account of an agent, in the window: the line is there for every account of the agent and says which one is in use; `Rename`
//! opens the form of a name with the name the account has, says what it does to the folder, refuses what `add` refuses (the account's own name is not taken, so its letters
//! can change alone) and moves the folder; `Remove` asks once, says what the second press deletes, and then deletes that folder and nothing else. The store is a folder of the
//! test's own, and nothing of this computer's accounts is read.

use super::agent_list::{entries_named, home_of, the_list};
use super::agent_page::open_agent_more;
use super::agents_calm::{open_panel, press_into};
use super::*;
use crate::accounts;
use crate::testkit::atomic_file::kit;
use crate::catalogue::State;
use crate::sessions::Product;

/// The page with Claude Code and omp ready, the store in `base` and the panel of Claude Code shown.
fn the_page(cx: &mut TestAppContext, base: &std::path::Path) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let home = home_of("account-rename-remove");
    let agents = entries_named(&["Claude Code", "omp"]).into_iter().map(|entry| (entry, State::Ready)).collect();
    let (guard, handle, view) = the_list(cx, &Config::default(), agents, &home);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.accounts_stand_in(base.to_path_buf()))).expect("the window is open");
    open_panel(cx, handle, &view, "claude-code");
    // The lines of the accounts stand in the fold of the page (More), which is open here.
    open_agent_more(cx, handle, &view);
    (guard, handle, view)
}

/// Claude Code with `work`, which is the one in use, and `home`; omp with `main`, and a file in the folder of `home` that the agent kept.
fn stand(name: &str) -> std::path::PathBuf {
    let base = kit::folder(name);
    accounts::add_in(&base, Product::Claude, "work", 1).unwrap();
    accounts::add_in(&base, Product::Claude, "home", 1).unwrap();
    accounts::add_in(&base, Product::Omp, "main", 1).unwrap();
    std::fs::write(accounts::profile_dir_in(&base, Product::Claude, "home").join("kept.txt"), "what the agent kept").unwrap();
    base
}

fn names(base: &std::path::Path) -> Vec<String> {
    accounts::list_in(base, Some(Product::Claude), 2).into_iter().map(|info| info.profile).collect()
}

fn type_name(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            // The field has the name that the account has: Escape empties it, as it does for a person.
            view.account_escape(window, cx);
            view.type_catalogue("account", text, window, cx)
        })
    })
    .expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn every_account_of_the_agent_has_a_line_with_rename_and_remove_and_the_one_in_use_says_so(cx: &mut TestAppContext) {
    let base = stand("window-account-lines");
    let (_guard, handle, view) = the_page(cx, &base);
    let boxes = drawn(cx, handle);
    for name in ["work", "home"] {
        for part in ["row", "rename", "remove"] {
            let probe = format!("agent-account-{part}-claude-{name}");
            assert!(boxes.has(&probe), "{probe}: {:?}", boxes.0.keys().filter(|key| key.starts_with("agent-account")).collect::<Vec<_>>());
        }
    }
    let said_now = said(cx, &view);
    assert!(said_now.contains("  account claude/work: in-use\n") && said_now.contains("  account claude/home:\n"), "{said_now}");
    assert!(!boxes.has("agent-account-row-claude-main"), "an account of another agent is on the panel of that agent");
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn an_agent_with_no_account_has_no_lines(cx: &mut TestAppContext) {
    let base = kit::folder("window-account-none");
    let (_guard, handle, _view) = the_page(cx, &base);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("select-agent-page-account") && !boxes.0.keys().any(|key| key.starts_with("agent-account-row-")), "only the menu of the head, which ends in Add account, is there");
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn rename_opens_the_form_with_the_name_says_what_it_does_and_moves_the_folder_with_what_is_in_it(cx: &mut TestAppContext) {
    let base = stand("window-account-rename");
    let (_guard, handle, view) = the_page(cx, &base);
    press_into(cx, handle, &view, "agent-account-rename-claude-home");
    let said_now = said(cx, &view);
    assert!(said_now.contains("  accounts form: claude name \"home\"\n"), "the form opens with the name that it has: {said_now}");
    assert!(said_now.contains("accounts claude nothing: The folder is renamed with what is in it. A login that the agent keeps outside that folder may have to be made again.\n"), "{said_now}");
    assert!(drawn(cx, handle).has("agent-account-name"), "in the page's own field");

    // A name that another account has, in any case, is refused, and nothing moves.
    type_name(cx, handle, &view, "WORK");
    press_into(cx, handle, &view, "agent-account-save");
    assert!(said(cx, &view).contains("accounts claude refused: There is already an account called WORK\n"), "{}", said(cx, &view));
    assert_eq!(names(&base), ["home", "work"]);
    // A name that is no name is refused with the words of Add.
    type_name(cx, handle, &view, "my house");
    press_into(cx, handle, &view, "agent-account-save");
    assert!(said(cx, &view).contains("accounts claude refused: A name can have letters, digits, - _ and . only, with no space\n"), "{}", said(cx, &view));
    assert_eq!(names(&base), ["home", "work"]);

    type_name(cx, handle, &view, "house");
    press_into(cx, handle, &view, "agent-account-save");
    assert_eq!(names(&base), ["house", "work"], "the account has its new name");
    let kept = accounts::profile_dir_in(&base, Product::Claude, "house").join("kept.txt");
    assert_eq!(std::fs::read_to_string(kept).unwrap(), "what the agent kept", "and its folder, with what is in it");
    assert!(!accounts::profile_dir_in(&base, Product::Claude, "home").exists());
    let said_now = said(cx, &view);
    assert!(said_now.contains("accounts claude made: Account home is now called house.\n") && !said_now.contains("accounts form:"), "the form is put away: {said_now}");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-account-row-claude-house") && !boxes.has("agent-account-row-claude-home"), "the line has the new name");
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn renaming_the_account_in_use_keeps_it_in_use_and_the_letters_of_a_name_alone_are_a_rename(cx: &mut TestAppContext) {
    let base = stand("window-account-rename-active");
    let (_guard, handle, view) = the_page(cx, &base);
    press_into(cx, handle, &view, "agent-account-rename-claude-work");
    type_name(cx, handle, &view, "Work");
    press_into(cx, handle, &view, "agent-account-save");
    assert_eq!(names(&base), ["Work", "home"]);
    assert_eq!(crate::testkit::accounts::active_profile_in(&base, Product::Claude, 2).map(|info| info.profile), Some("Work".to_string()), "the one in use is still it");
    assert!(said(cx, &view).contains("  account claude/Work: in-use\n"), "{}", said(cx, &view));
    // The name that it has is no change: the form closes and says nothing.
    press_into(cx, handle, &view, "agent-account-rename-claude-work");
    press_into(cx, handle, &view, "agent-account-save");
    let said_now = said(cx, &view);
    assert!(
        !said_now.contains("accounts form:") && !said_now.contains("accounts claude refused:") && !said_now.contains("accounts claude made:"),
        "{said_now}"
    );
    assert_eq!(names(&base), ["Work", "home"]);
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn remove_asks_once_and_the_second_press_deletes_that_folder_and_only_it(cx: &mut TestAppContext) {
    let base = stand("window-account-remove");
    let (_guard, handle, view) = the_page(cx, &base);
    press_into(cx, handle, &view, "agent-account-remove-claude-home");
    assert!(said(cx, &view).contains("  account claude/home: asked to remove\n"), "{}", said(cx, &view));
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-account-sure-claude-home"), "the line under the account says what goes");
    assert_eq!(names(&base), ["home", "work"], "the first press deletes nothing");
    assert!(accounts::profile_dir_in(&base, Product::Claude, "home").join("kept.txt").is_file());

    // A press on another account's Remove takes the question about the first back, and asks about the second.
    press_into(cx, handle, &view, "agent-account-remove-claude-work");
    let said_now = said(cx, &view);
    assert!(said_now.contains("  account claude/work: in-use asked to remove\n") && said_now.contains("  account claude/home:\n"), "{said_now}");
    assert_eq!(names(&base), ["home", "work"], "still nothing is deleted");

    press_into(cx, handle, &view, "agent-account-remove-claude-home");
    press_into(cx, handle, &view, "agent-account-remove-claude-home");
    assert_eq!(names(&base), ["work"], "the second press on the same account deletes it");
    assert!(!accounts::profile_dir_in(&base, Product::Claude, "home").exists(), "its folder, with what the agent kept in it");
    assert!(accounts::profile_dir_in(&base, Product::Claude, "work").is_dir() && accounts::profile_dir_in(&base, Product::Omp, "main").is_dir(), "no other folder is touched");
    let said_now = said(cx, &view);
    assert!(said_now.contains("accounts claude made: Account home is removed.\n") && !said_now.contains("signs in as it does by itself"), "{said_now}");
    assert_eq!(crate::testkit::accounts::active_profile_in(&base, Product::Claude, 2).map(|info| info.profile), Some("work".to_string()), "the one in use is still it");
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn removing_the_account_in_use_says_that_the_agent_is_on_its_own_login_again(cx: &mut TestAppContext) {
    let base = stand("window-account-remove-active");
    let (_guard, handle, view) = the_page(cx, &base);
    press_into(cx, handle, &view, "agent-account-remove-claude-work");
    press_into(cx, handle, &view, "agent-account-remove-claude-work");
    assert_eq!(names(&base), ["home"]);
    assert!(crate::testkit::accounts::active_profile_in(&base, Product::Claude, 2).is_none(), "no account is in use");
    let said_now = said(cx, &view);
    assert!(said_now.contains("accounts claude made: Account work is removed. Claude Code signs in as it does by itself again.\n"), "{said_now}");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_line_that_asks_names_the_folder_and_says_that_nothing_outside_it_is_touched() {
    let folder = std::path::Path::new("/accounts/claude/home");
    let words = crate::settings_ui::catalogue_page::account_row::sure_words("home", "Claude Code", folder);
    assert!(words.contains("/accounts/claude/home") && words.contains("what Claude Code kept in it, its login too"), "{words}");
    assert!(words.contains("Nothing outside that folder is touched"), "{words}");
}
