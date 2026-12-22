//! The forum as a graph for the app: one node per thread, edges for links
//! between threads (a reply's links count for its thread) and for
//! supersedes.

use crate::index::Index;
use crate::links::Target;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Serialize, Clone, Debug)]
pub struct Node {
    /// `forum:id`, unique across the workspace.
    pub key: String,
    pub forum: String,
    pub id: String,
    pub title: String,
    pub kind: &'static str,
    pub status: Option<&'static str>,
    pub tags: Vec<String>,
    /// 0 current, 1 stale, 2 superseded.
    pub level: u8,
    pub replies: usize,
    pub created: chrono::DateTime<chrono::Utc>,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Edge {
    pub from: String,
    pub to: String,
    /// `link` or `supersedes`.
    pub kind: &'static str,
}

#[derive(Serialize, Default, Debug)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

pub fn build(indexes: &[&Index]) -> Graph {
    let mut g = Graph::default();
    let names: HashMap<&str, usize> = indexes.iter().enumerate().map(|(i, x)| (x.name(), i)).collect();
    let key = |forum: &str, id: &str| format!("{forum}:{id}");
    for index in indexes {
        for e in index.entries.iter().filter(|e| e.post.is_root() && !e.post.draft) {
            let p = &e.post;
            g.nodes.push(Node {
                key: key(index.name(), &p.id),
                forum: index.name().to_string(),
                id: p.id.clone(),
                title: p.title.clone().unwrap_or_default(),
                kind: p.kind.as_str(),
                status: p.status.map(|s| s.as_str()),
                tags: p.tags.clone(),
                level: e.level(),
                replies: e.replies.len(),
                created: p.created,
            });
        }
    }
    let present: HashSet<String> = g.nodes.iter().map(|n| n.key.clone()).collect();
    let mut seen = HashSet::new();
    for index in indexes {
        for e in index.entries.iter().filter(|e| !e.post.draft) {
            let from = key(index.name(), index.root_of(e).id());
            let mut push = |to: String, kind: &'static str| {
                if to != from && present.contains(&to) {
                    let edge = Edge { from: from.clone(), to, kind };
                    if seen.insert(edge.clone()) {
                        g.edges.push(edge);
                    }
                }
            };
            for l in &e.links {
                let Target::Post(id) = &l.target else { continue };
                let forum = l.forum.as_deref().unwrap_or(index.name());
                let Some(&fi) = names.get(forum) else { continue };
                // Point at the target's thread root.
                let root = indexes[fi].get(id).map(|t| indexes[fi].root_of(t).id().to_string());
                if let Some(root) = root {
                    push(key(forum, &root), "link");
                }
            }
            for s in &e.post.supersedes {
                push(key(index.name(), s), "supersedes");
            }
        }
    }
    g
}
