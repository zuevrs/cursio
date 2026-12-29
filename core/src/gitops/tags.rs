//! The tags of a project: names on commits (`git tag`), listed, made at the commit the folder is on, and taken away, for `cursio git tag` and for the
//! line of the menu behind the three dots that lists them.
//!
//! A tag here is the LOCAL name and nothing else. A new one is never pushed and a deleted one is never taken from a remote: what a remote has is its own, and
//! `git push --tags` or `git push --delete` is a person's word. A name is checked before git is asked (a branch's rules, then git's own: `git
//! check-ref-format`), and is given to git as the name of a tag and never as an option. A tag that is there is never moved or written over.

use super::*;

/// The most tags that `tags` lists, the newest first.
pub const MOST_TAGS: usize = 200;

/// One tag.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag {
    pub name: String,
    /// The commit that the tag names, whole (an annotated tag is followed to its commit).
    pub oid: Oid,
    pub short: String,
    /// It has words and a maker of its own (`git tag -a`), and is not only a name for the commit.
    pub annotated: bool,
    /// The first line of the tag's own words when it has some, and the commit's subject when it has not.
    pub subject: String,
    /// Seconds since 1970: when the tag was made, or when the commit was for a plain one.
    pub time: i64,
    /// It names the commit that the folder is on.
    pub here: bool,
}

/// What `git for-each-ref` is asked for: the name, what the ref holds (`tag` for an annotated one), the object, the commit behind an annotated one,
/// the date, and the first line of the words.
const FORMAT: &str = "--format=%(refname)%1f%(objecttype)%1f%(objectname)%1f%(*objectname)%1f%(creatordate:unix)%1f%(contents:subject)%1e";

/// The tags in what `for-each-ref` said in `FORMAT`, in the order it said them; `head` is the commit that the folder is on.
pub(super) fn tags_in(said: &str, head: Option<&str>) -> Vec<Tag> {
    let mut found = Vec::new();
    // A record ends with the mark and a line break, which git writes after every one: the first line of the words has no line break, so a mark in it ends
    // nothing. A list that was cut may end on the mark alone.
    for record in said.split_inclusive("\x1e\n") {
        // The end of the record is the mark and the line break; a mark before it is the words' own.
        let record = record.strip_suffix("\x1e\n").or_else(|| record.strip_suffix('\x1e')).unwrap_or(record);
        // The words are the person's and may hold the mark that ends a field: they are all that is left of the record after the other five.
        let mut fields = record.trim_start_matches('\n').splitn(6, '\x1f');
        let (Some(refname), Some(kind), Some(object), Some(peeled), Some(time), Some(subject)) =
            (fields.next(), fields.next(), fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let Some(name) = refname.strip_prefix("refs/tags/").filter(|name| !name.is_empty()) else { continue };
        let annotated = kind == "tag";
        let oid = if annotated { peeled } else { object };
        if oid.is_empty() {
            continue;
        }
        found.push(Tag {
            name: name.to_string(),
            oid: oid.to_string(),
            short: oid.chars().take(7).collect(),
            annotated,
            subject: subject.trim().to_string(),
            time: time.parse().unwrap_or(0),
            here: head == Some(oid),
        });
    }
    found
}

/// The commit that the folder is on: none in a project with no commit yet.
fn head_oid(root: &Path) -> Result<Option<Oid>, Error> {
    let ran = git(root, &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"], QUICK, true, None)?;
    if ran.ok() {
        let oid = ran.out().trim().to_string();
        return Ok((!oid.is_empty()).then_some(oid));
    }
    // `--quiet` exits with 1 when there is no such commit; anything else is git refusing the folder or the call. Only the code is read: what git writes besides (a trace that
    // the person has asked of it with `GIT_TRACE`) is no part of the answer.
    if ran.code == Some(1) { Ok(None) } else { Err(failure(&ran)) }
}

/// The tags that match `patterns` (refs, given to `for-each-ref`), the newest first, up to `count`.
fn read(root: &Path, patterns: &[&str], count: usize) -> Result<Vec<Tag>, Error> {
    let limit = format!("--count={count}");
    let mut args = vec!["for-each-ref", "--sort=-creatordate", limit.as_str(), FORMAT];
    args.extend_from_slice(patterns);
    let ran = git_ok(root, &args, QUICK, true, None)?;
    Ok(tags_in(&ran.out(), head_oid(root)?.as_deref()))
}

/// The tags of the project, the newest first, up to `MOST_TAGS`.
pub fn tags(root: &Path) -> Result<Vec<Tag>, Error> {
    read(root, &["refs/tags"], MOST_TAGS)
}

/// The tag of exactly that name, if there is one (a name that is a folder of tags, `v1/` for `v1/a`, is none).
fn find(root: &Path, name: &str) -> Result<Option<Tag>, Error> {
    let whole = format!("refs/tags/{name}");
    Ok(read(root, &[&whole], MOST_TAGS)?.into_iter().find(|tag| tag.name == name))
}

/// Whether `name` can be the name of a tag: the rules of a branch's, and then git's own for a name under `refs/tags`.
fn tag_name(root: &Path, name: &str) -> Result<(), Error> {
    let bad = || Error::BadTag { name: crate::graphemes::head(&one_line(name), 200).to_string() };
    if !branch_name(name) || name == "HEAD" || name.len() > 255 {
        return Err(bad());
    }
    let whole = format!("refs/tags/{name}");
    let ran = git(root, &["check-ref-format", &whole], QUICK, true, None)?;
    if ran.ok() { Ok(()) } else { Err(bad()) }
}

/// Makes a tag of that name on the commit that the folder is on: a plain name for the commit, or with `message` an annotated tag that has words and a
/// maker of its own. A name that is a tag already is `Error::TagExists` and nothing is moved; a name that cannot be one is `Error::BadTag`. Nothing is
/// pushed. The tag is what it says.
pub fn tag_new(root: &Path, name: &str, message: Option<&str>) -> Result<Tag, Error> {
    tag_name(root, name)?;
    if find(root, name)?.is_some() {
        return Err(Error::TagExists { name: name.to_string() });
    }
    let words = message.map(|message| message.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|words| !words.is_empty());
    let mut args = vec!["tag"];
    if let Some(words) = words.as_deref() {
        args.extend(["-a", "-m", words]);
    }
    args.extend([name, "HEAD"]);
    git_ok(root, &args, WRITE, false, None)?;
    find(root, name)?.ok_or_else(|| Error::NoSuchTag { name: name.to_string() })
}

/// Takes a tag away: the name goes and the commit stays (and so does anything a remote has). It is not done without `yes` (`Error::NotConfirmed`, before
/// anything is looked at), and a name that is no tag is `Error::NoSuchTag`. What comes back is the tag as it was, with the commit it named, so that a
/// person can put the name back with `git tag NAME COMMIT`.
pub fn tag_delete(root: &Path, name: &str, yes: bool) -> Result<Tag, Error> {
    if !yes {
        return Err(Error::NotConfirmed);
    }
    tag_name(root, name)?;
    let tag = find(root, name)?.ok_or_else(|| Error::NoSuchTag { name: name.to_string() })?;
    git_ok(root, &["tag", "-d", name], WRITE, false, None)?;
    Ok(tag)
}

/// What `tag_new` and `tag_delete` tell a person, in a line.
pub fn told(tag: &Tag) -> String {
    format!("{} on {} {}", one_line(&tag.name), tag.short, one_line(&tag.subject)).trim_end().to_string()
}

#[cfg(test)]
mod hostile_tests;
