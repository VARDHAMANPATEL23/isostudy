//! `dist/` packager.
//!
//! ```text
//! dist/index.html      Rune WASM app (needs `python3 -m http.server -d dist` or any static server)
//! dist/app.js, app_bg.wasm, snippets/   wasm-bindgen output
//! dist/bundle.json     the subject snapshot compiled into the wasm
//! dist/notes.html      static, GPU-free, works from file:// (phones, exam-hall tablets)
//! dist/sources/…       every cited material, same relative paths as citations use
//! ```

use crate::{ExportError, io, run};
use isostudy_core::LoadedSubject;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug)]
pub struct WebOptions {
    /// Repository root (where the workspace Cargo.toml is).
    pub repo_root: PathBuf,
    /// Build the WASM app too (needs the wasm32 target and `wasm-bindgen` CLI).
    pub wasm: bool,
    pub release: bool,
}

#[derive(Clone, Debug, Default)]
pub struct WebReport {
    pub dist: PathBuf,
    pub sources_copied: usize,
    pub missing_sources: Vec<String>,
    pub wasm_built: bool,
}

pub fn bundle(subject: &LoadedSubject, opts: &WebOptions) -> Result<WebReport, ExportError> {
    let dist = subject.dir.dist_dir();
    std::fs::create_dir_all(&dist).map_err(io(&dist))?;
    let mut report = WebReport { dist: dist.clone(), ..Default::default() };

    let bundle = subject.bundle();
    let bundle_path = dist.join("bundle.json");
    isostudy_core::write_json(&bundle_path, &bundle)?;

    let (copied, missing) = copy_sources(subject, &dist.join("sources"))?;
    report.sources_copied = copied;
    report.missing_sources = missing;

    let notes = dist.join("notes.html");
    std::fs::write(&notes, crate::notes::page(&bundle, report.sources_copied > 0)).map_err(io(&notes))?;

    if opts.wasm {
        build_wasm(&opts.repo_root, &bundle_path, &dist, opts.release)?;
        report.wasm_built = true;
    }
    Ok(report)
}

/// Copies every file a citation points at into `out`, keeping relative paths.
pub fn copy_sources(subject: &LoadedSubject, out: &Path) -> Result<(usize, Vec<String>), ExportError> {
    let sources: BTreeSet<&str> =
        subject.topics.iter().flat_map(|t| t.topic.citations.iter().map(|c| c.source.as_str())).collect();
    let (mut copied, mut missing) = (0, Vec::new());
    for rel in sources {
        if rel.contains("..") {
            missing.push(format!("{rel} (refused: path escapes the subject)"));
            continue;
        }
        let from = subject.dir.root.join(rel);
        if !from.is_file() {
            missing.push(rel.to_string());
            continue;
        }
        let to = out.join(rel);
        if let Some(d) = to.parent() {
            std::fs::create_dir_all(d).map_err(io(d))?;
        }
        std::fs::copy(&from, &to).map_err(io(&to))?;
        copied += 1;
    }
    Ok((copied, missing))
}

/// Builds `isostudy-app`'s cdylib for wasm32 with the bundle compiled in, then runs
/// `wasm-bindgen --target web` into `dist`.
pub fn build_wasm(repo_root: &Path, bundle_json: &Path, dist: &Path, release: bool) -> Result<(), ExportError> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut build = Command::new(cargo);
    build
        .current_dir(repo_root)
        .args(["build", "-p", "isostudy-app", "--lib", "--target", "wasm32-unknown-unknown", "--no-default-features", "--features", "gui"])
        .env("ISOSTUDY_BUNDLE", bundle_json);
    if release {
        build.arg("--release");
    }
    run(&mut build)?;
    let profile = if release { "release" } else { "debug" };
    let wasm = repo_root.join("target/wasm32-unknown-unknown").join(profile).join("isostudy_app.wasm");
    run(Command::new("wasm-bindgen")
        .arg(&wasm)
        .args(["--target", "web", "--no-typescript", "--out-name", "app", "--out-dir"])
        .arg(dist))?;
    let index = dist.join("index.html");
    std::fs::write(&index, INDEX_HTML).map_err(io(&index))?;
    Ok(())
}

const INDEX_HTML: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>isostudy</title>
<style>html,body{margin:0;height:100%;background:#17181c}</style>
</head>
<body>
<noscript>This page needs JavaScript and WebGPU. Open notes.html instead.</noscript>
<script type="module">
  import init from "./app.js";
  if (!("gpu" in navigator)) {
    document.body.innerHTML = '<p style="color:#ddd;font:16px system-ui;padding:2em">WebGPU is unavailable in this browser. <a style="color:#8fb4ff" href="notes.html">Open the static notes</a>.</p>';
  } else {
    init();
  }
</script>
</body>
</html>
"#;
