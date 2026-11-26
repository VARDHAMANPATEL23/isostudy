//! Slide-indexed text and speaker notes from `.pptx` (Office Open XML) decks.
//!
//! Slides are `ppt/slides/slideN.xml`; each slide's notes page is found through its
//! relationship file rather than assumed to share its number.

use crate::{Chunk, IngestError};
use isostudy_core::Locator;
use quick_xml::Reader;
use quick_xml::events::Event;
use std::io::Read;
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slide {
    pub number: u32,
    pub text: String,
    pub notes: String,
}

/// Paragraph text from DrawingML: `<a:t>` runs, one line per `<a:p>`.
pub fn drawing_text(xml: &str) -> String {
    let mut reader = Reader::from_str(xml);
    let mut out = String::new();
    let mut in_t = false;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) if e.name().as_ref() == b"a:t" => in_t = true,
            Ok(Event::End(e)) if e.name().as_ref() == b"a:t" => in_t = false,
            Ok(Event::End(e)) if e.name().as_ref() == b"a:p" => {
                if !out.ends_with('\n') && !out.is_empty() {
                    out.push('\n');
                }
            }
            Ok(Event::Empty(e)) if e.name().as_ref() == b"a:br" => out.push('\n'),
            Ok(Event::Text(t)) if in_t => {
                if let Ok(s) = t.unescape() {
                    out.push_str(&s);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out.trim().to_string()
}

fn read_entry<R: Read + std::io::Seek>(zip: &mut zip::ZipArchive<R>, name: &str) -> Option<String> {
    let mut f = zip.by_name(name).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

/// Target of the slide's `notesSlide` relationship, as a zip entry name.
fn notes_target(rels: &str) -> Option<String> {
    let mut reader = Reader::from_str(rels);
    loop {
        match reader.read_event() {
            Ok(Event::Empty(e)) | Ok(Event::Start(e)) if e.name().as_ref() == b"Relationship" => {
                let mut ty = String::new();
                let mut target = String::new();
                for a in e.attributes().flatten() {
                    let v = String::from_utf8_lossy(&a.value).into_owned();
                    match a.key.as_ref() {
                        b"Type" => ty = v,
                        b"Target" => target = v,
                        _ => {}
                    }
                }
                if ty.ends_with("/notesSlide") {
                    // Targets are relative to ppt/slides/.
                    let t = target.trim_start_matches("../");
                    return Some(format!("ppt/{t}"));
                }
            }
            Ok(Event::Eof) | Err(_) => return None,
            _ => {}
        }
    }
}

pub fn slides(path: &Path) -> Result<Vec<Slide>, IngestError> {
    let err = |m: String| IngestError::Extract { path: path.into(), message: m };
    let file = std::fs::File::open(path).map_err(|e| err(e.to_string()))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| err(format!("not a pptx zip: {e}")))?;
    let mut numbers: Vec<u32> = zip
        .file_names()
        .filter_map(|n| n.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?.parse().ok())
        .collect();
    numbers.sort_unstable();
    let mut out = Vec::new();
    for n in numbers {
        let text = read_entry(&mut zip, &format!("ppt/slides/slide{n}.xml")).map(|x| drawing_text(&x)).unwrap_or_default();
        let notes = read_entry(&mut zip, &format!("ppt/slides/_rels/slide{n}.xml.rels"))
            .and_then(|r| notes_target(&r))
            .and_then(|t| read_entry(&mut zip, &t))
            .map(|x| drawing_text(&x))
            .unwrap_or_default();
        out.push(Slide { number: n, text, notes });
    }
    Ok(out)
}

pub fn chunks(rel: &Path, abs: &Path) -> Result<Vec<Chunk>, IngestError> {
    Ok(slides(abs)?
        .into_iter()
        .map(|s| {
            let text = if s.notes.is_empty() { s.text } else { format!("{}\n\n[Speaker notes]\n{}", s.text, s.notes) };
            Chunk::new(rel, Locator::Slide(s.number), text)
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraphs_and_runs() {
        let xml = r#"<p:sld xmlns:a="a" xmlns:p="p"><a:p><a:r><a:t>Cache &amp; </a:t></a:r><a:r><a:t>memory</a:t></a:r></a:p><a:p><a:r><a:t>Line two</a:t></a:r></a:p></p:sld>"#;
        assert_eq!(drawing_text(xml), "Cache & memory\nLine two");
    }

    #[test]
    fn finds_notes_relationship() {
        let rels = r#"<Relationships><Relationship Id="rId1" Type="http://x/slideLayout" Target="../slideLayouts/slideLayout2.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/notesSlide" Target="../notesSlides/notesSlide7.xml"/></Relationships>"#;
        assert_eq!(notes_target(rels).as_deref(), Some("ppt/notesSlides/notesSlide7.xml"));
    }
}
