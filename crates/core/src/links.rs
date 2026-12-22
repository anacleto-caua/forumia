//! The `[[ ]]` link grammar.
//!
//! ```text
//! [[7k3m9q]]                        a post
//! [[@a1b2c3d]]                      a commit
//! [[src/sync.rs@a1b2c3d]]           a file at a commit
//! [[src/sync.rs#L40-72@a1b2c3d]]    a line range at a commit
//! [[around:7k3m9q]]                 any of the above in another forum
//! [[7k3m9q|label]]                  any of the above with a label
//! ```
//!
//! Links inside code (fenced blocks and backtick spans) are text, not links.

use crate::id;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Target {
    Post(String),
    Commit(String),
    File {
        path: String,
        /// 1-based inclusive line range.
        lines: Option<(u32, u32)>,
        /// Pinned commit. Written links always have one; `pin` adds it.
        sha: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    /// Another forum of the workspace, by its `name`. None: this forum.
    pub forum: Option<String>,
    pub target: Target,
    pub label: Option<String>,
    /// Byte range of the whole `[[...]]` in the body.
    pub span: Range<usize>,
}

/// Text inside `[[ ]]` that is not a valid link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadLink {
    pub text: String,
    pub span: Range<usize>,
    pub reason: &'static str,
}

impl Link {
    /// A link in a front-matter field: no label, no place in a body.
    pub fn field(forum: Option<String>, target: Target) -> Self {
        Link { forum, target, label: None, span: 0..0 }
    }

    /// The link as a front-matter field writes it: `7k3m9q`, `@a1b2c3d`,
    /// `src/a.rs#L4-9@a1b2c3d`, with a `forum:` prefix when it has one.
    pub fn to_ref(&self) -> String {
        match &self.forum {
            Some(f) => format!("{f}:{}", self.target),
            None => self.target.to_string(),
        }
    }

    pub fn is_post(&self) -> bool {
        matches!(self.target, Target::Post(_))
    }
    pub fn is_file(&self) -> bool {
        matches!(self.target, Target::File { .. })
    }
    pub fn is_commit(&self) -> bool {
        matches!(self.target, Target::Commit(_))
    }
    /// True when the link points into the forum it is written in.
    pub fn is_local(&self, this_forum: &str) -> bool {
        self.forum.as_deref().is_none_or(|f| f == this_forum)
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Target::Post(id) => f.write_str(id),
            Target::Commit(sha) => write!(f, "@{sha}"),
            Target::File { path, lines, sha } => {
                f.write_str(path)?;
                match lines {
                    Some((a, b)) if a == b => write!(f, "#L{a}")?,
                    Some((a, b)) => write!(f, "#L{a}-{b}")?,
                    None => {}
                }
                if let Some(sha) = sha {
                    write!(f, "@{sha}")?;
                }
                Ok(())
            }
        }
    }
}

impl fmt::Display for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[[")?;
        if let Some(forum) = &self.forum {
            write!(f, "{forum}:")?;
        }
        write!(f, "{}", self.target)?;
        if let Some(label) = &self.label {
            write!(f, "|{label}")?;
        }
        f.write_str("]]")
    }
}

fn is_sha(s: &str) -> bool {
    (4..=40).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn is_forum_name(s: &str) -> bool {
    !s.is_empty()
        && s.bytes().next().is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn parse_lines(s: &str) -> Option<(u32, u32)> {
    let s = s.strip_prefix('L')?;
    let (a, b) = match s.split_once('-') {
        Some((a, b)) => (a, b.strip_prefix('L').unwrap_or(b)),
        None => (s, s),
    };
    let (a, b): (u32, u32) = (a.parse().ok()?, b.parse().ok()?);
    (a >= 1 && b >= a).then_some((a, b))
}

fn valid_path(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && !p.contains('\\')
        && !p.contains('\n')
        && !p.contains("]]")
        && p.split('/').all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

/// Parse the text between `[[` and `]]`.
pub fn parse_inner(inner: &str) -> Result<(Option<String>, Target, Option<String>), &'static str> {
    let (main, label) = match inner.split_once('|') {
        Some((m, l)) => (m.trim(), Some(l.trim().to_string()).filter(|l| !l.is_empty())),
        None => (inner.trim(), None),
    };
    if main.is_empty() {
        return Err("empty link");
    }
    let (forum, rest) = match main.split_once(':') {
        Some((f, r)) if is_forum_name(f) => (Some(f.to_string()), r),
        _ => (None, main),
    };
    if let Some(sha) = rest.strip_prefix('@') {
        return if is_sha(sha) {
            Ok((forum, Target::Commit(sha.to_string()), label))
        } else {
            Err("a commit link needs a hex commit id after @")
        };
    }
    if id::is_id(rest) {
        return Ok((forum, Target::Post(rest.to_string()), label));
    }
    let (rest, sha) = match rest.rsplit_once('@') {
        Some((p, s)) if is_sha(s) => (p, Some(s.to_string())),
        Some(_) => return Err("the text after @ is not a commit id"),
        None => (rest, None),
    };
    let (path, lines) = match rest.rsplit_once('#') {
        Some((p, l)) => (p, Some(parse_lines(l).ok_or("bad line range; use #L40 or #L40-72")?)),
        None => (rest, None),
    };
    if !valid_path(path) {
        return Err("not a post id, commit or repo-relative file path");
    }
    Ok((forum, Target::File { path: path.to_string(), lines, sha }, label))
}

/// Parse a link as front-matter fields write it, without `[[ ]]` or label.
pub fn parse_ref(s: &str) -> Result<Link, &'static str> {
    if s.contains('|') {
        return Err("a link field has no label");
    }
    let (forum, target, _) = parse_inner(s)?;
    Ok(Link::field(forum, target))
}

/// Byte ranges of the body that are code, where `[[` is not a link.
fn code_ranges(body: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut fence: Option<(u8, usize, usize)> = None; // (char, run length, start)
    let mut pos = 0;
    for line in body.split_inclusive('\n') {
        let start = pos;
        pos += line.len();
        let trimmed = line.trim_start_matches(' ');
        let indent = line.len() - trimmed.len();
        let run = |c: u8| trimmed.bytes().take_while(|&b| b == c).count();
        match fence {
            Some((c, n, fstart)) => {
                if indent <= 3 && run(c) >= n && trimmed[run(c)..].trim().is_empty() {
                    out.push(fstart..pos);
                    fence = None;
                }
            }
            None => {
                let opener = [b'`', b'~'].into_iter().find(|&c| indent <= 3 && run(c) >= 3);
                if let Some(c) = opener {
                    fence = Some((c, run(c), start));
                    continue;
                }
                // Backtick spans within the line.
                let bytes = line.as_bytes();
                let mut i = 0;
                while i < bytes.len() {
                    if bytes[i] == b'`' {
                        let n = bytes[i..].iter().take_while(|&&b| b == b'`').count();
                        let open_end = i + n;
                        let mut j = open_end;
                        let mut closed = None;
                        while j < bytes.len() {
                            if bytes[j] == b'`' {
                                let m = bytes[j..].iter().take_while(|&&b| b == b'`').count();
                                if m == n {
                                    closed = Some(j + m);
                                    break;
                                }
                                j += m;
                            } else {
                                j += 1;
                            }
                        }
                        match closed {
                            Some(end) => {
                                out.push(start + i..start + end);
                                i = end;
                            }
                            None => i = open_end,
                        }
                    } else {
                        i += 1;
                    }
                }
            }
        }
    }
    if let Some((_, _, fstart)) = fence {
        out.push(fstart..body.len());
    }
    out
}

/// Every link in a body, plus the `[[...]]` texts that failed to parse.
pub fn scan(body: &str) -> (Vec<Link>, Vec<BadLink>) {
    let code = code_ranges(body);
    let in_code = |i: usize| code.iter().any(|r| r.contains(&i));
    let mut links = Vec::new();
    let mut bad = Vec::new();
    let mut from = 0;
    while let Some(off) = body[from..].find("[[") {
        let start = from + off;
        if in_code(start) {
            from = start + 2;
            continue;
        }
        let Some(len) = body[start + 2..].find("]]") else { break };
        let inner = &body[start + 2..start + 2 + len];
        let end = start + 2 + len + 2;
        if inner.contains('\n') || inner.contains("[[") {
            from = start + 2;
            continue;
        }
        match parse_inner(inner) {
            Ok((forum, target, label)) => links.push(Link { forum, target, label, span: start..end }),
            Err(reason) => bad.push(BadLink { text: body[start..end].to_string(), span: start..end, reason }),
        }
        from = end;
    }
    (links, bad)
}

/// Pin every unpinned file link in this forum to `sha`. Returns the new body
/// and the paths that were pinned.
pub fn pin(body: &str, this_forum: &str, sha: &str) -> (String, Vec<String>) {
    let (links, _) = scan(body);
    let mut out = String::with_capacity(body.len() + 16);
    let mut pinned = Vec::new();
    let mut last = 0;
    for mut link in links {
        let local = link.is_local(this_forum);
        if let Target::File { path, sha: s @ None, .. } = &mut link.target {
            if local {
                *s = Some(sha.to_string());
                pinned.push(path.clone());
                out.push_str(&body[last..link.span.start]);
                out.push_str(&link.to_string());
                last = link.span.end;
            }
        }
    }
    out.push_str(&body[last..]);
    (out, pinned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(s: &str) -> Link {
        let (links, bad) = scan(s);
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(links.len(), 1, "{links:?}");
        links.into_iter().next().unwrap()
    }

    #[test]
    fn parses_each_form() {
        assert_eq!(one("[[7k3m9q]]").target, Target::Post("7k3m9q".into()));
        assert_eq!(one("[[@a1b2c3d]]").target, Target::Commit("a1b2c3d".into()));
        assert_eq!(
            one("[[src/sync.rs@a1b2c3d]]").target,
            Target::File { path: "src/sync.rs".into(), lines: None, sha: Some("a1b2c3d".into()) }
        );
        assert_eq!(
            one("[[src/sync.rs#L40-72@a1b2c3d]]").target,
            Target::File { path: "src/sync.rs".into(), lines: Some((40, 72)), sha: Some("a1b2c3d".into()) }
        );
        assert_eq!(
            one("[[README.md#L3]]").target,
            Target::File { path: "README.md".into(), lines: Some((3, 3)), sha: None }
        );
        let l = one("see [[around:7k3m9q|the pairing question]] here");
        assert_eq!(l.forum.as_deref(), Some("around"));
        assert_eq!(l.label.as_deref(), Some("the pairing question"));
        assert_eq!(l.span, 4..42);
    }

    #[test]
    fn display_round_trips() {
        for s in [
            "[[7k3m9q]]",
            "[[@a1b2c3d]]",
            "[[src/a.rs#L4-9@a1b2c3d|x]]",
            "[[around:src/a.rs#L4@a1b2c3d]]",
            "[[around:@a1b2c3d]]",
        ] {
            assert_eq!(one(s).to_string(), s);
        }
    }

    #[test]
    fn reports_bad_links() {
        let (links, bad) = scan("[[]] [[src/x.rs#Lfoo]] [[../up.rs]] [[@xyz]]");
        assert!(links.is_empty());
        assert_eq!(bad.len(), 4);
    }

    #[test]
    fn ignores_code() {
        let body = "a `[[7k3m9q]]` b\n```\n[[7k3m9q]]\n```\n[[2b3c4d]] ``x [[7k3m9q]] ``";
        let (links, bad) = scan(body);
        assert!(bad.is_empty());
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].target, Target::Post("2b3c4d".into()));
    }

    #[test]
    fn field_refs_round_trip() {
        for s in ["7k3m9q", "@a1b2c3d", "src/a.rs#L4-9@a1b2c3d", "around:7k3m9q"] {
            assert_eq!(parse_ref(s).unwrap().to_ref(), s);
        }
        assert!(parse_ref("7k3m9q|x").is_err());
    }

    #[test]
    fn words_are_not_posts() {
        // "answer" has no digit, so it is read as a file path, not a post id.
        assert!(matches!(one("[[answer]]").target, Target::File { .. }));
    }

    #[test]
    fn pins_unpinned_local_files() {
        let body = "[[src/a.rs#L1-2]] [[src/b.rs@1111111]] [[other:src/c.rs]] [[7k3m9q]]";
        let (out, pinned) = pin(body, "me", "abcdef0123");
        assert_eq!(
            out,
            "[[src/a.rs#L1-2@abcdef0123]] [[src/b.rs@1111111]] [[other:src/c.rs]] [[7k3m9q]]"
        );
        assert_eq!(pinned, vec!["src/a.rs"]);
        let (out, _) = pin("[[me:src/a.rs]]", "me", "abcdef0123");
        assert_eq!(out, "[[me:src/a.rs@abcdef0123]]");
    }
}
