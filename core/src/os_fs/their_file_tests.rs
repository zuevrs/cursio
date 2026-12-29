//! The file of another program (an agent's settings, the list of its servers, a shell's startup file, a project's `.env`, an extension in a project's folder) is a place where a folder of
//! an archive or of a stranger may put a pipe that never answers or a link to a device that has no end, and each reader of such a file turns that away in words: the plain read of one
//! waited for ever, or filled the memory of the computer, where `hooks status` was only asked what state an agent was in.

use super::*;
#[cfg(unix)]
use std::time::Duration;

#[cfg(unix)]
fn pipe_at(path: &Path) {
    let at = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
    // SAFETY: `at` is a string that ends in NUL and lives through the call, and the mode is a plain number.
    assert_eq!(unsafe { libc::mkfifo(at.as_ptr(), 0o600) }, 0, "a pipe is made at {}", path.display());
}

/// What `work` gives, or the failure of the test when it has not come back in twenty seconds: a read that waits on a pipe is a thread that never does.
#[cfg(unix)]
fn comes_back<T: Send + 'static>(what: &str, work: impl FnOnce() -> T + Send + 'static) -> T {
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tell.send(work());
    });
    told.recv_timeout(crate::testkit::slack_for(Duration::from_secs(20))).unwrap_or_else(|_| panic!("{what} waits for a writer to a pipe and does not come back"))
}

#[cfg(unix)]
#[test]
fn a_pipe_or_a_link_to_a_device_is_not_read_as_the_file_of_another_program() {
    let dir = crate::testkit::scratch::fresh("their-reader");
    pipe_at(&dir.join("pipe"));
    std::os::unix::fs::symlink(dir.join("pipe"), dir.join("link-to-pipe")).unwrap();
    // A device that has no end (`/dev/zero`) would fill the memory of the test; `/dev/null`, which ends at once, is as much no file.
    std::os::unix::fs::symlink("/dev/null", dir.join("device")).unwrap();
    let names = ["pipe", "link-to-pipe", "device"];
    let looked = dir.clone();
    let refused = comes_back("the read of another program's file", move || {
        names.map(|name| {
            let at = looked.join(name);
            (read_their_text(&at).err(), read_their_bytes(&at).err(), refuse_a_pipe_or_device(&at).err())
        })
    });
    for (name, (text, bytes, plain)) in names.into_iter().zip(refused) {
        let (Some(text), Some(_), Some(_)) = (text, bytes, plain) else { panic!("{name} was read as a file") };
        assert!(text.get_ref().is_some(), "{name} is refused in words of Cursio's own, which `io_words::why` keeps: {text:?}");
    }
}

#[test]
fn a_file_a_link_to_a_file_a_missing_file_and_a_folder_are_read_as_they_were() {
    let dir = crate::testkit::scratch::fresh("their-reader-files");
    let file = dir.join("settings.json");
    std::fs::write(&file, "{\"a\": 1}\n").unwrap();
    assert_eq!(read_their_text(&file).unwrap(), "{\"a\": 1}\n");
    assert_eq!(read_their_bytes(&file).unwrap(), b"{\"a\": 1}\n");
    assert!(refuse_a_pipe_or_device(&file).is_ok());
    // What is not there is told so, which every caller turns into "none"; what is not a file in another way (a folder) is told by the read in its own words.
    assert_eq!(read_their_text(&dir.join("missing")).unwrap_err().kind(), io::ErrorKind::NotFound);
    assert_eq!(read_their_bytes(&dir.join("missing")).unwrap_err().kind(), io::ErrorKind::NotFound);
    assert!(refuse_a_pipe_or_device(&dir).is_ok() && refuse_a_pipe_or_device(&dir.join("missing")).is_ok());
    #[cfg(unix)]
    {
        let link = dir.join("link.json");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert_eq!(read_their_text(&link).unwrap(), "{\"a\": 1}\n", "a link to a file is followed, as the program that owns the file follows it");
        std::os::unix::fs::symlink(dir.join("nowhere"), dir.join("dangling")).unwrap();
        assert_eq!(read_their_text(&dir.join("dangling")).unwrap_err().kind(), io::ErrorKind::NotFound);
        assert_eq!(read_their_text(&dir).unwrap_err().kind(), io::ErrorKind::IsADirectory);
    }
}

#[cfg(unix)]
#[test]
fn no_reader_or_writer_of_another_programs_file_waits_on_a_pipe_in_its_place() {
    use crate::completions::{Plan, RcLines, Shell};
    use crate::install::Hooked;
    use crate::mcp_setup::{Agent, Listed};
    use crate::plugins::Which;
    let dir = crate::testkit::scratch::fresh("their-writers");
    let settings = dir.join("settings.json");
    let list = dir.join("mcp.json");
    let rc = dir.join(".zshrc");
    let extensions = dir.join("extensions");
    let extension = Which::Pi.file_in(&extensions);
    std::fs::create_dir_all(extension.parent().unwrap()).unwrap();
    for pipe in [&settings, &list, &rc, &extension, &dir.join(".env")] {
        pipe_at(pipe);
    }
    let there = dir.clone();
    let told = comes_back("a look at a file that is a pipe, or a change of it", move || {
        let plan = Plan { file: there.join("completions/_cursio"), rc: Some(RcLines { file: rc, lines: vec!["autoload -Uz compinit".to_string()] }) };
        (
            crate::install::read_for_status(&settings).err(),
            crate::install::change_keeping_first(&settings, true, |_| Ok(Some("{}".to_string()))).err(),
            crate::install::rewrite_keeping_first(&settings, |_| Ok(Some("{}".to_string()))).err(),
            crate::plugins::hooked_in_form(Which::Pi, &extensions, false).0,
            crate::plugins::command_in_form("install", Which::Pi, &extensions, false, false).1,
            crate::mcp_setup::listed_in(Agent::OpenCode, &list),
            crate::completions::put_in_place(Shell::Zsh, &plan, true, &mut std::io::empty(), &mut Vec::<u8>::new()).err(),
            crate::dotenv::write(&there, ".env", &[("TOKEN".to_string(), "a-value".to_string())]).err(),
        )
    });
    let (status, dry, wrote, hooked, installed, listed, completed, secret) = told;
    assert!(status.is_some(), "the state of the hooks of an agent whose settings are a pipe is told, not waited for");
    assert!(dry.is_some() && wrote.is_some(), "a change of settings that are a pipe is refused: {dry:?} {wrote:?}");
    assert!(matches!(hooked, Hooked::Unreadable(_)), "an extension that is a pipe is unreadable, not absent");
    assert!(installed.is_some(), "an extension that is a pipe is not written over");
    assert!(matches!(listed, Listed::Unreadable(_)), "a list of servers that is a pipe is unreadable, not empty");
    assert!(completed.is_some(), "a shell's startup file that is a pipe gets no lines");
    let secret = secret.expect("a `.env` that is a pipe is not written");
    assert!(!secret.contains("a-value"), "a value is never in the words of a refusal: {secret}");
}

/// What each file below reads with a plain read, and why what it reads is no file of another program's. A read of another program's file that is not in the list (and not through
/// `read_their_text`, `read_their_bytes` or `refuse_a_pipe_or_device`) is the defect again, that a pipe or a link to a device waits for ever or fills the memory.
const OWN: &[(&str, &str)] = &[
    ("std::fs::File::open(folder)", "a folder is opened to be made durable, not read"),
    ("std::fs::read(&target).unwrap_or_else", "the bytes of the file that the read above it has just read as text, for the copy beside it"),
    ("std::fs::read(launcher.with_file_name(POINTER))", "the pointer that Cursio's own launcher keeps"),
    ("std::fs::read_to_string(&path)", "the list that Cursio keeps of what it put where"),
    ("std::fs::read(&plan.backup)", "Cursio's own copy of the file as it was"),
    ("std::fs::read(path)", "the bytes of a file that was read as text a moment before"),
    ("std::fs::read(backup)", "Cursio's own copy of the file as it was"),
    ("std::fs::File::open(file).and_then", "a script that `script_at` has found to be a plain file"),
];

#[test]
fn the_files_that_read_what_other_programs_saved_read_it_with_the_reader_that_refuses_a_pipe() {
    let sources = [
        ("install.rs", crate::testkit::tree::read("core/src/install.rs")),
        ("library_mcp.rs", crate::testkit::tree::read("core/src/library_mcp.rs")),
        ("library_mcp/switch.rs", include_str!("../library_mcp/switch.rs")),
        ("mcp_setup.rs", crate::testkit::tree::read("core/src/mcp_setup.rs")),
        ("dotenv.rs", crate::testkit::tree::read("core/src/dotenv.rs")),
        ("plugins.rs", crate::testkit::tree::read("core/src/plugins.rs")),
        ("completions.rs", crate::testkit::tree::read("core/src/completions.rs")),
        ("completions/uninstall.rs", crate::testkit::tree::read("core/src/completions/uninstall.rs")),
        ("vendors/grok.rs", crate::testkit::tree::read("core/src/vendors/grok.rs")),
        ("acp/omp_rpc.rs", crate::testkit::tree::read("core/src/acp/omp_rpc.rs")),
    ];
    let mut plain = Vec::new();
    for (name, source) in sources {
        let lines: Vec<&str> = source.lines().collect();
        let end = lines.iter().position(|line| matches!(*line, "mod tests {" | "mod tests;")).unwrap_or(lines.len());
        for (at, line) in lines[..end].iter().enumerate() {
            let code = line.trim();
            let reads = ["os_fs::read_text(", "fs::read_to_string(", "fs::read(", "File::open("].iter().any(|call| code.contains(call));
            if code.starts_with("//") || !reads || code.contains("refuse_a_pipe_or_device") || OWN.iter().any(|(own, _)| code.contains(own)) {
                continue;
            }
            plain.push(format!("{name}:{}: {code}", at + 1));
        }
    }
    assert!(plain.is_empty(), "these read a file that another program saved with a plain read, which waits for ever on a pipe: use `os_fs::read_their_text`, or put the line in OWN if the file is Cursio's own: {plain:#?}");
}

/// A project that was cloned is another person's, and may hold a pipe or a link to a device in the place of a settings file that an agent reads from the folder it works in: the look for a
/// level of effort that those files force is asked at every frame of a Thread's bar, so a read that waited for ever on one would be the window.
#[cfg(unix)]
#[test]
fn the_settings_of_an_agent_that_a_project_holds_as_a_pipe_are_not_waited_for_when_a_forced_level_is_looked_for() {
    let dir = crate::testkit::scratch::fresh("their-project-settings");
    let (home, project) = (dir.join("home"), dir.join("project"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(project.join(".claude")).unwrap();
    pipe_at(&project.join(".claude/settings.local.json"));
    pipe_at(&project.join(".claude/settings.json"));
    std::fs::write(home.join("settings.json"), r#"{"env": {"CLAUDE_CODE_EFFORT_LEVEL": "high"}}"#).unwrap();
    let card = crate::vendors::VendorId::Claude.spec().forced_effort.expect("Claude's card knows the setting that forces a level");
    let (asked_home, asked_project) = (home.clone(), project.clone());
    let forced = comes_back("the look for a level that the settings of an agent force", move || card.read_with(None, &asked_home, Some(&asked_project)));
    assert_eq!(forced.map(|forced| forced.level).as_deref(), Some("high"), "the two that are no files say nothing, and the person's own file is read after them");
}

/// Grok has a file of its own for Cursio's hooks, which its commands read once more after the change (to take the file away when nothing is left in it), and omp's config is read for the
/// roles of its models: each is a file of another program, and a pipe in its place is told or read as nothing, not waited for.
#[cfg(unix)]
#[test]
fn the_hook_file_of_grok_and_the_config_of_omp_are_not_waited_for_when_they_are_pipes() {
    let dir = crate::testkit::scratch::fresh("their-grok-and-omp");
    let grok = dir.join("cursio.json");
    let omp = dir.join("omp");
    std::fs::create_dir_all(&omp).unwrap();
    pipe_at(&grok);
    pipe_at(&omp.join("config.yml"));
    let told = comes_back("a look at the hook file of Grok or the config of omp that is a pipe, or a change of it", move || {
        let told = ["status", "install", "uninstall"].map(|verb| crate::vendors::grok::grok_command_at(&grok, verb, false).1);
        let _ = crate::acp::omp_rpc::OmpModelConfig::load_from_dir(&omp);
        told
    });
    for (verb, problem) in ["status", "install", "uninstall"].into_iter().zip(told) {
        assert!(problem.is_some(), "{verb} of a hook file that is a pipe is refused in words");
    }
}
