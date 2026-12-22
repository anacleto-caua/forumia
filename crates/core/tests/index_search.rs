//! Index and search against a real temporary git repo.

use forum_core::index::Index;
use forum_core::frontmatter::absorb_mentions;
use forum_core::model::{Author, Post, Status, Value};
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

fn root(f: &Forum, tags: &[&str], title: &str, body: &str) -> Post {
    let mut p = Post::new(
        f.new_id(),
        Some(title.into()),
        tags.iter().map(|s| s.to_string()).collect(),
        Author::human("Ana", None),
        body.into(),
    );
    absorb_mentions(&mut p);
    f.create(&p).unwrap();
    p
}

fn comment(f: &Forum, on: &str, author: Author, body: &str) -> Post {
    let p = Post::comment(f.new_id(), on.into(), author, body.into());
    f.create(&p).unwrap();
    p
}

fn claude() -> Author {
    Author::agent("claude-code", "opus")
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

    let f = Forum::init(&dir, "demo").unwrap();

    let low = root(&f, &["finding", "sync"], "Retry count in pairing", &format!("See [[src/pair.rs#L2-4@{c1s}]]."));
    let high = root(&f, &["finding", "sync"], "Why the timeout?", &format!("[[src/pair.rs#L15-18@{c1s}]] and [[{}]]", low.id));
    let gone = root(&f, &["note", "ui"], "Old module", &format!("[[src/old.rs@{c1s}]]"));
    let moved = root(&f, &["note", "ui"], "Moved module", &format!("[[src/moved.rs#L1-3@{c1s}]]"));
    let task = root(&f, &["task", "sync"], "Raise pairing retries", "No links here.");
    let mut newer = root(&f, &["decision", "sync"], "Use three retries", "x");
    let older_decision = root(&f, &["decision", "sync"], "Use two retries", "y");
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
    assert_eq!(ids(&index, "tag:task status:todo is:open"), vec![task.id.clone()]);
    assert_eq!(ids(&index, "created:<1d tag:note"), vec![moved.id.clone()]);
    assert!(ids(&index, "created:>1d").is_empty());

    // Text.
    assert_eq!(ids(&index, "pairing retries"), vec![task.id.clone()]);
    assert_eq!(ids(&index, "paring").len(), 2, "typo still finds both pairing posts");
    assert_eq!(ids(&index, "pairing -retries"), vec![low.id.clone()]);
    assert_eq!(ids(&index, "\"no links here\""), vec![task.id.clone()]);
    assert_eq!(ids(&index, &task.id), vec![task.id.clone()], "search by id");

    // Status change and comments, nested.
    let mut t = f.read(&task.id).unwrap();
    t.status = Some(Status::Done);
    f.save(&t).unwrap();
    let c1 = comment(&f, &task.id, claude(), "Done in the commit.");
    let c2 = comment(&f, &c1.id, Author::human("Ana", None), "Thanks.");
    let index = Index::load(f.clone()).unwrap();
    assert!(ids(&index, "tag:task is:open").is_empty());
    assert_eq!(ids(&index, "author:agent"), vec![c1.id.clone()]);
    assert_eq!(ids(&index, &format!("on:{}", task.id)), vec![c1.id.clone()]);
    assert_eq!(ids(&index, "is:comment"), sorted(vec![c1.id.clone(), c2.id.clone()]));
    assert_eq!(index.get(&task.id).unwrap().comments.len(), 1);
    assert_eq!(index.root_of(index.get(&c2.id).unwrap()).id(), task.id);
    assert_eq!(index.get(&task.id).unwrap().last_active, c2.created.max(task.created));
    assert!(ids(&index, "has:comments").contains(&task.id));

    // Waiting on the user until a human comments anywhere under it.
    let mut ask = Post::new(f.new_id(), Some("Keep three retries?".into()), vec!["question".into()], claude(), String::new());
    ask.to = Some("user".into());
    ask.fields = vec![("priority".into(), Value::Str("High".into())), ("estimate".into(), Value::Num("2".into()))];
    f.create(&ask).unwrap();
    let index = Index::load(f.clone()).unwrap();
    assert_eq!(ids(&index, "is:waiting to:user"), vec![ask.id.clone()]);
    assert_eq!(ids(&index, "priority:high"), vec![ask.id.clone()]);
    assert_eq!(ids(&index, "has:estimate -priority:low"), vec![ask.id.clone()]);
    let mine = comment(&f, &ask.id, claude(), "Still waiting.");
    let index = Index::load(f.clone()).unwrap();
    assert!(index.get(&ask.id).unwrap().waiting, "Claude's own comment doesn't answer it");
    comment(&f, &mine.id, Author::human("Ana", None), "Yes, keep three.");
    let index = Index::load(f.clone()).unwrap();
    assert!(!index.get(&ask.id).unwrap().waiting);
    assert!(ids(&index, "is:waiting").is_empty());

    // Quick open.
    let q = search::quick_open(&[&index], "raise retr", 5);
    assert_eq!(index.entries[q[0].entry].post.id, task.id);

    std::fs::remove_dir_all(&dir).ok();
}

/// Code moving on hides settled notes about it, not decisions or open work,
/// and an edit elsewhere in a file doesn't touch a citation of the whole file.
#[test]
fn stale_but_live_entries_stay_visible() {
    let dir = temp_repo();
    std::fs::write(dir.join("a.rs"), lines(9, "a")).unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "init"]);
    let sha = git(&dir, &["rev-parse", "HEAD"])[..10].to_string();
    let f = Forum::init(&dir, "live").unwrap();
    let at = format!("[[a.rs#L5@{sha}]]");
    let decision = root(&f, &["decision"], "Keep it", &at);
    let question = root(&f, &["question"], "Why?", &at);
    let task = root(&f, &["task"], "Change it", &at);
    let finding = root(&f, &["finding"], "It is slow", &at);
    let whole = root(&f, &["finding"], "About the file", &format!("[[a.rs@{sha}]]"));
    std::fs::write(dir.join("a.rs"), lines(9, "a").replace("line 5 a", "line 5 b")).unwrap();
    git(&dir, &["commit", "-qam", "edit"]);

    let index = Index::load(f.clone()).unwrap();
    for p in [&decision, &question, &task, &finding] {
        assert!(index.get(&p.id).unwrap().is_stale());
    }
    assert!(!index.get(&whole.id).unwrap().is_stale());
    let shown = vec![decision.id.clone(), question.id.clone(), task.id.clone(), whole.id.clone()];
    assert_eq!(ids(&index, "file:a.rs"), sorted(shown));
    assert_eq!(ids(&index, "file:a.rs depth:1").len(), 5);

    // Finished work about changed code is history again.
    let mut done = f.read(&task.id).unwrap();
    done.status = Some(Status::Done);
    f.save(&done).unwrap();
    // Superseding is what retires a decision.
    let mut newer = root(&f, &["decision"], "Drop it", "x");
    newer.supersedes = vec![decision.id.clone()];
    f.save(&newer).unwrap();
    let index = Index::load(f.clone()).unwrap();
    assert_eq!(ids(&index, "file:a.rs"), sorted(vec![question.id.clone(), whole.id.clone()]));

    // The file going away is news for every citation of it.
    git(&dir, &["rm", "-q", "a.rs"]);
    git(&dir, &["commit", "-qm", "remove"]);
    assert!(Index::load(f).unwrap().get(&whole.id).unwrap().is_gone());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn works_without_git() {
    let dir = std::env::temp_dir().join(format!("forumia-nogit-{}", forum_core::id::generate()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = Forum::init(&dir, "plain").unwrap();
    let p = root(&f, &[], "Hello", "[[src/x.rs@abcdef1]]");
    let index = Index::load(f).unwrap();
    assert!(!index.has_git);
    assert_eq!(index.get(&p.id).unwrap().level(), 0, "unknown is not stale");
    std::fs::remove_dir_all(&dir).ok();
}
