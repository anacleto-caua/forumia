//! `forum`: the command-line front end of forumia, for agents, hooks and
//! terminals. See DESIGN.md §8.

mod hook;
mod install;
mod out;

use anyhow::{anyhow, bail, Context, Result};
use clap::{Parser, Subcommand};
use forum_core::index::Index;
use forum_core::model::{Author, Post, Source, Status, Value, KNOWN_FIELDS, LEGACY_FIELDS, RESERVED_TAGS};
use forum_core::search::{self, Options};
use forum_core::workspace::Workspace;
use forum_core::{frontmatter, index, links, ops, query, validate, Forum};
use std::io::{IsTerminal, Read};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "forum", version, about = "A structured memory in your repo, for your agent and you", max_term_width = 100)]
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
        /// What the project is for.
        #[arg(long)]
        goal: Option<String>,
    },
    /// Search entries. See `forum help-query` for the language.
    #[command(visible_alias = "s")]
    Search {
        query: Vec<String>,
        /// 0: current, 1: add stale, 2: add superseded. Stale decisions and
        /// open entries show at 0.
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
    /// Show an entry with its comments.
    Show {
        #[arg(required = true)]
        ids: Vec<String>,
        #[arg(long)]
        json: bool,
    },
    /// Entries that link to a file (or a line of it): `forum about src/x.rs#L40`.
    About {
        path: String,
        #[arg(long, short)]
        depth: Option<u8>,
        #[arg(long)]
        json: bool,
    },
    /// Write an entry. The body comes from --body or stdin.
    New {
        /// One line; an entry needs a title or a body.
        #[arg(long, short)]
        title: Option<String>,
        /// Free tags; task, decision and question are reserved.
        #[arg(long, value_delimiter = ',')]
        tags: Vec<String>,
        /// Address the entry to someone (`user`): it waits on them.
        #[arg(long)]
        to: Option<String>,
        #[arg(long, short)]
        body: Option<String>,
        /// Code the entry is about: path or path#L40-72 (repeatable).
        #[arg(long)]
        file: Vec<String>,
        /// A related entry, `@commit` or `forum:id` (repeatable).
        #[arg(long)]
        link: Vec<String>,
        /// A field of your own: key=value (repeatable).
        #[arg(long = "set", value_name = "KEY=VALUE")]
        set: Vec<String>,
        /// IDs this entry replaces.
        #[arg(long, value_delimiter = ',')]
        supersedes: Vec<String>,
        /// The part of the conversation this came from (agents).
        #[arg(long)]
        excerpt: Option<String>,
        /// Starting status (tasks: todo, doing, done; others: open).
        #[arg(long)]
        status: Option<String>,
        /// Also write the finished task this entry came from, and link to it.
        /// Its id is printed on a second line; start the commit message with it.
        #[arg(long, value_name = "TITLE")]
        task: Option<String>,
    },
    /// Comment on an entry. The body comes from --body or stdin.
    Comment {
        /// The entry (or comment) to comment on.
        id: String,
        #[arg(long, short)]
        body: Option<String>,
        #[arg(long)]
        excerpt: Option<String>,
        #[arg(long)]
        file: Vec<String>,
        #[arg(long)]
        link: Vec<String>,
        #[arg(long, value_delimiter = ',')]
        tags: Vec<String>,
        #[arg(long = "set", value_name = "KEY=VALUE")]
        set: Vec<String>,
    },
    /// Set an entry's status: todo, doing, done, blocked (tasks); open, resolved.
    Status {
        id: String,
        status: String,
        /// A comment to write with it: what was done, or why it is blocked.
        #[arg(long, short)]
        body: Option<String>,
    },
    /// Mark <old> as replaced by <new>.
    Supersede { old: String, new: String },
    /// Entries waiting on someone (default: the user).
    Waiting { who: Option<String> },
    /// List the tags in use, with counts.
    Tags,
    /// Rewrite an old-format forum in the current format.
    Migrate,
    /// Print the overview (goal, tasks, decisions, open, log).
    Tracker,
    /// Check every entry: format, references, links, staleness.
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
enum ImportCmd {
    /// Turn a TRACKER.md into entries.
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

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// `forum search x | head`: head stops reading early, and `println!` panics
/// when its pipe is gone. The reader has what it wanted, so end quietly.
fn quiet_on_closed_pipe() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let text = info.payload().downcast_ref::<String>().map(String::as_str).unwrap_or("");
        if text.starts_with("failed printing to stdout") {
            std::process::exit(0);
        }
        default(info);
    }));
}

fn main() {
    quiet_on_closed_pipe();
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
    forum_core::ops::human_author(&std::env::current_dir().unwrap_or_default())
}

/// Run `ops::prepare` and print its warnings, plus one for each new tag that
/// is close to a tag already in use.
fn prepare(f: &Forum, p: &mut Post) {
    for w in ops::prepare(f, p) {
        eprintln!("forum: warning: {w}");
    }
    if p.tags.is_empty() {
        return;
    }
    let Ok(index) = Index::load(f.clone()) else { return };
    let in_use = tags_in_use(&index);
    for t in &p.tags {
        if in_use.iter().any(|(u, _)| u == t) {
            continue;
        }
        let near = ops::near_tags(t, in_use.iter().map(|(u, _)| u.as_str()));
        if !near.is_empty() {
            eprintln!("forum: warning: new tag {t:?}; close tags already in use: {}", near.join(", "));
        }
    }
}

/// Tags in use with their counts, reserved tags first, then by count.
fn tags_in_use(index: &Index) -> Vec<(String, usize)> {
    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for e in &index.entries {
        for t in &e.post.tags {
            *counts.entry(t).or_default() += 1;
        }
    }
    let mut v: Vec<(String, usize)> = counts.into_iter().map(|(t, n)| (t.to_string(), n)).collect();
    v.sort_by(|a, b| {
        let ra = RESERVED_TAGS.iter().position(|r| *r == a.0).unwrap_or(usize::MAX);
        let rb = RESERVED_TAGS.iter().position(|r| *r == b.0).unwrap_or(usize::MAX);
        ra.cmp(&rb).then(b.1.cmp(&a.1)).then(a.0.cmp(&b.0))
    });
    v
}

/// `true`/`false`, a number, a comma-separated list, or text.
fn parse_value(s: &str) -> Value {
    let s = s.trim();
    let is_num = s.chars().any(|c| c.is_ascii_digit())
        && s.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-'))
        && s.parse::<f64>().is_ok();
    match s {
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        _ if is_num => Value::Num(s.to_string()),
        _ if s.contains(',') => Value::List(s.split(',').map(parse_value).collect()),
        _ => Value::Str(s.to_string()),
    }
}

/// Add `--file`, `--link` and `--set` to an entry.
fn apply_extras(p: &mut Post, files: &[String], links: &[String], sets: &[String]) -> Result<()> {
    for f in files {
        let l = links::parse_ref(&f.replace('\\', "/")).map_err(|e| anyhow!("--file {f}: {e}"))?;
        if !l.is_file() {
            bail!("--file {f} is not a file path; use --link for entries and commits");
        }
        p.files.push(l);
    }
    for l in links {
        let link = links::parse_ref(l.trim_start_matches('#')).map_err(|e| anyhow!("--link {l}: {e}"))?;
        if link.is_file() {
            bail!("--link {l} is code; use --file");
        }
        p.links.push(link);
    }
    for kv in sets {
        let (k, v) = kv.split_once('=').ok_or_else(|| anyhow!("--set takes key=value, got {kv:?}"))?;
        let k = k.trim();
        if KNOWN_FIELDS.contains(&k) || LEGACY_FIELDS.contains(&k) {
            bail!("{k} is a field the tool uses; --set is for your own fields");
        }
        if !validate::valid_field_name(k) {
            bail!("{k:?} can't be a field name; use lowercase letters, digits, - or _");
        }
        let v = parse_value(v);
        match p.fields.iter_mut().find(|(n, _)| n == k) {
            Some(slot) => slot.1 = v,
            None => p.fields.push((k.to_string(), v)),
        }
    }
    Ok(())
}

fn with_excerpt(p: &mut Post, excerpt: Option<String>) {
    if let Some(x) = excerpt {
        p.source = Some(Source { session: p.author.session.clone(), excerpt: x });
    }
}

fn resolve_id(f: &Forum, id: &str) -> Result<String> {
    let id = id.trim_start_matches('#').to_lowercase();
    if f.exists(&id) {
        Ok(id)
    } else {
        bail!("no entry {id} in forum {}", f.name())
    }
}

fn run(cli: Cli) -> Result<()> {
    match cli.cmd {
        Cmd::Init { name, goal } => {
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
            f.config.goal = goal.unwrap_or_default();
            f.save_config()?;
            println!("created {} (forum {name})", f.dir().display());
        }
        Cmd::Search { query, depth, limit, all, json } => {
            let q = query.join(" ");
            let indexes = if all { workspace_indexes()? } else { vec![Index::load(forum(&cli.forum)?)?] };
            let refs: Vec<&Index> = indexes.iter().collect();
            let parsed = query::parse(&q)?;
            let r = search::search(&refs, &parsed, &Options { depth, limit, closest: 5, ..Options::default() });
            out::results(&refs, &r, json, all)?;
        }
        Cmd::Show { ids, json } => {
            if json && ids.len() > 1 {
                bail!("--json shows one entry at a time");
            }
            let f = forum(&cli.forum)?;
            let ids = ids.iter().map(|id| resolve_id(&f, id)).collect::<Result<Vec<_>>>()?;
            let index = Index::load(f)?;
            for (i, id) in ids.iter().enumerate() {
                if i > 0 {
                    println!("\n==========\n");
                }
                out::show(&index, id, json)?;
            }
        }
        Cmd::About { path, depth, json } => {
            let index = Index::load(forum(&cli.forum)?)?;
            let path = path.replace('\\', "/");
            let q = query::parse(&format!("file:{path}"))?;
            let r = search::search(&[&index], &q, &Options { depth, ..Options::default() });
            out::results(&[&index], &r, json, false)?;
        }
        Cmd::New { title, tags, to, body, file, link, set, supersedes, excerpt, status, task } => {
            let f = forum(&cli.forum)?;
            let body = read_body(body)?;
            let title = title.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
            if title.is_none() && body.trim().is_empty() {
                bail!("an entry needs a title or a body (--title, --body or stdin)");
            }
            let a = author(cli.as_human, Some(&f));
            let mut p = Post::new(f.new_id(), title, tags, a, body);
            p.to = to.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
            p.supersedes = supersedes.iter().map(|s| resolve_id(&f, s)).collect::<Result<_>>()?;
            if let Some(s) = status {
                let s = Status::parse(&s).ok_or_else(|| anyhow!("unknown status {s}"))?;
                check_status(&p, s)?;
                p.status = Some(s);
            }
            apply_extras(&mut p, &file, &link, &set)?;
            with_excerpt(&mut p, excerpt);
            let task = task.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
            let task = match task {
                Some(_) if p.is_task() => bail!("--task is for an entry that isn't a task; use --status done"),
                Some(t) => {
                    let mut t = Post::new(f.new_id(), Some(t), vec!["task".into()], p.author.clone(), String::new());
                    t.status = Some(Status::Done);
                    apply_extras(&mut t, &file, &[], &[])?;
                    prepare(&f, &mut t);
                    apply_extras(&mut p, &[], &[t.id.clone()], &[])?;
                    Some(t)
                }
                None => None,
            };
            // The task first, so the link to it is good when it is checked.
            if let Some(t) = &task {
                f.create(t)?;
            }
            prepare(&f, &mut p);
            f.create(&p)?;
            println!("{}", p.id);
            if let Some(t) = task {
                println!("{} task", t.id);
            }
        }
        Cmd::Comment { id, body, excerpt, file, link, tags, set } => {
            let f = forum(&cli.forum)?;
            let on = resolve_id(&f, &id)?;
            let body = read_body(body)?;
            if body.trim().is_empty() {
                bail!("a comment needs a body (--body or stdin)");
            }
            let mut p = Post::comment(f.new_id(), on, author(cli.as_human, Some(&f)), body);
            p.tags = tags;
            apply_extras(&mut p, &file, &link, &set)?;
            with_excerpt(&mut p, excerpt);
            prepare(&f, &mut p);
            f.create(&p)?;
            println!("{}", p.id);
        }
        Cmd::Status { id, status, body } => {
            let f = forum(&cli.forum)?;
            let mut p = f.read(&resolve_id(&f, &id)?)?;
            let s = Status::parse(&status).ok_or_else(|| anyhow!("unknown status {status}"))?;
            check_status(&p, s)?;
            p.status = Some(s);
            if let Some(body) = body.filter(|b| !b.trim().is_empty()) {
                let mut c = Post::comment(f.new_id(), p.id.clone(), author(cli.as_human, Some(&f)), body);
                prepare(&f, &mut c);
                f.create(&c)?;
            }
            f.save(&p)?;
            println!("{} {s}", p.id);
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
        Cmd::Waiting { who } => {
            let index = Index::load(forum(&cli.forum)?)?;
            let who = who.unwrap_or_else(|| "user".into());
            let mut hits: Vec<_> =
                index.entries.iter().filter(|e| !e.is_superseded() && out::waits_on(e, &who)).collect();
            hits.sort_by_key(|e| std::cmp::Reverse(e.post.created));
            for e in hits {
                println!("{}", out::line(&index, e, false));
            }
        }
        Cmd::Tags => {
            let index = Index::load(forum(&cli.forum)?)?;
            for (t, n) in tags_in_use(&index) {
                let reserved = if RESERVED_TAGS.contains(&t.as_str()) { "  (reserved)" } else { "" };
                println!("{t}  {n}{reserved}");
            }
        }
        Cmd::Migrate => migrate(&forum(&cli.forum)?)?,
        Cmd::Tracker => {
            let index = Index::load(forum(&cli.forum)?)?;
            print!("{}", forum_core::tracker::render(&index, 60));
        }
        Cmd::Check { fix } => check(&forum(&cli.forum)?, fix)?,
        Cmd::Digest => {
            let index = Index::load(forum(&cli.forum)?)?;
            print!("{}", hook::digest(&index, false, true));
            for page in (2..).map_while(|n| hook::titles(&index, n)) {
                print!("{page}");
            }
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

/// The status must be one the entry may have.
fn check_status(p: &Post, s: Status) -> Result<()> {
    if p.statuses().contains(&s) {
        return Ok(());
    }
    let allowed: Vec<_> = p.statuses().iter().map(|s| s.as_str()).collect();
    if p.is_task() {
        bail!("{s} is not a task status; use {}", allowed.join(", "));
    }
    bail!(
        "{s} is not a status of an entry that isn't a task (todo, doing, done and blocked need the task tag); use {}",
        allowed.join(", ")
    )
}

/// Rewrite every old-format entry (and `forum.yaml`) in the current format.
fn migrate(f: &Forum) -> Result<()> {
    let mut total = 0;
    let mut done = 0;
    let mut failed: Vec<(String, String)> = Vec::new();
    for stamp in f.list()? {
        total += 1;
        let path = f.post_path(&stamp.id);
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                failed.push((stamp.id, e.to_string()));
                continue;
            }
        };
        match frontmatter::parse_full(&text) {
            Ok((p, true)) => match f.save(&p) {
                Ok(()) => done += 1,
                Err(e) => failed.push((stamp.id, e.to_string())),
            },
            Ok((_, false)) => {}
            Err(e) => failed.push((stamp.id, e)),
        }
    }
    f.save_config()?;
    index::clear_cache(f);
    println!("migrated {done} of {total} entries");
    for (id, e) in failed {
        println!("{id}: {e}");
    }
    Ok(())
}

fn check(f: &Forum, fix: bool) -> Result<()> {
    let (posts, errors) = f.load_all()?;
    let mut problems = 0;
    for e in errors {
        println!("{e}");
        problems += 1;
    }
    for stamp in f.list()? {
        let legacy = std::fs::read_to_string(f.post_path(&stamp.id))
            .ok()
            .and_then(|t| frontmatter::parse_full(&t).ok())
            .is_some_and(|(_, legacy)| legacy);
        if legacy {
            println!("{}: old format; run forum migrate", stamp.id);
            problems += 1;
        }
    }
    if fix {
        for p in &posts {
            let mut q = p.clone();
            ops::prepare(f, &mut q);
            if &q != p {
                f.save(&q)?;
                println!("{}: pinned its code links", p.id);
            }
        }
    }
    let (posts, _) = f.load_all()?;
    for p in &posts {
        for msg in validate::post(p, &f.config) {
            // Old-format files are already reported once above.
            if msg.contains("forum migrate") {
                continue;
            }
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
            .filter_map(|a| {
                let l = e.link(a.link as usize)?;
                Some(format!(
                    "{} {}",
                    l.target,
                    if a.state == forum_core::stale::AnchorState::Gone { "is gone" } else { "changed" }
                ))
            })
            .collect();
        println!("{}: stale: {}", e.post.id, what.join("; "));
    }
    println!(
        "{} entries, {problems} problem{}, {} stale",
        posts.len(),
        if problems == 1 { "" } else { "s" },
        stale.len()
    );
    if problems > 0 {
        std::process::exit(2);
    }
    Ok(())
}
