//! Speed check for DESIGN.md §7: 5,000 generated entries in a temporary git
//! repo, three code links each, a third of them comments. Run with
//! `cargo run --release -p forum-core --example bench [entries]`.

// The same allocator as the `forum` binary and the app, so the times match theirs.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use forum_core::index::Index;
use forum_core::frontmatter::absorb_mentions;
use forum_core::model::{Author, Post, Value};
use forum_core::search::{self, Options};
use forum_core::{query, Forum};
use std::path::Path;
use std::process::Command;
use std::time::Instant;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=B", "-c", "user.email=b@b", "-c", "core.autocrlf=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

const WORDS: &[&str] = &[
    "pairing", "retry", "timeout", "sync", "record", "device", "library", "download", "index", "search",
    "render", "thread", "commit", "branch", "cache", "snapshot", "parser", "token", "query", "filter",
    "graph", "layout", "window", "socket", "handshake", "protocol", "schema", "migration", "upload", "queue",
];

fn sentence(r: &mut fastrand::Rng, n: usize) -> String {
    (0..n).map(|_| WORDS[r.usize(..WORDS.len())]).collect::<Vec<_>>().join(" ")
}

fn time<T>(label: &str, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let v = f();
    println!("{label:<48} {:>8.1} ms", t.elapsed().as_secs_f64() * 1000.0);
    v
}

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(5000);
    let dir = std::env::temp_dir().join(format!("forumia-bench-{}", forum_core::id::generate()));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    let files = 200;
    for i in 0..files {
        let body: String = (1..=200).map(|l| format!("fn f{l}() {{ /* file {i} line {l} */ }}\n")).collect();
        std::fs::write(dir.join(format!("src/m{i}.rs")), body).unwrap();
    }
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "init"]);
    let sha = git(&dir, &["rev-parse", "--short=10", "HEAD"]);

    let forum = Forum::init(&dir, "bench").unwrap();

    let mut r = fastrand::Rng::with_seed(7);
    let kinds = ["task", "question", "decision", "finding", "note"];
    let mut roots: Vec<String> = Vec::new();
    time(&format!("write {n} entries"), || {
        for i in 0..n {
            let links: String = (0..3)
                .map(|_| {
                    let f = r.usize(..files);
                    let a = r.u32(1..190);
                    format!("[[src/m{f}.rs#L{a}-{}@{sha}]] ", a + r.u32(0..10))
                })
                .collect();
            let body = format!("{}\n\n{links}\n\n{}", sentence(&mut r, 60), sentence(&mut r, 60));
            let mut post = if i % 3 == 2 && !roots.is_empty() {
                let t = roots[r.usize(..roots.len())].clone();
                Post::comment(forum.new_id(), t, Author::agent("claude-code", "opus"), body)
            } else {
                let tags = vec![kinds[r.usize(..5)].to_string(), format!("t{}", r.usize(..20))];
                let mut p = Post::new(forum.new_id(), Some(sentence(&mut r, 6)), tags, Author::human("B", None), body);
                if i % 7 == 0 {
                    p.to = Some("user".into());
                }
                p.fields = vec![("priority".into(), Value::Str(["low", "high"][r.usize(..2)].into()))];
                roots.push(p.id.clone());
                p
            };
            absorb_mentions(&mut post);
            forum.create(&post).unwrap();
        }
    });

    let f = Forum::open(&dir).unwrap();
    time("index, no snapshot (first run)", || Index::load(f.clone()).unwrap());
    let index = time("index from snapshot (cold path)", || Index::load(f.clone()).unwrap());
    time("vocab build (first text search)", || index.vocab().tokens.len());
    time("cold text search: load + cached vocab + search", || {
        let i = Index::load(f.clone()).unwrap();
        let q = query::parse("pairing timeout").unwrap();
        search::search(&[&i], &q, &Options::default()).hits.len()
    });

    let opts = Options::default();
    let run = |q: &str| {
        let q = query::parse(q).unwrap();
        search::search(&[&index], &q, &opts).hits.len()
    };
    for q in [
        "pairing",
        "pairing timeout",
        "handshke protocl",
        "tag:t3 tag:task",
        "file:src/m7.rs#L50",
        "file:src/m1*.rs created:<30d",
        "is:waiting to:user",
        "priority:high tag:t3",
    ] {
        let hits = time(&format!("search {q:?}"), || run(q));
        println!("{:<48} {hits} hits", "");
    }
    time("quick open \"pair ret\"", || search::quick_open(&[&index], "pair ret", 20).len());

    // Hook path: everything a `forum about <file>` run does, cold.
    time("hook path: load snapshot + file: filter", || {
        let i = Index::load(f.clone()).unwrap();
        let q = query::parse("file:src/m9.rs").unwrap();
        search::search(&[&i], &q, &opts).hits.len()
    });

    // Move HEAD: change 20 files, so their links go through the diff.
    for i in 0..20 {
        let body: String = (1..=200).map(|l| format!("fn g{l}() {{ /* changed {i} {l} */ }}\n")).collect();
        std::fs::write(dir.join(format!("src/m{i}.rs")), body).unwrap();
    }
    git(&dir, &["commit", "-qam", "change"]);
    let index = time("index after HEAD moved (staleness redone)", || Index::load(f.clone()).unwrap());
    let stale = index.entries.iter().filter(|e| e.is_stale()).count();
    println!("{:<48} {stale} stale entries", "");

    if std::env::var("KEEP").is_ok() { println!("kept {}", dir.display()); } else { std::fs::remove_dir_all(&dir).ok(); }
}
