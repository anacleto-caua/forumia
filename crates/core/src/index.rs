//! The index: every entry in memory with what can be worked out about it
//! (comments, links both ways, superseded, stale, waiting, a task's
//! commits), kept in a
//! binary snapshot in `.forum/.cache/` so a cold start reads one file.
//!
//! Refreshing lists the posts folder once and re-reads only files whose size
//! or modification time changed. Staleness and the commit log are redone only
//! when HEAD moves, and even then each commit, path and blob is looked up
//! once, and a link whose file didn't change costs nothing.

use crate::error::{Error, Result};
use crate::git::{self, CommitInfo, Git, ObjectId};
use crate::links::{Link, Target};
use crate::model::Post;
use crate::stale::{self, AnchorState};
use crate::store::{FileStamp, Forum};
use crate::text;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use rustc_hash::FxHashMap;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

const SNAPSHOT: &str = "index.bin";
const VOCAB: &str = "vocab.bin";
const SNAPSHOT_VERSION: u32 = 6;

/// What became of the lines a file link points at.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Anchor {
    /// Index of the link in the entry's `links` (the post's `refs()`).
    pub link: u32,
    pub state: AnchorState,
    /// The file's path at HEAD when git saw it renamed.
    pub moved_to: Option<String>,
    /// Blob of the file at the pinned commit, and at HEAD; kept so a new
    /// HEAD only re-diffs files that actually changed.
    old_blob: Option<[u8; 20]>,
    new_blob: Option<[u8; 20]>,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub post: Post,
    pub anchors: Vec<Anchor>,
    /// Entries that list this one in `supersedes`.
    pub superseded_by: Vec<String>,
    /// Comments on this entry (direct ones), oldest first.
    pub comments: Vec<usize>,
    /// The entry at the top of the `on` chain (itself when not a comment, or
    /// when what it comments on is missing).
    pub root: usize,
    /// Entries that link to this one.
    pub incoming: Vec<usize>,
    /// Newest `created` among the entry and every comment under it.
    pub last_active: DateTime<Utc>,
    /// A newer entry with the same label shares a tag with this one.
    pub newer_sibling: bool,
    /// Addressed with `to`, not resolved, and not yet commented on by the
    /// one it is addressed to. DESIGN.md §4.
    pub waiting: bool,
}

impl Entry {
    pub fn id(&self) -> &str {
        &self.post.id
    }
    /// The front-matter links: `files`, then `links`. Anchors number them.
    pub fn links(&self) -> impl Iterator<Item = &Link> {
        self.post.refs()
    }
    pub fn link(&self, i: usize) -> Option<&Link> {
        self.post.refs().nth(i)
    }
    pub fn is_superseded(&self) -> bool {
        !self.superseded_by.is_empty()
    }
    pub fn is_stale(&self) -> bool {
        self.anchors.iter().any(|a| matches!(a.state, AnchorState::Stale | AnchorState::Gone))
    }
    pub fn is_gone(&self) -> bool {
        self.anchors.iter().any(|a| a.state == AnchorState::Gone)
    }
    /// The anchor for the link at `link`, if it is a pinned local file link.
    pub fn anchor(&self, link: usize) -> Option<&Anchor> {
        self.anchors.iter().find(|a| a.link as usize == link)
    }
    /// The entry's state: 0 current, 1 stale, 2 superseded.
    pub fn level(&self) -> u8 {
        if self.is_superseded() {
            2
        } else if self.is_stale() {
            1
        } else {
            0
        }
    }
    /// The search depth that shows this entry. A stale decision still holds
    /// until it is superseded, and open work is still open, so those stay at
    /// 0 and only carry the stale mark. DESIGN.md §4.
    pub fn depth(&self) -> u8 {
        match self.level() {
            1 if self.post.is_decision() || self.post.is_open() => 0,
            l => l,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct CachedFile {
    id: String,
    mtime: (u64, u32),
    size: u64,
    post: Result<Post, String>,
    /// Valid for the snapshot's `head`.
    anchors: Vec<Anchor>,
}

#[derive(Serialize, Deserialize, Default)]
struct Snapshot {
    version: u32,
    /// Sorted by id.
    files: Vec<CachedFile>,
    head: Option<String>,
    commits_head: Option<String>,
    /// Commits whose message starts with a post id, newest first.
    task_commits: Vec<(String, Vec<CommitInfo>)>,
}

/// An inverted index over tokens, built on first text search and cached
/// in `.cache/vocab.bin` under a fingerprint of the post files.
#[derive(Serialize, Deserialize)]
pub struct Vocab {
    pub tokens: Vec<String>,
    /// For each token: (entry, field, count). Fields: 0 title, 1 tags,
    /// 2 body, 3 excerpt, 4 id.
    pub postings: Vec<Vec<(u32, u8, u16)>>,
}

pub struct Index {
    pub forum: Forum,
    pub entries: Vec<Entry>,
    pub by_id: FxHashMap<String, usize>,
    /// Post files that failed to parse: (id, message).
    pub errors: Vec<(String, String)>,
    pub head: Option<String>,
    pub has_git: bool,
    /// Hash of every post file's id, size and time; names this state of the
    /// posts for caches built from them.
    pub fingerprint: u64,
    /// Task id -> its commits, newest first.
    pub task_commits: HashMap<String, Vec<CommitInfo>>,
    vocab: OnceLock<Vocab>,
}

fn stamp_key(t: SystemTime) -> (u64, u32) {
    let d = t.duration_since(UNIX_EPOCH).unwrap_or_default();
    (d.as_secs(), d.subsec_nanos())
}

/// (blob at the pinned commit, blob at HEAD, linked lines).
type DiffKey = (ObjectId, ObjectId, Option<(u32, u32)>);

/// Lookups made while refreshing, so each commit, path and blob is read once.
struct GitCache<'g> {
    git: &'g Git,
    head: ObjectId,
    commits: HashMap<String, Option<ObjectId>>,
    old_blobs: HashMap<(ObjectId, String), Option<ObjectId>>,
    head_blobs: HashMap<String, Option<ObjectId>>,
    texts: HashMap<ObjectId, Option<Rc<String>>>,
    diffs: HashMap<DiffKey, AnchorState>,
}

impl<'g> GitCache<'g> {
    fn new(git: &'g Git, head: ObjectId) -> Self {
        GitCache {
            git,
            head,
            commits: HashMap::new(),
            old_blobs: HashMap::new(),
            head_blobs: HashMap::new(),
            texts: HashMap::new(),
            diffs: HashMap::new(),
        }
    }

    fn commit(&mut self, sha: &str) -> Option<ObjectId> {
        let g = self.git;
        *self.commits.entry(sha.to_string()).or_insert_with(|| g.resolve(sha))
    }

    fn old_blob(&mut self, commit: ObjectId, path: &str) -> Option<ObjectId> {
        let g = self.git;
        *self.old_blobs.entry((commit, path.to_string())).or_insert_with(|| g.blob_id(commit, path))
    }

    fn head_blob(&mut self, path: &str) -> Option<ObjectId> {
        let (g, h) = (self.git, self.head);
        *self.head_blobs.entry(path.to_string()).or_insert_with(|| g.blob_id(h, path))
    }

    fn text(&mut self, blob: ObjectId) -> Option<Rc<String>> {
        let g = self.git;
        self.texts
            .entry(blob)
            .or_insert_with(|| g.blob(blob).map(|b| Rc::new(String::from_utf8_lossy(&b).into_owned())))
            .clone()
    }

    /// Work out an anchor at HEAD. `prior` is the same link's anchor at an
    /// earlier HEAD, when known.
    fn anchor(&mut self, link: u32, sha: &str, path: &str, lines: Option<(u32, u32)>, prior: Option<&Anchor>) -> Anchor {
        let mut a = Anchor { link, state: AnchorState::Unknown, moved_to: None, old_blob: None, new_blob: None };
        // The blob at the pinned commit never changes, so reuse it if known.
        let old_blob = match prior.and_then(|p| p.old_blob) {
            Some(b) => ObjectId::from(b),
            None => {
                let Some(commit) = self.commit(sha) else { return a };
                let Some(b) = self.old_blob(commit, path) else { return a };
                b
            }
        };
        a.old_blob = Some(oid_bytes(old_blob));
        let mut new_blob = self.head_blob(path);
        if new_blob.is_none() {
            if let Some(commit) = self.commit(sha) {
                if let Some(moved) = self.git.renamed(commit, path) {
                    new_blob = self.head_blob(&moved);
                    a.moved_to = Some(moved);
                }
            }
        }
        let Some(new_blob) = new_blob else {
            a.state = AnchorState::Gone;
            return a;
        };
        a.new_blob = Some(oid_bytes(new_blob));
        if let Some(p) = prior {
            if p.old_blob == a.old_blob && p.new_blob == a.new_blob && p.state != AnchorState::Unknown {
                a.state = p.state;
                return a;
            }
        }
        // An edit somewhere in a file says nothing about a citation of the
        // whole file, so only lines go stale.
        a.state = if old_blob == new_blob || lines.is_none() {
            AnchorState::Fresh
        } else {
            let key = (old_blob, new_blob, lines);
            if let Some(&s) = self.diffs.get(&key) {
                s
            } else {
                let s = match (self.text(old_blob), self.text(new_blob)) {
                    (Some(x), Some(y)) if stale::changed(&x, &y, lines) => AnchorState::Stale,
                    (Some(_), Some(_)) => AnchorState::Fresh,
                    _ => AnchorState::Unknown,
                };
                self.diffs.insert(key, s);
                s
            }
        };
        a
    }
}

fn oid_bytes(id: ObjectId) -> [u8; 20] {
    let mut b = [0u8; 20];
    let s = id.as_bytes();
    let n = s.len().min(20);
    b[..n].copy_from_slice(&s[..n]);
    b
}

/// Anchors for every pinned local file link of a post. `prior` pairs each
/// link the post had before with its anchor at the previous HEAD.
fn anchors_for(post: &Result<Post, String>, forum: &str, mut cache: Option<&mut GitCache>, prior: &[(Link, Anchor)]) -> Vec<Anchor> {
    let mut out = Vec::new();
    let Ok(post) = post else { return out };
    for (i, l) in post.refs().enumerate() {
        if !l.is_local(forum) {
            continue;
        }
        let Target::File { path, lines, sha: Some(sha) } = &l.target else { continue };
        let before = prior
            .iter()
            .find(|(pl, _)| pl.target == l.target && pl.forum == l.forum)
            .map(|(_, a)| a);
        out.push(match cache.as_deref_mut() {
            Some(c) => c.anchor(i as u32, sha, path, *lines, before),
            None => Anchor { link: i as u32, state: AnchorState::Unknown, moved_to: None, old_blob: None, new_blob: None },
        });
    }
    out
}

/// Pair a cached file's anchors with the links they belong to.
fn prior_of(f: CachedFile) -> Vec<(Link, Anchor)> {
    let Ok(post) = &f.post else { return Vec::new() };
    f.anchors
        .into_iter()
        .filter_map(|a| post.refs().nth(a.link as usize).map(|l| (l.clone(), a)))
        .collect()
}

impl Index {
    /// Load the forum's index, refreshing it from disk and git, and save the
    /// snapshot if anything changed.
    pub fn load(forum: Forum) -> Result<Index> {
        let path = forum.cache_dir().join(SNAPSHOT);
        let snap: Snapshot = std::fs::read(&path)
            .ok()
            .and_then(|b| postcard::from_bytes::<Snapshot>(&b).ok())
            .filter(|s| s.version == SNAPSHOT_VERSION)
            .unwrap_or_default();
        let (index, bytes) = Index::refresh(forum, snap, true)?;
        if let Some(bytes) = bytes {
            let dir = index.forum.cache_dir();
            if std::fs::create_dir_all(&dir).is_ok() {
                // A failed cache write only costs speed next time.
                let _ = write_bytes(&dir.join(SNAPSHOT), &bytes);
            }
        }
        Ok(index)
    }

    /// Rebuild from scratch, ignoring the snapshot (and not writing one).
    pub fn build(forum: Forum) -> Result<Index> {
        Ok(Index::refresh(forum, Snapshot::default(), false)?.0)
    }

    /// Bring a snapshot up to date. Returns the index, and the new snapshot's
    /// bytes when it changed and `save` is set.
    fn refresh(forum: Forum, mut snap: Snapshot, save: bool) -> Result<(Index, Option<Vec<u8>>)> {
        let mut dirty = snap.version != SNAPSHOT_VERSION;
        snap.version = SNAPSHOT_VERSION;

        // 1. Git HEAD, which decides whether cached anchors still hold.
        let git = Git::open(&forum.root);
        let head_id = git.as_ref().and_then(Git::head);
        let head = head_id.map(|h| h.to_string());
        let same_head = head == snap.head;
        dirty |= !same_head;
        let mut cache = match (&git, head_id) {
            (Some(g), Some(h)) => Some(GitCache::new(g, h)),
            _ => None,
        };

        // 2. Posts: walk the sorted listing beside the sorted snapshot, reusing
        // files whose size and modification time are unchanged.
        let mut stamps: Vec<FileStamp> = forum.list()?;
        stamps.sort_by(|a, b| a.id.cmp(&b.id));
        let fingerprint = fingerprint(&stamps);
        let mut old = std::mem::take(&mut snap.files).into_iter().peekable();
        let mut files = Vec::with_capacity(stamps.len());
        for s in &stamps {
            while old.peek().is_some_and(|f| f.id < s.id) {
                old.next();
                dirty = true; // a post was deleted
            }
            match old.next_if(|f| f.id == s.id) {
                Some(f) if f.mtime == stamp_key(s.mtime) && f.size == s.size => {
                    if same_head {
                        files.push(f);
                    } else {
                        let (id, mtime, size) = (f.id.clone(), f.mtime, f.size);
                        let post = f.post.clone();
                        let prior = prior_of(f);
                        let anchors = anchors_for(&post, forum.name(), cache.as_mut(), &prior);
                        files.push(CachedFile { id, mtime, size, post, anchors });
                    }
                }
                other => {
                    dirty = true;
                    let prior = other.map(prior_of).unwrap_or_default();
                    let mut f = read_file(&forum, s);
                    f.anchors = anchors_for(&f.post, forum.name(), cache.as_mut(), &prior);
                    files.push(f);
                }
            }
        }
        if old.next().is_some() {
            dirty = true;
        }
        drop(cache);

        let mut task_commits: HashMap<String, Vec<CommitInfo>> =
            std::mem::take(&mut snap.task_commits).into_iter().collect();
        if let (Some(g), Some(h)) = (&git, head_id) {
            if snap.commits_head.as_deref() != Some(h.to_string().as_str()) {
                dirty = true;
                let stop = snap.commits_head.as_deref().and_then(|s| ObjectId::from_hex(s.as_bytes()).ok());
                let (mut new, found) = g.log(h, stop);
                if !found {
                    task_commits.clear();
                    new = g.log(h, None).0;
                }
                // `new` is newest first; put it before what was known.
                let mut fresh: HashMap<String, Vec<CommitInfo>> = HashMap::new();
                for c in new {
                    if let Some(t) = git::task_of(&c.summary) {
                        fresh.entry(t.to_string()).or_default().push(c);
                    }
                }
                for (t, mut list) in fresh {
                    list.extend(task_commits.remove(&t).unwrap_or_default());
                    task_commits.insert(t, list);
                }
                snap.commits_head = Some(h.to_string());
            }
        } else if snap.commits_head.is_some() {
            snap.commits_head = None;
            task_commits.clear();
            dirty = true;
        }

        // 3. Save the snapshot before its contents move into the index.
        let bytes = if dirty && save {
            let mut tc: Vec<(String, Vec<CommitInfo>)> =
                task_commits.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            tc.sort_by(|a, b| a.0.cmp(&b.0));
            snap.files = files;
            snap.head = head.clone();
            snap.task_commits = tc;
            let bytes = postcard::to_stdvec(&snap).ok();
            files = std::mem::take(&mut snap.files);
            bytes
        } else {
            None
        };

        // 4. Entries and what links them.
        let mut entries = Vec::with_capacity(files.len());
        let mut errors = Vec::new();
        for f in files {
            match f.post {
                Ok(post) => entries.push(Entry {
                    last_active: post.created,
                    post,
                    anchors: f.anchors,
                    superseded_by: Vec::new(),
                    comments: Vec::new(),
                    root: 0,
                    incoming: Vec::new(),
                    newer_sibling: false,
                    waiting: false,
                }),
                Err(msg) => errors.push((f.id, msg)),
            }
        }
        let mut index = Index {
            forum,
            by_id: FxHashMap::default(),
            entries,
            errors,
            head,
            has_git: git.is_some(),
            task_commits,
            vocab: OnceLock::new(),
            fingerprint,
        };
        index.derive();
        Ok((index, bytes))
    }

    fn derive(&mut self) {
        let e = &mut self.entries;
        e.sort_by(|a, b| a.post.created.cmp(&b.post.created).then_with(|| a.post.id.cmp(&b.post.id)));
        self.by_id = e.iter().enumerate().map(|(i, x)| (x.post.id.clone(), i)).collect();
        let name = self.forum.config.name.clone();
        let n = e.len();
        let parent: Vec<Option<usize>> = e
            .iter()
            .enumerate()
            .map(|(i, x)| x.post.on.as_ref().and_then(|o| self.by_id.get(o)).copied().filter(|&p| p != i))
            .collect();
        for i in 0..n {
            // The top of the `on` chain; a loop leaves the entry its own root.
            let mut root = i;
            let mut steps = 0;
            while let Some(p) = parent[root] {
                steps += 1;
                if p == i || steps > n {
                    root = i;
                    break;
                }
                root = p;
            }
            e[i].root = root;
            if let Some(p) = parent[i] {
                e[p].comments.push(i);
            }
            // Activity rises through every entry above.
            let (c, mut cur, mut steps) = (e[i].post.created, parent[i], 0);
            while let Some(p) = cur.filter(|&p| p != i && steps <= n) {
                if c > e[p].last_active {
                    e[p].last_active = c;
                }
                cur = parent[p];
                steps += 1;
            }
            for k in 0..e[i].post.supersedes.len() {
                if let Some(&j) = self.by_id.get(&e[i].post.supersedes[k]) {
                    let id = e[i].post.id.clone();
                    e[j].superseded_by.push(id);
                }
            }
            for k in 0..e[i].post.links.len() {
                let l = &e[i].post.links[k];
                let Target::Post(id) = &l.target else { continue };
                if !l.is_local(&name) {
                    continue;
                }
                if let Some(&j) = self.by_id.get(id) {
                    if j != i && !e[j].incoming.contains(&i) {
                        e[j].incoming.push(i);
                    }
                }
            }
        }
        // Waiting: no comment anywhere under the entry by the one it is
        // addressed to.
        for i in 0..n {
            let Some(to) = e[i].post.to.as_deref() else { continue };
            if !e[i].post.is_open() {
                continue;
            }
            let mut stack = e[i].comments.clone();
            let (mut answered, mut seen) = (false, 0);
            while let Some(c) = stack.pop() {
                seen += 1;
                if seen > n {
                    break;
                }
                if e[c].post.author.answers_to(&to) {
                    answered = true;
                    break;
                }
                stack.extend(e[c].comments.iter().copied());
            }
            e[i].waiting = !answered;
        }
        // Newer siblings: for each (label, tag), the newest entry's time.
        // Keys borrow from the entries; nothing is allocated per tag.
        let flags: Vec<bool> = {
            let mut newest: FxHashMap<(&str, &str), DateTime<Utc>> = FxHashMap::default();
            for x in e.iter().filter(|x| x.post.is_root()) {
                let label = x.post.label();
                for t in &x.post.tags {
                    let v = newest.entry((label, t.as_str())).or_insert(x.post.created);
                    if x.post.created > *v {
                        *v = x.post.created;
                    }
                }
            }
            e.iter()
                .map(|x| {
                    let label = x.post.label();
                    x.post.is_root()
                        && x.post
                            .tags
                            .iter()
                            .any(|t| newest.get(&(label, t.as_str())).is_some_and(|n| *n > x.post.created))
                })
                .collect()
        };
        for (x, f) in e.iter_mut().zip(flags) {
            x.newer_sibling = f;
        }
    }

    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.by_id.get(id).map(|&i| &self.entries[i])
    }

    pub fn name(&self) -> &str {
        self.forum.name()
    }

    /// The entry at the top of a comment's `on` chain.
    pub fn root_of(&self, e: &Entry) -> &Entry {
        &self.entries[e.root]
    }

    /// Commits that belong to a task.
    pub fn commits_of(&self, id: &str) -> &[CommitInfo] {
        self.task_commits.get(id).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The inverted token index, built on first use. Tokens are not stored
    /// in the snapshot: decoding half a million small strings costs more
    /// than tokenizing again.
    pub fn vocab(&self) -> &Vocab {
        self.vocab.get_or_init(|| {
            let path = self.forum.cache_dir().join(VOCAB);
            if let Some(v) = std::fs::read(&path).ok().and_then(|b| {
                let (fp, v): (u64, Vocab) = postcard::from_bytes(&b).ok()?;
                (fp == self.fingerprint).then_some(v)
            }) {
                return v;
            }
            let v = self.build_vocab();
            if let Ok(bytes) = postcard::to_stdvec(&(self.fingerprint, &v)) {
                let _ = std::fs::create_dir_all(self.forum.cache_dir());
                let _ = write_bytes(&path, &bytes);
            }
            v
        })
    }

    fn build_vocab(&self) -> Vocab {
        {
            let mut words = Interner::default();
            let mut postings: Vec<Vec<(u32, u8, u16)>> = Vec::new();
            let mut seen: Vec<(u32, u8)> = Vec::new();
            for (i, e) in self.entries.iter().enumerate() {
                seen.clear();
                let p = &e.post;
                if let Some(t) = &p.title {
                    text::each_token(t, |w| seen.push((words.id(w), 0)));
                }
                for t in &p.tags {
                    seen.push((words.id(t), 1));
                }
                for (_, v) in &p.fields {
                    for t in v.texts() {
                        text::each_token(&t, |w| seen.push((words.id(w), 1)));
                    }
                }
                text::each_token(&p.body, |w| seen.push((words.id(w), 2)));
                if let Some(s) = &p.source {
                    text::each_token(&s.excerpt, |w| seen.push((words.id(w), 3)));
                }
                seen.push((words.id(&p.id), 4));
                seen.sort_unstable();
                postings.resize_with(words.tokens.len(), Vec::new);
                let mut k = 0;
                while k < seen.len() {
                    let (tok, field) = seen[k];
                    let mut n = 1u16;
                    while k + (n as usize) < seen.len() && seen[k + n as usize] == (tok, field) {
                        n = n.saturating_add(1);
                    }
                    postings[tok as usize].push((i as u32, field, n));
                    k += n as usize;
                }
            }
            Vocab { tokens: words.tokens, postings }
        }
    }
}

#[derive(Default)]
struct Interner {
    ids: HashMap<String, u32>,
    tokens: Vec<String>,
}

impl Interner {
    fn id(&mut self, t: &str) -> u32 {
        if let Some(&id) = self.ids.get(t) {
            return id;
        }
        let id = self.tokens.len() as u32;
        self.ids.insert(t.to_string(), id);
        self.tokens.push(t.to_string());
        id
    }
}

fn read_file(forum: &Forum, s: &FileStamp) -> CachedFile {
    let post = forum.read(&s.id).map_err(|e| match e {
        Error::Parse { msg, .. } => msg,
        other => other.to_string(),
    });
    CachedFile { id: s.id.clone(), mtime: stamp_key(s.mtime), size: s.size, post, anchors: Vec::new() }
}

/// FNV-1a over the sorted file stamps.
fn fingerprint(stamps: &[FileStamp]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: &[u8]| {
        for &x in b {
            h ^= x as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for s in stamps {
        let (secs, nanos) = stamp_key(s.mtime);
        eat(s.id.as_bytes());
        eat(&secs.to_le_bytes());
        eat(&nanos.to_le_bytes());
        eat(&s.size.to_le_bytes());
    }
    h
}

fn write_bytes(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Delete the snapshot, e.g. after a format change.
pub fn clear_cache(forum: &Forum) {
    let _ = std::fs::remove_file(forum.cache_dir().join(SNAPSHOT));
    let _ = std::fs::remove_file(forum.cache_dir().join(VOCAB));
}
