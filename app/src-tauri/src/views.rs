//! What the commands send to the UI, and how it is built from the index.

use forum_core::git::Git;
use forum_core::index::{Entry, Index};
use forum_core::render::{self, LinkInfo};
use forum_core::stale::AnchorState;
use forum_core::links::Target;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

#[derive(Serialize)]
pub struct ForumInfo {
    pub name: String,
    pub root: String,
    pub goal: String,
    /// Tags in use, sorted.
    pub tags: Vec<String>,
    /// Names of the repo's own fields in use, sorted.
    pub fields: Vec<String>,
    pub posts: usize,
    /// Entries waiting on the user.
    pub waiting: usize,
    pub errors: Vec<(String, String)>,
    pub has_git: bool,
}

/// Whether `to` names `who`; `human` and `user` are the same person.
fn addressed_to(to: &str, who: &str) -> bool {
    let n = |s: &str| {
        let s = s.trim().to_lowercase();
        if s == "human" {
            "user".to_string()
        } else {
            s
        }
    };
    n(to) == n(who)
}

pub fn tags_in_use(i: &Index) -> Vec<String> {
    let set: BTreeSet<&str> = i.entries.iter().flat_map(|e| e.post.tags.iter().map(String::as_str)).collect();
    set.into_iter().map(String::from).collect()
}

pub fn fields_in_use(i: &Index) -> Vec<String> {
    let set: BTreeSet<&str> = i.entries.iter().flat_map(|e| e.post.fields.iter().map(|(k, _)| k.as_str())).collect();
    set.into_iter().map(String::from).collect()
}

/// Values a field has, most used first.
pub fn field_values(i: &Index, name: &str) -> Vec<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for e in &i.entries {
        if let Some(v) = e.post.field(name) {
            for t in v.texts() {
                *counts.entry(t).or_default() += 1;
            }
        }
    }
    let mut v: Vec<(String, usize)> = counts.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.into_iter().map(|(t, _)| t).collect()
}

pub fn is_waiting_on(e: &Entry, who: &str) -> bool {
    e.waiting && e.post.to.as_deref().is_some_and(|t| addressed_to(t, who))
}

pub fn forum_info(i: &Index) -> ForumInfo {
    ForumInfo {
        name: i.name().to_string(),
        root: i.forum.root.to_string_lossy().to_string(),
        goal: i.forum.config.goal.clone(),
        tags: tags_in_use(i),
        fields: fields_in_use(i),
        posts: i.entries.len(),
        waiting: i.entries.iter().filter(|e| is_waiting_on(e, "user")).count(),
        errors: i.errors.clone(),
        has_git: i.has_git,
    }
}

/// An entry in a list.
#[derive(Serialize, Clone)]
pub struct Summary {
    pub forum: String,
    pub id: String,
    /// The word lists show: comment, task, decision, question, a tag or entry.
    pub label: String,
    /// The title, or the start of the body.
    pub headline: String,
    pub is_comment: bool,
    /// What a comment is on.
    pub on: Option<String>,
    /// The entry at the top of the `on` chain, and its headline.
    pub root: String,
    pub root_headline: String,
    pub to: Option<String>,
    pub waiting: bool,
    pub status: Option<&'static str>,
    pub tags: Vec<String>,
    /// 0 current, 1 stale, 2 superseded.
    pub level: u8,
    pub gone: bool,
    pub agent: bool,
    pub author: String,
    pub created: chrono::DateTime<chrono::Utc>,
    pub last_active: chrono::DateTime<chrono::Utc>,
    /// Direct comments.
    pub comments: usize,
    pub commits: usize,
    pub score: f32,
}

pub fn summary(index: &Index, e: &Entry, score: f32) -> Summary {
    let p = &e.post;
    let root = index.root_of(e);
    Summary {
        forum: index.name().to_string(),
        id: p.id.clone(),
        label: p.label().to_string(),
        headline: p.headline(),
        is_comment: p.is_comment(),
        on: p.on.clone(),
        root: root.post.id.clone(),
        root_headline: root.post.headline(),
        to: p.to.clone(),
        waiting: e.waiting,
        status: p.status.map(|s| s.as_str()),
        tags: p.tags.clone(),
        level: e.level(),
        gone: e.is_gone(),
        agent: p.author.is_agent(),
        author: p.author.short(),
        created: p.created,
        last_active: e.last_active,
        comments: e.comments.len(),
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
    pub forum: String,
    pub path: String,
    pub lines: Option<(u32, u32)>,
    pub sha: String,
    pub state: &'static str,
    pub moved_to: Option<String>,
}

/// An entry or commit the front matter links to.
#[derive(Serialize)]
pub struct LinkOut {
    /// `post` or `commit`.
    pub kind: &'static str,
    pub forum: String,
    pub id: String,
    pub text: String,
    /// 0 current, 1 stale, 2 superseded; 0 for commits.
    pub level: u8,
    pub missing: bool,
}

/// One entry with its comments under it.
#[derive(Serialize)]
pub struct EntryOut {
    #[serde(flatten)]
    pub summary: Summary,
    pub title: Option<String>,
    /// The statuses it may have.
    pub statuses: Vec<&'static str>,
    pub html: String,
    pub body: String,
    pub author_kind: &'static str,
    pub model: Option<String>,
    pub role: Option<String>,
    pub session: Option<String>,
    /// The repo's own fields as `(name, text)`.
    pub fields: Vec<(String, String)>,
    pub files: Vec<AnchorOut>,
    pub links: Vec<LinkOut>,
    pub supersedes: Vec<Summary>,
    pub superseded_by: Vec<Summary>,
    pub incoming: Vec<Summary>,
    /// The task's commits.
    pub commit_list: Vec<forum_core::git::CommitInfo>,
    pub excerpt: Option<String>,
    /// Comments directly on this entry, oldest first.
    pub children: Vec<EntryOut>,
}

#[derive(Serialize)]
pub struct EntryPage {
    /// The entry at the top of the chain asked for.
    pub entry: EntryOut,
    /// The entry that was asked for (a comment inside the tree, or the root).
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

fn entry_out(all: &[&Index], fi: usize, e: &Entry, depth: usize) -> EntryOut {
    let index = all[fi];
    let p = &e.post;
    let lookup = |forum: &str, id: &str| -> Option<(&Index, &Entry)> {
        let ix = all.iter().find(|i| i.name() == forum)?;
        Some((ix, ix.get(id)?))
    };
    let html = render::html(&p.body, index.name(), |_, l| match &l.target {
        Target::Post(id) => LinkInfo {
            post: lookup(l.forum.as_deref().unwrap_or(index.name()), id).map(|(_, t)| (t.post.headline(), t.level())),
            anchor: None,
        },
        Target::File { path, lines, .. } => {
            // The anchor lives on the front-matter ref with the same target.
            let state = p.refs().enumerate().find_map(|(k, r)| {
                let same = r.forum == l.forum
                    && matches!(&r.target, Target::File { path: q, lines: m, .. } if q == path && m == lines);
                if same {
                    e.anchor(k).map(|a| a.state)
                } else {
                    None
                }
            });
            LinkInfo { post: None, anchor: state }
        }
        Target::Commit(_) => LinkInfo { post: None, anchor: None },
    });
    let summaries = |ids: &[String]| -> Vec<Summary> {
        ids.iter().filter_map(|id| index.get(id).map(|t| summary(index, t, 0.0))).collect()
    };
    let files = p
        .files
        .iter()
        .enumerate()
        .filter_map(|(k, l)| {
            let Target::File { path, lines, sha } = &l.target else { return None };
            let a = e.anchor(k);
            Some(AnchorOut {
                forum: l.forum.clone().unwrap_or_else(|| index.name().to_string()),
                path: path.clone(),
                lines: *lines,
                sha: sha.clone().unwrap_or_default(),
                state: a.map(|a| state_name(a.state)).unwrap_or("unknown"),
                moved_to: a.and_then(|a| a.moved_to.clone()),
            })
        })
        .collect();
    let links = p
        .links
        .iter()
        .filter_map(|l| {
            let forum = l.forum.clone().unwrap_or_else(|| index.name().to_string());
            match &l.target {
                Target::Post(id) => {
                    let t = lookup(&forum, id);
                    Some(LinkOut {
                        kind: "post",
                        forum,
                        id: id.clone(),
                        text: t.map(|(_, t)| t.post.headline()).unwrap_or_else(|| id.clone()),
                        level: t.map(|(_, t)| t.level()).unwrap_or(0),
                        missing: t.is_none(),
                    })
                }
                Target::Commit(sha) => Some(LinkOut {
                    kind: "commit",
                    forum,
                    id: sha.clone(),
                    text: format!("@{}", &sha[..sha.len().min(8)]),
                    level: 0,
                    missing: false,
                }),
                Target::File { .. } => None,
            }
        })
        .collect();
    EntryOut {
        summary: summary(index, e, 0.0),
        title: p.title.clone(),
        statuses: if p.is_comment() { Vec::new() } else { p.statuses().iter().map(|s| s.as_str()).collect() },
        html,
        body: p.body.clone(),
        author_kind: if p.author.is_agent() { "agent" } else { "human" },
        model: p.author.model.clone(),
        role: p.author.role.clone(),
        session: p.author.session.clone(),
        fields: p.fields.iter().map(|(k, v)| (k.clone(), v.to_string())).collect(),
        files,
        links,
        supersedes: summaries(&p.supersedes),
        superseded_by: summaries(&e.superseded_by),
        incoming: e.incoming.iter().map(|&i| summary(index, &index.entries[i], 0.0)).collect(),
        commit_list: if p.is_task() { index.commits_of(&p.id).to_vec() } else { Vec::new() },
        excerpt: p.source.as_ref().map(|s| s.excerpt.clone()),
        // Guard against a cycle in `on` chains.
        children: if depth > 40 {
            Vec::new()
        } else {
            e.comments.iter().map(|&c| entry_out(all, fi, &index.entries[c], depth + 1)).collect()
        },
    }
}

pub fn entry(all: &[&Index], fi: usize, id: &str) -> Result<EntryPage, String> {
    let index = all[fi];
    let e = index.get(id).ok_or_else(|| format!("no entry {id} in {}", index.name()))?;
    let root = index.root_of(e);
    Ok(EntryPage { entry: entry_out(all, fi, root, 0), focus: id.to_string() })
}

/// Entries waiting on `who` across the given forums, oldest first.
pub fn waiting(all: &[&Index], who: &str) -> Vec<Summary> {
    let mut out: Vec<Summary> = all
        .iter()
        .flat_map(|ix| ix.entries.iter().filter(|e| is_waiting_on(e, who)).map(|e| summary(ix, e, 0.0)))
        .collect();
    out.sort_by_key(|s| s.created);
    out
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
    Supersedes { old: String },
    Body { body: String },
    Title { title: String },
    Tags { tags: Vec<String> },
    To { to: Option<String> },
    Fields { fields: Vec<(String, String)> },
}
