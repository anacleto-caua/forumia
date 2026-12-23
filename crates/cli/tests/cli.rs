//! The `forum` binary end to end in a temporary git repo.

use std::path::Path;
use std::process::{Command, Output};

fn forum(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_forum"))
        .current_dir(dir)
        .env("FORUM_AUTHOR", "human")
        .env_remove("CLAUDECODE")
        .args(args)
        .output()
        .unwrap()
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let o = forum(dir, args);
    assert!(o.status.success(), "forum {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

fn git(dir: &Path, args: &[&str]) {
    let s = Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=T", "-c", "user.email=t@t", "-c", "core.autocrlf=false"])
        .args(args)
        .status()
        .unwrap();
    assert!(s.success());
}

fn hook_output(dir: &Path, name: &str, input: &str) -> String {
    use std::io::Write;
    let mut hook = Command::new(env!("CARGO_BIN_EXE_forum"))
        .current_dir(dir)
        .args(["hook", name])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    hook.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    String::from_utf8(hook.wait_with_output().unwrap().stdout).unwrap()
}

#[test]
fn task_lifecycle() {
    let dir = std::env::temp_dir().join(format!("forumia-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    std::fs::write(dir.join("src/a.rs"), "one\ntwo\nthree\n").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "init"]);

    ok(&dir, &["init", "t"]);
    let task = ok(&dir, &["new", "-t", "Parse entries", "--tags", "task,core", "--body", "Lines [[src/a.rs#L2]]"]);
    assert_eq!(task.len(), 6);
    let body = std::fs::read_to_string(dir.join(format!(".forum/posts/{task}.md"))).unwrap();
    assert!(body.contains("[[src/a.rs#L2@"), "link pinned: {body}");
    assert!(body.contains("files:") && body.contains("src/a.rs#L2@"), "mention copied to files: {body}");

    assert!(ok(&dir, &["search", "parse"]).contains(&task));
    assert!(ok(&dir, &["about", "src/a.rs#L2"]).contains(&task));
    ok(&dir, &["status", &task, "doing"]);
    let c = ok(&dir, &["comment", &task, "--body", "Started."]);
    assert!(ok(&dir, &["show", &task]).contains(&c));

    // A question to the user waits until they comment on it.
    let q = ok(&dir, &["new", "-t", "Keep 3?", "--tags", "question", "--to", "user", "--set", "priority=high"]);
    assert!(ok(&dir, &["waiting"]).contains(&q));
    assert!(ok(&dir, &["search", "priority:high"]).contains(&q));
    ok(&dir, &["comment", &q, "--body", "yes"]);
    assert_eq!(ok(&dir, &["waiting"]), "");
    assert!(ok(&dir, &["tags"]).starts_with("task"));

    std::fs::write(dir.join("src/a.rs"), "one
TWO
three
").unwrap();
    git(&dir, &["commit", "-qam", &format!("{task}: change two")]);
    let s = ok(&dir, &["search", "tag:task"]);
    assert!(s.contains(&task) && s.contains("stale"), "open work stays listed: {s}");
    assert!(ok(&dir, &["show", &task]).contains("change two"), "commit listed");

    ok(&dir, &["status", &task, "done"]);
    let s = ok(&dir, &["search", "tag:task"]);
    assert!(!s.contains(&task) && s.contains("+1 stale"), "{s}");
    assert!(ok(&dir, &["tracker"]).contains(&format!("done {task}")));
    let bad = forum(&dir, &["status", &q, "doing"]);
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("not a status"));
    let json: serde_json::Value = serde_json::from_str(&ok(&dir, &["search", "tag:task", "-d", "1", "--json"])).unwrap();
    assert_eq!(json["hits"][0]["id"], task.as_str());
    ok(&dir, &["migrate"]);
    ok(&dir, &["check"]);
    std::fs::remove_dir_all(&dir).ok();
}

/// Who runs `forum` is recorded from any shell tool, so an entry written from
/// PowerShell names its model too.
#[test]
fn install_and_record_author() {
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("forumia-install-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".claude")).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    ok(&dir, &["init", "t"]);

    // Installing over an older install replaces its hooks.
    let old = r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"forum hook pre-tool-use"}]}]}}"#;
    std::fs::write(dir.join(".claude/settings.json"), old).unwrap();
    ok(&dir, &["install", "claude"]);
    let s: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join(".claude/settings.json")).unwrap()).unwrap();
    let pre = s["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(pre.len(), 1, "{pre:?}");
    assert_eq!(pre[0]["matcher"], "Bash|PowerShell");
    assert_eq!(s["hooks"]["PostToolUse"][0]["matcher"], "Read|Edit|Write|Bash|PowerShell");

    let input = serde_json::json!({
        "cwd": dir, "session_id": "s1", "tool_name": "PowerShell", "model": "claude-opus-5-6",
        "tool_input": {"command": "forum new -t x"},
    });
    let mut hook = Command::new(env!("CARGO_BIN_EXE_forum"))
        .current_dir(&dir)
        .args(["hook", "pre-tool-use"])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    hook.stdin.take().unwrap().write_all(input.to_string().as_bytes()).unwrap();
    assert!(hook.wait().unwrap().success());
    let o = Command::new(env!("CARGO_BIN_EXE_forum"))
        .current_dir(&dir)
        .env("CLAUDECODE", "1")
        .env("CLAUDE_CODE_SESSION_ID", "s1")
        .env_remove("FORUM_AUTHOR")
        .env_remove("FORUM_MODEL")
        .args(["new", "-t", "From PowerShell"])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let id = String::from_utf8_lossy(&o.stdout).trim().to_string();
    let post = std::fs::read_to_string(dir.join(format!(".forum/posts/{id}.md"))).unwrap();
    assert!(post.contains("model: claude-opus-5-6"), "{post}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A glob over many files lists the entries of three and names the rest.
#[test]
fn hook_on_a_glob() {
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("forumia-glob-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    ok(&dir, &["init", "t"]);
    for f in ["a", "b", "c", "d", "e"] {
        std::fs::write(dir.join(format!("src/{f}.rs")), "x\n").unwrap();
        if f != "b" {
            ok(&dir, &["new", "-t", &format!("About {f}"), "--file", &format!("src/{f}.rs")]);
        }
    }
    let run = |command: &str| {
        let input = serde_json::json!({ "cwd": dir, "session_id": "g", "tool_name": "Bash", "tool_input": {"command": command} });
        let mut hook = Command::new(env!("CARGO_BIN_EXE_forum"))
            .current_dir(&dir)
            .args(["hook", "post-tool-use"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        hook.stdin.take().unwrap().write_all(input.to_string().as_bytes()).unwrap();
        String::from_utf8(hook.wait_with_output().unwrap().stdout).unwrap()
    };
    let first = run("cat src/*.rs");
    for t in ["About a", "About c", "About d", "also linked to src/e.rs"] {
        assert!(first.contains(t), "{t}: {first}");
    }
    assert!(!first.contains("About e"), "{first}");
    // The file that was only named still brings up its entries when opened.
    assert!(run("cat src/e.rs").contains("About e"));
    assert_eq!(run("cat src/*.rs"), "");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A small forum shows all that holds at session start; a larger one doesn't.
#[test]
fn small_forum_is_shown_whole() {
    let dir = std::env::temp_dir().join(format!("forumia-small-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    ok(&dir, &["init", "t"]);
    let old = ok(&dir, &["new", "--tags", "decision", "-t", "Five retries", "-b", "Because."]);

    // One command for a decision and the finished task it came from.
    let o = forum(&dir, &["new", "--tags", "decision", "-t", "Three retries", "-b", "The lock\nshuts off.", "--supersedes", &old, "--task", "Limit retries"]);
    assert!(o.status.success() && o.stderr.is_empty(), "{o:?}");
    let both = String::from_utf8(o.stdout).unwrap();
    let (new, task) = both.split_once('\n').unwrap();
    let task = task.trim().strip_suffix(" task").unwrap();
    assert!(ok(&dir, &["tracker"]).contains(&format!("done {task}")));
    let shown = ok(&dir, &["show", new, task]);
    assert!(shown.contains("# Three retries") && shown.contains("# Limit retries") && shown.contains(task), "{shown}");
    assert!(!forum(&dir, &["new", "--tags", "task", "-t", "a", "-b", "", "--task", "b"]).status.success());

    // Closing with a note.
    let open = ok(&dir, &["new", "--tags", "task", "-t", "Later", "-b", ""]);
    ok(&dir, &["status", &open, "done", "-b", "Turned out easy."]);
    assert!(ok(&dir, &["show", &open]).contains("Turned out easy."));

    let d = ok(&dir, &["digest"]);
    assert!(d.contains("Recording work") && d.contains("in full") && d.contains("Three retries") && d.contains("  shuts off."), "{d}");
    assert!(!d.contains("Five retries") && !d.contains("Limit retries") && !d.contains("forum search <words>"), "{d}");

    ok(&dir, &["new", "--tags", "finding", "-t", "Long one", "-b", &"word ".repeat(1300)]);
    let d = ok(&dir, &["digest"]);
    assert!(d.contains("Three retries") && d.contains("Long one") && !d.contains("shuts off."), "{d}");

    // No entry has both words: the closest, and only when nothing matches.
    let s = ok(&dir, &["search", "retries", "zebra"]);
    assert!(s.starts_with("no entry has all these words; the closest:") && s.contains("Three retries") && !s.contains("Five retries"), "{s}");
    assert!(!ok(&dir, &["search", "retries"]).contains("closest"));
    assert_eq!(ok(&dir, &["search", "zebra"]), "no matches");

    // A longer memory: every title once, over two hooks that each stay under
    // Claude Code's 10,000 characters.
    let post = |i: usize| {
        let id = format!("2{:05}", i).replace('0', "z");
        let text = format!("---\nid: {id}\ntitle: \"Finding number {i} — {}\"\ntags:\n- finding\nauthor:\n  kind: agent\ncreated: 2026-01-01T00:00:00Z\n---\n\nText.\n", "é".repeat(40));
        std::fs::write(dir.join(".forum/posts").join(format!("{id}.md")), text).unwrap();
    };
    (100..280).for_each(post);
    let hook = |name: &str, source: &str| {
        let o = hook_output(&dir, name, &format!(r#"{{"source":"{source}"}}"#));
        let v: serde_json::Value = serde_json::from_str(&o).unwrap_or_default();
        v["hookSpecificOutput"]["additionalContext"].as_str().unwrap_or("").to_string()
    };
    let (a, b) = (hook("session-start", "startup"), hook("session-titles", "startup"));
    for page in [&a, &b] {
        assert!(!page.is_empty() && page.encode_utf16().count() < 10_000, "{}", page.len());
    }
    let both = format!("{a}{b}");
    assert!(a.contains("Recording work") && a.contains("Three retries") && !both.contains("aren't listed"), "{both}");
    for i in 100..280 {
        assert_eq!(both.matches(&format!("Finding number {i} ")).count(), 1, "{i}");
    }
    assert_eq!(hook("session-titles", "resume"), "");
    assert!(!hook("session-start", "resume").contains("Three retries"));

    // As many as fit in six hooks, and the last says how many are left.
    (280..999).for_each(post);
    let pages: Vec<String> = ["session-start", "session-titles", "session-titles-3", "session-titles-4", "session-titles-5", "session-titles-6"]
        .iter()
        .map(|h| hook(h, "startup"))
        .collect();
    assert!(pages.iter().all(|p| !p.is_empty() && p.encode_utf16().count() < 10_000));
    let ends: Vec<usize> = pages.iter().enumerate().filter(|(_, p)| p.contains("oldest aren't listed")).map(|(i, _)| i).collect();
    assert_eq!(ends, [5]);
    assert_eq!(ok(&dir, &["digest"]).matches("Finding number").count(), pages.concat().matches("Finding number").count());
    let _ = std::fs::remove_dir_all(&dir);
}

/// `forum ... | head` closes the pipe early; that is not an error.
#[test]
fn closed_pipe_is_quiet() {
    let dir = std::env::temp_dir().join(format!("forumia-pipe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    ok(&dir, &["init", "t"]);
    ok(&dir, &["new", "-t", "One", "-b", &"long ".repeat(5000)]);
    for args in [&["search", "One"][..], &["tracker"], &["help-query"]] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_forum"))
            .current_dir(&dir)
            .args(args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stdout.take());
        let o = child.wait_with_output().unwrap();
        assert!(o.status.success(), "{args:?}: {o:?}");
        assert_eq!(String::from_utf8_lossy(&o.stderr), "", "{args:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
