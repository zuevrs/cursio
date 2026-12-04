//! What giving pi's card the variable that names the folder of an account (`config_env_var`, which `accounts::env_var` reads) moves, and what it leaves as it was.
//!
//! The Accounts page offers `Sign out` and `Sign in again` for an account of an agent whose card has that variable, and pi's had none, so it had neither. The variable is pi's own (`docs/environment-variables.md`
//! of pi 1.5.2: "Override the config directory; default is `~/.pi/agent`"), the one omp, its fork, has. Giving it moves two things, each pinned here as it is now: the store takes `pi` as an agent
//! (`cursio account add pi work` makes `<store>/pi/work`, where it said that pi does not support account profiles), and a Thread of pi looks at the store (`acp::cli::account_product`). It leaves
//! three things as they were, each pinned too, so that changing one of them is a decision and not a side effect: the fence still reads the card's plural list, the list of every agent that the
//! store keeps (`accounts::PRODUCTS`, which the Accounts page, the chips of the Sessions list and the report read) is still five and has no pi, and the sessions of pi are still read in
//! the folder pi keeps them in whichever account is in use. Everything here is on scratch folders and no agent is run.

use super::{omp, pi, VendorId};
use crate::accounts;
use crate::os_shell::{Posix, Typed};
use crate::sessions::{Homes, Product};
use crate::testkit::scratch::Scratch;

const NOW: i64 = 1_760_000_000;
const VARIABLE: &str = "PI_CODING_AGENT_DIR";

#[test]
fn the_variable_of_pis_account_is_the_one_its_card_lists_for_the_fence_and_the_one_omp_has() {
    let card = &pi::SPEC;
    assert_eq!(card.config_env_var, Some(VARIABLE));
    assert_eq!(accounts::env_var(Product::Pi), Some(VARIABLE));
    assert_eq!(accounts::env_var(Product::Pi), accounts::env_var(Product::Omp), "pi and omp, its fork, are told their folder by one name");
    // The list that the fence reads (`fence::own_places`) is as it was: the plural list, and nothing of the new variable is added to it or read from it.
    assert_eq!(card.config_env_vars, [VARIABLE], "the fence follows what the environment says of pi's folder, as before");
    assert_eq!(card.config_env_var, card.config_env_vars.first().copied(), "the variable of the account is the first name the card reads for its folder");
    assert_eq!((omp::SPEC.config_env_var, omp::SPEC.config_env_vars), (Some(VARIABLE), &["OMP_CODING_AGENT_DIR", VARIABLE][..]), "omp's own are as they were");
}

#[test]
fn pi_signs_out_on_its_own_screen_and_signs_in_by_its_program_typed_and_not_run_as_omp_does() {
    use crate::vendors::own_screen::SignOut;
    let card = &pi::SPEC;
    assert_eq!(card.own_screen.sign_out, SignOut::Screen("/logout"), "what is typed on its screen (pi's `docs/slash-commands.md`: `/logout` removes provider authentication)");
    // What `Sign out` types in a new tab, in the words of a POSIX shell: the program behind the variable that names the account's folder, and the person types `/logout` there.
    assert_eq!(Posix.with_variable(VARIABLE, "/profiles/work", card.tui_binary), Some("env PI_CODING_AGENT_DIR=/profiles/work pi".to_string()));
    // And `Sign in again` types the program alone, as omp's: pi has no line that signs in, so the line is typed and not run.
    let agent = crate::welcome::Agent::from(VendorId::Pi);
    assert_eq!(crate::firstrun::sign_in_line(agent), agent.word(), "the line is the program: typed, and `/login` is typed on its screen");
}

#[test]
fn an_account_made_for_pi_has_a_folder_of_its_own_beside_omps_and_the_two_are_in_use_apart() {
    let scene = Scratch::new("pi-account-folders");
    let base = scene.create().join("accounts");
    let work = accounts::add_in(&base, Product::Pi, "work", NOW).unwrap();
    assert_eq!(work.dir, base.join("pi").join("work"), "the folder is the agent's name and then the account's");
    assert_eq!(work.env_var, VARIABLE);
    assert!(work.active, "the first account that is added is the one in use, as for each agent that the store takes");
    let omp_work = accounts::add_in(&base, Product::Omp, "work", NOW).unwrap();
    assert_eq!(omp_work.dir, base.join("omp").join("work"), "the same name for omp is another folder, though both are named by the same variable");
    accounts::add_in(&base, Product::Pi, "second", NOW).unwrap();
    accounts::use_profile_in(&base, Product::Pi, "second", NOW).unwrap();
    assert_eq!(accounts::active_env_in(&base, Product::Pi, NOW), Some((VARIABLE, base.join("pi").join("second"))));
    assert_eq!(accounts::active_env_in(&base, Product::Omp, NOW), Some((VARIABLE, base.join("omp").join("work"))), "the account in use of one is not the other's");
    let names = |product| accounts::list_in(&base, Some(product), NOW).into_iter().map(|info| info.profile).collect::<Vec<_>>();
    assert_eq!((names(Product::Pi), names(Product::Omp)), (vec!["second".to_string(), "work".to_string()], vec!["work".to_string()]));
}

#[test]
fn nothing_moves_for_a_person_who_made_no_account_for_pi() {
    let scene = Scratch::new("pi-account-none");
    let base = scene.create().join("accounts");
    let folder = scene.create().join("project");
    assert_eq!(accounts::active_env_in(&base, Product::Pi, NOW), None, "no account, no variable set for pi's start");
    assert_eq!(accounts::active_env_for_in(&base, Product::Pi, Some(folder.as_path()), NOW), None, "nor for a project");
    assert!(accounts::list_in(&base, Some(Product::Pi), NOW).is_empty());
    assert!(accounts::standing::standings_in(&base, Product::Pi, NOW, 0).is_empty(), "so the page would have no row of pi to put a button on");
}

#[test]
fn the_store_still_lists_five_agents_and_neither_the_list_of_all_nor_the_report_takes_pi_in() {
    assert_eq!(
        accounts::PRODUCTS,
        [Product::Claude, Product::Codex, Product::Cursor, Product::OpenCode, Product::Omp],
        "the store lists five agents (b2978): the Accounts page, the chips of the Sessions list and the report read this list, and not the cards that have a variable"
    );
    let scene = Scratch::new("pi-account-lists");
    let base = scene.create().join("accounts");
    accounts::add_in(&base, Product::Pi, "work", NOW).unwrap();
    accounts::add_in(&base, Product::Omp, "work", NOW).unwrap();
    let all: Vec<String> = accounts::list_in(&base, None, NOW).into_iter().map(|info| info.product).collect();
    assert_eq!(all, ["omp"], "a pi account that `add` made is not among the accounts of every agent: only asked for by name is it listed");
    assert_eq!(accounts::list_in(&base, Some(Product::Pi), NOW).len(), 1);
    let summary = crate::report::accounts_summary_in(&base, NOW);
    assert!(summary.starts_with("accounts total=1 ") && !summary.contains("[pi:") && !summary.contains(" pi:"), "{summary}");
}

#[test]
fn the_sessions_of_pi_are_still_read_in_the_folder_pi_keeps_them_in_whichever_account_is_in_use() {
    let scene = Scratch::new("pi-account-homes");
    let root = scene.create().to_path_buf();
    let (home, base) = (root.join("home"), root.join("accounts"));
    let pi_work = accounts::add_in(&base, Product::Pi, "work", NOW).unwrap();
    let omp_work = accounts::add_in(&base, Product::Omp, "work", NOW).unwrap();
    // Each account's folder holds a session, so that the one in use is not passed by as an account that is only made (`sessions::profile_dir_has_sessions`).
    for dir in [&pi_work.dir, &omp_work.dir] {
        std::fs::create_dir_all(dir.join("sessions")).unwrap();
        std::fs::write(dir.join("sessions").join("one.jsonl"), "{}\n").unwrap();
        std::fs::write(dir.join("notes.txt"), "a note\n").unwrap();
    }
    let homes = Homes::here_in(&home, &base, |_| None, NOW);
    assert_eq!(homes.omp, omp_work.dir, "omp's sessions follow the account in use");
    assert_eq!(homes.pi, pi::SPEC.default_home_in(&home), "pi's are read where pi keeps them, and not in the folder of its account: a Thread that runs on a second pi account is not found there");
    // And a folder that the environment names is still what moves it, for the account or not.
    let named = root.join("named");
    let homes = Homes::here_in(&home, &base, |name| (name == VARIABLE).then(|| named.clone()), NOW);
    assert_eq!((homes.pi.as_path(), homes.omp.as_path()), (named.as_path(), named.as_path()), "one variable names both folders where it is set");
}
