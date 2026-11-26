//! The card of a dsh worker's session says what an open here costs the superagent that may still run it (b3972): the clause stands last in the card, on a row of dsh in a
//! linked worktree of the project and on no other. No window is drawn: the rule is `is_worker_row` and `with_worker_clause`, which are given what the row knows.

use super::*;
use crate::sessions::Product;

const ID: &str = "d0000001-aaaa-4bbb-8ccc-000000000001";

/// A row of what an agent said it had, as dsh's workers' rows are (`card::dsh_worker_rows`).
fn said(agent: &str) -> Seen {
    Seen::Said(asked::Said { agent: agent.to_string(), id: ID.to_string(), cwd: "/work/api-wt".to_string(), title: Some("Fix the loader".to_string()), at: Some(1_000) })
}

/// A row that a file tells of.
fn filed(product: Product) -> Seen {
    Seen::File(sessions::Past {
        product,
        id: "s1".to_string(),
        title: "Fix the loader".to_string(),
        cwd: PathBuf::from("/work/api-wt"),
        at: SystemTime::now(),
        file: None,
        named: false,
        archived: false,
    })
}

#[test]
fn a_session_of_dsh_in_a_linked_worktree_is_a_workers() {
    assert!(is_worker_row(&said("dsh"), true), "the row that `dsh_worker_rows` makes: dsh, in a worktree of the project");
    assert!(is_worker_row(&filed(Product::Dsh), true), "a session that a file tells of is the same where dsh keeps one");
}

#[test]
fn a_session_of_dsh_in_the_project_itself_is_not_a_workers_and_the_list_of_every_folder_has_none() {
    assert!(!is_worker_row(&said("dsh"), false), "a superagent starts a worker in a worktree of its own: a session in the project's folder is a person's");
    assert!(!is_worker_row(&filed(Product::Dsh), false));
}

#[test]
fn a_session_of_any_other_agent_is_never_a_workers_whatever_folder_it_was_in() {
    for agent in ["Claude Code", "Cursor Agent", "OpenCode", "Codex", "omp", "Aider"] {
        assert!(!is_worker_row(&said(agent), true), "{agent}");
    }
    for product in [Product::Claude, Product::Codex, Product::Omp] {
        assert!(!is_worker_row(&filed(product), true), "{}", product.key());
    }
}

#[test]
fn the_clause_is_one_sentence_after_what_the_card_says_and_alone_when_it_says_nothing() {
    let clause = format!("{}.", tr!(WORKER_OPEN));
    assert_eq!(with_worker_clause("Recap of the work.", true), format!("Recap of the work. {clause}"), "last, as the clause of a cold resume is");
    assert_eq!(with_worker_clause("", true), clause);
    assert!(clause.ends_with('.') && !clause.trim_start_matches(char::is_whitespace).is_empty());
}

#[test]
fn a_card_that_is_no_workers_is_as_it_was() {
    for hint in ["", "Recap of the work."] {
        assert_eq!(with_worker_clause(hint, false), hint);
    }
}

#[test]
fn the_clause_of_a_worker_goes_after_the_clause_of_a_cold_resume_and_neither_is_lost() {
    let (label, hint) = tip_of_row(false, "Fix".into(), "Recap.", true);
    let both = with_worker_clause(&hint, true);
    assert_eq!(label, "Fix");
    assert!(both.starts_with(&hint) && both.ends_with(&format!("{}.", tr!(WORKER_OPEN))) && both.len() > hint.len(), "{both}");
}
