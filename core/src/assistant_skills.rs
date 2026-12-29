//! Role seeds, skills owned by one assistant and their private agent installations.

pub mod catalog;
pub mod home;
pub mod manifest;
pub mod projects;

#[cfg(test)]
mod tests {
    use super::{catalog, home::Home, manifest::Mode};
    use crate::assistants::{id::AssistantId, store::Store};
    use crate::atomic_file::{self, PRIVATE};
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::PathBuf;

    fn fixture() -> (Home, PathBuf) {
        let base = crate::testkit::scratch::fresh("own-skills").canonicalize().unwrap();
        let store = Store::at(base.join("assistants.json"));
        let id = AssistantId::fresh(|_| false).unwrap();
        (Home::new(&store, &id, "Reader"), base.join("agent"))
    }

    #[test]
    fn catalog_has_unique_ids_and_independently_installable_skills() {
        let mut ids = BTreeSet::new();
        for t in catalog::TEMPLATES {
            assert!(ids.insert(t.id));
            assert!(!t.role.is_empty() && !t.instructions.is_empty() && !t.skills.is_empty());
            let mut names = BTreeSet::new();
            for skill in t.skills {
                assert!(names.insert(skill.slug.to_ascii_lowercase()));
                super::home::slug(skill.slug).unwrap();
                assert!(skill.markdown().contains(&format!("name: {}\n", skill.slug)));
            }
        }
        for id in ["pr-review", "bug-repro", "ci-triage", "release-readiness", "security-audit", "docs-writer", "frontend", "backend", "qa"] {
            assert!(catalog::template(id).is_some());
        }
        let (home, _) = fixture();
        let t = catalog::template("qa").unwrap();
        let chosen = t.skills[1].slug;
        home.seed(t, &[chosen]).unwrap();
        assert_eq!(home.list(0).unwrap().len(), 1);
        home.save(chosen, "edited").unwrap();
        assert!(home.seed(t, &[chosen]).is_err());
        assert_eq!(home.read(chosen).unwrap(), "edited");
    }

    #[test]
    fn only_a_single_portable_name_and_valid_text_are_accepted() {
        let (home, agent) = fixture();
        for bad in ["", ".", "..", "../x", "/x", "a/b", r"a\b", r"C:\x", "nul", "LPT1", "x:stream", "x."] {
            assert!(home.save(bad, "bad").is_err());
            assert!(home.read(bad).is_err());
            assert!(home.remove(bad).is_err());
        }
        home.save("review", "e\u{301}x").unwrap();
        assert!(home.save("Review", "bad").is_err());
        let row = home.list(2).unwrap().pop().unwrap();
        assert!(row.clipped);
        assert_eq!(row.text, "e\u{301}");
        let file = home.root().unwrap().join("review/SKILL.md");
        atomic_file::write(&file, &[255], PRIVATE).unwrap();
        assert!(home.list(1).is_err());
        assert!(home.sync(&agent, Mode::Copy).is_err());
        assert!(home.save("review", "bad").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn refuse_links_in_the_source_and_destination() {
        use crate::os_fs::symlink;
        let (home, agent) = fixture();
        let root = home.root().unwrap();
        fs::create_dir(&agent).unwrap();
        fs::remove_dir(&root).unwrap();
        symlink(&agent, &root).unwrap();
        assert!(home.save("outside", "bad").is_err());
        fs::remove_file(&root).unwrap();
        home.root().unwrap();
        symlink(&agent, root.join("outside")).unwrap();
        assert!(home.save("outside", "bad").is_err());
        fs::remove_file(root.join("outside")).unwrap();
        home.save("check", "body").unwrap();
        let file = root.join("check/SKILL.md");
        fs::remove_file(&file).unwrap();
        symlink(agent.join("unmanaged"), &file).unwrap();
        assert!(home.save("check", "bad").is_err());
        assert!(home.read("check").is_err());
        assert!(!agent.join("unmanaged").exists());
        fs::remove_file(file).unwrap();
        home.save("check", "body").unwrap();
        let alias = agent.with_file_name("alias");
        symlink(&agent, &alias).unwrap();
        assert!(home.sync(&alias, Mode::Copy).is_err());
        assert_eq!(home.sync(&agent, Mode::PreferLink).unwrap().linked, ["check"]);
        home.remove("check").unwrap();
        assert_eq!(home.sync(&agent, Mode::PreferLink).unwrap().removed, ["check"]);
        assert!(fs::symlink_metadata(agent.join("check")).is_err());
    }

    #[test]
    fn copies_update_and_prune_only_while_owned() {
        let (home, agent) = fixture();
        fs::create_dir_all(agent.join("mine")).unwrap();
        let mine = agent.join("mine/SKILL.md");
        atomic_file::write(&mine, b"one", PRIVATE).unwrap();
        for name in ["mine", "owned", "edited", "extra"] {
            home.save(name, "one").unwrap();
        }
        let report = home.sync(&agent, Mode::Copy).unwrap();
        assert_eq!(report.conflicts, ["mine"]);
        assert_eq!(report.copied, ["edited", "extra", "owned"]);
        let edited = agent.join("edited/SKILL.md");
        atomic_file::write(&edited, b"local", PRIVATE).unwrap();
        atomic_file::write(&agent.join("extra/notes"), b"keep", PRIVATE).unwrap();
        home.save("owned", "two").unwrap();
        home.save("edited", "two").unwrap();
        home.sync(&agent, Mode::Copy).unwrap();
        assert_eq!(fs::read_to_string(agent.join("owned/SKILL.md")).unwrap(), "two");
        for name in ["mine", "owned", "edited", "extra"] {
            home.remove(name).unwrap();
        }
        let report = home.sync(&agent, Mode::Copy).unwrap();
        assert_eq!(report.removed, ["owned"]);
        assert_eq!(report.conflicts, ["edited", "extra"]);
        assert!(!agent.join("owned").exists());
        assert_eq!(fs::read_to_string(mine).unwrap(), "one");
        assert_eq!(fs::read_to_string(edited).unwrap(), "local");
        assert!(agent.join("extra/notes").exists());
    }

    #[test]
    fn recover_interrupted_update_and_refuse_corrupt_manifest() {
        let (home, agent) = fixture();
        home.save("check", "old").unwrap();
        home.sync(&agent, Mode::Copy).unwrap();
        let root = home.root().unwrap();
        let manifest = fs::read_dir(root.ancestors().nth(2).unwrap()).unwrap()
            .map(|entry| entry.unwrap().path()).find(|p| p.extension().is_some_and(|ext| ext == "json")).unwrap();
        let mut data: serde_json::Value = serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        data["entries"]["check"]["Copy"]["backup"] = "previous".into();
        atomic_file::write(&manifest, &serde_json::to_vec(&data).unwrap(), PRIVATE).unwrap();
        let file = agent.join("check/SKILL.md");
        fs::remove_file(&file).unwrap();
        home.sync(&agent, Mode::Copy).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "old");
        data["entries"]["../outside"] = "Link".into();
        atomic_file::write(&manifest, &serde_json::to_vec(&data).unwrap(), PRIVATE).unwrap();
        assert!(home.sync(&agent, Mode::Copy).is_err());
        atomic_file::write(&manifest, b"{", PRIVATE).unwrap();
        home.remove("check").unwrap();
        assert!(home.sync(&agent, Mode::Copy).is_err());
        assert!(file.exists());
    }
}
