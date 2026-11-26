//! Embeds a subject bundle for the WASM build: `ISOSTUDY_BUNDLE=/path/bundle.json` (set by
//! `isostudy export web`) is copied to `$OUT_DIR/bundle.json`; otherwise it holds `null` and
//! the app reads the workspace from disk at run time.

fn main() {
    println!("cargo:rerun-if-env-changed=ISOSTUDY_BUNDLE");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("bundle.json");
    match std::env::var("ISOSTUDY_BUNDLE") {
        Ok(path) if !path.is_empty() => {
            println!("cargo:rerun-if-changed={path}");
            std::fs::copy(&path, &out).unwrap_or_else(|e| panic!("ISOSTUDY_BUNDLE={path}: {e}"));
        }
        _ => std::fs::write(&out, "null").unwrap(),
    }
}
