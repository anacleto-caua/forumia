//! Reading and writing the file form of an entry: a YAML header between `---`
//! lines, then the markdown body. DESIGN.md §3.
//!
//! Fields may come in any order and the repo may add its own. Known fields
//! are written first in a fixed order, then the repo's own in the order they
//! were read.
//!
//! The old forum format (`kind`, `thread`, `reply_to`, `accepted`, `draft`,
//! `verified`, links only in the body) is still read, and converted on the
//! way in; `forum migrate` writes every file back in the new format.

use crate::links::{self, Link, Target};
use crate::model::{Author, AuthorKind, Post, Source, Status, Value, KNOWN_FIELDS, LEGACY_FIELDS};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_norway::{Mapping, Value as Yaml};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthorIo {
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    session: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceIo {
    #[serde(skip_serializing_if = "Option::is_none")]
    session: Option<String>,
    excerpt: String,
}

pub fn format_time(t: &DateTime<Utc>) -> String {
    t.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub fn parse_time(s: &str) -> Result<DateTime<Utc>, String> {
    DateTime::parse_from_rfc3339(s)
        .map(|t| t.with_timezone(&Utc))
        .map_err(|e| format!("bad timestamp {s:?}: {e}"))
}

/// Split an entry file into its YAML header and body. Accepts CRLF, since git
/// on Windows may check files out that way.
fn split(text: &str) -> Result<(String, String), String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let text = text.replace("\r\n", "\n");
    let rest = text
        .strip_prefix("---\n")
        .ok_or("an entry must start with a `---` line")?;
    let end = if rest.starts_with("---\n") || rest == "---" {
        0
    } else {
        rest.find("\n---\n")
            .map(|i| i + 1)
            .or_else(|| rest.ends_with("\n---").then(|| rest.len() - 3))
            .ok_or("the header has no closing `---` line")?
    };
    let header = rest[..end].to_string();
    let after = &rest[end..];
    let body = after.strip_prefix("---").unwrap_or(after);
    let body = body.strip_prefix('\n').unwrap_or(body);
    let body = body.strip_prefix('\n').unwrap_or(body);
    Ok((header, body.trim_end().to_string()))
}

/// Parse an entry file. Rules about what the fields may hold are checked
/// separately by `validate::post`.
pub fn parse(text: &str) -> Result<Post, String> {
    parse_full(text).map(|(p, _)| p)
}

/// Parse an entry file, and say whether it was in the old forum format.
pub fn parse_full(text: &str) -> Result<(Post, bool), String> {
    let (header, body) = split(text)?;
    let map: Mapping = if header.trim().is_empty() {
        Mapping::new()
    } else {
        serde_norway::from_str(&header).map_err(|e| e.to_string())?
    };
    let mut h = Header::default();
    let mut fields = Vec::new();
    for (k, v) in map {
        let Yaml::String(k) = k else { return Err("field names must be text".into()) };
        match k.as_str() {
            "id" => h.id = Some(text_of(&k, v)?),
            "title" => h.title = Some(text_of(&k, v)?),
            "tags" => h.tags = texts_of(&k, v)?,
            "status" => h.status = Some(text_of(&k, v)?),
            "on" => h.on = Some(text_of(&k, v)?),
            "to" => h.to = Some(text_of(&k, v)?),
            "files" => h.files = texts_of(&k, v)?,
            "links" => h.links = texts_of(&k, v)?,
            "supersedes" => h.supersedes = texts_of(&k, v)?,
            "author" => h.author = Some(serde_norway::from_value(v).map_err(|e| format!("author: {e}"))?),
            "created" => h.created = Some(text_of(&k, v)?),
            "source" => h.source = Some(serde_norway::from_value(v).map_err(|e| format!("source: {e}"))?),
            "kind" => h.kind = Some(text_of(&k, v)?),
            "thread" => h.thread = Some(text_of(&k, v)?),
            "reply_to" => h.reply_to = Some(text_of(&k, v)?),
            "accepted" | "draft" | "verified" => h.legacy = true,
            "body" => return Err("`body` is not a field; the body goes after the header".into()),
            _ => fields.push((k.clone(), value_of(&k, v)?)),
        }
    }
    let legacy = h.legacy || h.kind.is_some() || h.thread.is_some() || h.reply_to.is_some();

    let status = match h.status {
        Some(s) => Some(Status::parse(&s).ok_or_else(|| format!("unknown status {s:?}"))?),
        None => None,
    };
    let author = h.author.ok_or("missing field `author`")?;
    let author_kind = match author.kind.as_str() {
        "human" => AuthorKind::Human,
        "agent" => AuthorKind::Agent,
        other => return Err(format!("unknown author kind {other:?}")),
    };
    let refs = |field: &str, v: Vec<String>| -> Result<Vec<Link>, String> {
        v.iter().map(|s| links::parse_ref(s).map_err(|e| format!("{field}: {s:?}: {e}"))).collect()
    };
    let mut post = Post {
        id: h.id.ok_or("missing field `id`")?,
        title: h.title,
        tags: h.tags,
        status,
        on: h.on,
        to: h.to,
        files: refs("files", h.files)?,
        links: refs("links", h.links)?,
        supersedes: h.supersedes,
        author: Author {
            kind: author_kind,
            name: author.name,
            email: author.email,
            tool: author.tool,
            model: author.model,
            role: author.role,
            session: author.session,
        },
        created: parse_time(&h.created.ok_or("missing field `created`")?)?,
        source: h.source.map(|s| Source { session: s.session, excerpt: s.excerpt }),
        fields,
        body,
    };
    if legacy {
        convert_legacy(&mut post, h.kind.as_deref(), h.thread, h.reply_to);
    }
    Ok((post, legacy))
}

#[derive(Default)]
struct Header {
    id: Option<String>,
    title: Option<String>,
    tags: Vec<String>,
    status: Option<String>,
    on: Option<String>,
    to: Option<String>,
    files: Vec<String>,
    links: Vec<String>,
    supersedes: Vec<String>,
    author: Option<AuthorIo>,
    created: Option<String>,
    source: Option<SourceIo>,
    kind: Option<String>,
    thread: Option<String>,
    reply_to: Option<String>,
    legacy: bool,
}

/// The old format to the new: the kind becomes a tag (`answer` and `reply`
/// become comments), `reply_to` or `thread` becomes `on`, and body links move
/// into the front matter. `accepted`, `draft` and `verified` are dropped.
fn convert_legacy(p: &mut Post, kind: Option<&str>, thread: Option<String>, reply_to: Option<String>) {
    match kind {
        Some("answer" | "reply") | None => {}
        Some(k) => {
            if !p.has_tag(k) {
                p.tags.insert(0, k.to_string());
            }
        }
    }
    if p.on.is_none() {
        p.on = reply_to.or(thread);
    }
    // Decisions and notes never had a status; old findings keep open/resolved.
    absorb_mentions(p);
}

/// Copy every body mention that the front matter lacks into `files` (code)
/// or `links` (entries and commits). DESIGN.md §3, Links.
pub fn absorb_mentions(p: &mut Post) {
    let (found, _) = links::scan(&p.body);
    for l in found {
        if p.links_to(l.forum.as_deref(), &l.target) {
            continue;
        }
        let l = Link::field(l.forum, l.target);
        match l.target {
            Target::File { .. } => p.files.push(l),
            _ => p.links.push(l),
        }
    }
}

fn text_of(k: &str, v: Yaml) -> Result<String, String> {
    match v {
        Yaml::String(s) => Ok(s),
        Yaml::Number(n) => Ok(n.to_string()),
        Yaml::Bool(b) => Ok(b.to_string()),
        _ => Err(format!("{k} must be text")),
    }
}

/// A list of text, or one text standing for a list of one.
fn texts_of(k: &str, v: Yaml) -> Result<Vec<String>, String> {
    match v {
        Yaml::Null => Ok(Vec::new()),
        Yaml::Sequence(s) => s.into_iter().map(|x| text_of(k, x)).collect(),
        other => Ok(vec![text_of(k, other)?]),
    }
}

fn value_of(k: &str, v: Yaml) -> Result<Value, String> {
    let scalar = |v: Yaml| -> Result<Value, String> {
        match v {
            Yaml::String(s) => Ok(Value::Str(s)),
            Yaml::Number(n) => Ok(Value::Num(n.to_string())),
            Yaml::Bool(b) => Ok(Value::Bool(b)),
            _ => Err(format!("{k}: a field holds text, a number, true/false, or a list of those")),
        }
    };
    match v {
        Yaml::Sequence(s) => Ok(Value::List(s.into_iter().map(scalar).collect::<Result<_, _>>()?)),
        Yaml::Null => Err(format!("{k} has no value")),
        other => scalar(other),
    }
}

fn yaml_of(v: &Value) -> Yaml {
    match v {
        Value::Str(s) => Yaml::String(s.clone()),
        Value::Num(n) => serde_norway::from_str::<Yaml>(n).unwrap_or_else(|_| Yaml::String(n.clone())),
        Value::Bool(b) => Yaml::Bool(*b),
        Value::List(l) => Yaml::Sequence(l.iter().map(yaml_of).collect()),
    }
}

/// Write an entry in its file form. Always LF; known fields in a fixed
/// order, then the repo's own.
pub fn write(post: &Post) -> String {
    let mut m = Mapping::new();
    let mut put = |k: &str, v: Yaml| {
        m.insert(Yaml::String(k.into()), v);
    };
    let s = |x: &str| Yaml::String(x.to_string());
    let list = |v: Vec<String>| Yaml::Sequence(v.into_iter().map(Yaml::String).collect());
    put("id", s(&post.id));
    if let Some(t) = &post.title {
        put("title", s(t));
    }
    if !post.tags.is_empty() {
        put("tags", list(post.tags.clone()));
    }
    if let Some(st) = post.status {
        put("status", s(st.as_str()));
    }
    if let Some(on) = &post.on {
        put("on", s(on));
    }
    if let Some(to) = &post.to {
        put("to", s(to));
    }
    if !post.files.is_empty() {
        put("files", list(post.files.iter().map(Link::to_ref).collect()));
    }
    if !post.links.is_empty() {
        put("links", list(post.links.iter().map(Link::to_ref).collect()));
    }
    if !post.supersedes.is_empty() {
        put("supersedes", list(post.supersedes.clone()));
    }
    let a = &post.author;
    let author = AuthorIo {
        kind: match a.kind {
            AuthorKind::Human => "human".into(),
            AuthorKind::Agent => "agent".into(),
        },
        name: a.name.clone(),
        email: a.email.clone(),
        tool: a.tool.clone(),
        model: a.model.clone(),
        role: a.role.clone(),
        session: a.session.clone(),
    };
    put("author", serde_norway::to_value(author).expect("author serializes"));
    put("created", s(&format_time(&post.created)));
    if let Some(src) = &post.source {
        let io = SourceIo { session: src.session.clone(), excerpt: src.excerpt.clone() };
        put("source", serde_norway::to_value(io).expect("source serializes"));
    }
    for (k, v) in &post.fields {
        if !KNOWN_FIELDS.contains(&k.as_str()) && !LEGACY_FIELDS.contains(&k.as_str()) {
            put(k, yaml_of(v));
        }
    }
    let yaml = serde_norway::to_string(&m).expect("entry header always serializes");
    let body = post.body.trim_end();
    if body.is_empty() {
        format!("---\n{yaml}---\n")
    } else {
        format!("---\n{yaml}---\n\n{body}\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "---
id: 7k3m9q
title: Why does pairing retry three times?
tags: [question, sync, pairing]
to: user
files: [src/pair.rs#L40-72@a1b2c3d]
links: [k2v8xa, '@a1b2c3d']
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  role: builder
created: 2026-12-22T14:03:00Z
priority: high
estimate: 3
blocking: true
areas: [net, ui]
source:
  session: 2f9c1e0a
  excerpt: |
    The retry count is hard-coded.
    Nothing says why.
---

The handshake retries; see [[k2v8xa]].
";

    #[test]
    fn parses_sample() {
        let p = parse(SAMPLE).unwrap();
        assert_eq!(p.id, "7k3m9q");
        assert!(p.is_question());
        assert_eq!(p.tags, vec!["question", "sync", "pairing"]);
        assert_eq!(p.to.as_deref(), Some("user"));
        assert_eq!(p.files[0].to_ref(), "src/pair.rs#L40-72@a1b2c3d");
        assert_eq!(p.links.len(), 2);
        assert_eq!(p.author.role.as_deref(), Some("builder"));
        assert_eq!(p.field("priority"), Some(&Value::Str("high".into())));
        assert_eq!(p.field("estimate"), Some(&Value::Num("3".into())));
        assert_eq!(p.field("blocking"), Some(&Value::Bool(true)));
        assert_eq!(p.fields[3].0, "areas");
        assert_eq!(
            p.source.as_ref().unwrap().excerpt,
            "The retry count is hard-coded.\nNothing says why.\n"
        );
        assert!(p.body.starts_with("The handshake"));
    }

    #[test]
    fn round_trips() {
        let p = parse(SAMPLE).unwrap();
        let text = write(&p);
        assert_eq!(parse(&text).unwrap(), p);
        assert_eq!(write(&parse(&text).unwrap()), text);
    }

    #[test]
    fn any_order_and_minimal() {
        let t = "---\ncreated: 2026-12-22T14:03:00Z\nauthor:\n  kind: human\n  name: Ana\nid: 7k3m9q\n---\n\nJust a thought.\n";
        let p = parse(t).unwrap();
        assert!(p.tags.is_empty() && p.title.is_none());
        assert_eq!(p.headline(), "Just a thought.");
    }

    #[test]
    fn accepts_crlf() {
        let crlf = SAMPLE.replace('\n', "\r\n");
        assert_eq!(parse(&crlf).unwrap(), parse(SAMPLE).unwrap());
    }

    #[test]
    fn rejects_bad_values() {
        assert!(parse(&SAMPLE.replace("priority: high", "priority: {a: 1}")).is_err());
        assert!(parse(&SAMPLE.replace("links: [k2v8xa, '@a1b2c3d']", "links: ['[[x|y]]']")).is_err());
        assert!(parse("just text").is_err());
        assert!(parse("---\nid: x\n").is_err());
    }

    #[test]
    fn reads_the_old_format() {
        let old = "---
id: 2b3c4d
kind: reply
thread: 7k3m9q
reply_to: 3c4d5e
draft: true
author:
  kind: human
  name: Ana
created: 2026-12-22T14:03:00Z
---

See [[9z9z9z]] and [[src/a.rs#L1@abcdef1]].
";
        let (p, legacy) = parse_full(old).unwrap();
        assert!(legacy);
        assert_eq!(p.on.as_deref(), Some("3c4d5e"));
        assert!(p.tags.is_empty());
        assert_eq!(p.links[0].to_ref(), "9z9z9z");
        assert_eq!(p.files[0].to_ref(), "src/a.rs#L1@abcdef1");
        let task = old.replace("kind: reply\nthread: 7k3m9q\nreply_to: 3c4d5e\ndraft: true", "kind: task\ntitle: T\nstatus: doing");
        let (t, _) = parse_full(&task).unwrap();
        assert!(t.is_task() && t.on.is_none());
        assert_eq!(t.status, Some(Status::Doing));
        // Written back, it is in the new format.
        assert!(!parse_full(&write(&t)).unwrap().1);
    }

    #[test]
    fn absorbs_body_mentions_once() {
        let mut p = parse(SAMPLE).unwrap();
        p.body.push_str(" [[@a1b2c3d]] [[src/b.rs]] [[src/pair.rs#L40-72@fffffff]]");
        absorb_mentions(&mut p);
        // k2v8xa, @a1b2c3d and src/pair.rs#L40-72 were already there.
        assert_eq!(p.links.len(), 2);
        assert_eq!(p.files.iter().map(Link::to_ref).collect::<Vec<_>>(), vec!["src/pair.rs#L40-72@a1b2c3d", "src/b.rs"]);
    }
}
