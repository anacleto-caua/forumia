//! `forum.yaml`: the forum's name, goal, tag list and settings.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Prefix for links from other forums (`[[name:7k3m9q]]`).
    pub name: String,
    /// What the project is for, shown at the top of `forum tracker`.
    #[serde(default)]
    pub goal: String,
    /// The allowed tags. Posts may only use these.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Agent questions, findings, decisions and notes start as drafts.
    #[serde(default = "yes")]
    pub agent_drafts: bool,
    #[serde(default)]
    pub ranking: Ranking,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Ranking {
    pub stale: f32,
    pub superseded: f32,
    pub verified: f32,
    /// Age at which a post's weight halves.
    pub half_life_days: f32,
    /// Weight for an older post when a newer root shares its kind and a tag.
    pub newer_sibling: f32,
    /// Age never lowers a post's weight below this.
    pub age_floor: f32,
}

impl Default for Ranking {
    fn default() -> Self {
        Ranking {
            stale: 0.6,
            superseded: 0.2,
            verified: 1.2,
            half_life_days: 365.0,
            newer_sibling: 0.85,
            age_floor: 0.3,
        }
    }
}

fn yes() -> bool {
    true
}

impl Config {
    pub fn new(name: impl Into<String>) -> Self {
        Config {
            name: name.into(),
            goal: String::new(),
            tags: Vec::new(),
            agent_drafts: true,
            ranking: Ranking::default(),
        }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let c: Config = serde_norway::from_str(text).map_err(|e| e.to_string())?;
        if !valid_name(&c.name) {
            return Err(format!(
                "name {:?} must be lowercase letters, digits, - or _",
                c.name
            ));
        }
        for t in &c.tags {
            if !valid_tag(t) {
                return Err(format!("tag {t:?} must be lowercase letters, digits, - or _"));
            }
        }
        Ok(c)
    }

    pub fn write(&self) -> String {
        serde_norway::to_string(self).expect("config always serializes")
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }
}

pub fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

pub fn valid_tag(s: &str) -> bool {
    valid_name(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_round_trip() {
        let c = Config::parse("name: forumia\ntags: [core, ui]\n").unwrap();
        assert!(c.agent_drafts);
        assert_eq!(c.ranking, Ranking::default());
        assert_eq!(Config::parse(&c.write()).unwrap(), c);
    }

    #[test]
    fn rejects_bad_names_and_fields() {
        assert!(Config::parse("name: Forum Ia\n").is_err());
        assert!(Config::parse("name: f\ntags: [Big]\n").is_err());
        assert!(Config::parse("name: f\ncolour: red\n").is_err());
    }
}
