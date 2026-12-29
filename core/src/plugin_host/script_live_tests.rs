//! A plugin that is a script (Python or Node), through the real host: the folder that `cursio plugin new` makes, the real supervisor, a real interpreter and the real pipes. The starter is turned on
//! as a person turns it on (what is there is approved), the host starts the program that its manifest names in the plugin's own folder, with the environment that a plugin is given, and takes its
//! answer to `init` (the chip that it declares is in the list); a command of the plugin goes there and back. A computer with no Python 3.8 or Node 18, or one that refuses to run them where the
//! test runs, says `SKIPPED` and passes.

use super::approval_files_tests::Quiet;
use super::*;
use crate::plugin_scaffold::{Language, scaffold_plugin_in};
use crate::testkit::scratch::Scratch;
use crate::testkit::script_interpreters::has_interpreter;

fn the_host_starts_the_starter_of_a_script_and_runs_its_command(language: Language) {
    if !has_interpreter(language) {
        return;
    }
    let root = Scratch::new("script-live");
    root.create();
    std::fs::create_dir_all(root.join("data")).unwrap();
    scaffold_plugin_in(&root.join("plugins"), "demo", None, language).expect("the template is written");
    let quiet = Arc::new(Quiet::default());
    let budgets = Budgets { call_timeout: Duration::from_secs(60), pipe_timeout: Duration::from_secs(60), kill_grace: Duration::from_millis(20), ..Budgets::default() };
    let host = start(Setup {
        plugins_dir: root.join("plugins"),
        data_dir: root.join("data"),
        sock_path: root.join("c.sock"),
        machine: None,
        safe_mode: false,
        budgets,
        backend: Box::new(Arc::clone(&quiet)),
    });

    host.set_enabled("demo", true, false, "cli").expect("turned on");
    let by = Instant::now() + crate::testkit::slack_for(Duration::from_secs(60));
    let chip = loop {
        let listed = host.list();
        let found = listed.iter().find(|plugin| plugin.id == "demo").and_then(|plugin| plugin.rail_chips.iter().find(|chip| chip.id == "agents").cloned());
        if let Some(chip) = found {
            break chip;
        }
        let states: Vec<_> = listed.iter().map(|plugin| (plugin.id.clone(), plugin.status.clone())).collect();
        assert!(Instant::now() < by, "the answer of the {} starter to init was not taken in a minute: {states:?}", language.name());
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(chip.label, "0 working", "the chip that the starter declares");
    assert_eq!(chip.command.as_deref(), Some("status"));

    let listed = host.list();
    let demo = listed.iter().find(|plugin| plugin.id == "demo").expect("the plugin is listed");
    assert!(demo.enabled && demo.approved, "turned on is approved, as a person's turning it on says");
    assert_eq!(demo.status, PluginStatus::Running, "{}: it ends up running and nothing was built", language.name());

    let done = host.run_command("demo", "status", Some(3)).unwrap_or_else(|why| panic!("the command of the {} starter ran: {why}", language.name()));
    assert!(done.ok, "{done:?}");

    host.shutdown();
}

#[test]
fn the_host_starts_the_python_starter_and_runs_its_command() {
    the_host_starts_the_starter_of_a_script_and_runs_its_command(Language::Python);
}

#[test]
fn the_host_starts_the_node_starter_and_runs_its_command() {
    the_host_starts_the_starter_of_a_script_and_runs_its_command(Language::Node);
}
