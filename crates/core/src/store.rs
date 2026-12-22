//! A forum on disk: `.forum/forum.yaml` and `.forum/posts/<id>.md`.

use crate::config::{self, Config};
use crate::error::{Error, Result};
use crate::frontmatter;
use crate::id;
use crate::model::Post;
use crate::validate;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const DIR: &str = ".forum";
pub const CONFIG: &str = "forum.yaml";
pub const POSTS: &str = "posts";
pub const CACHE: &str = ".cache";

#[derive(Clone, Debug)]
pub struct Forum {
    /// The repo (or folder) the forum belongs to; file links are relative to it.
    pub root: PathBuf,
    pub config: Config,
}

/// A post file as listed on disk, before it is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStamp {
    pub id: String,
    pub mtime: SystemTime,
    pub size: u64,
}

impl Forum {
    /// Open the forum of the folder `start` or its nearest parent that has one.
    pub fn discover(start: &Path) -> Result<Forum> {
        let start = start.canonicalize().map_err(|e| Error::io(start, e))?;
        let mut dir: Option<&Path> = Some(&start);
        while let Some(d) = dir {
            if d.join(DIR).join(CONFIG).is_file() {
                return Forum::open(d);
            }
            dir = d.parent();
        }
        Err(Error::NoForum)
    }

    /// Open the forum of exactly this folder.
    pub fn open(root: &Path) -> Result<Forum> {
        let path = root.join(DIR).join(CONFIG);
        let text = fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
        let config = Config::parse(&text).map_err(|msg| Error::Parse { path, msg })?;
        Ok(Forum { root: strip_verbatim(root.to_path_buf()), config })
    }

    /// Create a forum in `root`. Fails if one exists.
    pub fn init(root: &Path, name: &str) -> Result<Forum> {
        if !config::valid_name(name) {
            return Err(Error::Invalid(format!(
                "forum name {name:?} must be lowercase letters, digits, - or _"
            )));
        }
        let dir = root.join(DIR);
        if dir.join(CONFIG).exists() {
            return Err(Error::Invalid(format!("{} already has a forum", root.display())));
        }
        let posts = dir.join(POSTS);
        fs::create_dir_all(&posts).map_err(|e| Error::io(&posts, e))?;
        let gi = dir.join(".gitignore");
        fs::write(&gi, format!("{CACHE}/\n")).map_err(|e| Error::io(&gi, e))?;
        let forum = Forum { root: root.to_path_buf(), config: Config::new(name) };
        forum.save_config()?;
        Ok(forum)
    }

    pub fn name(&self) -> &str {
        &self.config.name
    }

    pub fn dir(&self) -> PathBuf {
        self.root.join(DIR)
    }

    pub fn posts_dir(&self) -> PathBuf {
        self.dir().join(POSTS)
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.dir().join(CACHE)
    }

    pub fn post_path(&self, id: &str) -> PathBuf {
        self.posts_dir().join(format!("{id}.md"))
    }

    pub fn save_config(&self) -> Result<()> {
        let path = self.dir().join(CONFIG);
        atomic_write(&path, &self.config.write())
    }

    /// Every post file with its size and modification time, from one
    /// directory listing (no file is opened).
    pub fn list(&self) -> Result<Vec<FileStamp>> {
        let dir = self.posts_dir();
        let mut out = Vec::new();
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(out),
            Err(e) => return Err(Error::io(&dir, e)),
        };
        for entry in entries {
            let entry = entry.map_err(|e| Error::io(&dir, e))?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            let Some(stem) = name.strip_suffix(".md") else { continue };
            if !id::is_id(stem) {
                continue;
            }
            let meta = entry.metadata().map_err(|e| Error::io(entry.path(), e))?;
            out.push(FileStamp {
                id: stem.to_string(),
                mtime: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                size: meta.len(),
            });
        }
        Ok(out)
    }

    pub fn exists(&self, id: &str) -> bool {
        self.post_path(id).is_file()
    }

    pub fn read(&self, id: &str) -> Result<Post> {
        let path = self.post_path(id);
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(Error::NotFound(id.into())),
            Err(e) => return Err(Error::io(&path, e)),
        };
        let post = frontmatter::parse(&text).map_err(|msg| Error::Parse { path: path.clone(), msg })?;
        if post.id != id {
            return Err(Error::Parse {
                path,
                msg: format!("the file is named {id} but its id is {}", post.id),
            });
        }
        Ok(post)
    }

    /// Read every post. Files that fail to parse are returned as errors
    /// beside the posts that did.
    pub fn load_all(&self) -> Result<(Vec<Post>, Vec<Error>)> {
        let mut posts = Vec::new();
        let mut errors = Vec::new();
        for stamp in self.list()? {
            match self.read(&stamp.id) {
                Ok(p) => posts.push(p),
                Err(e) => errors.push(e),
            }
        }
        Ok((posts, errors))
    }

    /// An ID no post in this forum uses.
    pub fn new_id(&self) -> String {
        loop {
            let id = id::generate();
            if !self.exists(&id) {
                return id;
            }
        }
    }

    /// Write a new post. It must pass the single-post rules, and the posts it
    /// names (thread, reply_to, accepted, supersedes) must exist.
    pub fn create(&self, post: &Post) -> Result<()> {
        self.check_before_write(post)?;
        if self.exists(&post.id) {
            return Err(Error::Invalid(format!("post {} already exists", post.id)));
        }
        atomic_write(&self.post_path(&post.id), &frontmatter::write(post))
    }

    /// Overwrite an existing post, for the fields that may change.
    pub fn save(&self, post: &Post) -> Result<()> {
        self.check_before_write(post)?;
        if !self.exists(&post.id) {
            return Err(Error::NotFound(post.id.clone()));
        }
        atomic_write(&self.post_path(&post.id), &frontmatter::write(post))
    }

    fn check_before_write(&self, post: &Post) -> Result<()> {
        let mut errors = validate::post(post, &self.config);
        let refs = post
            .thread
            .iter()
            .chain(post.reply_to.iter())
            .chain(post.accepted.iter())
            .chain(post.supersedes.iter());
        for r in refs {
            if !self.exists(r) {
                errors.push(format!("post {r} does not exist"));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(Error::Invalid(errors.join("; ")))
        }
    }
}

/// Write through a temporary file and a rename, so a reader (the app's
/// watcher, a hook) never sees half a post.
pub fn atomic_write(path: &Path, text: &str) -> Result<()> {
    let dir = path.parent().expect("post paths have a parent");
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    fs::write(&tmp, text).map_err(|e| Error::io(&tmp, e))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        Error::io(path, e)
    })
}

/// `canonicalize` on Windows returns `\\?\C:\...`, which git and humans
/// don't like. Drop the prefix when it is a plain drive path.
pub fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => p,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Author, Kind, Status};

    pub fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("forumia-test-{tag}-{}", id::generate()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn init_create_read_save() {
        let root = temp_dir("store");
        let mut f = Forum::init(&root, "t").unwrap();
        f.config.tags = vec!["core".into()];
        f.save_config().unwrap();
        let f = Forum::discover(&root.join(DIR)).unwrap();
        assert_eq!(f.config.tags, vec!["core"]);

        let id = f.new_id();
        let mut p = Post::new_root(id.clone(), Kind::Task, "Do it".into(), vec!["core".into()], Author::human("Ana", None), "body".into());
        f.create(&p).unwrap();
        assert!(f.create(&p).is_err(), "duplicate");
        assert_eq!(f.read(&id).unwrap(), p);

        p.status = Some(Status::Done);
        f.save(&p).unwrap();
        assert_eq!(f.read(&id).unwrap().status, Some(Status::Done));

        let reply = Post::new_reply(f.new_id(), Kind::Reply, "2b3c4d".into(), None, Author::human("Ana", None), "x".into());
        assert!(f.create(&reply).unwrap_err().to_string().contains("does not exist"));

        let (posts, errors) = f.load_all().unwrap();
        assert_eq!(posts.len(), 1);
        assert!(errors.is_empty());
        assert_eq!(f.list().unwrap().len(), 1);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn strips_verbatim_prefix() {
        assert_eq!(strip_verbatim(PathBuf::from(r"\\?\C:\x")), PathBuf::from(r"C:\x"));
        assert_eq!(strip_verbatim(PathBuf::from(r"\\?\UNC\s\x")), PathBuf::from(r"\\?\UNC\s\x"));
    }
}
