//! Post bodies to HTML for the app. `[[ ]]` links become chips carrying data
//! attributes the UI acts on; raw HTML written in a post is shown as text,
//! never run, since agents write posts too.

use crate::links::{self, Target};
use crate::stale::AnchorState;
use pulldown_cmark::{html, CowStr, Event, Options, Parser};

/// What the renderer needs to know about a link target.
pub struct LinkInfo {
    /// Post links: the target's title and level (0 current, 1 stale,
    /// 2 superseded); None when the post doesn't exist.
    pub post: Option<(String, u8)>,
    /// File links: what became of the lines.
    pub anchor: Option<AnchorState>,
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Render `body`. `info(i, link)` describes the i-th link of the body.
pub fn html(body: &str, this_forum: &str, info: impl Fn(usize, &links::Link) -> LinkInfo) -> String {
    let (found, _) = links::scan(body);
    // Swap each link for a private-use placeholder, render, then swap the
    // chip HTML in, so link text never goes through the markdown parser.
    let mut src = String::with_capacity(body.len());
    let mut chips = Vec::with_capacity(found.len());
    let mut last = 0;
    for (i, l) in found.iter().enumerate() {
        src.push_str(&body[last..l.span.start]);
        src.push_str(&format!("\u{E000}{i}\u{E001}"));
        last = l.span.end;
        chips.push(chip(l, this_forum, &info(i, l)));
    }
    src.push_str(&body[last..]);

    let opts = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let events = Parser::new_ext(&src, opts).map(|e| match e {
        Event::Html(t) | Event::InlineHtml(t) => Event::Text(t),
        Event::Start(pulldown_cmark::Tag::Link { link_type, dest_url, title, id }) => {
            // Only plain web and mail links stay clickable.
            let ok = ["http://", "https://", "mailto:"].iter().any(|p| dest_url.starts_with(p));
            let dest = if ok { dest_url } else { CowStr::from("#") };
            Event::Start(pulldown_cmark::Tag::Link { link_type, dest_url: dest, title, id })
        }
        other => other,
    });
    let mut out = String::new();
    html::push_html(&mut out, events);

    let mut res = String::with_capacity(out.len() + chips.len() * 64);
    let mut rest = out.as_str();
    while let Some(a) = rest.find('\u{E000}') {
        res.push_str(&rest[..a]);
        let after = &rest[a + '\u{E000}'.len_utf8()..];
        match after.find('\u{E001}') {
            Some(b) => match after[..b].parse::<usize>().ok().and_then(|i| chips.get(i)) {
                Some(c) => {
                    res.push_str(c);
                    rest = &after[b + '\u{E001}'.len_utf8()..];
                }
                None => {
                    rest = after;
                }
            },
            None => {
                rest = after;
            }
        }
    }
    res.push_str(rest);
    res
}

fn chip(l: &links::Link, this_forum: &str, info: &LinkInfo) -> String {
    let forum = l.forum.as_deref().unwrap_or(this_forum);
    let prefix = l.forum.as_deref().filter(|f| *f != this_forum).map(|f| format!("{f}:")).unwrap_or_default();
    match &l.target {
        Target::Post(id) => {
            let (text, class) = match &info.post {
                Some((title, level)) => {
                    let state = match level {
                        2 => " superseded",
                        1 => " stale",
                        _ => "",
                    };
                    (l.label.clone().unwrap_or_else(|| title.clone()), format!("chip post{state}"))
                }
                None => (l.label.clone().unwrap_or_else(|| id.clone()), "chip post missing".to_string()),
            };
            format!(
                "<a class=\"{class}\" data-kind=\"post\" data-forum=\"{}\" data-id=\"{}\" title=\"{}{}\">{}</a>",
                esc(forum),
                esc(id),
                esc(&prefix),
                esc(id),
                esc(&text)
            )
        }
        Target::Commit(sha) => format!(
            "<a class=\"chip commit\" data-kind=\"commit\" data-forum=\"{}\" data-sha=\"{}\">{}</a>",
            esc(forum),
            esc(sha),
            esc(&l.label.clone().unwrap_or_else(|| format!("{prefix}@{}", &sha[..sha.len().min(8)])))
        ),
        Target::File { path, lines, sha } => {
            let state = match info.anchor {
                Some(AnchorState::Stale) => " stale",
                Some(AnchorState::Gone) => " gone",
                _ => "",
            };
            let range = match lines {
                Some((a, b)) if a == b => format!("#L{a}"),
                Some((a, b)) => format!("#L{a}-{b}"),
                None => String::new(),
            };
            let text = l.label.clone().unwrap_or_else(|| format!("{prefix}{path}{range}"));
            format!(
                "<a class=\"chip file{state}\" data-kind=\"file\" data-forum=\"{}\" data-path=\"{}\" data-lines=\"{}\" data-sha=\"{}\">{}</a>",
                esc(forum),
                esc(path),
                lines.map(|(a, b)| format!("{a}-{b}")).unwrap_or_default(),
                esc(sha.as_deref().unwrap_or("")),
                esc(&text)
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: usize, _: &links::Link) -> LinkInfo {
        LinkInfo { post: None, anchor: None }
    }

    #[test]
    fn chips_and_markdown() {
        let h = html("**Hi** [[7k3m9q]] and [[src/a.rs#L2-3@abc1234]]\n\n`[[2b3c4d]]`", "me", |_, l| match &l.target {
            Target::Post(_) => LinkInfo { post: Some(("The title".into(), 1)), anchor: None },
            _ => LinkInfo { post: None, anchor: Some(AnchorState::Stale) },
        });
        assert!(h.contains("<strong>Hi</strong>"));
        assert!(h.contains("class=\"chip post stale\""));
        assert!(h.contains(">The title</a>"));
        assert!(h.contains("class=\"chip file stale\""));
        assert!(h.contains("data-lines=\"2-3\""));
        assert!(h.contains("<code>[[2b3c4d]]</code>"), "{h}");
    }

    #[test]
    fn raw_html_is_text() {
        let h = html("<script>alert(1)</script> <img src=x onerror=y>", "me", none);
        assert!(!h.contains("<script"), "{h}");
        assert!(!h.contains("<img"), "{h}");
        let h = html("a [x](javascript:alert(1)) [y](https://ok.example)", "me", none);
        assert!(!h.contains("href=\"javascript"), "{h}");
        assert!(h.contains("href=\"https://ok.example\""), "{h}");
    }

    #[test]
    fn chip_text_is_escaped() {
        let h = html("[[7k3m9q|<b>x</b>]]", "me", none);
        assert!(h.contains("&lt;b&gt;x&lt;/b&gt;"), "{h}");
    }
}
