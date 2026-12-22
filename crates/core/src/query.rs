//! The search language shared by the CLI, the hooks and the app.
//!
//! Terms are ANDed. `-` negates a term. A comma means OR inside one filter
//! (`tag:sync,ui`). Free words are matched fuzzily; `"quoted text"` exactly.
//! See DESIGN.md §5 for the full list.

use crate::error::{Error, Result};
use crate::model::Status;
use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Utc};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    /// Free words, lowercased. Each must match (or, negated, must not).
    pub words: Vec<Term<String>>,
    /// Exact phrases, lowercased.
    pub phrases: Vec<Term<String>>,
    pub filters: Vec<Term<Filter>>,
    pub depth: Option<u8>,
    pub sort: Option<Sort>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Term<T> {
    pub negated: bool,
    pub value: T,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Relevance,
    New,
    Old,
    Active,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Filter {
    Tag(Vec<String>),
    Status(Vec<Status>),
    Author(Vec<String>),
    Model(Vec<String>),
    Created(Vec<DateRange>),
    Active(Vec<DateRange>),
    File(Vec<FileMatch>),
    Commit(Vec<String>),
    /// Entries that link to one of these entries.
    Links(Vec<String>),
    /// Entries that one of these entries links to.
    Linked(Vec<String>),
    Has(Vec<Has>),
    Is(Vec<Is>),
    /// Comments on one of these entries.
    On(Vec<String>),
    /// Entries addressed to one of these.
    To(Vec<String>),
    Forum(Vec<String>),
    /// A field of the repo's own: its name, and values (any matches).
    Field(String, Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Has {
    Links,
    File,
    Commit,
    Comments,
    Commits,
    /// A field of the repo's own.
    Field(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Is {
    Stale,
    Superseded,
    Gone,
    Waiting,
    Open,
    Root,
    Comment,
}

/// Half-open time range; `None` ends are unbounded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateRange {
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
}

impl DateRange {
    pub fn contains(&self, t: DateTime<Utc>) -> bool {
        self.from.is_none_or(|f| t >= f) && self.to.is_none_or(|e| t < e)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FileMatch {
    pub forum: Option<String>,
    /// Exact path, or a glob when it contains `*`, `?` or `[`.
    pub path: String,
    /// Only links whose range covers this line (whole-file links always do).
    pub line: Option<u32>,
}

impl FileMatch {
    pub fn is_glob(&self) -> bool {
        self.path.contains(['*', '?', '['])
    }
}

const KEYS: &[&str] = &[
    "tag", "status", "author", "model", "created", "active", "file", "commit", "links", "linked", "has", "is",
    "on", "to", "forum", "depth", "sort",
];

/// Split into terms, keeping quoted text together.
fn tokens(input: &str) -> Result<Vec<(bool, String, bool)>> {
    // (negated, text, quoted)
    let mut out = Vec::new();
    let mut chars = input.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }
        let mut negated = false;
        if c == '-' {
            chars.next();
            negated = true;
        }
        let mut text = String::new();
        let mut quoted = false;
        while let Some(&c) = chars.peek() {
            if c.is_whitespace() && !quoted {
                break;
            }
            chars.next();
            if c == '"' {
                if quoted {
                    quoted = false;
                    if text.is_empty() || !text.contains(':') {
                        out.push((negated, std::mem::take(&mut text), true));
                        break;
                    }
                } else {
                    quoted = true;
                }
                continue;
            }
            text.push(c);
        }
        if quoted {
            return Err(Error::Query("a quote is not closed".into()));
        }
        if !text.is_empty() {
            out.push((negated, text, false));
        }
    }
    Ok(out)
}

pub fn parse(input: &str) -> Result<Query> {
    parse_at(input, Utc::now())
}

/// Parse with a fixed "now", for relative dates in tests.
pub fn parse_at(input: &str, now: DateTime<Utc>) -> Result<Query> {
    let mut q = Query::default();
    for (negated, text, quoted) in tokens(input)? {
        if quoted {
            if !text.trim().is_empty() {
                q.phrases.push(Term { negated, value: text.to_lowercase() });
            }
            continue;
        }
        // `name:value` with a name that is not a filter is a field of the
        // repo's own (`priority:high`).
        let field = text
            .split_once(':')
            .filter(|(k, v)| !KEYS.contains(k) && crate::validate::valid_field_name(k) && !v.is_empty());
        if let Some((k, v)) = field {
            let has = |x: &str| crate::model::KNOWN_FIELDS.contains(&x) || crate::model::LEGACY_FIELDS.contains(&x);
            if has(k) {
                return Err(Error::Query(format!("{k}: is not a filter; see the forum skill for the list")));
            }
            let values = v.split(',').filter(|x| !x.is_empty()).map(str::to_lowercase).collect();
            q.filters.push(Term { negated, value: Filter::Field(k.to_string(), values) });
            continue;
        }
        let Some((key, value)) = text.split_once(':').filter(|(k, _)| KEYS.contains(k)) else {
            // Split words the way post text is split, so `quick-open` finds
            // "quick open" and `PairTimeout` finds the identifier.
            let before = q.words.len();
            crate::text::each_token(&text, |t| {
                if !q.words.iter().skip(before).any(|w| w.value == t) {
                    q.words.push(Term { negated, value: t.to_string() });
                }
            });
            continue;
        };
        if value.is_empty() {
            return Err(Error::Query(format!("{key}: needs a value")));
        }
        match key {
            "depth" => {
                let d: u8 = value.parse().ok().filter(|d| *d <= 2).ok_or_else(|| {
                    Error::Query("depth is 0 (current), 1 (adds stale) or 2 (everything)".into())
                })?;
                q.depth = Some(d);
                continue;
            }
            "sort" => {
                q.sort = Some(match value {
                    "relevance" => Sort::Relevance,
                    "new" => Sort::New,
                    "old" => Sort::Old,
                    "active" => Sort::Active,
                    _ => return Err(Error::Query("sort is relevance, new, old or active".into())),
                });
                continue;
            }
            _ => {}
        }
        let values: Vec<&str> = value.split(',').filter(|v| !v.is_empty()).collect();
        let filter = match key {
            "status" => Filter::Status(each(&values, |v| {
                Status::parse(v).ok_or_else(|| {
                    format!("unknown status {v:?}; statuses are todo, doing, done, blocked, open, resolved")
                })
            })?),
            "tag" => Filter::Tag(lower(&values)),
            "author" => Filter::Author(lower(&values)),
            "model" => Filter::Model(lower(&values)),
            "created" => Filter::Created(each(&values, |v| date_range(v, now))?),
            "active" => Filter::Active(each(&values, |v| date_range(v, now))?),
            "file" => Filter::File(each(&values, |v| Ok(file_match(v)))?),
            "commit" => Filter::Commit(each(&values, |v| {
                let v = v.trim_start_matches('@').to_lowercase();
                if v.len() >= 4 && v.bytes().all(|b| b.is_ascii_hexdigit()) {
                    Ok(v)
                } else {
                    Err(format!("{v:?} is not a commit id"))
                }
            })?),
            "links" => Filter::Links(ids(&values)?),
            "linked" => Filter::Linked(ids(&values)?),
            "on" => Filter::On(ids(&values)?),
            "to" => Filter::To(lower(&values)),
            "forum" => Filter::Forum(lower(&values)),
            "has" => Filter::Has(each(&values, |v| {
                Ok(match v {
                    "links" | "link" => Has::Links,
                    "file" | "files" => Has::File,
                    "commit" => Has::Commit,
                    "comments" | "comment" => Has::Comments,
                    "commits" => Has::Commits,
                    f if crate::validate::valid_field_name(f) => Has::Field(f.to_string()),
                    _ => return Err(format!("has:{v}? use links, file, commit, comments, commits or a field name")),
                })
            })?),
            "is" => Filter::Is(each(&values, |v| {
                Ok(match v {
                    "stale" => Is::Stale,
                    "superseded" => Is::Superseded,
                    "gone" => Is::Gone,
                    "waiting" => Is::Waiting,
                    "open" => Is::Open,
                    "root" => Is::Root,
                    "comment" => Is::Comment,
                    _ => {
                        return Err(format!(
                            "is:{v}? use stale, superseded, gone, waiting, open, root or comment"
                        ))
                    }
                })
            })?),
            _ => unreachable!("key list and match agree"),
        };
        q.filters.push(Term { negated, value: filter });
    }
    Ok(q)
}

fn each<T>(values: &[&str], f: impl Fn(&str) -> Result<T, String>) -> Result<Vec<T>> {
    values.iter().map(|v| f(v).map_err(Error::Query)).collect()
}

fn lower(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| v.to_lowercase()).collect()
}

fn ids(values: &[&str]) -> Result<Vec<String>> {
    each(values, |v| {
        let v = v.trim_start_matches('#').to_lowercase();
        // Allow a forum prefix (around:7k3m9q); match on the id.
        let id = v.rsplit(':').next().unwrap_or(&v).to_string();
        if crate::id::is_id(&id) {
            Ok(id)
        } else {
            Err(format!("{v:?} is not an entry id"))
        }
    })
}

fn file_match(v: &str) -> FileMatch {
    let (forum, rest) = match v.split_once(':') {
        Some((f, r)) if crate::config::valid_name(f) => (Some(f.to_string()), r),
        _ => (None, v),
    };
    let (path, line) = match rest.rsplit_once("#L") {
        Some((p, l)) => match l.parse() {
            Ok(n) => (p, Some(n)),
            Err(_) => (rest, None),
        },
        None => (rest, None),
    };
    FileMatch { forum, path: path.trim_start_matches("./").replace('\\', "/"), line }
}

/// The start and end of the period a date names: a year, month or day.
fn period(s: &str) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    let parts: Vec<&str> = s.split('-').collect();
    let num = |i: usize| parts.get(i).and_then(|p| p.parse::<u32>().ok());
    let day = |y: i32, m: u32, d: u32| NaiveDate::from_ymd_opt(y, m, d);
    let (start, end) = match parts.len() {
        1 if s.len() == 4 => {
            let y = num(0)? as i32;
            (day(y, 1, 1)?, day(y + 1, 1, 1)?)
        }
        2 => {
            let (y, m) = (num(0)? as i32, num(1)?);
            let start = day(y, m, 1)?;
            let end = if m == 12 { day(y + 1, 1, 1)? } else { day(y, m + 1, 1)? };
            (start, end)
        }
        3 => {
            let d = day(num(0)? as i32, num(1)?, num(2)?)?;
            (d, d.succ_opt()?)
        }
        _ => return None,
    };
    let at = |d: NaiveDate| Utc.from_utc_datetime(&d.and_hms_opt(0, 0, 0).expect("midnight"));
    Some((at(start), at(end)))
}

/// `30d`, `2w`, `3m`, `1y` as a duration.
fn relative(s: &str) -> Option<Duration> {
    let (n, unit) = s.split_at(s.len().checked_sub(1)?);
    let n: i64 = n.parse().ok()?;
    Some(match unit {
        "d" => Duration::days(n),
        "w" => Duration::weeks(n),
        "m" => Duration::days(30 * n),
        "y" => Duration::days(365 * n),
        _ => return None,
    })
}

fn date_range(v: &str, now: DateTime<Utc>) -> Result<DateRange, String> {
    let bad = || {
        format!("{v:?} is not a date; use 2026, 2026-11, 2026-11-05, a..b, >date, <date, or <30d / >2w")
    };
    let r = |from, to| Ok(DateRange { from, to });
    if let Some((a, b)) = v.split_once("..") {
        let from = if a.is_empty() { None } else { Some(period(a).ok_or_else(bad)?.0) };
        let to = if b.is_empty() { None } else { Some(period(b).ok_or_else(bad)?.1) };
        return r(from, to);
    }
    let (op, rest) = ["<=", ">=", "<", ">"]
        .into_iter()
        .find_map(|op| v.strip_prefix(op).map(|r| (op, r)))
        .unwrap_or(("", v));
    if let Some(d) = relative(rest) {
        // Relative: `<30d` (or plain `30d`) is "within the last 30 days";
        // `>30d` is "older than 30 days".
        let cut = now - d;
        return match op {
            ">" | ">=" => r(None, Some(cut)),
            _ => r(Some(cut), None),
        };
    }
    let (start, end) = period(rest).ok_or_else(bad)?;
    match op {
        "" => r(Some(start), Some(end)),
        ">" => r(Some(end), None),
        ">=" => r(Some(start), None),
        "<" => r(None, Some(start)),
        "<=" => r(None, Some(end)),
        _ => unreachable!(),
    }
}

/// True when a filter is one that asks for hidden posts, raising the depth.
pub fn wanted_depth(q: &Query) -> u8 {
    let mut d = q.depth.unwrap_or(0);
    for f in q.filters.iter().filter(|f| !f.negated) {
        if let Filter::Is(v) = &f.value {
            for i in v {
                d = d.max(match i {
                    Is::Stale | Is::Gone => 1,
                    Is::Superseded => 2,
                    _ => 0,
                });
            }
        }
    }
    d
}

/// The year of a date, for tests and display.
pub fn year(t: DateTime<Utc>) -> i32 {
    t.year()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 22, 12, 0, 0).unwrap()
    }
    fn d(y: i32, m: u32, day: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, day, 0, 0, 0).unwrap()
    }

    #[test]
    fn words_phrases_and_filters() {
        let q = parse_at(r#"Pairing -timeout "exact Phrase" tag:task,question -tag:ui depth:1 sort:new"#, now()).unwrap();
        assert_eq!(q.words.len(), 2);
        assert_eq!(q.words[0].value, "pairing");
        assert!(q.words[1].negated);
        assert_eq!(q.phrases[0].value, "exact phrase");
        assert_eq!(q.filters[0].value, Filter::Tag(vec!["task".into(), "question".into()]));
        assert!(q.filters[1].negated);
        assert_eq!(q.depth, Some(1));
        assert_eq!(q.sort, Some(Sort::New));
    }

    #[test]
    fn other_keys_are_fields() {
        let q = parse_at("priority:High,low quick-open Foo:bar to:user on:7k3m9q", now()).unwrap();
        assert_eq!(q.filters[0].value, Filter::Field("priority".into(), vec!["high".into(), "low".into()]));
        let words: Vec<&str> = q.words.iter().map(|w| w.value.as_str()).collect();
        assert_eq!(words, vec!["quick", "open", "foo", "bar"]);
        assert_eq!(q.filters[1].value, Filter::To(vec!["user".into()]));
        assert_eq!(q.filters[2].value, Filter::On(vec!["7k3m9q".into()]));
        assert!(parse_at("kind:task", now()).is_err());
    }

    #[test]
    fn dates() {
        let one = |s: &str| match &parse_at(&format!("created:{s}"), now()).unwrap().filters[0].value {
            Filter::Created(r) => r[0],
            _ => unreachable!(),
        };
        assert_eq!(one("2026-11"), DateRange { from: Some(d(2026, 11, 1)), to: Some(d(2026, 12, 1)) });
        assert_eq!(one("2026-12"), DateRange { from: Some(d(2026, 12, 1)), to: Some(d(2027, 1, 1)) });
        assert_eq!(one("2026"), DateRange { from: Some(d(2026, 1, 1)), to: Some(d(2027, 1, 1)) });
        assert_eq!(one("2026-11-01..2026-12-15"), DateRange { from: Some(d(2026, 11, 1)), to: Some(d(2026, 12, 16)) });
        assert_eq!(one(">2026-12-01"), DateRange { from: Some(d(2026, 12, 2)), to: None });
        assert_eq!(one("<2026-12-01"), DateRange { from: None, to: Some(d(2026, 12, 1)) });
        assert_eq!(one("<30d"), DateRange { from: Some(now() - Duration::days(30)), to: None });
        assert_eq!(one(">2w"), DateRange { from: None, to: Some(now() - Duration::weeks(2)) });
        assert!(parse_at("created:yesterday", now()).is_err());
    }

    #[test]
    fn files_and_ids() {
        let q = parse_at(r"file:src/pair.rs#L50 file:around:src/** links:#7k3m9q", now()).unwrap();
        assert_eq!(
            q.filters[0].value,
            Filter::File(vec![FileMatch { forum: None, path: "src/pair.rs".into(), line: Some(50) }])
        );
        match &q.filters[1].value {
            Filter::File(f) => {
                assert_eq!(f[0].forum.as_deref(), Some("around"));
                assert!(f[0].is_glob());
            }
            _ => unreachable!(),
        }
        assert_eq!(q.filters[2].value, Filter::Links(vec!["7k3m9q".into()]));
        assert!(parse_at("links:hello", now()).is_err());
    }

    #[test]
    fn errors_are_helpful() {
        let e = parse_at("status:bug", now()).unwrap_err().to_string();
        assert!(e.contains("statuses are"), "{e}");
        assert!(parse_at("is:draft", now()).is_err());
        assert!(parse_at("is:old", now()).is_err());
        assert!(parse_at("\"open", now()).is_err());
        assert!(parse_at("depth:5", now()).is_err());
    }

    #[test]
    fn depth_from_is_filters() {
        assert_eq!(wanted_depth(&parse_at("is:stale", now()).unwrap()), 1);
        assert_eq!(wanted_depth(&parse_at("is:superseded", now()).unwrap()), 2);
        assert_eq!(wanted_depth(&parse_at("-is:superseded", now()).unwrap()), 0);
    }
}
