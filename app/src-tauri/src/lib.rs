//! The app's backend: Tauri commands over forum-core, and a watcher that
//! reloads a forum when its posts or its git HEAD change. The UI never reads
//! files itself; everything goes through these commands.

mod views;

use forum_core::index::Index;
use forum_core::model::{Kind, Post, Status, Verified};
use forum_core::search::{self, Options};
use forum_core::workspace::Workspace;
use forum_core::{query, Forum};
use notify::{RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use views::*;

type R<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Default)]
pub struct Forums {
    list: Vec<Index>,
    /// Files tracked by git per forum, for the `[[` picker. Cleared on reload.
    files: Vec<Option<Vec<String>>>,
}

pub struct AppState {
    forums: Arc<Mutex<Forums>>,
    watch_tx: Mutex<mpsc::Sender<WatchMsg>>,
}

enum WatchMsg {
    Rewatch(Vec<PathBuf>),
}

impl Forums {
    fn find(&self, name: &str) -> R<usize> {
        self.list.iter().position(|i| i.name() == name).ok_or_else(|| format!("no forum named {name}"))
    }
    fn refs(&self) -> Vec<&Index> {
        self.list.iter().collect()
    }
    fn reload(&mut self, i: usize) -> R<()> {
        let forum = Forum::open(&self.list[i].forum.root).map_err(err)?;
        self.list[i] = Index::load(forum).map_err(err)?;
        self.files[i] = None;
        Ok(())
    }
}

fn load_workspace() -> Forums {
    let ws = Workspace::load().unwrap_or_default();
    let (forums, _) = ws.open();
    let list: Vec<Index> = forums.into_iter().filter_map(|f| Index::load(f).ok()).collect();
    let files = vec![None; list.len()];
    Forums { list, files }
}

fn roots(f: &Forums) -> Vec<PathBuf> {
    f.list.iter().map(|i| i.forum.root.clone()).collect()
}

// ---- workspace ----

#[tauri::command]
fn workspace(state: State<AppState>) -> R<Vec<ForumInfo>> {
    let f = state.forums.lock().unwrap();
    Ok(f.list.iter().map(forum_info).collect())
}

#[tauri::command]
fn workspace_add(state: State<AppState>, dir: String, init_name: Option<String>) -> R<Vec<ForumInfo>> {
    let dir = PathBuf::from(dir);
    if let Some(name) = init_name {
        Forum::init(&dir, &name).map_err(err)?;
    }
    let mut ws = Workspace::load().map_err(err)?;
    ws.add(&dir).map_err(err)?;
    ws.save().map_err(err)?;
    let mut f = state.forums.lock().unwrap();
    *f = load_workspace();
    let _ = state.watch_tx.lock().unwrap().send(WatchMsg::Rewatch(roots(&f)));
    Ok(f.list.iter().map(forum_info).collect())
}

#[tauri::command]
fn workspace_remove(state: State<AppState>, name: String) -> R<Vec<ForumInfo>> {
    let mut f = state.forums.lock().unwrap();
    let i = f.find(&name)?;
    let mut ws = Workspace::load().map_err(err)?;
    ws.remove(&f.list[i].forum.root);
    ws.save().map_err(err)?;
    *f = load_workspace();
    let _ = state.watch_tx.lock().unwrap().send(WatchMsg::Rewatch(roots(&f)));
    Ok(f.list.iter().map(forum_info).collect())
}

// ---- reading ----

#[tauri::command]
fn search(state: State<AppState>, query: String, depth: Option<u8>, limit: Option<usize>) -> R<SearchOut> {
    let f = state.forums.lock().unwrap();
    let q = match query::parse(&query) {
        Ok(q) => q,
        Err(e) => return Ok(SearchOut { error: Some(e.to_string()), ..SearchOut::default() }),
    };
    let refs = f.refs();
    let r = search::search(&refs, &q, &Options { depth, limit: limit.unwrap_or(200), ..Options::default() });
    Ok(SearchOut {
        hits: r.hits.iter().map(|h| summary(refs[h.forum], &refs[h.forum].entries[h.entry], h.score)).collect(),
        hidden_stale: r.hidden_stale,
        hidden_superseded: r.hidden_superseded,
        depth: r.depth,
        error: None,
    })
}

#[tauri::command]
fn quick_open(state: State<AppState>, pattern: String, limit: Option<usize>) -> R<Vec<Summary>> {
    let f = state.forums.lock().unwrap();
    let refs = f.refs();
    let hits = search::quick_open(&refs, &pattern, limit.unwrap_or(20));
    Ok(hits.iter().map(|h| summary(refs[h.forum], &refs[h.forum].entries[h.entry], h.score)).collect())
}

#[tauri::command]
fn thread(state: State<AppState>, forum: String, id: String) -> R<ThreadOut> {
    let f = state.forums.lock().unwrap();
    let i = f.find(&forum)?;
    views::thread(&f.refs(), i, &id)
}

#[tauri::command]
fn file_view(state: State<AppState>, forum: String, path: String, sha: Option<String>) -> R<FileOut> {
    let f = state.forums.lock().unwrap();
    let i = f.find(&forum)?;
    views::file(&f.list[i], &path, sha.as_deref())
}

#[tauri::command]
fn commit_view(state: State<AppState>, forum: String, sha: String) -> R<CommitOut> {
    let f = state.forums.lock().unwrap();
    let i = f.find(&forum)?;
    views::commit(&f.list[i], &sha)
}

#[tauri::command]
fn graph(state: State<AppState>) -> R<forum_core::graph::Graph> {
    let f = state.forums.lock().unwrap();
    Ok(forum_core::graph::build(&f.refs()))
}

#[tauri::command]
fn tracker(state: State<AppState>, forum: String) -> R<String> {
    let f = state.forums.lock().unwrap();
    let i = f.find(&forum)?;
    let md = forum_core::tracker::render(&f.list[i], 60);
    Ok(forum_core::render::html(&md, &forum, |_, _| forum_core::render::LinkInfo { post: None, anchor: None }))
}

/// Suggestions for the `[[` picker: posts, files or commits.
#[tauri::command]
fn complete(state: State<AppState>, forum: String, what: String, prefix: String) -> R<Vec<Completion>> {
    let mut f = state.forums.lock().unwrap();
    let i = f.find(&forum)?;
    match what.as_str() {
        "post" => {
            let refs = f.refs();
            let hits = if prefix.trim().is_empty() {
                let q = query::parse("is:root sort:active").map_err(err)?;
                search::search(&[refs[i]], &q, &Options { limit: 20, ..Options::default() }).hits
            } else {
                search::quick_open(&[refs[i]], &prefix, 20)
            };
            Ok(hits
                .iter()
                .map(|h| {
                    let e = &refs[i].entries[h.entry];
                    Completion {
                        insert: e.post.id.clone(),
                        label: e.post.title.clone().unwrap_or_default(),
                        detail: format!("{} {}", e.post.id, e.post.kind),
                    }
                })
                .collect())
        }
        "file" => {
            if f.files[i].is_none() {
                f.files[i] = Some(views::tracked_files(&f.list[i].forum.root));
            }
            let p = prefix.to_lowercase();
            let mut out: Vec<Completion> = f.files[i]
                .as_ref()
                .unwrap()
                .iter()
                .filter(|path| p.is_empty() || fuzzy_path(&path.to_lowercase(), &p))
                .take(30)
                .map(|path| Completion { insert: path.clone(), label: path.clone(), detail: String::new() })
                .collect();
            out.sort_by_key(|c| c.insert.len());
            Ok(out)
        }
        "commit" => Ok(views::recent_commits(&f.list[i].forum.root, &prefix)),
        _ => Err(format!("unknown completion {what}")),
    }
}

/// Every character of `p` appears in order in `path`.
fn fuzzy_path(path: &str, p: &str) -> bool {
    let mut it = path.chars();
    p.chars().all(|c| it.any(|x| x == c))
}

// ---- writing ----

fn reload_and(state: &State<AppState>, f: &mut Forums, i: usize) -> R<()> {
    let _ = state;
    f.reload(i)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn create_post(
    state: State<AppState>,
    forum: String,
    kind: String,
    title: String,
    tags: Vec<String>,
    body: String,
    supersedes: Vec<String>,
    status: Option<String>,
) -> R<WriteOut> {
    let mut f = state.forums.lock().unwrap();
    let i = f.find(&forum)?;
    let fo = f.list[i].forum.clone();
    let kind = Kind::parse(&kind).filter(|k| k.is_root()).ok_or("pick a kind")?;
    let (body, warnings) = forum_core::ops::prepare_body(&fo, &body);
    let author = forum_core::ops::human_author(&fo.root);
    let mut p = Post::new_root(fo.new_id(), kind, title.trim().to_string(), tags, author, body);
    p.supersedes = supersedes;
    if let Some(s) = status {
        p.status = Some(Status::parse(&s).ok_or("unknown status")?);
    }
    fo.create(&p).map_err(err)?;
    reload_and(&state, &mut f, i)?;
    Ok(WriteOut { id: p.id, warnings })
}

#[tauri::command]
fn reply(state: State<AppState>, forum: String, id: String, body: String, answer: bool) -> R<WriteOut> {
    let mut f = state.forums.lock().unwrap();
    let i = f.find(&forum)?;
    let fo = f.list[i].forum.clone();
    let target = fo.read(&id).map_err(err)?;
    let thread = target.thread_id().to_string();
    let kind = if answer { Kind::Answer } else { Kind::Reply };
    let (body, warnings) = forum_core::ops::prepare_body(&fo, &body);
    if body.is_empty() {
        return Err("write something first".into());
    }
    let reply_to = (target.id != thread).then(|| target.id.clone());
    let p = Post::new_reply(fo.new_id(), kind, thread, reply_to, forum_core::ops::human_author(&fo.root), body);
    fo.create(&p).map_err(err)?;
    reload_and(&state, &mut f, i)?;
    Ok(WriteOut { id: p.id, warnings })
}

/// Change one post: status, approve, verify, accept, supersede, body.
#[tauri::command]
fn update_post(state: State<AppState>, forum: String, id: String, change: Change) -> R<()> {
    let mut f = state.forums.lock().unwrap();
    let i = f.find(&forum)?;
    let fo = f.list[i].forum.clone();
    let mut p = fo.read(&id).map_err(err)?;
    match change {
        Change::Status { status } => p.status = Some(Status::parse(&status).ok_or("unknown status")?),
        Change::Approve => p.draft = false,
        Change::Verify => {
            let by = forum_core::ops::human_author(&fo.root).name.unwrap_or_default();
            p.verified = Some(Verified { by, at: forum_core::model::now() });
        }
        Change::Unverify => p.verified = None,
        Change::Accept { answer } => {
            p.accepted = Some(answer);
            p.status = Some(Status::Resolved);
        }
        Change::Supersedes { old } => {
            if !p.supersedes.contains(&old) {
                p.supersedes.push(old);
            }
        }
        Change::Body { body } => {
            if p.author.is_agent() && !p.draft {
                return Err("an agent's published post can't be edited; reply or supersede it".into());
            }
            p.body = forum_core::ops::prepare_body(&fo, &body).0;
        }
        Change::Title { title } => {
            if p.title.is_none() {
                return Err("replies have no title".into());
            }
            p.title = Some(title.trim().to_string());
        }
        Change::Tags { tags } => p.tags = tags,
    }
    fo.save(&p).map_err(err)?;
    reload_and(&state, &mut f, i)
}

#[tauri::command]
fn discard(state: State<AppState>, forum: String, id: String) -> R<()> {
    let mut f = state.forums.lock().unwrap();
    let i = f.find(&forum)?;
    let fo = f.list[i].forum.clone();
    let p = fo.read(&id).map_err(err)?;
    if !p.draft {
        return Err("only drafts can be discarded".into());
    }
    std::fs::remove_file(fo.post_path(&id)).map_err(err)?;
    reload_and(&state, &mut f, i)
}

#[tauri::command]
fn tag_add(state: State<AppState>, forum: String, tag: String) -> R<Vec<String>> {
    let mut f = state.forums.lock().unwrap();
    let i = f.find(&forum)?;
    if !forum_core::config::valid_tag(&tag) {
        return Err("tags are lowercase letters, digits, - or _".into());
    }
    let mut fo = f.list[i].forum.clone();
    if !fo.config.has_tag(&tag) {
        fo.config.tags.push(tag);
        fo.config.tags.sort();
        fo.save_config().map_err(err)?;
    }
    reload_and(&state, &mut f, i)?;
    Ok(f.list[i].forum.config.tags.clone())
}

// ---- watching ----

/// Watch each forum's posts folder and its git HEAD; on a change, reload
/// that forum (debounced) and tell the UI.
fn start_watcher(app: AppHandle, forums: Arc<Mutex<Forums>>) -> mpsc::Sender<WatchMsg> {
    let (tx, rx) = mpsc::channel::<WatchMsg>();
    let (ev_tx, ev_rx) = mpsc::channel::<PathBuf>();
    std::thread::spawn(move || {
        let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(e) = res {
                for p in e.paths {
                    let _ = ev_tx.send(p);
                }
            }
        })
        .ok();
        let mut watched: Vec<PathBuf> = Vec::new();
        loop {
            // Apply watch-list changes.
            while let Ok(WatchMsg::Rewatch(roots)) = rx.try_recv() {
                if let Some(w) = watcher.as_mut() {
                    for p in watched.drain(..) {
                        let _ = w.unwatch(&p);
                    }
                    for r in &roots {
                        for p in [r.join(".forum").join("posts"), r.join(".git")] {
                            if p.exists() && w.watch(&p, RecursiveMode::NonRecursive).is_ok() {
                                watched.push(p);
                            }
                        }
                    }
                }
            }
            // Collect events for a short while, then reload what they touch.
            let Ok(first) = ev_rx.recv_timeout(Duration::from_millis(250)) else { continue };
            let mut paths = vec![first];
            while let Ok(p) = ev_rx.recv_timeout(Duration::from_millis(80)) {
                paths.push(p);
            }
            let relevant = |p: &Path| {
                let s = p.to_string_lossy();
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                (s.contains(".forum") && name.ends_with(".md")) || name == "HEAD" || name == "ORIG_HEAD" || s.contains("refs")
            };
            let mut changed = Vec::new();
            {
                let mut f = forums.lock().unwrap();
                for i in 0..f.list.len() {
                    let root = f.list[i].forum.root.clone();
                    if paths.iter().any(|p| p.starts_with(&root) && relevant(p)) && f.reload(i).is_ok() {
                        changed.push(f.list[i].name().to_string());
                    }
                }
            }
            if !changed.is_empty() {
                let _ = app.emit("forum-changed", changed);
            }
        }
    });
    tx
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let forums = Arc::new(Mutex::new(load_workspace()));
            let tx = start_watcher(app.handle().clone(), forums.clone());
            let _ = tx.send(WatchMsg::Rewatch(roots(&forums.lock().unwrap())));
            app.manage(AppState { forums, watch_tx: Mutex::new(tx) });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            workspace,
            workspace_add,
            workspace_remove,
            search,
            quick_open,
            thread,
            file_view,
            commit_view,
            graph,
            tracker,
            complete,
            create_post,
            reply,
            update_post,
            discard,
            tag_add,
        ])
        .run(tauri::generate_context!())
        .expect("error while running forumia");
}
