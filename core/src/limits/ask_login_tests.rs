//! What is asked of an agent is asked of the account that is in use, and an answer that comes after the account moved is the other account's: it is let go of, and nothing is said of it. The programs that are
//! started are stand-ins of the test's own (a few lines of `sh` that print what is in a file of the folder they were given); no agent is run and no login is asked. Every test has a store of accounts and
//! folders of its own, and the person's own are never touched.

use super::*;
use crate::accounts;

const NOW: i64 = 1_790_000_000;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-limits-ask-login-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// What an agent told at `NOW`: the 5 hours reset in three, the week in three days.
fn told(five: f32, week: f32) -> Limits {
    let window = |used: f32, resets_in: i64| Some(Window { used, resets_at: NOW + resets_in });
    Limits { pools: Vec::new(), five_hour: window(five, 3 * 3600), week: window(week, 3 * 86_400), month: None, seen_at: NOW, plan: Some("pro".to_string()) }
}

/// The 5 hours that an answer says were used.
fn used(told: Option<Limits>) -> Option<f32> {
    told?.five_hour.map(|window| window.used)
}

/// A store with the accounts `work` (in use) and `team` of `product`.
fn two_accounts(product: Product, name: &str) -> PathBuf {
    let store = folder(name);
    accounts::add_in(&store, product, "work", NOW).unwrap();
    accounts::add_in(&store, product, "team", NOW).unwrap();
    store
}

#[test]
fn an_answer_of_codex_that_comes_after_the_account_moved_is_the_other_logins_and_is_let_go_of() {
    let store = two_accounts(Product::Codex, "pending-codex");
    let _held = accounts::accounts_dir_for_test(&store);
    assert_eq!(login::on(Product::Codex).login, "work", "the question began on work");
    accounts::use_profile_in(&store, Product::Codex, "team", NOW).unwrap();
    assert_eq!(login::on(Product::Codex).login, "team", "and the person turned to team before it was answered");
    codex_ask::settle(Ok(told(61.0, 20.0)), NOW, "work");
    assert_eq!(codex_ask::asked(NOW), None, "work's answer is not team's");
    assert_eq!(at_hand::outcome_of("Codex"), None, "nor is what came of the question");
    codex_ask::settle(Err(codex_ask::Failure::SignIn), NOW, "work");
    assert_eq!(codex_ask::ask_state(), Ask::Idle, "a failure of the question put to work is not said of team");
    assert_eq!(at_hand::outcome_of("Codex"), None);
    // The question that is put to team is its own.
    codex_ask::settle(Ok(told(15.0, 5.0)), NOW, "team");
    assert_eq!(used(codex_ask::asked(NOW)), Some(15.0));
    assert_eq!(at_hand::outcome_of("Codex"), Some(at_hand::Outcome::Told));
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn an_answer_of_cursor_agent_that_comes_after_the_account_moved_is_let_go_of_as_well() {
    let store = two_accounts(Product::Cursor, "pending-cursor");
    let _held = accounts::accounts_dir_for_test(&store);
    accounts::use_profile_in(&store, Product::Cursor, "team", NOW).unwrap();
    cursor_ask::settle(Ok(told(61.0, 20.0)), NOW, "work");
    assert_eq!(cursor_ask::asked(NOW), None, "work's answer is not team's");
    assert_eq!(at_hand::outcome_of("Cursor Agent"), None);
    cursor_ask::settle(Ok(told(15.0, 5.0)), NOW, "team");
    assert_eq!(used(cursor_ask::asked(NOW)), Some(15.0));
    assert_eq!(at_hand::outcome_of("Cursor Agent"), Some(at_hand::Outcome::Told));
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn an_answer_of_omp_that_comes_after_the_account_moved_is_let_go_of_and_the_login_in_use_is_asked_at_once() {
    let store = two_accounts(Product::Omp, "pending-omp");
    let _held = accounts::accounts_dir_for_test(&store);
    let omp = usage_ask::Which::Omp;
    let _here = usage_ask::present_in_test(omp);
    // A question of work ended a moment ago, and the Thread's own asking waits for ten minutes after one.
    usage_ask::settle(omp, Err(antigravity_ask::Failure::Silent), NOW, false, "work");
    assert!(!usage_ask::ask_if_due("omp"), "the wait stands while work is in use");
    accounts::use_profile_in(&store, Product::Omp, "team", NOW).unwrap();
    // A question that a press put to work comes back after the move.
    usage_ask::settle(omp, Ok(told(61.0, 20.0)), NOW, true, "work");
    assert_eq!(usage_ask::asked(omp, NOW), None, "work's answer is not team's");
    usage_ask::settle(omp, Err(antigravity_ask::Failure::SignIn), NOW, true, "work");
    assert_eq!(usage_ask::ask_state_for("omp"), Ask::Idle, "no failure of it is said of team");
    // The wait was work's: team has not been asked, and is, at once, and then it is waited for as before.
    assert!(usage_ask::ask_if_due("omp"), "the login now in use is asked");
    assert!(!usage_ask::ask_if_due("omp"), "and not again at once");
    usage_ask::settle(omp, Ok(told(15.0, 5.0)), NOW, false, "team");
    assert_eq!(used(usage_ask::asked(omp, NOW)), Some(15.0));
    let _ = fs::remove_dir_all(&store);
}

#[test]
fn an_agent_that_has_no_accounts_is_asked_as_before_and_its_answer_is_taken() {
    // Antigravity has no account to be put on, so what it said when it was asked is always the person's own login's.
    assert_eq!(login::on(Product::Antigravity), login::On::own());
    antigravity_ask::settle(Ok(told(33.0, 7.0)), NOW, OWN_LOGIN);
    assert_eq!(used(antigravity_ask::asked(NOW)), Some(33.0));
    assert_eq!(at_hand::outcome_of("Antigravity"), Some(at_hand::Outcome::Told));
}

#[test]
fn an_agent_that_the_accounts_do_not_list_is_never_given_a_folder_whatever_the_store_says() {
    let store = folder("not-listed");
    // `cursio account add` takes any agent that has a variable for its folder, and Grok has: nothing of Grok's is started on a folder of that for the sake of a limit.
    accounts::add_in(&store, Product::Grok, "work", NOW).unwrap();
    assert_eq!(login::on_in(&store, Product::Grok, |_| false), login::On::own());
    assert_eq!(login::on_in(&store, Product::Antigravity, |_| false), login::On::own());
    let _ = fs::remove_dir_all(&store);
}

/// A program of the test's own that prints the file `name` of the folder that its variable `var` names, and nothing where there is none.
#[cfg(unix)]
fn prints_the_file(var: &str, name: &str) -> codex_ask::Launch {
    let script = format!("/bin/cat \"${var}/{name}\" 2>/dev/null");
    codex_ask::Launch { program: PathBuf::from("/bin/sh"), args: vec!["-c".to_string(), script] }
}

#[cfg(unix)]
#[test]
fn a_program_that_is_asked_is_given_the_folder_of_the_account_in_use_and_none_of_another() {
    let store = folder("env");
    let work = accounts::add_in(&store, Product::Omp, "work", NOW).unwrap();
    let team = accounts::add_in(&store, Product::Omp, "team", NOW).unwrap();
    let var = accounts::env_var(Product::Omp).expect("omp is given its folder by a variable");
    fs::write(work.dir.join("said"), "WORK-SAID\n").unwrap();
    fs::write(team.dir.join("said"), "TEAM-SAID\n").unwrap();
    let launch = prints_the_file(var, "said");
    let said = |on: &login::On| {
        let (text, _) = antigravity_ask::run_text_on(&launch, Duration::from_secs(20), on.env.as_ref()).expect("the stand-in answers");
        text
    };
    // The account that was added first is in use: the program is given its folder, as a Thread's agent is.
    let on_work = login::on_in(&store, Product::Omp, |_| false);
    assert_eq!(on_work.login, "work");
    assert!(said(&on_work).contains("WORK-SAID"));
    accounts::use_profile_in(&store, Product::Omp, "team", NOW).unwrap();
    let text = said(&login::on_in(&store, Product::Omp, |_| false));
    assert!(text.contains("TEAM-SAID") && !text.contains("WORK-SAID"), "the account in use now, and no other: {text:?}");
    assert!(!said(&login::On::own()).contains("-SAID"), "the person's own login is asked with nothing given");
    let _ = fs::remove_dir_all(&store);
}

#[cfg(unix)]
#[test]
fn codex_is_asked_on_the_folder_of_the_account_in_use() {
    let store = folder("env-codex");
    let work = accounts::add_in(&store, Product::Codex, "work", NOW).unwrap();
    let team = accounts::add_in(&store, Product::Codex, "team", NOW).unwrap();
    let answer = |used: u32| {
        format!(
            r#"{{"id":2,"result":{{"rateLimits":{{"limitId":"codex","primary":{{"usedPercent":{used},"windowDurationMins":300,"resetsAt":{}}},"secondary":{{"usedPercent":5,"windowDurationMins":10080,"resetsAt":{}}},"planType":"plus"}}}}}}"#,
            NOW + 3000,
            NOW + 400_000
        )
    };
    fs::write(work.dir.join("answer"), answer(42) + "\n").unwrap();
    fs::write(team.dir.join("answer"), answer(15) + "\n").unwrap();
    // A program that says what Codex's server says, from a few lines of `sh`: it answers `initialize`, and the question with the file of the folder that it was given.
    let script = r#"while IFS= read -r line; do case "$line" in *'"method":"initialize"'*) echo '{"id":1,"result":{"userAgent":"codex/0.200"}}';; *'"method":"account/rateLimits/read"'*) /bin/cat "$CODEX_HOME/answer"; exit 0;; esac; done"#;
    let launch = codex_ask::Launch { program: PathBuf::from("/bin/sh"), args: vec!["-c".to_string(), script.to_string()] };
    let asked = |on: &login::On| used(codex_ask::run_on(&launch, Duration::from_secs(20), NOW, on.env.as_ref()).ok());
    assert_eq!(asked(&login::on_in(&store, Product::Codex, |_| false)), Some(42.0), "work is in use");
    accounts::use_profile_in(&store, Product::Codex, "team", NOW).unwrap();
    assert_eq!(asked(&login::on_in(&store, Product::Codex, |_| false)), Some(15.0), "and then team");
    let _ = fs::remove_dir_all(&store);
}
