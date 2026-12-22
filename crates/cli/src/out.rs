//! Printing results and threads: short plain lines for people and agents,
//! or `--json` for programs.

use anyhow::{anyhow, Result};
use forum_core::index::{Entry, Index};
use forum_core::search::Results;
use forum_core::stale::AnchorState;
use serde_json::{json, Value};

fn first_line(s: &str, max: usize) -> String {
    let line = s.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim();
    if line.chars().count() > max {
        let mut t: String = line.chars().take(max - 1).collect();
        t.push('…');
        t
    } else {
        line.to_string()
    }
}

fn flags(e: &Entry) -> String {
    let mut f = Vec::new();
    if e.post.draft {
        f.push("draft");
    }
    if e.is_superseded() {
        f.push("superseded");
    } else if e.is_gone() {
        f.push("gone");
    } else if e.is_stale() {
        f.push("stale");
    }
    if e.post.verified.is_some() {
        f.push("verified");
    }
    f.join(",")
}

/// One line per post: id, kind, status, flags, title (or the start of a reply).
pub fn line(index: &Index, e: &Entry, show_forum: bool) -> String {
    let p = &e.post;
    let root = index.root_of(e);
    let status = root.post.status.map(|s| s.as_str()).unwrap_or("-");
    let what = match &p.title {
        Some(t) => t.clone(),
        None => format!("re {}: {}", root.post.id, first_line(&p.body, 60)),
    };
    let tags = if root.post.tags.is_empty() { String::new() } else { format!("  [{}]", root.post.tags.join(",")) };
    let forum = if show_forum { format!("{}:", index.name()) } else { String::new() };
    let fl = flags(e);
    let fl = if fl.is_empty() { String::new() } else { format!(" ({fl})") };
    format!(
        "{forum}{}  {:<8} {:<8} {what}{fl}{tags}  {} {}",
        p.id,
        p.kind.as_str(),
        status,
        p.created.format("%Y-%m-%d"),
        p.author.short()
    )
}

pub fn view(index: &Index, e: &Entry) -> Value {
    let p = &e.post;
    json!({
        "forum": index.name(),
        "id": p.id,
        "kind": p.kind.as_str(),
        "title": p.title,
        "status": index.root_of(e).post.status.map(|s| s.as_str()),
        "tags": index.root_of(e).post.tags,
        "thread": p.thread_id(),
        "reply_to": p.reply_to,
        "accepted": p.accepted,
        "supersedes": p.supersedes,
        "superseded_by": e.superseded_by,
        "draft": p.draft,
        "verified": p.verified.as_ref().map(|v| json!({"by": v.by, "at": v.at})),
        "stale": e.is_stale(),
        "author": {
            "kind": if p.author.is_agent() { "agent" } else { "human" },
            "name": p.author.name, "email": p.author.email, "tool": p.author.tool,
            "model": p.author.model, "role": p.author.role, "session": p.author.session,
        },
        "created": p.created,
        "last_active": e.last_active,
        "links": e.links.iter().map(|l| l.to_string()).collect::<Vec<_>>(),
        "linked_from": e.incoming.iter().map(|&i| index.entries[i].post.id.clone()).collect::<Vec<_>>(),
        "commits": index.commits_of(&p.id),
        "source": p.source.as_ref().map(|s| json!({"session": s.session, "excerpt": s.excerpt})),
        "body": p.body,
    })
}

pub fn results(indexes: &[&Index], r: &Results, as_json: bool, show_forum: bool) -> Result<()> {
    if as_json {
        let hits: Vec<Value> = r
            .hits
            .iter()
            .map(|h| {
                let mut v = view(indexes[h.forum], &indexes[h.forum].entries[h.entry]);
                v["score"] = json!(h.score);
                v
            })
            .collect();
        let out = json!({
            "depth": r.depth,
            "hidden_stale": r.hidden_stale,
            "hidden_superseded": r.hidden_superseded,
            "hits": hits,
        });
        println!("{}", serde_json::to_string_pretty(&out)?);
        return Ok(());
    }
    if r.hits.is_empty() {
        println!("no matches");
    }
    for h in &r.hits {
        let index = indexes[h.forum];
        println!("{}", line(index, &index.entries[h.entry], show_forum));
    }
    if let Some(more) = hidden_line(r) {
        println!("{more}");
    }
    Ok(())
}

/// `+3 stale (--depth 1), +2 superseded (--depth 2)`, or nothing.
pub fn hidden_line(r: &Results) -> Option<String> {
    let mut parts = Vec::new();
    if r.hidden_stale > 0 {
        parts.push(format!("+{} stale (--depth 1)", r.hidden_stale));
    }
    if r.hidden_superseded > 0 {
        parts.push(format!("+{} superseded (--depth 2)", r.hidden_superseded));
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

pub fn thread(index: &Index, id: &str, as_json: bool) -> Result<()> {
    let e = index.get(id).ok_or_else(|| anyhow!("no post {id}"))?;
    let root = index.root_of(e);
    let posts: Vec<&Entry> = std::iter::once(root).chain(root.replies.iter().map(|&i| &index.entries[i])).collect();
    if as_json {
        let v: Vec<Value> = posts.iter().map(|p| view(index, p)).collect();
        println!("{}", serde_json::to_string_pretty(&json!({ "thread": v }))?);
        return Ok(());
    }
    let p = &root.post;
    println!("{}", line(index, root, false));
    if let Some(t) = &p.title {
        println!("# {t}");
    }
    print_meta(index, root);
    if !p.body.is_empty() {
        println!("\n{}", p.body);
    }
    for r in posts.iter().skip(1) {
        let q = &r.post;
        let mut head = format!("\n--- {} {} by {} on {}", q.id, q.kind, q.author.short(), q.created.format("%Y-%m-%d"));
        if p.accepted.as_deref() == Some(&q.id) {
            head.push_str(" [accepted]");
        }
        if let Some(to) = &q.reply_to {
            head.push_str(&format!(" (to {to})"));
        }
        let fl = flags(r);
        if !fl.is_empty() {
            head.push_str(&format!(" ({fl})"));
        }
        println!("{head}");
        print_meta(index, r);
        println!("{}", q.body);
    }
    Ok(())
}

fn print_meta(index: &Index, e: &Entry) {
    let p = &e.post;
    if p.title.is_some() {
        println!("by {} on {}", p.author.short(), p.created.format("%Y-%m-%d %H:%M"));
    }
    if let Some(v) = &p.verified {
        println!("verified by {} on {}", v.by, v.at.format("%Y-%m-%d"));
    }
    for a in &e.anchors {
        let l = &e.links[a.link as usize];
        match a.state {
            AnchorState::Stale => println!("stale: {} changed since it was linked", l.target),
            AnchorState::Gone => println!("gone: {} no longer exists", l.target),
            _ => {}
        }
        if let Some(m) = &a.moved_to {
            println!("moved: {} is now {m}", l.target);
        }
    }
    if !e.superseded_by.is_empty() {
        println!("superseded by {}", e.superseded_by.join(", "));
    }
    if !p.supersedes.is_empty() {
        println!("supersedes {}", p.supersedes.join(", "));
    }
    let commits = index.commits_of(&p.id);
    if !commits.is_empty() {
        println!("commits:");
        for c in commits.iter().take(10) {
            println!("  {} {}", &c.sha[..10.min(c.sha.len())], c.summary);
        }
    }
    if !e.incoming.is_empty() {
        let from: Vec<String> = e.incoming.iter().map(|&i| index.entries[i].post.id.clone()).collect();
        println!("linked from {}", from.join(", "));
    }
    if let Some(s) = &p.source {
        println!("source excerpt:");
        for l in s.excerpt.lines() {
            println!("  > {l}");
        }
    }
}
