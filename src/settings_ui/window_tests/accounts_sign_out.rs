//! `Sign out` on the card of an agent (`accounts_page/sign_out.rs`), in the window: it stands beside `Sign in again` for every account of an agent whose card knows a way. Where Cursio asks the agent
//! itself (a program here stands in for the adapter: no real agent, no login, nothing of this computer's accounts) the first press only says what the next one does, with `Cancel` to take it back;
//! where the agent signs out on its own screen or with a line of its own program, one press types that in a new tab, for the person to run. What came of it is one line under the account.

use super::accounts_page::{accounts_said, listen_for_tabs, open_card, the_page, the_page_of};
use super::agents_calm::press_into;
use super::*;
use crate::accounts;
use crate::testkit::atomic_file::kit;
use crate::catalogue::State;
use crate::sessions::Product;

/// An account of each of the five agents that have accounts, named `main` (and `work` for Claude Code, the one the tests press).
fn five_agents(base: &std::path::Path) {
    let now = crate::limits::now();
    for (product, name) in [(Product::Claude, "work"), (Product::Codex, "main"), (Product::Cursor, "main"), (Product::OpenCode, "main"), (Product::Omp, "main")] {
        accounts::add_in(base, product, name, now).unwrap();
    }
}

/// What the page says of the sign-outs, as a script reads it: the lines that begin `sign-out:`.
fn sign_out_said(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Vec<String> {
    said(cx, view).lines().filter(|line| line.starts_with("  sign-out: ")).map(str::to_string).collect()
}

/// Claude Code's entry in the list, started by `script` in place of its adapter, with the file `staged` in `dir`.
fn claude_runs(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<SettingsView>, dir: &std::path::Path, script: &str) {
    let mut entry = crate::catalogue::merged(&Config::default()).entries.into_iter().find(|entry| entry.name == "Claude Code").expect("Claude Code is in the catalogue");
    entry.command = crate::testkit::agent_program::staged(dir, "claude-agent-acp", script);
    cx.update_window(handle, |_, _, cx| {
        view.update(cx, |view, cx| {
            view.catalogue_stand_in(vec![(entry, State::Ready)]);
            cx.notify();
        })
    })
    .expect("the window is open");
}

/// What a stand-in adapter says when it can sign out: its `initialize` says `auth.logout`, and `logout` is answered. It writes the account's folder, as the variable gives it, to `seen` first.
fn offers(seen: &std::path::Path) -> String {
    format!(
        "printf '%s\\n' \"$CLAUDE_CONFIG_DIR\" > '{}'\nread -r hello\nprintf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{{\"protocolVersion\":1,\"agentCapabilities\":{{\"auth\":{{\"logout\":{{}}}}}}}}}}'\nread -r out\nprintf '%s\\n' '{{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{{}}}}'\n",
        seen.display()
    )
}

/// An adapter that did not say it can sign out.
const SILENT: &str = "read -r hello\nprintf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":1,\"agentCapabilities\":{}}}'\nsleep 1\n";

/// An adapter that can, and says no when it is asked.
const REFUSES: &str = "read -r hello\nprintf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":1,\"agentCapabilities\":{\"auth\":{\"logout\":{}}}}}'\nread -r out\nprintf '%s\\n' '{\"jsonrpc\":\"2.0\",\"id\":2,\"error\":{\"code\":-32603,\"message\":\"the keychain would not open\"}}'\n";

#[gpui_kit::test]
fn every_account_of_an_agent_with_a_way_to_sign_out_has_the_button_beside_sign_in_again(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-sign-out-buttons");
    five_agents(&base);
    let (_guard, handle, view) = the_page(cx, &base);
    for (agent, slug, name) in [("Claude Code", "claude", "work"), ("Codex", "codex", "main"), ("Cursor Agent", "cursor", "main"), ("OpenCode", "opencode", "main"), ("omp", "omp", "main")] {
        open_card(cx, handle, &view, agent);
        let boxes = drawn(cx, handle);
        assert!(boxes.has(&format!("accounts-sign-in-{slug}-{name}")) && boxes.has(&format!("accounts-sign-out-{slug}-{name}")), "{slug}: Sign out and Sign in again are both there");
    }
}

#[gpui_kit::test]
fn where_cursio_signs_out_itself_the_first_press_says_what_the_next_does_and_types_nothing_and_cancel_takes_it_back(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-sign-out-first");
    five_agents(&base);
    let (_guard, handle, view) = the_page_of(cx, &base, "Codex");
    let (tabs, _listening) = listen_for_tabs(cx, &view);
    assert!(!drawn(cx, handle).has("accounts-sign-out-cancel-codex-main"), "nothing was asked, so there is nothing to cancel");
    press_into(cx, handle, &view, "accounts-sign-out-codex-main");
    assert!(tabs.borrow().is_empty(), "the first press asks and does not do: {:?}", tabs.borrow());
    let lines = accounts_said(cx, &view);
    assert!(lines.iter().any(|line| line.starts_with("  account: Codex main") && line.ends_with(" sign-out:sure")), "{lines:?}");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("accounts-sign-out-said-codex-main"), "the line under the account says what the next press does");
    assert!(boxes.has("accounts-sign-out-cancel-codex-main"), "Cancel stands beside Sign out while the next press is the sure one");
    assert!(!boxes.has("accounts-sign-in-codex-main"), "while the question stands it is only whether to sign out");
    let said = sign_out_said(cx, &view);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("main") && said[0].contains("Codex"), "the line names the account and the agent: {said:?}");
    press_into(cx, handle, &view, "accounts-sign-out-cancel-codex-main");
    assert!(accounts_said(cx, &view).iter().all(|line| !line.contains("sign-out:")), "the question is taken back: {:?}", accounts_said(cx, &view));
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("accounts-sign-out-cancel-codex-main") && boxes.has("accounts-sign-in-codex-main") && tabs.borrow().is_empty(), "the account stands as it did");
}

#[gpui_kit::test]
fn an_agent_that_signs_out_with_a_line_of_its_own_program_has_that_line_typed_in_a_new_tab_by_one_press_and_not_run(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-sign-out-line");
    five_agents(&base);
    let (_guard, handle, view) = the_page_of(cx, &base, "OpenCode");
    let (tabs, _listening) = listen_for_tabs(cx, &view);
    press_into(cx, handle, &view, "accounts-sign-out-opencode-main");
    let folder = accounts::profile_dir_in(&base, Product::OpenCode, "main").display().to_string();
    let expected = crate::os_shell::typed_form().with_variable("OPENCODE_CONFIG_DIR", &folder, "opencode auth logout").expect("a folder with no control character");
    assert_eq!(*tabs.borrow(), [(expected, false)], "one tab, typed and not run, with the variable that names the account's folder and for nothing else");
    let lines = accounts_said(cx, &view);
    assert!(lines.iter().any(|line| line.starts_with("  account: OpenCode main") && line.ends_with(" sign-out:done")), "the press is over, and the line says what to do in the tab: {lines:?}");
}

#[gpui_kit::test]
fn an_agent_that_signs_out_on_its_own_screen_has_its_program_typed_and_the_word_to_type_said(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-sign-out-screen");
    five_agents(&base);
    let (_guard, handle, view) = the_page_of(cx, &base, "Cursor Agent");
    let (tabs, _listening) = listen_for_tabs(cx, &view);
    for (agent, slug, var, program) in [("Cursor Agent", "cursor", "CURSOR_CONFIG_DIR", "cursor-agent"), ("omp", "omp", "PI_CODING_AGENT_DIR", "omp")] {
        open_card(cx, handle, &view, agent);
        tabs.borrow_mut().clear();
        press_into(cx, handle, &view, &format!("accounts-sign-out-{slug}-main"));
        let product = accounts::product_named(slug).expect("an agent with accounts");
        let folder = accounts::profile_dir_in(&base, product, "main").display().to_string();
        let expected = crate::os_shell::typed_form().with_variable(var, &folder, program).expect("a folder with no control character");
        assert_eq!(*tabs.borrow(), [(expected, false)], "{slug}: its own program is typed, for the person to start and sign out on its screen");
        let said = sign_out_said(cx, &view);
        assert!(said.iter().any(|line| line.contains("/logout")), "{slug}: the word of its screen is said: {said:?}");
    }
}

#[gpui_kit::test]
fn an_account_of_pi_has_sign_out_beside_sign_in_again_and_its_program_is_typed_with_the_word_of_its_screen_said(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-sign-out-pi");
    accounts::add_in(&base, Product::Pi, "main", crate::limits::now()).unwrap();
    let (_guard, handle, view) = the_page_of(cx, &base, "pi");
    let (tabs, _listening) = listen_for_tabs(cx, &view);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("accounts-sign-in-pi-main") && boxes.has("accounts-sign-out-pi-main"), "pi's account is listed, with Sign out and Sign in again both there");
    press_into(cx, handle, &view, "accounts-sign-out-pi-main");
    let folder = accounts::profile_dir_in(&base, Product::Pi, "main").display().to_string();
    let expected = crate::os_shell::typed_form().with_variable("PI_CODING_AGENT_DIR", &folder, "pi").expect("a folder with no control character");
    assert_eq!(*tabs.borrow(), [(expected, false)], "pi's own program is typed, for the person to start and sign out on its screen, with the variable that names the account's folder");
    let said = sign_out_said(cx, &view);
    assert!(said.iter().any(|line| line.contains("/logout")), "the word of its screen is said: {said:?}");
}

/// The window is given its turn between looks until `ready` says what the test waits for: the program that was asked runs on another thread, and the time only ends a hang.
#[cfg(unix)]
fn until(cx: &mut TestAppContext, mut ready: impl FnMut(&mut TestAppContext) -> bool) {
    let end = std::time::Instant::now() + crate::testkit::slack_for(std::time::Duration::from_secs(20));
    while std::time::Instant::now() < end {
        cx.run_until_parked();
        if ready(cx) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_that_says_it_can_is_asked_over_its_own_protocol_with_the_account_folder_and_the_line_says_so(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-sign-out-asks");
    let program = kit::folder("accounts-sign-out-asks-program");
    five_agents(&base);
    let (_guard, handle, view) = the_page(cx, &base);
    claude_runs(cx, handle, &view, &program, &offers(&program.join("seen")));
    let (tabs, _listening) = listen_for_tabs(cx, &view);
    press_into(cx, handle, &view, "accounts-sign-out-claude-work");
    press_into(cx, handle, &view, "accounts-sign-out-claude-work");
    until(cx, |cx| accounts_said(cx, &view).iter().any(|line| line.contains(" sign-out:done")));
    let said = sign_out_said(cx, &view);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("work") && accounts_said(cx, &view).iter().any(|line| line.contains(" sign-out:done")), "{said:?}");
    assert!(tabs.borrow().is_empty(), "nothing was typed where the agent did it itself: {:?}", tabs.borrow());
    let folder = accounts::profile_dir_in(&base, Product::Claude, "work");
    assert_eq!(std::fs::read_to_string(program.join("seen")).unwrap().trim(), folder.display().to_string(), "the account's folder was the one variable of that one program");
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_that_did_not_say_it_can_is_not_asked_and_its_own_line_is_typed_instead(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-sign-out-silent");
    let program = kit::folder("accounts-sign-out-silent-program");
    five_agents(&base);
    let (_guard, handle, view) = the_page(cx, &base);
    claude_runs(cx, handle, &view, &program, SILENT);
    let (tabs, _listening) = listen_for_tabs(cx, &view);
    press_into(cx, handle, &view, "accounts-sign-out-claude-work");
    press_into(cx, handle, &view, "accounts-sign-out-claude-work");
    until(cx, |_| !tabs.borrow().is_empty());
    let folder = accounts::profile_dir_in(&base, Product::Claude, "work").display().to_string();
    let expected = crate::os_shell::typed_form().with_variable("CLAUDE_CONFIG_DIR", &folder, "claude auth logout").expect("a folder with no control character");
    assert_eq!(*tabs.borrow(), [(expected, false)], "the line is typed, not run");
    let said = sign_out_said(cx, &view);
    assert!(said.len() == 1 && said[0].contains("Claude Code"), "the line says which agent did not offer it: {said:?}");
}

#[cfg(unix)]
#[gpui_kit::test]
fn an_agent_that_says_no_is_heard_and_its_own_line_is_typed_in_its_place(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-sign-out-refused");
    let program = kit::folder("accounts-sign-out-refused-program");
    five_agents(&base);
    let (_guard, handle, view) = the_page(cx, &base);
    claude_runs(cx, handle, &view, &program, REFUSES);
    let (tabs, _listening) = listen_for_tabs(cx, &view);
    press_into(cx, handle, &view, "accounts-sign-out-claude-work");
    press_into(cx, handle, &view, "accounts-sign-out-claude-work");
    until(cx, |cx| accounts_said(cx, &view).iter().any(|line| line.contains(" sign-out:failed")));
    cx.run_until_parked();
    let said = sign_out_said(cx, &view);
    assert!(said.iter().any(|line| line.contains("the keychain would not open")), "the agent's own words say why: {said:?}");
    let folder = accounts::profile_dir_in(&base, Product::Claude, "work").display().to_string();
    let expected = crate::os_shell::typed_form().with_variable("CLAUDE_CONFIG_DIR", &folder, "claude auth logout").expect("a folder with no control character");
    assert_eq!(*tabs.borrow(), [(expected, false)], "a refusal is not where the press ends: the line is typed, not run");
    let boxes = drawn(cx, handle);
    assert!(boxes.has("accounts-sign-out-claude-work"), "and it can be pressed again");
}

#[gpui_kit::test]
fn signing_in_again_lets_go_of_what_a_sign_out_said(cx: &mut TestAppContext) {
    let base = kit::folder("accounts-sign-out-then-in");
    five_agents(&base);
    let (_guard, handle, view) = the_page_of(cx, &base, "OpenCode");
    press_into(cx, handle, &view, "accounts-sign-out-opencode-main");
    assert!(accounts_said(cx, &view).iter().any(|line| line.contains(" sign-out:done")));
    press_into(cx, handle, &view, "accounts-sign-in-opencode-main");
    assert!(accounts_said(cx, &view).iter().all(|line| !line.contains("sign-out:")), "the account is being signed in to again, and nothing of the sign-out is left: {:?}", accounts_said(cx, &view));
}
