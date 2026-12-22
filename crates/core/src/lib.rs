//! forumia core: the post format, links, storage and validation.
//!
//! Everything that understands the format lives here, so the CLI, the hooks
//! and the app agree on it. See DESIGN.md at the repo root.

pub mod config;
pub mod error;
pub mod frontmatter;
pub mod git;
pub mod graph;
pub mod id;
pub mod import;
pub mod index;
pub mod links;
pub mod model;
pub mod ops;
pub mod query;
pub mod render;
pub mod search;
pub mod stale;
pub mod store;
pub mod text;
pub mod tracker;
pub mod validate;
pub mod workspace;

pub use config::Config;
pub use error::{Error, Result};
pub use index::{Entry, Index};
pub use links::{Link, Target};
pub use model::{Author, AuthorKind, Kind, Post, Source, Status, Verified};
pub use store::Forum;
