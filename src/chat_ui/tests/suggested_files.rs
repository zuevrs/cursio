use super::*;

#[test]
fn derive_suggestions_only_offers_paths_that_are_files_on_disk() {
    let dir = std::env::temp_dir().join(format!("cursio-suggest-filter-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub_folder")).unwrap();
    let existing_rel = "kept.rs";
    let existing_abs = dir.join("also_kept.rs");
    std::fs::write(dir.join(existing_rel), "pub fn kept() {}\n").unwrap();
    std::fs::write(&existing_abs, "pub fn also_kept() {}\n").unwrap();
    let gone_rel = "gone.rs";
    let gone_abs = dir.join("gone_abs.rs");
    std::fs::write(dir.join(gone_rel), "temp\n").unwrap();
    std::fs::write(&gone_abs, "temp\n").unwrap();
    std::fs::remove_file(dir.join(gone_rel)).unwrap();
    std::fs::remove_file(&gone_abs).unwrap();

    let mut log = chat::ChatLog { cwd: dir.to_string_lossy().into_owned(), ..Default::default() };
    for (ix, path) in [
        existing_rel.to_string(),
        existing_abs.to_string_lossy().into_owned(),
        "sub_folder".to_string(),
        gone_rel.to_string(),
        gone_abs.to_string_lossy().into_owned(),
    ]
    .into_iter()
    .enumerate()
    {
        let id = format!("t{ix}");
        log.apply(chat::Event::ToolBegan {
            id: id.clone(),
            title: format!("Read {path}"),
            kind: "read".into(),
            parent: None,
            agent: None,
            args: None,
        });
        log.apply(chat::Event::ToolEnded {
            id,
            title: format!("Read {path}"),
            ok: true,
            details: vec![Detail::File(path)],
            stopped: false,
        });
    }

    let (files, _) = derive_suggestions(&log);
    assert_eq!(
        files,
        vec![existing_abs.to_string_lossy().into_owned(), existing_rel.to_string()],
        "missing files and directories must not be offered by derive_suggestions"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn derive_suggestions_expands_tilde_cwd_for_relative_tool_paths() {
    let fake_home = std::env::temp_dir().join(format!("cursio-suggest-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&fake_home);
    let project = fake_home.join("work").join("app");
    std::fs::create_dir_all(project.join("src")).unwrap();
    let rel_tool = "src/only_under_home.rs";
    let rel_title = "src/from_title.rs";
    std::fs::write(project.join(rel_tool), "pub fn under_home() {}\n").unwrap();
    std::fs::write(project.join(rel_title), "pub fn from_title() {}\n").unwrap();

    let prev_home = std::env::var_os("HOME");
    unsafe {
        std::env::set_var("HOME", &fake_home);
    }

    let mut log = chat::ChatLog { cwd: "~/work/app".into(), ..Default::default() };
    log.apply(chat::Event::ToolBegan {
        id: "t-title".into(),
        title: format!("Read {rel_title}:12"),
        kind: "read".into(),
        parent: None,
        agent: None,
        args: None,
    });
    log.apply(chat::Event::ToolEnded {
        id: "t-title".into(),
        title: format!("Read {rel_title}:12"),
        ok: true,
        details: Vec::new(),
        stopped: false,
    });
    log.apply(chat::Event::ToolBegan {
        id: "t-rel".into(),
        title: format!("Read {rel_tool}"),
        kind: "read".into(),
        parent: None,
        agent: None,
        args: None,
    });
    log.apply(chat::Event::ToolEnded {
        id: "t-rel".into(),
        title: format!("Read {rel_tool}"),
        ok: true,
        details: vec![Detail::File(rel_tool.into())],
        stopped: false,
    });
    let (files, _) = derive_suggestions(&log);

    // Also verify a Thread whose `cwd` is bare `"~"` (the home folder itself).
    std::fs::write(fake_home.join("top_home_file.rs"), "pub fn at_home() {}\n").unwrap();
    let mut home_log = chat::ChatLog { cwd: "~".into(), ..Default::default() };
    home_log.apply(chat::Event::ToolBegan {
        id: "t-home".into(),
        title: "Read top_home_file.rs".into(),
        kind: "read".into(),
        parent: None,
        agent: None,
        args: None,
    });
    home_log.apply(chat::Event::ToolEnded {
        id: "t-home".into(),
        title: "Read top_home_file.rs".into(),
        ok: true,
        details: vec![Detail::File("top_home_file.rs".into())],
        stopped: false,
    });
    let (home_files, _) = derive_suggestions(&home_log);

    match prev_home {
        Some(val) => unsafe { std::env::set_var("HOME", val) },
        None => unsafe { std::env::remove_var("HOME") },
    }
    let _ = std::fs::remove_dir_all(&fake_home);

    assert_eq!(
        files,
        vec![rel_tool.to_string(), rel_title.to_string()],
        "relative paths under a `~/...` Thread cwd must be offered by derive_suggestions"
    );
    assert_eq!(
        home_files,
        vec!["top_home_file.rs".to_string()],
        "relative paths under a `~` Thread cwd must be offered by derive_suggestions"
    );
}

