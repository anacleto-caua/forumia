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
    assert!(!s.contains(&task) && s.contains("+1 stale"), "{s}");
    assert!(ok(&dir, &["show", &task]).contains("change two"), "commit listed");

    ok(&dir, &["status", &task, "done"]);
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
