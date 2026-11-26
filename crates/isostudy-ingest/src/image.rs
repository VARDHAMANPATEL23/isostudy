//! PNG/JPEG catalog. Images carry no text, so their chunk text comes from an OCR sidecar if
//! one exists: `photo.jpg.md`, `photo.md` or `photo.txt` beside it, or
//! `extracted/ocr/<same name>.md`. An agent with vision can write that sidecar after looking
//! at the image; ingest then picks it up.

use crate::Chunk;
use isostudy_core::Locator;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ImageInfo {
    pub source: String,
    pub width: usize,
    pub height: usize,
    /// Sidecar the text came from, if any.
    pub ocr: Option<String>,
}

pub fn is_image(path: &Path) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .is_some_and(|e| matches!(e.as_str(), "png" | "jpg" | "jpeg" | "webp"))
}

/// Whether a `.md`/`.txt` file is an OCR sidecar of an image next to it (so it is read with
/// the image, not ingested as a material of its own).
pub fn is_sidecar(path: &Path) -> bool {
    let inner = path.with_extension("");
    if is_image(&inner) && inner.is_file() {
        return true; // photo.jpg.md
    }
    ["png", "jpg", "jpeg", "webp"].iter().any(|e| path.with_extension(e).is_file()) // photo.md
}

pub fn sidecars(abs: &Path, extracted: &Path) -> Vec<PathBuf> {
    let name = abs.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = abs.with_extension("");
    vec![
        abs.with_file_name(format!("{name}.md")),
        stem.with_extension("md"),
        stem.with_extension("txt"),
        extracted.join("ocr").join(format!("{name}.md")),
    ]
}

pub fn catalog(rel: &Path, abs: &Path, extracted: &Path) -> (ImageInfo, Chunk) {
    let (width, height) = imagesize::size(abs).map(|s| (s.width, s.height)).unwrap_or((0, 0));
    let found = sidecars(abs, extracted).into_iter().find(|p| p.is_file());
    let text = found.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let info = ImageInfo {
        source: rel.to_string_lossy().replace('\\', "/"),
        width,
        height,
        ocr: found.map(|p| p.to_string_lossy().into_owned()),
    };
    (info, Chunk::new(rel, Locator::Image, text))
}
