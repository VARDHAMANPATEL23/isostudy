//! Page-indexed PDF text, plus figure extraction through poppler's `pdfimages` when present.
//!
//! Text comes from `pdf-extract` (pure Rust). It panics on some malformed files, so it runs
//! under `catch_unwind`, falling back to poppler's `pdftotext` if that is installed.

use crate::{Chunk, IngestError};
use isostudy_core::Locator;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn pages(path: &Path) -> Result<Vec<String>, IngestError> {
    let p = path.to_path_buf();
    let rust = std::panic::catch_unwind(move || pdf_extract::extract_text_by_pages(&p));
    match rust {
        Ok(Ok(pages)) if pages.iter().any(|t| !t.trim().is_empty()) => Ok(pages),
        other => {
            let why = match other {
                Ok(Ok(_)) => "no text layer (scanned? add OCR sidecars)".to_string(),
                Ok(Err(e)) => e.to_string(),
                Err(_) => "pdf-extract panicked".to_string(),
            };
            pdftotext(path).map_err(|e| IngestError::Extract { path: path.into(), message: format!("{why}; {e}") })
        }
    }
}

/// `pdftotext -layout` page by page (pages are split on form feeds).
fn pdftotext(path: &Path) -> Result<Vec<String>, String> {
    let out = Command::new("pdftotext")
        .arg("-layout")
        .arg(path)
        .arg("-")
        .output()
        .map_err(|e| format!("pdftotext unavailable: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut pages: Vec<String> = text.split('\u{c}').map(str::to_string).collect();
    if pages.last().is_some_and(|p| p.trim().is_empty()) {
        pages.pop();
    }
    Ok(pages)
}

pub fn chunks(rel: &Path, abs: &Path) -> Result<Vec<Chunk>, IngestError> {
    Ok(pages(abs)?
        .into_iter()
        .enumerate()
        .map(|(i, text)| Chunk::new(rel, Locator::Page(i as u32 + 1), text))
        .collect())
}

/// Extracts embedded figures as PNGs into `out_dir` with `pdfimages -png -p`, which names
/// them `<prefix>-<page>-<n>.png` so each one maps back to its page. Returns the files written,
/// or an empty list when poppler isn't installed.
pub fn figures(abs: &Path, out_dir: &Path, prefix: &str) -> Vec<PathBuf> {
    if std::fs::create_dir_all(out_dir).is_err() {
        return vec![];
    }
    let ok = Command::new("pdfimages")
        .args(["-png", "-p"])
        .arg(abs)
        .arg(out_dir.join(prefix))
        .output()
        .is_ok_and(|o| o.status.success());
    if !ok {
        return vec![];
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(out_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&format!("{prefix}-"))))
        .collect();
    files.sort();
    files
}
