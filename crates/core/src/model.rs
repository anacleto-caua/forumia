//! The in-memory entry. Parsing and writing the file form is in
//! `frontmatter`; the rules are in `validate`. DESIGN.md §3.
//!
//! These types also go into the binary index snapshot, which is why they use
//! plain fields and no serde attributes that need a self-describing format.

use crate::links::{Link, Target};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Tags the tool gives meaning to. Every other tag is the repo's own.
pub const TASK: &str = "task";
pub const DECISION: &str = "decision";
pub const QUESTION: &str = "question";
pub const RESERVED_TAGS: [&str; 3] = [TASK, DECISION, QUESTION];

/// Field names the tool reads. Any other field is the repo's own.
pub const KNOWN_FIELDS: [&str; 13] = [
    "id", "title", "tags", "status", "on", "to", "files", "links", "supersedes", "author", "created", "source",
    "body",
];

/// Fields of the old forum format, which `forum migrate` rewrites.
pub const LEGACY_FIELDS: [&str; 6] = ["kind", "thread", "reply_to", "accepted", "draft", "verified"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Status {
    Todo,
    Doing,
    Done,
    Blocked,
    Open,
    Resolved,
}

impl Status {
    pub const ALL: [Status; 6] = [
        Status::Todo,
        Status::Doing,
        Status::Done,
        Status::Blocked,
        Status::Open,
        Status::Resolved,
    ];
    /// The statuses of a task.
    pub const TASK: [Status; 4] = [Status::Todo, Status::Doing, Status::Done, Status::Blocked];
    /// The statuses of anything else that has one.
    pub const OTHER: [Status; 2] = [Status::Open, Status::Resolved];

    pub fn as_str(self) -> &'static str {
        match self {
            Status::Todo => "todo",
            Status::Doing => "doing",
            Status::Done => "done",
            Status::Blocked => "blocked",
            Status::Open => "open",
            Status::Resolved => "resolved",
        }
    }

    pub fn parse(s: &str) -> Option<Status> {
        Status::ALL.into_iter().find(|k| k.as_str() == s)
    }

    /// Still needs someone: not done and not resolved.
    pub fn is_open(self) -> bool {
        !matches!(self, Status::Done | Status::Resolved)
    }
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthorKind {
    Human,
    Agent,
}

/// Who wrote an entry. Humans have `name` and `email`; agents have `tool`,
/// `model` and optionally `role` and `session`. Filled in by the tool, never
/// typed by an agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Author {
    pub kind: AuthorKind,
    pub name: Option<String>,
    pub email: Option<String>,
    pub tool: Option<String>,
    pub model: Option<String>,
    pub role: Option<String>,
    pub session: Option<String>,
}

impl Author {
    pub fn human(name: impl Into<String>, email: Option<String>) -> Self {
        Author {
            kind: AuthorKind::Human,
            name: Some(name.into()),
            email,
            tool: None,
            model: None,
            role: None,
            session: None,
        }
    }

    pub fn agent(tool: impl Into<String>, model: impl Into<String>) -> Self {
        Author {
            kind: AuthorKind::Agent,
            name: None,
            email: None,
            tool: Some(tool.into()),
            model: Some(model.into()),
            role: None,
            session: None,
        }
    }

    pub fn is_agent(&self) -> bool {
        self.kind == AuthorKind::Agent
    }

    /// Short form for lists: a human's name, or `model (role)` for an agent.
    pub fn short(&self) -> String {
        match self.kind {
            AuthorKind::Human => self.name.clone().unwrap_or_default(),
            AuthorKind::Agent => {
                let model = self.model.as_deref().or(self.tool.as_deref()).unwrap_or("agent");
                match &self.role {
                    Some(r) => format!("{model} ({r})"),
                    None => model.to_string(),
                }
            }
        }
    }

    /// Whether `to: <who>` names this author. `user` (or `human`) is any
    /// human, `agent` (or `claude`) any agent; otherwise a human's name or
    /// an agent's role, ignoring case.
    pub fn answers_to(&self, who: &str) -> bool {
        let who = who.trim().to_lowercase();
        match who.as_str() {
            "user" | "human" => self.kind == AuthorKind::Human,
            "agent" | "claude" => self.kind == AuthorKind::Agent,
            _ => [&self.name, &self.role].into_iter().flatten().any(|n| n.to_lowercase() == who),
        }
    }
}

/// Where an agent entry came from. The excerpt is the record; the session ID
/// is a shortcut that is expected to stop working.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub session: Option<String>,
    pub excerpt: String,
}

/// A value of a field the repo made up: text, a number (kept as written), a
/// yes/no, or a list of those.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Value {
    Str(String),
    Num(String),
    Bool(bool),
    List(Vec<Value>),
}

impl Value {
    /// Each scalar as text, for search and display.
    pub fn texts(&self) -> Vec<String> {
        match self {
            Value::Str(s) | Value::Num(s) => vec![s.clone()],
            Value::Bool(b) => vec![b.to_string()],
            Value::List(v) => v.iter().flat_map(Value::texts).collect(),
        }
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.texts().join(", "))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Post {
    pub id: String,
    pub title: Option<String>,
    pub tags: Vec<String>,
    pub status: Option<Status>,
    /// The entry this one comments on.
    pub on: Option<String>,
    /// Who the entry is addressed to; it waits on them.
    pub to: Option<String>,
    /// Code the entry is about. Every one is a `Target::File`.
    pub files: Vec<Link>,
    /// Related entries and commits.
    pub links: Vec<Link>,
    pub supersedes: Vec<String>,
    pub author: Author,
    pub created: DateTime<Utc>,
    pub source: Option<Source>,
    /// The repo's own fields, in the order they were written.
    pub fields: Vec<(String, Value)>,
    pub body: String,
}

impl Post {
    /// A new entry; a task starts as `todo`.
    pub fn new(id: String, title: Option<String>, tags: Vec<String>, author: Author, body: String) -> Self {
        let status = tags.iter().any(|t| t == TASK).then_some(Status::Todo);
        Post {
            id,
            title,
            tags,
            status,
            on: None,
            to: None,
            files: Vec::new(),
            links: Vec::new(),
            supersedes: Vec::new(),
            author,
            created: now(),
            source: None,
            fields: Vec::new(),
            body,
        }
    }

    /// A comment on the entry `on`.
    pub fn comment(id: String, on: String, author: Author, body: String) -> Self {
        let mut p = Post::new(id, None, Vec::new(), author, body);
        p.on = Some(on);
        p
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }
    pub fn is_task(&self) -> bool {
        self.has_tag(TASK)
    }
    pub fn is_decision(&self) -> bool {
        self.has_tag(DECISION)
    }
    pub fn is_question(&self) -> bool {
        self.has_tag(QUESTION)
    }
    pub fn is_comment(&self) -> bool {
        self.on.is_some()
    }
    /// Not a comment.
    pub fn is_root(&self) -> bool {
        self.on.is_none()
    }

    /// Still needs someone: a task not done; a question or an entry addressed
    /// to someone, not resolved; anything else marked open or blocked.
    pub fn is_open(&self) -> bool {
        if self.is_task() {
            self.status != Some(Status::Done)
        } else if self.is_question() || self.to.is_some() {
            self.status != Some(Status::Resolved)
        } else {
            self.status.is_some_and(Status::is_open)
        }
    }

    /// The statuses this entry may have.
    pub fn statuses(&self) -> &'static [Status] {
        if self.is_task() {
            &Status::TASK
        } else {
            &Status::OTHER
        }
    }

    /// The first reserved tag, or the first tag: the word lists show.
    pub fn label(&self) -> &str {
        if self.is_comment() {
            return "comment";
        }
        RESERVED_TAGS
            .into_iter()
            .find(|r| self.has_tag(r))
            .or_else(|| self.tags.first().map(String::as_str))
            .unwrap_or("entry")
    }

    /// The title, or the start of the body for an entry without one.
    pub fn headline(&self) -> String {
        if let Some(t) = self.title.as_deref().filter(|t| !t.trim().is_empty()) {
            return t.to_string();
        }
        let line = self.body.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
        let mut s: String = line.chars().take(100).collect();
        if line.chars().count() > 100 {
            s.push('…');
        }
        s
    }

    /// A field of the repo's own.
    pub fn field(&self, name: &str) -> Option<&Value> {
        self.fields.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    /// `files` then `links`: every link in the front matter, in order. The
    /// index numbers anchors by position in this list.
    pub fn refs(&self) -> impl Iterator<Item = &Link> {
        self.files.iter().chain(&self.links)
    }

    /// Whether the front matter already links this target.
    pub fn links_to(&self, forum: Option<&str>, target: &Target) -> bool {
        self.refs().any(|l| l.forum.as_deref() == forum && same_target(&l.target, target))
    }
}

/// Two targets name the same thing; a file link ignores its pinned commit.
fn same_target(a: &Target, b: &Target) -> bool {
    match (a, b) {
        (Target::File { path: p, lines: l, .. }, Target::File { path: q, lines: m, .. }) => p == q && l == m,
        _ => a == b,
    }
}

/// The current time, truncated to whole seconds as the format stores it.
pub fn now() -> DateTime<Utc> {
    use chrono::Timelike;
    Utc::now().with_nanosecond(0).expect("0 ns is valid")
}
