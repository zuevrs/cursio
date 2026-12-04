//! What `bundle.sh` writes into Info.plist so that Finder and the Dock can hand a folder to the app (build84, c4). Finder's own menu cannot
//! be driven by a script, so what is pinned here is the text that the system reads and the method that answers it.

// ---- what bundle.sh writes ---------------------------------------------------------------------------------------------------------------

const BUNDLE: &str = include_str!("../../bundle.sh");
const SERVICES: &str = include_str!("../services.rs");

/// What `bundle.sh` writes as `Info.plist`: the lines between `<<PLIST` and the line `PLIST`.
fn plist() -> String {
    let start = BUNDLE.find("<<PLIST\n").expect("bundle.sh writes an Info.plist") + "<<PLIST\n".len();
    let end = start + BUNDLE[start..].find("\nPLIST\n").expect("the plist ends with a line PLIST");
    BUNDLE[start..end].to_string()
}

/// A text with each run of white space made one space and none left between two tags, so that a test says an entry on one line.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").replace("> <", "><")
}

/// Whether every tag of `xml` is closed by its own end, in order. A tag like `<true/>`, the `<?xml ...?>` line and the `<!DOCTYPE ...>` line
/// have none.
fn balanced(xml: &str) -> Result<(), String> {
    let mut open: Vec<String> = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find('<') {
        let end = rest[start..].find('>').map(|at| start + at).ok_or("a tag that never ends")?;
        let tag = &rest[start + 1..end];
        rest = &rest[end + 1..];
        if tag.starts_with('?') || tag.starts_with('!') || tag.ends_with('/') {
            continue;
        }
        match tag.strip_prefix('/') {
            Some(name) => {
                if open.pop().as_deref() != Some(name) {
                    return Err(format!("</{name}> ends what is not open"));
                }
            }
            None => open.push(tag.split_whitespace().next().unwrap_or("").to_string()),
        }
    }
    if open.is_empty() { Ok(()) } else { Err(format!("never ended: {open:?}")) }
}

#[test]
fn the_check_of_the_plist_sees_a_tag_that_is_not_closed() {
    assert_eq!(balanced("<dict><key>a</key><true/></dict>"), Ok(()));
    assert!(balanced("<dict><array></dict>").is_err());
    assert!(balanced("<dict><key>a</key>").is_err());
    assert!(balanced("</dict>").is_err());
}

/// The three entries of the Services menu, as the plist writes them: Finder's Open in Cursio for a folder, Ask the agent in Cursio for words that were selected anywhere, and
/// Attach to a Cursio Thread for files (b2582). Each is (what the menu says, the message the app answers, the line that tells what is sent to it).
const SERVICE_ENTRIES: [(&str, &str, &str); 3] = [
    ("Open in Cursio", "openInCursio", "<key>NSSendFileTypes</key><array><string>public.folder</string></array>"),
    (
        "Ask the agent in Cursio",
        "askInCursio",
        "<key>NSSendTypes</key><array><string>public.utf8-plain-text</string><string>NSStringPboardType</string></array>",
    ),
    ("Attach to a Cursio Thread", "attachToCursio", "<key>NSSendFileTypes</key><array><string>public.data</string></array>"),
];

#[cfg(target_os = "macos")]
#[test]
fn the_plist_names_the_old_type_of_text_that_the_answer_for_words_reads() {
    assert!(flat(&plist()).contains(&format!("<string>{}</string>", crate::open_door::OLD_TEXT_TYPE)));
}

#[test]
fn the_plist_offers_open_in_cursio_for_folders_and_the_two_services_for_words_and_files() {
    let plist = flat(&plist());
    // Mended to the new fact (b2582): the array held the one entry of Open in Cursio and holds three now, each pinned whole and in this order.
    let mut services = String::from("<key>NSServices</key><array>");
    for (menu, message, sends) in SERVICE_ENTRIES {
        services.push_str(&format!(
            "<dict><key>NSMenuItem</key><dict><key>default</key><string>{menu}</string></dict>\
             <key>NSMessage</key><string>{message}</string>\
             <key>NSPortName</key><string>Cursio</string>{sends}</dict>"
        ));
    }
    services.push_str("</array>");
    assert!(plist.contains(&services), "the entries of the services are not in the plist as they are pinned: {plist}");
}

#[test]
fn the_service_is_answered_under_the_name_that_the_plist_gives() {
    // The port of a service is the name of the app, and the message is the method of the object that the app gives as its services provider.
    let plist = flat(&plist());
    assert!(plist.contains("<key>CFBundleName</key><string>Cursio</string>"), "{plist}");
    assert!(plist.contains("<key>NSPortName</key><string>Cursio</string>"), "{plist}");
    for (_, message, _) in SERVICE_ENTRIES {
        assert!(SERVICES.contains(&format!("method({message}:userData:error:)")), "services.rs does not answer the message `{message}` that the plist names");
    }
}

#[test]
fn a_folder_dropped_on_the_dock_icon_is_a_document_that_the_app_may_view() {
    let plist = flat(&plist());
    let types = "<key>CFBundleDocumentTypes</key><array><dict>\
                 <key>CFBundleTypeName</key><string>Folder</string>\
                 <key>CFBundleTypeRole</key><string>Viewer</string>\
                 <key>LSHandlerRank</key><string>Alternate</string>\
                 <key>LSItemContentTypes</key><array><string>public.folder</string></array>\
                 </dict></array>";
    assert!(plist.contains(types), "the document type of a folder is not in the plist as it is pinned: {plist}");
}

#[test]
fn the_plist_gives_the_app_the_scheme_that_a_link_to_a_setting_begins_with() {
    // A link copied from the settings (`cursio://settings/terminal/line-height`) opens the window from any program that shows it, once the system knows who answers `cursio`.
    let plist = flat(&plist());
    // Mended to the new fact (b3637 and b3477 wrote the same block): the URL type is named by the app's identity and says the app Views what it is given, as `bundle.sh` has it.
    let scheme = "<key>CFBundleURLTypes</key><array><dict>\
                  <key>CFBundleURLName</key><string>dev.cursio.terminal</string>\
                  <key>CFBundleTypeRole</key><string>Viewer</string>\
                  <key>CFBundleURLSchemes</key><array><string>cursio</string></array>\
                  </dict></array>";
    assert!(plist.contains(scheme), "the scheme of a link is not in the plist as it is pinned: {plist}");
}

#[test]
fn the_plist_is_well_formed_and_the_shell_fills_in_only_what_it_should() {
    let text = plist();
    // The heredoc is not quoted: a dollar sign, a backquote or a backslash in it belongs to the shell. Only the two names that bundle.sh
    // sets are meant.
    for (at, _) in text.match_indices('$') {
        let after = &text[at + 1..];
        assert!(after.starts_with("icon_name") || after.starts_with("version"), "the shell would fill in: {}", &text[at..text.len().min(at + 24)]);
    }
    assert!(!text.contains('`') && !text.contains('\\'), "a backquote or a backslash in the plist is the shell's");
    let filled = text.replace("$icon_name", "<key>CFBundleIconName</key><string>AppIcon</string>").replace("$version", "0.1.0");
    assert_eq!(balanced(&filled), Ok(()));
}

/// The code that the bundle lists for a language of the window. A match with no other arm: a language that the window learns stops this file from compiling until the plist is told.
fn bundle_code(lang: crate::i18n::Lang) -> &'static str {
    match lang {
        crate::i18n::Lang::En => "en",
        crate::i18n::Lang::Ru => "ru",
    }
}

#[test]
fn the_plist_lists_the_languages_that_the_window_speaks_so_that_the_dialogs_of_the_system_speak_them_too() {
    use crate::config::Language;
    use crate::i18n::{self, Lang};
    // The window has its own words for all it draws; the open panel and the permission asks are the system's, and it picks their language from the list of the bundle.
    let plist = flat(&plist());
    let head = "<key>CFBundleLocalizations</key><array>";
    let start = plist.find(head).expect("bundle.sh lists the languages of the bundle") + head.len();
    let list = &plist[start..start + plist[start..].find("</array>").expect("the list ends")];
    let listed: Vec<&str> = list.split("</string>").filter_map(|entry| entry.strip_prefix("<string>")).collect();
    let spoken: Vec<&str> = [Lang::En, Lang::Ru].into_iter().map(bundle_code).collect();
    assert_eq!(listed, spoken, "the languages of Info.plist are those of `i18n::Lang`, English first");
    // Each code names the language that the window reads it as, so a code that the window does not know cannot be listed.
    for (code, lang) in listed.iter().zip([Lang::En, Lang::Ru]) {
        assert_eq!(i18n::decide(Language::Auto, &[code.to_string()], false), lang, "{code}");
    }
    assert!(plist.contains("<key>CFBundleDevelopmentRegion</key><string>en</string>"), "the language that the code is written in comes first: {plist}");
}
