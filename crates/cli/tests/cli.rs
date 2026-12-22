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

    ok(&dir, &["init", "t", "--tags", "core"]);
    let task = ok(&dir, &["new", "task", "-t", "Parse posts", "--tags", "core", "--body", "Lines [[src/a.rs#L2]]"]);
    assert_eq!(task.len(), 6);
    let body = std::fs::read_to_string(dir.join(format!(".forum/posts/{task}.md"))).unwrap();
    assert!(body.contains("[[src/a.rs#L2@"), "link pinned: {body}");

    assert!(ok(&dir, &["search", "parse"]).contains(&task));
    assert!(ok(&dir, &["about", "src/a.rs#L2"]).contains(&task));
    ok(&dir, &["status", &task, "doing"]);
    let reply = ok(&dir, &["reply", &task, "--body", "Started."]);
    assert!(ok(&dir, &["show", &task]).contains(&reply));

    std::fs::write(dir.join("src/a.rs"), "one\nTWO\nthree\n").unwrap();
    git(&dir, &["commit", "-qam", &format!("{task}: change two")]);
    let s = ok(&dir, &["search", "kind:task"]);
    assert!(!s.contains(&task) && s.contains("+1 stale"), "{s}");
    assert!(ok(&dir, &["show", &task]).contains("change two"), "commit listed");

    ok(&dir, &["status", &task, "done"]);
    assert!(ok(&dir, &["tracker"]).contains(&format!("done {task}")));
    let bad = forum(&dir, &["new", "task", "-t", "x", "--tags", "nope"]);
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("not in forum.yaml"));
    let json: serde_json::Value = serde_json::from_str(&ok(&dir, &["search", "kind:task", "-d", "1", "--json"])).unwrap();
    assert_eq!(json["hits"][0]["id"], task.as_str());
    std::fs::remove_dir_all(&dir).ok();
}
