use super::target::{Target, remaining, outstanding};
use crate::assistant_grants::{
    book::{Book, Bounds, Offering},
    record::{By, State},
    file::{Doc, Loaded},
    packet::{Basics, Content, Preview},
    scope::Class,
};
use crate::assistant_tasks::{file::Found, id::OperationId, record::{Access, Executor}};
use crate::assistants::id::{AssistantId, BindingId, ProjectId};

fn offer(book: &mut Book, owner: &AssistantId, project: &ProjectId, folder: &std::path::Path, now: u64) -> OperationId {
    let executor = Executor { agent: "codex".into(), model: None };
    let basics = Basics {
        recipient: owner, recipient_name: "Reviewer", executor: &executor, agent_name: "Codex",
        host: "", account: "work", project, folder, access: Access::Read, held: "Read only", isolation: "No changes",
    };
    let operation = OperationId::fresh(|_| false).unwrap();
    let content = Content { title: "Review", statement: "Check the parser", passages: &[], files: &[] };
    let preview = Preview::build(&basics, &content).unwrap();
    let offering = Offering {
        operation: operation.clone(), owner: owner.clone(), project: project.clone(), host: String::new(),
        account: "work".into(), executor, access: Access::Read, class: Class::Asked,
        task: operation.to_string(), standing: "standing".into(), preview,
    };
    book.offer(offering, &[], now).unwrap();
    operation
}

#[test]
fn confirmation_tracks_only_unused_approvals_of_the_selected_rule() {
    let mut book = Book::from_loaded(Loaded { doc: Doc::empty(), found: Found::Nothing });
    let owner = AssistantId::fresh(|_| false).unwrap();
    let folder = crate::os_fs::canonical(&crate::testkit::scratch::fresh("approval-scope")).unwrap();
    let project = ProjectId::of("", &folder);
    let ask = |book: &mut Book| offer(book, &owner, &project, &folder, 200);
    let first = ask(&mut book);
    let seen = book.live_of(&first).unwrap().preview.clone();
    let source = book.approve(&first, &seen, By::Person, "standing", 201).unwrap().id;
    let id = book.make_rule(&source, Bounds { uses: 2, seconds: 900 }, BindingId::fresh(|_| false).unwrap(), 202).unwrap();
    let stale = Target::Standing(book.rule(&id).unwrap().clone());
    let pending = ask(&mut book);
    let running = ask(&mut book);
    book.use_rule(&id, &pending, 203).unwrap();
    book.use_rule(&id, &running, 204).unwrap();
    book.begin(&running, "attempt", "run", 205).unwrap();
    assert!(stale.revoke(&mut book, 0, 206).is_err());
    let rule = book.rule(&id).unwrap().clone();
    assert_eq!(remaining(&book, &rule, 206), Some(0));
    assert_eq!(outstanding(&book, &rule, 206), 1);
    let mut overdue = book.clone();
    overdue.sweep(rule.until);
    assert_eq!(remaining(&overdue, &rule, rule.until), None);
    assert!(Target::Standing(rule.clone()).revoke(&mut overdue, 0, rule.until).is_err());
    // A replacement with the same scope has independent approvals and quota.
    let replacement = book.make_rule(&source, Bounds { uses: 3, seconds: 600 }, rule.binding.clone(), 206).unwrap();
    let separate = offer(&mut book, &owner, &project, &folder, 206);
    book.use_rule(&replacement, &separate, 206).unwrap();
    let other = book.rule(&replacement).unwrap().clone();
    assert_eq!(outstanding(&book, &rule, 206), 1);
    let target = Target::Standing(rule);
    assert!(target.revoke(&mut book, 1, 206).is_err());
    target.revoke(&mut book, 0, 207).unwrap();
    assert!(target.revoke(&mut book, 0, 208).is_err());
    assert_eq!(book.rule(&replacement), Some(&other));
    assert_eq!(book.live_of(&separate).unwrap().state, State::Given);
    assert!(book.live_of(&pending).is_none());
    assert!(matches!(book.live_of(&running).unwrap().state, State::Starting { .. }));
    assert_eq!(book.live_of(&first).unwrap().state, State::Given);
}

#[test]
fn retry_after_reopening_the_ledger_leaves_other_approvals_intact() {
    use crate::assistant_grants::ledger::Grants;

    let folder = crate::os_fs::canonical(&crate::testkit::scratch::fresh("approval-retry")).unwrap();
    let project = ProjectId::of("", &folder);
    let owner = AssistantId::fresh(|_| false).unwrap();
    let other = AssistantId::fresh(|id| id == &owner).unwrap();
    let path = folder.join("permissions.json");
    let reopen = || Grants::at(path.clone()).with_clock(|| 507);
    let approve = |who| {
        reopen().change(|book, now| {
            let op = offer(book, who, &project, &folder, now);
            let digest = book.live_of(&op).unwrap().preview.clone();
            book.approve(&op, &digest, By::Person, "standing", now)?;
            Ok(op)
        }).unwrap()
    };
    let intended = approve(&owner);
    let before = reopen().read();
    let saved = before.live_of(&intended).unwrap();
    let target = Target::Once(saved.clone());
    let parallel = approve(&other);
    let same_owner = approve(&owner);
    assert!(reopen().change(|book, now| target.revoke(book, before.revision(), now)).is_err());
    let latest = reopen().read();
    assert_eq!(latest.live_of(&intended), Some(saved));
    assert!(target.revoke(&mut latest.clone(), latest.revision(), saved.until).is_err());
    reopen().change(|book, now| target.revoke(book, latest.revision(), now)).unwrap();
    let restored = reopen().read();
    assert!(restored.live_of(&intended).is_none());
    for operation in [&parallel, &same_owner] {
        assert_eq!(restored.live_of(operation), latest.live_of(operation));
    }
}
