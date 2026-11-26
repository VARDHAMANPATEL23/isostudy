//! Deterministic citation ids and their resolution back to local files.
//!
//! An id depends only on the file's path relative to the subject and the locator, so
//! re-running ingest never renames a citation an agent already used in a topic file:
//! `materials/Unit 1 Notes.pdf`, page 3 → `unit-1-notes-p3`.

use isostudy_core::{Citation, Locator, SubjectDir};
use std::path::{Path, PathBuf};

/// Lowercase ASCII slug: runs of anything not `[a-z0-9]` become one `-`.
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() { "file".into() } else { out }
}

/// Slug of a material's path below `materials/` (sub-directories included, extension dropped),
/// so `materials/u1/notes.pdf` and `materials/u2/notes.pdf` don't collide.
pub fn source_slug(rel: &Path) -> String {
    let rel = rel.strip_prefix("materials").unwrap_or(rel);
    let stem = rel.with_extension("");
    slug(&stem.to_string_lossy())
}

/// Chunk file name for a material: slug plus extension, so `notes.pdf` and `notes.pptx` (same
/// slug; their citation ids differ by `-p`/`-s`) don't overwrite each other.
pub fn chunk_file(rel: &Path) -> String {
    let ext = rel.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    format!("{}.{ext}.json", source_slug(rel))
}

pub fn citation_id(rel: &Path, locator: Locator) -> String {
    let base = source_slug(rel);
    match locator {
        Locator::Page(n) => format!("{base}-p{n}"),
        Locator::Slide(n) => format!("{base}-s{n}"),
        Locator::Image => format!("{base}-img"),
        Locator::File => base,
    }
}

pub fn citation(rel: &Path, locator: Locator, excerpt: Option<String>) -> Citation {
    Citation {
        id: citation_id(rel, locator),
        source: rel.to_string_lossy().replace('\\', "/"),
        locator,
        excerpt,
    }
}

/// Absolute file and URL-style fragment for a citation (`/…/notes.pdf`, `#page=3`).
pub fn resolve(dir: &SubjectDir, c: &Citation) -> (PathBuf, String) {
    (dir.root.join(&c.source), c.locator.fragment())
}

/// First ~`max` chars of `text`, cut on a word boundary, whitespace collapsed.
pub fn excerpt(text: &str, max: usize) -> String {
    let flat: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        return flat;
    }
    let cut: String = flat.chars().take(max).collect();
    match cut.rfind(' ') {
        Some(i) if i > max / 2 => format!("{}…", &cut[..i]),
        _ => format!("{cut}…"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_stable_and_path_aware() {
        assert_eq!(citation_id(Path::new("materials/Unit 1 Notes.pdf"), Locator::Page(3)), "unit-1-notes-p3");
        assert_eq!(citation_id(Path::new("materials/u2/notes.pptx"), Locator::Slide(4)), "u2-notes-s4");
        assert_eq!(slug("  ÄB--c  "), "b-c");
        assert_ne!(chunk_file(Path::new("materials/Unit-5 SAT.pdf")), chunk_file(Path::new("materials/Unit-5 SAT.pptx")));
    }

    #[test]
    fn excerpts_cut_on_words() {
        assert_eq!(excerpt("one two   three", 100), "one two three");
        assert_eq!(excerpt("alpha beta gamma delta", 12), "alpha beta…");
    }
}
