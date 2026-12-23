//! `forum install claude`: hooks in `.claude/settings.json`, the `forum`
//! skill, and a short section in `CLAUDE.md`. Safe to run again: it replaces
//! its own entries and leaves everything else alone.

use anyhow::{Context, Result};
use forum_core::Forum;
use serde_json::{json, Map, Value};

const SKILL: &str = include_str!("../../../claude/skill.md");
const SNIPPET: &str = include_str!("../../../claude/snippet.md");
const START: &str = "<!-- forum:start";
const END: &str = "<!-- forum:end -->";

/// The hook events this installs: (event, matcher, `forum hook` argument).
const HOOKS: &[(&str, Option<&str>, &str)] = &[
    ("SessionStart", None, "session-start"),
    ("SessionStart", None, "session-titles"),
    ("SessionStart", None, "session-titles-3"),
    ("SessionStart", None, "session-titles-4"),
    ("SessionStart", None, "session-titles-5"),
    ("SessionStart", None, "session-titles-6"),
    ("PreToolUse", Some("Bash|PowerShell"), "pre-tool-use"),
    ("PostToolUse", Some("Read|Edit|Write|Bash|PowerShell"), "post-tool-use"),
];

pub fn claude(f: &Forum) -> Result<()> {
    let claude_dir = f.root.join(".claude");
    std::fs::create_dir_all(&claude_dir)?;

    // Settings: merge our hooks in, replacing older forum hooks.
    let settings_path = claude_dir.join("settings.json");
    let mut settings: Value = match std::fs::read_to_string(&settings_path) {
        Ok(t) => serde_json::from_str(&t).with_context(|| format!("{} is not valid JSON", settings_path.display()))?,
        Err(_) => json!({}),
    };
    let root = settings.as_object_mut().context("settings.json must hold an object")?;
    let hooks = root.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks.as_object_mut().context("\"hooks\" must be an object")?;
    for (event, matcher, arg) in HOOKS {
        let list = hooks.entry(*event).or_insert_with(|| json!([]));
        let list = list.as_array_mut().context("hook events must be arrays")?;
        let ours = format!(" hook {arg}");
        // Drop handlers from an earlier install (bare `forum` or a path to
        // it), then empty groups.
        for group in list.iter_mut() {
            if let Some(hs) = group.get_mut("hooks").and_then(Value::as_array_mut) {
                hs.retain(|h| !h["command"].as_str().is_some_and(|c| c.contains("forum") && c.ends_with(&ours)));
            }
        }
        list.retain(|g| g["hooks"].as_array().is_none_or(|a| !a.is_empty()));
        let mut group = Map::new();
        if let Some(m) = matcher {
            group.insert("matcher".into(), json!(m));
        }
        // Bare `forum`, found on PATH: the settings are committed, so a path
        // to this machine's binary would break the hooks in every clone.
        group.insert(
            "hooks".into(),
            json!([{ "type": "command", "command": format!("forum{ours}"), "timeout": 10 }]),
        );
        list.push(Value::Object(group));
    }
    let perms = root.entry("permissions").or_insert_with(|| json!({}));
    if let Some(allow) = perms.as_object_mut().map(|p| p.entry("allow").or_insert_with(|| json!([]))) {
        if let Some(a) = allow.as_array_mut() {
            for rule in ["Bash(forum *)", "PowerShell(forum *)"] {
                if !a.iter().any(|x| x == rule) {
                    a.push(json!(rule));
                }
            }
        }
    }
    std::fs::write(&settings_path, serde_json::to_string_pretty(&settings)? + "\n")?;

    // Skill.
    let skill_dir = claude_dir.join("skills").join("forum");
    std::fs::create_dir_all(&skill_dir)?;
    std::fs::write(skill_dir.join("SKILL.md"), SKILL)?;

    // CLAUDE.md section.
    let md_path = f.root.join("CLAUDE.md");
    let md = std::fs::read_to_string(&md_path).unwrap_or_default();
    let md = match (md.find(START), md.find(END)) {
        (Some(a), Some(b)) if b > a => format!("{}{}{}", &md[..a], SNIPPET.trim_end(), &md[b + END.len()..]),
        _ if md.trim().is_empty() => SNIPPET.to_string(),
        _ => format!("{}\n\n{}", md.trim_end(), SNIPPET),
    };
    std::fs::write(&md_path, md)?;

    println!("installed for Claude Code in {}:", f.root.display());
    println!("  .claude/settings.json   hooks: SessionStart, PreToolUse(Bash|PowerShell), PostToolUse(Read|Edit|Write|Bash|PowerShell)");
    println!("  .claude/skills/forum    the forum skill");
    println!("  CLAUDE.md               forum section");
    println!("hooks and agents call `forum`, so keep it on PATH.");
    Ok(())
}
