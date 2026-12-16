//! The accounts of an agent on the page of that agent, in the window (`build32_add_account_row`): `Add account` at the end of the menu in the head asks for a name in a line
//! of its own in the frame `Cursio in <Agent>`, refuses what `add_in` would refuse and says why, makes the account once, hands the new tab the agent's sign-in with the variable
//! of its folder, and does not make the account the one in use; the switch of the rotation is there from two accounts on and writes for that agent; and a pick of an account
//! in the menu moves to it. The store is a folder of the test's own, and what a tab is asked to type is only heard, never typed anywhere.

use super::agent_list::{entries_named, home_of, the_list};
use super::agents_calm::{open_panel, press_into};
use super::*;
use crate::accounts;
use crate::testkit::atomic_file::kit;
use crate::catalogue::State;
use crate::sessions::Product;

/// The lines of the tabs that the window asked for, each with whether it is run.
type Tabs = Rc<RefCell<Vec<(String, bool)>>>;

/// What the window asks the shell for: the lines of the tabs it opens, with whether they are run.
fn listen_for_tabs(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> (Tabs, gpui_kit::Subscription) {
    let lines = Tabs::default();
    let heard = lines.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(view, move |_, event: &SettingsEvent, _| match event {
            SettingsEvent::StartChat(line) => heard.borrow_mut().push((line.clone(), true)),
            SettingsEvent::TypeInNewTab(line) => heard.borrow_mut().push((line.clone(), false)),
            _ => {}
        })
    });
    (lines, listening)
}

/// The page with Claude Code and omp ready, the store in `base`, and the card of `open` shown.
fn the_page(cx: &mut TestAppContext, base: &std::path::Path, open: &str) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let home = home_of("account-row");
    let agents = entries_named(&["Claude Code", "omp"]).into_iter().map(|entry| (entry, State::Ready)).collect();
    let (guard, handle, view) = the_list(cx, &Config::default(), agents, &home);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.accounts_stand_in(base.to_path_buf()))).expect("the window is open");
    open_panel(cx, handle, &view, open);
    // The accounts are read out of the window's way when the card opens; the read is waited for.
    cx.run_until_parked();
    drawn(cx, handle);
    (guard, handle, view)
}

/// A press on the menu of the accounts in the head of the page and then on its last entry, as a hand does: the form of a new account opens in the frame. The head goes up with the page, so the page
/// is taken to its top first, as a person scrolls up to the menu.
fn open_the_form(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    super::agent_list::at_the_top(cx, handle);
    drawn(cx, handle);
    click(cx, handle, "select-agent-page-account");
    click(cx, handle, "agent-page-account-add-account");
}

/// What the new tab is asked to type for `command` with the variable `name` set to `folder`: the line of the shell that a tab starts here.
fn sign_in_words(name: &str, folder: &str, command: &str) -> String {
    crate::os_shell::typed_form().with_variable(name, folder, command).expect("a folder with no control character")
}

fn type_name(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.type_catalogue("account", text, window, cx))).expect("the window is open");
    drawn(cx, handle);
}

#[gpui_kit::test]
fn a_name_that_is_refused_says_why_and_makes_nothing_and_a_good_one_makes_the_account_once_and_opens_the_sign_in(cx: &mut TestAppContext) {
    let base = kit::folder("window-account-add");
    let (_guard, handle, view) = the_page(cx, &base, "claude-code");
    let (tabs, _listening) = listen_for_tabs(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("select-agent-page-account"), "the head has the menu that ends in Add account: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.has("agent-account-name"), "the form is not there until the entry is pressed");
    open_the_form(cx, handle);
    assert!(drawn(cx, handle).has("agent-account-name"), "a press asks for a name in the page's own line");

    type_name(cx, handle, &view, "my work");
    press_into(cx, handle, &view, "agent-account-save");
    let said_now = said(cx, &view);
    assert!(said_now.contains("accounts claude refused: A name can have letters, digits, - _ and . only, with no space\n"), "{said_now}");
    assert!(drawn(cx, handle).has("agent-account-said-claude"), "the reason is drawn under the field");
    assert!(accounts::list_in(&base, Some(Product::Claude), 1).is_empty() && tabs.borrow().is_empty(), "nothing is made and no tab is opened");

    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.account_escape(window, cx))).expect("the window is open");
    type_name(cx, handle, &view, "work");
    press_into(cx, handle, &view, "agent-account-save");
    let made = accounts::list_in(&base, Some(Product::Claude), 1);
    assert_eq!(made.iter().map(|info| info.profile.as_str()).collect::<Vec<_>>(), ["work"], "the account is made, once");
    assert!(!made[0].active && crate::testkit::accounts::active_profile_in(&base, Product::Claude, 1).is_none(), "and it is not the one in use");
    let tabs = tabs.borrow().clone();
    assert_eq!(tabs.len(), 1, "one tab: {tabs:?}");
    let (line, run) = &tabs[0];
    assert!(*run, "the sign-in of Claude Code has a command, so it is run");
    // The line is in the words of the shell that the new tab starts (`env` for a POSIX shell, `$env:` for PowerShell, `set` for `cmd`): the same words, with
    // the whole path of the profile's folder, which is a `/` path on a Mac and a `\` path with a drive on Windows.
    let folder = made[0].dir.display().to_string();
    assert_eq!(line, &sign_in_words("CLAUDE_CONFIG_DIR", &folder, "claude auth login"));
    assert!(line.contains(&folder) && line.contains(&base.display().to_string()), "the variable is the folder of the profile: {line}");
    #[cfg(unix)]
    assert!(line.starts_with("env CLAUDE_CONFIG_DIR=") && line.ends_with("/claude/work claude auth login"), "a Mac's line is as it was: {line}");
    let said_now = said(cx, &view);
    assert!(said_now.contains("accounts claude made: Account work is made and not switched to. Sign in as the other account in the new tab.\n"), "{said_now}");
    assert!(!said_now.contains("accounts form:"), "the form is put away");

    // The same name again is the account that is there: refused, and no second tab.
    open_the_form(cx, handle);
    type_name(cx, handle, &view, "WORK");
    press_into(cx, handle, &view, "agent-account-save");
    assert!(said(cx, &view).contains("accounts claude refused: There is already an account called WORK\n"), "{}", said(cx, &view));
    assert_eq!(accounts::list_in(&base, Some(Product::Claude), 1).len(), 1);
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn an_agent_with_no_sign_in_command_is_given_its_line_typed_and_not_run_and_the_account_in_use_is_left_alone(cx: &mut TestAppContext) {
    let base = kit::folder("window-account-omp");
    accounts::add_in(&base, Product::Omp, "main", 1).unwrap();
    let (_guard, handle, view) = the_page(cx, &base, "omp");
    let (tabs, _listening) = listen_for_tabs(cx, &view);
    open_the_form(cx, handle);
    type_name(cx, handle, &view, "second");
    press_into(cx, handle, &view, "agent-account-save");
    let tabs = tabs.borrow().clone();
    assert_eq!(tabs.len(), 1, "{tabs:?}");
    assert!(!tabs[0].1, "typed, so that the person starts it");
    let made = accounts::list_in(&base, Some(Product::Omp), 2);
    let second = made.iter().find(|info| info.profile == "second").expect("the account is made");
    assert_eq!(tabs[0].0, sign_in_words("PI_CODING_AGENT_DIR", &second.dir.display().to_string(), "omp"), "the whole path of the profile's folder, in the words of the tab's shell");
    #[cfg(unix)]
    assert!(tabs[0].0.starts_with("env PI_CODING_AGENT_DIR=") && tabs[0].0.ends_with("/omp/second omp"), "a Mac's line is as it was: {}", tabs[0].0);
    assert!(said(cx, &view).contains("In the new tab press Return, then type /login."), "{}", said(cx, &view));
    assert_eq!(crate::testkit::accounts::active_profile_in(&base, Product::Omp, 2).unwrap().profile, "main", "the one in use does not change");
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn the_switch_is_not_there_with_one_account_and_is_there_with_two_and_writes_for_that_agent_alone(cx: &mut TestAppContext) {
    let base = kit::folder("window-account-switch");
    accounts::add_in(&base, Product::Claude, "work", 1).unwrap();
    let (_guard, handle, view) = the_page(cx, &base, "claude-code");
    assert!(!drawn(cx, handle).has("agent-account-auto-claude"), "one account: nothing to move to");
    assert!(!said(cx, &view).contains("moves to the next at a limit"), "{}", said(cx, &view));

    accounts::add_in(&base, Product::Claude, "play", 2).unwrap();
    accounts::add_in(&base, Product::Omp, "one", 2).unwrap();
    cx.update_window(handle, |_, _, cx| view.update(cx, |_, cx| cx.notify())).expect("the window is open");
    assert!(drawn(cx, handle).has("agent-account-auto-claude"), "two accounts: the switch");
    let said_now = said(cx, &view);
    assert!(said_now.contains("  accounts claude: 2 accounts, moves to the next at a limit off\n"), "the store's default is what it shows: {said_now}");
    assert!(!said_now.contains("accounts omp:"), "omp has one account and no switch: {said_now}");

    press_into(cx, handle, &view, "agent-account-auto-claude");
    assert!(accounts::auto_rotate_in(&base, Product::Claude), "the store is written");
    assert!(!accounts::auto_rotate_in(&base, Product::Omp) && !accounts::auto_rotate_in(&base, Product::Codex), "for Claude alone");
    assert!(said(cx, &view).contains("  accounts claude: 2 accounts, moves to the next at a limit on\n"), "{}", said(cx, &view));
    press_into(cx, handle, &view, "agent-account-auto-claude");
    assert!(!accounts::auto_rotate_in(&base, Product::Claude));
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn a_switch_that_cannot_be_saved_says_so_under_itself_and_stays_where_the_store_has_it(cx: &mut TestAppContext) {
    let base = kit::folder("window-account-unsaved");
    accounts::add_in(&base, Product::Claude, "work", 1).unwrap();
    accounts::add_in(&base, Product::Claude, "team", 1).unwrap();
    std::fs::remove_file(base.join("accounts.json")).unwrap();
    std::fs::create_dir(base.join("accounts.json")).unwrap();
    let (_guard, handle, view) = the_page(cx, &base, "claude-code");
    press_into(cx, handle, &view, "agent-account-auto-claude");
    let said_now = said(cx, &view);
    assert!(said_now.contains("accounts claude rotation: Could not save the change: "), "{said_now}");
    assert!(!said_now.contains("os error"), "{said_now}");
    assert!(said_now.contains("moves to the next at a limit off"), "the switch shows the store: {said_now}");
    assert!(drawn(cx, handle).has("agent-account-said-claude"), "and the reason is drawn under it");
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn an_agent_with_no_variable_for_its_folder_or_one_that_is_not_here_has_no_row(cx: &mut TestAppContext) {
    let base = kit::folder("window-account-none");
    let home = home_of("account-none");
    let agents = entries_named(&["Claude Code", "Codex"]);
    let (_guard, handle, view) = the_list(cx, &Config::default(), vec![(agents[0].clone(), State::Ready), (agents[1].clone(), State::NotFound)], &home);
    cx.update_window(handle, |_, _, cx| view.update(cx, |view, _| view.accounts_stand_in(base.clone()))).expect("the window is open");
    open_panel(cx, handle, &view, "claude-code");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("select-agent-page-account"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    // Codex is not here: its page has no menu of accounts.
    let boxes = open_panel(cx, handle, &view, "codex");
    assert!(!boxes.has("select-agent-page-account"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn the_menu_in_the_head_shows_the_account_in_use_and_a_pick_of_another_moves_to_it_and_a_pick_of_the_one_in_use_does_nothing(cx: &mut TestAppContext) {
    let base = kit::folder("window-account-chip");
    accounts::add_in(&base, Product::Claude, "work", 1).unwrap();
    accounts::add_in(&base, Product::Claude, "home", 1).unwrap();
    let (_guard, handle, view) = the_page(cx, &base, "claude-code");
    assert!(drawn(cx, handle).has("select-agent-page-account"), "the menu is in the head");
    assert_eq!(crate::testkit::accounts::active_profile_in(&base, Product::Claude, 1).map(|info| info.profile).as_deref(), Some("work"), "the first account that was made is in use");
    // The one in use is lit in the menu and a press on it changes nothing: the store is not written.
    let store_before = std::fs::read_to_string(base.join("accounts.json")).expect("the store is written");
    click(cx, handle, "select-agent-page-account");
    click(cx, handle, "agent-page-account-work");
    assert_eq!(std::fs::read_to_string(base.join("accounts.json")).expect("the store is still there"), store_before, "the press writes nothing");
    // Mended to the NEW fact (the review before a default changes): a pick of the other only asks. The line under the accounts says whom it would change, the store is not written, and the press on
    // `Cancel` takes the question back with nothing moved.
    click(cx, handle, "select-agent-page-account");
    click(cx, handle, "agent-page-account-home");
    assert_eq!(std::fs::read_to_string(base.join("accounts.json")).expect("the store is still there"), store_before, "a pick only asks");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("agent-account-switch-claude") && boxes.has("agent-account-switch-confirm-claude") && boxes.has("agent-account-switch-cancel-claude"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(said(cx, &view).contains("accounts claude asked to use: home"), "{}", said(cx, &view));
    press_into(cx, handle, &view, "agent-account-switch-cancel-claude");
    assert!(!drawn(cx, handle).has("agent-account-switch-claude"), "the question is taken back");
    assert_eq!(crate::testkit::accounts::active_profile_in(&base, Product::Claude, 1).map(|info| info.profile).as_deref(), Some("work"), "nothing moved");
    // A pick and the press that confirms it move to the other account, and the question is gone.
    super::agent_list::at_the_top(cx, handle);
    drawn(cx, handle);
    click(cx, handle, "select-agent-page-account");
    click(cx, handle, "agent-page-account-home");
    press_into(cx, handle, &view, "agent-account-switch-confirm-claude");
    let moved = crate::testkit::accounts::active_profile_in(&base, Product::Claude, 1).expect("an account is in use now");
    assert_eq!(moved.profile, "home", "the confirmed pick moved to the other account");
    assert!(!drawn(cx, handle).has("agent-account-switch-claude") && !said(cx, &view).contains("asked to use"), "{}", said(cx, &view));
    assert!(!said(cx, &view).contains("accounts claude refused"), "{}", said(cx, &view));
    let _ = std::fs::remove_dir_all(&base);
}

#[gpui_kit::test]
fn the_question_of_a_pick_goes_when_another_agent_or_another_tab_is_shown_and_never_moves_an_account(cx: &mut TestAppContext) {
    let base = kit::folder("window-account-review-goes");
    accounts::add_in(&base, Product::Claude, "work", 1).unwrap();
    accounts::add_in(&base, Product::Claude, "home", 1).unwrap();
    let (_guard, handle, view) = the_page(cx, &base, "claude-code");
    super::agent_list::at_the_top(cx, handle);
    drawn(cx, handle);
    click(cx, handle, "select-agent-page-account");
    click(cx, handle, "agent-page-account-home");
    assert!(drawn(cx, handle).has("agent-account-switch-claude"), "the question is asked");
    // Another tab and back: the card is as it was left, but the question was for the card that it was asked on.
    click(cx, handle, "agents-tab-thread");
    drawn(cx, handle);
    click(cx, handle, "agents-tab-agent");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("agent-account-switch-claude"), "the question does not wait on a card that was left");
    assert_eq!(crate::testkit::accounts::active_profile_in(&base, Product::Claude, 1).map(|info| info.profile).as_deref(), Some("work"), "leaving moved nothing");
    // The same for another agent being shown.
    super::agent_list::at_the_top(cx, handle);
    drawn(cx, handle);
    click(cx, handle, "select-agent-page-account");
    click(cx, handle, "agent-page-account-home");
    assert!(drawn(cx, handle).has("agent-account-switch-claude"));
    open_panel(cx, handle, &view, "omp");
    open_panel(cx, handle, &view, "claude-code");
    assert!(!drawn(cx, handle).has("agent-account-switch-claude"), "the question does not outlive the card it was asked on");
    assert_eq!(crate::testkit::accounts::active_profile_in(&base, Product::Claude, 1).map(|info| info.profile).as_deref(), Some("work"));
    let _ = std::fs::remove_dir_all(&base);
}
