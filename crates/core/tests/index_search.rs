//! Index and search against a real temporary git repo.

use forum_core::index::Index;
use forum_core::model::{Author, Kind, Post, Status};
use forum_core::query;
use forum_core::search::{self, Options};
use forum_core::Forum;
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=T", "-c", "user.email=t@t", "-c", "core.autocrlf=false", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn temp_repo() -> PathBuf {
    let d = std::env::temp_dir().join(format!("forumia-it-{}", forum_core::id::generate()));
    std::fs::create_dir_all(&d).unwrap();
    git(&d, &["init", "-q", "-b", "main"]);
    d
}

fn lines(n: usize, tag: &str) -> String {
    (1..=n).map(|i| format!("line {i} {tag}\n")).collect()
}

fn root(f: &Forum, kind: Kind, title: &str, tags: &[&str], body: &str) -> Post {
    let p = Post::new_root(
        f.new_id(),
        kind,
        title.into(),
        tags.iter().map(|s| s.to_string()).collect(),
        Author::human("Ana", None),
        body.into(),
    );
    f.create(&p).unwrap();
    p
}

fn ids(index: &Index, q: &str) -> Vec<String> {
    ids_at(index, q, None)
}

fn ids_at(index: &Index, q: &str, depth: Option<u8>) -> Vec<String> {
    let q = query::parse(q).unwrap();
    let r = search::search(&[index], &q, &Options { depth, ..Options::default() });
    let mut v: Vec<String> = r.hits.iter().map(|h| index.entries[h.entry].post.id.clone()).collect();
    v.sort();
    v
}

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v
}

#[test]
fn staleness_commits_and_search() {
    let dir = temp_repo();
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/pair.rs"), lines(20, "a")).unwrap();
    std::fs::write(dir.join("src/old.rs"), lines(5, "o")).unwrap();
    std::fs::write(dir.join("src/moved.rs"), lines(30, "m")).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "init"]);
    let c1 = git(&dir, &["rev-parse", "HEAD"]);
    let c1s = &c1[..10];

    let mut f = Forum::init(&dir, "demo").unwrap();
    f.config.tags = vec!["sync".into(), "ui".into()];
    f.save_config().unwrap();

    let low = root(&f, Kind::Finding, "Retry count in pairing", &["sync"], &format!("See [[src/pair.rs#L2-4@{c1s}]]."));
    let high = root(&f, Kind::Question, "Why the timeout?", &["sync"], &format!("[[src/pair.rs#L15-18@{c1s}]] and [[{}]]", low.id));
    let gone = root(&f, Kind::Note, "Old module", &["ui"], &format!("[[src/old.rs@{c1s}]]"));
    let moved = root(&f, Kind::Note, "Moved module", &["ui"], &format!("[[src/moved.rs#L1-3@{c1s}]]"));
    let task = root(&f, Kind::Task, "Raise pairing retries", &["sync"], "No links here.");
    let mut newer = root(&f, Kind::Decision, "Use three retries", &["sync"], "x");
    let older_decision = root(&f, Kind::Decision, "Use two retries", &["sync"], "y");
    newer.supersedes = vec![older_decision.id.clone()];
    f.save(&newer).unwrap();

    // Fresh: everything current.
    let index = Index::load(f.clone()).unwrap();
    assert!(index.errors.is_empty(), "{:?}", index.errors);
    assert_eq!(index.get(&low.id).unwrap().level(), 0);
    assert_eq!(index.get(&older_decision.id).unwrap().level(), 2);

    // Change line 16 of pair.rs, delete old.rs, rename moved.rs; commit as the task.
    let mut text = lines(20, "a");
    text = text.replace("line 16 a", "line 16 CHANGED");
    std::fs::write(dir.join("src/pair.rs"), text).unwrap();
    std::fs::remove_file(dir.join("src/old.rs")).unwrap();
    git(&dir, &["mv", "src/moved.rs", "src/renamed.rs"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", &format!("{}: change pairing", task.id)]);
    let c2 = git(&dir, &["rev-parse", "HEAD"]);

    let index = Index::load(f.clone()).unwrap();
    let e = |id: &str| index.get(id).unwrap();
    assert_eq!(e(&low.id).level(), 0, "lines 2-4 untouched");
    assert_eq!(e(&high.id).level(), 1, "line 16 changed");
    assert!(e(&gone.id).is_gone());
    assert_eq!(e(&moved.id).level(), 0, "renamed, content same");
    assert_eq!(e(&moved.id).anchors[0].moved_to.as_deref(), Some("src/renamed.rs"));
    assert_eq!(index.commits_of(&task.id).len(), 1);
    assert_eq!(index.commits_of(&task.id)[0].sha, c2);

    // The snapshot round-trips to the same answers.
    let again = Index::load(f.clone()).unwrap();
    assert_eq!(again.get(&high.id).unwrap().level(), 1);
    assert_eq!(again.commits_of(&task.id).len(), 1);

    // Depth.
    let all_sync = ids(&index, "tag:sync");
    assert_eq!(all_sync, sorted(vec![low.id.clone(), task.id.clone(), newer.id.clone()]));
    assert!(ids_at(&index, "tag:sync", Some(1)).contains(&high.id));
    assert!(ids_at(&index, "tag:sync", Some(2)).contains(&older_decision.id));
    let r = search::search(&[&index], &query::parse("tag:sync").unwrap(), &Options::default());
    assert_eq!((r.hidden_stale, r.hidden_superseded), (1, 1));
    assert_eq!(ids(&index, "is:stale"), sorted(vec![high.id.clone(), gone.id.clone()]));

    // Filters.
    assert_eq!(ids(&index, "file:src/pair.rs"), vec![low.id.clone()]);
    assert_eq!(ids(&index, "file:src/pair.rs#L3 depth:1"), vec![low.id.clone()]);
    assert_eq!(ids(&index, "file:src/pair.rs#L16 depth:1"), vec![high.id.clone()]);
    assert_eq!(ids(&index, "file:src/** depth:1").len(), 4);
    assert_eq!(ids(&index, "file:src/renamed.rs"), vec![moved.id.clone()]);
    assert_eq!(ids(&index, "-has:links"), sorted(vec![task.id.clone(), newer.id.clone()]));
    assert_eq!(ids(&index, &format!("links:{} depth:1", low.id)), vec![high.id.clone()]);
    assert_eq!(ids(&index, &format!("linked:{}", high.id)), vec![low.id.clone()]);
    assert_eq!(ids(&index, &format!("commit:{}", &c2[..8])), vec![task.id.clone()]);
    assert_eq!(ids(&index, "has:commits"), vec![task.id.clone()]);
    assert_eq!(ids(&index, "kind:task status:todo is:open"), vec![task.id.clone()]);
    assert_eq!(ids(&index, "created:<1d kind:note"), vec![moved.id.clone()]);
    assert!(ids(&index, "created:>1d").is_empty());

    // Text.
    assert_eq!(ids(&index, "pairing retries"), vec![task.id.clone()]);
    assert_eq!(ids(&index, "paring").len(), 2, "typo still finds both pairing posts");
    assert_eq!(ids(&index, "pairing -retries"), vec![low.id.clone()]);
    assert_eq!(ids(&index, "\"no links here\""), vec![task.id.clone()]);
    assert_eq!(ids(&index, &task.id), vec![task.id.clone()], "search by id");

    // Status change and replies.
    let mut t = f.read(&task.id).unwrap();
    t.status = Some(Status::Done);
    f.save(&t).unwrap();
    let reply = Post::new_reply(f.new_id(), Kind::Reply, task.id.clone(), None, Author::agent("claude-code", "opus"), "Done in the commit.".into());
    f.create(&reply).unwrap();
    let index = Index::load(f.clone()).unwrap();
    assert!(ids(&index, "kind:task is:open").is_empty());
    assert_eq!(ids(&index, "tag:sync kind:reply"), vec![reply.id.clone()], "replies inherit tags");
    assert_eq!(ids(&index, "author:agent"), vec![reply.id.clone()]);
    assert_eq!(index.get(&task.id).unwrap().replies.len(), 1);

    // Drafts only on request.
    let mut d = root(&f, Kind::Note, "Draft idea", &["ui"], "z");
    d.draft = true;
    f.save(&d).unwrap();
    let index = Index::load(f.clone()).unwrap();
    assert!(!ids(&index, "kind:note depth:2").contains(&d.id));
    assert_eq!(ids(&index, "is:draft"), vec![d.id.clone()]);

    // Quick open.
    let q = search::quick_open(&[&index], "raise retr", 5);
    assert_eq!(index.entries[q[0].entry].post.id, task.id);

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn works_without_git() {
    let dir = std::env::temp_dir().join(format!("forumia-nogit-{}", forum_core::id::generate()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = Forum::init(&dir, "plain").unwrap();
    let p = root(&f, Kind::Note, "Hello", &[], "[[src/x.rs@abcdef1]]");
    let index = Index::load(f).unwrap();
    assert!(!index.has_git);
    assert_eq!(index.get(&p.id).unwrap().level(), 0, "unknown is not stale");
    std::fs::remove_dir_all(&dir).ok();
}
