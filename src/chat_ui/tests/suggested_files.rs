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
