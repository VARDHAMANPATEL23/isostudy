//! Turns a syllabus (plain text, Markdown, or the text of a PDF) into a unit/topic tree.
//!
//! Handles the common university layout:
//!
//! ```text
//! UNIT - I  INTRODUCTION: Computer system organisation, OS structure; System calls.
//! UNIT II: Process Management
//!   • Process concept, scheduling
//!   • Threads
//! TEXT BOOKS: ...
//! ```
//!
//! It is a heuristic: agents are expected to read the result, fix titles by hand in
//! `subject.json`, and re-run nothing (ingest never overwrites an existing subject.json).

use isostudy_core::{SCHEMA_VERSION, Subject, TopicRef, Unit};

fn roman(s: &str) -> Option<u32> {
    let v = |c| match c {
        'I' => Some(1),
        'V' => Some(5),
        'X' => Some(10),
        'L' => Some(50),
        _ => None,
    };
    let digits: Option<Vec<u32>> = s.chars().map(|c| v(c.to_ascii_uppercase())).collect();
    let d = digits?;
    if d.is_empty() {
        return None;
    }
    let mut total = 0i64;
    for (i, &x) in d.iter().enumerate() {
        if d.get(i + 1).is_some_and(|&n| n > x) { total -= x as i64 } else { total += x as i64 }
    }
    (total > 0).then_some(total as u32)
}

/// `(unit number, rest of line)` if `line` opens a unit/module/chapter.
fn unit_header(line: &str) -> Option<(u32, String)> {
    let t = line.trim().trim_start_matches(['#', '*', ' ']);
    let lower = t.to_lowercase();
    let kw = ["unit", "module", "chapter"].into_iter().find(|k| lower.starts_with(k))?;
    let rest = t[kw.len()..].trim_start_matches(|c: char| c.is_whitespace() || "-–—:.#".contains(c));
    let id_len = rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len());
    let id = &rest[..id_len];
    let n = id.parse::<u32>().ok().or_else(|| roman(id))?;
    let after = rest[id_len..].trim_start_matches(|c: char| c.is_whitespace() || "-–—:.)".contains(c));
    Some((n, after.trim().to_string()))
}

fn is_stop(line: &str) -> bool {
    let l = line.trim().to_lowercase();
    ["text book", "textbook", "reference", "course outcome", "suggested reading", "e-resources", "web links"]
        .iter()
        .any(|k| l.starts_with(k))
}

fn clean_topic(s: &str) -> Option<String> {
    let t = s
        .trim()
        .trim_start_matches(|c: char| c.is_ascii_digit() || "•*-–·.)( \t".contains(c))
        .trim_end_matches(['.', ' '])
        .trim();
    (t.chars().filter(|c| c.is_alphanumeric()).count() >= 3).then(|| t.to_string())
}

fn title_case(s: &str) -> String {
    // Syllabi often SHOUT unit titles; soften all-caps but leave mixed case alone.
    if s.chars().any(|c| c.is_lowercase()) {
        return s.to_string();
    }
    s.split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) if w.len() > 3 => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
                Some(_) => w.to_string(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn parse(subject_id: &str, title: &str, text: &str) -> Subject {
    struct Raw {
        n: u32,
        title: String,
        body: String,
    }
    let mut raws: Vec<Raw> = Vec::new();
    for line in text.lines() {
        if is_stop(line) {
            break;
        }
        if let Some((n, rest)) = unit_header(line) {
            let (t, body) = match rest.split_once(':') {
                Some((t, b)) => (t.trim().to_string(), b.to_string()),
                None => (rest, String::new()),
            };
            raws.push(Raw { n, title: t, body });
        } else if let Some(u) = raws.last_mut() {
            let l = line.trim();
            if l.is_empty() {
                continue;
            }
            // A bulleted or numbered line starts a new item even if the previous one wrapped.
            let bullet = l.starts_with(['•', '*', '-', '–', '·']) || l.split_once(['.', ')']).is_some_and(|(a, _)| !a.is_empty() && a.len() <= 2 && a.chars().all(|c| c.is_ascii_digit()));
            u.body.push_str(if bullet { "; " } else { " " });
            u.body.push_str(l);
        }
    }
    let units = raws
        .into_iter()
        .map(|r| {
            let id = format!("unit-{}", r.n);
            let topics: Vec<TopicRef> = r
                .body
                .split([',', ';', '•'])
                .filter_map(clean_topic)
                .enumerate()
                .map(|(k, t)| TopicRef { id: format!("{id}-topic-{}", k + 1), title: t })
                .collect();
            let title = if r.title.is_empty() { format!("Unit {}", r.n) } else { title_case(&r.title) };
            Unit { id, title, topics }
        })
        .collect();
    Subject { schema: SCHEMA_VERSION, id: subject_id.into(), title: title.into(), code: None, exam_date: None, units }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SYL: &str = "Operating Systems\n\
        UNIT - I  INTRODUCTION: Computer system organisation, OS structure; System calls.\n\
        UNIT II: Process Management\n\
          • Process concept, scheduling\n\
          • Threads and\n\
            multithreading models\n\
        Unit-3 Memory\n\
        1. Paging\n\
        2. Segmentation\n\
        TEXT BOOKS: Silberschatz, Galvin\n";

    #[test]
    fn parses_units_and_topics() {
        let s = parse("os", "Operating Systems", SYL);
        assert_eq!(s.units.len(), 3);
        assert_eq!(s.units[0].title, "Introduction");
        let t: Vec<_> = s.units[0].topics.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(t, ["Computer system organisation", "OS structure", "System calls"]);
        let t: Vec<_> = s.units[1].topics.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(t, ["Process concept", "scheduling", "Threads and multithreading models"]);
        assert_eq!(s.units[2].id, "unit-3");
        assert_eq!(s.units[2].topics.len(), 2, "stops at TEXT BOOKS");
        assert_eq!(s.units[2].topics[1].id, "unit-3-topic-2");
    }

    #[test]
    fn roman_numerals() {
        assert_eq!(roman("IV"), Some(4));
        assert_eq!(roman("ix"), Some(9));
        assert_eq!(roman("Q"), None);
    }
}
