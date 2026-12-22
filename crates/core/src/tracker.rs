//! The one-minute overview that `TRACKER.md` used to be, generated from the
//! posts: goal, tasks, decisions, open questions, and a dated log.

use crate::index::{Entry, Index};
use crate::model::{Kind, Status};
use chrono::{DateTime, TimeZone, Utc};
use std::fmt::Write;

/// When a task was finished: its newest commit, else its thread's last post.
fn done_at(index: &Index, e: &Entry) -> DateTime<Utc> {
    index
        .commits_of(&e.post.id)
        .first()
        .and_then(|c| Utc.timestamp_opt(c.time, 0).single())
        .map(|t| t.max(e.post.created))
        .unwrap_or(e.last_active)
}

fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

fn status_rank(s: Option<Status>) -> u8 {
    match s {
        Some(Status::Doing) => 0,
        Some(Status::Blocked) => 1,
        Some(Status::Todo) => 2,
        Some(Status::Done) => 3,
        _ => 4,
    }
}

/// The overview as markdown. `log_limit` caps the log (newest kept).
pub fn render(index: &Index, log_limit: usize) -> String {
    let c = &index.forum.config;
    let mut out = String::new();
    let _ = writeln!(out, "# {}: tracker\n", c.name);
    let _ = writeln!(out, "## Goal\n");
    let _ = writeln!(out, "{}\n", if c.goal.trim().is_empty() { "_Not written yet (`goal` in .forum/forum.yaml)._" } else { c.goal.trim() });

    let live = |e: &&Entry| !e.post.draft && !e.is_superseded();

    let mut tasks: Vec<&Entry> = index.entries.iter().filter(|e| e.post.kind == Kind::Task).filter(live).collect();
    tasks.sort_by(|a, b| status_rank(a.post.status).cmp(&status_rank(b.post.status)).then(a.post.created.cmp(&b.post.created)));
    let _ = writeln!(out, "## Tasks\n");
    if tasks.is_empty() {
        let _ = writeln!(out, "_None._\n");
    } else {
        let _ = writeln!(out, "| ID | Task | Status | Tags | Commits |\n| --- | --- | --- | --- | --- |");
        for t in &tasks {
            let p = &t.post;
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} |",
                p.id,
                cell(p.title.as_deref().unwrap_or("")),
                p.status.map(|s| s.as_str()).unwrap_or(""),
                p.tags.join(", "),
                index.commits_of(&p.id).len()
            );
        }
        out.push('\n');
    }

    let mut decisions: Vec<&Entry> = index.entries.iter().filter(|e| e.post.kind == Kind::Decision).filter(live).collect();
    decisions.sort_by_key(|e| e.post.created);
    let _ = writeln!(out, "## Decisions\n");
    if decisions.is_empty() {
        let _ = writeln!(out, "_None._\n");
    } else {
        let _ = writeln!(out, "| Date | Decision | ID |\n| --- | --- | --- |");
        for d in &decisions {
            let _ = writeln!(
                out,
                "| {} | {} | {} |",
                d.post.created.format("%Y-%m-%d"),
                cell(d.post.title.as_deref().unwrap_or("")),
                d.post.id
            );
        }
        out.push('\n');
    }

    let open: Vec<&Entry> = index
        .entries
        .iter()
        .filter(|e| matches!(e.post.kind, Kind::Question | Kind::Finding))
        .filter(|e| e.post.status.is_some_and(|s| s.is_open()))
        .filter(live)
        .collect();
    let _ = writeln!(out, "## Open\n");
    if open.is_empty() {
        let _ = writeln!(out, "_Nothing open._\n");
    } else {
        for e in &open {
            let stale = if e.is_stale() { " (stale)" } else { "" };
            let _ = writeln!(out, "- {} {}: {}{stale}", e.post.id, e.post.kind, e.post.title.as_deref().unwrap_or(""));
        }
        out.push('\n');
    }

    let mut log: Vec<(DateTime<Utc>, String)> = Vec::new();
    for e in index.entries.iter().filter(|e| !e.post.draft && e.post.is_root()) {
        let p = &e.post;
        let title = p.title.as_deref().unwrap_or("");
        match (p.kind, p.status) {
            (Kind::Task, Some(Status::Done)) => log.push((done_at(index, e), format!("done {}: {title}", p.id))),
            (Kind::Decision, _) => log.push((p.created, format!("decided {}: {title}", p.id))),
            (Kind::Question | Kind::Finding, Some(Status::Resolved)) => {
                log.push((e.last_active, format!("resolved {} {}: {title}", p.kind, p.id)))
            }
            _ => {}
        }
    }
    log.sort_by_key(|(t, _)| *t);
    let skip = log.len().saturating_sub(log_limit);
    let _ = writeln!(out, "## Log\n");
    if log.is_empty() {
        let _ = writeln!(out, "_Nothing yet._");
    } else {
        for (t, line) in &log[skip..] {
            let _ = writeln!(out, "- {}: {line}", t.format("%Y-%m-%d"));
        }
    }
    out
}
