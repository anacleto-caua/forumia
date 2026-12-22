//! `forum import tracker`: turn a `TRACKER.md` (the project-manager format:
//! Goal, Tasks, Decisions, Open and Log sections) into posts.
//!
//! - Goal becomes `goal` in forum.yaml.
//! - Each Tasks row becomes a `task`, with its old ID noted in the body.
//! - Each Decisions row becomes a `decision` dated as in the table.
//! - Each Open bullet becomes an open `question`.
//! - The Log is kept whole in one `note`, since its lines are history, not posts.

use crate::error::{Error, Result};
use crate::model::{Author, Kind, Post, Status};
use crate::store::Forum;
use chrono::{DateTime, NaiveDate, TimeZone, Utc};

#[derive(Debug, Default)]
pub struct Imported {
    pub goal: Option<String>,
    /// (old id, new post id)
    pub tasks: Vec<(String, String)>,
    pub decisions: usize,
    pub open: usize,
    pub log_note: Option<String>,
}

fn sections(text: &str) -> Vec<(String, Vec<&str>)> {
    let mut out: Vec<(String, Vec<&str>)> = Vec::new();
    for line in text.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            out.push((h.trim().to_lowercase(), Vec::new()));
        } else if let Some((_, body)) = out.last_mut() {
            body.push(line);
        }
    }
    out
}

fn table_rows<'a>(lines: &[&'a str]) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for l in lines.iter().map(|l| l.trim()).filter(|l| l.starts_with('|')) {
        // Split on pipes not escaped with a backslash.
        let mut cells = Vec::new();
        let mut cur = String::new();
        let mut chars = l.trim_matches('|').chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\\' && chars.peek() == Some(&'|') {
                cur.push('|');
                chars.next();
            } else if c == '|' {
                cells.push(cur.trim().to_string());
                cur.clear();
            } else {
                cur.push(c);
            }
        }
        cells.push(cur.trim().to_string());
        if cells.iter().all(|c| c.chars().all(|ch| ch == '-' || ch == ':' || ch == ' ')) {
            continue; // separator row
        }
        rows.push(cells);
    }
    if !rows.is_empty() {
        rows.remove(0); // header
    }
    rows
}

fn date(s: &str) -> Option<DateTime<Utc>> {
    let d = NaiveDate::parse_from_str(s.trim().get(..10)?, "%Y-%m-%d").ok()?;
    Some(Utc.from_utc_datetime(&d.and_hms_opt(12, 0, 0)?))
}

/// The date of the first log line that mentions `id` as a word.
fn first_mention(log: &[&str], id: &str) -> Option<DateTime<Utc>> {
    log.iter().find_map(|l| {
        let l = l.trim().strip_prefix("- ")?;
        let (d, rest) = l.split_once(':')?;
        let hit = rest
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w == id);
        if hit {
            date(d)
        } else {
            None
        }
    })
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Title from a long text: the first sentence, or the first 120 characters.
fn title_of(s: &str) -> String {
    let s = one_line(s);
    let cut = s.find(". ").map(|i| i + 1).unwrap_or(s.len());
    let t = &s[..cut];
    if t.chars().count() <= 120 {
        t.trim_end_matches('.').to_string()
    } else {
        let mut t: String = t.chars().take(117).collect();
        t.push_str("...");
        t
    }
}

pub fn tracker(forum: &mut Forum, text: &str, author: &Author) -> Result<Imported> {
    let secs = sections(text);
    let get = |name: &str| secs.iter().find(|(h, _)| h == name).map(|(_, b)| b.clone()).unwrap_or_default();
    let log = get("log");
    let mut result = Imported::default();
    let now = crate::model::now();

    let goal = one_line(&get("goal").join("\n"));
    if !goal.is_empty() && !goal.starts_with("_Not written") {
        forum.config.goal = goal.clone();
        forum.save_config()?;
        result.goal = Some(goal);
    }

    for row in table_rows(&get("tasks")) {
        let [old_id, task, status, by, ..] = row.as_slice() else { continue };
        if task.is_empty() {
            continue;
        }
        let status = match status.to_lowercase().as_str() {
            "done" => Status::Done,
            "doing" => Status::Doing,
            "blocked" => Status::Blocked,
            _ => Status::Todo,
        };
        let mut body = format!("Imported from TRACKER.md, where it was {old_id}.");
        if !by.is_empty() {
            body.push_str(&format!(" Done by: {by}."));
        }
        if title_of(task) != one_line(task) {
            body.push_str(&format!("\n\n{}", one_line(task)));
        }
        let mut p = Post::new_root(forum.new_id(), Kind::Task, title_of(task), Vec::new(), author.clone(), body);
        p.status = Some(status);
        p.created = first_mention(&log, old_id).unwrap_or(now);
        forum.create(&p)?;
        result.tasks.push((old_id.clone(), p.id));
    }

    for row in table_rows(&get("decisions")) {
        let [when, decision, why, ..] = row.as_slice() else { continue };
        if decision.is_empty() {
            continue;
        }
        let mut body = format!("Why: {}", one_line(why));
        if title_of(decision) != one_line(decision) {
            body = format!("{}\n\n{body}", one_line(decision));
        }
        let mut p = Post::new_root(forum.new_id(), Kind::Decision, title_of(decision), Vec::new(), author.clone(), body);
        p.created = date(when).unwrap_or(now);
        forum.create(&p)?;
        result.decisions += 1;
    }

    let mut bullets: Vec<String> = Vec::new();
    for l in get("open") {
        if let Some(b) = l.trim_start().strip_prefix("- ") {
            bullets.push(b.to_string());
        } else if l.starts_with("  ") && !l.trim().is_empty() {
            if let Some(last) = bullets.last_mut() {
                last.push(' ');
                last.push_str(l.trim());
            }
        }
    }
    for b in bullets {
        let body = if title_of(&b) != one_line(&b) { one_line(&b) } else { String::new() };
        let p = Post::new_root(forum.new_id(), Kind::Question, title_of(&b), Vec::new(), author.clone(), body);
        forum.create(&p)?;
        result.open += 1;
    }

    let log_lines: Vec<&str> = log.iter().copied().filter(|l| !l.trim().is_empty()).collect();
    if !log_lines.is_empty() {
        let body = format!("The log from TRACKER.md before the switch to the forum:\n\n{}", log_lines.join("\n"));
        let p = Post::new_root(forum.new_id(), Kind::Note, "Log imported from TRACKER.md".into(), Vec::new(), author.clone(), body);
        forum.create(&p)?;
        result.log_note = Some(p.id);
    }
    if result.tasks.is_empty() && result.decisions == 0 && result.open == 0 && result.goal.is_none() {
        return Err(Error::Invalid("found no Goal, Tasks, Decisions or Open sections to import".into()));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = "# x: tracker

## Goal

Make a thing
that works.

## Tasks

| ID | Task | Status | Done by |
| --- | --- | --- | --- |
| T0 | Setup | done | manager |
| T1 | Build the parser. It reads posts \\| fast | doing | builder |

## Decisions

| Date | Decision | Why |
| --- | --- | --- |
| 2026-12-12 | Use Rust | Speed |

## Open

- Something unclear
  that wraps.

## Log

- 2026-11-17: T0 project set up.
- 2026-12-01: T1 started.
";

    #[test]
    fn imports_sections() {
        let dir = std::env::temp_dir().join(format!("forumia-import-{}", crate::id::generate()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut f = Forum::init(&dir, "x").unwrap();
        let r = tracker(&mut f, T, &Author::human("Ana", None)).unwrap();
        assert_eq!(r.goal.as_deref(), Some("Make a thing that works."));
        assert_eq!(r.tasks.len(), 2);
        assert_eq!((r.decisions, r.open), (1, 1));
        let t1 = f.read(&r.tasks[1].1).unwrap();
        assert_eq!(t1.title.as_deref(), Some("Build the parser"));
        assert_eq!(t1.status, Some(Status::Doing));
        assert!(t1.body.contains("It reads posts | fast"));
        assert_eq!(t1.created.format("%Y-%m-%d").to_string(), "2026-12-01");
        let (posts, errs) = f.load_all().unwrap();
        assert!(errs.is_empty());
        assert_eq!(posts.len(), 5);
        std::fs::remove_dir_all(&dir).ok();
    }
}
