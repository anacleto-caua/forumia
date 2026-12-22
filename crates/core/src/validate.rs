//! The format's rules. `post` checks one entry on its own; `forum` checks the
//! references between entries. DESIGN.md §3.

use crate::config::{self, Config};
use crate::id;
use crate::links::{self, Target};
use crate::model::{AuthorKind, Post, KNOWN_FIELDS, LEGACY_FIELDS};
use std::collections::HashMap;

/// Problems with a single entry, as readable sentences. Empty means valid.
pub fn post(p: &Post, _config: &Config) -> Vec<String> {
    let mut e = Vec::new();
    if !id::is_id(&p.id) {
        e.push(format!("id {:?} is not a valid entry id", p.id));
    }
    if let Some(t) = &p.title {
        if t.trim().is_empty() {
            e.push("the title is empty; leave it out instead".into());
        } else if t.contains('\n') {
            e.push("a title must be one line".into());
        }
    }
    if p.title.is_none() && p.body.trim().is_empty() {
        e.push("an entry needs a title or a body".into());
    }
    let mut seen = Vec::new();
    for t in &p.tags {
        if !config::valid_tag(t) {
            e.push(format!("tag {t:?} must be lowercase letters, digits, - or _"));
        } else if seen.contains(&t) {
            e.push(format!("tag {t:?} is there twice"));
        }
        seen.push(t);
    }
    if let Some(s) = p.status {
        if !p.statuses().contains(&s) {
            let allowed: Vec<_> = p.statuses().iter().map(|s| s.as_str()).collect();
            let what = if p.is_task() { "a task" } else { "an entry that isn't a task" };
            e.push(format!("{s} is not a status of {what}; use {}", allowed.join(", ")));
        }
    }
    if let Some(on) = &p.on {
        if !id::is_id(on) {
            e.push(format!("on {on:?} is not an entry id"));
        } else if on == &p.id {
            e.push("an entry can't comment on itself".into());
        }
    }
    if let Some(to) = &p.to {
        if to.trim().is_empty() || to.contains('\n') {
            e.push("to names one person: `user`, or a name".into());
        }
    }
    for l in &p.files {
        if !l.is_file() {
            e.push(format!("files holds code; {} goes in links", l.to_ref()));
        }
    }
    for l in &p.links {
        if l.is_file() {
            e.push(format!("links holds entries and commits; code {} goes in files", l.to_ref()));
        }
    }
    for s in &p.supersedes {
        if !id::is_id(s) {
            e.push(format!("supersedes {s:?} is not an entry id"));
        } else if s == &p.id {
            e.push("an entry can't supersede itself".into());
        }
    }
    for (k, _) in &p.fields {
        if LEGACY_FIELDS.contains(&k.as_str()) {
            e.push(format!("{k} is from the old forum format; run `forum migrate`"));
        } else if KNOWN_FIELDS.contains(&k.as_str()) || !valid_field_name(k) {
            e.push(format!("{k:?} can't be a field name; use lowercase letters, digits, - or _"));
        }
    }
    let a = &p.author;
    match a.kind {
        AuthorKind::Human => {
            if a.name.as_deref().is_none_or(|n| n.trim().is_empty()) {
                e.push("a human author needs a name".into());
            }
            if a.tool.is_some() || a.model.is_some() || a.role.is_some() || a.session.is_some() {
                e.push("a human author has only name and email".into());
            }
        }
        AuthorKind::Agent => {
            if a.tool.is_none() || a.model.is_none() {
                e.push("an agent author needs tool and model".into());
            }
            if a.name.is_some() || a.email.is_some() {
                e.push("an agent author has no name or email".into());
            }
        }
    }
    let (_, bad) = links::scan(&p.body);
    for b in bad {
        e.push(format!("bad link {}: {}", b.text, b.reason));
    }
    e
}

/// A field the repo makes up: starts with a letter; letters, digits, - or _.
pub fn valid_field_name(k: &str) -> bool {
    k.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
        && k.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// A problem found by checking entries against each other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub id: String,
    pub msg: String,
}

/// Check references between entries: `on`, `supersedes`, and entry links.
/// Unpinned code links are reported too, since a link without a commit can't
/// be checked for staleness.
pub fn forum(posts: &[Post], config: &Config) -> Vec<Problem> {
    let by_id: HashMap<&str, &Post> = posts.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut out = Vec::new();
    let mut push = |id: &str, msg: String| out.push(Problem { id: id.to_string(), msg });
    for p in posts {
        if let Some(on) = &p.on {
            if !by_id.contains_key(on.as_str()) {
                push(&p.id, format!("comments on {on}, which does not exist"));
            } else if loops(p, &by_id) {
                push(&p.id, "its `on` chain comes back to itself".into());
            }
        }
        for s in &p.supersedes {
            if !by_id.contains_key(s.as_str()) {
                push(&p.id, format!("supersedes {s}, which does not exist"));
            }
        }
        for l in p.refs() {
            if !l.is_local(&config.name) {
                continue;
            }
            match &l.target {
                Target::Post(id) if !by_id.contains_key(id.as_str()) => {
                    push(&p.id, format!("links to entry {id}, which does not exist"))
                }
                Target::File { path, sha: None, .. } => {
                    push(&p.id, format!("code link {path} has no commit; run `forum check --fix` to pin it"))
                }
                _ => {}
            }
        }
        for l in links::scan(&p.body).0 {
            if l.is_local(&config.name) && !p.links_to(l.forum.as_deref(), &l.target) {
                push(&p.id, format!("the body mentions {}, which the front matter doesn't link", l.target));
            }
        }
    }
    out
}

/// Whether following `on` from `p` comes back to `p`.
fn loops(p: &Post, by_id: &HashMap<&str, &Post>) -> bool {
    let mut cur = p.on.as_deref();
    for _ in 0..by_id.len() {
        match cur {
            None => return false,
            Some(id) if id == p.id => return true,
            Some(id) => cur = by_id.get(id).and_then(|q| q.on.as_deref()),
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontmatter::absorb_mentions;
    use crate::model::{Author, Status, Value};

    fn cfg() -> Config {
        Config::new("me")
    }

    fn entry(id: &str, tags: &[&str]) -> Post {
        Post::new(
            id.into(),
            Some("Title".into()),
            tags.iter().map(|t| t.to_string()).collect(),
            Author::human("Ana", None),
            String::new(),
        )
    }

    #[test]
    fn valid_entry_and_comment() {
        let q = entry("7k3m9q", &["question", "anything-goes"]);
        assert!(post(&q, &cfg()).is_empty(), "{:?}", post(&q, &cfg()));
        let c = Post::comment("2b3c4d".into(), "7k3m9q".into(), Author::agent("claude-code", "opus"), "x".into());
        assert!(post(&c, &cfg()).is_empty());
        assert!(forum(&[q, c], &cfg()).is_empty());
    }

    #[test]
    fn status_must_fit() {
        let mut t = entry("7k3m9q", &["task"]);
        assert_eq!(t.status, Some(Status::Todo));
        t.status = Some(Status::Open);
        assert!(post(&t, &cfg())[0].contains("not a status of a task"));
        let mut d = entry("7k3m9q", &["decision"]);
        d.status = Some(Status::Doing);
        assert!(post(&d, &cfg())[0].contains("isn't a task"));
    }

    #[test]
    fn needs_something_to_say() {
        let mut q = entry("7k3m9q", &[]);
        q.title = None;
        assert_eq!(post(&q, &cfg()).len(), 1);
        q.tags = vec!["Bad Tag".into()];
        q.fields = vec![("kind".into(), Value::Str("x".into())), ("Pri".into(), Value::Bool(true))];
        assert_eq!(post(&q, &cfg()).len(), 4, "{:?}", post(&q, &cfg()));
    }

    #[test]
    fn cross_entry_problems() {
        let t = entry("7k3m9q", &["task"]);
        let mut c = Post::comment("2b3c4d".into(), "5e6f7g".into(), Author::human("A", None), "[[9z9z9z]] [[src/a.rs]]".into());
        let mut n = entry("3c4d5e", &[]);
        n.supersedes = vec!["4d5e6f".into()];
        n.body = "[[7k3m9q]]".into();
        // c: missing on-target, and two body mentions not in the front matter.
        let probs = forum(&[t.clone(), c.clone(), n.clone()], &cfg());
        assert_eq!(probs.len(), 5, "{probs:?}");
        absorb_mentions(&mut c);
        absorb_mentions(&mut n);
        // c: missing on-target, missing 9z9z9z, unpinned src/a.rs; n: missing 4d5e6f.
        let msgs: Vec<_> = forum(&[t, c, n], &cfg()).into_iter().map(|p| p.msg).collect();
        assert_eq!(msgs.len(), 4, "{msgs:?}");
    }

    #[test]
    fn on_loops_are_caught() {
        let a = Post::comment("2b3c4d".into(), "3c4d5e".into(), Author::human("A", None), "x".into());
        let b = Post::comment("3c4d5e".into(), "2b3c4d".into(), Author::human("A", None), "y".into());
        assert_eq!(forum(&[a, b], &cfg()).len(), 2);
    }
}
