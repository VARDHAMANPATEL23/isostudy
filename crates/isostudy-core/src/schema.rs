//! On-disk schema for a study subject. Every type here round-trips through JSON (and RON),
//! because the files are authored by agents and humans, not by the app.
//!
//! Layout of one subject directory:
//!
//! ```text
//! <subject>/subject.json          Subject (units → topic refs)
//! <subject>/topics/<id>.json      Topic (explainer sections + citations)
//! <subject>/topics/<id>.scene.json SceneManifest (isometric figure + steps)
//! <subject>/extracted/            ingest output + PROGRESS.json
//! ```

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Schema version written into every file so later releases can migrate.
pub const SCHEMA_VERSION: u32 = 1;

fn schema_version() -> u32 {
    SCHEMA_VERSION
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Subject {
    #[serde(default = "schema_version")]
    pub schema: u32,
    /// Directory-safe id, e.g. `subject-1` or `os`.
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub exam_date: Option<String>,
    #[serde(default)]
    pub units: Vec<Unit>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Unit {
    /// e.g. `unit-1`.
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub topics: Vec<TopicRef>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TopicRef {
    /// e.g. `unit-1-topic-2`; also the topic file stem.
    pub id: String,
    pub title: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Topic {
    #[serde(default = "schema_version")]
    pub schema: u32,
    pub id: String,
    pub unit_id: String,
    pub title: String,
    /// One-paragraph plain summary shown at the top of the page.
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub sections: Vec<Section>,
    /// Short exam-revision bullets.
    #[serde(default)]
    pub key_points: Vec<String>,
    /// Likely exam questions, optionally with a model answer.
    #[serde(default)]
    pub questions: Vec<Question>,
    /// Multiple-choice self-check, answered in the app.
    #[serde(default)]
    pub quiz: Vec<QuizItem>,
    /// File name (relative to `topics/`) of the topic's scene manifest, if any.
    #[serde(default)]
    pub scene: Option<String>,
    #[serde(default)]
    pub citations: Vec<Citation>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Section {
    pub heading: String,
    /// Plain text paragraphs separated by blank lines (light Markdown allowed).
    pub body: String,
    /// Citation ids (see [`Citation::id`]) backing this section.
    #[serde(default)]
    pub cites: Vec<String>,
    /// 2-D charts of what the section describes as a graph (a curve, a trade-off, a series).
    /// Drawn flat, under the paragraphs: graphs are never turned into 3-D figures.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub charts: Vec<Chart>,
}

/// A 2-D chart: axes, up to four series, and optional notes (a marked point, a reference line).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Chart {
    pub title: String,
    /// One sentence under the chart: what to read off it.
    #[serde(default)]
    pub caption: String,
    pub x: ChartAxis,
    pub y: ChartAxis,
    pub series: Vec<ChartSeries>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<ChartNote>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ChartAxis {
    pub label: String,
    pub min: f32,
    pub max: f32,
    /// Tick positions; chosen automatically when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ticks: Vec<f32>,
    /// Text for each tick (categories, symbols); numbers when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tick_labels: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ChartSeries {
    pub name: String,
    #[serde(default)]
    pub kind: SeriesKind,
    /// `[x, y]` in axis units, in x order for lines.
    pub points: Vec<[f32; 2]>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SeriesKind {
    #[default]
    Line,
    /// Markers only (data points, samples).
    Points,
    /// Columns from the x axis's baseline (y = max(0, y.min)).
    Bars,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ChartNote {
    #[serde(default)]
    pub kind: NoteKind,
    /// The point for `point`; `[x, _]` for a vertical line, `[_, y]` for a horizontal one.
    pub at: [f32; 2],
    pub text: String,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NoteKind {
    #[default]
    Point,
    Vline,
    Hline,
}

impl Chart {
    pub fn validate(&self, at: &str) -> Vec<Issue> {
        let mut out = Vec::new();
        let bad = |m: String| Issue { at: at.to_string(), message: m };
        for (n, a) in [("x", &self.x), ("y", &self.y)] {
            if !(a.min.is_finite() && a.max.is_finite() && a.min < a.max) {
                out.push(bad(format!("{n} axis needs min < max")));
            }
            if !a.tick_labels.is_empty() && a.tick_labels.len() != a.ticks.len() {
                out.push(bad(format!("{n} axis: one tick label per tick")));
            }
        }
        if self.series.is_empty() || self.series.len() > 4 {
            out.push(bad("a chart has 1 to 4 series".into()));
        }
        for s in &self.series {
            if s.points.is_empty() || s.points.iter().flatten().any(|v| !v.is_finite()) {
                out.push(bad(format!("series `{}` needs finite points", s.name)));
            }
        }
        out
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Question {
    pub prompt: String,
    #[serde(default)]
    pub answer: Option<String>,
    #[serde(default)]
    pub marks: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct QuizItem {
    pub prompt: String,
    pub options: Vec<String>,
    /// Index into `options` of the correct one.
    pub answer: usize,
    /// Shown after answering: why the right option is right.
    #[serde(default)]
    pub explain: String,
}

/// A pointer into a local study material. Ids are deterministic (see
/// `isostudy-ingest::linker`) so re-ingesting never breaks existing topic files.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Citation {
    pub id: String,
    /// Path relative to the subject directory, e.g. `materials/unit1.pdf`.
    pub source: String,
    pub locator: Locator,
    #[serde(default)]
    pub excerpt: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(tag = "kind", content = "n", rename_all = "snake_case")]
pub enum Locator {
    /// 1-based PDF page.
    Page(u32),
    /// 1-based PPTX slide.
    Slide(u32),
    /// A whole image file.
    Image,
    /// A whole file (syllabus text, notes).
    File,
}

impl Locator {
    /// `#page=3`-style fragment used in citation links.
    pub fn fragment(&self) -> String {
        match self {
            Locator::Page(n) => format!("#page={n}"),
            Locator::Slide(n) => format!("#slide={n}"),
            Locator::Image | Locator::File => String::new(),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Isometric scenes
// ---------------------------------------------------------------------------------------------

/// An isometric figure for one topic. World units: +x right-back, +y left-back, +z up; one
/// unit is roughly one grid cell. Rendering lives in `isostudy-iso`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct SceneManifest {
    #[serde(default = "schema_version")]
    pub schema: u32,
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub camera: CameraSpec,
    pub parts: Vec<Part>,
    #[serde(default)]
    pub callouts: Vec<Callout>,
    /// Ordered explanation steps. An empty list means one step showing everything.
    #[serde(default)]
    pub steps: Vec<Step>,
    /// Sub-assemblies the figure is built from. Parts join one with `Part::module`; a module
    /// explodes away from the others and can be pulled out on its own, then re-seats exactly
    /// where it was. Parts in no module form one module each.
    #[serde(default)]
    pub modules: Vec<Module>,
    /// How the figure is drawn. `solid` (the default): shaded faces with callout labels in the
    /// figure. `line`: rounded solids as one silhouette and one crease, a single highlight
    /// stroke, flows as tracks with travelling dots, and names in a read-out beside the figure.
    #[serde(default, skip_serializing_if = "Style::is_solid")]
    pub style: Style,
    /// What the figure does under the pointer (line style). Omitted: modules lift when touched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Answer>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    #[default]
    Solid,
    Line,
}

impl Style {
    pub fn is_solid(&self) -> bool {
        *self == Style::Solid
    }
}

/// The pointer's effect on a line-style figure, and its resting composition.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Answer {
    /// `lift`: the module under the pointer rises and the others lean away, staggered by
    /// distance. `field`: every part rises with its distance to the pointer (a falloff), for
    /// figures made of many like parts (grids, terrains, feature maps).
    #[serde(default)]
    pub kind: AnswerKind,
    /// How far apart the modules rest, as a fraction of the full explode (0..=1).
    #[serde(default = "default_rest")]
    pub rest: f32,
    /// Module that carries the one bright mark at rest (where the eye starts).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<String>,
    /// Modules the guided tour visits, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tour: Vec<String>,
    /// Field reach: how high (world units) a part under the pointer rises.
    #[serde(default = "default_reach")]
    pub reach: f32,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AnswerKind {
    #[default]
    Lift,
    Field,
}

fn default_rest() -> f32 {
    0.12
}
fn default_reach() -> f32 {
    0.55
}

impl Default for Answer {
    fn default() -> Self {
        Answer { kind: AnswerKind::Lift, rest: default_rest(), mark: None, tour: vec![], reach: default_reach() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Module {
    pub id: String,
    pub title: String,
    /// What this module is, shown when it is pulled out.
    #[serde(default)]
    pub info: String,
    /// World offset at full explode; computed (radially out and up) when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explode: Option<[f32; 3]>,
    /// Stays put when the figure explodes (a base or frame everything else sits on).
    #[serde(default)]
    pub fixed: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct CameraSpec {
    /// Degrees around +z; 45 is true isometric-style.
    #[serde(default = "default_azimuth")]
    pub azimuth: f32,
    /// Degrees above the ground plane.
    #[serde(default = "default_elevation")]
    pub elevation: f32,
    /// Screen points per world unit.
    #[serde(default = "default_scale")]
    pub scale: f32,
}

fn default_azimuth() -> f32 {
    45.0
}
fn default_elevation() -> f32 {
    30.0
}
fn default_scale() -> f32 {
    24.0
}

impl Default for CameraSpec {
    fn default() -> Self {
        Self { azimuth: default_azimuth(), elevation: default_elevation(), scale: default_scale() }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Part {
    pub id: String,
    pub shape: IsoPrimitive,
    /// Palette slot (0..8) in the app's accent palette; tones are derived per face.
    #[serde(default)]
    pub color: u8,
    #[serde(default)]
    pub label: Option<String>,
    /// Module (sub-assembly) this part belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    /// A cable, pipe or arrow joining two modules: its ends follow each module, so it stretches
    /// when they separate and lies exactly as authored when they re-seat. Tubes and arrows only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<[String; 2]>,
    /// Corner radius of the footprint in the line style (world units); derived from the size
    /// when omitted. 0 keeps a sharp corner (a mark that must stay sharp).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<f32>,
    /// Line style: draw the lid whole (a slab, a tile, a frame): its front edge with the
    /// silhouette and an inset lip all round instead of one crease. Boxes and cylinders.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lid: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IsoPrimitive {
    /// Axis-aligned box from `min` with `size` (all > 0).
    Box { min: [f32; 3], size: [f32; 3] },
    /// Upright cylinder; `base` is the centre of the bottom disc.
    Cylinder {
        base: [f32; 3],
        radius: f32,
        height: f32,
        #[serde(default = "default_segments")]
        segments: u32,
    },
    /// Surface of revolution around an upright axis through `base`; `profile` is
    /// `[radius, z]` pairs bottom to top.
    Lathe {
        base: [f32; 3],
        profile: Vec<[f32; 2]>,
        #[serde(default = "default_segments")]
        segments: u32,
    },
    /// Square-section tube along a polyline (pipes, wires, signal paths).
    Tube { path: Vec<[f32; 3]>, radius: f32 },
    /// Flat arrow lying in the plane z = from.z, from → to.
    Arrow { from: [f32; 3], to: [f32; 3], #[serde(default = "default_arrow_width")] width: f32 },
    /// Lines lying on a surface, with no volume: belt slats, ruled lines, vents, grid lines,
    /// ticks (`lo`, `mid`), or dashed guides and links (`dash`).
    Marks {
        segs: Vec<[[f32; 3]; 2]>,
        #[serde(default)]
        style: MarkStyle,
    },
    /// Flat dots lying on a level surface: a dot code on a lid, a lamp, ports, a dot matrix.
    /// `tones` per dot: 0 off, 1 mid, 2 bright (default all mid).
    Dots {
        at: Vec<[f32; 3]>,
        #[serde(default = "default_dot")]
        radius: f32,
        #[serde(default)]
        tones: Vec<u8>,
        /// The plane the dots lie in: `z` (a lid, the default), `x` or `y` (a front face).
        #[serde(default)]
        face: Axis3,
    },
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Axis3 {
    X,
    Y,
    #[default]
    Z,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MarkStyle {
    /// Dim lines (slats, rules, grid).
    #[default]
    Lo,
    /// The ordinary stroke (an axis, a hinge line).
    Mid,
    /// A dashed guide or link.
    Dash,
}

fn default_dot() -> f32 {
    0.12
}

fn default_segments() -> u32 {
    24
}
fn default_arrow_width() -> f32 {
    0.3
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Callout {
    pub id: String,
    /// World point the pin touches.
    pub anchor: [f32; 3],
    pub text: String,
    /// Optional part this callout describes (for highlighting).
    #[serde(default)]
    pub part: Option<String>,
    /// Where the label sits relative to its pin, in screen points before fitting
    /// (default up-right, `[28, -34]`). Negative x puts it to the left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<[f32; 2]>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Step {
    pub title: String,
    #[serde(default)]
    pub caption: String,
    /// Part ids visible in this step; empty = all parts.
    #[serde(default)]
    pub show: Vec<String>,
    /// Part ids drawn emphasised.
    #[serde(default)]
    pub highlight: Vec<String>,
    /// Callout ids visible in this step; empty = none.
    #[serde(default)]
    pub callouts: Vec<String>,
    /// Per-part world offsets, eased in by the kinematics springs (exploded views, motion).
    #[serde(default)]
    pub offsets: Vec<PartOffset>,
    /// Show the figure exploded into its modules in this step.
    #[serde(default)]
    pub explode: bool,
    /// Module pulled out (lifted clear) in this step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pull: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PartOffset {
    pub part: String,
    pub by: [f32; 3],
}

// ---------------------------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    /// Dotted path into the document, e.g. `steps[2].show[0]`.
    pub at: String,
    pub message: String,
}

impl std::fmt::Display for Issue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.at, self.message)
    }
}

fn dupes<'a>(ids: impl Iterator<Item = &'a str>, what: &str, out: &mut Vec<Issue>) {
    let mut seen = HashSet::new();
    for id in ids {
        if id.trim().is_empty() {
            out.push(Issue { at: what.into(), message: "empty id".into() });
        } else if !seen.insert(id) {
            out.push(Issue { at: what.into(), message: format!("duplicate id `{id}`") });
        }
    }
}

impl Subject {
    pub fn validate(&self) -> Vec<Issue> {
        let mut out = Vec::new();
        dupes(self.units.iter().map(|u| u.id.as_str()), "units", &mut out);
        dupes(
            self.units.iter().flat_map(|u| u.topics.iter().map(|t| t.id.as_str())),
            "units[*].topics",
            &mut out,
        );
        out
    }

    pub fn topic_refs(&self) -> impl Iterator<Item = (&Unit, &TopicRef)> {
        self.units.iter().flat_map(|u| u.topics.iter().map(move |t| (u, t)))
    }
}

impl Topic {
    pub fn validate(&self) -> Vec<Issue> {
        let mut out = Vec::new();
        dupes(self.citations.iter().map(|c| c.id.as_str()), "citations", &mut out);
        let known: HashSet<&str> = self.citations.iter().map(|c| c.id.as_str()).collect();
        for (i, s) in self.sections.iter().enumerate() {
            for (j, c) in s.cites.iter().enumerate() {
                if !known.contains(c.as_str()) {
                    out.push(Issue {
                        at: format!("sections[{i}].cites[{j}]"),
                        message: format!("unknown citation `{c}`"),
                    });
                }
            }
            for (j, c) in s.charts.iter().enumerate() {
                out.extend(c.validate(&format!("sections[{i}].charts[{j}]")));
            }
        }
        if self.title.trim().is_empty() {
            out.push(Issue { at: "title".into(), message: "empty title".into() });
        }
        for (i, q) in self.quiz.iter().enumerate() {
            if q.options.len() < 2 || q.answer >= q.options.len() {
                out.push(Issue { at: format!("quiz[{i}]"), message: "needs >= 2 options and answer < options.len()".into() });
            }
        }
        out
    }
}

impl SceneManifest {
    pub fn validate(&self) -> Vec<Issue> {
        let mut out = Vec::new();
        dupes(self.parts.iter().map(|p| p.id.as_str()), "parts", &mut out);
        dupes(self.callouts.iter().map(|c| c.id.as_str()), "callouts", &mut out);
        let parts: HashSet<&str> = self.parts.iter().map(|p| p.id.as_str()).collect();
        let callouts: HashSet<&str> = self.callouts.iter().map(|c| c.id.as_str()).collect();

        for (i, p) in self.parts.iter().enumerate() {
            let at = format!("parts[{i}] `{}`", p.id);
            let bad = |m: &str| Issue { at: at.clone(), message: m.to_string() };
            match &p.shape {
                IsoPrimitive::Box { size, .. } if size.iter().any(|v| *v <= 0.0) => {
                    out.push(bad("box size must be > 0 on every axis"))
                }
                IsoPrimitive::Cylinder { radius, height, segments, .. }
                    if *radius <= 0.0 || *height <= 0.0 || *segments < 3 =>
                {
                    out.push(bad("cylinder needs radius > 0, height > 0, segments >= 3"))
                }
                IsoPrimitive::Lathe { profile, segments, .. }
                    if profile.len() < 2 || *segments < 3 || profile.iter().any(|p| p[0] < 0.0) =>
                {
                    out.push(bad("lathe needs >= 2 profile points with radius >= 0, segments >= 3"))
                }
                IsoPrimitive::Tube { path, radius } if path.len() < 2 || *radius <= 0.0 => {
                    out.push(bad("tube needs >= 2 path points and radius > 0"))
                }
                IsoPrimitive::Arrow { from, to, width }
                    if *width <= 0.0 || from == to || (from[2] - to[2]).abs() > f32::EPSILON =>
                {
                    out.push(bad("arrow needs width > 0, distinct ends, and a level shaft (from.z == to.z)"))
                }
                IsoPrimitive::Marks { segs, .. } if segs.is_empty() || segs.iter().flatten().flatten().any(|v| !v.is_finite()) => {
                    out.push(bad("marks need at least one finite segment"))
                }
                IsoPrimitive::Dots { at, radius, tones, .. } if at.is_empty() || *radius <= 0.0 || (!tones.is_empty() && tones.len() != at.len()) || tones.iter().any(|t| *t > 2) => {
                    out.push(bad("dots need points, radius > 0, and 0..=2 tones (none, or one per dot)"))
                }
                _ => {}
            }
            if p.lid && !matches!(p.shape, IsoPrimitive::Box { .. } | IsoPrimitive::Cylinder { .. }) {
                out.push(bad("lid applies to boxes and cylinders"));
            }
            if p.color > 7 {
                out.push(bad("color must be a palette slot 0..=7"));
            }
        }
        dupes(self.modules.iter().map(|m| m.id.as_str()), "modules", &mut out);
        let modules: HashSet<&str> = self.modules.iter().map(|m| m.id.as_str()).collect();
        for (i, p) in self.parts.iter().enumerate() {
            let at = format!("parts[{i}] `{}`", p.id);
            if let Some(m) = &p.module
                && !modules.contains(m.as_str())
            {
                out.push(Issue { at: at.clone(), message: format!("unknown module `{m}`") });
            }
            if let Some([a, b]) = &p.link {
                for m in [a, b] {
                    if !modules.contains(m.as_str()) {
                        out.push(Issue { at: at.clone(), message: format!("link to unknown module `{m}`") });
                    }
                }
                if p.module.is_some() {
                    out.push(Issue { at: at.clone(), message: "a link belongs to no module (remove `module`)".into() });
                }
                if !matches!(p.shape, IsoPrimitive::Tube { .. } | IsoPrimitive::Arrow { .. }) {
                    out.push(Issue { at: at.clone(), message: "only tubes and arrows can link modules".into() });
                }
            }
        }
        if let Some(a) = &self.answer {
            for (j, m) in a.mark.iter().chain(a.tour.iter()).enumerate() {
                if !modules.contains(m.as_str()) {
                    out.push(Issue { at: format!("answer[{j}]"), message: format!("unknown module `{m}`") });
                }
            }
            if !(0.0..=1.0).contains(&a.rest) {
                out.push(Issue { at: "answer.rest".into(), message: "rest must be within 0..=1".into() });
            }
        }
        for (i, c) in self.callouts.iter().enumerate() {
            if let Some(part) = &c.part
                && !parts.contains(part.as_str())
            {
                out.push(Issue { at: format!("callouts[{i}].part"), message: format!("unknown part `{part}`") });
            }
        }
        for (i, s) in self.steps.iter().enumerate() {
            let check = |list: &Vec<String>, field: &str, set: &HashSet<&str>, out: &mut Vec<Issue>| {
                for (j, id) in list.iter().enumerate() {
                    if !set.contains(id.as_str()) {
                        out.push(Issue { at: format!("steps[{i}].{field}[{j}]"), message: format!("unknown id `{id}`") });
                    }
                }
            };
            check(&s.show, "show", &parts, &mut out);
            check(&s.highlight, "highlight", &parts, &mut out);
            check(&s.callouts, "callouts", &callouts, &mut out);
            let offs: Vec<String> = s.offsets.iter().map(|o| o.part.clone()).collect();
            check(&offs, "offsets", &parts, &mut out);
            if let Some(m) = &s.pull
                && !modules.contains(m.as_str())
            {
                out.push(Issue { at: format!("steps[{i}].pull"), message: format!("unknown module `{m}`") });
            }
        }
        out
    }

    /// The step list the viewer walks: the authored steps, or one implicit "Overview" step.
    pub fn effective_steps(&self) -> Vec<Step> {
        if self.steps.is_empty() {
            vec![Step {
                title: "Overview".into(),
                caption: String::new(),
                show: vec![],
                highlight: vec![],
                callouts: self.callouts.iter().map(|c| c.id.clone()).collect(),
                offsets: vec![],
                explode: false,
                pull: None,
            }]
        } else {
            self.steps.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> SceneManifest {
        serde_json::from_str(
            r#"{
              "id": "s", "title": "S",
              "parts": [
                {"id": "base", "shape": {"kind": "box", "min": [0,0,0], "size": [4,4,1]}},
                {"id": "drum", "shape": {"kind": "cylinder", "base": [2,2,1], "radius": 1, "height": 2}}
              ],
              "callouts": [{"id": "c1", "anchor": [2,2,3], "text": "Drum", "part": "drum"}],
              "steps": [{"title": "One", "show": ["base"], "callouts": ["c1"]},
                        {"title": "Two", "highlight": ["nope"]}]
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn defaults_fill_in_and_bad_refs_are_reported() {
        let s = scene();
        assert_eq!(s.camera, CameraSpec::default());
        let issues = s.validate();
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert!(issues[0].message.contains("nope"));
    }

    #[test]
    fn locators_serialize_tagged() {
        let j = serde_json::to_string(&Locator::Page(3)).unwrap();
        assert_eq!(j, r#"{"kind":"page","n":3}"#);
        assert_eq!(Locator::Slide(2).fragment(), "#slide=2");
    }
}
