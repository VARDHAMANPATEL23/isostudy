//! MP4 walkthrough of one topic's scene: the app opens on the topic, then a Rune script taps
//! the canvas's "next step" control once per step. Rendering is Rune's own headless path
//! (`--script … --video out.mp4`, which streams frames into FFmpeg), so the video is pixel
//! for pixel what the GUI draws. If that fails, it falls back to `--frames/--out` PNGs and
//! encodes them with FFmpeg directly.

use crate::{ExportError, io, run};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Key of the canvas's next-step button (see `isostudy-app` `views/iso_canvas.rs`).
pub const NEXT_STEP_KEY: &str = "scene-next";

#[derive(Clone, Debug)]
pub struct VideoOptions {
    /// The native `isostudy` binary (usually `std::env::current_exe()`).
    pub app: PathBuf,
    pub workspace: PathBuf,
    pub subject: String,
    /// Hash route of the topic, e.g. `#/unit-1/topic-2`.
    pub route: String,
    pub steps: usize,
    /// Seconds to hold on each step.
    pub hold: f32,
    pub size: (u32, u32),
    pub fps: u32,
    pub out: PathBuf,
}

/// Rune script JSON tapping "next" `steps - 1` times, `hold` seconds apart.
pub fn script(steps: usize, hold: f32) -> String {
    let events: Vec<String> = (1..steps.max(1))
        .map(|i| format!(r#"  {{"t": {:.2}, "type": "tap", "key": "{NEXT_STEP_KEY}", "hold": 0.04}}"#, i as f32 * hold))
        .collect();
    format!("{{\"events\": [\n{}\n]}}\n", events.join(",\n"))
}

pub fn render(opts: &VideoOptions) -> Result<PathBuf, ExportError> {
    let tmp = std::env::temp_dir().join(format!("isostudy-video-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(io(&tmp))?;
    let script_path = tmp.join("walkthrough.json");
    std::fs::write(&script_path, script(opts.steps, opts.hold)).map_err(io(&script_path))?;
    let duration = opts.steps.max(1) as f32 * opts.hold + 0.5;
    if let Some(d) = opts.out.parent() {
        std::fs::create_dir_all(d).map_err(io(d))?;
    }

    let base = |c: &mut Command| {
        c.arg("--workspace")
            .arg(&opts.workspace)
            .args(["--subject", &opts.subject, "--route", &opts.route])
            .arg("--script")
            .arg(&script_path)
            .args(["--size", &format!("{}x{}", opts.size.0, opts.size.1)])
            .args(["--fps", &opts.fps.to_string()]);
    };

    let mut direct = Command::new(&opts.app);
    base(&mut direct);
    direct.arg("--video").arg(&opts.out).args(["--duration", &format!("{duration:.2}")]);
    match run(&mut direct) {
        Ok(()) => return Ok(opts.out.clone()),
        Err(e) => eprintln!("isostudy: direct --video failed ({e}); falling back to frames + ffmpeg"),
    }

    let frames = tmp.join("frames");
    std::fs::create_dir_all(&frames).map_err(io(&frames))?;
    let count = (duration * opts.fps as f32).ceil() as u32;
    let mut dump = Command::new(&opts.app);
    base(&mut dump);
    dump.args(["--frames", &count.to_string()]).arg("--out").arg(&frames);
    run(&mut dump)?;
    encode(&frames, opts.fps, &opts.out)?;
    Ok(opts.out.clone())
}

/// Encodes every PNG in `frames` (sorted by name) into an H.264 MP4.
pub fn encode(frames: &Path, fps: u32, out: &Path) -> Result<(), ExportError> {
    let mut list: Vec<PathBuf> = std::fs::read_dir(frames)
        .map_err(io(frames))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "png"))
        .collect();
    list.sort();
    if list.is_empty() {
        return Err(ExportError::Other(format!("no PNG frames in {}", frames.display())));
    }
    let concat = frames.join("frames.txt");
    let body: String = list.iter().map(|p| format!("file '{}'\nduration {}\n", p.display(), 1.0 / fps as f32)).collect();
    std::fs::write(&concat, body).map_err(io(&concat))?;
    run(Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i"])
        .arg(&concat)
        .args(["-r", &fps.to_string(), "-pix_fmt", "yuv420p", "-c:v", "libx264", "-vf", "pad=ceil(iw/2)*2:ceil(ih/2)*2"])
        .arg(out))
}

#[cfg(test)]
mod tests {
    #[test]
    fn script_taps_between_steps() {
        let s = super::script(3, 2.0);
        assert_eq!(s.matches("\"tap\"").count(), 2);
        assert!(s.contains(r#""t": 4.00"#));
        assert!(serde_json::from_str::<serde_json::Value>(&s).is_ok());
    }
}
