//! forumia core: the post format, links, storage and validation.
//!
//! Everything that understands the format lives here, so the CLI, the hooks
//! and the app agree on it. See DESIGN.md at the repo root.

pub mod config;
pub mod error;
pub mod frontmatter;
pub mod id;
pub mod links;
pub mod model;
pub mod store;
pub mod validate;

pub use config::Config;
pub use error::{Error, Result};
pub use links::{Link, Target};
pub use model::{Author, AuthorKind, Kind, Post, Source, Status, Verified};
pub use store::Forum;
