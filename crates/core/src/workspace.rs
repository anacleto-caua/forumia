//! The workspace: the list of forums searched together, shared by the CLI
//! and the app. Stored in `%APPDATA%\forumia\workspace.yaml` on Windows and
//! `~/.config/forumia/workspace.yaml` elsewhere (override with
//! `FORUMIA_WORKSPACE`).

use crate::error::{Error, Result};
use crate::index::Index;
use crate::store::{self, Forum};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
    #[serde(default)]
    pub forums: Vec<PathBuf>,
}

pub fn path() -> PathBuf {
    if let Some(p) = std::env::var_os("FORUMIA_WORKSPACE") {
        return PathBuf::from(p);
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("forumia").join("workspace.yaml")
}

impl Workspace {
    pub fn load() -> Result<Workspace> {
        let p = path();
        match std::fs::read_to_string(&p) {
            Ok(t) => serde_norway::from_str(&t).map_err(|e| Error::Parse { path: p, msg: e.to_string() }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Workspace::default()),
            Err(e) => Err(Error::io(p, e)),
        }
    }

    pub fn save(&self) -> Result<()> {
        let p = path();
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        }
        store::atomic_write(&p, &serde_norway::to_string(self).expect("workspace serializes"))
    }

    /// Add a forum folder; returns false if it was already there.
    pub fn add(&mut self, dir: &Path) -> Result<bool> {
        let forum = Forum::discover(dir)?;
        if self.forums.iter().any(|f| same(f, &forum.root)) {
            return Ok(false);
        }
        self.forums.push(forum.root);
        Ok(true)
    }

    pub fn remove(&mut self, dir: &Path) -> bool {
        let before = self.forums.len();
        self.forums.retain(|f| !same(f, dir));
        before != self.forums.len()
    }

    /// Open every forum; ones that fail are returned as errors.
    pub fn open(&self) -> (Vec<Forum>, Vec<(PathBuf, Error)>) {
        let mut ok = Vec::new();
        let mut bad = Vec::new();
        for p in &self.forums {
            match Forum::open(p) {
                Ok(f) => ok.push(f),
                Err(e) => bad.push((p.clone(), e)),
            }
        }
        (ok, bad)
    }
}

fn same(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| store::strip_verbatim(p.canonicalize().unwrap_or_else(|_| p.to_path_buf()));
    norm(a) == norm(b)
}

/// Load the indexes of several forums.
pub fn load_all(forums: Vec<Forum>) -> Vec<Result<Index>> {
    forums.into_iter().map(Index::load).collect()
}
