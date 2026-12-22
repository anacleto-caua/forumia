//! Claude Code hooks. Each reads the hook's JSON on stdin and prints either
//! nothing or one JSON object with `additionalContext`. A hook never fails
//! loudly: if there is no forum here, or anything goes wrong, it says nothing.
//!
//! - `session-start`: a short digest of the forum, and the session's model
//!   saved to `CLAUDE_ENV_FILE` for `forum new`.
//! - `pre-tool-use` (Bash|PowerShell): before a `forum` command runs, record which model
//!   and subagent are running it, so its posts get the right author.
//! - `post-tool-use` (Read|Edit|Write): name the posts that link to the file,
//!   once per file per session.

use anyhow::Result;
use crate::out;
use forum_core::index::{Entry, Index};
use forum_core::model::Status;
use forum_core::search::{self, Options};
use forum_core::{query, Forum};
use serde_json::{json, Value};
use std::io::Read;
use std::path::{Path, PathBuf};

pub fn run(event: &str) -> Result<()> {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let v: Value = serde_json::from_str(&input).unwrap_or(Value::Null);
    let cwd = v["cwd"].as_str().map(PathBuf::from).or_else(|| std::env::current_dir().ok());
    let Some(cwd) = cwd else { return Ok(()) };
    let Ok(forum) = Forum::discover(&cwd) else { return Ok(()) };
    let text = match event {
        "session-start" => session_start(&forum, &v),
        "pre-tool-use" => {
            pre_tool_use(&forum, &v);
            None
        }
        "post-tool-use" => post_tool_use(&forum, &v),
        _ => None,
    };
    if let Some(text) = text {
        let name = match event {
            "session-start" => "SessionStart",
            _ => "PostToolUse",
        };
        let out = json!({"hookSpecificOutput": {"hookEventName": name, "additionalContext": text}});
        println!("{out}");
    }
    Ok(())
}

fn session_start(forum: &Forum, v: &Value) -> Option<String> {
    if let (Some(file), Some(model)) = (std::env::var_os("CLAUDE_ENV_FILE"), v["model"].as_str()) {
        if model.chars().all(|c| c.is_ascii_alphanumeric() || "-_.[]".contains(c)) {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(file) {
                let _ = writeln!(f, "export FORUM_MODEL={model}");
            }
        }
    }
    let index = Index::load(forum.clone()).ok()?;
    let d = digest(&index, true);
    (!d.trim().is_empty()).then_some(d)
}

/// Who is about to run a `forum` command, keyed by session. `forum new` and
/// `forum comment` read it back (see `who`).
fn pre_tool_use(forum: &Forum, v: &Value) {
    let cmd = v["tool_input"]["command"].as_str().unwrap_or("");
    if !cmd.contains("forum") {
        return;
    }
    let Some(session) = v["session_id"].as_str() else { return };
    // Hook input names the model since Claude Code 2.1.345. For older
    // versions, record where to look instead: a subagent's transcript has no
    // assistant line yet when this fires, so `who` reads it when `forum` runs.
    let main = v["transcript_path"].as_str().map(PathBuf::from);
    let sub = match (&main, v["agent_id"].as_str()) {
        (Some(m), Some(id)) => Some(m.with_extension("").join("subagents").join(format!("agent-{}", safe(id)))),
        _ => None,
    };
    let rec = json!({
        "model": v["model"].as_str(),
        "agent_type": v["agent_type"].as_str(),
        "transcript": main,
        "subagent": sub,
        "at": chrono::Utc::now().timestamp(),
    });
    let dir = forum.cache_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(format!("who-{}.json", safe(session))), rec.to_string());
}

/// The model of the newest assistant message in a transcript (JSON lines),
/// reading only the file's last 256 KB.
fn last_model(path: &Path) -> Option<String> {
    use std::io::{Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(256 * 1024))).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf);
    text.lines().rev().filter(|l| l.contains("\"assistant\"")).find_map(|l| {
        let v: Value = serde_json::from_str(l).ok()?;
        let m = v["message"]["model"].as_str()?;
        (!m.is_empty() && !m.starts_with('<')).then(|| m.to_string())
    })
}

fn safe(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(64).collect()
}

/// The model and subagent of whoever is running this `forum` command, from
/// the record `pre-tool-use` wrote in the last two minutes. The model comes
/// from the hook input if it had one, else the subagent's transcript, else
/// the alias in the subagent's metadata, else the main transcript.
pub fn who(forum: &Forum, session: &str) -> Option<(Option<String>, Option<String>)> {
    let text = std::fs::read_to_string(forum.cache_dir().join(format!("who-{}.json", safe(session)))).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let at = v["at"].as_i64()?;
    if chrono::Utc::now().timestamp() - at > 120 {
        return None;
    }
    let path = |k: &str| v[k].as_str().map(PathBuf::from);
    let model = v["model"].as_str().map(String::from).or_else(|| match path("subagent") {
        Some(sub) => last_model(&sub.with_extension("jsonl"))
            .or_else(|| {
                let meta: Value = serde_json::from_str(&std::fs::read_to_string(sub.with_extension("meta.json")).ok()?).ok()?;
                meta["model"].as_str().map(String::from)
            })
            .or_else(|| path("transcript").and_then(|m| last_model(&m))),
        None => path("transcript").and_then(|m| last_model(&m)),
    });
    Some((model, v["agent_type"].as_str().map(String::from)))
}

fn post_tool_use(forum: &Forum, v: &Value) -> Option<String> {
    let file = v["tool_input"]["file_path"].as_str()?;
    let rel = relative(&forum.root, Path::new(file))?;
    if rel.starts_with(".forum/") {
        return None;
    }
    // Once per file per session, so repeated reads cost nothing.
    let session = v["session_id"].as_str().map(safe).unwrap_or_default();
    let seen_path = forum.cache_dir().join(format!("seen-{session}.txt"));
    let seen = std::fs::read_to_string(&seen_path).unwrap_or_default();
    if seen.lines().any(|l| l == rel) {
        return None;
    }
    let index = Index::load(forum.clone()).ok()?;
    let q = query::parse(&format!("file:{rel}")).ok()?;
    let r = search::search(&[&index], &q, &Options { limit: 3, ..Options::default() });
    if r.hits.is_empty() && r.hidden_stale == 0 {
        return None;
    }
    {
        use std::io::Write;
        let _ = std::fs::create_dir_all(forum.cache_dir());
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(&seen_path) {
            let _ = writeln!(f, "{rel}");
        }
    }
    let mut lines = vec![format!("forum: entries linked to {rel} (read with `forum show <id>`):")];
    for h in &r.hits {
        let e = &index.entries[h.entry];
        lines.push(format!("- {} {}: {}", e.post.id, e.post.label(), e.post.headline()));
    }
    if r.hidden_stale > 0 {
        lines.push(format!("- +{} stale (`forum about {rel} --depth 1`)", r.hidden_stale));
    }
    // The process ends right after; freeing every entry would cost more
    // than the lookup did.
    std::mem::forget(index);
    Some(lines.join("\n"))
}

/// `path` relative to `root` with forward slashes, if it is inside it.
fn relative(root: &Path, path: &Path) -> Option<String> {
    let norm = |p: &Path| {
        forum_core::store::strip_verbatim(p.canonicalize().unwrap_or_else(|_| p.to_path_buf()))
            .to_string_lossy()
            .replace('\\', "/")
            .to_lowercase()
    };
    let (r, p) = (norm(root), norm(path));
    let original = path.to_string_lossy().replace('\\', "/");
    let rest = p.strip_prefix(&r)?.strip_prefix('/')?;
    // Keep the original casing of the relative part.
    let keep = original.len().checked_sub(rest.len()).map(|i| &original[i..]).filter(|s| s.eq_ignore_ascii_case(rest));
    Some(keep.unwrap_or(rest).to_string())
}

/// A short summary for an agent starting a session: what the user wrote
/// since the last one, what waits on them, tasks in progress, open
/// questions. At most ~10 lines, and nothing at all for an empty forum.
pub fn digest(index: &Index, remember: bool) -> String {
    if index.entries.is_empty() && index.errors.is_empty() {
        return String::new();
    }
    let cache = index.forum.cache_dir();
    let stamp = cache.join("last-digest");
    // The cut: the last session's stamp, else the newest agent entry.
    let cut = std::fs::read_to_string(&stamp)
        .ok()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
        .or_else(|| index.entries.iter().filter(|e| e.post.author.is_agent()).map(|e| e.post.created).max());
    let live: Vec<&Entry> = index.entries.iter().filter(|e| !e.is_superseded()).collect();
    let doing: Vec<&Entry> = live
        .iter()
        .copied()
        .filter(|e| e.post.is_task() && matches!(e.post.status, Some(Status::Doing | Status::Blocked)))
        .collect();
    let todo = live.iter().filter(|e| e.post.is_task() && e.post.status == Some(Status::Todo)).count();
    let open: Vec<&Entry> = live.iter().copied().filter(|e| e.post.is_question() && e.post.is_open()).collect();
    let waiting: Vec<&Entry> = live.iter().copied().filter(|e| out::waits_on(e, "user")).collect();
    let mut new: Vec<&Entry> = match cut {
        Some(t) => index.entries.iter().filter(|e| !e.post.author.is_agent() && e.post.created > t).collect(),
        None => Vec::new(),
    };
    new.sort_by_key(|e| std::cmp::Reverse(e.post.created));
    let mut out = format!(
        "forum `{}` (.forum/): {} entries; {} tasks in progress, {todo} to do, {} open questions, {} waiting on the user.\n",
        index.name(),
        index.entries.len(),
        doing.len(),
        open.len(),
        waiting.len()
    );
    if !new.is_empty() {
        out.push_str(&format!("New from the user since the last session ({}):\n", new.len()));
        for e in new.iter().take(3) {
            match &e.post.on {
                Some(on) => out.push_str(&format!("- {} on {on}: {}\n", e.post.id, e.post.headline())),
                None => out.push_str(&format!("- {} {}: {}\n", e.post.id, e.post.label(), e.post.headline())),
            }
        }
    }
    let list = |items: &[&Entry], n: usize| {
        let mut s: Vec<String> = items.iter().take(n).map(|e| format!("{} {}", e.post.id, e.post.headline())).collect();
        if items.len() > n {
            s.push(format!("+{} more", items.len() - n));
        }
        s.join("; ")
    };
    if !waiting.is_empty() {
        out.push_str(&format!("Waiting on the user: {} ({})\n", waiting.len(), list(&waiting, 3)));
    }
    if !doing.is_empty() {
        out.push_str(&format!("In progress: {}\n", list(&doing, 4)));
    }
    if !open.is_empty() {
        out.push_str(&format!("Open questions: {}\n", open.len()));
    }
    if !index.errors.is_empty() {
        out.push_str(&format!("{} entry files fail to parse; run `forum check`.\n", index.errors.len()));
    }
    out.push_str("`forum search <words>` finds past decisions and findings; the forum skill has the format and commands.\n");
    if remember {
        let _ = std::fs::create_dir_all(&cache);
        let _ = std::fs::write(&stamp, chrono::Utc::now().timestamp().to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths() {
        let root = std::env::temp_dir();
        let file = root.join("src").join("Main.rs");
        assert_eq!(relative(&root, &file).as_deref(), Some("src/Main.rs"));
        assert_eq!(relative(&root.join("src"), &root.join("other.rs")), None);
    }
}
