//! `extracted/PROGRESS.json`: the hand-over file between agent sessions.
//!
//! An agent starting work reads it to see what is done, claims a topic, and appends a log
//! entry when it stops. It is plain JSON so any agent (or a human) can edit it directly;
//! the `isostudy progress` CLI is just a convenience.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

use crate::Error;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum TopicStatus {
    /// Listed in the syllabus, nothing written.
    #[default]
    Todo,
    /// Explainer text written with citations.
    Drafted,
    /// Scene manifest written and passing `isostudy validate`.
    Scene,
    /// A rendered PNG was inspected and the topic is exam-ready.
    Verified,
}

impl TopicStatus {
    pub const ALL: [TopicStatus; 4] = [Self::Todo, Self::Drafted, Self::Scene, Self::Verified];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::Drafted => "drafted",
            Self::Scene => "scene",
            Self::Verified => "verified",
        }
    }

    /// Fraction of the pipeline done, for readiness bars.
    pub fn weight(self) -> f32 {
        match self {
            Self::Todo => 0.0,
            Self::Drafted => 0.4,
            Self::Scene => 0.75,
            Self::Verified => 1.0,
        }
    }
}

impl std::str::FromStr for TopicStatus {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|t| t.as_str() == s)
            .ok_or_else(|| format!("unknown status `{s}` (todo|drafted|scene|verified)"))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct TopicProgress {
    pub status: TopicStatus,
    /// Agent currently working on it (`claude`, `antigravity`, a human name); cleared on hand-off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LogEntry {
    /// RFC 3339 UTC timestamp.
    pub at: String,
    pub agent: String,
    pub note: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Progress {
    pub subject: String,
    #[serde(default)]
    pub updated: String,
    /// Keyed by topic id; BTreeMap keeps the file diff-stable.
    #[serde(default)]
    pub topics: BTreeMap<String, TopicProgress>,
    #[serde(default)]
    pub log: Vec<LogEntry>,
}

impl Progress {
    pub fn load_or_new(path: &Path, subject: &str) -> Result<Self, Error> {
        if path.exists() {
            crate::read_doc(path)
        } else {
            Ok(Self { subject: subject.to_string(), ..Default::default() })
        }
    }

    pub fn save(&mut self, path: &Path) -> Result<(), Error> {
        self.updated = now_rfc3339();
        crate::write_json(path, self)
    }

    /// Ensures every syllabus topic has an entry (new ones start as `todo`).
    pub fn sync_topics<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>) {
        for id in ids {
            self.topics.entry(id.to_string()).or_default();
        }
    }

    pub fn set(&mut self, topic: &str, status: TopicStatus, agent: &str, note: &str) {
        let entry = self.topics.entry(topic.to_string()).or_default();
        entry.status = status;
        if !note.is_empty() {
            entry.notes = note.to_string();
        }
        self.log(agent, &format!("{topic} → {}{}", status.as_str(), if note.is_empty() { String::new() } else { format!(": {note}") }));
    }

    pub fn log(&mut self, agent: &str, note: &str) {
        self.log.push(LogEntry { at: now_rfc3339(), agent: agent.to_string(), note: note.to_string() });
    }

    /// 0..=1 readiness across all tracked topics.
    pub fn readiness(&self) -> f32 {
        if self.topics.is_empty() {
            return 0.0;
        }
        self.topics.values().map(|t| t.status.weight()).sum::<f32>() / self.topics.len() as f32
    }

    pub fn count(&self, status: TopicStatus) -> usize {
        self.topics.values().filter(|t| t.status == status).count()
    }
}

/// Current UTC time as RFC 3339 without pulling in a date crate.
pub fn now_rfc3339() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    rfc3339(secs)
}

pub fn rfc3339(unix: i64) -> String {
    let days = unix.div_euclid(86_400);
    let rem = unix.rem_euclid(86_400);
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc3339_known_dates() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(1_795_392_000), "2026-11-23T00:00:00Z");
    }

    #[test]
    fn readiness_weights_statuses() {
        let mut p = Progress::default();
        p.sync_topics(["a", "b"]);
        p.set("a", TopicStatus::Verified, "test", "");
        assert!((p.readiness() - 0.5).abs() < 1e-6);
        assert_eq!(p.log.len(), 1);
    }
}
