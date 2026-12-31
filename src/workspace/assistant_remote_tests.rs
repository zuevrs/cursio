//! Only a stand-in workspace and chips. Capture the shell request without
//! connecting to a computer, starting an agent or creating a local binding.
use super::*;
use crate::assistants::record::Allowed;
use crate::config::MachineConfig;
use crate::dispatch::facts::{Facts as RemoteFacts, Folder as RemoteFolder, Seen as RemoteSeen};
use crate::far::Told;
use crate::machines::{Chip, Status};
use crate::testkit::assistants::personal;
use crate::workspace::assistants_tests::{changed, scene, with};
use crate::workspace::popover_kit::click;
use gpui_kit::TestAppContext;

const ROOT: &str = "/srv/remote project";

fn bot(store: &Store, name: &str, paths: &[&str]) -> AssistantId {
    let mut draft = personal(name);
    draft.host = "Lab".into();
    draft.talks.model = Some("provider/large".into());
    draft.allowed = paths.iter().map(|root| Allowed {
        project: ProjectId::of("Lab", Path::new(root)), root: (*root).into(), folder: None, since: 0,
    }).collect();
    store.create(draft).unwrap()
}

fn configure(ws: &mut Workspace) {
    ws.config.machines = vec![MachineConfig {
        name: "Lab".into(), host: "dev@lab".into(), command: None, ssh_args: Vec::new(), watch: false,
    }];
}

fn chip(ws: &mut Workspace, status: Status, host: Option<&str>, cx: &mut Context<Workspace>) {
    ws.machines.update(cx, |machines, cx| {
        machines.chips.retain(|chip| chip.name.as_ref() != "Lab");
        machines.chips.push(Chip { name: "Lab".into(), host: host.map(|text| text.to_string().into()), status, attention: 0 });
        cx.notify();
    });
}

type Start = (String, String, Option<PathBuf>, String, Option<RemotePlan>);

fn watch(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Rc<RefCell<Vec<Start>>> {
    let events = Rc::<RefCell<Vec<Start>>>::default();
    let seen = events.clone();
    cx.update(|cx| {
        cx.subscribe(ws, move |source, event: &WorkspaceEvent, cx| {
            if let WorkspaceEvent::StartOnComputer { computer, id, folder, words } = event {
                let plan = source.update(cx, |ws, _| ws.take_remote_bot_start(computer, id, folder.as_deref(), words));
                seen.borrow_mut().push((computer.clone(), id.clone(), folder.clone(), words.clone(), plan));
            }
        }).detach();
    });
    events
}

#[gpui_kit::test]
fn remote_click_home_and_palette_dispatch_only_the_selected_bot(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "remote-click", &[(71841, "local")]);
    let (_guard, handle, ws, _clock) = opened;
    let id = bot(&store, "Otter", &[ROOT]);
    let events = watch(cx, &ws);
    let plan = with(cx, handle, &ws, |ws, _, cx| {
        configure(ws);
        chip(ws, Status::Ready, Some("dev@lab"), cx);
        ws.remote_plan(&id, cx).unwrap()
    });
    changed(cx, &ws);
    click(cx, handle, "side-assistant-", "side-assistant-otter");
    assert_eq!(events.borrow().len(), 1);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.rail_home(&id, window.mouse_position(), window, cx);
        ws.talk_to_assistant(id.as_str(), window, cx);
        assert!(ws.assistants.pending.is_empty());
        assert_eq!(ws.tabs.len(), 1);
    });
    assert_eq!(plan.model.as_deref(), Some("provider/large"));
    let expected = ("Lab".into(), "claude-code".into(), Some(PathBuf::from(ROOT)), String::new(), Some(plan));
    assert_eq!(*events.borrow(), vec![expected; 3]);
    assert!(store.read().get(&id).unwrap().bindings.is_empty());
}

#[gpui_kit::test]
fn only_the_ready_matching_remote_chip_can_start_and_a_retry_reads_it_again(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "remote-down", &[(71842, "local")]);
    let (_guard, handle, ws, _clock) = opened;
    let id = bot(&store, "Otter", &[ROOT]);
    let events = watch(cx, &ws);
    with(cx, handle, &ws, |ws, _, cx| {
        configure(ws);
        assert_eq!(ws.open_remote_bot(&id, cx), Err(RemoteFault::Offline));
        for status in [Status::Failed, Status::Connecting, Status::Reconnecting(2), Status::Stuck("login")] {
            chip(ws, status, Some("dev@lab"), cx);
            assert_eq!(ws.open_remote_bot(&id, cx), Err(RemoteFault::Offline));
        }
        chip(ws, Status::Ready, Some("dev@lab"), cx);
        ws.machines.update(cx, |machines, cx| machines.set_quiet("Lab", true, cx));
        assert_eq!(ws.open_remote_bot(&id, cx), Err(RemoteFault::Offline));
        ws.machines.update(cx, |machines, cx| machines.set_quiet("Lab", false, cx));
        for host in [None, Some("old@lab")] {
            chip(ws, Status::Ready, host, cx);
            assert_eq!(ws.open_remote_bot(&id, cx), Err(RemoteFault::Offline));
        }
    });
    assert!(events.borrow().is_empty());
    with(cx, handle, &ws, |ws, _, cx| {
        chip(ws, Status::Ready, Some("dev@lab"), cx);
        ws.open_remote_bot(&id, cx).unwrap();
    });
    assert_eq!(events.borrow().len(), 1);
}

#[gpui_kit::test]
fn bad_grants_pause_and_local_owners_never_dispatch(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "remote-grants", &[(71843, "local")]);
    let (_guard, handle, ws, _clock) = opened;
    let id = bot(&store, "Otter", &[ROOT]);
    let local = store.create(personal("Mira")).unwrap();
    let events = watch(cx, &ws);
    with(cx, handle, &ws, |ws, _, cx| {
        chip(ws, Status::Ready, Some("dev@lab"), cx);
        ws.config.machines.clear();
        assert_eq!(ws.open_remote_bot(&id, cx), Err(RemoteFault::UnconfiguredMachine));
        configure(ws);
        for bad in [bot(&store, "None", &[]), bot(&store, "Invalid", &["/srv/../private"]), bot(&store, "Many", &[ROOT, "/other"])] {
            assert_eq!(ws.open_remote_bot(&bad, cx), Err(RemoteFault::NoRemoteFolder));
        }
        assert!(ws.remote_summary(store.read().get(&local).unwrap(), cx).is_none());
        assert_eq!(ws.open_remote_bot(&local, cx), Err(RemoteFault::LocalOnlyBot));
        assert!(matches!(ws.assistant_act(local.as_str(), cx), Act::Allow(_)));
        crate::assistant_availability::save(&crate::assistant_availability::folder(), id.as_str(), true).unwrap();
        assert_eq!(ws.open_remote_bot(&id, cx), Err(RemoteFault::Paused));
        assert!(ws.assistants.remote_starts.is_empty());
    });
    assert!(events.borrow().is_empty());
}

#[gpui_kit::test]
fn a_concurrent_disconnect_or_a_missing_remote_agent_cancels_the_start(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "remote-recheck", &[(71844, "local")]);
    let (_guard, handle, ws, _clock) = opened;
    let id = bot(&store, "Otter", &[ROOT]);
    with(cx, handle, &ws, |ws, window, cx| {
        configure(ws);
        chip(ws, Status::Ready, Some("dev@lab"), cx);
        let plan = ws.remote_plan(&id, cx).unwrap();
        ws.machine = Some("Lab".into());
        let programs = Told { found: Some(vec![]), ..Default::default() };
        // The Computer now confirms the root separately and a missing executable has its own recovery.
        assert_eq!(ws.finish_remote_bot(plan.clone(), &[Ok(programs), Ok(Told::default()), Ok(folder(ROOT, RemoteSeen::NotRepo))], window, cx),
            Err(RemoteFault::MissingProgram));
        for (root, seen, fault) in [(ROOT, RemoteSeen::Missing, RemoteFault::MissingFolder),
            ("/other", RemoteSeen::NotRepo, RemoteFault::ChangedGrant)]
        {
            assert_eq!(ws.finish_remote_bot(plan.clone(), &[Ok(Told::default()), Ok(Told::default()), Ok(folder(root, seen))],
                window, cx), Err(fault));
        }
        chip(ws, Status::Reconnecting(1), Some("dev@lab"), cx);
        assert_eq!(ws.finish_remote_bot(plan, &[], window, cx), Err(RemoteFault::Offline));
        assert_eq!(ws.tabs.len(), 1);
    });
}

fn folder(path: &str, seen: RemoteSeen) -> Told {
    let folders = vec![RemoteFolder { path: path.into(), seen }];
    Told { fit: Some(RemoteFacts { folders, ..Default::default() }), ..Default::default() }
}

#[gpui_kit::test]
fn retry_resolves_the_current_bot_after_reconnect_and_refuses_duplicate_computers(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "remote-retry", &[(71845, "local")]);
    let (_guard, handle, ws, _clock) = opened;
    let id = bot(&store, "Otter", &[ROOT]);
    let events = watch(cx, &ws);
    with(cx, handle, &ws, |ws, _, cx| {
        configure(ws);
        chip(ws, Status::Failed, Some("dev@lab"), cx);
        assert_eq!(ws.remote_plan(&id, cx), Err(RemoteFault::Offline));
        assert!(ws.assistants.remote_starts.is_empty());
    });
    store.rename(&id, "Wren", 1).unwrap();
    with(cx, handle, &ws, |ws, window, cx| {
        chip(ws, Status::Ready, Some("dev@lab"), cx);
        let machine = ws.config.machines[0].clone();
        ws.config.machines.push(machine);
        assert_eq!(ws.remote_plan(&id, cx), Err(RemoteFault::DuplicateMachine));
        ws.config.machines.pop();
        assert!(events.borrow().is_empty());
        ws.retry_remote_bot(&id, window, cx);
    });
    let requests = events.borrow();
    assert_eq!(requests.len(), 1);
    let plan = requests[0].4.as_ref().unwrap();
    assert_eq!(plan.revision, store.read().get(&id).unwrap().revision);
    assert_eq!(plan.assistant_id, id);
}

#[gpui_kit::test]
fn a_recovered_chip_does_not_revive_a_request_or_accept_an_old_revision(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "remote-cancel", &[(71846, "local")]);
    let (_guard, handle, ws, _clock) = opened;
    let id = bot(&store, "Otter", &[ROOT]);
    let (plan, (cancelled, _watch)) = with(cx, handle, &ws, |ws, _, cx| {
        configure(ws);
        chip(ws, Status::Ready, Some("dev@lab"), cx);
        ws.machine = Some("Lab".into());
        let plan = ws.remote_plan(&id, cx).unwrap();
        (plan.clone(), ws.watch_remote_start(plan, cx))
    });
    with(cx, handle, &ws, |ws, _, cx| chip(ws, Status::Reconnecting(1), Some("dev@lab"), cx));
    with(cx, handle, &ws, |ws, _, cx| chip(ws, Status::Ready, Some("dev@lab"), cx));
    assert_eq!(cancelled.get(), Some(RemoteFault::Offline));
    with(cx, handle, &ws, |ws, window, cx| {
        ws.config.machines[0].ssh_args = vec!["-p".into(), "2222".into()];
        assert_eq!(ws.finish_remote_bot(plan.clone(), &[], window, cx), Err(RemoteFault::ChangedGrant));
        configure(ws);
        store.rename(&id, "Wren", plan.revision).unwrap();
        assert_eq!(ws.finish_remote_bot(plan, &[], window, cx), Err(RemoteFault::ChangedGrant));
        assert!(ws.assistants.remote_starts.is_empty());
        assert_eq!(ws.tabs.len(), 1);
    });
}

#[gpui_kit::test]
fn remote_files_require_the_launched_pane_live_grant_and_matching_file_connection(cx: &mut TestAppContext) {
    let (opened, store) = scene(cx, "remote-files", &[(71847, "remote")]);
    let (_guard, handle, ws, _clock) = opened;
    let id = bot(&store, "Otter", &[ROOT]);
    with(cx, handle, &ws, |ws, window, cx| {
        configure(ws);
        chip(ws, Status::Ready, Some("dev@lab"), cx);
        ws.machine = Some("Lab".into());
        let plan = ws.remote_plan(&id, cx).unwrap();
        assert_eq!(ws.remote_files_ready(71847, &plan, cx), Err(RemoteFault::ChangedGrant));
        ws.track_remote_files(71847, plan.clone(), window, cx);
        ws.far = None;
        assert_eq!(ws.remote_files_ready(71847, &plan, cx), Err(RemoteFault::Offline));
        ws.assistant_files(71847, window, cx);
        assert!(ws.files.card.assistant.is_some());
        ws.far = Some(crate::far::Far::over("dev@lab".into(), Duration::ZERO,
            Arc::new(|| Err(std::io::Error::other("stand-in")))));
        assert_eq!(ws.remote_files_ready(71847, &plan, cx), Ok(()));
        chip(ws, Status::Failed, Some("dev@lab"), cx);
        assert_eq!(ws.remote_files_ready(71847, &plan, cx), Err(RemoteFault::Offline));
        chip(ws, Status::Ready, Some("dev@lab"), cx);
        store.rename(&id, "Wren", plan.revision).unwrap();
        assert_eq!(ws.remote_files_ready(71847, &plan, cx), Err(RemoteFault::ChangedGrant));
        ws.assistant_files(71847, window, cx);
        assert!(ws.files.card.assistant.is_some());
        assert_eq!(ws.tabs.len(), 1);
    });
}
