//! The pins of the card slice `customize` (`build172_customize_one_place`, C1): nine cards and the tenth each have seven cells, a cell that is
//! not read is never drawn as none, what a card says here agrees with what its other slices say, and the Thread's `/` menu scan reads the
//! places that the cards name, in the order it always read them.

use std::path::Path;

use super::customize::{Base, Cell, Kind, Shape, Spot, Standing, SHARED, also_reads, cells, kinds_here, readers_of, slash_places, spots_of};
use super::settings_sheet::{Rule, RuleBase};
use super::{VendorId, with_tenth};

fn card(id: VendorId) -> &'static super::VendorSpec {
    id.spec()
}

#[test]
fn every_card_and_the_tenth_have_seven_cells_in_the_order_of_the_pills() {
    assert_eq!(Kind::ALL.map(Kind::index), [0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(Kind::ALL.map(Kind::slug), ["skills", "servers", "rules", "commands", "hooks", "subagents", "plugins"]);
    assert_eq!(Kind::ALL.map(Kind::title), ["Skills", "MCP", "Rules", "Commands", "Hooks", "Subagents", "Plugins"]);
    for kind in Kind::ALL {
        assert_eq!(Kind::from_slug(kind.slug()), Some(kind));
    }
    with_tenth(|| {
        for id in super::all() {
            let spec = card(*id);
            let seven = cells(spec);
            assert_eq!(seven.len(), 7, "{}", spec.key);
            for kind in Kind::ALL {
                assert_eq!(seven[kind.index()], spec.customize.cell(kind), "{} {}: cells() and cell() say the same", spec.key, kind.slug());
            }
        }
    });
}

#[test]
fn a_cell_that_is_not_read_is_never_a_count_of_none() {
    assert_eq!(Cell::Unknown.standing(), Standing::DoesNotRead);
    assert_eq!(Cell::Not("has none").standing(), Standing::HasNone);
    // `Reads` is the only standing that a number may be drawn from, and only a cell with places has it.
    for id in VendorId::ALL {
        for kind in Kind::ALL {
            let cell = card(id).customize.cell(kind);
            assert_eq!(cell.standing() == Standing::Reads, cell.place().is_some(), "{} {}", card(id).key, kind.slug());
            assert!(cell.place().is_none_or(|place| !place.spots.is_empty()), "{} {}: a cell that reads has a place to read", card(id).key, kind.slug());
        }
    }
    // Until somebody has looked, a kind is Unknown. Mended to the NEW fact (pack_grok_real_look_card_m): Grok read only its hooks and now reads its rules, commands, hooks and subagents (the folders its own guide names, `grok_customize_tests.rs`),
    // and says Unknown, rather than none, of its skills, servers and plugins. Mended to the NEW fact again (b3781): its servers are read now, from the file that the card's MCP group names (`grok_mcp_group_tests.rs`), so
    // Unknown stays for its skills and plugins. dsh reads its hooks and, since r206, its skills (`~/.dsh/skills`:
    // `p3_11_dsh_skills` put the folder on the card and `build172`'s `Unknown` met it in the merge); the rest of dsh is Unknown too.
    // Mended to the NEW fact (2026-12-01, the pages of the agents read again): dsh reads its rules too (its own package names the rules file of its home and the project's shared rules
    // file and `CLAUDE.md`), so its rules are `Reads` and the list said only its hooks and skills.
    // Mended to the NEW fact (Grok's skills): its skills are read now, from `skills/` of its folder, `.grok/skills` and `.agents/skills` (`gemini_grok_skills_tests.rs`), so only its plugins stay Unknown and its
    // list of what it reads has the skills in it. The pin said that its skills were Unknown.
    for (id, reads) in [
        (VendorId::Grok, &[Kind::Skills, Kind::Rules, Kind::Commands, Kind::Hooks, Kind::Subagents, Kind::Servers][..]),
        (VendorId::Dsh, &[Kind::Hooks, Kind::Skills, Kind::Rules][..]),
    ] {
        for kind in Kind::ALL {
            let cell = card(id).customize.cell(kind);
            let want = if reads.contains(&kind) { Standing::Reads } else { Standing::DoesNotRead };
            assert_eq!(cell.standing(), want, "{} {}", card(id).key, kind.slug());
        }
    }
}

#[test]
fn a_card_that_says_why_it_does_not_read_a_kind_says_it_of_a_kind_that_is_unknown_and_says_it_once() {
    for id in VendorId::ALL {
        let spec = card(id);
        for (at, (kind, why)) in spec.customize.unread.iter().enumerate() {
            assert!(matches!(spec.customize.cell(*kind), Cell::Unknown), "{} {}: a reason for a kind that Cursio reads, or that the agent has none of", spec.key, kind.slug());
            assert!(!why.trim().is_empty() && !why.ends_with('.'), "{} {}: one clause that follows the name, with no full stop", spec.key, kind.slug());
            assert!(spec.customize.unread[..at].iter().all(|(earlier, _)| earlier != kind), "{} {}: said twice", spec.key, kind.slug());
            assert_eq!(spec.customize.unread_reason(*kind), Some(*why), "{} {}", spec.key, kind.slug());
        }
        // A kind that is read, or that has none, has no reason to give.
        for kind in Kind::ALL {
            if !matches!(spec.customize.cell(kind), Cell::Unknown) {
                assert_eq!(spec.customize.unread_reason(kind), None, "{} {}", spec.key, kind.slug());
            }
        }
    }
    // The three lines of the first hour that said only `Not read yet` (b4753) and Gemini CLI's skills, which the card called `None` (b4756), say why now.
    // Mended to the NEW fact (Gemini's and Grok's skills): both cells read their folders now (`gemini_grok_skills_tests.rs`), so neither has a reason to give for a kind that is not read, and the loop is the two
    // lines that are still not read: Hermes Agent's skills and dsh's servers. The pin held the cells of the four to `Unknown`.
    // Mended to the NEW fact again (Hermes Agent's skills): its cell reads the level of categories now (`hermes_tests/skills.rs`), so the one line that is still not read is dsh's servers.
    let (id, kind) = (VendorId::Dsh, Kind::Servers);
    assert!(matches!(card(id).customize.cell(kind), Cell::Unknown), "{} {}", card(id).key, kind.slug());
    assert!(card(id).customize.unread_reason(kind).is_some(), "{} {}: it says why", card(id).key, kind.slug());
}

#[test]
fn a_pill_is_drawn_when_an_agent_here_may_have_the_kind() {
    assert!(kinds_here(&[]).is_empty(), "no agent here, no pill");
    // pi has no subagents on purpose (its own document says so): the pill is not drawn for pi alone, and is for pi and Claude Code.
    let pi = card(VendorId::Pi);
    assert!(matches!(pi.customize.subagents, Cell::Not(_)));
    let alone = kinds_here(&[pi]);
    assert!(!alone.contains(&Kind::Subagents) && alone.contains(&Kind::Plugins) && alone.len() == 6, "{alone:?}");
    let two = kinds_here(&[pi, card(VendorId::Claude)]);
    assert_eq!(two, Kind::ALL.to_vec());
    // A kind that is not read yet still counts: Gemini CLI may have plugins, Cursio does not read them, and the pill says that.
    // Mended to the NEW fact (Grok's skills): Grok's skills are read now, so the card that stands for a kind that is not read is Gemini CLI's plugins (the card says no folder for them).
    assert!(matches!(card(VendorId::Gemini).customize.plugins, Cell::Unknown));
    assert!(kinds_here(&[card(VendorId::Gemini)]).contains(&Kind::Plugins));
}

/// The cards whose skills cell reads folders and whose `skills_subdir` is none: Cursio lists what is in them and puts no skill of its own there. Antigravity's skills are in a root that is not under
/// its own folder; for Devin and Droid the pages name the folders and say nothing of a link. A card joins this list by a person who has read why, and the reason stands in the card's
/// comment at its skills cell; it leaves it by getting a `skills_subdir` once a real agent was seen to follow a link.
/// Gemini CLI and Grok are on it since their skills cells were given the folders of the study of 2026-12-05 (`gemini_grok_skills_tests.rs`), and Hermes Agent since its cell reads the level of categories its page puts
/// its skills in (`hermes_tests/skills.rs`).
const READS_AND_GIVES_NONE: [&str; 6] = ["antigravity", "devin", "droid", "gemini", "grok", "hermes"];

/// Of those, the two that say WHY they give none (`no_skills_reason`), which is what makes each an agent of the Library, given its servers there and no skills; the three others say nothing and are no agent of it.
const AND_SAY_WHY: [&str; 2] = ["gemini", "grok"];

#[test]
fn what_a_card_says_here_agrees_with_what_its_other_slices_say() {
    for id in VendorId::ALL {
        let spec = card(id);
        let key = spec.key;
        // Skills: a folder where the card has one, and the card's own words where it says why it has none.
        match spec.customize.skills {
            // Mended to the new fact (a real `agy` 1.5.11, 2026-11-21, `antigravity_files_tests`): Antigravity's skills are in its `config/` root, which is BESIDE the folder of its card and not under it, so its places
            // are counted from the home and from a project, it has no folder of its own to name and the card has no `skills_subdir` (a card with one is a library agent, which it is not). The pin asked for a
            // folder of the agent's own in every card that reads skills.
            Cell::Has(place) if spec.key == "antigravity" => {
                assert!(spec.skills_subdir.is_none() && place.spots.iter().all(|spot| spot.base != Base::Agent && spot.shape == Shape::SkillDirs), "{key}: places from the home and the project only");
            }
            // Mended to the NEW fact (2026-12-01, the pages of Droid and Devin read again): each page names the folders of the agent's skills, which Cursio can READ, and none says whether the
            // agent follows a LINK out of its `skills/` folder, which is what `skills_subdir` makes the Library and the setup screen put there (and a card with that field is an agent of the Library,
            // whose servers and prompts go to it as well). So these cards read skills and give none, as Antigravity does: they are named here, each with its reason at its card's skills cell, and
            // are no agent of the Library. The pin said that a card that reads skills has a folder of its own that is `skills_subdir`.
            // Mended to the NEW fact (Gemini's and Grok's skills): two of the cards that read skills and give none say why they give none, and a card that says so is an agent of the Library (`library::Agent` takes a card
            // that has a folder of skills or a reason for none), given its servers there and no skills. The pin said that every card that reads skills and gives none says nothing and is no agent of the Library.
            Cell::Has(place) if READS_AND_GIVES_NONE.contains(&key) => {
                assert!(spec.skills_subdir.is_none(), "{key}: it reads its skills and gives none");
                assert_eq!(spec.no_skills_reason.is_some(), AND_SAY_WHY.contains(&key), "{key}: only the two that say why have a reason");
                assert_eq!(crate::library::Agent::try_from(id).is_ok(), AND_SAY_WHY.contains(&key), "{key}: the reason is what makes it an agent of the Library");
                // Mended to the NEW fact (Hermes Agent's skills): a card may read its skills one level below a category folder (`Shape::SkillCategories`), as Hermes Agent's page puts them. The pin asked for plain folders of skills.
                assert!(
                    place.spots.iter().all(|spot| matches!(spot.shape, Shape::SkillDirs | Shape::SkillCategories)) && place.spots.iter().any(|spot| spot.base == Base::Agent),
                    "{key}: folders of skills, one of them its own"
                );
            }
            Cell::Has(place) => {
                let own = place.spots.iter().find(|spot| spot.base == Base::Agent).unwrap_or_else(|| panic!("{key}: no folder of its own"));
                assert_eq!(Some(own.path), spec.skills_subdir, "{key}: the folder of its own is `skills_subdir`");
                assert_eq!(own.shape, Shape::SkillDirs, "{key}");
            }
            Cell::Not(why) => assert_eq!(Some(why), spec.no_skills_reason, "{key}: the reason is the card's"),
            Cell::Unknown => assert!(spec.skills_subdir.is_none(), "{key}: a card with a skills folder reads it"),
        }
        assert_eq!(matches!(spec.customize.skills, Cell::Has(_)), spec.skills_subdir.is_some() || READS_AND_GIVES_NONE.contains(&key), "{key}");
        // Servers: read through the `mcp_*` facts, so only where the card has a file for them.
        assert_eq!(matches!(spec.customize.servers, Cell::Has(_)), spec.mcp_config_rel.is_some(), "{key}: servers");
        // Hooks: read through the hooks slice, and omp, which needs none (it tells Cursio by itself), through the scripts of its own hook folders.
        // MENDED to the new fact: the pin said that a card with no hooks slice reads no hooks, and omp's card now reads its folders.
        assert_eq!(matches!(spec.customize.hooks, Cell::Has(_)), spec.hooks.is_some() || spec.key == "omp", "{key}: hooks");
        if let Some(place) = spec.customize.servers.place() {
            assert_eq!(place.spots.iter().map(|spot| spot.shape).collect::<Vec<_>>(), [Shape::FromCard], "{key} servers");
        }
        // Hooks: Cursio's own come from the hooks slice, and a file that lists the person's own events is a place of its own; omp's are the scripts of
        // its hook folders. MENDED to the new fact: the pin allowed no other shape, and omp is the one card that has this one.
        if let Some(place) = spec.customize.hooks.place() {
            assert!(place.spots.iter().all(|spot| matches!(spot.shape, Shape::FromCard | Shape::HookEvents(_) | Shape::Files(_))), "{key} hooks");
            assert_eq!(place.spots.iter().any(|spot| matches!(spot.shape, Shape::Files(_))), spec.key == "omp", "{key}: only omp's hooks are scripts in folders");
        }
        // Commands: each folder of the card's `prompt_folders` is a place of its own folder, in the shape of its files.
        for (dir, toml) in spec.prompt_folders {
            let want = if *toml { super::customize::TOML } else { super::customize::MD };
            let place = spec.customize.commands.place().unwrap_or_else(|| panic!("{key}: prompt folders and no commands"));
            assert!(place.spots.iter().any(|spot| spot.base == Base::Agent && spot.path == *dir && spot.shape == want), "{key}: {dir}");
        }
    }
}

#[test]
fn the_files_that_the_agent_sheet_reads_for_sure_are_places_of_the_rules_cell() {
    for id in VendorId::ALL {
        let spec = card(id);
        let Some(sheet) = spec.settings_sheet else { continue };
        let key = spec.key;
        for rule in sheet.rules {
            let (base, name) = match rule {
                // A file that is read only when another is not there is not counted: a mark says what is read for sure.
                Rule::File { skip: Some(_), .. } => continue,
                Rule::File { base: RuleBase::Project, name, .. } => (Base::Project, *name),
                Rule::File { base: RuleBase::AgentFolder, name, .. } => (Base::Agent, *name),
                Rule::Folder { dir } => (Base::Project, *dir),
            };
            let place = spec.customize.rules.place().unwrap_or_else(|| panic!("{key}: the sheet has rules and the card has no place for them"));
            let own = place.spots.iter().any(|spot| spot.base == base && spot.path == name);
            let shared = place.shared && SHARED.rules.iter().any(|spot| spot.base == base && spot.path == name);
            assert!(own || shared, "{key}: the sheet reads {name} ({base:?}) and the card's rules do not name it");
        }
    }
}

#[test]
fn the_tenth_card_costs_one_card_here_too() {
    with_tenth(|| {
        let spec = card(VendorId::Tenth);
        assert!(matches!(spec.customize.skills, Cell::Has(_)) && matches!(spec.customize.servers, Cell::Has(_)));
        assert_eq!(spec.customize.subagents.standing(), Standing::DoesNotRead);
        // Its skills folder is not one of the `/` menu's: a place is offered only when its card says so.
        assert!(slash_places(None, Path::new("/h")).iter().all(|read| read.owner != Some(VendorId::Tenth)));
    });
}

/// Where the scan of the `/` menu read before it read the cards (`library::discover_native`, at `ceecb5fb0`), in its order: the owner and the
/// path from the project (`P`) or from the person's home (`H`). Cursor Agent's commands now come before its skills and its rules, as Claude
/// Code's always did: that is the one change of order, and it moves only the place of equal matches among Cursor Agent's own.
const OLD_SCAN: &[(&str, &str, Option<VendorId>)] = &[
    ("P", ".claude/commands", Some(VendorId::Claude)),
    ("P", ".claude/skills", Some(VendorId::Claude)),
    ("P", "CLAUDE.md", Some(VendorId::Claude)),
    ("P", ".claude/CLAUDE.md", Some(VendorId::Claude)),
    ("P", ".cursor/commands", Some(VendorId::Cursor)),
    ("P", ".cursor/skills", Some(VendorId::Cursor)),
    ("P", ".cursor/rules", Some(VendorId::Cursor)),
    ("P", ".agents/skills", None),
    ("P", ".agent/skills", None),
    ("P", ".codex/skills", Some(VendorId::Codex)),
    ("P", ".opencode/skills", Some(VendorId::OpenCode)),
    ("P", ".opencode/skill", Some(VendorId::OpenCode)),
    ("P", ".omp/skills", Some(VendorId::Omp)),
    ("P", ".pi/skills", Some(VendorId::Pi)),
    ("P", "AGENTS.md", None),
    ("H", ".claude/commands", Some(VendorId::Claude)),
    ("H", ".claude/skills", Some(VendorId::Claude)),
    ("H", ".cursor/skills", Some(VendorId::Cursor)),
    ("H", ".agents/skills", None),
    ("H", ".agent/skills", None),
    ("H", ".codex/skills", Some(VendorId::Codex)),
    ("H", ".config/opencode/skills", Some(VendorId::OpenCode)),
    ("H", ".config/opencode/skill", Some(VendorId::OpenCode)),
    ("H", ".omp/skills", Some(VendorId::Omp)),
    ("H", ".omp/agent/skills", Some(VendorId::Omp)),
    ("H", ".pi/agent/skills", Some(VendorId::Pi)),
    // Mended to the NEW fact (Hermes Agent's skills in its Thread's `/` menu): one place more, the last of the person's side, and none of Hermes Agent's folders of a project. The pin ended at `.pi/agent/skills`.
    ("H", ".hermes/skills", Some(VendorId::Hermes)),
];

#[test]
fn the_slash_scan_reads_the_places_that_the_cards_name_in_the_order_it_always_did() {
    let (project, home) = (Path::new("/project"), Path::new("/home/person"));
    let found: Vec<(String, String, Option<VendorId>)> = slash_places(Some(project), home)
        .into_iter()
        .map(|read| {
            let (letter, root) = if read.project { ("P", project) } else { ("H", home) };
            // A path of Windows is told with a backslash, and the table above is written with the slash of the cards' own words.
            (letter.to_string(), read.path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), read.owner)
        })
        .collect();
    let old: Vec<(String, String, Option<VendorId>)> = OLD_SCAN.iter().map(|(a, b, c)| (a.to_string(), b.to_string(), *c)).collect();
    assert_eq!(found, old);
    // With no project there is only the person's side.
    let no_project = slash_places(None, home);
    assert_eq!(no_project.len(), OLD_SCAN.iter().filter(|row| row.0 == "H").count());
    assert!(no_project.iter().all(|read| !read.project));
}

#[test]
fn what_a_card_does_not_offer_to_the_slash_menu_is_not_scanned_by_it() {
    // A Codex prompt is not typed as `/name`, a rule is not run, Cursor Agent's built-in skills are not a person's: all are cells of the
    // slice and none is a place of the `/` menu.
    let places = slash_places(Some(Path::new("/p")), Path::new("/h"));
    for not_there in [".codex/prompts", "skills-cursor", ".claude/agents", "plugins", "managed-skills", "CLAUDE.local.md"] {
        assert!(places.iter().all(|read| !read.path.to_string_lossy().replace('\\', "/").contains(not_there)), "{not_there}");
    }
    // But the slice does hold them.
    let codex = spots_of(Some(VendorId::Codex), Kind::Commands);
    assert!(codex.iter().any(|spot| spot.path == "prompts" && !spot.slash));
    let cursor = spots_of(Some(VendorId::Cursor), Kind::Skills);
    assert!(cursor.iter().any(|spot| spot.base == Base::BuiltIn && spot.path == "skills-cursor" && !spot.slash));
    // Mended to the NEW fact (Grok's skills): Grok's skills have places now, and the `/` menu is offered none of them (a place is offered only where its card says `slash`); the card with no place for a kind is
    // Hermes Agent's plugins (Cursio reads no folder of them). The pin said that Grok had no place of skills.
    assert!(!spots_of(Some(VendorId::Grok), Kind::Skills).is_empty() && spots_of(Some(VendorId::Grok), Kind::Skills).iter().all(|spot| !spot.slash));
    assert!(spots_of(Some(VendorId::Hermes), Kind::Plugins).is_empty() && spots_of(None, Kind::Hooks).is_empty());
}

#[test]
fn omp_reads_the_folders_of_claude_and_codex_after_its_own_so_a_thing_there_wears_its_mark() {
    let omp = card(VendorId::Omp);
    for other in [VendorId::Claude, VendorId::Codex] {
        assert!(also_reads(omp, Kind::Skills, other), "{other:?}");
    }
    assert!(!also_reads(omp, Kind::Skills, VendorId::Cursor));
    // Mended to the NEW fact (omp 19.3.0: "Gemini CLI, Copilot, Cursor, Windsurf, VS Code, and Cline configuration discovery was removed"; `gemini.ts` is not in its `src/discovery/`
    // any more): omp no longer reads `.gemini`, so a skill there is Gemini CLI's alone. The pin said that omp read Gemini CLI's folders after its own.
    assert!(!also_reads(omp, Kind::Skills, VendorId::Gemini));
    assert!(!readers_of(Kind::Skills, Some(VendorId::Gemini)).contains(&VendorId::Omp));
    // A skill in `~/.claude/skills` is Claude Code's, and omp, Cursor Agent and OpenCode read it too (their documents say so).
    assert_eq!(readers_of(Kind::Skills, Some(VendorId::Claude)), [VendorId::Claude, VendorId::Omp, VendorId::Cursor, VendorId::OpenCode]);
    assert_eq!(readers_of(Kind::Skills, Some(VendorId::Codex)), [VendorId::Codex, VendorId::Omp, VendorId::Cursor]);
    // Its own folder is read by itself alone; the cross-agent folder by the four whose documents name it.
    assert_eq!(readers_of(Kind::Skills, Some(VendorId::Omp)), [VendorId::Omp]);
    // Mended to the NEW fact (2026-12-01): Droid's page names all four shared places (`.agents/skills` and `.agent/skills`, in the project and in the home), so it reads them too; Devin's page
    // names `.agents/skills` only, so it lists its own two spots there and not the whole shared set (`droid_slices_tests.rs`, `devin_files_tests.rs`).
    assert_eq!(readers_of(Kind::Skills, None), [VendorId::Codex, VendorId::Pi, VendorId::Cursor, VendorId::OpenCode, VendorId::Droid]);
    // Claude Code does not read AGENTS.md as a rule of its own (only where there is no CLAUDE.md, which the agent sheet says).
    assert!(!readers_of(Kind::Rules, None).contains(&VendorId::Claude));
    // Mended to the NEW fact (pack_grok_real_look_card_m): Grok reads the project's shared rules file too (the guide's page of rules), so it is one of the readers of the shared place.
    // Mended again to the NEW fact (2026-12-01): dsh (its instructions package), Droid, Hermes Agent and Devin (their pages of rules) read the project's shared rules file too.
    assert_eq!(
        readers_of(Kind::Rules, None),
        [VendorId::Codex, VendorId::Pi, VendorId::Cursor, VendorId::OpenCode, VendorId::Grok, VendorId::Dsh, VendorId::Droid, VendorId::Hermes, VendorId::Devin]
    );
}

#[test]
fn the_places_of_one_card_are_named_once_and_never_empty_where_they_are_read_by_path() {
    for id in VendorId::ALL {
        for kind in Kind::ALL {
            let Some(place) = card(id).customize.cell(kind).place() else { continue };
            let mut seen: Vec<(Base, &str)> = Vec::new();
            for spot in place.spots {
                assert!(!spot.path.starts_with('/') && !spot.path.contains(".."), "{id:?} {}: {}", kind.slug(), spot.path);
                assert_eq!(spot.path.is_empty(), spot.shape == Shape::FromCard, "{id:?} {}: only a place read by the card has no path", kind.slug());
                assert!(!seen.contains(&(spot.base, spot.path)), "{id:?} {}: {} is named twice", kind.slug(), spot.path);
                seen.push((spot.base, spot.path));
                // A place offered to the `/` menu is one of three kinds of thing only.
                if spot.slash {
                    assert!(matches!(kind, Kind::Skills | Kind::Commands | Kind::Rules), "{id:?} {}", kind.slug());
                }
            }
        }
    }
    let shared_paths: Vec<&Spot> = SHARED.skills.iter().chain(SHARED.rules).collect();
    assert!(shared_paths.iter().all(|spot| spot.slash));
}

/// An empty stand-in folder for a test that lays files in a home and a project, named for the test and the process. A test of a card that does this in a file that is not called `..._tests.rs`
/// takes its folder from here, since the table of the places of the temporary folder lists the sources that use it and a file of tests that is named so is not one of them.
pub(super) fn stand_in(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-customize-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn dsh_reads_the_instruction_files_its_package_names_in_a_stand_in_home() {
    use crate::customize::{World, read};
    let dir = stand_in("dsh");
    let (home, project) = (dir.join("home"), dir.join("project"));
    let put = |path: std::path::PathBuf, text: &str| {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let own = card(VendorId::Dsh).default_home_in(&home);
    put(own.join("AGENTS.md"), "Use tabs everywhere.\n");
    put(home.join(".agents/AGENTS.md"), "Kept for several agents.\n");
    put(project.join("AGENTS.md"), "Shared rules.\n");
    put(project.join("CLAUDE.md"), "A compatible name.\n");
    // What its package loads and the view does not list: the local overlays, which it reads in a project only.
    put(project.join("AGENTS.local.md"), "Mine.\n");
    put(project.join("CLAUDE.local.md"), "Mine too.\n");
    put(own.join("skills/review/SKILL.md"), "---\nname: review\ndescription: Reviews a diff\n---\nBe strict.");

    let list = read(&World::under(&home, Some(&project)));
    assert!(list.here.contains(&VendorId::Dsh), "{:?}", list.here);
    let reads = |kind: Kind| -> Vec<String> {
        let mut names: Vec<String> =
            list.entries[kind.index()].iter().filter(|entry| entry.readers.contains(&VendorId::Dsh)).map(|entry| entry.name.clone()).collect();
        names.sort();
        names
    };
    let mut rules = ["~/.agents/AGENTS.md", "~/.dsh/AGENTS.md", "AGENTS.md", "CLAUDE.md"].map(String::from).to_vec();
    rules.sort();
    assert_eq!(reads(Kind::Rules), rules, "the two user-global files and the project's two base candidates; no overlay");
    assert_eq!(reads(Kind::Skills), ["review"], "its skills were read before and still are");
    for unread in [Kind::Commands, Kind::Subagents, Kind::Plugins] {
        assert!(reads(unread).is_empty(), "{}: not read", unread.slug());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
