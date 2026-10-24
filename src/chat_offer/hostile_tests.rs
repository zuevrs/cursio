//! Text that is not ASCII, put through what lists the skills and commands of the `/` menu (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between clusters.

use super::*;
use crate::testkit::hostile;

use std::path::PathBuf;

#[test]
fn what_a_skill_says_it_does_is_its_first_line_cut_between_clusters_to_a_hundred() {
    hostile::each_cut(0, |text, _| {
        for said in [text.to_string(), hostile::long_of(text, 100), format!("  {text}\n a second line")] {
            let item = NativeItem {
                name: "plan".to_string(),
                description: said.clone(),
                kind: NativeKind::Skill,
                source: NativeSource::Project,
                project_scoped: false,
                path: PathBuf::from("/work/plan/SKILL.md"),
                body: String::new(),
            };
            let about = skills(&[item], "Claude").remove(0).about;
            hostile::assert_cut_whole(said.lines().next().unwrap_or_default().trim(), 100, &about);
        }
    });
}
