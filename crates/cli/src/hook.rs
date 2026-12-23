//! Claude Code hooks. Each reads the hook's JSON on stdin and prints either
//! nothing or one JSON object with `additionalContext`. A hook never fails
//! loudly: if there is no forum here, or anything goes wrong, it says nothing.
//!
//! - `session-start`: a short digest of the forum, and the session's model
//!   saved to `CLAUDE_ENV_FILE` for `forum new`.
//! - `session-titles`, `session-titles-3` to `-6`: the further pages of the
//!   titles of what still holds.
//! - `pre-tool-use` (Bash|PowerShell): before a `forum` command runs, record which model
//!   and subagent are running it, so its posts get the right author.
//! - `post-tool-use` (Read|Edit|Write|Bash|PowerShell): name the entries that
//!   link to the file, or to the files a shell command names, once per file per
//!   session.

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
        e if e.starts_with("session-titles") => {
            let page = e.rsplit('-').next().and_then(|n| n.parse().ok()).unwrap_or(2);
            // A resumed session has them from before.
            if v["source"] == "resume" { None } else { Index::load(forum).ok().and_then(|i| titles(&i, page)) }
        }
        "pre-tool-use" => {
            pre_tool_use(&forum, &v);
            None
        }
        "post-tool-use" => post_tool_use(&forum, &v),
        _ => None,
    };
    if let Some(text) = text {
        let name = match event {
            e if e.starts_with("session-") => "SessionStart",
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
    // A resumed session has the list from before.
    let d = digest(&index, true, v["source"] != "resume");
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
    let input = &v["tool_input"];
    let mut files: Vec<String> = match (input["file_path"].as_str(), input["command"].as_str()) {
        (Some(f), _) => relative(&forum.root, Path::new(f)).into_iter().collect(),
        (None, Some(c)) => command_files(&forum.root, Path::new(v["cwd"].as_str()?), c),
        _ => return None,
    };
    files.retain(|f| !f.starts_with(".forum/"));
    // Once per file per session, so repeated reads cost nothing.
    let session = v["session_id"].as_str().map(safe).unwrap_or_default();
    let seen_path = forum.cache_dir().join(format!("seen-{session}.txt"));
    let seen = std::fs::read_to_string(&seen_path).unwrap_or_default();
    files.retain(|f| !seen.lines().any(|l| l == f));
    if files.is_empty() {
        return None;
    }
    let index = Index::load(forum.clone()).ok()?;
    let mut blocks = Vec::new();
    let mut shown = Vec::new();
    let mut more = Vec::new();
    for rel in &files {
        if more.len() == MAX_MORE {
            break;
        }
        if let Some(b) = entries_for(&index, rel) {
            if shown.len() < MAX_FILES {
                blocks.push(b);
                shown.push(rel.as_str());
            } else {
                more.push(rel.as_str());
            }
        }
    }
    // Not marked as seen: opening one of them later still lists its entries.
    if !more.is_empty() {
        blocks.push(format!("forum: entries also linked to {} (`forum about <file>`)", more.join(", ")));
    }
    // The process ends right after; freeing every entry would cost more
    // than the lookup did.
    std::mem::forget(index);
    if shown.is_empty() {
        return None;
    }
    use std::io::Write;
    let _ = std::fs::create_dir_all(forum.cache_dir());
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(&seen_path) {
        let _ = writeln!(f, "{}", shown.join("\n"));
    }
    Some(blocks.join("\n"))
}

/// How many files one shell command can bring up entries for.
const MAX_FILES: usize = 3;
/// How many further files it only names, on one line.
const MAX_MORE: usize = 8;

/// The entries linked to one file, or nothing.
fn entries_for(index: &Index, rel: &str) -> Option<String> {
    let q = query::parse(&format!("file:{rel}")).ok()?;
    let r = search::search(&[index], &q, &Options { limit: 3, ..Options::default() });
    if r.hits.is_empty() && r.hidden_stale == 0 {
        return None;
    }
    let mut lines = vec![format!("forum: entries linked to {rel} (read with `forum show <id>`):")];
    for h in &r.hits {
        let e = &index.entries[h.entry];
        let stale = if e.is_stale() { " (stale)" } else { "" };
        lines.push(format!("- {} {}: {}{stale}", e.post.id, e.post.label(), e.post.headline()));
    }
    if r.hidden_stale > 0 {
        lines.push(format!("- +{} stale (`forum about {rel} --depth 1`)", r.hidden_stale));
    }
    Some(lines.join("\n"))
}

/// The files in the repo that a shell command names (`cat src/a.rs`), in
/// order. Not a shell parser: it splits words, follows `cd`, and keeps the
/// words that are files. Runs after every shell command, so it stays cheap
/// and gives up on long ones.
fn command_files(root: &Path, cwd: &Path, command: &str) -> Vec<String> {
    // A heredoc's text isn't part of the command.
    let command = command.split("<<").next().unwrap_or("");
    let mut dir = cwd.to_path_buf();
    let mut out: Vec<String> = Vec::new();
    let mut looked = 0;
    for words in segments(command) {
        let program = words.first().map(|w| w.rsplit(['/', '\\']).next().unwrap_or(w).to_lowercase());
        match program.as_deref() {
            Some("cd" | "pushd" | "set-location") => {
                if let Some(to) = words.iter().skip(1).find(|w| !w.starts_with('-')) {
                    dir = dir.join(native(to));
                }
                continue;
            }
            // Its arguments cite files; they don't read them.
            Some("forum" | "forum.exe") => continue,
            _ => {}
        }
        for w in words.iter().filter(|w| w.contains(['.', '/', '\\']) && !w.starts_with('-')) {
            looked += 1;
            if looked > 40 {
                return out;
            }
            let path = dir.join(native(w));
            let found = if path.is_file() { vec![path] } else { expand(&dir, &native(w)) };
            for rel in found.iter().filter_map(|p| relative(root, p)) {
                if !out.contains(&rel) {
                    out.push(rel);
                }
            }
        }
    }
    out
}

/// The files a word like `src/*.rs` or `src/*/mod.rs` stands for, sorted as
/// the shell would. Knows `*` and `?`; hidden files only match a pattern that
/// starts with a dot. Reads at most `MAX_LISTED` directory entries.
fn expand(dir: &Path, word: &str) -> Vec<PathBuf> {
    const MAX_LISTED: usize = 2000;
    if !word.contains(['*', '?']) {
        return Vec::new();
    }
    let word = if cfg!(windows) { word.replace('\\', "/") } else { word.to_string() };
    let mut listed = 0;
    let mut found = vec![if word.starts_with('/') { PathBuf::from("/") } else { dir.to_path_buf() }];
    for part in word.split('/').filter(|p| !p.is_empty()) {
        if !part.contains(['*', '?']) {
            // A drive needs its slash, or it means that drive's current folder.
            let part = if part.ends_with(':') { format!("{part}/") } else { part.to_string() };
            found.iter_mut().for_each(|p| p.push(&part));
            continue;
        }
        let mut next = Vec::new();
        for entry in found.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten() {
            listed += 1;
            if listed > MAX_LISTED {
                break;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') == part.starts_with('.') && wildcard(part, &name) {
                next.push(entry.path());
            }
        }
        next.sort();
        found = next;
    }
    found.retain(|p| p.is_file());
    found
}

/// Does `name` match `pattern`, where `*` is any text and `?` one character?
fn wildcard(pattern: &str, name: &str) -> bool {
    let (p, n): (Vec<char>, Vec<char>) = (pattern.chars().collect(), name.chars().collect());
    let (mut i, mut j, mut star) = (0, 0, None);
    while j < n.len() {
        if i < p.len() && p[i] == '*' {
            star = Some((i, j));
            i += 1;
        } else if i < p.len() && (p[i] == '?' || p[i] == n[j]) {
            i += 1;
            j += 1;
        } else if let Some((s, from)) = star {
            i = s + 1;
            j = from + 1;
            star = Some((s, j));
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == '*')
}

/// A command's words, one list per simple command. Quotes group words;
/// `\` is kept, since PowerShell paths use it.
fn segments(command: &str) -> Vec<Vec<String>> {
    let mut all = vec![Vec::new()];
    let mut word = String::new();
    let mut quote = None;
    for c in command.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => word.push(c),
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c.is_whitespace() || ";|&(){}<>=,".contains(c) => {
                if !word.is_empty() {
                    all.last_mut().unwrap().push(std::mem::take(&mut word));
                }
                if ";|&(){}\n".contains(c) {
                    all.push(Vec::new());
                }
            }
            None => word.push(c),
        }
    }
    if !word.is_empty() {
        all.last_mut().unwrap().push(word);
    }
    all
}

/// Git Bash writes `C:\x` as `/c/x`; turn that back on Windows.
fn native(path: &str) -> String {
    let b = path.as_bytes();
    if cfg!(windows) && b.len() > 2 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b'/' {
        return format!("{}:{}", b[1] as char, &path[2..]);
    }
    path.to_string()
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

/// Shown with the list of what still holds: there Claude doesn't load the skill,
/// and would read `--help` for these.
const RECORDING: &str = r#"Recording work, before you commit (complete; no need for --help or the skill):
- `forum new --tags decision -t "..." -b "why" --file path --task "what you did"` (or `--tags finding`; add `--supersedes <id>` when it replaces one). The title states the rule and what it is about: later sessions choose by title what to open. Prints the entry's id, then the task's: start the commit message with the task's.
- `forum new --tags task --status done -t "what you did" -b "..."` when there is nothing to decide.
- `forum new --tags question --to user -t "..." -b "..."` to ask the user.
"#;

/// The entries that still hold: decisions, findings and notes, newest first.
fn holding(index: &Index) -> Vec<&Entry> {
    let mut hold: Vec<&Entry> = index
        .entries
        .iter()
        .filter(|e| !e.is_superseded() && e.post.on.is_none() && !e.post.is_task() && !e.post.is_question() && e.post.status != Some(Status::Resolved))
        .collect();
    hold.sort_by_key(|e| std::cmp::Reverse(e.post.created));
    hold
}

/// Claude Code drops all but a preview of a hook's text over 10,000 UTF-16
/// units, so the titles come in pages, one hook each. The first shares its
/// text with the rest of the digest.
const PAGES: [usize; 6] = [6500, 9500, 9500, 9500, 9500, 9500];

/// All that still holds: with its text while that is little, else by title,
/// one string per page. Claude can't search for a rule it doesn't know of, so
/// it gets the titles to pick from. Empty for an empty memory.
fn standing(index: &Index) -> Vec<String> {
    const MAX_TEXT: usize = 6000;
    let hold = holding(index);
    if hold.is_empty() {
        return Vec::new();
    }
    let stale = |e: &Entry| if e.is_stale() { " (stale)" } else { "" };
    let mut full = String::from("All decisions and findings that still hold, in full; no need to search for more:\n");
    for e in &hold {
        full.push_str(&format!("- {} {}: {}{}", e.post.id, e.post.label(), e.post.headline(), stale(e)));
        // Without a title the headline is the body's first line.
        let body = e.post.body.trim();
        if !body.is_empty() && body != e.post.headline() {
            full.push_str(&format!("\n  {}", body.replace('\n', "\n  ")));
        }
        if !e.comments.is_empty() {
            full.push_str(&format!("\n  +{} comments: `forum show {}`", e.comments.len(), e.post.id));
        }
        full.push('\n');
    }
    if full.chars().count() <= MAX_TEXT {
        return vec![full];
    }

    let units = |s: &str| s.encode_utf16().count();
    let mut pages: Vec<(usize, String)> = Vec::new();
    let mut lines = hold.iter().map(|e| format!("{} {}{}\n", e.post.id, clip(&e.post.headline(), 120), stale(e))).peekable();
    for max in PAGES {
        let (mut n, mut size, mut page) = (0, 0, String::new());
        while let Some(l) = lines.next_if(|l| size + units(l) <= max) {
            size += units(&l);
            page.push_str(&l);
            n += 1;
        }
        if n > 0 {
            pages.push((n, page));
        }
    }
    let listed: usize = pages.iter().map(|p| p.0).sum();
    let mut from = 1;
    let mut out = Vec::new();
    for (i, (n, page)) in pages.iter().enumerate() {
        let to = from + n - 1;
        let mut s = match (i, pages.len()) {
            (0, 1) => format!("Titles of the {} decisions and findings that still hold, newest first.", hold.len()),
            _ => format!("Titles of the {} decisions and findings that still hold, newest first: {from} to {to}.", hold.len()),
        };
        if i == 0 {
            s.push_str(" Go through the whole list before you start: a rule for your work may not use its words. Open every entry that could touch it with `forum show <id> <id> ...`.");
            if pages.len() > 1 {
                s.push_str(" The rest comes in further lists; if they don't, use `forum search`.");
            }
        }
        if i + 1 == pages.len() && listed < hold.len() {
            s.push_str(&format!(" The {} oldest aren't listed: `forum search <words>`.", hold.len() - listed));
        }
        out.push(format!("{s}\n{page}"));
        from = to + 1;
    }
    out
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    s.chars().take(max - 1).chain(['…']).collect()
}

/// A further page of the titles, counted from 1, for a hook of its own.
pub fn titles(index: &Index, page: usize) -> Option<String> {
    standing(index).into_iter().nth(page.checked_sub(1)?)
}

/// A short summary for an agent starting a session: what the user wrote
/// since the last one, what waits on them, tasks in progress, open
/// questions. At most ~10 lines, plus with `titles` the first page of what
/// still holds, and nothing at all for an empty forum.
pub fn digest(index: &Index, remember: bool, titles: bool) -> String {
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
                Some(on) => out.push_str(&format!("- {} on {on}: {}\n", e.post.id, clip(&e.post.headline(), 200))),
                None => out.push_str(&format!("- {} {}: {}\n", e.post.id, e.post.label(), clip(&e.post.headline(), 200))),
            }
        }
    }
    let list = |items: &[&Entry], n: usize| {
        let mut s: Vec<String> = items.iter().take(n).map(|e| format!("{} {}", e.post.id, clip(&e.post.headline(), 120))).collect();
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
    let first = if titles { standing(index).into_iter().next() } else { None };
    if let Some(first) = first {
        // Before the titles: a long list ends the text.
        out.push_str(RECORDING);
        out.push_str(&first);
    } else {
        out.push_str("`forum search <words>` finds past decisions and findings; the forum skill has the format and commands.\n");
    }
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
    fn files_in_commands() {
        let root = std::env::temp_dir().join(format!("forumia-cmd-{}", std::process::id()));
        std::fs::create_dir_all(root.join("src")).unwrap();
        for f in ["src/a.rs", "src/b c.rs", "README.md"] {
            std::fs::write(root.join(f), "x").unwrap();
        }
        let f = |cwd: &Path, c: &str| command_files(&root, cwd, c);
        assert_eq!(f(&root, "cat src/a.rs | head -5; sed -n 1,9p README.md"), ["src/a.rs", "README.md"]);
        assert_eq!(f(&root, "cat 'src/b c.rs' > out.txt"), ["src/b c.rs"]);
        assert_eq!(f(&root, "cd src && cat a.rs ../README.md"), ["src/a.rs", "README.md"]);
        assert_eq!(f(&std::env::temp_dir(), &format!("cd \"{}\"; cat src/a.rs", root.display())), ["src/a.rs"]);
        assert_eq!(f(&root, "./target/release/forum.exe new --file src/a.rs"), Vec::<String>::new());
        assert_eq!(f(&root, "cat <<EOF\nsrc/a.rs\nEOF"), Vec::<String>::new());
        assert_eq!(f(&root, "cargo test && ls src"), Vec::<String>::new());
        assert_eq!(f(&root, "cat src/*.rs *.md"), ["src/a.rs", "src/b c.rs", "README.md"]);
        assert_eq!(f(&root, "cat s*/?.rs"), ["src/a.rs"]);
        assert_eq!(f(&root, "cd src; cat ./*.rs"), ["src/a.rs", "src/b c.rs"]);
        assert_eq!(f(&root, "cat src/*.py"), Vec::<String>::new());
        assert_eq!(f(&root, &format!("cat \"{}\"/src/a*", root.display())), ["src/a.rs"]);
        if cfg!(windows) {
            assert_eq!(f(&root, "Get-Content .\\src\\a.rs -TotalCount 5"), ["src/a.rs"]);
            let msys = root.display().to_string().replace('\\', "/").replacen("C:", "/c", 1);
            assert_eq!(f(Path::new("C:/"), &format!("cat {msys}/src/a.rs")), ["src/a.rs"]);
        }
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn relative_paths() {
        let root = std::env::temp_dir();
        let file = root.join("src").join("Main.rs");
        assert_eq!(relative(&root, &file).as_deref(), Some("src/Main.rs"));
        assert_eq!(relative(&root.join("src"), &root.join("other.rs")), None);
    }
}
