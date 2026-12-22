//! What the commands send to the UI, and how it is built from the index.

use forum_core::git::Git;
use forum_core::index::{Entry, Index};
use forum_core::render::{self, LinkInfo};
use forum_core::stale::AnchorState;
use forum_core::links::Target;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize)]
pub struct ForumInfo {
    pub name: String,
    pub root: String,
    pub goal: String,
    pub tags: Vec<String>,
    pub posts: usize,
    pub drafts: usize,
    /// Published agent posts nobody has verified yet.
    pub unverified: usize,
    pub errors: Vec<(String, String)>,
    pub has_git: bool,
}

pub fn forum_info(i: &Index) -> ForumInfo {
    ForumInfo {
        name: i.name().to_string(),
        root: i.forum.root.to_string_lossy().to_string(),
        goal: i.forum.config.goal.clone(),
        tags: i.forum.config.tags.clone(),
        posts: i.entries.len(),
        drafts: i.entries.iter().filter(|e| e.post.draft).count(),
        unverified: i.entries.iter().filter(|e| !e.post.draft && e.post.author.is_agent() && e.post.verified.is_none()).count(),
        errors: i.errors.clone(),
        has_git: i.has_git,
    }
}

/// A post in a list.
#[derive(Serialize, Clone)]
pub struct Summary {
    pub forum: String,
    pub id: String,
    pub kind: &'static str,
    /// The title, or for a reply the start of its body.
    pub title: String,
    pub is_root: bool,
    pub thread: String,
    pub thread_title: String,
    pub status: Option<&'static str>,
    pub tags: Vec<String>,
    /// 0 current, 1 stale, 2 superseded.
    pub level: u8,
    pub gone: bool,
    pub draft: bool,
    pub verified: bool,
    pub agent: bool,
    pub author: String,
    pub created: chrono::DateTime<chrono::Utc>,
    pub last_active: chrono::DateTime<chrono::Utc>,
    pub replies: usize,
    pub commits: usize,
    pub score: f32,
}

fn snippet(s: &str, max: usize) -> String {
    let line = s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    if line.chars().count() > max {
        let mut t: String = line.chars().take(max - 1).collect();
        t.push('…');
        t
    } else {
        line.to_string()
    }
}

pub fn summary(index: &Index, e: &Entry, score: f32) -> Summary {
    let p = &e.post;
    let root = index.root_of(e);
    Summary {
        forum: index.name().to_string(),
        id: p.id.clone(),
        kind: p.kind.as_str(),
        title: p.title.clone().unwrap_or_else(|| snippet(&p.body, 120)),
        is_root: p.is_root(),
        thread: root.post.id.clone(),
        thread_title: root.post.title.clone().unwrap_or_default(),
        status: root.post.status.map(|s| s.as_str()),
        tags: root.post.tags.clone(),
        level: e.level(),
        gone: e.is_gone(),
        draft: p.draft,
        verified: p.verified.is_some(),
        agent: p.author.is_agent(),
        author: p.author.short(),
        created: p.created,
        last_active: e.last_active,
        replies: root.replies.len(),
        commits: index.commits_of(&p.id).len(),
        score,
    }
}

#[derive(Serialize, Default)]
pub struct SearchOut {
    pub hits: Vec<Summary>,
    pub hidden_stale: usize,
    pub hidden_superseded: usize,
    pub depth: u8,
    pub error: Option<String>,
}

#[derive(Serialize)]
pub struct AnchorOut {
    pub path: String,
    pub lines: Option<(u32, u32)>,
    pub sha: String,
    pub state: &'static str,
    pub moved_to: Option<String>,
}

#[derive(Serialize)]
pub struct PostOut {
    #[serde(flatten)]
    pub summary: Summary,
    pub html: String,
    pub body: String,
    pub author_kind: &'static str,
    pub author_name: Option<String>,
    pub model: Option<String>,
    pub role: Option<String>,
    pub session: Option<String>,
    pub verified_by: Option<String>,
    pub reply_to: Option<String>,
    pub accepted: Option<String>,
    pub supersedes: Vec<Summary>,
    pub superseded_by: Vec<Summary>,
    pub linked_from: Vec<Summary>,
    pub anchors: Vec<AnchorOut>,
    /// The task's commits (the summary's `commits` is their count).
    pub commit_list: Vec<forum_core::git::CommitInfo>,
    pub excerpt: Option<String>,
}

#[derive(Serialize)]
pub struct ThreadOut {
    pub root: PostOut,
    pub replies: Vec<PostOut>,
    /// The post that was asked for (a reply, or the root).
    pub focus: String,
}

fn state_name(s: AnchorState) -> &'static str {
    match s {
        AnchorState::Fresh => "fresh",
        AnchorState::Stale => "stale",
        AnchorState::Gone => "gone",
        AnchorState::Unknown => "unknown",
    }
}

fn post_out(all: &[&Index], fi: usize, e: &Entry) -> PostOut {
    let index = all[fi];
    let p = &e.post;
    let lookup = |forum: &str, id: &str| -> Option<(&Index, &Entry)> {
        let ix = all.iter().find(|i| i.name() == forum)?;
        Some((ix, ix.get(id)?))
    };
    let html = render::html(&p.body, index.name(), |i, l| match &l.target {
        Target::Post(id) => LinkInfo {
            post: lookup(l.forum.as_deref().unwrap_or(index.name()), id).map(|(ix, t)| {
                let title = t.post.title.clone().unwrap_or_else(|| {
                    format!("reply in {}", ix.root_of(t).post.title.as_deref().unwrap_or(""))
                });
                (title, t.level())
            }),
            anchor: None,
        },
        _ => LinkInfo { post: None, anchor: e.anchor(i).map(|a| a.state) },
    });
    let summaries = |ids: &[String]| -> Vec<Summary> {
        ids.iter().filter_map(|id| index.get(id).map(|t| summary(index, t, 0.0))).collect()
    };
    PostOut {
        summary: summary(index, e, 0.0),
        html,
        body: p.body.clone(),
        author_kind: if p.author.is_agent() { "agent" } else { "human" },
        author_name: p.author.name.clone(),
        model: p.author.model.clone(),
        role: p.author.role.clone(),
        session: p.author.session.clone(),
        verified_by: p.verified.as_ref().map(|v| v.by.clone()),
        reply_to: p.reply_to.clone(),
        accepted: p.accepted.clone(),
        supersedes: summaries(&p.supersedes),
        superseded_by: summaries(&e.superseded_by),
        linked_from: e.incoming.iter().map(|&i| summary(index, &index.entries[i], 0.0)).collect(),
        anchors: e
            .anchors
            .iter()
            .filter_map(|a| {
                let Target::File { path, lines, sha } = &e.links.get(a.link as usize)?.target else { return None };
                Some(AnchorOut {
                    path: path.clone(),
                    lines: *lines,
                    sha: sha.clone().unwrap_or_default(),
                    state: state_name(a.state),
                    moved_to: a.moved_to.clone(),
                })
            })
            .collect(),
        commit_list: index.commits_of(&p.id).to_vec(),
        excerpt: p.source.as_ref().map(|s| s.excerpt.clone()),
    }
}

pub fn thread(all: &[&Index], fi: usize, id: &str) -> Result<ThreadOut, String> {
    let index = all[fi];
    let e = index.get(id).ok_or_else(|| format!("no post {id} in {}", index.name()))?;
    let root = index.root_of(e);
    Ok(ThreadOut {
        root: post_out(all, fi, root),
        replies: root.replies.iter().map(|&r| post_out(all, fi, &index.entries[r])).collect(),
        focus: id.to_string(),
    })
}

#[derive(Serialize)]
pub struct FileOut {
    pub path: String,
    /// The commit shown (the pinned one, or HEAD).
    pub sha: String,
    pub text: Option<String>,
    /// HEAD's version, when it differs from `text`.
    pub head_text: Option<String>,
    /// `git diff <sha> HEAD` for the file, when it changed.
    pub diff: Option<String>,
    pub moved_to: Option<String>,
    pub gone: bool,
    pub language: String,
}

fn language(path: &str) -> String {
    path.rsplit('.').next().unwrap_or("").to_lowercase()
}

pub fn file(index: &Index, path: &str, sha: Option<&str>) -> Result<FileOut, String> {
    let git = Git::open(&index.forum.root).ok_or("this forum is not in a git repo")?;
    let head = git.head().ok_or("the repo has no commits")?;
    let at = match sha.filter(|s| !s.is_empty()) {
        Some(s) => git.resolve(s).ok_or_else(|| format!("unknown commit {s}"))?,
        None => head,
    };
    let text = git.file_at(at, path).map(|b| String::from_utf8_lossy(&b).into_owned());
    let mut moved_to = None;
    let mut head_path = path.to_string();
    let mut head_text = git.file_at(head, path).map(|b| String::from_utf8_lossy(&b).into_owned());
    if head_text.is_none() {
        if let Some(m) = git.renamed(at, path) {
            head_text = git.file_at(head, &m).map(|b| String::from_utf8_lossy(&b).into_owned());
            head_path = m.clone();
            moved_to = Some(m);
        }
    }
    let gone = head_text.is_none();
    let changed = head_text.is_some() && head_text != text;
    let diff = if changed {
        let out = forum_core::git::command()
            .arg("-C")
            .arg(&index.forum.root)
            .args(["diff", "--no-color", "-M"])
            .arg(at.to_string())
            .arg(head.to_string())
            .arg("--")
            .arg(path)
            .arg(&head_path)
            .output()
            .ok();
        out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).filter(|d| !d.is_empty())
    } else {
        None
    };
    Ok(FileOut {
        path: path.to_string(),
        sha: at.to_hex_with_len(10).to_string(),
        text,
        head_text: if changed { head_text } else { None },
        diff,
        moved_to,
        gone,
        language: language(path),
    })
}

#[derive(Serialize)]
pub struct CommitOut {
    pub sha: String,
    pub author: String,
    pub time: i64,
    pub summary: String,
    pub body: String,
    pub patch: String,
    pub truncated: bool,
}

pub fn commit(index: &Index, sha: &str) -> Result<CommitOut, String> {
    if !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("not a commit id".into());
    }
    let out = forum_core::git::command()
        .arg("-C")
        .arg(&index.forum.root)
        .args(["show", "--no-color", "--stat", "--patch", "--format=%H%x1f%an%x1f%at%x1f%s%x1f%b%x1e"])
        .arg(sha)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let (head, patch) = text.split_once('\u{1e}').unwrap_or((&text, ""));
    let f: Vec<&str> = head.split('\u{1f}').collect();
    const MAX: usize = 400_000;
    let truncated = patch.len() > MAX;
    let mut patch = patch.trim_start_matches('\n').to_string();
    if truncated {
        let mut cut = MAX;
        while !patch.is_char_boundary(cut) {
            cut -= 1;
        }
        patch.truncate(cut);
    }
    Ok(CommitOut {
        sha: f.first().unwrap_or(&"").to_string(),
        author: f.get(1).unwrap_or(&"").to_string(),
        time: f.get(2).and_then(|t| t.parse().ok()).unwrap_or(0),
        summary: f.get(3).unwrap_or(&"").to_string(),
        body: f.get(4).unwrap_or(&"").trim().to_string(),
        patch,
        truncated,
    })
}

pub fn tracked_files(root: &Path) -> Vec<String> {
    forum_core::git::command()
        .arg("-C")
        .arg(root)
        .args(["ls-files", "--cached", "--others", "--exclude-standard"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.starts_with(".forum/")).map(String::from).collect())
        .unwrap_or_default()
}

#[derive(Serialize)]
pub struct Completion {
    /// What goes inside `[[ ]]`.
    pub insert: String,
    pub label: String,
    pub detail: String,
}

pub fn recent_commits(root: &Path, prefix: &str) -> Vec<Completion> {
    let p = prefix.to_lowercase();
    forum_core::git::command()
        .arg("-C")
        .arg(root)
        .args(["log", "-200", "--format=%h%x09%s"])
        .output()
        .ok()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter_map(|l| l.split_once('\t'))
                .filter(|(h, s)| p.is_empty() || h.starts_with(&p) || s.to_lowercase().contains(&p))
                .take(20)
                .map(|(h, s)| Completion { insert: format!("@{h}"), label: s.to_string(), detail: h.to_string() })
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Serialize)]
pub struct WriteOut {
    pub id: String,
    pub warnings: Vec<String>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Change {
    Status { status: String },
    Approve,
    Verify,
    Unverify,
    Accept { answer: String },
    Supersedes { old: String },
    Body { body: String },
    Title { title: String },
    Tags { tags: Vec<String> },
}
