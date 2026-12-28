use super::*;
use crate::assistant_notifications::{self as watches, Kind};
use crate::testkit::assistants::{place, store_at};

#[test]
fn profiles_keep_independent_seats_and_watches_after_copying() {
    let path = place("independent-profiles");
    let store = store_at(&path);
    let mut fields = Fields::empty(Reach::Personal, None);
    fields.name = "Reed".into();
    fields.role = "Review changes".into();
    fields.conversation_rules = "Keep replies brief".into();
    fields.agent = "claude".into();
    fields.model = "chat/a".into();
    fields.works_agent = "codex".into();
    fields.works_model = "worker/b".into();
    let owner = logic::save(&store, &Which::New, &fields, "").unwrap();
    let mut draft = notices::Draft::load(owner.as_str());
    *draft.current.setting(Some(Kind::Completed)) = false;
    watches::set_enabled(owner.as_str(), Kind::Failed, false).unwrap();
    draft.save(owner.as_str()).unwrap();
    let snapshot = store_at(&path).read();
    let one = snapshot.get(&owner).unwrap();
    assert_eq!(Fields::of(one), fields);
    let mut copy = derive::like(one, None);
    assert!(copy.conversation_rules.is_empty());
    assert_eq!(copy.works_model, fields.works_model);
    copy.name = "Lake".into();
    copy.role = "Check tests".into();
    copy.model = "chat/c".into();
    let second = logic::save(&store, &Which::New, &copy, "").unwrap();
    assert_eq!(Fields::of(store_at(&path).read().get(&owner).unwrap()), fields);
    for kind in [Kind::Completed, Kind::Failed] {
        assert!(!watches::enabled(owner.as_str(), kind));
        assert!(watches::enabled(second.as_str(), kind));
    }
    watches::set_muted(second.as_str(), true).unwrap();
    assert!(!watches::muted(owner.as_str()));
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn a_folder_change_and_a_second_open_keep_the_current_draft(cx: &mut gpui_kit::TestAppContext) {
    use crate::workspace::assistants_tests::{found_agents, project_folder, scene, with};
    use crate::workspace::profile_tab::NoProgramsOnPath;
    let _guard = NoProgramsOnPath::new();
    let ((_window, handle, ws, _clock), _) = scene(cx, "profile-switch", &[(8941, "one")]);
    found_agents(cx, &ws, &["claude", "codex"]);
    with(cx, handle, &ws, |ws, window, cx| {
        ws.open_assistant_sheet(None, window, cx);
        let sheet = ws.assistants.sheet.as_mut().unwrap();
        let editor = sheet.name.entity_id();
        sheet.choose_agent("claude");
        sheet.set_model(Stop::Model, "chat/a");
        sheet.set_executor(true);
        sheet.choose_works("codex");
        sheet.set_model(Stop::WorksModel, "worker/b");
        sheet.take_folder(project_folder("switch-one"));
        sheet.take_folder(project_folder("switch-two"));
        ws.open_assistant_sheet(None, window, cx);
        let sheet = ws.assistants.sheet.as_ref().unwrap();
        assert_eq!(editor, sheet.name.entity_id());
        assert_eq!(sheet.model_part(Stop::Model), Some(("claude", "chat/a")));
        assert_eq!(sheet.model_part(Stop::WorksModel), Some(("codex", "worker/b")));
    });
}
