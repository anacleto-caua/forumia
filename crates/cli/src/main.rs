//! `forum`: the command-line front end of forumia, for agents, hooks and
//! terminals. See DESIGN.md §8.

mod hook;
mod install;
mod out;

use anyhow::{anyhow, bail, Context, Result};
use clap::{Parser, Subcommand};
use forum_core::git::Git;
use forum_core::index::Index;
use forum_core::model::{Author, Kind, Post, Source, Status, Verified};
use forum_core::search::{self, Options};
use forum_core::workspace::Workspace;
use forum_core::{links, query, validate, Forum};
use std::io::{IsTerminal, Read};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "forum", version, about = "A forum in your repo for you and your agents", max_term_width = 100)]
struct Cli {
    /// Use the forum of this folder instead of the current one.
    #[arg(long, global = true, value_name = "DIR")]
    forum: Option<PathBuf>,
    /// Write as a human even when run by an agent.
    #[arg(long, global = true)]
    as_human: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Create a forum (.forum/) in the current folder.
    Init {
        /// Name used by other forums to link here (lowercase).
        name: Option<String>,
        /// Allowed tags, comma-separated.
        #[arg(long, value_delimiter = ',')]
        tags: Vec<String>,
        /// What the project is for.
        #[arg(long)]
        goal: Option<String>,
    },
    /// Search posts. See `forum help-query` for the language.
    #[command(visible_alias = "s")]
    Search {
        query: Vec<String>,
        /// 0: current only, 1: add stale, 2: add superseded.
        #[arg(long, short)]
        depth: Option<u8>,
        #[arg(long, short, default_value_t = 30)]
        limit: usize,
        /// Search every forum in the workspace.
        #[arg(long, short)]
        all: bool,
        #[arg(long)]
        json: bool,
    },
    /// Show a post with its thread.
    Show {
        id: String,
        #[arg(long)]
        json: bool,
    },
    /// Posts that link to a file (or a line of it): `forum about src/x.rs#L40`.
    About {
        path: String,
        #[arg(long, short)]
        depth: Option<u8>,
        #[arg(long)]
        json: bool,
    },
    /// Start a thread. The body comes from --body or stdin.
    New {
        /// task, question, decision, finding or note.
        kind: String,
        #[arg(long, short)]
        title: String,
        #[arg(long, value_delimiter = ',')]
        tags: Vec<String>,
        #[arg(long, short)]
        body: Option<String>,
        /// IDs this post replaces.
        #[arg(long, value_delimiter = ',')]
        supersedes: Vec<String>,
        /// The part of the conversation this came from (agents).
        #[arg(long)]
        excerpt: Option<String>,
        /// Force a draft, or force a published post.
        #[arg(long, conflicts_with = "publish")]
        draft: bool,
        #[arg(long)]
        publish: bool,
        /// Starting status (tasks: todo, doing; questions: open).
        #[arg(long)]
        status: Option<String>,
    },
    /// Reply in a thread. The body comes from --body or stdin.
    Reply {
        /// The post to reply to (its thread is found automatically).
        id: String,
        /// Mark this reply as an answer (question threads).
        #[arg(long)]
        answer: bool,
        #[arg(long, short)]
        body: Option<String>,
        #[arg(long)]
        excerpt: Option<String>,
    },
    /// Set a thread's status: todo, doing, done, blocked, open, resolved.
    Status { id: String, status: String },
    /// Accept an answer to a question (also resolves it).
    Accept { question: String, answer: String },
    /// Mark <old> as replaced by <new>.
    Supersede { old: String, new: String },
    /// Mark an agent post as checked by you.
    Verify { id: String },
    /// Publish a draft.
    Approve { id: String },
    /// Delete a draft you don't want.
    Discard { id: String },
    /// List or add allowed tags.
    Tag {
        #[command(subcommand)]
        cmd: TagCmd,
    },
    /// Print the overview (goal, tasks, decisions, open, log).
    Tracker {
        /// Also write it to TRACKER.md beside .forum/.
        #[arg(long)]
        write: bool,
    },
    /// Check every post: format, references, links, staleness.
    Check {
        /// Pin unpinned file links to HEAD.
        #[arg(long)]
        fix: bool,
    },
    /// What's new, for an agent starting work.
    Digest,
    /// Bring outside records in.
    Import {
        #[command(subcommand)]
        cmd: ImportCmd,
    },
    /// The forums searched by `--all` and shown in the app.
    Workspace {
        #[command(subcommand)]
        cmd: WorkspaceCmd,
    },
    /// Claude Code hook entry; reads the hook's JSON on stdin.
    Hook { event: String },
    /// Set up an agent tool in this repo.
    Install {
        #[command(subcommand)]
        cmd: InstallCmd,
    },
    /// Print the search language reference.
    HelpQuery,
}

#[derive(Subcommand)]
enum TagCmd {
    List,
    Add { names: Vec<String> },
}

#[derive(Subcommand)]
enum ImportCmd {
    /// Turn a TRACKER.md into posts.
    Tracker { file: PathBuf },
}

#[derive(Subcommand)]
enum WorkspaceCmd {
    List,
    Add { dir: Option<PathBuf> },
    Remove { dir: PathBuf },
}

#[derive(Subcommand)]
enum InstallCmd {
    /// Hooks, the forum skill and a CLAUDE.md section for Claude Code.
    Claude,
}

pub const QUERY_HELP: &str = include_str!("../../../claude/query.md");

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(cli) {
        eprintln!("forum: {e:#}");
        std::process::exit(1);
    }
}

fn forum(cli_dir: &Option<PathBuf>) -> Result<Forum> {
    let start = match cli_dir {
        Some(d) => d.clone(),
        None => std::env::current_dir()?,
    };
    Ok(Forum::discover(&start)?)
}

fn read_body(body: Option<String>) -> Result<String> {
    if let Some(b) = body {
        return Ok(b);
    }
    let mut stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Ok(String::new());
    }
    let mut s = String::new();
    stdin.read_to_string(&mut s)?;
    Ok(s)
}

/// Who is writing. Agents are recognised from Claude Code's environment;
/// the model and subagent come from what the hooks recorded for the session.
fn author(as_human: bool, f: Option<&Forum>) -> Author {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    if !as_human && env("FORUM_AUTHOR").as_deref() != Some("human") && env("CLAUDECODE").as_deref() == Some("1") {
        let session = env("CLAUDE_CODE_SESSION_ID").or_else(|| env("FORUM_SESSION"));
        let (model, role) = match (f, &session) {
            (Some(f), Some(s)) => hook::who(f, s).unwrap_or((None, None)),
            _ => (None, None),
        };
        let model = model.or_else(|| env("FORUM_MODEL")).unwrap_or_else(|| "unknown".into());
        let mut a = Author::agent("claude-code", model);
        a.role = role.or_else(|| env("FORUM_ROLE"));
        a.session = session;
        return a;
    }
    let git = |k: &str| {
        std::process::Command::new("git")
            .args(["config", k])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let name = git("user.name").or_else(|| env("USERNAME")).or_else(|| env("USER")).unwrap_or_else(|| "someone".into());
    Author::human(name, git("user.email"))
}

/// Pin file links to HEAD and warn about links that point at uncommitted
/// changes or at posts that don't exist.
fn prepare_body(f: &Forum, body: &str) -> String {
    let body = body.trim().replace("\r\n", "\n");
    let Some(git) = Git::open(&f.root) else { return body };
    let Some(head) = git.head() else { return body };
    let short = head.to_hex_with_len(10).to_string();
    let (pinned, paths) = links::pin(&body, f.name(), &short);
    for p in paths {
        if git.dirty(&f.root, &p) {
            eprintln!("forum: warning: {p} differs from HEAD; its link is pinned to {short}, which may not match what you saw");
        }
    }
    let (ls, bad) = links::scan(&pinned);
    for b in bad {
        eprintln!("forum: warning: {} is not a valid link ({})", b.text, b.reason);
    }
    for l in ls {
        if let links::Target::Post(id) = &l.target {
            if l.is_local(f.name()) && !f.exists(id) {
                eprintln!("forum: warning: [[{id}]] links to a post that does not exist");
            }
        }
    }
    pinned
}

fn resolve_id(f: &Forum, id: &str) -> Result<String> {
    let id = id.trim_start_matches('#').to_lowercase();
    if f.exists(&id) {
        Ok(id)
    } else {
        bail!("no post {id} in forum {}", f.name())
    }
}

fn run(cli: Cli) -> Result<()> {
    match cli.cmd {
        Cmd::Init { name, tags, goal } => {
            let dir = cli.forum.clone().unwrap_or(std::env::current_dir()?);
            let name = match name {
                Some(n) => n,
                None => dir
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.to_lowercase().replace([' ', '.'], "-"))
                    .ok_or_else(|| anyhow!("give the forum a name: forum init <name>"))?,
            };
            let mut f = Forum::init(&dir, &name)?;
            f.config.tags = tags;
            f.config.goal = goal.unwrap_or_default();
            f.save_config()?;
            println!("created {} (forum {name})", f.dir().display());
        }
        Cmd::Search { query, depth, limit, all, json } => {
            let q = query.join(" ");
            let indexes = if all { workspace_indexes()? } else { vec![Index::load(forum(&cli.forum)?)?] };
            let refs: Vec<&Index> = indexes.iter().collect();
            let parsed = query::parse(&q)?;
            let r = search::search(&refs, &parsed, &Options { depth, limit, ..Options::default() });
            out::results(&refs, &r, json, all)?;
        }
        Cmd::Show { id, json } => {
            let f = forum(&cli.forum)?;
            let id = resolve_id(&f, &id)?;
            let index = Index::load(f)?;
            out::thread(&index, &id, json)?;
        }
        Cmd::About { path, depth, json } => {
            let index = Index::load(forum(&cli.forum)?)?;
            let path = path.replace('\\', "/");
            let q = query::parse(&format!("file:{path}"))?;
            let r = search::search(&[&index], &q, &Options { depth, ..Options::default() });
            out::results(&[&index], &r, json, false)?;
        }
        Cmd::New { kind, title, tags, body, supersedes, excerpt, draft, publish, status } => {
            let f = forum(&cli.forum)?;
            let kind = Kind::parse(&kind).filter(|k| k.is_root()).ok_or_else(|| {
                anyhow!("kind is task, question, decision, finding or note (replies use `forum reply`)")
            })?;
            let body = prepare_body(&f, &read_body(body)?);
            let a = author(cli.as_human, Some(&f));
            let mut p = Post::new_root(f.new_id(), kind, title.trim().to_string(), tags, a, body);
            p.supersedes = supersedes.iter().map(|s| resolve_id(&f, s)).collect::<Result<_>>()?;
            if let Some(s) = status {
                p.status = Some(Status::parse(&s).ok_or_else(|| anyhow!("unknown status {s}"))?);
            }
            if let Some(x) = excerpt {
                p.source = Some(Source { session: p.author.session.clone(), excerpt: x });
            }
            p.draft = draft
                || (!publish && p.author.is_agent() && f.config.agent_drafts && kind != Kind::Task);
            f.create(&p)?;
            println!("{}", p.id);
            if p.draft {
                eprintln!("forum: {} is a draft until a human approves it (forum approve {})", p.id, p.id);
            }
        }
        Cmd::Reply { id, answer, body, excerpt } => {
            let f = forum(&cli.forum)?;
            let target = f.read(&resolve_id(&f, &id)?)?;
            let thread = target.thread_id().to_string();
            let root = f.read(&thread)?;
            let kind = if answer {
                if root.kind != Kind::Question {
                    bail!("answers go in question threads; {thread} is a {}", root.kind);
                }
                Kind::Answer
            } else {
                Kind::Reply
            };
            let body = prepare_body(&f, &read_body(body)?);
            if body.is_empty() {
                bail!("a reply needs a body (--body or stdin)");
            }
            let reply_to = (target.id != thread).then(|| target.id.clone());
            let mut p = Post::new_reply(f.new_id(), kind, thread, reply_to, author(cli.as_human, Some(&f)), body);
            if let Some(x) = excerpt {
                p.source = Some(Source { session: p.author.session.clone(), excerpt: x });
            }
            f.create(&p)?;
            println!("{}", p.id);
        }
        Cmd::Status { id, status } => {
            let f = forum(&cli.forum)?;
            let mut p = f.read(&resolve_id(&f, &id)?)?;
            let s = Status::parse(&status).ok_or_else(|| anyhow!("unknown status {status}"))?;
            if !p.is_root() {
                bail!("{} is a reply; set the status on its thread {}", p.id, p.thread_id());
            }
            p.status = Some(s);
            f.save(&p)?;
            println!("{} {s}", p.id);
        }
        Cmd::Accept { question, answer } => {
            let f = forum(&cli.forum)?;
            let mut q = f.read(&resolve_id(&f, &question)?)?;
            let a = f.read(&resolve_id(&f, &answer)?)?;
            if a.kind != Kind::Answer || a.thread.as_deref() != Some(&q.id) {
                bail!("{} is not an answer in thread {}", a.id, q.id);
            }
            q.accepted = Some(a.id.clone());
            q.status = Some(Status::Resolved);
            f.save(&q)?;
            println!("{} accepted {}", q.id, a.id);
        }
        Cmd::Supersede { old, new } => {
            let f = forum(&cli.forum)?;
            let old = resolve_id(&f, &old)?;
            let mut n = f.read(&resolve_id(&f, &new)?)?;
            if !n.supersedes.contains(&old) {
                n.supersedes.push(old.clone());
            }
            f.save(&n)?;
            println!("{} supersedes {old}", n.id);
        }
        Cmd::Verify { id } => {
            let f = forum(&cli.forum)?;
            let mut p = f.read(&resolve_id(&f, &id)?)?;
            if !p.author.is_agent() {
                bail!("only agent posts are verified; {} was written by a human", p.id);
            }
            let by = author(true, None).name.unwrap_or_default();
            p.verified = Some(Verified { by, at: forum_core::model::now() });
            f.save(&p)?;
            println!("{} verified", p.id);
        }
        Cmd::Approve { id } => {
            let f = forum(&cli.forum)?;
            let mut p = f.read(&resolve_id(&f, &id)?)?;
            p.draft = false;
            f.save(&p)?;
            println!("{} published", p.id);
        }
        Cmd::Discard { id } => {
            let f = forum(&cli.forum)?;
            let p = f.read(&resolve_id(&f, &id)?)?;
            if !p.draft {
                bail!("{} is published; supersede it instead of deleting", p.id);
            }
            std::fs::remove_file(f.post_path(&p.id))?;
            println!("{} discarded", p.id);
        }
        Cmd::Tag { cmd } => {
            let mut f = forum(&cli.forum)?;
            match cmd {
                TagCmd::List => {
                    for t in &f.config.tags {
                        println!("{t}");
                    }
                }
                TagCmd::Add { names } => {
                    for n in names {
                        if !forum_core::config::valid_tag(&n) {
                            bail!("tag {n:?} must be lowercase letters, digits, - or _");
                        }
                        if !f.config.has_tag(&n) {
                            f.config.tags.push(n);
                        }
                    }
                    f.config.tags.sort();
                    f.save_config()?;
                    println!("{}", f.config.tags.join(", "));
                }
            }
        }
        Cmd::Tracker { write } => {
            let index = Index::load(forum(&cli.forum)?)?;
            let text = forum_core::tracker::render(&index, 60);
            if write {
                let path = index.forum.root.join("TRACKER.md");
                std::fs::write(&path, &text).with_context(|| format!("writing {}", path.display()))?;
                println!("wrote {}", path.display());
            } else {
                print!("{text}");
            }
        }
        Cmd::Check { fix } => check(&forum(&cli.forum)?, fix)?,
        Cmd::Digest => {
            let index = Index::load(forum(&cli.forum)?)?;
            print!("{}", hook::digest(&index, false));
        }
        Cmd::Import { cmd: ImportCmd::Tracker { file } } => {
            let mut f = forum(&cli.forum)?;
            let text = std::fs::read_to_string(&file).with_context(|| format!("reading {}", file.display()))?;
            let r = forum_core::import::tracker(&mut f, &text, &author(true, None))?;
            println!(
                "imported {} tasks, {} decisions, {} open questions{}{}",
                r.tasks.len(),
                r.decisions,
                r.open,
                if r.goal.is_some() { ", the goal" } else { "" },
                r.log_note.as_ref().map(|id| format!(", and the log as note {id}")).unwrap_or_default()
            );
            for (old, new) in &r.tasks {
                println!("  {old} -> {new}");
            }
        }
        Cmd::Workspace { cmd } => {
            let mut ws = Workspace::load()?;
            match cmd {
                WorkspaceCmd::List => {
                    for p in &ws.forums {
                        let name = Forum::open(p).map(|f| f.config.name).unwrap_or_else(|e| format!("(error: {e})"));
                        println!("{name:<16} {}", p.display());
                    }
                }
                WorkspaceCmd::Add { dir } => {
                    let dir = dir.unwrap_or(std::env::current_dir()?);
                    if ws.add(&dir)? {
                        ws.save()?;
                        println!("added");
                    } else {
                        println!("already in the workspace");
                    }
                }
                WorkspaceCmd::Remove { dir } => {
                    if ws.remove(&dir) {
                        ws.save()?;
                        println!("removed");
                    } else {
                        println!("not in the workspace");
                    }
                }
            }
        }
        Cmd::Hook { event } => hook::run(&event)?,
        Cmd::Install { cmd: InstallCmd::Claude } => install::claude(&forum(&cli.forum)?)?,
        Cmd::HelpQuery => print!("{QUERY_HELP}"),
    }
    Ok(())
}

fn workspace_indexes() -> Result<Vec<Index>> {
    let ws = Workspace::load()?;
    let (forums, bad) = ws.open();
    for (p, e) in bad {
        eprintln!("forum: skipping {}: {e}", p.display());
    }
    if forums.is_empty() {
        bail!("the workspace is empty; add forums with `forum workspace add <dir>`");
    }
    forums.into_iter().map(|f| Index::load(f).map_err(Into::into)).collect()
}

fn check(f: &Forum, fix: bool) -> Result<()> {
    let (posts, errors) = f.load_all()?;
    let mut problems = 0;
    for e in errors {
        println!("{e}");
        problems += 1;
    }
    if fix {
        let git = Git::open(&f.root).and_then(|g| g.head().map(|h| (g, h)));
        if let Some((_, head)) = git {
            let short = head.to_hex_with_len(10).to_string();
            for p in &posts {
                let (body, pinned) = links::pin(&p.body, f.name(), &short);
                if !pinned.is_empty() {
                    let mut q = p.clone();
                    q.body = body;
                    f.save(&q)?;
                    println!("{}: pinned {}", p.id, pinned.join(", "));
                }
            }
        }
    }
    let (posts, _) = f.load_all()?;
    for p in &posts {
        for msg in validate::post(p, &f.config) {
            println!("{}: {msg}", p.id);
            problems += 1;
        }
    }
    for pr in validate::forum(&posts, &f.config) {
        println!("{}: {}", pr.id, pr.msg);
        problems += 1;
    }
    let index = Index::load(f.clone())?;
    let stale: Vec<_> = index.entries.iter().filter(|e| e.is_stale() && !e.is_superseded()).collect();
    for e in &stale {
        let what: Vec<String> = e
            .anchors
            .iter()
            .filter(|a| matches!(a.state, forum_core::stale::AnchorState::Stale | forum_core::stale::AnchorState::Gone))
            .map(|a| {
                let l = &e.links[a.link as usize];
                format!("{} {}", l.target, if a.state == forum_core::stale::AnchorState::Gone { "is gone" } else { "changed" })
            })
            .collect();
        println!("{}: stale: {}", e.post.id, what.join("; "));
    }
    println!(
        "{} posts, {problems} problem{}, {} stale",
        posts.len(),
        if problems == 1 { "" } else { "s" },
        stale.len()
    );
    if problems > 0 {
        std::process::exit(2);
    }
    Ok(())
}
