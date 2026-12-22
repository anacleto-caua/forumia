//! The little git the forum needs, read in-process with gix: HEAD, files at a
//! commit, and the log. The `git` executable is used only for rename
//! detection, which is rare (a linked file that no longer exists).

use std::path::{Path, PathBuf};
use std::process::Command;

pub use gix::ObjectId;

/// A `git` process that opens no console window on Windows. The app is a GUI
/// process, so a plain spawn would flash a console and wait on it.
pub fn command() -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new("git");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

pub struct Git {
    repo: gix::Repository,
    /// The forum root relative to the repo's work tree, with a trailing `/`,
    /// or empty when the forum is at the top of the repo.
    prefix: String,
    workdir: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CommitInfo {
    pub sha: String,
    pub summary: String,
    /// Unix seconds.
    pub time: i64,
}

impl Git {
    /// The repo that contains `root`, if any.
    pub fn open(root: &Path) -> Option<Git> {
        let repo = gix::discover(root).ok()?;
        let workdir = crate::store::strip_verbatim(repo.workdir()?.canonicalize().ok()?);
        let root = crate::store::strip_verbatim(root.canonicalize().ok()?);
        let rel = root.strip_prefix(&workdir).ok()?;
        let mut prefix = rel.to_string_lossy().replace('\\', "/");
        if !prefix.is_empty() {
            prefix.push('/');
        }
        Some(Git { repo, prefix, workdir })
    }

    fn repo_path(&self, path: &str) -> String {
        format!("{}{path}", self.prefix)
    }

    pub fn head(&self) -> Option<ObjectId> {
        self.repo.head_id().ok().map(|id| id.detach())
    }

    /// A commit from a full or abbreviated id.
    pub fn resolve(&self, spec: &str) -> Option<ObjectId> {
        let id = self.repo.rev_parse_single(spec).ok()?;
        let commit = id.object().ok()?.peel_to_commit().ok()?;
        Some(commit.id)
    }

    /// The blob id of `path` (relative to the forum root) at `commit`.
    pub fn blob_id(&self, commit: ObjectId, path: &str) -> Option<ObjectId> {
        let commit = self.repo.find_commit(commit).ok()?;
        let tree = commit.tree().ok()?;
        let entry = tree.lookup_entry_by_path(self.repo_path(path)).ok()??;
        entry.mode().is_blob().then(|| entry.object_id())
    }

    pub fn blob(&self, id: ObjectId) -> Option<Vec<u8>> {
        Some(self.repo.find_blob(id).ok()?.data.clone())
    }

    /// File contents at a commit.
    pub fn file_at(&self, commit: ObjectId, path: &str) -> Option<Vec<u8>> {
        self.blob(self.blob_id(commit, path)?)
    }

    /// Commits reachable from `from`, newest first, stopping before `stop`.
    /// Returns `None` in the second slot if `stop` was given but never seen
    /// (history was rewritten), so the caller can rebuild.
    pub fn log(&self, from: ObjectId, stop: Option<ObjectId>) -> (Vec<CommitInfo>, bool) {
        let mut out = Vec::new();
        let Ok(walk) = self.repo.rev_walk([from]).all() else { return (out, stop.is_none()) };
        let mut found_stop = stop.is_none();
        for info in walk {
            let Ok(info) = info else { break };
            if Some(info.id) == stop {
                found_stop = true;
                break;
            }
            let Ok(commit) = info.object() else { continue };
            let summary = commit
                .message_raw_sloppy()
                .to_string()
                .lines()
                .next()
                .unwrap_or("")
                .to_string();
            let time = commit.time().map(|t| t.seconds).unwrap_or(0);
            out.push(CommitInfo { sha: info.id.to_string(), summary, time });
        }
        (out, found_stop)
    }

    /// Where `path` went between `from` and HEAD, if git sees a rename.
    pub fn renamed(&self, from: ObjectId, path: &str) -> Option<String> {
        let out = command()
            .arg("-C")
            .arg(&self.workdir)
            .args(["diff", "--name-status", "-M", "-z"])
            .arg(from.to_string())
            .arg("HEAD")
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let mut fields = text.split('\0');
        let want = self.repo_path(path);
        while let Some(status) = fields.next() {
            if status.starts_with('R') || status.starts_with('C') {
                let (old, new) = (fields.next()?, fields.next()?);
                if status.starts_with('R') && old == want {
                    return new.strip_prefix(&self.prefix).map(str::to_string);
                }
            } else {
                fields.next();
            }
        }
        None
    }

    /// True if the work-tree copy of `path` differs from HEAD (ignoring line
    /// endings), so a link pinned to HEAD would not show what the writer saw.
    pub fn dirty(&self, root: &Path, path: &str) -> bool {
        let Ok(disk) = std::fs::read(root.join(path)) else { return true };
        let Some(head) = self.head().and_then(|h| self.file_at(h, path)) else { return true };
        normalize(&disk) != normalize(&head)
    }
}

fn normalize(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\r' && b.get(i + 1) == Some(&b'\n') {
            i += 1;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// The post id a commit message belongs to: `7k3m9q: add parser` or
/// `7k3m9q (wip): ...`.
pub fn task_of(summary: &str) -> Option<&str> {
    let head = summary.get(..6)?;
    let rest = &summary[6..];
    let rest = rest.strip_prefix(" (wip)").unwrap_or(rest);
    (crate::id::is_id(head) && rest.starts_with(':')).then_some(head)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_ids_in_messages() {
        assert_eq!(task_of("7k3m9q: add parser"), Some("7k3m9q"));
        assert_eq!(task_of("7k3m9q (wip): half"), Some("7k3m9q"));
        assert_eq!(task_of("T2: old style"), None);
        assert_eq!(task_of("chore: x"), None);
        assert_eq!(task_of("answer: no digit"), None);
    }
}
