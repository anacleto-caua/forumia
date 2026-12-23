//! Running a query over one or more forum indexes: filters, text matching,
//! depth, and ranking. See DESIGN.md §4 and §5.

use crate::index::{Entry, Index};
use crate::links::Target;
use crate::model::AuthorKind;
use crate::query::{wanted_depth, FileMatch, Filter, Has, Is, Query, Sort, Term};
use crate::text;
use chrono::{DateTime, Utc};
use globset::{Glob, GlobMatcher};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// Which index in the slice passed to `search`.
    pub forum: usize,
    pub entry: usize,
    pub score: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Results {
    pub hits: Vec<Hit>,
    /// Matches hidden because they are stale (shown at depth 1).
    pub hidden_stale: usize,
    /// Matches hidden because they are superseded (shown at depth 2).
    pub hidden_superseded: usize,
    /// The depth the search ran at.
    pub depth: u8,
    /// No entry has every word; these match best.
    pub closest: bool,
}

pub struct Options {
    /// Overrides the query's own depth when set (the `--depth` flag).
    pub depth: Option<u8>,
    pub limit: usize,
    /// When no entry has every word, how many of the best to give instead.
    pub closest: usize,
    pub now: DateTime<Utc>,
}

impl Default for Options {
    fn default() -> Self {
        Options { depth: None, limit: 50, closest: 0, now: Utc::now() }
    }
}

/// Weights per field: title, tags, body, excerpt, id.
const FIELD_WEIGHT: [f32; 5] = [3.0, 2.0, 1.0, 0.5, 3.0];

pub fn search(indexes: &[&Index], q: &Query, opts: &Options) -> Results {
    let depth = opts.depth.unwrap_or(0).max(wanted_depth(q));
    let globs = compile_globs(q);
    let mut out = Results { depth, ..Results::default() };
    let positive_words: Vec<&str> = q.words.iter().filter(|w| !w.negated).map(|w| w.value.as_str()).collect();
    // Any word will do: only after a search for all of them found nothing.
    let mut any: Vec<Hit> = Vec::new();
    let has_text = !positive_words.is_empty() || q.phrases.iter().any(|p| !p.negated);

    for (fi, index) in indexes.iter().enumerate() {
        // Text scores per entry, from the inverted index.
        let word_scores: Vec<Vec<f32>> = positive_words.iter().map(|w| word_scores(index, w)).collect();
        let negative: Vec<Vec<bool>> = q
            .words
            .iter()
            .filter(|w| w.negated)
            .map(|w| word_present(index, &w.value))
            .collect();
        let linked_targets = linked_targets(index, q);
        // How telling each word is: one that nearly every entry has says little.
        let rarity: Vec<f32> = word_scores
            .iter()
            .map(|ws| (index.entries.len() as f32 / ws.iter().filter(|s| **s > 0.0).count().max(1) as f32).ln())
            .collect();

        for (ei, e) in index.entries.iter().enumerate() {
            if !q.filters.iter().all(|f| filter_ok(index, e, f, &globs, &linked_targets)) {
                continue;
            }
            if negative.iter().any(|n| n[ei]) {
                continue;
            }
            let mut text_score = 0.0;
            let mut ok = true;
            for ws in &word_scores {
                if ws[ei] <= 0.0 {
                    ok = false;
                    break;
                }
                text_score += ws[ei];
            }
            if !phrases_ok(e, &q.phrases) {
                continue;
            }
            if !ok {
                let score: f32 = word_scores.iter().zip(&rarity).map(|(ws, r)| ws[ei] * r).sum();
                if opts.closest > 0 && score > 0.0 && e.depth() <= depth {
                    any.push(Hit { forum: fi, entry: ei, score: score * weight(index, e, opts.now) });
                }
                continue;
            }
            let needs = e.depth();
            if needs > depth {
                if needs == 2 {
                    out.hidden_superseded += 1;
                } else {
                    out.hidden_stale += 1;
                }
                continue;
            }
            let base = if has_text { text_score.max(0.1) } else { 1.0 };
            out.hits.push(Hit { forum: fi, entry: ei, score: base * weight(index, e, opts.now) });
        }
    }

    let hidden = out.hidden_stale + out.hidden_superseded;
    if out.hits.is_empty() && hidden == 0 && !any.is_empty() {
        any.sort_by(|a, b| b.score.total_cmp(&a.score));
        any.truncate(opts.closest);
        out.hits = any;
        out.closest = true;
        return out;
    }

    let sort = q.sort.unwrap_or(if has_text { Sort::Relevance } else { Sort::New });
    let entry = |h: &Hit| &indexes[h.forum].entries[h.entry];
    match sort {
        Sort::Relevance => out.hits.sort_by(|a, b| {
            b.score.total_cmp(&a.score).then_with(|| entry(b).post.created.cmp(&entry(a).post.created))
        }),
        Sort::New => out.hits.sort_by(|a, b| entry(b).post.created.cmp(&entry(a).post.created)),
        Sort::Old => out.hits.sort_by(|a, b| entry(a).post.created.cmp(&entry(b).post.created)),
        Sort::Active => out.hits.sort_by(|a, b| entry(b).last_active.cmp(&entry(a).last_active)),
    }
    out.hits.truncate(opts.limit);
    out
}

/// The ranking weight of an entry apart from text: state, age, whether a
/// human wrote it, and whether a newer sibling exists. DESIGN.md §4.
pub fn weight(index: &Index, e: &Entry, now: DateTime<Utc>) -> f32 {
    let r = &index.forum.config.ranking;
    let mut w = match e.depth() {
        2 => r.superseded,
        1 => r.stale,
        _ => 1.0,
    };
    let days = (now - e.post.created).num_seconds().max(0) as f32 / 86_400.0;
    if r.half_life_days > 0.0 {
        w *= 0.5f32.powf(days / r.half_life_days).max(r.age_floor);
    }
    if !e.post.author.is_agent() {
        w *= r.human;
    }
    if e.newer_sibling {
        w *= r.newer_sibling;
    }
    w
}

fn word_scores(index: &Index, word: &str) -> Vec<f32> {
    let n = index.entries.len();
    let mut best = vec![[0f32; 5]; n];
    let v = index.vocab();
    for (tok, postings) in v.tokens.iter().zip(&v.postings) {
        let m = text::word_match(word, tok);
        if m <= 0.0 {
            continue;
        }
        for &(entry, field, count) in postings {
            // Repeated body words help a little, with diminishing returns.
            let tf = if field == 2 { 1.0 + (count as f32).ln() * 0.25 } else { 1.0 };
            let s = m * tf;
            let slot = &mut best[entry as usize][field as usize];
            if s > *slot {
                *slot = s;
            }
        }
    }
    best.iter()
        .map(|f| f.iter().zip(FIELD_WEIGHT).map(|(s, w)| s * w).fold(0.0, f32::max))
        .collect()
}

/// For a negated word: entries that contain it exactly or as a prefix.
fn word_present(index: &Index, word: &str) -> Vec<bool> {
    let mut out = vec![false; index.entries.len()];
    let v = index.vocab();
    for (tok, postings) in v.tokens.iter().zip(&v.postings) {
        if tok.starts_with(word) {
            for &(entry, _, _) in postings {
                out[entry as usize] = true;
            }
        }
    }
    out
}

fn phrases_ok(e: &Entry, phrases: &[Term<String>]) -> bool {
    if phrases.is_empty() {
        return true;
    }
    let mut hay = e.post.title.clone().unwrap_or_default();
    hay.push('\n');
    hay.push_str(&e.post.body);
    if let Some(s) = &e.post.source {
        hay.push('\n');
        hay.push_str(&s.excerpt);
    }
    let hay = hay.to_lowercase();
    phrases.iter().all(|p| hay.contains(&p.value) != p.negated)
}

/// Compiled `file:` globs, keyed by their pattern.
type Globs = Vec<(String, GlobMatcher)>;

fn compile_globs(q: &Query) -> Globs {
    let mut out = Vec::new();
    for f in &q.filters {
        if let Filter::File(ms) = &f.value {
            for m in ms.iter().filter(|m| m.is_glob()) {
                if let Ok(g) = Glob::new(&m.path) {
                    out.push((m.path.clone(), g.compile_matcher()));
                }
            }
        }
    }
    out
}

/// For `linked:<id>`: the post ids each named post links to.
fn linked_targets(index: &Index, q: &Query) -> Vec<String> {
    let mut out = Vec::new();
    for f in &q.filters {
        if let Filter::Linked(ids) = &f.value {
            for id in ids {
                if let Some(e) = index.get(id) {
                    for l in e.links() {
                        if let Target::Post(t) = &l.target {
                            if l.is_local(index.name()) {
                                out.push(t.clone());
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

fn filter_ok(index: &Index, e: &Entry, f: &Term<Filter>, globs: &Globs, linked: &[String]) -> bool {
    filter_matches(index, e, &f.value, globs, linked) != f.negated
}

fn filter_matches(index: &Index, e: &Entry, f: &Filter, globs: &Globs, linked: &[String]) -> bool {
    let p = &e.post;
    match f {
        Filter::Tag(ts) => p.tags.iter().any(|t| ts.contains(t)),
        Filter::Status(ss) => {
            // A task without a status is a task to do.
            let s = p.status.or(p.is_task().then_some(crate::model::Status::Todo));
            s.is_some_and(|s| ss.contains(&s))
        }
        Filter::Author(names) => names.iter().any(|n| match n.as_str() {
            "agent" => p.author.kind == AuthorKind::Agent,
            "human" => p.author.kind == AuthorKind::Human,
            n => [&p.author.name, &p.author.email, &p.author.model, &p.author.tool, &p.author.role]
                .into_iter()
                .flatten()
                .any(|v| v.to_lowercase().contains(n)),
        }),
        Filter::Model(ms) => p.author.model.as_ref().is_some_and(|m| {
            let m = m.to_lowercase();
            ms.iter().any(|x| m.contains(x.as_str()))
        }),
        Filter::Created(rs) => rs.iter().any(|r| r.contains(p.created)),
        Filter::Active(rs) => rs.iter().any(|r| r.contains(e.last_active)),
        Filter::File(ms) => ms.iter().any(|m| file_matches(index, e, m, globs)),
        Filter::Commit(shas) => {
            let link_hit = e.links().any(|l| match &l.target {
                Target::Commit(c) => shas.iter().any(|s| c.starts_with(s.as_str()) || s.starts_with(c.as_str())),
                _ => false,
            });
            link_hit
                || index
                    .commits_of(&p.id)
                    .iter()
                    .any(|c| shas.iter().any(|s| c.sha.starts_with(s.as_str())))
        }
        Filter::Links(ids) => {
            p.supersedes.iter().any(|s| ids.contains(s))
                || p.on.as_ref().is_some_and(|o| ids.contains(o))
                || e.links().any(|l| matches!(&l.target, Target::Post(t) if ids.contains(t)))
        }
        Filter::Linked(_) => linked.contains(&p.id),
        Filter::Has(hs) => hs.iter().any(|h| match h {
            Has::Links => e.links().next().is_some(),
            Has::File => !e.post.files.is_empty(),
            Has::Commit => e.links().any(|l| l.is_commit()),
            Has::Comments => !e.comments.is_empty(),
            Has::Commits => !index.commits_of(&p.id).is_empty(),
            Has::Field(n) => p.field(n).is_some(),
        }),
        Filter::Is(is) => is.iter().any(|i| match i {
            Is::Stale => e.is_stale(),
            Is::Superseded => e.is_superseded(),
            Is::Gone => e.is_gone(),
            Is::Waiting => e.waiting,
            Is::Open => p.is_open(),
            Is::Root => p.is_root(),
            Is::Comment => p.is_comment(),
        }),
        Filter::On(ids) => p.on.as_ref().is_some_and(|o| ids.contains(o)),
        Filter::To(names) => p.to.as_ref().is_some_and(|t| names.contains(&t.to_lowercase())),
        Filter::Forum(names) => names.iter().any(|n| n == index.name()),
        Filter::Field(name, values) => p.field(name).is_some_and(|v| {
            let have: Vec<String> = v.texts().iter().map(|t| t.to_lowercase()).collect();
            values.iter().any(|x| have.contains(x))
        }),
    }
}

fn file_matches(index: &Index, e: &Entry, m: &FileMatch, globs: &Globs) -> bool {
    let glob = globs.iter().find(|(p, _)| *p == m.path).map(|(_, g)| g);
    let dir = m.path.trim_end_matches('/');
    let path_ok = |path: &str| match &glob {
        Some(g) => g.is_match(path),
        None => path == m.path || path.strip_prefix(dir).is_some_and(|rest| rest.starts_with('/')),
    };
    let this = index.name();
    e.links().enumerate().any(|(i, l)| {
        let Target::File { path, lines, .. } = &l.target else { return false };
        let forum_ok = match &m.forum {
            None => l.is_local(this),
            Some(f) => l.forum.as_deref().unwrap_or(this) == f,
        };
        if !forum_ok {
            return false;
        }
        let moved = e.anchor(i).and_then(|a| a.moved_to.as_deref());
        let path_hit = path_ok(path) || moved.is_some_and(path_ok);
        let line_hit = match (m.line, lines) {
            (None, _) | (_, None) => true,
            (Some(n), Some((a, b))) => *a <= n && n <= *b,
        };
        path_hit && line_hit
    })
}

/// Fuzzy quick-open over entry headlines and ids (Ctrl+K in the app).
pub fn quick_open(indexes: &[&Index], pattern: &str, limit: usize) -> Vec<Hit> {
    use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
    use nucleo_matcher::{Config, Matcher, Utf32Str};
    let mut matcher = Matcher::new(Config::DEFAULT);
    let pat = Pattern::parse(pattern, CaseMatching::Ignore, Normalization::Smart);
    let mut buf = Vec::new();
    let mut hits = Vec::new();
    for (fi, index) in indexes.iter().enumerate() {
        for (ei, e) in index.entries.iter().enumerate() {
            if !e.post.is_root() {
                continue;
            }
            let hay = format!("{} {}", e.post.id, e.post.headline());
            if let Some(s) = pat.score(Utf32Str::new(&hay, &mut buf), &mut matcher) {
                let w = match e.depth() {
                    0 => 1.0,
                    1 => 0.8,
                    _ => 0.5,
                };
                hits.push(Hit { forum: fi, entry: ei, score: s as f32 * w });
            }
        }
    }
    hits.sort_by(|a, b| b.score.total_cmp(&a.score));
    hits.truncate(limit);
    hits
}
