//! The format's rules. `post` checks one post on its own; `forum` checks the
//! references between posts.

use crate::config::Config;
use crate::id;
use crate::links::{self, Target};
use crate::model::{AuthorKind, Kind, Post};
use std::collections::HashMap;

/// Problems with a single post, as readable sentences. Empty means valid.
pub fn post(p: &Post, config: &Config) -> Vec<String> {
    let mut e = Vec::new();
    if !id::is_id(&p.id) {
        e.push(format!("id {:?} is not a valid post id", p.id));
    }
    if p.kind.is_root() {
        match p.title.as_deref().map(str::trim) {
            None | Some("") => e.push("a thread root needs a title".into()),
            Some(t) if t.contains('\n') => e.push("a title must be one line".into()),
            _ => {}
        }
        if p.thread.is_some() || p.reply_to.is_some() {
            e.push(format!("a {} starts a thread; it can't have thread or reply_to", p.kind));
        }
        match (p.status, p.kind.statuses()) {
            (None, []) => {}
            (Some(s), []) => e.push(format!("a {} has no status, but this one says {s}", p.kind)),
            (None, allowed) => e.push(format!("a {} needs a status: {}", p.kind, list(allowed))),
            (Some(s), allowed) if !allowed.contains(&s) => {
                e.push(format!("{s} is not a {} status; use {}", p.kind, list(allowed)))
            }
            _ => {}
        }
        for t in &p.tags {
            if !config.has_tag(t) {
                e.push(format!(
                    "tag {t:?} is not in forum.yaml (add it there, or use `forum tag add {t}`)"
                ));
            }
        }
    } else {
        if p.thread.is_none() {
            e.push(format!("an {} needs a thread", p.kind));
        }
        if p.title.is_some() {
            e.push("only thread roots have a title".into());
        }
        if !p.tags.is_empty() {
            e.push("only thread roots have tags".into());
        }
        if p.status.is_some() {
            e.push("only thread roots have a status".into());
        }
    }
    if p.accepted.is_some() && p.kind != Kind::Question {
        e.push("only a question can have an accepted answer".into());
    }
    if p.supersedes.iter().any(|s| s == &p.id) {
        e.push("a post can't supersede itself".into());
    }
    for (field, v) in [("thread", &p.thread), ("reply_to", &p.reply_to), ("accepted", &p.accepted)] {
        if let Some(v) = v {
            if !id::is_id(v) {
                e.push(format!("{field} {v:?} is not a post id"));
            }
        }
    }
    for s in &p.supersedes {
        if !id::is_id(s) {
            e.push(format!("supersedes {s:?} is not a post id"));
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
    if p.verified.is_some() && !a.is_agent() {
        e.push("only agent posts are verified".into());
    }
    let (_, bad) = links::scan(&p.body);
    for b in bad {
        e.push(format!("bad link {}: {}", b.text, b.reason));
    }
    e
}

fn list(statuses: &[crate::model::Status]) -> String {
    statuses.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
}

/// A problem found by checking posts against each other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub id: String,
    pub msg: String,
}

/// Check references between posts: threads, answers, supersedes and post
/// links. Unpinned file links are reported too, since a link without a
/// commit can't be checked for staleness.
pub fn forum(posts: &[Post], config: &Config) -> Vec<Problem> {
    let by_id: HashMap<&str, &Post> = posts.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut out = Vec::new();
    let mut push = |id: &str, msg: String| out.push(Problem { id: id.to_string(), msg });
    for p in posts {
        if let Some(t) = &p.thread {
            match by_id.get(t.as_str()) {
                None => push(&p.id, format!("thread {t} does not exist")),
                Some(root) if !root.is_root() => push(&p.id, format!("thread {t} is not a thread root")),
                Some(root) if p.kind == Kind::Answer && root.kind != Kind::Question => {
                    push(&p.id, format!("an answer must be in a question thread; {t} is a {}", root.kind))
                }
                _ => {}
            }
        }
        if let Some(r) = &p.reply_to {
            match by_id.get(r.as_str()) {
                None => push(&p.id, format!("reply_to {r} does not exist")),
                Some(q) if q.thread_id() != p.thread_id() => {
                    push(&p.id, format!("reply_to {r} is in another thread"))
                }
                _ => {}
            }
        }
        if let Some(a) = &p.accepted {
            match by_id.get(a.as_str()) {
                None => push(&p.id, format!("accepted answer {a} does not exist")),
                Some(ans) if ans.kind != Kind::Answer || ans.thread.as_deref() != Some(&p.id) => {
                    push(&p.id, format!("accepted {a} is not an answer in this thread"))
                }
                _ => {}
            }
        }
        for s in &p.supersedes {
            if !by_id.contains_key(s.as_str()) {
                push(&p.id, format!("supersedes {s}, which does not exist"));
            }
        }
        let (links, _) = links::scan(&p.body);
        for l in links {
            if !l.is_local(&config.name) {
                continue;
            }
            match &l.target {
                Target::Post(id) if !by_id.contains_key(id.as_str()) => {
                    push(&p.id, format!("links to post {id}, which does not exist"))
                }
                Target::File { path, sha: None, .. } => {
                    push(&p.id, format!("file link {path} has no commit; run `forum check --fix` to pin it"))
                }
                _ => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Author, Status};

    fn cfg() -> Config {
        let mut c = Config::new("me");
        c.tags = vec!["sync".into()];
        c
    }

    fn root(id: &str, kind: Kind) -> Post {
        Post::new_root(id.into(), kind, "Title".into(), vec!["sync".into()], Author::human("Ana", None), String::new())
    }

    #[test]
    fn valid_root_and_reply() {
        let q = root("7k3m9q", Kind::Question);
        assert!(post(&q, &cfg()).is_empty(), "{:?}", post(&q, &cfg()));
        let a = Post::new_reply("2b3c4d".into(), Kind::Answer, "7k3m9q".into(), None, Author::agent("claude-code", "opus"), "x".into());
        assert!(post(&a, &cfg()).is_empty());
        assert!(forum(&[q, a], &cfg()).is_empty());
    }

    #[test]
    fn status_must_fit_kind() {
        let mut t = root("7k3m9q", Kind::Task);
        t.status = Some(Status::Open);
        assert!(post(&t, &cfg())[0].contains("not a task status"));
        let mut d = root("7k3m9q", Kind::Decision);
        d.status = Some(Status::Open);
        assert!(post(&d, &cfg())[0].contains("has no status"));
    }

    #[test]
    fn unknown_tag_and_missing_title() {
        let mut q = root("7k3m9q", Kind::Question);
        q.tags = vec!["nope".into()];
        q.title = None;
        let e = post(&q, &cfg());
        assert_eq!(e.len(), 2, "{e:?}");
    }

    #[test]
    fn cross_post_problems() {
        let q = root("7k3m9q", Kind::Task);
        let a = Post::new_reply("2b3c4d".into(), Kind::Answer, "7k3m9q".into(), None, Author::human("A", None), "[[9z9z9z]] [[src/a.rs]]".into());
        let mut n = root("3c4d5e", Kind::Note);
        n.supersedes = vec!["4d5e6f".into()];
        let probs = forum(&[q, a, n], &cfg());
        let msgs: Vec<_> = probs.iter().map(|p| p.msg.as_str()).collect();
        assert_eq!(probs.len(), 4, "{msgs:?}");
    }
}
