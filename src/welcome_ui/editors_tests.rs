//! The folders that an editor lists (`editors.rs`): what is taken from the file of VS Code and of JetBrains and what is not, how an address becomes a folder (on a Mac and on Windows, from text alone), what
//! makes a folder a row (it is there, it is of this computer, it is no home or root, it is not listed twice), and what the read leaves alone: a file that is a link or too large, the other files of an
//! editor, and a folder that is not there. The files of an editor are fixtures in a folder of the test's own; nothing here reads a file of the person who runs it.

use super::editors::*;
#[cfg(unix)]
use crate::testkit::scratch::fresh;
use std::path::{Path, PathBuf};

/// A `storage.json` as VS Code writes it, with what a test needs and what it must never take (an identifier of the device, a theme).
const STORAGE: &str = r#"{
    "telemetry.machineId": "00000000-feed-feed-feed-000000000000",
    "telemetry.devDeviceId": "11111111-feed-feed-feed-111111111111",
    "theme": "vs-dark",
    "windowsState": {
        "lastActiveWindow": { "folder": "file:///Users/me/work/alpha", "backupPath": "/Users/me/Library/Application Support/Code/Backups/1" },
        "openedWindows": [
            { "folder": "file:///Users/me/work/beta" },
            { "workspaceIdentifier": { "id": "7", "configURIPath": "file:///Users/me/team.code-workspace" } }
        ]
    },
    "backupWorkspaces": {
        "workspaces": [ { "id": "9", "configURIPath": "file:///Users/me/team.code-workspace" } ],
        "folders": [ { "folderUri": "file:///Users/me/work/gamma" } ],
        "emptyWindows": []
    },
    "profileAssociations": {
        "workspaces": {
            "file:///Users/me/work/alpha": "__default__profile__",
            "file:///Users/me/team.code-workspace": "__default__profile__",
            "vscode-remote://ssh-remote%2Bbox/home/me/remote-app": "__default__profile__",
            "file:///Users/me/My%20App": "__default__profile__",
            "file://fileserver/share/team": "__default__profile__"
        },
        "emptyWindows": {}
    }
}"#;

#[test]
fn vscode_lists_its_windows_and_folders_and_nothing_else_of_the_file() {
    assert_eq!(
        vscode_folders(STORAGE),
        ["/Users/me/work/alpha", "/Users/me/work/beta", "/Users/me/work/gamma", "/Users/me/work/alpha", "/Users/me/My App"],
        "the windows, the folders kept for a window that did not end well, and the folders of the profiles; no workspace file, no remote, no share"
    );
}

#[test]
fn the_list_of_an_earlier_version_of_vscode_is_read_for_its_folders_only() {
    let old = r#"{ "openedPathsList": { "workspaces3": ["file:///a"], "entries": [
        { "folderUri": "file:///Users/me/old-one" },
        { "workspace": { "id": "1", "configPath": "file:///Users/me/w.code-workspace" } },
        { "fileUri": "file:///Users/me/notes.txt" },
        { "folderUri": "file:///Users/me/old-two" }
    ] } }"#;
    assert_eq!(vscode_folders(old), ["/Users/me/old-one", "/Users/me/old-two"]);
}

#[test]
fn a_file_that_is_not_what_vscode_writes_lists_nothing() {
    for text in ["", "not json", "[]", "null", r#"{"windowsState": 7}"#, r#"{"profileAssociations": {"workspaces": []}}"#, r#"{"backupWorkspaces": {"folders": [{"folderUri": 5}]}}"#] {
        assert!(vscode_folders(text).is_empty(), "{text:?}");
    }
}

#[test]
fn an_address_of_a_file_is_a_folder_of_a_mac_or_of_windows_from_its_text_alone() {
    for (uri, path) in [
        ("file:///Users/me/My%20App/", "/Users/me/My App"),
        ("file://localhost/tmp/x", "/tmp/x"),
        ("file:///tmp/caf%C3%A9", "/tmp/caf\u{e9}"),
        ("file:///tmp/100%25", "/tmp/100%"),
        ("  file:///tmp/a  ", "/tmp/a"),
        ("file:///c%3A/Users/me/work", "C:\\Users\\me\\work"),
        ("file:///c:/Users/me/work/", "C:\\Users\\me\\work"),
        ("file:///c%3A%5CUsers%5Cme%5Cwork", "C:\\Users\\me\\work"),
        ("file:///C:/Users/me/..more", "C:\\Users\\me\\..more"),
        ("file:///tmp/name%5C..", "/tmp/name\\.."),
        ("file:///D%3A/My%20Work/%D0%A2%D0%B5%D1%81%D1%82", "D:\\My Work\\\u{422}\u{435}\u{441}\u{442}"),
        ("file:///e:/", "E:\\"),
        ("file:///e%3A", "E:\\"),
    ] {
        assert_eq!(folder_of_uri(uri).as_deref(), Some(path), "{uri}");
    }
}

#[test]
fn an_address_that_is_not_a_plain_folder_of_this_computer_is_none() {
    for uri in [
        "",
        "/tmp/plain",
        "tmp",
        "http://example.com/a",
        "https://x/y",
        "file:relative",
        "file://fileserver/share/team",
        "file:////fileserver/share/team",
        "file:///%5Cfileserver/share/team",
        "file:///C:/work%5C..%5Cother",
        "file:///C%3A%5Cwork%5C./other",
        "file://localhostile/x",
        "file:///tmp/%zz",
        "file:///tmp/%2",
        "file:///tmp/a%00b",
        "file:///tmp/a%0Ab",
        "file:///tmp/%ff%fe",
        "file:///tmp/../etc",
        "file:///tmp/./x",
        "file:///a/b/../c",
        "vscode-remote://wsl%2BUbuntu/home/me",
        "vscode-vfs://github/a/b",
        "file:///",
        "file://",
    ] {
        assert_eq!(folder_of_uri(uri), None, "{uri:?}");
    }
}

/// A `recentProjects.xml` as a JetBrains editor writes it: the keys of the map are what is read, the numbers of builds and the other options are not.
const RECENT: &str = r#"<application>
  <component name="RecentProjectsManager">
    <option name="additionalInfo">
      <map>
        <entry key="$USER_HOME$/IdeaProjects/demo">
          <value>
            <RecentProjectMetaInfo>
              <option name="build" value="IC-232.9559.62" />
              <option name="productionCode" value="IC" />
              <option name="projectOpenTimestamp" value="1700000000000" />
            </RecentProjectMetaInfo>
          </value>
        </entry>
        <entry key="/Volumes/Work/R&amp;D/app">
          <value><RecentProjectMetaInfo><option name="build" value="IC-1" /></RecentProjectMetaInfo></value>
        </entry>
        <entry key="$PROJECT_DIR$/not-a-folder"><value /></entry>
        <entry key="C:/Users/me/work/win-app"><value /></entry>
      </map>
    </option>
    <option name="recentPaths">
      <list>
        <option value="$USER_HOME$/older-one" />
        <option value="/tmp/../etc" />
      </list>
    </option>
    <option name="groups">
      <list>
        <ProjectGroup><option name="name" value="Group" /><option name="projects"><list><option value="/not/in/the/list/of/recent/paths" /></list></option></ProjectGroup>
      </list>
    </option>
  </component>
</application>"#;

/// Keep the same structure as the file, so an unrelated map cannot be mistaken for recent projects.
fn projects(entries: &str) -> String {
    format!(r#"<application><component name="RecentProjectsManager"><option name="additionalInfo"><map>{entries}</map></option></component></application>"#)
}

#[test]
fn jetbrains_only_takes_projects_from_their_own_map() {
    let file = projects(r#"<!-- <entry key="/comment"/> --><entry other="1" key='/work/app'><value><map><entry key="/metadata"/></map></value></entry>"#);
    assert_eq!(jetbrains_folders(&file, Path::new("/Users/me")), ["/work/app"]);
    let unrelated = file.replace("additionalInfo", "other");
    assert!(jetbrains_folders(&unrelated, Path::new("/Users/me")).is_empty());
    assert!(jetbrains_folders(file.trim_end_matches("</application>"), Path::new("/Users/me")).is_empty());
}

#[test]
fn jetbrains_lists_the_keys_of_its_map_and_its_older_list_with_the_home_and_the_entities_read() {
    let windows = r#"<entry key="$USER_HOME$other/skip"/><entry key="$USER_HOME$\keep"/>"#;
    assert_eq!(jetbrains_folders(&projects(windows), Path::new(r"C:\Users\me")), [r"C:\Users\me\keep"]);
    assert_eq!(
        jetbrains_folders(RECENT, Path::new("/Users/me")),
        ["/Users/me/IdeaProjects/demo", "/Volumes/Work/R&D/app", "C:\\Users\\me\\work\\win-app", "/Users/me/older-one"],
        "a macro that is not the home, and a path with a `..` part, are not folders"
    );
}

#[test]
fn a_file_that_is_not_what_jetbrains_writes_lists_nothing() {
    for text in ["", "not xml", "<application/>", "<entry key=\"", "<entry key=\"/a&bogus;b\">"] {
        assert!(jetbrains_folders(text, Path::new("/Users/me")).is_empty(), "{text:?}");
    }
}

/// A folder as a test says it is: a path and the editor that listed it.
#[cfg(unix)]
fn listed(editor: Editor, path: &str) -> Listed {
    Listed { editor, path: path.to_string() }
}

/// The one spelling that tells whether two folders are one place, as a test says it: a trailing `-link` is the same place as the same name without it.
#[cfg(unix)]
fn real(path: &Path) -> PathBuf {
    PathBuf::from(path.to_string_lossy().trim_end_matches("-link").to_string())
}

/// The rows of `listed` where the folders `there` exist.
#[cfg(unix)]
fn made(list: &[Listed], there: &[&str], most: usize) -> Vec<(String, String, Option<&'static str>)> {
    let there: Vec<PathBuf> = there.iter().map(PathBuf::from).collect();
    rows(list, Some(Path::new("/Users/me")), |path| there.iter().any(|one| real(one) == real(path)), real, most)
        .into_iter()
        .map(|row| (row.name, row.shown, row.editor))
        .collect()
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_there_is_a_row_with_its_name_its_place_and_the_editor_that_listed_it() {
    let list = [listed(Editor::VsCode, "/Users/me/work/alpha"), listed(Editor::JetBrains, "/srv/beta")];
    assert_eq!(
        made(&list, &["/Users/me/work/alpha", "/srv/beta"], MOST),
        [("alpha".to_string(), "~/work/alpha".to_string(), Some("VS Code")), ("beta".to_string(), "/srv/beta".to_string(), Some("JetBrains"))]
    );
}

#[cfg(unix)]
#[test]
fn a_folder_that_is_not_there_a_relative_one_the_root_and_the_home_are_not_rows() {
    let list = [
        listed(Editor::VsCode, "/Users/me/gone"),
        listed(Editor::VsCode, "relative/path"),
        listed(Editor::VsCode, "/"),
        listed(Editor::VsCode, "/Users/me"),
        listed(Editor::VsCode, "/Users/me/kept"),
    ];
    assert_eq!(made(&list, &["/Users/me/kept", "/", "/Users/me", "relative/path"], MOST).iter().map(|row| row.0.as_str()).collect::<Vec<_>>(), ["kept"]);
}

#[cfg(unix)]
#[test]
fn two_spellings_of_one_folder_are_one_row_and_the_first_editor_keeps_it() {
    let list = [listed(Editor::Cursor, "/work/app"), listed(Editor::VsCode, "/work/app-link"), listed(Editor::JetBrains, "/work/app")];
    assert_eq!(made(&list, &["/work/app"], MOST), [("app".to_string(), "/work/app".to_string(), Some("Cursor"))]);
}

#[cfg(unix)]
#[test]
fn the_editors_add_no_more_rows_than_asked_for() {
    let list: Vec<Listed> = (0..9).map(|at| listed(Editor::VsCode, &format!("/work/p{at}"))).collect();
    let there: Vec<String> = (0..9).map(|at| format!("/work/p{at}")).collect();
    let there: Vec<&str> = there.iter().map(String::as_str).collect();
    let rows = made(&list, &there, MOST);
    assert_eq!(rows.len(), MOST);
    assert_eq!(rows[0].0, "p0", "in the order they were listed");
}

#[test]
fn the_name_that_an_editor_goes_by_is_the_one_on_the_row() {
    assert_eq!(Editor::ALL.map(Editor::name), ["VS Code", "VS Code Insiders", "VSCodium", "Cursor", "Windsurf", "JetBrains"]);
}

/// The data folder of editors in a test's own place, with the folders that the lists name made under `work`.
#[cfg(unix)]
struct Fixture {
    support: PathBuf,
    home: PathBuf,
    work: PathBuf,
}

#[cfg(unix)]
fn fixture(name: &str) -> Fixture {
    let base = fresh(name);
    let (home, support, work) = (base.join("home"), base.join("support"), base.join("home").join("work"));
    std::fs::create_dir_all(&support).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    Fixture { support, home, work }
}

#[cfg(unix)]
fn uri(path: &Path) -> String {
    format!("file://{}", path.display())
}

#[cfg(unix)]
fn put(file: &Path, text: &str) {
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, text).unwrap();
}

#[cfg(unix)]
#[test]
fn the_read_takes_the_two_lists_of_each_editor_and_no_other_file_of_it() {
    let fixture = fixture("editors-read");
    let (alpha, beta, gone) = (fixture.work.join("alpha"), fixture.work.join("beta"), fixture.work.join("gone"));
    std::fs::create_dir_all(&alpha).unwrap();
    std::fs::create_dir_all(&beta).unwrap();
    let secret = fixture.work.join("secret-in-another-file");
    std::fs::create_dir_all(&secret).unwrap();
    // The list of VS Code names two folders that are there, one that is gone and the home folder; other files of the editor name a folder too, and must not be read.
    let storage = format!(
        r#"{{ "windowsState": {{ "lastActiveWindow": {{ "folder": "{a}" }} }}, "backupWorkspaces": {{ "folders": [ {{ "folderUri": "{gone}" }}, {{ "folderUri": "{home}" }} ] }} }}"#,
        a = uri(&alpha),
        gone = uri(&gone),
        home = uri(&fixture.home)
    );
    let code = fixture.support.join("Code");
    put(&code.join("User").join("globalStorage").join("storage.json"), &storage);
    put(&code.join("User").join("settings.json"), &format!(r#"{{ "folder": "{}" }}"#, uri(&secret)));
    put(&code.join("User").join("globalStorage").join("state.vscdb"), &uri(&secret));
    // Two products of JetBrains, the older one first on the disk; the newer one is looked at first. Another file of a product names a folder that must not be read either.
    let jetbrains = fixture.support.join("JetBrains");
    put(&jetbrains.join("IntelliJIdea2023.3").join("options").join("recentProjects.xml"), &projects(&format!(r#"<entry key="{}"/>"#, alpha.display())));
    put(&jetbrains.join("PyCharm2024.1").join("options").join("recentProjects.xml"), &projects(&format!(r#"<entry key="{}"/>"#, beta.display())));
    put(&jetbrains.join("PyCharm2024.1").join("options").join("ide.general.xml"), &format!(r#"<entry key="{}"/>"#, secret.display()));
    put(&jetbrains.join("consent").join("accepted"), &format!(r#"<entry key="{}"/>"#, secret.display()));
    let listed = read(&fixture.support, &fixture.home);
    let said: Vec<(&str, &str)> = listed.iter().map(|one| (one.editor.name(), one.path.rsplit('/').next().unwrap_or(""))).collect();
    assert_eq!(said, [("VS Code", "alpha"), ("VS Code", "gone"), ("VS Code", "home"), ("JetBrains", "beta"), ("JetBrains", "alpha")], "{listed:?}");
    let rows = read_under(&fixture.support, &fixture.home);
    assert_eq!(rows.iter().map(|row| (row.name.as_str(), row.editor)).collect::<Vec<_>>(), [("alpha", Some("VS Code")), ("beta", Some("JetBrains"))], "the folder that is gone, the home folder and the second listing of alpha are not rows");
    assert!(rows.iter().all(|row| row.agent.is_none() && row.ago.is_empty()), "no agent worked there, and no list says when");
}

#[cfg(unix)]
#[test]
fn a_list_that_is_a_link_or_too_large_is_not_read() {
    let fixture = fixture("editors-odd-lists");
    let alpha = fixture.work.join("alpha");
    std::fs::create_dir_all(&alpha).unwrap();
    let whole = format!(r#"{{ "backupWorkspaces": {{ "folders": [ {{ "folderUri": "{}" }} ] }} }}"#, uri(&alpha));
    // A link to a good list: not followed.
    let real = fixture.work.join("elsewhere.json");
    put(&real, &whole);
    let storage = |editor: &str| fixture.support.join(editor).join("User").join("globalStorage").join("storage.json");
    std::fs::create_dir_all(storage("Code").parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&real, storage("Code")).unwrap();
    // A list of more than the most that is read: not a list.
    let big = format!("{whole}{}", " ".repeat((4 << 20) + 1));
    put(&storage("VSCodium"), &big);
    // A good list for Cursor, so that the read is shown to work where it should.
    put(&storage("Cursor"), &whole);
    let listed = read(&fixture.support, &fixture.home);
    assert_eq!(listed.iter().map(|one| one.editor.name()).collect::<Vec<_>>(), ["Cursor"], "{listed:?}");
}

#[cfg(unix)]
#[test]
fn with_no_editor_installed_the_read_is_empty_and_makes_nothing() {
    let fixture = fixture("editors-none");
    assert!(read(&fixture.support, &fixture.home).is_empty());
    assert!(read_under(&fixture.support, &fixture.home).is_empty());
    assert!(!fixture.support.join("Code").exists() && !fixture.support.join("JetBrains").exists(), "nothing is made where an editor is not");
    assert!(read_under(&fixture.support.join("not-there"), &fixture.home).is_empty());
}

#[cfg(unix)]
#[test]
fn a_file_named_where_a_product_folder_of_jetbrains_should_be_gives_nothing() {
    let fixture = fixture("editors-jetbrains-odd");
    put(&fixture.support.join("JetBrains").join("PyCharm2024.1"), "a plain file where a folder should be");
    assert!(read(&fixture.support, &fixture.home).is_empty());
}

#[cfg(unix)]
#[test]
fn at_most_the_newest_twelve_products_of_jetbrains_are_looked_through() {
    let fixture = fixture("editors-jetbrains-many");
    for version in 0..15 {
        let name = format!("IntelliJIdea20{:02}.1", 10 + version);
        put(&fixture.support.join("JetBrains").join(&name).join("options").join("recentProjects.xml"), &projects(&format!(r#"<entry key="/work/{name}"/>"#)));
    }
    let listed = read(&fixture.support, &fixture.home);
    assert_eq!(listed.len(), 12);
    assert!(listed[0].path.ends_with("IntelliJIdea2024.1"), "the newest first: {:?}", listed[0]);
}

#[test]
fn the_folder_of_the_data_of_editors_is_known_for_a_mac_and_for_windows_and_for_no_other() {
    let home = Path::new("/Users/me");
    let support = support_dir(home);
    if cfg!(target_os = "macos") {
        assert_eq!(support, Some(PathBuf::from("/Users/me/Library/Application Support")));
    } else if !cfg!(windows) {
        assert_eq!(support, None, "a system whose folders are not known gets none");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn a_folder_of_the_disk_of_this_mac_is_local_and_one_that_is_not_there_is_not() {
    let fixture = fixture("editors-local");
    let rows = read_under_listing(&fixture, &[&fixture.work]);
    assert_eq!(rows, ["work"], "the disk of a scratch folder is a local one");
    assert!(read_under_listing(&fixture, &[&fixture.work.join("not-there")]).is_empty());
}

#[cfg(target_os = "macos")]
#[test]
fn a_link_to_the_disk_or_home_is_not_a_project_but_a_link_to_a_project_still_works() {
    let fixture = fixture("editors-alias");
    let (disk, home, app) = (fixture.work.join("disk"), fixture.work.join("home"), fixture.work.join("app"));
    std::os::unix::fs::symlink("/", &disk).unwrap();
    std::os::unix::fs::symlink(&fixture.home, &home).unwrap();
    std::os::unix::fs::symlink(&fixture.work, &app).unwrap();
    assert_eq!(read_under_listing(&fixture, &[&disk, &home, &app, &fixture.work]), ["app"]);
}

/// The rows that the read makes of a list that names `folders`, written as the storage of VS Code.
#[cfg(target_os = "macos")]
fn read_under_listing(fixture: &Fixture, folders: &[&Path]) -> Vec<String> {
    let entries: Vec<String> = folders.iter().map(|folder| format!(r#"{{ "folderUri": "{}" }}"#, uri(folder))).collect();
    put(&fixture.support.join("Code").join("User").join("globalStorage").join("storage.json"), &format!(r#"{{ "backupWorkspaces": {{ "folders": [{}] }} }}"#, entries.join(",")));
    read_under(&fixture.support, &fixture.home).into_iter().map(|row| row.name).collect()
}

#[cfg(unix)]
#[test]
fn trial_scratch_does_not_displace_a_project_from_an_editor() {
    let scratch = "/Users/me/.cursio-trial-window/home/scratch";
    let project = "/Users/me/work/scratch";
    let list = [listed(Editor::Cursor, &format!("{scratch}-link")), listed(Editor::Cursor, project)];
    let found = rows(&list, None, |_| true, real, 1);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].path, Path::new(project));
}
