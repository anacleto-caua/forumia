//! `forum.yaml`: the forum's name, goal and ranking settings.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Prefix for links from other forums (`name:7k3m9q`).
    pub name: String,
    /// What the project is for, shown at the top of `forum tracker`.
    #[serde(default)]
    pub goal: String,
    #[serde(default)]
    pub ranking: Ranking,
    /// From the old format, where tags were a fixed list and agent posts
    /// started as drafts. Read and dropped: tags are free now.
    #[serde(default, rename = "tags", skip_serializing)]
    _tags: Vec<String>,
    #[serde(default, rename = "agent_drafts", skip_serializing)]
    _agent_drafts: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Ranking {
    pub stale: f32,
    pub superseded: f32,
    /// Weight for entries a human wrote (`verified` in the old format).
    #[serde(alias = "verified")]
    pub human: f32,
    /// Age at which an entry's weight halves.
    pub half_life_days: f32,
    /// Weight for an older entry when a newer one shares its first tag.
    pub newer_sibling: f32,
    /// Age never lowers an entry's weight below this.
    pub age_floor: f32,
}

impl Default for Ranking {
    fn default() -> Self {
        Ranking {
            stale: 0.6,
            superseded: 0.2,
            human: 1.2,
            half_life_days: 365.0,
            newer_sibling: 0.85,
            age_floor: 0.3,
        }
    }
}

impl Config {
    pub fn new(name: impl Into<String>) -> Self {
        Config {
            name: name.into(),
            goal: String::new(),
            ranking: Ranking::default(),
            _tags: Vec::new(),
            _agent_drafts: None,
        }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        let mut c: Config = serde_norway::from_str(text).map_err(|e| e.to_string())?;
        if !valid_name(&c.name) {
            return Err(format!(
                "name {:?} must be lowercase letters, digits, - or _",
                c.name
            ));
        }
        c._tags.clear();
        c._agent_drafts = None;
        Ok(c)
    }

    pub fn write(&self) -> String {
        serde_norway::to_string(self).expect("config always serializes")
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
        let c = Config::parse("name: forumia\n").unwrap();
        assert_eq!(c.ranking, Ranking::default());
        assert_eq!(Config::parse(&c.write()).unwrap(), c);
    }

    #[test]
    fn reads_and_drops_the_old_fields() {
        let c = Config::parse("name: f\ntags: [core]\nagent_drafts: true\nranking:\n  verified: 1.5\n").unwrap();
        assert_eq!(c.ranking.human, 1.5);
        assert!(!c.write().contains("tags") && !c.write().contains("drafts"));
    }

    #[test]
    fn rejects_bad_names_and_fields() {
        assert!(Config::parse("name: Forum Ia\n").is_err());
        assert!(Config::parse("name: f\ncolour: red\n").is_err());
    }
}
