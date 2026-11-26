//! Hash routes, so every page has a stable address (shareable in the web bundle, and what
//! agents pass to `--route` for headless renders).
//!
//! ```text
//! #/                                   dashboard
//! #/<subject>                          subject, first topic
//! #/<subject>/unit-1/topic-2           a topic (topic id `unit-1-topic-2`)
//! #/<subject>/unit-1/topic-2/step-3    a topic at scene step 3 (1-based)
//! #/unit-1/topic-2                     same, when only one subject is loaded (web bundle)
//! ```

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Route {
    pub subject: Option<String>,
    pub unit: Option<String>,
    /// Full topic id (`unit-1-topic-2`).
    pub topic: Option<String>,
    /// 0-based scene step.
    pub step: Option<usize>,
}

impl Route {
    pub fn dashboard() -> Self {
        Self::default()
    }

    pub fn topic(subject: &str, unit: &str, topic: &str) -> Self {
        Self { subject: Some(subject.into()), unit: Some(unit.into()), topic: Some(topic.into()), step: None }
    }

    pub fn is_dashboard(&self) -> bool {
        self.subject.is_none() && self.topic.is_none()
    }

    /// Parses a hash (with or without the leading `#`). `default_subject` fills in the subject
    /// for the short single-subject form.
    pub fn parse(hash: &str, default_subject: Option<&str>) -> Self {
        let path = hash.trim().trim_start_matches('#').trim_matches('/');
        let mut segs: Vec<String> = path.split('/').filter(|s| !s.is_empty()).map(str::to_string).collect();
        let mut r = Route::default();
        if segs.is_empty() {
            return r;
        }
        if segs[0].starts_with("unit-") {
            r.subject = default_subject.map(str::to_string);
        } else {
            r.subject = Some(segs.remove(0));
        }
        // A full topic id (`unit-5-topic-1`) may stand in for `unit-5/topic-1`.
        if let Some(first) = segs.first().cloned()
            && first.starts_with("unit-")
            && let Some((unit, _)) = first.split_once("-topic-")
        {
            segs[0] = unit.to_string();
            segs.insert(1, first.clone());
        }
        if let Some(u) = segs.first() {
            r.unit = Some(u.clone());
        }
        if let Some(t) = segs.get(1) {
            // Short `topic-2` under its unit, or a full id.
            r.topic = Some(if t.starts_with("topic-") { format!("{}-{t}", segs[0]) } else { t.clone() });
        }
        if let Some(s) = segs.get(2).and_then(|s| s.strip_prefix("step-")).and_then(|n| n.parse::<usize>().ok()) {
            r.step = Some(s.saturating_sub(1));
        }
        r
    }

    pub fn to_hash(&self, single_subject: bool) -> String {
        let mut out = String::from("#/");
        let mut parts: Vec<String> = Vec::new();
        if let Some(s) = &self.subject
            && !single_subject
        {
            parts.push(s.clone());
        }
        if let Some(u) = &self.unit {
            parts.push(u.clone());
            if let Some(t) = &self.topic {
                let prefix = format!("{u}-");
                parts.push(t.strip_prefix(&prefix).unwrap_or(t).to_string());
                if let Some(st) = self.step {
                    parts.push(format!("step-{}", st + 1));
                }
            }
        }
        out.push_str(&parts.join("/"));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let r = Route::parse("#/os/unit-1/topic-2/step-3", None);
        assert_eq!(r.subject.as_deref(), Some("os"));
        assert_eq!(r.topic.as_deref(), Some("unit-1-topic-2"));
        assert_eq!(r.step, Some(2));
        assert_eq!(r.to_hash(false), "#/os/unit-1/topic-2/step-3");
        assert_eq!(r.to_hash(true), "#/unit-1/topic-2/step-3");
    }

    #[test]
    fn short_form_uses_default_subject() {
        let r = Route::parse("#/unit-1/topic-2", Some("demo"));
        assert_eq!(r.subject.as_deref(), Some("demo"));
        assert_eq!(r.topic.as_deref(), Some("unit-1-topic-2"));
        assert!(Route::parse("#/", None).is_dashboard());
        let full = Route::parse("#/sat/unit-5-topic-1/step-2", None);
        assert_eq!((full.unit.as_deref(), full.topic.as_deref(), full.step), (Some("unit-5"), Some("unit-5-topic-1"), Some(1)));
    }
}
