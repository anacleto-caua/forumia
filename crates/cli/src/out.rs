//! Printing results and entries: short plain lines for people and agents,
//! or `--json` for programs.

use anyhow::{anyhow, Result};
use forum_core::index::{Entry, Index};
use forum_core::model::Value as Field;
use forum_core::search::Results;
use forum_core::stale::AnchorState;
use serde_json::{json, Value};

fn flags(e: &Entry) -> String {
    let mut f = Vec::new();
    if e.waiting {
        f.push("waiting");
    }
    if e.is_superseded() {
        f.push("superseded");
    } else if e.is_gone() {
        f.push("gone");
    } else if e.is_stale() {
        f.push("stale");
    }
    f.join(",")
}

/// Whether `e` waits on `who`: addressed to them, ignoring case. `user` and
/// `human` are the same person.
pub fn waits_on(e: &Entry, who: &str) -> bool {
    let who = who.trim().to_lowercase();
    let is_user = |s: &str| s == "user" || s == "human";
    e.waiting
        && e.post.to.as_deref().is_some_and(|t| {
            let t = t.trim().to_lowercase();
            t == who || (is_user(&t) && is_user(&who))
        })
}

/// One line per entry: id, label, status, flags, headline, date, author.
pub fn line(index: &Index, e: &Entry, show_forum: bool) -> String {
    let p = &e.post;
    let status = p.status.map(|s| s.as_str()).unwrap_or("-");
    let forum = if show_forum { format!("{}:", index.name()) } else { String::new() };
    let fl = flags(e);
    let fl = if fl.is_empty() { String::new() } else { format!("{fl}  ") };
    format!(
        "{forum}{}  {}  {status}  {fl}{}  {} {}",
        p.id,
        p.label(),
        p.headline(),
        p.created.format("%Y-%m-%d"),
        p.author.short()
    )
}

fn field_json(v: &Field) -> Value {
    match v {
        Field::Str(s) => json!(s),
        Field::Num(s) => s
            .parse::<i64>()
            .map(|n| json!(n))
            .or_else(|_| s.parse::<f64>().map(|n| json!(n)))
            .unwrap_or_else(|_| json!(s)),
        Field::Bool(b) => json!(b),
        Field::List(l) => Value::Array(l.iter().map(field_json).collect()),
    }
}

pub fn view(index: &Index, e: &Entry) -> Value {
    let p = &e.post;
    let mut fields = serde_json::Map::new();
    for (k, v) in &p.fields {
        fields.insert(k.clone(), field_json(v));
    }
    json!({
        "forum": index.name(),
        "id": p.id,
        "title": p.title,
        "headline": p.headline(),
        "tags": p.tags,
        "label": p.label(),
        "status": p.status.map(|s| s.as_str()),
        "on": p.on,
        "to": p.to,
        "files": p.files.iter().map(|l| l.to_ref()).collect::<Vec<_>>(),
        "links": p.links.iter().map(|l| l.to_ref()).collect::<Vec<_>>(),
        "supersedes": p.supersedes,
        "superseded_by": e.superseded_by,
        "fields": fields,
        "comments": e.comments.iter().map(|&i| index.entries[i].post.id.clone()).collect::<Vec<_>>(),
        "waiting": e.waiting,
        "stale": e.is_stale(),
        "level": e.level(),
        "author": {
            "kind": if p.author.is_agent() { "agent" } else { "human" },
            "name": p.author.name, "email": p.author.email, "tool": p.author.tool,
            "model": p.author.model, "role": p.author.role, "session": p.author.session,
        },
        "created": p.created,
        "last_active": e.last_active,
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
            "closest": r.closest,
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
    if r.closest {
        println!("no entry has all these words; the closest:");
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

/// Every comment under `e`, depth first, oldest first, with its depth (1 for
/// a direct comment).
fn descendants<'a>(index: &'a Index, e: &'a Entry, depth: usize, out: &mut Vec<(usize, &'a Entry)>) {
    for &i in &e.comments {
        let c = &index.entries[i];
        out.push((depth, c));
        descendants(index, c, depth + 1, out);
    }
}

/// An entry with its comments nested under it.
pub fn show(index: &Index, id: &str, as_json: bool) -> Result<()> {
    let e = index.get(id).ok_or_else(|| anyhow!("no entry {id}"))?;
    let mut comments = Vec::new();
    descendants(index, e, 1, &mut comments);
    if as_json {
        let list: Vec<Value> = comments
            .iter()
            .map(|(d, c)| {
                let mut v = view(index, c);
                v["depth"] = json!(d);
                v
            })
            .collect();
        let mut v = view(index, e);
        v["thread"] = json!(list);
        println!("{}", serde_json::to_string_pretty(&v)?);
        return Ok(());
    }
    let p = &e.post;
    println!("{}", line(index, e, false));
    if let Some(t) = &p.title {
        println!("# {t}");
    }
    print_meta(index, e);
    if !p.body.is_empty() {
        println!("\n{}", p.body);
    }
    for (d, c) in comments {
        let pad = "  ".repeat(d);
        let q = &c.post;
        let mut head = format!("{pad}--- {} by {} on {}", q.id, q.author.short(), q.created.format("%Y-%m-%d %H:%M"));
        let fl = flags(c);
        if !fl.is_empty() {
            head.push_str(&format!(" ({fl})"));
        }
        println!("\n{head}");
        if let Some(t) = &q.title {
            println!("{pad}# {t}");
        }
        if !q.tags.is_empty() {
            println!("{pad}tags: {}", q.tags.join(", "));
        }
        for l in q.body.lines() {
            if l.is_empty() {
                println!();
            } else {
                println!("{pad}{l}");
            }
        }
    }
    Ok(())
}

fn print_meta(index: &Index, e: &Entry) {
    let p = &e.post;
    println!("by {} on {}", p.author.short(), p.created.format("%Y-%m-%d %H:%M"));
    if let Some(on) = &p.on {
        let root = &index.entries[e.root];
        if root.post.id != *on {
            println!("comment on {on} (in {})", root.post.id);
        } else {
            println!("comment on {on}");
        }
    }
    if let Some(to) = &p.to {
        println!("to: {to}{}", if e.waiting { " (waiting)" } else { "" });
    }
    if !p.tags.is_empty() {
        println!("tags: {}", p.tags.join(", "));
    }
    for (k, v) in &p.fields {
        println!("{k}: {v}");
    }
    for (i, l) in p.refs().enumerate() {
        let kind = if l.is_file() { "file" } else { "link" };
        let state = match e.anchor(i).map(|a| (a.state, a.moved_to.as_deref())) {
            Some((AnchorState::Stale, _)) => " [stale: changed since it was linked]".to_string(),
            Some((AnchorState::Gone, _)) => " [gone: no longer exists]".to_string(),
            Some((_, Some(m))) => format!(" [moved to {m}]"),
            _ => String::new(),
        };
        println!("{kind}: {}{state}", l.to_ref());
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
