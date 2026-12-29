//! dsh's screen is a profile of its own (`tui`) that exists only where the person made it. What these tests pin: the words that go to it
//! carry the profile and never the bare program (`dsh` alone ends with `--profile <name> is required`), where the profile is looked for,
//! and how a pane that goes back to a session is sent when the screen is not there (a Thread). No test here reads a person's home: the
//! home is a folder made for the test, and the fact of the screen is given where a function takes it.

use super::*;

const ID: &str = "d0000001-aaaa-4bbb-8ccc-000000000001";

/// A folder of its own for one test, that is dsh's home there.
fn home(tag: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let dir = std::env::temp_dir().join(format!("cursio-dsh-screen-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn every_word_that_goes_to_dsh_s_screen_carries_its_profile_and_none_is_the_bare_program() {
    let screen = "dsh --profile tui";
    assert_eq!(crate::vendors::dsh::screen_command(), screen, "the one place the words are");
    let resume = format!("{screen} --resume {ID}");
    let none: &[&str] = &[];
    assert_eq!(Product::Dsh.resume(ID), Some(resume.clone()), "a click on a row, the card's `Copy resume command`");
    assert_eq!(Product::Dsh.terminal(Some(ID)), Some(resume.clone()), "the switch to the screen, at a session");
    assert_eq!(Product::Dsh.terminal(None).as_deref(), Some(screen), "a new Terminal pane");
    assert_eq!(Product::Dsh.resume_with_args(ID, none), Some(resume.clone()));
    assert_eq!(
        Product::Dsh.resume_args(ID, none),
        Some(["dsh", "--profile", "tui", "--resume", ID].map(String::from).to_vec()),
        "the words as a list, for a command that is quoted"
    );
    // None is the bare program, and none of the ways to the screen leaves its profile out.
    for words in [Product::Dsh.resume(ID), Product::Dsh.terminal(Some(ID)), Product::Dsh.terminal(None), Product::Dsh.resume_with_args(ID, none)] {
        let words = words.unwrap();
        assert!(words.starts_with(screen), "{words}");
        assert!(words != "dsh" && !words.starts_with("dsh --resume"), "{words}");
    }
}

#[test]
fn an_id_that_is_not_one_is_not_typed_to_dsh_s_screen_either() {
    let none: &[&str] = &[];
    for bad in ["", "a b", "--resume", "-p", "$(x)", "a;b"] {
        assert_eq!(Product::Dsh.resume(bad), None, "{bad:?}");
        assert_eq!(Product::Dsh.terminal(Some(bad)), None, "{bad:?}");
        assert_eq!(Product::Dsh.resume_args(bad, none), None, "{bad:?}");
        assert_eq!(Product::Dsh.resume_pane_with(bad, false, |_| true), None, "{bad:?}");
        assert_eq!(Product::Dsh.resume_pane_with(bad, false, |_| false), None, "{bad:?}");
    }
}

#[test]
fn the_other_agents_keep_the_words_of_their_screens() {
    let table = [
        (Product::Claude, format!("claude --resume {ID}"), "claude"),
        (Product::Codex, format!("codex resume {ID}"), "codex"),
        (Product::Omp, format!("omp --resume {ID}"), "omp"),
        (Product::Pi, format!("pi --session {ID}"), "pi"),
        (Product::Cursor, format!("cursor-agent --resume {ID}"), "cursor-agent"),
        (Product::OpenCode, format!("opencode --session {ID}"), "opencode"),
        (Product::Gemini, format!("gemini --resume {ID}"), "gemini"),
        // Mended to the new fact (the door of Droid between its Thread and its own screen): Droid is a product now, and its screen keeps its words as the others' do.
        (Product::Droid, format!("droid --resume {ID}"), "droid"),
        // Mended to the new fact (the door of Devin): the same for Devin.
        (Product::Devin, format!("devin --resume {ID}"), "devin"),
        // Mended to the new fact (the door of Grok): the same for Grok.
        (Product::Grok, format!("grok --resume {ID}"), "grok"),
        // Mended to the new fact (the door of Antigravity): the same for Antigravity, whose screen is `agy` and whose flag is `--conversation`.
        (Product::Antigravity, format!("agy --conversation {ID}"), "agy"),
        // Mended to the new fact (the door of Hermes Agent): the same for Hermes Agent, whose screen is `hermes` and whose flag is `--resume`.
        (Product::Hermes, format!("hermes --resume {ID}"), "hermes"),
    ];
    assert_eq!(table.len(), Product::all().len() - 1, "every agent but dsh is in the table");
    for (product, resume, new) in table {
        assert_eq!(product.resume(ID).as_deref(), Some(resume.as_str()), "{product:?}");
        assert_eq!(product.terminal(Some(ID)).as_deref(), Some(resume.as_str()), "{product:?}");
        assert_eq!(product.terminal(None).as_deref(), Some(new), "{product:?}");
        // Their screen is wherever their program is: not a thing that is looked for, here or on another computer.
        assert!(product.has_screen(true) && product.has_screen(false), "{product:?}");
        // So a pane goes back to a session in the screen when that is asked, as it always did.
        assert_eq!(product.resume_pane(ID, false, true), Some((resume, ID.to_string())), "{product:?}");
    }
}

#[test]
fn dsh_has_a_screen_where_its_home_has_the_profile_folder_and_not_otherwise() {
    use crate::vendors::dsh::has_screen_in;
    let empty = home("empty");
    assert!(!has_screen_in(&empty), "a home with nothing in it has no screen");
    // The case that was found: the profiles that dsh keeps for itself are not a screen.
    let owner = home("five");
    for name in ["acp", "desktop", "headless", "multica", "web"] {
        std::fs::create_dir_all(owner.join("profiles").join(name)).unwrap();
    }
    assert!(!has_screen_in(&owner), "five profiles and none is `tui`");
    std::fs::create_dir_all(owner.join("profiles").join("tui")).unwrap();
    assert!(has_screen_in(&owner), "with `profiles/tui` made it has one");
    // A profile that only has the name in it, or the folder of another, is not it.
    let near = home("near");
    std::fs::create_dir_all(near.join("profiles").join("tui-old")).unwrap();
    std::fs::create_dir_all(near.join("tui")).unwrap();
    assert!(!has_screen_in(&near), "`tui-old` and a `tui` outside `profiles/` are not the profile");
    // A file is no profile: dsh keeps a profile as a folder, and a file of that name would not start it.
    let file = home("file");
    std::fs::create_dir_all(file.join("profiles")).unwrap();
    std::fs::write(file.join("profiles").join("tui"), b"").unwrap();
    assert!(!has_screen_in(&file), "a plain file called `tui` is not a profile");
    for dir in [empty, owner, near, file] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_dsh_on_another_computer_is_never_taken_to_have_its_screen() {
    // Its `profiles/` cannot be seen from here, and a Thread is what is always safe to open there: whatever this computer has.
    assert!(!Product::Dsh.has_screen(false));
}

#[test]
fn a_pane_goes_back_to_a_dsh_session_in_its_thread_when_there_is_no_screen_and_in_the_screen_when_there_is() {
    let screen = (format!("dsh --profile tui --resume {ID}"), ID.to_string());
    assert_eq!(Product::Dsh.resume_pane_with(ID, false, |_| true), Some(screen), "with the profile, the screen");
    // The Thread of dsh over ACP: `session/load` is asked for the session, and the program is `dsh --profile acp`.
    let thread = Product::Dsh.resume_as_chat(ID).unwrap();
    assert!(thread.contains(&format!("--name \"dsh\" --resume {ID} -- dsh --profile acp")), "{thread}");
    assert_eq!(
        Product::Dsh.resume_pane_with(ID, false, |_| false),
        Some((thread.clone(), ID.to_string())),
        "without it, what was asked as a screen is the Thread: the command that fails at once is not typed"
    );
    assert_eq!(Product::Dsh.resume_pane_with(ID, true, |_| false), Some((thread.clone(), ID.to_string())));
    assert_eq!(Product::Dsh.resume_pane_with(ID, true, |_| true), Some((thread, ID.to_string())), "a Thread that is asked for is one either way");
    // The fact of the screen is asked only for what is asked as a screen.
    let mut asked = false;
    Product::Dsh.resume_pane_with(ID, true, |_| {
        asked = true;
        true
    });
    assert!(!asked, "a Thread needs no screen, so the disk is not looked at");
}

#[test]
fn the_profile_of_a_form_is_not_carried_to_the_other_form() {
    let screen = ["dsh", "--profile", "tui", "--resume", ID, "--model", "flash"];
    let thread = ["cursio", "acp", "--name", "dsh", "--", "dsh", "--profile", "acp", "--model", "flash"];
    assert_eq!(Product::Dsh.preserve_native_args(&screen), ["--model", "flash"], "the screen's profile and its resume are the form's own");
    assert_eq!(Product::Dsh.preserve_native_args(&["dsh", "--profile=tui", "--model", "flash"]), ["--model", "flash"]);
    assert_eq!(Product::Dsh.preserve_native_args(&thread), ["--model", "flash"], "the Thread's profile is not carried either (as before)");
    assert_eq!(Product::Dsh.preserve_native_args(&["dsh", "--profile=acp", "--model", "flash"]), ["--model", "flash"]);
    // From the Thread to the screen: the words of the screen once, with what the person added. From the screen to the Thread: the same.
    assert_eq!(
        Product::Dsh.resume_with_args(ID, &thread).as_deref(),
        Some(format!("dsh --profile tui --resume {ID} --model flash").as_str())
    );
    let back = Product::Dsh.chat_with_args(Some(ID), &screen).unwrap();
    assert!(back.ends_with("-- dsh --profile acp --model flash"), "{back}");
    assert_eq!(back.matches("--profile").count(), 1, "{back}");
}

#[cfg(feature = "offscreen")]
#[test]
fn resume_pane_on_another_computer_is_the_thread_even_when_this_one_has_the_profile() {
    let home = crate::vendors::dsh::TestHome::new("resume-remote");
    home.make_the_screen();
    let thread = Product::Dsh.resume_as_chat(ID).unwrap();
    assert_eq!(
        Product::Dsh.resume_pane(ID, false, false),
        Some((thread, ID.to_string())),
        "a dsh on another computer cannot be opened in the screen from here"
    );
}
