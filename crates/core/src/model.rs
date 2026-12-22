//! The in-memory post. Parsing and writing the file form is in
//! `frontmatter`; the rules are in `validate`.
//!
//! These types also go into the binary index snapshot, which is why they use
//! plain fields and no serde attributes that need a self-describing format.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    Task,
    Question,
    Decision,
    Finding,
    Note,
    Answer,
    Reply,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::Task,
        Kind::Question,
        Kind::Decision,
        Kind::Finding,
        Kind::Note,
        Kind::Answer,
        Kind::Reply,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Task => "task",
            Kind::Question => "question",
            Kind::Decision => "decision",
            Kind::Finding => "finding",
            Kind::Note => "note",
            Kind::Answer => "answer",
            Kind::Reply => "reply",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.as_str() == s)
    }

    /// Thread roots start a thread; `answer` and `reply` live inside one.
    pub fn is_root(self) -> bool {
        !matches!(self, Kind::Answer | Kind::Reply)
    }

    /// The statuses a root of this kind may have. Empty: no status at all.
    pub fn statuses(self) -> &'static [Status] {
        match self {
            Kind::Task => &[Status::Todo, Status::Doing, Status::Done, Status::Blocked],
            Kind::Question | Kind::Finding => &[Status::Open, Status::Resolved],
            _ => &[],
        }
    }

    /// The status a new root of this kind starts with.
    pub fn initial_status(self) -> Option<Status> {
        self.statuses().first().copied()
    }
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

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

    /// Still needs someone: an open question or finding, or an unfinished task.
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

/// Who wrote a post. Humans have `name` and `email`; agents have `tool`,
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
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verified {
    pub by: String,
    pub at: DateTime<Utc>,
}

/// Where an agent post came from. The excerpt is the record; the session ID
/// is a shortcut that is expected to stop working.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub session: Option<String>,
    pub excerpt: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Post {
    pub id: String,
    pub kind: Kind,
    pub title: Option<String>,
    pub tags: Vec<String>,
    pub status: Option<Status>,
    pub thread: Option<String>,
    pub reply_to: Option<String>,
    pub accepted: Option<String>,
    pub supersedes: Vec<String>,
    pub draft: bool,
    pub verified: Option<Verified>,
    pub author: Author,
    pub created: DateTime<Utc>,
    pub source: Option<Source>,
    pub body: String,
}

impl Post {
    /// A new thread root with the kind's initial status.
    pub fn new_root(
        id: String,
        kind: Kind,
        title: String,
        tags: Vec<String>,
        author: Author,
        body: String,
    ) -> Self {
        Post {
            id,
            kind,
            title: Some(title),
            tags,
            status: kind.initial_status(),
            thread: None,
            reply_to: None,
            accepted: None,
            supersedes: Vec::new(),
            draft: false,
            verified: None,
            author,
            created: now(),
            source: None,
            body,
        }
    }

    /// A reply (or answer) in the thread `thread`, answering `reply_to`.
    pub fn new_reply(
        id: String,
        kind: Kind,
        thread: String,
        reply_to: Option<String>,
        author: Author,
        body: String,
    ) -> Self {
        Post {
            id,
            kind,
            title: None,
            tags: Vec::new(),
            status: None,
            thread: Some(thread),
            reply_to,
            accepted: None,
            supersedes: Vec::new(),
            draft: false,
            verified: None,
            author,
            created: now(),
            source: None,
            body,
        }
    }

    pub fn is_root(&self) -> bool {
        self.kind.is_root()
    }

    /// The ID of the thread this post belongs to (its own for a root).
    pub fn thread_id(&self) -> &str {
        self.thread.as_deref().unwrap_or(&self.id)
    }
}

/// The current time, truncated to whole seconds as the format stores it.
pub fn now() -> DateTime<Utc> {
    use chrono::Timelike;
    Utc::now().with_nanosecond(0).expect("0 ns is valid")
}
