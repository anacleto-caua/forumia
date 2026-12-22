//! Steps shared by everything that writes entries (the CLI and the app).

use crate::git::Git;
use crate::frontmatter::absorb_mentions;
use crate::links;
use crate::model::{Author, Post};
use crate::store::Forum;

/// The human at this machine, from git config (or the OS user name). Read
/// once per folder and cached: the app calls this on every comment.
pub fn human_author(dir: &std::path::Path) -> Author {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<std::path::PathBuf, Author>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(a) = cache.lock().unwrap().get(dir) {
        return a.clone();
    }
    let a = read_human_author(dir);
    cache.lock().unwrap().insert(dir.to_path_buf(), a.clone());
    a
}

fn read_human_author(dir: &std::path::Path) -> Author {
    let git = |k: &str| {
        crate::git::command()
            .arg("-C")
            .arg(dir)
            .args(["config", k])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let name = git("user.name").or_else(|| env("USERNAME")).or_else(|| env("USER")).unwrap_or_else(|| "someone".into());
    Author::human(name, git("user.email"))
}

/// Get an entry ready to write: normalise the body, pin unpinned code links
/// (in the body and in `files`) to HEAD, copy body mentions the front matter
/// lacks into `files` or `links`, and add the tags it would split from a close
/// existing one. Returns warnings: code with uncommitted changes, bad links,
/// missing entries, near-duplicate tags.
pub fn prepare(f: &Forum, p: &mut Post) -> Vec<String> {
    let mut warnings = Vec::new();
    p.body = p.body.trim().replace("
", "
");
    if let Some((git, head)) = Git::open(&f.root).and_then(|g| g.head().map(|h| (g, h))) {
        let short = head.to_hex_with_len(10).to_string();
        let (pinned, mut paths) = links::pin(&p.body, f.name(), &short);
        p.body = pinned;
        for l in &mut p.files {
            if let links::Target::File { path, sha: s @ None, .. } = &mut l.target {
                if l.forum.as_deref().is_none_or(|x| x == f.name()) {
                    *s = Some(short.clone());
                    paths.push(path.clone());
                }
            }
        }
        paths.sort();
        paths.dedup();
        for path in paths {
            if git.dirty(&f.root, &path) {
                warnings.push(format!(
                    "{path} differs from HEAD; its link is pinned to {short}, which may not match what you saw"
                ));
            }
        }
    }
    let (_, bad) = links::scan(&p.body);
    for b in bad {
        warnings.push(format!("{} is not a valid link ({})", b.text, b.reason));
    }
    absorb_mentions(p);
    for l in p.refs() {
        if let links::Target::Post(id) = &l.target {
            if l.is_local(f.name()) && !f.exists(id) {
                warnings.push(format!("{id} links to an entry that does not exist"));
            }
        }
    }
    warnings
}

/// Tags in use in the forum that are close to `tag` but not the same
/// (`sync` / `syncing`, `ui` / `UI`), so a new tag doesn't split a subject.
pub fn near_tags<'a>(tag: &str, existing: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = existing
        .into_iter()
        .filter(|t| *t != tag && t.len().min(tag.len()) >= 3)
        .filter(|t| crate::text::word_match(tag, t).max(crate::text::word_match(t, tag)) >= 0.7)
        .map(str::to_string)
        .collect();
    out.sort();
    out.dedup();
    out
}
