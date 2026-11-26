//! `isostudy-ingest`: reads `syllabus/` and `materials/` of one subject and writes
//! machine-readable, citation-indexed text into `extracted/` for agents to author from.
//!
//! Output (all deterministic, safe to re-run):
//!
//! ```text
//! extracted/chunks/<source-slug>.json   Vec<Chunk>: one per page / slide / image
//! extracted/citations.json              Vec<Citation>: id → file + locator + excerpt
//! extracted/images.json                 Vec<ImageInfo>
//! extracted/figures/<slug>-<page>-<n>.png  PDF figures (if poppler's pdfimages exists)
//! extracted/syllabus.txt                syllabus text as parsed
//! subject.json                          only if it doesn't exist yet
//! ```

pub mod image;
pub mod linker;
pub mod pdf;
pub mod pptx;
pub mod syllabus;

use isostudy_core::{Citation, Locator, SubjectDir};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum IngestError {
    #[error("{path}: {message}")]
    Extract { path: PathBuf, message: String },
    #[error(transparent)]
    Core(#[from] isostudy_core::Error),
}

/// One addressable piece of a material: a PDF page, a slide, an image.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Chunk {
    pub citation: String,
    pub source: String,
    pub locator: Locator,
    pub text: String,
}

impl Chunk {
    pub fn new(rel: &Path, locator: Locator, text: String) -> Self {
        Self {
            citation: linker::citation_id(rel, locator),
            source: rel.to_string_lossy().replace('\\', "/"),
            locator,
            text: text.trim().to_string(),
        }
    }

    pub fn to_citation(&self) -> Citation {
        Citation {
            id: self.citation.clone(),
            source: self.source.clone(),
            locator: self.locator,
            excerpt: (!self.text.is_empty()).then(|| linker::excerpt(&self.text, 240)),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct IngestReport {
    pub files: usize,
    pub chunks: usize,
    pub empty_chunks: usize,
    pub figures: usize,
    pub created_subject: bool,
    /// Files that failed, with why. Ingest continues past them.
    pub errors: Vec<String>,
    pub skipped: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// Run `pdfimages` on every PDF.
    pub figures: bool,
}

fn syllabus_text(dir: &SubjectDir, report: &mut IngestReport) -> Option<String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir.syllabus_dir()).ok()?.flatten().map(|e| e.path()).collect();
    files.sort();
    let mut text = String::new();
    for f in files {
        let ext = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let part = match ext.as_str() {
            "txt" | "md" => std::fs::read_to_string(&f).ok(),
            "pdf" => match pdf::pages(&f) {
                Ok(p) => Some(p.join("\n")),
                Err(e) => {
                    report.errors.push(e.to_string());
                    None
                }
            },
            _ => None,
        };
        if let Some(p) = part {
            text.push_str(&p);
            text.push('\n');
        }
    }
    (!text.trim().is_empty()).then_some(text)
}

/// Ingests one subject directory.
pub fn ingest(dir: &SubjectDir, opts: Options) -> Result<IngestReport, IngestError> {
    let mut report = IngestReport::default();
    dir.init()?;
    let extracted = dir.extracted_dir();

    if let Some(text) = syllabus_text(dir, &mut report) {
        std::fs::write(extracted.join("syllabus.txt"), &text)
            .map_err(|e| IngestError::Extract { path: extracted.join("syllabus.txt"), message: e.to_string() })?;
        if !dir.subject_file().exists() {
            let title = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("Untitled subject");
            let subject = syllabus::parse(&dir.id(), title, &text);
            isostudy_core::write_json(&dir.subject_file(), &subject)?;
            report.created_subject = true;
        }
    }

    let mut citations: Vec<Citation> = Vec::new();
    let mut images = Vec::new();
    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(dir.materials_dir())
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .collect();
    files.sort();

    for abs in files {
        let rel = abs.strip_prefix(&dir.root).unwrap_or(&abs).to_path_buf();
        let ext = abs.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let result = match ext.as_str() {
            "pdf" => {
                if opts.figures {
                    let slug = linker::source_slug(&rel);
                    report.figures += pdf::figures(&abs, &extracted.join("figures"), &slug).len();
                }
                pdf::chunks(&rel, &abs)
            }
            "pptx" => pptx::chunks(&rel, &abs),
            "txt" | "md" if image::is_sidecar(&abs) => continue,
            "txt" | "md" => Ok(vec![Chunk::new(&rel, Locator::File, std::fs::read_to_string(&abs).unwrap_or_default())]),
            _ if image::is_image(&abs) => {
                let (info, chunk) = image::catalog(&rel, &abs, &extracted);
                images.push(info);
                Ok(vec![chunk])
            }
            "ppt" => {
                report.skipped.push(format!("{}: legacy .ppt — re-save as .pptx (or export to PDF)", rel.display()));
                continue;
            }
            _ => {
                report.skipped.push(rel.display().to_string());
                continue;
            }
        };
        match result {
            Ok(chunks) => {
                report.files += 1;
                report.chunks += chunks.len();
                report.empty_chunks += chunks.iter().filter(|c| c.text.is_empty()).count();
                citations.extend(chunks.iter().map(Chunk::to_citation));
                let out = extracted.join("chunks").join(linker::chunk_file(&rel));
                isostudy_core::write_json(&out, &chunks)?;
            }
            Err(e) => report.errors.push(e.to_string()),
        }
    }

    isostudy_core::write_json(&extracted.join("citations.json"), &citations)?;
    isostudy_core::write_json(&extracted.join("images.json"), &images)?;

    // Keep PROGRESS.json in step with the syllabus.
    if let Ok(subject) = dir.load_subject() {
        let mut progress = dir.load_progress()?;
        progress.sync_topics(subject.topic_refs().map(|(_, t)| t.id.as_str()));
        progress.log("ingest", &format!("ingested {} files, {} chunks", report.files, report.chunks));
        progress.save(&dir.progress_file())?;
    }
    Ok(report)
}
