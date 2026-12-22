//! Steps shared by everything that writes posts (the CLI and the app).

use crate::git::Git;
use crate::links;
use crate::model::Author;
use crate::store::Forum;

/// The human at this machine, from git config (or the OS user name). Read
/// once per folder and cached: the app calls this on every verify and reply.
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

/// Normalise a body and pin its file links to HEAD. Returns the body and
/// warnings: links to uncommitted changes, bad links, missing posts.
pub fn prepare_body(f: &Forum, body: &str) -> (String, Vec<String>) {
    let mut warnings = Vec::new();
    let body = body.trim().replace("\r\n", "\n");
    let pinned = match Git::open(&f.root).and_then(|g| g.head().map(|h| (g, h))) {
        Some((git, head)) => {
            let short = head.to_hex_with_len(10).to_string();
            let (pinned, paths) = links::pin(&body, f.name(), &short);
            for p in paths {
                if git.dirty(&f.root, &p) {
                    warnings.push(format!(
                        "{p} differs from HEAD; its link is pinned to {short}, which may not match what you saw"
                    ));
                }
            }
            pinned
        }
        None => body,
    };
    let (ls, bad) = links::scan(&pinned);
    for b in bad {
        warnings.push(format!("{} is not a valid link ({})", b.text, b.reason));
    }
    for l in ls {
        if let links::Target::Post(id) = &l.target {
            if l.is_local(f.name()) && !f.exists(id) {
                warnings.push(format!("[[{id}]] links to a post that does not exist"));
            }
        }
    }
    (pinned, warnings)
}
