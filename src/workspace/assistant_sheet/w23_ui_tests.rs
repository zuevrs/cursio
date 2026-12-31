use super::*;
use crate::assistants::{channels::{ChannelConfig, ChannelKind, ReplyPolicy, WhoCanAsk},
    inbox::{InboundMessage, Status}};
use crate::testkit::assistants::{empty, personal, of_project};
use crate::workspace::assistant_notes::{inbox_channel, inbox_preview};

fn channel() -> ChannelConfig {
    ChannelConfig { id: "inbound".into(), kind: ChannelKind::Telegram, label: "Office".into(), enabled: true,
        token_env_var: None, endpoint_url: None, who_can_ask: WhoCanAsk::default() }
}

#[test]
fn channel_form_accepts_names_only_and_keeps_both_allowlists_required() {
    let make = |name, endpoint| capabilities::channel_fields(channel(), " Office ", name, endpoint,
        "7, 8\r\n9", "-1\n -2, ", ReplyPolicy::Auto);
    for invalid in ["", "A=value", "bad name", "123", "ghp_example"] {
        assert!(make(invalid, "").is_err());
    }
    assert!(make("BOT_TOKEN", "https://example.test/").is_err());
    let saved = make("BOT_TOKEN", "").unwrap();
    assert_eq!(saved.endpoint_url, None);
    assert_eq!(saved.token_env_var.as_deref(), Some("BOT_TOKEN"));
    assert_eq!(saved.who_can_ask, WhoCanAsk { default_deny: true, allow_senders: vec!["7".into(), "8".into(), "9".into()],
        allow_chats: vec!["-1".into(), "-2".into()], reply_policy: ReplyPolicy::Auto });
}

#[test]
fn drafts_never_offer_another_computers_grants() {
    let mut snapshot = empty();
    let mut bot = personal("Elm");
    bot.allowed = of_project("Sample", "/local").allowed;
    let id = snapshot.create(bot, 1).unwrap();
    let local = snapshot.get(&id);
    assert!(draft::folders_for("Lab", local).is_empty());
    assert_eq!(draft::folders_for("", local), [PathBuf::from("/local")]);
    let lab = crate::config::MachineConfig { name: "Lab".into(), host: "user@lab".into(), command: None, ssh_args: vec![], watch: false };
    let machines = std::slice::from_ref(&lab);
    for path in ["", "work", "/", "/foo/../bar", "/a/./b", "/a//b", "/work\n", "/work\\tree"] {
        assert!(draft::destination_error("Lab", &[path.into()], machines).is_some());
    }
    let paths = [PathBuf::from("/work/one")];
    assert!(draft::destination_error("Lab", &paths, machines).is_none());
    assert!(draft::destination_error("Other", &paths, machines).is_some());
    assert!(draft::destination_error("Lab", &["/a".into(), "/b".into()], machines).is_some());
}

#[test]
fn inbox_scrubs_before_clipping_and_stops_offering_closed_or_revoked_messages() {
    let row = capabilities::channel_fields(channel(), "Office", "BOT_TOKEN", "", "7", "-1", ReplyPolicy::Ask).unwrap();
    let rows = [row];
    let mut message = InboundMessage { id: "one".into(), channel_id: rows[0].id.clone(), kind: ChannelKind::Telegram,
        external_id: "1".into(), sender: "7".into(), chat_id: "-1".into(), text: String::new(), received_at: 1,
        status: Status::Pending, thread_binding: None, reply_text: None };
    assert!(!inbox_preview("Authorization: Bearer canary").contains("canary"));
    assert!(!inbox_preview(&format!("{} 123456:abcdefghijklmnop", "x".repeat(145))).contains("123456"));
    for status in [Status::Pending, Status::Routed, Status::Dismissed, Status::Replied] {
        message.status = status;
        assert_eq!(inbox_channel(&rows, &message).is_some(), matches!(status, Status::Pending | Status::Routed));
    }
    message.status = Status::Pending;
    message.chat_id = "-9".into();
    assert!(inbox_channel(&rows, &message).is_none());
}

#[cfg(feature = "offscreen")]
#[gpui_kit::test]
fn access_saves_a_channel_without_a_thread_and_preserves_a_rejected_draft(cx: &mut gpui_kit::TestAppContext) {
    use crate::workspace::{assistants_tests::{scene, with}, profile_tab::NoProgramsOnPath};
    let _no_programs = NoProgramsOnPath::new();
    let (opened, store) = scene(cx, "channel-form", &[(9891, "one")]);
    let (_guard, handle, ws, _clock) = opened;
    let id = store.create(personal("Elm")).unwrap();
    with(cx, handle, &ws, |ws, window, cx| {
        ws.open_assistant_sheet(Some(id.clone()), window, cx);
        ws.assistants.sheet.as_mut().unwrap().tab = Tab::Access;
        let mut row = channel();
        row.token_env_var = Some("A=value".into());
        ws.edit_channel(Some(row), window, cx);
        ws.change_channel(capabilities::ChannelAction::Save, window, cx);
        assert!(ws.assistants.sheet.as_ref().unwrap().channels.has_form());
        assert!(crate::assistants::channels::read(store.read().get(&id).unwrap()).unwrap().is_empty());
        ws.assistants.sheet.as_mut().unwrap().close_channel_form(window, cx);
        let mut row = channel();
        row.token_env_var = Some("BOT_TOKEN".into());
        ws.edit_channel(Some(row.clone()), window, cx);
        ws.change_channel(capabilities::ChannelAction::Save, window, cx);
        assert_eq!(crate::assistants::channels::read(store.read().get(&id).unwrap()).unwrap(), [row.clone()]);
        ws.change_channel(capabilities::ChannelAction::Enable(row.id.clone(), false), window, cx);
        assert!(!crate::assistants::channels::read(store.read().get(&id).unwrap()).unwrap()[0].enabled);
        ws.change_channel(capabilities::ChannelAction::Remove(row.id), window, cx);
        assert!(crate::assistants::channels::read(store.read().get(&id).unwrap()).unwrap().is_empty());
    });
}
