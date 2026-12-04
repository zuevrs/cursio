//! One account for a project, on the Agents page (the row under the switch of the rotation of an agent that has two accounts or more): a project and the account it works on. The choice
//! is written to the store of the accounts (`products.<agent>.projects`), and the readers of the account (`accounts::active_env_for_in`) give the folders of that project the account and every
//! other folder the one in use; a choice of the one in use takes the project back to it. The row is the last of the account block, it is there only where there are two accounts and a project to
//! give one to, and what cannot be written is said under it and changes nothing. The store is a folder of the test's own. Nothing here pins a size, a colour or a word.

use super::agent_list::{entries_named, home_of, the_list};
use super::agent_page::open_agent_more;
use super::agents_calm::{open_panel, press_into};
use super::your_projects::known;
use super::*;
use crate::accounts;
use crate::testkit::atomic_file::kit;
use crate::catalogue::State;
use crate::sessions::Product;
use crate::settings_ui::catalogue_page::account_project::{SAME_ACCOUNT, selects_of};
use std::path::{Path, PathBuf};

/// The page with Claude Code ready, the store in `base`, the projects that the window lists, and the panel of Claude Code shown.
fn the_page(cx: &mut TestAppContext, base: &Path, projects: &[PathBuf]) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let home = home_of("account-project-row");
    let agents = entries_named(&["Claude Code"]).into_iter().map(|entry| (entry, State::Ready)).collect();
    let (guard, handle, view) = the_list(cx, &Config::default(), agents, &home);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.accounts_stand_in(base.to_path_buf()))).expect("the window is open");
    known(cx, handle, &view, projects);
    open_panel(cx, handle, &view, "claude-code");
    // The accounts stand in the fold of the page (More), which is open here.
    open_agent_more(cx, handle, &view);
    (guard, handle, view)
}

/// Claude Code with `work`, which is the one in use, and `home`.
fn stand(name: &str) -> PathBuf {
    let base = kit::folder(name);
    accounts::add_in(&base, Product::Claude, "work", 1).unwrap();
    accounts::add_in(&base, Product::Claude, "home", 1).unwrap();
    base
}

/// The page is drawn again after something outside it changed the store or the list of projects.
fn again(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>) -> Drawn {
    cx.update_window(handle, |_, _, cx| view.update(cx, |_, cx| cx.notify())).expect("the window is open");
    drawn(cx, handle)
}

/// A row of a choice that is open, taken by its press: the chip first, then the row that has the words.
fn choose(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, select: &str, words: &str) {
    press_into(cx, handle, view, &format!("select-{select}"));
    click(cx, handle, &format!("{select}-{}", crate::probe::slug(words, || "1".to_string())));
}

#[gpui_kit::test]
fn the_row_is_the_last_of_the_account_block_under_the_switch_and_only_where_there_are_two_accounts_and_a_project(cx: &mut TestAppContext) {
    let base = stand("window-account-project-row");
    let (alpha, beta) = (kit::folder("account-alpha"), kit::folder("account-beta"));
    let (_guard, handle, view) = the_page(cx, &base, &[alpha.clone(), beta.clone()]);
    let (project, account) = selects_of(Product::Claude);
    let boxes = drawn(cx, handle);
    for name in [format!("select-{project}"), format!("select-{account}")] {
        assert!(boxes.has(&name), "{name}: {:?}", boxes.0.keys().filter(|key| key.contains("account")).collect::<Vec<_>>());
    }
    assert!(boxes.at("agent-account-auto-claude").y < boxes.at(&format!("select-{project}")).y, "the row is under the switch and not above the accounts");
    assert!(boxes.at("agent-account-row-claude-work").y < boxes.at("agent-account-auto-claude").y, "the accounts are above the switch, and the switch above the row");

    // No project to give an account to: nothing to choose.
    known(cx, handle, &view, &[]);
    assert!(!again(cx, handle, &view).has(&format!("select-{project}")), "the window lists no project");
    known(cx, handle, &view, &[alpha, beta]);
    assert!(again(cx, handle, &view).has(&format!("select-{project}")));

    // One account is nothing to choose between.
    accounts::remove_in_a_click(&base, Product::Claude, "home").unwrap();
    let boxes = again(cx, handle, &view);
    assert!(!boxes.has(&format!("select-{project}")) && !boxes.has(&format!("select-{account}")), "an agent with one account has no row");
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn a_project_is_given_an_account_by_two_choices_and_the_readers_read_it_there_and_the_one_in_use_takes_it_back(cx: &mut TestAppContext) {
    let base = stand("window-account-project-give");
    let (alpha, beta) = (kit::folder("account-alpha"), kit::folder("account-beta"));
    let (_guard, handle, view) = the_page(cx, &base, &[alpha.clone(), beta.clone()]);
    let (project, account) = selects_of(Product::Claude);
    let dir = |name: &str| accounts::profile_dir_in(&base, Product::Claude, name);
    let reads = |folder: &Path| accounts::active_env_for_in(&base, Product::Claude, Some(folder), 0).map(|(_, dir)| dir);
    assert_eq!(reads(&alpha), Some(dir("work")), "every folder works on the one in use before a project is given an account");
    assert!(said(cx, &view).contains("project row is about") && said(cx, &view).contains("works on the one in use"), "{}", said(cx, &view));

    // The first project of the list is the one the row is about: it is given `home`.
    choose(cx, handle, &view, account, "home");
    assert_eq!(accounts::projects_in(&base, Product::Claude), [(alpha.clone(), "home".to_string())], "the store is written");
    assert_eq!(reads(&alpha), Some(dir("home")), "the project works on it");
    assert_eq!(reads(&alpha.join("src")), Some(dir("home")), "and so does every folder in it");
    assert_eq!(reads(&beta), Some(dir("work")), "another project works on the one in use");
    assert_eq!(crate::testkit::accounts::active_profile_in(&base, Product::Claude, 2).map(|info| info.profile), Some("work".to_string()), "which is still the one in use");
    let said_now = said(cx, &view);
    assert!(said_now.contains(&format!("project {} works on home\n", alpha.display())), "{said_now}");

    // Another project is chosen: the row shows what it works on, and giving it an account leaves the first as it was.
    choose(cx, handle, &view, project, &crate::projects::name_of(&beta));
    assert!(said(cx, &view).contains(&format!("project row is about {} and works on the one in use", beta.display())), "{}", said(cx, &view));
    choose(cx, handle, &view, account, "work");
    assert_eq!(accounts::projects_in(&base, Product::Claude), [(alpha.clone(), "home".to_string()), (beta.clone(), "work".to_string())]);

    // The first choice of the account's list takes a project back to the one in use.
    choose(cx, handle, &view, project, &crate::projects::name_of(&alpha));
    choose(cx, handle, &view, account, SAME_ACCOUNT);
    assert_eq!(accounts::projects_in(&base, Product::Claude), [(beta, "work".to_string())]);
    assert_eq!(reads(&alpha), Some(dir("work")), "the project works on the one in use again");
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn what_cannot_be_written_is_said_under_the_row_and_changes_nothing(cx: &mut TestAppContext) {
    let base = stand("window-account-project-refused");
    let alpha = kit::folder("account-alpha");
    let (_guard, handle, view) = the_page(cx, &base, std::slice::from_ref(&alpha));
    let (_, account) = selects_of(Product::Claude);
    std::fs::remove_file(base.join("accounts.json")).unwrap();
    std::fs::create_dir(base.join("accounts.json")).unwrap();
    choose(cx, handle, &view, account, "home");
    let said_now = said(cx, &view);
    assert!(said_now.contains("accounts claude refused: "), "{said_now}");
    assert!(accounts::projects_in(&base, Product::Claude).is_empty(), "nothing was given");
    let _ = std::fs::remove_dir_all(&base);
}
