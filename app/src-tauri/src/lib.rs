//! The app's backend: Tauri commands over forum-core, and a watcher that
//! reloads a forum when its posts or its git HEAD change. The UI never reads
//! files itself; everything goes through these commands.

mod views;

use forum_core::index::Index;
use forum_core::model::{Post, Status, Value};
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
fn entry(state: State<AppState>, forum: String, id: String) -> R<EntryPage> {
    let f = state.forums.lock().unwrap();
    let i = f.find(&forum)?;
    views::entry(&f.refs(), i, &id)
}

/// Entries waiting on `who` (the user by default), across the workspace.
#[tauri::command]
fn waiting(state: State<AppState>, who: Option<String>) -> R<Vec<Summary>> {
    let f = state.forums.lock().unwrap();
    Ok(views::waiting(&f.refs(), who.as_deref().unwrap_or("user")))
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
                        label: e.post.headline(),
                        detail: format!("{} {}", e.post.id, e.post.label()),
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
        // Tags in use, for the search bar and the compose form.
        "tag" => {
            let p = prefix.to_lowercase();
            Ok(views::tags_in_use(&f.list[i])
                .into_iter()
                .filter(|t| p.is_empty() || t.contains(&p))
                .take(30)
                .map(|t| Completion { insert: t.clone(), label: t, detail: String::new() })
                .collect())
        }
        // Names of the repo's own fields in use.
        "field" => {
            let p = prefix.to_lowercase();
            Ok(views::fields_in_use(&f.list[i])
                .into_iter()
                .filter(|t| p.is_empty() || t.contains(&p))
                .take(30)
                .map(|t| Completion { insert: t.clone(), label: t, detail: String::new() })
                .collect())
        }
        // Values a field has: `prefix` is `name:` or `name:part`.
        "value" => {
            let (name, part) = prefix.split_once(':').unwrap_or((prefix.as_str(), ""));
            let part = part.to_lowercase();
            Ok(views::field_values(&f.list[i], name)
                .into_iter()
                .filter(|v| part.is_empty() || v.to_lowercase().contains(&part))
                .take(30)
                .map(|v| Completion { insert: v.clone(), label: v, detail: String::new() })
                .collect())
        }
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

/// A field value as the CLI reads it: `true`/`false`, a number, a comma
/// list, else text.
fn parse_value(s: &str) -> Value {
    fn scalar(s: &str) -> Value {
        let s = s.trim();
        match s {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            _ if !s.is_empty()
                && s.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-'))
                && s.parse::<f64>().is_ok() =>
            {
                Value::Num(s.to_string())
            }
            _ => Value::Str(s.to_string()),
        }
    }
    if s.contains(',') {
        Value::List(s.split(',').filter(|x| !x.trim().is_empty()).map(scalar).collect())
    } else {
        scalar(s)
    }
}

/// Read `(name, text)` pairs from the form into fields; blank rows are skipped.
fn parse_fields(fields: Vec<(String, String)>) -> R<Vec<(String, Value)>> {
    let mut out: Vec<(String, Value)> = Vec::new();
    for (k, v) in fields {
        let k = k.trim().to_string();
        if k.is_empty() && v.trim().is_empty() {
            continue;
        }
        if !forum_core::validate::valid_field_name(&k) {
            return Err(format!("{k:?} cannot be a field name; use lowercase letters, digits, - or _"));
        }
        if out.iter().any(|(x, _)| *x == k) {
            return Err(format!("field {k} is there twice"));
        }
        out.push((k, parse_value(&v)));
    }
    Ok(out)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn create_post(
    state: State<AppState>,
    forum: String,
    title: Option<String>,
    tags: Vec<String>,
    to: Option<String>,
    fields: Vec<(String, String)>,
    body: String,
    supersedes: Vec<String>,
    status: Option<String>,
) -> R<WriteOut> {
    let mut f = state.forums.lock().unwrap();
    let i = f.find(&forum)?;
    let fo = f.list[i].forum.clone();
    let title = title.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let mut clean: Vec<String> = Vec::new();
    for t in tags {
        let t = t.trim().trim_start_matches('#').to_lowercase();
        if t.is_empty() || clean.contains(&t) {
            continue;
        }
        if !forum_core::config::valid_tag(&t) {
            return Err(format!("tag {t:?} must be lowercase letters, digits, - or _"));
        }
        clean.push(t);
    }
    let mut p = Post::new(fo.new_id(), title, clean, forum_core::ops::human_author(&fo.root), body);
    p.to = to.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    p.fields = parse_fields(fields)?;
    p.supersedes = supersedes;
    if let Some(s) = status.filter(|s| !s.is_empty()) {
        p.status = Some(Status::parse(&s).ok_or("unknown status")?);
    }
    let mut warnings = forum_core::ops::prepare(&fo, &mut p);
    // A tag nobody uses yet: say so when it is close to one that is in use.
    let in_use = views::tags_in_use(&f.list[i]);
    for t in p.tags.iter().filter(|t| !in_use.contains(t)) {
        let near = forum_core::ops::near_tags(t, in_use.iter().map(String::as_str));
        if !near.is_empty() {
            warnings.push(format!("tag {t} is close to {} (already in use)", near.join(", ")));
        }
    }
    fo.create(&p).map_err(err)?;
    reload_and(&state, &mut f, i)?;
    Ok(WriteOut { id: p.id, warnings })
}

#[tauri::command]
fn comment(state: State<AppState>, forum: String, on: String, body: String) -> R<WriteOut> {
    let mut f = state.forums.lock().unwrap();
    let i = f.find(&forum)?;
    let fo = f.list[i].forum.clone();
    if body.trim().is_empty() {
        return Err("write something first".into());
    }
    let mut p = Post::comment(fo.new_id(), on, forum_core::ops::human_author(&fo.root), body);
    let warnings = forum_core::ops::prepare(&fo, &mut p);
    fo.create(&p).map_err(err)?;
    reload_and(&state, &mut f, i)?;
    Ok(WriteOut { id: p.id, warnings })
}

/// Change one entry: status, supersedes, body, title, tags, to, fields.
#[tauri::command]
fn update_post(state: State<AppState>, forum: String, id: String, change: Change) -> R<()> {
    let mut f = state.forums.lock().unwrap();
    let i = f.find(&forum)?;
    let fo = f.list[i].forum.clone();
    let mut p = fo.read(&id).map_err(err)?;
    match change {
        Change::Status { status } => p.status = Some(Status::parse(&status).ok_or("unknown status")?),
        Change::Supersedes { old } => {
            if !p.supersedes.contains(&old) {
                p.supersedes.push(old);
            }
        }
        Change::Body { body } => {
            if p.author.is_agent() {
                return Err("an agent's entry cannot be edited; comment on it or supersede it".into());
            }
            p.body = body;
            forum_core::ops::prepare(&fo, &mut p);
        }
        Change::Title { title } => {
            let t = title.trim().to_string();
            p.title = (!t.is_empty()).then_some(t);
        }
        Change::Tags { tags } => p.tags = tags,
        Change::To { to } => p.to = to.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()),
        Change::Fields { fields } => p.fields = parse_fields(fields)?,
    }
    fo.save(&p).map_err(err)?;
    reload_and(&state, &mut f, i)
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
            entry,
            waiting,
            file_view,
            commit_view,
            graph,
            tracker,
            complete,
            create_post,
            comment,
            update_post,
        ])
        .run(tauri::generate_context!())
        .expect("error while running forumia");
}
