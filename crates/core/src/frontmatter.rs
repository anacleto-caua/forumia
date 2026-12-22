//! Reading and writing the file form of a post: a YAML header between `---`
//! lines, then the markdown body.
//!
//! The YAML goes through two small structs that exist only for this, so that
//! unknown fields are rejected and the written field order never changes.

use crate::model::{Author, AuthorKind, Kind, Post, Source, Status, Verified};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HeaderIn {
    id: String,
    kind: String,
    title: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    status: Option<String>,
    thread: Option<String>,
    reply_to: Option<String>,
    accepted: Option<String>,
    #[serde(default)]
    supersedes: Vec<String>,
    #[serde(default)]
    draft: bool,
    verified: Option<VerifiedIo>,
    author: AuthorIo,
    created: String,
    source: Option<SourceIo>,
}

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
struct VerifiedIo {
    by: String,
    at: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceIo {
    #[serde(skip_serializing_if = "Option::is_none")]
    session: Option<String>,
    excerpt: String,
}

#[derive(Serialize)]
struct HeaderOut<'a> {
    id: &'a str,
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<&'a str>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    tags: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thread: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reply_to: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    accepted: Option<&'a str>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    supersedes: &'a [String],
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    draft: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    verified: Option<VerifiedIo>,
    author: AuthorIo,
    created: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<SourceIo>,
}

pub fn format_time(t: &DateTime<Utc>) -> String {
    t.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

pub fn parse_time(s: &str) -> Result<DateTime<Utc>, String> {
    DateTime::parse_from_rfc3339(s)
        .map(|t| t.with_timezone(&Utc))
        .map_err(|e| format!("bad timestamp {s:?}: {e}"))
}

/// Split a post file into its YAML header and body. Accepts CRLF, since git
/// on Windows may check files out that way.
fn split(text: &str) -> Result<(String, String), String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let text = text.replace("\r\n", "\n");
    let rest = text
        .strip_prefix("---\n")
        .ok_or("a post must start with a `---` line")?;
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

/// Parse a post file. Structural rules (which fields each kind may have) are
/// checked separately by `validate::post`.
pub fn parse(text: &str) -> Result<Post, String> {
    let (header, body) = split(text)?;
    let h: HeaderIn = serde_norway::from_str(&header).map_err(|e| e.to_string())?;
    let kind = Kind::parse(&h.kind).ok_or_else(|| format!("unknown kind {:?}", h.kind))?;
    let status = match h.status {
        Some(s) => Some(Status::parse(&s).ok_or_else(|| format!("unknown status {s:?}"))?),
        None => None,
    };
    let author_kind = match h.author.kind.as_str() {
        "human" => AuthorKind::Human,
        "agent" => AuthorKind::Agent,
        other => return Err(format!("unknown author kind {other:?}")),
    };
    let verified = match h.verified {
        Some(v) => Some(Verified { by: v.by, at: parse_time(&v.at)? }),
        None => None,
    };
    Ok(Post {
        id: h.id,
        kind,
        title: h.title,
        tags: h.tags,
        status,
        thread: h.thread,
        reply_to: h.reply_to,
        accepted: h.accepted,
        supersedes: h.supersedes,
        draft: h.draft,
        verified,
        author: Author {
            kind: author_kind,
            name: h.author.name,
            email: h.author.email,
            tool: h.author.tool,
            model: h.author.model,
            role: h.author.role,
            session: h.author.session,
        },
        created: parse_time(&h.created)?,
        source: h.source.map(|s| Source { session: s.session, excerpt: s.excerpt }),
        body,
    })
}

/// Write a post in its file form. Always LF, fields in a fixed order.
pub fn write(post: &Post) -> String {
    let a = &post.author;
    let header = HeaderOut {
        id: &post.id,
        kind: post.kind.as_str(),
        title: post.title.as_deref(),
        tags: &post.tags,
        status: post.status.map(Status::as_str),
        thread: post.thread.as_deref(),
        reply_to: post.reply_to.as_deref(),
        accepted: post.accepted.as_deref(),
        supersedes: &post.supersedes,
        draft: post.draft,
        verified: post
            .verified
            .as_ref()
            .map(|v| VerifiedIo { by: v.by.clone(), at: format_time(&v.at) }),
        author: AuthorIo {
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
        },
        created: format_time(&post.created),
        source: post
            .source
            .as_ref()
            .map(|s| SourceIo { session: s.session.clone(), excerpt: s.excerpt.clone() }),
    };
    let yaml = serde_norway::to_string(&header).expect("post header always serializes");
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
kind: question
title: Why does pairing retry three times?
tags: [sync, pairing]
status: open
author:
  kind: agent
  tool: claude-code
  model: claude-opus-5-5
  role: builder
created: 2026-12-22T14:03:00Z
source:
  session: 2f9c1e0a
  excerpt: |
    The retry count is hard-coded.
    Nothing says why.
---

The handshake in [[src/pair.rs#L40-72@a1b2c3d]] retries.
";

    #[test]
    fn parses_sample() {
        let p = parse(SAMPLE).unwrap();
        assert_eq!(p.id, "7k3m9q");
        assert_eq!(p.kind, Kind::Question);
        assert_eq!(p.tags, vec!["sync", "pairing"]);
        assert_eq!(p.status, Some(Status::Open));
        assert_eq!(p.author.role.as_deref(), Some("builder"));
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
        // Writing is stable.
        assert_eq!(write(&parse(&text).unwrap()), text);
    }

    #[test]
    fn accepts_crlf() {
        let crlf = SAMPLE.replace('\n', "\r\n");
        assert_eq!(parse(&crlf).unwrap(), parse(SAMPLE).unwrap());
    }

    #[test]
    fn rejects_unknown_fields() {
        let bad = SAMPLE.replace("status: open", "status: open\npriority: high");
        assert!(parse(&bad).unwrap_err().contains("priority"));
    }

    #[test]
    fn rejects_missing_header() {
        assert!(parse("just text").is_err());
        assert!(parse("---\nid: x\n").is_err());
    }

    #[test]
    fn empty_body() {
        let p = parse(&SAMPLE[..SAMPLE.find("\nThe handshake").unwrap()]).unwrap();
        assert_eq!(p.body, "");
        assert_eq!(parse(&write(&p)).unwrap(), p);
    }
}
