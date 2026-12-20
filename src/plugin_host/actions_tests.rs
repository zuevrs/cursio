//! `[[message_actions]]` and `[[draft_transforms]]` of `plugin.toml`: what a manifest may say, which lines are offered for which words, in which order, and what a line is known by. Nothing here starts a
//! program or opens a window: manifests are read and lists of plugins are asked.

use super::actions::{
    Kind, MAX_ACTIONS, OnDraft, OnMessage, PERMISSION, Provider, Target, allowed_message, allowed_transform, is_action_id, message_offers, transform_offers, withdrawn,
};
use super::*;
use crate::plugin_message::Role;
use crate::plugin_proto::{ACTIONS_SINCE, MAX_SHOWN_CONTROLS, PluginDraftTransformSpec, PluginMessageActionSpec, PluginSummary};

/// The head of a manifest of Luau code that declares the word and names the Cursio that reads the tables, then `extra` (tables go last).
fn text(extra: &str) -> String {
    head("kind = \"luau\"\n", &format!("capabilities = [\"{PERMISSION}\"]\n"), &format!("engines = {{ cursio = \"{ACTIONS_SINCE}\" }}\n"), extra)
}

fn head(kind: &str, capabilities: &str, engines: &str, extra: &str) -> String {
    format!("id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\n{kind}{capabilities}{engines}{extra}")
}

fn action(id: &str, title: &str, extra: &str) -> String {
    format!("[[message_actions]]\nid = \"{id}\"\ntitle = \"{title}\"\n{extra}")
}

fn transform(id: &str, title: &str, extra: &str) -> String {
    format!("[[draft_transforms]]\nid = \"{id}\"\ntitle = \"{title}\"\n{extra}")
}

fn refusal(manifest: &str) -> String {
    parse_manifest(manifest, "demo").expect_err("the manifest is refused")
}

#[test]
fn a_line_is_data_in_the_manifest_and_what_was_said_is_read_back() {
    let said = format!(
        "{}{}",
        action("task", "Draft a task", "on = [\"selection\"]\nroles = [\"agent\"]\nto = \"new_thread\"\n"),
        transform("bug", "Rewrite as a bug report", "on = [\"draft\"]\n")
    );
    let manifest = parse_manifest(&text(&said), "demo").expect("a good manifest reads");
    assert_eq!(
        manifest.message_actions,
        vec![PluginMessageActionSpec { id: "task".into(), title: "Draft a task".into(), on: vec!["selection".into()], roles: vec!["agent".into()], to: "new_thread".into() }]
    );
    assert_eq!(manifest.draft_transforms, vec![PluginDraftTransformSpec { id: "bug".into(), title: "Rewrite as a bug report".into(), on: vec!["draft".into()] }]);
    assert!(manifest.unknown.is_empty(), "both tables are ones that this Cursio knows: {:?}", manifest.unknown);
    let bare = parse_manifest(&text(&format!("{}{}", action("a", "A", ""), transform("t", "T", ""))), "demo").expect("every word of a line but its id and title may be left out");
    assert!(bare.message_actions[0].on.is_empty() && bare.message_actions[0].to.is_empty() && bare.draft_transforms[0].on.is_empty());
    let none = parse_manifest(&text(""), "demo").expect("a plugin with no line is as it was");
    assert!(none.message_actions.is_empty() && none.draft_transforms.is_empty());
}

#[test]
fn a_plugin_that_is_a_program_or_did_not_declare_the_word_or_does_not_name_this_cursio_is_refused_in_words() {
    for table in [action("a", "A", ""), transform("t", "T", "")] {
        let program = refusal(&head("run = [\"sh\", \"run.sh\"]\n", &format!("capabilities = [\"{PERMISSION}\"]\n"), &format!("engines = {{ cursio = \"{ACTIONS_SINCE}\" }}\n"), &table));
        assert!(program.starts_with("line 7:") && program.contains("kind `luau`"), "{program}");

        let undeclared = refusal(&head("kind = \"luau\"\n", "", &format!("engines = {{ cursio = \"{ACTIONS_SINCE}\" }}\n"), &table));
        assert!(undeclared.contains("capabilities") && undeclared.contains(PERMISSION), "{undeclared}");
        let other_word = refusal(&head("kind = \"luau\"\n", "capabilities = [\"messages\"]\n", &format!("engines = {{ cursio = \"{ACTIONS_SINCE}\" }}\n"), &table));
        assert!(other_word.contains(PERMISSION), "another word does not stand for it: {other_word}");

        let unnamed = refusal(&head("kind = \"luau\"\n", &format!("capabilities = [\"{PERMISSION}\"]\n"), "", &table));
        assert!(unnamed.contains("engines.cursio"), "code that runs in the window names the Cursio that reads it, whatever the table: {unnamed}");
        let older = refusal(&head("kind = \"luau\"\n", &format!("capabilities = [\"{PERMISSION}\"]\n"), &format!("engines = {{ cursio = \"{}\" }}\n", crate::plugin_proto::LUAU_SINCE), &table));
        assert!(older.contains("engines.cursio") && older.contains(ACTIONS_SINCE), "the build that reads Luau is not the build that reads these lines: {older}");
    }
}

#[test]
fn a_line_with_an_id_a_title_or_a_word_that_is_not_plain_is_refused_and_the_words_name_what_is_wrong() {
    let cases: [(&str, String, &str); 14] = [
        ("an id with a capital", action("Task", "T", ""), "id"),
        ("an id that is a dash", action("a-b", "T", ""), "id"),
        ("an id that begins with a digit", action("1x", "T", ""), "id"),
        ("an empty id", action("", "T", ""), "id"),
        ("an id that is too long", action(&"a".repeat(33), "T", ""), "id"),
        ("a title of blanks", action("task", "   ", ""), "title"),
        ("a title with a line break", action("task", "A\\nB", ""), "title"),
        ("a place that is not one", action("task", "T", "to = \"send\"\n"), "to"),
        ("an `on` that is not one", action("task", "T", "on = [\"thread\"]\n"), "on"),
        ("a `roles` that is not one", action("task", "T", "roles = [\"system\"]\n"), "roles"),
        ("a role said twice", action("task", "T", "roles = [\"agent\", \"agent\"]\n"), "twice"),
        ("a transform id that is not plain", transform("Bug", "T", ""), "id"),
        ("a transform that is run on messages", transform("bug", "T", "on = [\"message\"]\n"), "on"),
        ("a transform title that is too long", transform("bug", &"x".repeat(41), ""), "title"),
    ];
    for (what, table, word) in cases {
        let said = refusal(&text(&table));
        assert!(said.starts_with("line ") && said.contains(word), "{what}: {said}");
    }
}

#[test]
fn a_manifest_that_says_a_key_that_this_cursio_does_not_know_in_a_line_is_refused_and_not_read_as_something_else() {
    let said = refusal(&text(&action("task", "T", "send = true\n")));
    assert!(said.contains("send"), "a plugin cannot ask for a way of its own: {said}");
    let said = refusal(&text(&transform("bug", "T", "to = \"clipboard\"\n")));
    assert!(said.contains("to"), "a rewrite of the draft goes back to the draft and says no place: {said}");
}

#[test]
fn an_id_is_said_once_in_a_table_and_no_more_than_eight_are_declared_in_each() {
    let twice = refusal(&text(&format!("{}{}", action("task", "T", ""), action("task", "T two", ""))));
    assert!(twice.contains("duplicate") && twice.contains("task"), "{twice}");
    let twice = refusal(&text(&format!("{}{}", transform("bug", "T", ""), transform("bug", "T two", ""))));
    assert!(twice.contains("duplicate") && twice.contains("bug"), "{twice}");
    let both = parse_manifest(&text(&format!("{}{}", action("same", "A", ""), transform("same", "T", ""))), "demo").expect("a message action and a transform may have one id: their functions differ");
    assert_eq!((both.message_actions.len(), both.draft_transforms.len()), (1, 1));
    let nine: String = (0..=MAX_ACTIONS).map(|at| action(&format!("a{at}"), "A", "")).collect();
    assert!(refusal(&text(&nine)).contains("at most 8"));
    let nine: String = (0..=MAX_ACTIONS).map(|at| transform(&format!("t{at}"), "T", "")).collect();
    assert!(refusal(&text(&nine)).contains("at most 8"));
    let eight: String = (0..MAX_ACTIONS).map(|at| action(&format!("a{at}"), "A", "")).collect();
    assert_eq!(parse_manifest(&text(&eight), "demo").expect("eight are allowed").message_actions.len(), MAX_ACTIONS);
}

#[test]
fn the_word_is_one_that_cursio_keeps_and_a_line_is_known_by_its_plugin_its_kind_and_its_id() {
    assert!(needs::is_enforced(PERMISSION), "a word that is checked is not said to be only declared");
    let act = Provider { plugin: "demo".into(), kind: Kind::Message, id: "task".into() };
    let rewrite = Provider { plugin: "demo".into(), kind: Kind::Transform, id: "task".into() };
    assert_eq!(act.function(), "act_task");
    assert_eq!(rewrite.function(), "transform_task");
    assert_ne!(act, rewrite, "one id of the two tables is two lines");
    assert!(is_action_id("by_row2") && !is_action_id("by-row") && !is_action_id("Row") && !is_action_id("_row") && !is_action_id(""));
    let line = needs::actions_line(&parse_manifest(&text(""), "demo").expect("a manifest")).expect("a plugin that declares the word is told what it lets it do");
    assert!(line.starts_with("Actions: ") && line.contains("nothing is changed, copied or sent until you say yes"), "{line}");
    let undeclared = parse_manifest(&head("kind = \"luau\"\n", "", &format!("engines = {{ cursio = \"{ACTIONS_SINCE}\" }}\n"), ""), "demo").expect("a manifest");
    assert_eq!(needs::actions_line(&undeclared), None);
}

fn spec(id: &str, title: &str, on: &[&str], roles: &[&str], to: &str) -> PluginMessageActionSpec {
    PluginMessageActionSpec {
        id: id.into(),
        title: title.into(),
        on: on.iter().map(|word| word.to_string()).collect(),
        roles: roles.iter().map(|word| word.to_string()).collect(),
        to: to.into(),
    }
}

fn rewrite(id: &str, title: &str, on: &[&str]) -> PluginDraftTransformSpec {
    PluginDraftTransformSpec { id: id.into(), title: title.into(), on: on.iter().map(|word| word.to_string()).collect() }
}

fn plugin(id: &str, actions: Vec<PluginMessageActionSpec>, transforms: Vec<PluginDraftTransformSpec>) -> PluginSummary {
    PluginSummary {
        id: id.into(),
        name: format!("The {id}"),
        status: PluginStatus::Running,
        kind: PluginKind::Luau,
        capabilities: vec![PERMISSION.into()],
        message_actions: actions,
        draft_transforms: transforms,
        ..PluginSummary::default()
    }
}

fn keys(offers: &[super::actions::Offer]) -> Vec<String> {
    offers.iter().map(|offer| format!("{}/{}", offer.provider.plugin, offer.provider.id)).collect()
}

#[test]
fn lines_are_offered_for_the_words_and_the_message_they_name_in_the_order_of_the_alphabet() {
    let plugins = vec![
        plugin("zed", vec![spec("plan", "Plan", &["selection"], &[], ""), spec("all", "All", &[], &[], "")], vec![]),
        plugin("acme", vec![spec("task", "Task", &[], &["agent"], "new_thread"), spec("note", "Note", &["message"], &["user"], "clipboard")], vec![]),
    ];
    let offers = message_offers(&plugins, OnMessage::Selection, Role::Agent);
    assert_eq!(keys(&offers), vec!["acme/task", "zed/all", "zed/plan"]);
    assert_eq!(offers[0].target, Target::NewThread);
    assert_eq!(offers[1].target, Target::Draft, "no place said is the field of this Thread");
    assert_eq!(keys(&message_offers(&plugins, OnMessage::Message, Role::Agent)), vec!["acme/task", "zed/all"]);
    assert_eq!(keys(&message_offers(&plugins, OnMessage::Message, Role::User)), vec!["acme/note", "zed/all"]);
    assert_eq!(message_offers(&plugins, OnMessage::Message, Role::User)[0].target, Target::Clipboard);

    let mut turned = plugins.clone();
    turned.reverse();
    turned[1].message_actions.reverse();
    assert_eq!(keys(&message_offers(&turned, OnMessage::Selection, Role::Agent)), keys(&offers), "the order of the plugins and of the manifests does not move a line");
    assert_eq!(offers[0].plugin_name, "The acme");
    assert_eq!(offers[0].title, "Task");
}

#[test]
fn rewrites_are_offered_for_the_draft_or_for_what_is_selected_in_it() {
    let plugins = vec![plugin("acme", vec![], vec![rewrite("bug", "Bug report", &["draft"]), rewrite("tidy", "Tidy", &[]), rewrite("pick", "Pick", &["selection"])])];
    assert_eq!(keys(&transform_offers(&plugins, OnDraft::Draft)), vec!["acme/bug", "acme/tidy"]);
    assert_eq!(keys(&transform_offers(&plugins, OnDraft::Selection)), vec!["acme/pick", "acme/tidy"]);
    assert!(transform_offers(&plugins, OnDraft::Draft).iter().all(|offer| offer.target == Target::Draft && offer.provider.kind == Kind::Transform));
    assert!(message_offers(&plugins, OnMessage::Message, Role::Agent).is_empty(), "a rewrite of the draft is no line of the menu of a message");
}

#[test]
fn only_a_plugin_that_runs_is_of_kind_luau_and_declared_the_word_offers_a_line() {
    let lines = || vec![spec("task", "Task", &[], &[], "")];
    let mut off = plugin("off", lines(), vec![rewrite("bug", "Bug", &[])]);
    off.status = PluginStatus::Off;
    let mut failed = plugin("failed", lines(), vec![rewrite("bug", "Bug", &[])]);
    failed.status = PluginStatus::Failed("it fell".into());
    let mut program = plugin("program", lines(), vec![rewrite("bug", "Bug", &[])]);
    program.kind = PluginKind::Process;
    let mut undeclared = plugin("undeclared", lines(), vec![rewrite("bug", "Bug", &[])]);
    undeclared.capabilities = vec!["messages".into()];
    let on = plugin("on", lines(), vec![rewrite("bug", "Bug", &[])]);
    let plugins = vec![off, failed, program, undeclared, on];
    assert_eq!(keys(&message_offers(&plugins, OnMessage::Message, Role::Agent)), vec!["on/task"]);
    assert_eq!(keys(&transform_offers(&plugins, OnDraft::Draft)), vec!["on/bug"]);
    let act = |plugin: &str| Provider { plugin: plugin.into(), kind: Kind::Message, id: "task".into() };
    let bug = |plugin: &str| Provider { plugin: plugin.into(), kind: Kind::Transform, id: "bug".into() };
    assert!(allowed_message(&plugins, &act("on"), OnMessage::Message, Role::Agent).is_some());
    assert!(allowed_transform(&plugins, &bug("on"), OnDraft::Draft).is_some());
    for refused in ["off", "failed", "program", "undeclared"] {
        assert!(allowed_message(&plugins, &act(refused), OnMessage::Message, Role::Agent).is_none(), "{refused}");
        assert!(allowed_transform(&plugins, &bug(refused), OnDraft::Draft).is_none(), "{refused}");
    }
    assert!(allowed_message(&plugins, &Provider { kind: Kind::Transform, ..act("on") }, OnMessage::Message, Role::Agent).is_none(), "the kind is part of what a line is");
    assert!(allowed_message(&plugins, &act("on"), OnMessage::Message, Role::User).is_some());
}

#[test]
fn a_line_that_was_changed_since_the_menu_was_drawn_is_not_the_line_that_is_run() {
    let before = vec![plugin("acme", vec![spec("task", "Task", &["selection"], &["agent"], "draft")], vec![])];
    let line = Provider { plugin: "acme".into(), kind: Kind::Message, id: "task".into() };
    assert!(allowed_message(&before, &line, OnMessage::Selection, Role::Agent).is_some());
    assert!(allowed_message(&before, &line, OnMessage::Message, Role::Agent).is_none(), "a line for selected words is not asked for a whole message");
    assert!(allowed_message(&before, &line, OnMessage::Selection, Role::User).is_none(), "nor for the other kind of message");
    let after = vec![plugin("acme", vec![spec("task", "Task", &["selection"], &["agent"], "clipboard")], vec![])];
    assert_eq!(allowed_message(&after, &line, OnMessage::Selection, Role::Agent).map(|offer| offer.target), Some(Target::Clipboard), "the place is what the manifest says now");
    let gone = vec![plugin("acme", vec![], vec![])];
    assert!(allowed_message(&gone, &line, OnMessage::Selection, Role::Agent).is_none());
}

/// `before` with its plugin at `at` changed as `change` says.
fn with(before: &[PluginSummary], at: usize, change: impl FnOnce(&mut PluginSummary)) -> Vec<PluginSummary> {
    let mut now = before.to_vec();
    change(&mut now[at]);
    now
}

#[test]
fn a_plugin_that_stopped_being_what_was_asked_is_named_and_a_plugin_that_did_not_is_not() {
    let lines = || vec![spec("task", "Task", &[], &[], "")];
    let mut acme = plugin("acme", lines(), vec![rewrite("bug", "Bug", &[])]);
    acme.pin = Some("m1:r1".into());
    let before = vec![acme, plugin("other", lines(), vec![])];
    assert!(withdrawn(&before, &before).is_empty(), "a list that is the same takes nothing away");

    // It stopped: turned off, failed, written again and waiting to be approved, no longer code of this kind, no longer declaring the word, or taken away.
    let stopped = vec![
        ("turned off", with(&before, 0, |plugin| plugin.status = PluginStatus::Off)),
        ("failed", with(&before, 0, |plugin| plugin.status = PluginStatus::Failed("it fell".into()))),
        (
            "written again and waiting to be approved",
            with(&before, 0, |plugin| {
                plugin.status = PluginStatus::NeedsApproval;
                plugin.pin = Some("m2:r1".into());
            }),
        ),
        ("in safe mode", with(&before, 0, |plugin| plugin.status = PluginStatus::SafeMode)),
        ("no longer code of this kind", with(&before, 0, |plugin| plugin.kind = PluginKind::Process)),
        ("no longer declaring the word", with(&before, 0, |plugin| plugin.capabilities = vec!["messages".into()])),
        ("taken away", vec![before[1].clone()]),
    ];
    for (said, now) in stopped {
        assert_eq!(withdrawn(&before, &now), vec!["acme".to_string()], "{said}: the plugin that stopped is named, and not the one beside it");
    }
    assert_eq!(withdrawn(&before, &[]), vec!["acme".to_string(), "other".to_string()], "no list at all takes every one of them away, in the order of the list");

    // It runs on, but is not the plugin that was asked: its folder was read again as other code (approved again with no moment between), it says other lines, or it calls itself by another name.
    let others = vec![
        ("approved again as other code", with(&before, 0, |plugin| plugin.pin = Some("m2:r2".into()))),
        ("another place for the words", with(&before, 0, |plugin| plugin.message_actions[0].to = "clipboard".into())),
        ("another title", with(&before, 0, |plugin| plugin.message_actions[0].title = "Another".into())),
        ("a rewrite less", with(&before, 0, |plugin| plugin.draft_transforms.clear())),
        ("another name", with(&before, 0, |plugin| plugin.name = "Acme again".into())),
    ];
    for (said, now) in others {
        assert_eq!(withdrawn(&before, &now), vec!["acme".to_string()], "{said}");
    }

    // What changes in a plugin that is not offered to anybody takes nothing away, and nor does a plugin that comes back: what was asked of it is already put away.
    let mut quiet = before.clone();
    quiet[0].status = PluginStatus::Off;
    assert!(withdrawn(&quiet, &with(&quiet, 0, |plugin| plugin.pin = Some("m3:r3".into()))).is_empty(), "it was off, so nothing of it stood");
    assert!(withdrawn(&quiet, &before).is_empty(), "turned on again, it is asked afresh and nothing of the old asking is named");
    // A fact of the plugin that no line depends on is not another plugin.
    let switched = with(&before, 0, |plugin| plugin.enabled = !plugin.enabled);
    assert!(withdrawn(&before, &switched).is_empty());
}

#[test]
fn a_menu_has_twelve_lines_at_most_and_a_line_beyond_them_is_still_one_that_the_plugin_has() {
    let plugins: Vec<PluginSummary> = (0..15).map(|at| plugin(&format!("p{at:02}"), vec![spec("task", "Task", &[], &[], "")], vec![rewrite("bug", "Bug", &[])])).collect();
    let offers = message_offers(&plugins, OnMessage::Message, Role::Agent);
    assert_eq!(offers.len(), MAX_SHOWN_CONTROLS);
    assert_eq!(offers[0].provider.plugin, "p00");
    assert_eq!(offers[MAX_SHOWN_CONTROLS - 1].provider.plugin, "p11");
    assert_eq!(transform_offers(&plugins, OnDraft::Draft).len(), MAX_SHOWN_CONTROLS);
    let last = Provider { plugin: "p14".into(), kind: Kind::Message, id: "task".into() };
    assert!(allowed_message(&plugins, &last, OnMessage::Message, Role::Agent).is_some());
}

#[test]
fn nothing_is_offered_where_no_plugin_has_a_line() {
    assert!(message_offers(&[], OnMessage::Selection, Role::Agent).is_empty());
    assert!(transform_offers(&[], OnDraft::Draft).is_empty());
    let none = vec![plugin("acme", vec![], vec![])];
    assert!(message_offers(&none, OnMessage::Message, Role::User).is_empty() && transform_offers(&none, OnDraft::Selection).is_empty());
}

#[test]
fn a_line_that_a_server_sent_with_a_title_or_an_id_that_is_not_plain_is_not_offered() {
    let plugins = vec![plugin("acme", vec![spec("Task", "T", &[], &[], ""), spec("ok", "\u{0007}bell", &[], &[], ""), spec("fine", "Fine", &[], &[], "")], vec![rewrite("bad id", "T", &[])])];
    assert_eq!(keys(&message_offers(&plugins, OnMessage::Message, Role::Agent)), vec!["acme/fine"]);
    assert!(transform_offers(&plugins, OnDraft::Draft).is_empty());
}

/// The plugins of the repository that the guide sends a reader to copy register their lines in the form that the guide says, name the build that reads the tables, have the function that each id names, and a
/// menu would offer each for the words it is for and for no others.
#[test]
fn the_example_plugins_register_their_lines_as_the_guide_says_and_are_offered_to_the_words_they_are_for() {
    let root = crate::testkit::tree::root();
    let read = |plugin: &str| {
        let raw = std::fs::read_to_string(root.join("plugins").join(plugin).join("plugin.toml")).expect("the example's manifest");
        let manifest = parse_manifest(&raw, plugin).expect("the example is a good manifest");
        let code = std::fs::read_to_string(root.join("plugins").join(plugin).join("init.luau")).expect("the example's code");
        (manifest, code)
    };

    let (task, code) = read("plan-to-task");
    assert_eq!(task.engines.cursio.as_deref(), Some(ACTIONS_SINCE), "it names the build that first reads the tables");
    assert!(task.capabilities.iter().any(|word| word == PERMISSION) && task.draft_transforms.is_empty());
    assert_eq!(task.message_actions.len(), 1);
    assert!(code.contains(&format!("function {}(", Provider { plugin: "plan-to-task".into(), kind: Kind::Message, id: "task".into() }.function())), "the function that the line's id names is in the code");
    let plugins = [plugin("plan-to-task", task.message_actions.clone(), Vec::new())];
    for on in [OnMessage::Selection, OnMessage::Message] {
        assert_eq!(keys(&message_offers(&plugins, on, Role::Agent)), ["plan-to-task/task"], "a plan is the agent's, whole or in part");
        assert!(message_offers(&plugins, on, Role::User).is_empty(), "and what a person typed is not a plan of the agent's");
    }
    assert_eq!(message_offers(&plugins, OnMessage::Message, Role::Agent)[0].target, Target::NewThread, "its words go to a new Thread, unsent");
    assert!(transform_offers(&plugins, OnDraft::Draft).is_empty(), "and it has no rewrite of the draft");

    let (report, code) = read("bug-report");
    assert_eq!(report.engines.cursio.as_deref(), Some(ACTIONS_SINCE));
    assert!(report.capabilities.iter().any(|word| word == PERMISSION) && report.message_actions.is_empty());
    assert!(code.contains(&format!("function {}(", Provider { plugin: "bug-report".into(), kind: Kind::Transform, id: "report".into() }.function())));
    let plugins = [plugin("bug-report", Vec::new(), report.draft_transforms.clone())];
    for on in [OnDraft::Draft, OnDraft::Selection] {
        assert_eq!(keys(&transform_offers(&plugins, on)), ["bug-report/report"], "for the draft and for the words selected in it");
    }
    assert!(message_offers(&plugins, OnMessage::Message, Role::Agent).is_empty(), "and no line on a message");
}

/// The catalog says the same of the examples as their manifests do, so that the card of a catalog entry is the card of the plugin.
#[test]
fn the_catalog_says_of_each_example_what_its_manifest_says() {
    let root = crate::testkit::tree::root();
    // The catalog is a document: a `Table` reads one, where a `Value` reads a single value.
    let index: toml::Table = std::fs::read_to_string(root.join("plugins/index.toml")).expect("the catalog").parse().expect("the catalog is toml");
    for id in ["bug-report", "plan-to-task"] {
        let entry = index["plugin"].as_array().expect("entries").iter().find(|entry| entry["id"].as_str() == Some(id)).unwrap_or_else(|| panic!("{id} is in the catalog"));
        let raw = std::fs::read_to_string(root.join("plugins").join(id).join("plugin.toml")).expect("the example's manifest");
        let manifest = parse_manifest(&raw, id).expect("a good manifest");
        assert_eq!(entry["name"].as_str(), Some(manifest.name.as_str()), "{id}: name");
        assert_eq!(entry["version"].as_str(), Some(manifest.version.as_str()), "{id}: version");
        assert_eq!(entry["description"].as_str(), Some(manifest.description.as_str()), "{id}: description");
        let said: Vec<&str> = entry["capabilities"].as_array().expect("capabilities").iter().filter_map(|word| word.as_str()).collect();
        assert_eq!(said, manifest.capabilities.iter().map(String::as_str).collect::<Vec<_>>(), "{id}: capabilities");
        assert_eq!(entry["source"].as_str(), Some(format!("plugins/{id}").as_str()), "{id}: source");
    }
}

/// The guide says the registration and the bounds as the code has them, so that a change of one is a red test that names the line to mend.
#[test]
fn the_guide_says_the_registration_and_the_bounds_that_the_code_holds() {
    let page = std::fs::read_to_string(crate::testkit::tree::root().join("docs/plugins.md")).expect("the guide page").replace("\r\n", "\n");
    let section = page.split("## Rewrite the draft or run a line on a message").nth(1).expect("the guide has a section for lines of the menus").split("\n## ").next().unwrap_or_default();
    assert!(section.contains(&format!("capabilities = [\"{PERMISSION}\"]")), "the word of the tables");
    assert!(section.contains(&format!("cursio = \"{ACTIONS_SINCE}\"")), "the build that first reads them");
    assert!(section.contains(&format!("up to {} lines", ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight"][MAX_ACTIONS])), "the most lines of a plugin in a table");
    assert!(section.contains("Twelve lines") && MAX_SHOWN_CONTROLS == 12, "the lines of a menu");
    // The two limits of the words are held by `plugin_action`, which is the window's: they are read from there in a build that has a window, and never written a second time here.
    #[cfg(feature = "gui")]
    assert!(section.contains(&format!("Up to {} KiB go", crate::plugin_action::material::MAX_TEXT / 1024)), "the most words that a plugin is given");
    #[cfg(feature = "gui")]
    assert!(section.contains(&format!("Up to {} KiB come back", crate::plugin_action::outcome::MAX_TEXT / 1024)), "the most words that it may answer with");
    assert!(section.contains("`act_ID`") && section.contains("`transform_ID`"), "the functions that the ids name");
    for word in OnMessage::WORDS.iter().chain(OnDraft::WORDS.iter()).chain(Role::WORDS.iter()).chain(Target::WORDS.iter()) {
        assert!(section.contains(&format!("`{word}`")), "the guide names the word `{word}`");
    }
}
