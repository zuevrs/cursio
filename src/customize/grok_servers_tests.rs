//! What the Customize view lists of Grok's servers when it reads them through Grok's own card (b3781): the card names the file `config.toml` of its folder, the one in `.grok` of a project and the
//! TOML shape, so the view lists them where it lists every other agent's, by name and by what starts each, and no value is ever read out. Stand-in homes, nothing of the real home, no real agent.

use super::*;
use crate::testkit::scratch::Scratch;
use crate::vendors::VendorId;
use crate::vendors::customize::Kind;

fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn a_grok_that_is_here_has_its_servers_listed_from_its_toml_by_the_view_as_every_other_agents_are() {
    let place = Scratch::new("customize-grok-servers");
    let (home, project) = (place.create().join("home"), place.create().join("project"));
    put(
        &home.join(".grok/config.toml"),
        "[cli]\ninstaller = \"npm\"\n\n[mcp_servers.docs]\ncommand = \"/opt/bin/docs-server\"\nargs = [\"--token\", \"sk-args-not-shown\"]\nenabled = true\n\n\
         [mcp_servers.docs.env]\nAPI_KEY = \"sk-env-not-shown\"\n\n[mcp_servers.wiki]\nurl = \"https://wiki.example.com/mcp?key=sk-query-not-shown\"\nenabled = false\n",
    );
    put(&project.join(".grok/config.toml"), "[mcp_servers.local]\ncommand = \"local-server\"\n");

    let list = read(&World::under(&home, Some(&project)));
    assert!(list.here.contains(&VendorId::Grok), "Grok is here: {:?}", list.here);
    let grok: Vec<&Entry> = list.entries[Kind::Servers.index()].iter().filter(|entry| entry.agent == Some(VendorId::Grok)).collect();
    assert_eq!(
        grok.iter().map(|entry| (entry.name.as_str(), entry.about.as_str(), entry.scope)).collect::<Vec<_>>(),
        [("docs", "docs-server", Scope::User), ("wiki", "wiki.example.com", Scope::User), ("local", "local-server", Scope::Project)],
        "the person's file first, then the project's, each by its name and by what starts it"
    );
    assert!(grok.iter().all(|entry| !entry.about.contains("not-shown") && !entry.name.contains("not-shown")), "no argument, variable or query is read out: {grok:?}");
    assert!(list.notes.iter().all(|note| note.kind != Kind::Servers), "a valid file makes no note: {:?}", list.notes);
    assert!(list.rows(Kind::Servers).iter().any(|row| row.name == "docs"), "and the row is in the pill of the servers");
}
