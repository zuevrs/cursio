//! What a link, a page or an agent's Markdown can make the window start (`fix102_security_inbound`, s6). The claims are about EVERY place in
//! `src/`, so the text of the files is read and not the program run: a new view of Markdown, or a new call that hands an address to the
//! system, fails here until a person has read it and given it a row.

use crate::inbound_doors_tests::code;

/// How many of the lines after `lines[at]` (and itself) are looked at for what a handler does.
const REACH: usize = 3;

#[test]
fn every_view_of_markdown_is_told_what_a_click_on_its_links_does() {
    let (mut views, mut lacking) = (0, Vec::new());
    let mut door = String::new();
    for (rel, lines) in code() {
        if rel == "src/chat_ui/view_links.rs" {
            door = lines.join("\n");
        }
        // Mended to the new fact (b3389, rule 8): the file page keeps the state of its view (`TextViewState::markdown`) so that the list of headings beside it can ask the view to show a line, and
        // draws it with `TextView::new(&state)`; that is a view of Markdown as much as `TextView::markdown(` is, and its handler of a click on a link is read the same way.
        // Mended to the new fact: the find that lights the words of an answer (`chat_ui/find_lights.rs`) draws its view from a state of its own, `set(TextView::new(&state))`, and the closure `set`
        // of the one place that builds a `LitView` (`code_blocks.rs`) is what puts a handler on it, the very closure that `TextView::markdown(` is given when nothing is lit. That line is no
        // view of its own and has no handler to read; of the file that builds a `LitView` (`lit`) the lint asks that its handler of a click on a link is shut.
        let drawn = lines
            .iter()
            .filter(|line| (line.contains("TextView::markdown(") || line.contains("TextView::new(")) && !line.contains("set(TextView::new("))
            .count();
        let lit = lines.iter().filter(|line| line.contains("LitView {") && line.contains("set:")).count();
        if drawn == 0 && lit == 0 {
            continue;
        }
        views += drawn + lit;
        let handlers: Vec<usize> = lines.iter().enumerate().filter(|(_, line)| line.contains(".on_link_click(")).map(|(at, _)| at).collect();
        // Mended to the new fact (b2674): a link of the Thread asks the setting `Web links` before it is opened, and `view_links::follow` is the Thread's one door that does: it
        // hands what is not for Cursio's own Browser (a web address, and the setting says Cursio) to `links::clicked`. A handler that calls it is as shut as one that calls `clicked`
        // itself; the assertion after the loop reads that the door still ends in `clicked`.
        // Mended to the new fact (b3266): a press on a link of the words of the Thread first asks `Open external link?` (`link_ask::press`) and the answer `Open Link` goes through the same door
        // (`ChatView::open_link`), so a handler that calls `link_ask::press` is as shut as one that calls `view_links::follow`.
        let shut = handlers
            .iter()
            .filter(|at| {
                let reach = lines[**at..(**at + REACH).min(lines.len())].join("\n");
                reach.contains("links::clicked(") || reach.contains("view_links::follow(") || reach.contains("link_ask::press(")
            })
            .count();
        if handlers.len() < drawn || shut < handlers.len() || (lit > 0 && shut == 0) {
            lacking.push(format!(
                "{rel}: {drawn} views of Markdown and {lit} lit ones, {} handlers of a click, {shut} of them by `links::clicked`",
                handlers.len()
            ));
        }
    }
    // The count is what keeps this from passing on a file that it no longer reads: the Thread's two, the Thought's, the file page, the
    // settings' words and the Tern surface's.
    assert!(views >= 5, "only {views} views of Markdown were found: the lint no longer reads them");
    assert!(
        lacking.is_empty(),
        "a link in these is opened by the library with ANY scheme (a click on `shortcuts://`, `smb://` or a `file:` link to an app starts it), \
         because no `.on_link_click(|url, _, _, cx| crate::links::clicked(url, cx))` is on the view:\n{}",
        lacking.join("\n")
    );
    assert!(
        door.matches("links::clicked(").count() >= 2 && door.contains("links::goes_to_cursio("),
        "the Thread's door for a link (`chat_ui/view_links.rs`) no longer asks `links::goes_to_cursio` or no longer ends in `links::clicked`, which is what makes a click on its links safe"
    );
}

/// Every place that hands an address or a file to the system, outside the tests, with how many times and where the address comes from.
/// `links::open` shows a file of this Mac in Finder and never runs it, but it opens ANY other address, so what is given to it is checked at
/// the door that gives it (the third column) or is a fixed address.
const OPEN_DOORS: [(&str, usize, &str); 19] = [
    // The button of the note of a folder that macOS keeps from the app (`Open System Settings`) opens the pane of Files & Folders, whose address is the program's own and fixed.
    ("src/chat_ui/notes/closed_folder.rs", 1, "a pane of System Settings: `screen::FILES_AND_FOLDERS_PANE`, a fixed address of the system's own pane"),
    // A deliberate change of `t4` (`build98_g2_threads_small_hands`): a press on the picture of an ask or of a tool's card looks at the picture in
    // the window's own sheet (`PictureViewer`) and no longer hands its address to `links::open`; the two rows that said so are gone.
    // Mended in r141 to the new fact: the twelve rows of main and the one row that `t3` of `build97` brought (`Open this page in your browser`), 13.
    // Mended in r152 to the new fact: `build122` brought the one row of `Find an agent` (the `Homepage` of a row of the official list), 14.
    // Mended in r206 to the new fact: `build172` brought the one row of the empty Customize list (the `Documentation` button), 15.
    // Mended in b2674 to the new fact: the two rows of `src/chat_ui/rich.rs` (the page of a fetch, whose address `tools::page` takes only as http or https, and a place that a search of
    // the web found, which `tools::web_hits` keeps only as an address that `chat_tools::is_web_address` takes) are gone with their calls. A press on them, as on every link, chip and
    // picture address of the Thread, is `view_links::follow`: it asks the setting `Web links` and gives what is not for Cursio's own Browser to `links::clicked`, the door that
    // lets through a web or mail address and a file that is there and nothing else (`every_view_of_markdown_is_told_what_a_click_on_its_links_does` reads that the door is there).
    // Mended to the new fact where the two batches met (b2608 over b2674): the page of macOS permissions adds its row and the two calls of `rich.rs` are gone, so 17.
    ("src/guide.rs", 2, "the guide: the repository's page and a file of the program's own"),
    ("src/links.rs", 1, "the one place that calls the library's `open_url`, after the file of this Mac is shown instead"),
    // Mended to the new fact (the sound and keys settings pack): the card `Help and feedback` of About has a row whose `Open` hands `links::open` the page where a fault is told, `https://github.com/<repository>/issues/new/choose`;
    // the repository is the program's own (`guide::REPO`, or the one that the build says), never a word that a person typed, and `links::open` is the door that lets only a web or mail address through. 18.
    ("src/settings_ui/about_links.rs", 1, "`Send feedback`: the issue page of the project, built from the program's own repository name (`guide::REPO` or the build's)"),
    // Mended to the new fact (the calm More of an agent's page): the page of one agent has `Open homepage` in the row of the homepage and the command of the section More, the only one: the call
    // that stood in the page's own file went with the old drawing.
    ("src/settings_ui/agent_page/more.rs", 1, "the homepage of an agent: a fixed address of the program's own table"),
    // Mended in r258 to the new fact: the Browser card of Settings has `Install Chrome` in its status row (a second call, in `browser_view.rs`, is the same button in the empty block).
    ("src/settings_ui/browser_card.rs", 1, "`Install Chrome`: `browser::CHROME_PAGE`, a fixed https address of the program's own"),
    (
        "src/settings_ui/catalogue_page/find.rs",
        1,
        "`Find an agent`, the `Homepage` of a row of the official list: only an address that `acp_registry::parse::is_page` keeps (https, a plain host, no name or secret before it)",
    ),
    ("src/settings_ui/computers.rs", 1, "`forward::link`: the address of this Mac's own end of a forward, made of its port"),
    (
        "src/settings_ui/customize/empty.rs",
        1,
        "the `Documentation` button of an empty list of subagents or plugins: one of two fixed https addresses of the program's own (`DOCS_SUBAGENTS`, `DOCS_PLUGINS`)",
    ),
    // Mended to the new fact (build261, r259): the choice of the editor, in Settings, when no editor is installed.
    (
        "src/settings_ui/editor_row.rs",
        1,
        "`Get Cursor` of the Editor row when no editor is installed: `Editor::download`, a fixed https address of the editor's own site from the table of `src/editor/table.rs`",
    ),
    // Mended to the new fact (b2608): the page of macOS permissions opens the pane of System Settings that a row names, and `open` is given only the addresses below.
    // Mended to the new fact (a pane that this macOS has not is followed by System Settings itself, at every door): this file is the one opener of a pane of System Settings, and holds three calls,
    // `open_address` (a pane, asked of the system) and `hand_over` (the same, and System Settings itself, `SETTINGS_ROOT`, which only `links::open` takes). The button of the Tools page (`allow_screen`, which
    // called `links::open`) and the strip of a spoken conversation and its gear (`call_open_access`, `SoundSettings`, which called `links::open_told`) go through it now: their rows are gone, and the
    // gear's, which was never listed, is not missing any more.
    (
        "src/settings_ui/permissions_page.rs",
        3,
        "a pane of System Settings, or System Settings itself where the pane is not there: one of the fixed addresses of the system's own panes (`screen::Need::pane_address`, `MICROPHONE_PANE`, `SPEECH_PANE`, `NOTIFICATIONS_PANE`, `SOUND_PANE`, `KEYBOARD_PANE`; for a spoken conversation `voice::call::mac_pane` and `voice::call::windows_pane`; on a PC the pages of the Settings of Windows that `voice::call` names, `WINDOWS_SOUND_PANE` and the like), or `SETTINGS_ROOT`",
    ),
    // Mended to the new fact (the Updates page): the `Update` button of Cursio's own row went from About (`about_page.rs`, whose row is gone) to the page of Updates. It opens the page that the
    // update feed named for the newer version, which `about_newer` gives only while the switch that checks for updates is on: the same address About gave, in the one place that gives it now.
    ("src/settings_ui/updates_page.rs", 1, "the page of a newer version, from the update feed (s7 reads what the feed can say)"),
    // Mended to the new fact (build186, l1): the press on a link of a terminal moved from `src/view.rs` to `src/view/app_link.rs`, which gives the address to `links::open` in
    // two places, and `links::link_at` also finds a link to another program: `links::apps::door` says whether it opens, asks (the card) or is left alone.
    (
        "src/view/app_link.rs",
        2,
        "the link under the click in a terminal: `links::apps::door` lets the web and a file that is there through, asks about a program's scheme (or opens it when the setting says Always or the kind is trusted) and refuses `javascript:` and the rest that are never opened",
    ),
    (
        "src/workspace/browser_view.rs",
        2,
        "`Open this page in your browser`: the page that the block shows, and only an address that `external_page` takes (https:// or http:// with a host); and `Install Chrome` of the block that has no browser to show: `browser::CHROME_PAGE`, a fixed https address of the program's own",
    ),
    ("src/workspace/ship.rs", 1, "`ship_open_url`: only an address that begins with https:// or http://"),
    ("src/workspace/tab_facts.rs", 1, "`http://localhost:` and a port number that the program listens on"),
    ("src/workspace/update_notice.rs", 1, "the page of the update's notice, from the update feed (s7 reads what the feed can say)"),
    ("src/workspace/update_window.rs", 1, "`Open download page` of the card of an update that stopped: the page of the release of the version that stopped (`download::by_hand_page`, built from the repository of the update feed and a version tag)"),
    ("src/workspace/whats_new.rs", 2, "the page of a card of what is new and the release's page, from the update feed (s7)"),
];

#[test]
fn every_call_that_hands_an_address_to_the_system_is_named_with_where_the_address_comes_from() {
    let mut found: Vec<(String, usize)> = Vec::new();
    for (rel, lines) in code() {
        // `clicked` is the door of every link of Markdown and is counted where it is called, which is a view of Markdown (the lint above).
        // Mended to the new fact (b3397): `links::open_told` is `links::open` that says whether the address was handed over, and a place that calls it is a door as one that calls `open` is.
        let calls: usize = lines.iter().map(|line| line.matches("links::open(").count() + line.matches("links::open_told(").count() + line.matches("cx.open_url(").count()).sum();
        if calls > 0 {
            found.push((rel, calls));
        }
    }
    found.sort();
    let listed: Vec<(String, usize)> = OPEN_DOORS.iter().map(|(rel, calls, _)| (rel.to_string(), *calls)).collect();
    assert_eq!(
        found, listed,
        "a place that opens an address is new, gone or has another count: read what it is given, and name it in `OPEN_DOORS` with where that comes from"
    );
}

#[test]
fn a_window_has_no_client_for_the_network_so_a_picture_in_an_answer_is_never_fetched() {
    // The library draws an image at a web address by asking the window's HTTP client, and the one that an application starts with refuses
    // every request (`NullHttpClient`). The Thread's own pictures take only a file or `data:` (`pictures::prose_of`), and the rest are left to
    // the library, which therefore draws nothing: a markdown image never makes this computer fetch something. That holds as long as nobody
    // gives the application a client of its own.
    for (rel, lines) in code() {
        for line in lines {
            assert!(
                !line.contains("with_http_client(") && !line.contains("set_http_client("),
                "{rel}: the window is given an HTTP client, so an image in an answer or in a file of a project would be fetched on sight: {line}"
            );
        }
    }
}

#[cfg(feature = "gui")]
mod clicks {
    #[cfg(unix)]
    use std::fs;

    #[cfg(unix)]
    #[test]
    fn a_click_opens_a_web_or_mail_address_and_a_file_that_is_there_and_nothing_else() {
        for refused in [
            "shortcuts://run-shortcut?name=anything",
            "smb://host/share",
            "afp://host/share",
            "vnc://host",
            "ssh://host",
            "vscode://file/etc/passwd",
            "x-apple.systempreferences:com.apple.preference.security",
            "facetime://+10000000000",
            "tel:+10000000000",
            "javascript:alert(1)",
            "data:text/html,<script>alert(1)</script>",
            "cursio://anything",
            // What a README links to inside itself or to a file beside it is no address for the system: nothing is started.
            "docs/page.md",
            "../README.md",
            "./run.command",
            "#a-heading",
            "/etc/passwd",
            "~/run.command",
            "file://evil.example.com/etc/hosts",
            "file:///no/such/file/anywhere.command",
            "https:",
            "mailto:",
            "",
        ] {
            assert!(!crate::links::click_opens(refused), "{refused:?} would be handed to the system by a click");
        }
        for opened in ["https://a.b/c?d=e#f", "http://localhost:3000/", "mailto:a@b.c", "ftp://a.b/x", "HTTPS://A.B"] {
            assert!(crate::links::click_opens(opened), "{opened:?}");
        }
        // A file that is there is shown in Finder by `open` and never run; the check is that it is there, on this Mac.
        let dir = crate::testkit::scratch::Scratch::new("page-doors-click");
        let file = dir.create().join("a script.command");
        fs::write(&file, "#!/bin/sh\n").unwrap();
        assert!(crate::links::click_opens(&format!("file://{}", file.display().to_string().replace(' ', "%20"))));
    }
}
