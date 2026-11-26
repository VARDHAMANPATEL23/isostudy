//! `isostudy`: GUI by default, CLI when the first argument is a subcommand.
//!
//! ```text
//! isostudy                                   open the GUI on ./workspace
//! isostudy --subject os --route '#/unit-1/topic-2'
//! isostudy --subject os --route '#/unit-1/topic-2' --snap out.png --size 1360x860   (headless PNG)
//! isostudy ingest os | validate os | progress os | scene-svg FILE | export web os | …
//! ```
//!
//! GUI flags of our own (`--workspace`, `--subject`, `--route`, `--dark`, `--light`) are read
//! here; everything else is left for Rune, whose argument parser ignores what it doesn't know.

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use isostudy_core::{SubjectDir, TopicStatus};
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "isostudy", version, about = "Offline exam-prep studio with interactive isometric figures")]
struct Cli {
    /// Workspace directory holding one folder per subject [env: ISOSTUDY_WORKSPACE, default: ./workspace].
    #[arg(long, global = true)]
    workspace: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Create `<workspace>/<subject>/{syllabus,materials,extracted,topics,dist}`.
    Init { subject: String },
    /// Copy files into `<subject>/materials/` (or `syllabus/` with --syllabus).
    Import {
        subject: String,
        files: Vec<PathBuf>,
        #[arg(long)]
        syllabus: bool,
    },
    /// Extract text + citation ids from syllabus/ and materials/ into extracted/.
    Ingest {
        subject: String,
        /// Also dump PDF figures with poppler's `pdfimages`.
        #[arg(long)]
        figures: bool,
    },
    /// Check subject.json, topics and scenes (schema + geometry audit). Exit 1 on errors.
    Validate {
        subject: String,
        #[arg(long, default_value_t = 680.0)]
        width: f32,
        #[arg(long, default_value_t = 400.0)]
        height: f32,
    },
    /// Show or update extracted/PROGRESS.json (the agent hand-over file).
    Progress {
        subject: String,
        /// `TOPIC=STATUS` (todo|drafted|scene|verified). Repeatable.
        #[arg(long = "set")]
        set: Vec<String>,
        /// Mark a topic as owned by --agent.
        #[arg(long)]
        claim: Option<String>,
        /// Release a claimed topic.
        #[arg(long)]
        release: Option<String>,
        #[arg(long, default_value = "human")]
        agent: String,
        #[arg(long, default_value = "")]
        note: String,
        /// Print the raw JSON.
        #[arg(long)]
        json: bool,
    },
    /// Render one scene manifest to SVG (no GPU needed).
    SceneSvg {
        scene: PathBuf,
        /// 1-based step.
        #[arg(long, default_value_t = 1)]
        step: usize,
        #[arg(short, long)]
        out: Option<PathBuf>,
        #[arg(long)]
        light: bool,
        #[arg(long, default_value_t = 720.0)]
        width: f32,
        #[arg(long, default_value_t = 440.0)]
        height: f32,
        /// Draw in this style instead of the scene's own (`solid` or `line`).
        #[arg(long)]
        style: Option<String>,
    },
    /// Build offline deliverables into `<subject>/dist/`.
    Export {
        #[command(subcommand)]
        what: Export,
    },
    /// Open the GUI (same as running with no subcommand).
    Gui {
        /// Subject folder name, e.g. 'sat'.
        #[arg(long)]
        subject: Option<String>,
        /// Initial topic route, e.g. '#/unit-1/topic-2'.
        #[arg(long)]
        route: Option<String>,
        /// Force dark theme.
        #[arg(long)]
        dark: bool,
        /// Force light theme.
        #[arg(long)]
        light: bool,
        /// Extra arguments forwarded to Rune (e.g. --snap, --size, --tree).
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        extra: Vec<String>,
    },
}

#[derive(Subcommand)]
enum Export {
    /// notes.html + sources/ (+ the WASM app unless --no-wasm).
    Web {
        subject: String,
        #[arg(long)]
        no_wasm: bool,
        #[arg(long)]
        debug: bool,
    },
    /// One page showing topics' old figures beside their new ones, e.g.
    /// `export compare sat/unit-1-topic-2 dl/unit-3-topic-6 -o compare.html`. The old figure is
    /// `<subject>/<old-dir>/<topic>.scene.json` when that exists (a snapshot), else the current
    /// scene drawn in the solid style; the new one is the current scene in the line style.
    Compare {
        /// `subject/topic-id`, repeatable, in page order.
        items: Vec<String>,
        #[arg(short, long)]
        out: PathBuf,
        /// Folder (inside each subject) holding the old scenes.
        #[arg(long, default_value = "v1")]
        old_dir: String,
        /// JSON object `{"subject/topic-id": ["what changed", …]}` of hand-written remarks.
        #[arg(long)]
        remarks: Option<PathBuf>,
        #[arg(long, default_value = "Figures: v1 beside v2")]
        title: String,
        #[arg(long, default_value = "")]
        intro: String,
    },
    /// MP4 walkthrough of one topic's scene steps.
    Video {
        subject: String,
        /// Topic route, e.g. '#/unit-1/topic-2'.
        #[arg(long)]
        route: String,
        #[arg(short, long)]
        out: Option<PathBuf>,
        #[arg(long, default_value_t = 2.5)]
        hold: f32,
    },
}

const SUBCOMMANDS: &[&str] =
    &["init", "import", "ingest", "validate", "progress", "scene-svg", "export", "gui", "help", "-h", "--help", "-V", "--version"];

fn default_workspace(flag: Option<PathBuf>) -> PathBuf {
    flag.or_else(|| std::env::var_os("ISOSTUDY_WORKSPACE").map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("workspace"))
}

fn subject_dir(ws: &Path, id: &str) -> Result<SubjectDir> {
    let d = SubjectDir::new(ws.join(id));
    if !d.root.is_dir() {
        bail!("no subject `{id}` in {} (run `isostudy init {id}`)", ws.display());
    }
    Ok(d)
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if !wants_cli(&args) {
        return gui(&args);
    }
    let cli = Cli::parse();
    let ws = default_workspace(cli.workspace);
    match cli.cmd {
        Cmd::Gui { .. } => gui(&args)?,
        Cmd::Init { subject } => {
            let d = SubjectDir::new(ws.join(&subject));
            d.init()?;
            println!("created {}", d.root.display());
        }
        Cmd::Import { subject, files, syllabus } => {
            let d = subject_dir(&ws, &subject)?;
            let to = if syllabus { d.syllabus_dir() } else { d.materials_dir() };
            for f in files {
                let name = f.file_name().context("file has no name")?;
                std::fs::copy(&f, to.join(name)).with_context(|| format!("copying {}", f.display()))?;
                println!("imported {}", to.join(name).display());
            }
        }
        Cmd::Ingest { subject, figures } => {
            let d = subject_dir(&ws, &subject)?;
            let r = isostudy_ingest::ingest(&d, isostudy_ingest::Options { figures })?;
            println!("files: {}  chunks: {} ({} empty)  figures: {}", r.files, r.chunks, r.empty_chunks, r.figures);
            if r.created_subject {
                println!("wrote {} from the syllabus: review unit/topic titles", d.subject_file().display());
            }
            for s in &r.skipped {
                println!("skipped: {s}");
            }
            for e in &r.errors {
                eprintln!("error: {e}");
            }
            if r.empty_chunks > 0 {
                println!("note: empty chunks are scanned pages/slides or images without OCR sidecars (see AGENTS.md)");
            }
        }
        Cmd::Validate { subject, width, height } => {
            let d = subject_dir(&ws, &subject)?;
            let loaded = d.load_all()?;
            let mut errors = 0;
            for i in loaded.validate() {
                println!("error: {i}");
                errors += 1;
            }
            for t in &loaded.topics {
                if let Some(scene) = &t.scene {
                    for f in isostudy_iso::audit::audit(scene, width, height) {
                        if f.severity == isostudy_iso::audit::Severity::Error {
                            errors += 1;
                        }
                        println!("{}: {f}", t.topic.scene.as_deref().unwrap_or("?"));
                    }
                }
            }
            let missing: Vec<_> = loaded.subject.topic_refs().filter(|(_, r)| loaded.topic(&r.id).is_none()).map(|(_, r)| r.id.clone()).collect();
            println!("{} topics written, {} missing, {errors} error(s)", loaded.topics.len(), missing.len());
            if errors > 0 {
                std::process::exit(1);
            }
        }
        Cmd::Progress { subject, set, claim, release, agent, note, json } => {
            let d = subject_dir(&ws, &subject)?;
            let mut p = d.load_progress()?;
            if let Ok(s) = d.load_subject() {
                p.sync_topics(s.topic_refs().map(|(_, t)| t.id.as_str()));
            }
            let mut changed = false;
            for kv in set {
                let (topic, status) = kv.split_once('=').context("--set expects TOPIC=STATUS")?;
                let status: TopicStatus = status.parse().map_err(anyhow::Error::msg)?;
                p.set(topic, status, &agent, &note);
                changed = true;
            }
            if let Some(t) = claim {
                p.topics.entry(t.clone()).or_default().owner = Some(agent.clone());
                p.log(&agent, &format!("claimed {t}"));
                changed = true;
            }
            if let Some(t) = release {
                p.topics.entry(t.clone()).or_default().owner = None;
                p.log(&agent, &format!("released {t}{}", if note.is_empty() { String::new() } else { format!(": {note}") }));
                changed = true;
            }
            if changed {
                p.save(&d.progress_file())?;
            }
            if json {
                println!("{}", serde_json::to_string_pretty(&p)?);
            } else {
                println!("{}  {:.0}% ready  (updated {})", p.subject, p.readiness() * 100.0, p.updated);
                for (id, t) in &p.topics {
                    let owner = t.owner.as_deref().map(|o| format!(" @{o}")).unwrap_or_default();
                    println!("  {:<9} {id}{owner}{}", t.status.as_str(), if t.notes.is_empty() { String::new() } else { format!("  — {}", t.notes) });
                }
                for l in p.log.iter().rev().take(5) {
                    println!("  log {} {}: {}", l.at, l.agent, l.note);
                }
            }
        }
        Cmd::SceneSvg { scene, step, out, light, width, height, style } => {
            let s: isostudy_core::SceneManifest = isostudy_core::read_doc(&scene)?;
            for i in s.validate() {
                eprintln!("error: {i}");
            }
            let line = match style.as_deref() {
                Some("line") => true,
                Some("solid") => false,
                Some(other) => bail!("unknown style `{other}` (solid or line)"),
                None => s.style == isostudy_core::Style::Line,
            };
            let st = step.saturating_sub(1);
            let svg = if line {
                use isostudy_iso::kinematics::{Interaction, Spring, pose_full};
                let asm = isostudy_iso::assembly::Assembly::of(&s);
                let rest = s.answer.as_ref().map(|a| a.rest).unwrap_or(0.12);
                let pose = pose_full(&s, &asm, st, st, f32::MAX, Spring::CALM, &Interaction { explode: rest, ..Default::default() });
                isostudy_iso::line::to_svg(&isostudy_iso::line::build(&s, st, &pose), width, height, !light)
            } else {
                isostudy_iso::svg::to_svg(&isostudy_iso::build_at_rest(&s, st), width, height, !light)
            };
            let out = out.unwrap_or_else(|| scene.with_extension(format!("step{step}.svg")));
            std::fs::write(&out, svg)?;
            println!("wrote {}", out.display());
        }
        Cmd::Export { what } => match what {
            Export::Web { subject, no_wasm, debug } => {
                let d = subject_dir(&ws, &subject)?;
                let loaded = d.load_all()?;
                let repo_root = std::env::current_dir()?;
                let r = isostudy_export::web_bundle::bundle(
                    &loaded,
                    &isostudy_export::web_bundle::WebOptions { repo_root, wasm: !no_wasm, release: !debug },
                )?;
                println!("dist: {}  sources copied: {}", r.dist.display(), r.sources_copied);
                for m in r.missing_sources {
                    println!("missing source: {m}");
                }
                println!("static notes: {}", r.dist.join("notes.html").display());
                if r.wasm_built {
                    println!("app: python3 -m http.server -d {} 8000   then open http://localhost:8000", r.dist.display());
                }
            }
            Export::Compare { items, out, old_dir, remarks, title, intro } => {
                let remarks: std::collections::HashMap<String, Vec<String>> = match remarks {
                    Some(p) => isostudy_core::read_doc(&p)?,
                    None => Default::default(),
                };
                let mut rows = Vec::new();
                let mut cache: std::collections::HashMap<String, isostudy_core::LoadedSubject> = Default::default();
                for it in &items {
                    let (subject, topic) = it.split_once('/').context("items are subject/topic-id")?;
                    let d = subject_dir(&ws, subject)?;
                    if !cache.contains_key(subject) {
                        cache.insert(subject.to_string(), d.load_all()?);
                    }
                    let loaded = &cache[subject];
                    let lt = loaded.topic(topic).with_context(|| format!("{it}: no such topic"))?;
                    let new = lt.scene.clone().with_context(|| format!("{it}: topic has no scene"))?;
                    let old_path = d.root.join(&old_dir).join(format!("{topic}.scene.json"));
                    let old = if old_path.exists() { isostudy_core::read_doc(&old_path)? } else { new.clone() };
                    let unit = loaded
                        .subject
                        .units
                        .iter()
                        .find(|u| u.topics.iter().any(|t| t.id == topic))
                        .map(|u| u.title.clone())
                        .unwrap_or_default();
                    rows.push(isostudy_export::notes::CompareItem {
                        subject: loaded.subject.title.clone(),
                        unit,
                        topic: lt.topic.title.clone(),
                        old,
                        new,
                        remarks: remarks.get(it).cloned().unwrap_or_default(),
                    });
                }
                std::fs::write(&out, isostudy_export::notes::compare_page(&title, &intro, &rows))?;
                println!("wrote {} ({} figure pairs)", out.display(), rows.len());
            }
            Export::Video { subject, route, out, hold } => {
                let d = subject_dir(&ws, &subject)?;
                let loaded = d.load_all()?;
                let r = isostudy_app::router::Route::parse(&route, Some(&subject));
                let topic = r.topic.as_deref().and_then(|t| loaded.topic(t)).context("route names no written topic")?;
                let steps = topic.scene.as_ref().map(|s| s.effective_steps().len()).context("topic has no scene")?;
                let out = out.unwrap_or_else(|| d.dist_dir().join(format!("{}.mp4", topic.topic.id)));
                let path = isostudy_export::video_fallback::render(&isostudy_export::video_fallback::VideoOptions {
                    app: std::env::current_exe()?,
                    workspace: ws.clone(),
                    subject,
                    route,
                    steps,
                    hold,
                    size: (1360, 860),
                    fps: 30,
                    out,
                })?;
                println!("wrote {}", path.display());
            }
        },
    }
    Ok(())
}

/// True when the first argument that isn't `--workspace DIR` is a subcommand or help/version.
fn wants_cli(args: &[String]) -> bool {
    let mut i = 1;
    while i < args.len() {
        let a = args[i].as_str();
        if a == "--workspace" {
            i += 2;
            continue;
        }
        if a.starts_with("--workspace=") {
            i += 1;
            continue;
        }
        return SUBCOMMANDS.contains(&a);
    }
    false
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned()).or_else(|| {
        let prefix = format!("{name}=");
        args.iter().find_map(|a| a.strip_prefix(&prefix).map(str::to_string))
    })
}

#[cfg(feature = "gui")]
fn gui(args: &[String]) -> Result<()> {
    let launch = isostudy_app::state::Launch {
        workspace: Some(default_workspace(flag(args, "--workspace").map(PathBuf::from))),
        subject: flag(args, "--subject"),
        route: flag(args, "--route"),
        dark: if args.iter().any(|a| a == "--dark") {
            Some(true)
        } else if args.iter().any(|a| a == "--light") {
            Some(false)
        } else {
            None
        },
    };
    let _ = isostudy_app::state::LAUNCH.set(launch);
    isostudy_app::run_gui();
    Ok(())
}

#[cfg(not(feature = "gui"))]
fn gui(_: &[String]) -> Result<()> {
    let _ = flag;
    bail!("this build has no GUI (built without the `gui` feature); see `isostudy --help` for CLI commands")
}
