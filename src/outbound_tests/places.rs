//! `t3` of the audit: what Cursio keeps, in which modes and in which places.
//!
//! The census itself (every place that a file or a folder is made, and in what mode) is in the report of the pack. What is pinned here are
//! the facts that a later change could break without a red anywhere: a socket that carries what the person typed is spoken to only when it
//! is the person's own, in a folder that is the person's alone; the program has a home even when the environment has none; and the temporary
//! folder, which is anyone's where `TMPDIR` names `/tmp`, is used in the places that were looked at and in no other.

#[cfg(unix)]
use std::io::BufRead as _;
#[cfg(unix)]
use std::io::{BufReader, Write as _};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;
#[cfg(unix)]
use crate::testkit::os_socket::Listener as UnixListener;
use std::path::PathBuf;
#[cfg(unix)]
use std::path::Path;
#[cfg(unix)]
use std::time::Duration;

#[cfg(unix)]
use crate::codex_bridge::send_steer_via_socket;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;

/// A folder of one test's own under `/tmp`, with a name that is short: the path of a socket is cut at about a hundred bytes by the system,
/// and the temporary folder of a Mac is half of that already (`$TMPDIR` is under `/var/folders`). It is the person's alone, and is taken away
/// with the test.
#[cfg(unix)]
struct Short(PathBuf);

#[cfg(unix)]
impl Short {
    #[cfg(unix)]
    fn new(tag: &str) -> Short {
        #[cfg(unix)]
        use std::os::unix::fs::DirBuilderExt as _;
        static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let path = PathBuf::from("/tmp").join(format!("ob{tag}-{}-{}", std::process::id(), MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        std::fs::DirBuilder::new().mode(0o700).create(&path).expect("a short folder in /tmp");
        Short(path)
    }
}

#[cfg(unix)]
impl std::ops::Deref for Short {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

#[cfg(unix)]
impl Drop for Short {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(unix)]
fn mode_of(path: &Path) -> u32 {
    std::fs::symlink_metadata(path).unwrap().permissions().mode() & 0o7777
}

/// A listener at `socket` that answers one line with `reply` and gives the line it was told (None when nobody came within a moment).
#[cfg(unix)]
fn answering_once(socket: &Path, reply: &'static str) -> std::thread::JoinHandle<Option<String>> {
    let listener = UnixListener::bind(socket).expect("a socket can be made in a test's folder");
    listener.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let until = std::time::Instant::now() + crate::testkit::slack_for(Duration::from_millis(600));
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(false).unwrap();
                    let mut told = String::new();
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    reader.read_line(&mut told).ok()?;
                    let mut stream = stream;
                    let _ = writeln!(stream, "{reply}");
                    return Some(told.trim().to_string());
                }
                Err(_) if std::time::Instant::now() < until => std::thread::sleep(Duration::from_millis(5)),
                Err(_) => return None,
            }
        }
    })
}

#[cfg(unix)]
const LINE: &str = r#"{"jsonrpc":"2.0","id":9,"method":"turn/steer","params":{"input":[{"type":"text","text":"what the person typed"}]}}"#;

/// The side channel of a relay carries what the person types to steer the agent. Its name is the number of a process and a count: anyone
/// can work it out, and `/tmp` is anyone's, so a socket that another account made first, in a place that they can write in, must not be
/// the one that the line goes to.
#[cfg(unix)]
#[test]
fn a_steering_line_is_not_sent_to_a_socket_in_a_folder_that_others_can_write_in() {
    let root = Short::new("a");
    let shared = root.join("shared");
    std::fs::create_dir(&shared).unwrap();
    std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o1777)).unwrap();
    let socket = shared.join("s-1.sock");
    let listener = answering_once(&socket, r#"{"id":9,"result":{}}"#);
    let reply = send_steer_via_socket(&socket, LINE);
    assert_eq!(reply, None, "a socket in a folder that others can write in is not spoken to");
    assert_eq!(listener.join().unwrap(), None, "and nothing was told to whoever listens there");
}

#[cfg(unix)]
#[test]
fn a_steering_line_goes_to_a_socket_that_is_the_persons_own_in_a_folder_that_is_theirs_alone() {
    let root = Short::new("b");
    let folder = root.join("own");
    crate::atomic_file::private_folder(&folder).unwrap();
    let socket = folder.join("1-1.sock");
    let listener = answering_once(&socket, r#"{"id":9,"result":{"turnId":"t"}}"#);
    let reply = send_steer_via_socket(&socket, LINE).expect("the side channel of this user's own relay works");
    assert!(reply.contains("\"turnId\":\"t\""), "{reply}");
    assert_eq!(listener.join().unwrap().as_deref(), Some(LINE), "the whole line was told, once");
}

// The socket of a relay in a folder of the person's alone, what is not sent to another user's socket or to a folder that others can enter, and a
// folder that someone made first, are pinned where the code is (`codex_bridge::doors_tests`, `peer::tests`: fix102 s1 made the same mend first and
// its look at who is connected is the stronger).

// ---- a home that the environment does not give ------------------------------------------------------------------------

/// A program that is started with no `HOME` (cron, a harness that clears the environment) had `/tmp` for a home, and so read the
/// configuration, which names the programs that Cursio starts, from `/tmp/.config/cursio`, and kept its socket and its state in
/// `/tmp`: places that another account can fill. An empty `HOME` was the folder that the program ran in.
#[test]
fn a_program_with_no_home_in_its_environment_has_the_home_of_the_password_file_and_never_the_shared_folder() {
    use std::ffi::OsString;
    let given = crate::config::home_of(Some(OsString::from("/Users/someone")));
    assert_eq!(given, PathBuf::from("/Users/someone"), "a `HOME` that is set is the home");
    for none in [None, Some(OsString::new())] {
        let home = crate::config::home_of(none.clone());
        assert!(home.is_absolute(), "{none:?}: {home:?}");
        assert_ne!(home, PathBuf::from("/tmp"), "{none:?}: the shared folder is no one's home");
        assert!(!home.starts_with("/tmp"), "{none:?}: {home:?}");
        assert!(!home.as_os_str().is_empty(), "{none:?}: an empty home is the folder that the program runs in");
    }
}

// ---- the temporary folder: where it is used -----------------------------------------------------------------------------

/// Every place in the product that names the temporary folder (`temp_dir()`) or `/tmp`, with the lines that do (the lines of tests are not
/// counted), and why each is safe. The temporary folder of a Mac is the person's own, but `TMPDIR` may say `/tmp`, which is anyone's, and a
/// name that is made of a process number is a name that another account can make first. A NEW use is a reason to read this item again: it
/// takes a row, with the way that it keeps a folder or a file that someone else made from being the one that it writes in.
const TEMP_PLACES: &[(&str, usize, &str)] = &[
    // b449 moved the pictures of a Thread and the pasted ones out of the temporary folder, where the system tidied them, into the data folder: the row of
    // `acp/transcript.rs` is gone, `chat_ui.rs` keeps only its `@` mention, and `kept_pictures.rs` names the old folders.
    // build226: the sockets of the holders of warm adapters stand in `cursio-warm-UID`, in the temporary folder or, where a long TMPDIR leaves no room in a socket's address, under /tmp.
    ("acp/keeping.rs", 1, "the folder that the one-off conversation of `Delete…` and of a rename is started in when the folder of the session is gone (`current_dir`): nothing is made, written or taken away there by Cursio, and the agent is given no tool, file or terminal to use in it"),
    ("acp/warm.rs", 2, "the folder of the sockets of the holders of warm adapters (`socket_in`): peer::private_folder makes it the user's alone and refuses a link or another's folder, each socket is made by peer::bind_private, and a connection is asked who is on the other end (peer::same_user) before a byte of it is read"),
    ("acp/write.rs", 1, "the folder that an agent is asked in to write a commit or a pull request text: atomic_file::fresh_private_folder, new by mkdir 0700, taken away at the end"),
    ("browser/mod.rs", 1, "a picture of a page: a folder for the user's uid, looked at for its owner and its mode, and files made with create_new and 0600"),
    ("browser/viewer.rs", 1, "the diagnostic log that CURSIO_LOG=1 asks for: made 0600 through atomic_file::append_private"),
    ("chat.rs", 1, "what an @ mention read: written through chat_ui's keep_file, which refuses a folder that is not the user's alone"),
    ("chat_ui.rs", 1, "what an @ mention read: keep_file refuses a folder that is not the user's alone, and writes by create_new 0600"),
    ("checkpoint.rs", 1, "the folder that the ignore files of a checkpoint are put in: atomic_file::fresh_private_folder, new by mkdir 0700"),
    ("codex_bridge.rs", 3, "the folder of the side-channel sockets of the relays (peer::private_folder, then the owner of the socket is looked at by peer::own_socket), the same folder name under /tmp when a long TMPDIR leaves no room in a socket's address (steer_socket_in, fix107 s3: made and looked at in the same way), and Codex's own daemon folder, whose socket is looked at by check_socket"),
    // Words that were selected in a Terminal and quoted in a Thread: the words are a file among the temporary files (`chat.rs`, `chat_ui.rs`), and where they came from is a record kept apart from it.
    ("excerpt.rs", 1, "the folder of the records that say where quoted Terminal words came from (`records_dir`): `keep_record` makes it with atomic_file::private_folder, which is mkdir 0700 and refuses a link, a folder that is not the user's and one that the others can enter, before anything is written, and the quote is then refused with a line; each record is a file made by atomic_file::write_quick with 0600, whole or not at all, and one is read back only by the name of its own quote's file and is trusted for nothing: the lines are shown only where the same run is still in the pane"),
    ("gitops/probe.rs", 2, "the quarantine of a probe is made by mkdir 0700 and a taken name is skipped; the sweep takes away only what it made"),
    ("kept_pictures.rs", 2, "the two folders that held the pasted pictures and the pictures of a Thread before they moved into the data folder: only named, so that a message from before still knows its picture and a picture there can still be read; nothing is made, written or taken away in them (the files are kept in the data folder, and keep_picture refuses a folder that is not the user's alone)"),
    // design39: the refresh sign of Codex's plan card starts one `codex app-server`; the folder it is started in is the temporary one, so that it finds no project of a person's.
    ("limits/codex_ask.rs", 1, "the folder that the one `codex app-server` of the refresh sign is started in (`current_dir`): nothing is made, written or taken away there by Cursio, and Cursio puts nothing of its own in the program's environment but the terminal's name, no colour and the PATH of the agents"),
    // The refresh sign of Antigravity's quotas starts one `agy -p /usage`, in the same temporary folder and with the same environment.
    ("limits/antigravity_ask.rs", 1, "the folder that the one `agy -p /usage` of the refresh sign is started in (`current_dir`): nothing is made, written or taken away there by Cursio, and Cursio puts nothing of its own in the program's environment but the terminal's name, no colour and the PATH of the agents"),
    ("mcp.rs", 1, "the picture that a tool takes: create_new 0600 (browser::save_shot_to), a link under the name is not followed"),
    // Quick Look of a web address downloads the page for the system's panel to show: the folder is made new for each page, as the others that are written in are.
    ("quicklook/fetch.rs", 1, "the folder that a page saved for Quick Look is put in: atomic_file::fresh_private_folder, new by mkdir 0700 where a taken name is skipped, and taken away when the next page is fetched"),
    // build322: the read of the models of an agent that no Thread has run (`models_probe`) runs in a folder of its own, as the text of a commit is asked for.
    ("models_probe.rs", 1, "the folder that a read of an agent's models runs in: atomic_file::fresh_private_folder, new by mkdir 0700 under the name that every list of sessions leaves out, taken away at the end of the read"),
    // b3508: the picture of a banner (the agent's tile) is a file that the system takes into its own keeping, so it is written where the system may read it.
    ("notify/picture.rs", 1, "the folder of the pictures of banners (`folder`): atomic_file::private_folder makes it 0700 and refuses a link, a folder that is not the user's and one that the others can enter, before anything is written; each file is made by atomic_file::write_quick with 0600 under a name of the process number and a count, and the sweep takes away only the files named `banner-*.png` of that folder"),
    // Mended to the new fact (the server's socket that a deep data folder moved): `runtime_dir` is the fifth use, the short root of `runtime_dir_in`.
    ("os_paths.rs", 5, "the one function (`temp_dir`) that gives the system's temporary folder to the rest of the program, which is a name and no more: it makes, writes and removes nothing, and the places that use it keep their own rows; and `script_dir` (two uses more: `/tmp` on a Unix, `temp_dir()` on Windows), the folder of the files that a SCRIPTED run writes when its script names none (`harness.rs`): the `/tmp` names that every script had, again a name and no more, and a file there is one that the script asked for; and `runtime_dir` (one use more: `/tmp` as the short root of `runtime_dir_in`), the folder of the server's socket and of the file that says it runs, which is the data folder itself unless that is too deep for the address of a socket: then it is `cursio-UID-HASH` under `/tmp` (the user's number and a hash of the data folder, the same for every program of this person), made by `peer::private_folder` with mkdir 0700, which looks at what stands there without following a link and refuses a link, a thing that is not a folder and another account's, and shuts one of this account's that others could enter, so that no other account can fill the place first"),
    // b2709: `cursio plugin check` runs the code of a folder in an engine of its own, which needs a place for its data and for the pictures that the code sends.
    ("plugin_check/luau.rs", 1, "the folder that the engine of a check keeps its data and the pictures of the code in: atomic_file::fresh_private_folder, new by mkdir 0700 where a taken name is skipped, taken away when the check ends"),
    // The start without plugins runs the same program again on a data folder of its own, which must not be one that someone else made first.
    ("recovery/safe.rs", 2, "the data folder of the start without plugins and the saved tabs (`start`, and `remove_own` when that window ends): `cursio-safe-PID-TIME` straight under the temporary folder, made by `peer::private_folder`, which is mkdir 0700, refuses a link, a thing that is no folder and another account's, and shuts one of this account's that others could enter, so a name that someone took first is never the folder that the window keeps its data in (on Windows it refuses a link and a thing that is no folder, and leaves who may enter to the profile that the temporary folder is under). The sweep of the next start takes away only a folder straight in the temporary folder whose whole name has the shape that `scratch_in` makes, never follows a link (a link is left, and so is what it names) and is a day old, and what cannot be removed is let go; the window's own end takes away only the folder that `is_scratch_of` says is one of these, in a window that was told by its environment that it is a safe start"),
    ("screen.rs", 1, "the default file of `cursio screen shot`, which runs only on a Mac, where the temporary folder is the person's own"),
    // The window control makes a picture of the window or of the screen for the agent that was lent it, on a Mac only.
    ("screen/attended_mac.rs", 1, "the folder of the pictures that a lease of the window control makes for the agent (`picture_dir`, `cursio-attended-PID`, a Mac only): before every picture `private_dir` makes it by mkdir 0700 and, where the name is taken (it may have been tidied away and made by someone else since), uses what stands there only if it is a plain folder of this user that no one else can open (`symlink_metadata`, a link is not followed), else the picture is refused with the words of it; the pictures are written only in it, no more than three are kept and the oldest go first, and every one is taken away when the lease is stopped, paused, taken back or over; a picture of a screen for an agent is made in the same folder for the moment it takes to read it back (`display_png`), and its file is taken away by a guard that removes it whenever it is dropped, so that none is kept"),
    ("sessions/one_off.rs", 1, "a test of a NAME only (whether a folder is a `cursio-write-PID-N` straight under the temporary folder, so that the lists of sessions leave a one-off out): it makes, opens and removes nothing; the sweep that does remove takes only a plain file of an agent's own folder, written since the question began, of the folder that acp/write.rs made new, with the mark in its first records"),
    ("sessions/persistent.rs", 1, "the folder that Cursor Agent's own tmux keeps its socket in, which is how the one program this runs (`tmux list-sessions`, nothing attached, nothing written) is told whose server to ask: it makes, writes and removes nothing there"),
    // b4036: ssh asks its questions of the window through a socket (`ssh_ask`), and the socket needs a place that no other account can fill.
    ("ssh_ask.rs", 1, "the place of the socket that ssh's questions come to the window on (`socket_place`, the temporary folder and then /tmp, where a Windows has the temporary folder alone): `private_folder` makes `cursio-ask-UID` by mkdir 0700, looks at what stands there without following a link and refuses a link, a thing that is not a folder and another account's, and shuts one of this account's that others could enter; the socket (`PID-N.sock`, a name that must fit in a socket's address) is shut to the account before anything connects, and a connection is served only with the ticket of an attempt that is still going. On Windows the folder is made by `peer::private_folder` there, which refuses a link and a thing that is no folder and leaves who may enter to the profile that the folder is under, and the name of the socket is a file that holds a key that a connection has to say first (`os_socket`)"),
    ("term_images/files.rs", 1, "the folders in which a picture that a program gave to the terminal (`t=t`) may be taken away once it was read: nothing is made or written there; a file goes only if its name says it was made for the terminal and its whole path, links followed, lies in a temporary folder, where the person can take away only their own files"),
    ("typeahead/rank.rs", 1, "a list of places that are not offered as a project, not a use"),
    ("workspace/carry_on/computer_tests/live.rs", 4, "test text: the folder that a stand-in pane says it stands in, written as a plain string that nobody makes, writes or removes"),
    ("workspace/carry_on/computer_tests/words_on_return.rs", 1, "test text: the folder that a stand-in Thread says it works in (the `cwd` of its `Hello`), written as a plain string that nobody makes, writes or removes"),
    ("workspace/editor_door.rs", 1, "the scrollback file of a pane: atomic_file::private_folder refuses a folder that is not the user's alone"),
    ("worktree.rs", 1, "the log of a setup that has no git folder: a random name made by create_new 0600 (private_log_in)"),
];

#[test]
fn the_temporary_folder_is_used_in_the_places_that_were_looked_at_and_in_no_other() {
    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for (rel, text) in super::programs::sources() {
        for line in text.lines() {
            let code = line.trim_start();
            if code.starts_with("//") {
                continue;
            }
            if code.contains("temp_dir()") || code.contains("\"/tmp") {
                *seen.entry(rel.clone()).or_default() += 1;
            }
        }
    }
    let table: std::collections::BTreeMap<&str, usize> = TEMP_PLACES.iter().map(|(file, count, _)| (*file, *count)).collect();
    let mut wrong = Vec::new();
    for (file, count) in &seen {
        match table.get(file.as_str()) {
            None => wrong.push(format!("{file}: {count} use(s) of the temporary folder, and no row in TEMP_PLACES says why they are safe")),
            Some(listed) if listed != count => wrong.push(format!("{file}: {count} use(s), and TEMP_PLACES lists {listed}")),
            Some(_) => {}
        }
    }
    for (file, count) in &table {
        if !seen.contains_key(*file) {
            wrong.push(format!("{file}: TEMP_PLACES lists {count} use(s) and there are none: take the row out"));
        }
    }
    assert!(wrong.is_empty(), "the places of the temporary folder have changed:\n{}", wrong.join("\n"));
}

/// The folder that `checkout-index -f` puts the ignore files of a checkpoint into was `cursio-ignore-PID-N` in the temporary folder, taken away
/// and made again by name: a folder or a link that another account had made under that name first was the one that was used. It is made new
/// now, by `mkdir` with mode 0700 (`atomic_file::fresh_private_folder`, whose own tests lay taken names in its way).
#[test]
fn the_folder_for_the_ignore_files_of_a_checkpoint_is_made_new_and_never_taken_by_its_name() {
    let (_, text) = super::programs::sources().into_iter().find(|(rel, _)| rel == "checkpoint.rs").expect("the checkpoint's source");
    assert!(text.contains("fresh_private_folder(&std::env::temp_dir(), \"cursio-ignore\")"), "the scratch folder is made by the one function that makes it new");
    assert!(!text.contains("remove_dir_all(&scratch)") && !text.contains("create_dir_all(&scratch)"), "and not taken away and made again by its name");
}

/// A folder that is no repository gets a bare store of its own under the data folder, and the store holds a copy of what the person has in the
/// folder. Its own folder is made for the person alone, so that the store is not open to the other accounts when the folders above it are
/// (a command made the data folder before the server, which makes it 0700, did).
#[cfg(unix)]
#[test]
fn the_shadow_store_of_a_folder_that_is_no_repository_is_the_persons_alone_whatever_is_above_it() {
    use crate::checkpoint::{shadow_git_dir_in, Limits, Repo};
    if crate::disk::git().is_none() {
        println!("SKIPPED: no git here");
        return;
    }
    let root = Scratch::new("ob-shadow");
    root.create();
    let project = root.join("project");
    std::fs::create_dir(&project).unwrap();
    std::fs::write(project.join("secrets.env"), "TOKEN=not-a-token\n").unwrap();
    // The folders above the store as a command that ran first would make them: open to everyone.
    let shadows = root.join("shadows");
    std::fs::create_dir(&shadows).unwrap();
    crate::os_fs::set_mode(&shadows, 0o755).unwrap();
    Repo::open_or_shadow_in(&project, &shadows, &Limits::default()).expect("a store is made for a folder that is no repository");
    let store = shadow_git_dir_in(&shadows, &crate::os_fs::canonical(&project).unwrap());
    assert!(store.join("objects").is_dir(), "the store is there");
    assert_eq!(mode_of(&store), 0o700, "and its own folder is shut to the other accounts");
}

#[cfg(unix)]
#[test]
fn the_folder_of_the_server_is_made_for_the_user_alone_and_a_wider_one_is_tightened() {
    let root = Scratch::new("server-folder");
    root.create();
    // Not there: made, with the folders above it that were not there either.
    let fresh = root.join("above").join("state");
    crate::server::make_data_dir(&fresh).expect("made");
    assert_eq!(mode_of(&fresh), 0o700);
    assert_eq!(mode_of(&root.join("above")), 0o700, "the folders made on the way are the person's alone as well");
    // There already, wider: a command that came first (a plugin, a worktree) made it with the usual mode.
    let wide = root.join("wide");
    std::fs::create_dir(&wide).expect("made wide");
    crate::os_fs::set_mode(&wide, 0o755).expect("chmod");
    crate::server::make_data_dir(&wide).expect("tightened");
    assert_eq!(mode_of(&wide), 0o700, "what a command that came first left open is closed when the server starts");
}
