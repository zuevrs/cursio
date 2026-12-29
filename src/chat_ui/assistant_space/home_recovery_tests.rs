use super::{Chat, Go, Stand, Task, active_work, thread_status::{ThreadState, thread_status}, starter::Recovery};
use crate::chat::{ChatLog, Event, Item};

#[test]
fn refresh_is_bounded_and_only_the_adapter_can_reopen_dispatch() {
    let mut log = ChatLog::default();
    let hello = |ready| Event::Hello { who: "test".into(), cwd: "/".into(), session: Some("restored".into()), ready };
    log.apply(hello(false));
    let mut recovery = Recovery::default();
    recovery.reconcile(&log, false, || panic!("ordinary startup"));
    log.apply(Event::Resumed { loaded: true, told: 0 });
    let mut refreshes = 0;
    for _ in 0..2 {
        recovery.reconcile(&log, false, || { refreshes += 1; true });
    }
    assert_eq!(refreshes, 1);
    log.put(Item::User { text: "question".into(), queued: false, files: vec![] });
    log.put(Item::Said("reply".into()));
    for _ in 0..2 {
        recovery.reconcile(&log, false, || { refreshes += 1; true });
    }
    assert_eq!(refreshes, 2);
    assert_eq!(thread_status(Some(&log), false), ThreadState::Starting);
    log.apply(hello(true));
    recovery.reconcile(&log, false, || panic!("already ready"));
    assert_eq!(thread_status(Some(&log), false), ThreadState::Current);
    assert_eq!(thread_status(Some(&log), true), ThreadState::Offline);
    log.apply(Event::Asleep { on: true });
    recovery.reconcile(&log, false, || panic!("sleeping"));
    assert_eq!(thread_status(Some(&log), false), ThreadState::Offline);
}

#[test]
fn imported_replies_do_not_trigger_live_answer_recovery() {
    let mut log = ChatLog::default();
    log.session = Some("session".into());
    log.put(Item::User { text: "old".into(), queued: false, files: vec![] });
    log.put(Item::Said("old".into()));
    log.history = log.items.len();
    Recovery::default().reconcile(&log, false, || panic!("history cannot establish readiness"));
}

#[test]
fn attention_counts_destinations_once_and_only_jumps_to_a_live_sibling() {
    let mut task = Task {
        key: "a".into(), title: String::new(), stand: Stand::NeedsYou(crate::assistant_space::Need::Answer),
        executor: String::new(), caller: Some("source".into()), at: 1, go: Go::Task("a".into()),
    };
    let page = active_work::Snapshot::default();
    assert_eq!(page.rows([&task, &task].into_iter()), [(&task, active_work::Attention::Owner)]);
    let mut chat = Chat {
        binding: "source".into(), title: String::new(), agent: String::new(), project: String::new(),
        at: None, here: false, retired: false,
    };
    let jump = |chat: &Chat| active_work::sibling(&task, std::slice::from_ref(chat));
    assert_eq!(jump(&chat), Some(Go::Conversation(chat.binding.clone())));
    chat.here = true;
    assert_eq!(jump(&chat), None);
    chat.here = false;
    chat.retired = true;
    assert_eq!(jump(&chat), None);
    task.go = Go::Task("another".into());
    assert!(page.rows([&task].into_iter()).is_empty());
}
