//! `isostudy-export`: turns a loaded subject into things you can study from without the
//! dev setup.
//!
//! - [`web_bundle`]: `dist/` with the Rune app compiled to WASM (serve over localhost; Rune's
//!   web target needs WebGPU and ES modules), every cited source under `dist/sources/`, and a
//!   static `notes.html` (inline SVG scenes) that opens straight from `file://` on any device.
//! - [`video_fallback`]: an MP4 walkthrough of a topic's scene steps, rendered headless by
//!   the app binary itself (Rune's `--script … --video`), with an FFmpeg frames fallback.

pub mod notes;
pub mod video_fallback;
pub mod web_bundle;

use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("`{program}` failed: {message}")]
    Tool { program: String, message: String },
    #[error(transparent)]
    Core(#[from] isostudy_core::Error),
    #[error("{0}")]
    Other(String),
}

pub(crate) fn io(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> ExportError {
    let path = path.into();
    move |source| ExportError::Io { path, source }
}

/// Runs a command, turning a non-zero exit into [`ExportError::Tool`] with its stderr tail.
pub(crate) fn run(cmd: &mut std::process::Command) -> Result<(), ExportError> {
    let program = cmd.get_program().to_string_lossy().into_owned();
    let out = cmd.output().map_err(|e| ExportError::Tool { program: program.clone(), message: e.to_string() })?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let tail: Vec<&str> = err.lines().rev().take(15).collect();
        Err(ExportError::Tool { program, message: tail.into_iter().rev().collect::<Vec<_>>().join("\n") })
    }
}
