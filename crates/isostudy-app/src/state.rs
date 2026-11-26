//! App state. Deliberately free of Rune types so it is unit-testable without a GPU and the
//! CLI can share it.

use crate::router::Route;
use isostudy_core::{Bundle, LoadedTopic, Progress, SubjectDir, TopicStatus};
use isostudy_iso::assembly::{Assembly, Module};
use isostudy_iso::kinematics::{Interaction, Pose, Spring, pose_full};
use isostudy_iso::{DrawList, Fit, Rect};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::OnceLock;

/// What `main` (or the wasm entry) decided before the GUI starts. `AppSpec::init` is a plain
/// `fn() -> State`, so launch options travel through this static.
#[derive(Clone, Debug, Default)]
pub struct Launch {
    pub workspace: Option<PathBuf>,
    pub subject: Option<String>,
    pub route: Option<String>,
    pub dark: Option<bool>,
}

pub static LAUNCH: OnceLock<Launch> = OnceLock::new();

/// Bundle compiled in by `build.rs` (`null` unless building the web export).
pub const EMBEDDED_BUNDLE: &str = include_str!(concat!(env!("OUT_DIR"), "/bundle.json"));

#[derive(Clone, Debug)]
pub struct SubjectEntry {
    pub id: String,
    /// On-disk directory (None in the web bundle).
    pub root: Option<PathBuf>,
    pub bundle: Option<Bundle>,
    /// Why the subject couldn't load (e.g. not ingested yet).
    pub error: Option<String>,
    /// Validation issues, shown on the dashboard.
    pub issues: Vec<String>,
}

impl SubjectEntry {
    pub fn title(&self) -> &str {
        self.bundle.as_ref().map(|b| b.subject.title.as_str()).unwrap_or(&self.id)
    }

    pub fn load(dir: &SubjectDir) -> Self {
        let id = dir.id();
        match dir.load_all() {
            Ok(mut l) => {
                let ids: Vec<String> = l.subject.topic_refs().map(|(_, t)| t.id.clone()).collect();
                l.progress.sync_topics(ids.iter().map(String::as_str));
                let issues = l.validate();
                Self { id, root: Some(dir.root.clone()), bundle: Some(l.bundle()), error: None, issues }
            }
            Err(e) => {
                let msg = if dir.subject_file().exists() {
                    e.to_string()
                } else {
                    "No subject.json yet: add a syllabus and run `isostudy ingest`.".to_string()
                };
                Self { id, root: Some(dir.root.clone()), bundle: None, error: Some(msg), issues: vec![] }
            }
        }
    }
}

/// How long a step transition is considered "moving" (keeps frames coming).
const SETTLE: f64 = 1.2;

#[derive(Clone, Debug)]
pub struct State {
    pub subjects: Vec<SubjectEntry>,
    pub workspace: Option<PathBuf>,
    pub route: Route,
    /// Theme override; None follows the system.
    pub dark: Option<bool>,
    pub sidebar_open: bool,
    pub cite_pane_open: bool,
    pub collapsed_units: HashSet<String>,
    pub selected_cite: Option<String>,
    /// Scene step shown, the step it is moving from, and when that move began (app clock).
    pub step: usize,
    pub from_step: usize,
    pub step_t0: f64,
    /// A step changed in a handler; the next frame's clock stamps `step_t0` (handlers run
    /// between frames, when `clock` may be stale after the app sat idle).
    pub step_pending: bool,
    pub clock: f64,
    pub status: Option<String>,
    /// Full extracted text of `selected_cite`, loaded when it is selected (native only).
    pub cite_text: Option<String>,
    /// Practice questions whose model answer is shown.
    pub revealed: HashSet<usize>,
    /// Quiz item → option picked.
    pub picks: HashMap<usize, usize>,
    /// Scene autoplay: advance a step every `AUTOPLAY_HOLD` seconds once the move settles.
    pub autoplay: bool,
    /// The open topic's figure (assembly and framing).
    pub figure: Option<Figure>,
    /// Viewer explode (on top of any step's own explode).
    pub explode: Anim,
    /// Modules moving out or back in, and the one currently pulled out.
    pub pulls: Vec<(usize, Anim)>,
    pub pulled: Option<usize>,
    /// Module under the pointer, and the pointer in canvas points.
    pub hover: Option<usize>,
    pub pointer: Option<[f32; 2]>,
    /// Line style: modules lifting toward (1) or settling from (0) the pointer.
    pub lifts: Vec<(usize, Anim)>,
}

/// Size of the figure canvas in points (shared by the view and hit-testing).
pub const CANVAS_W: f32 = 680.0;
pub const CANVAS_H: f32 = 400.0;

/// What a topic's figure needs every frame, computed once when the topic opens.
#[derive(Clone, Debug)]
pub struct Figure {
    pub asm: Assembly,
    /// Framing that holds every step, exploded or not, and every pulled module.
    pub frame: Option<Rect>,
    /// Drawn in the line style (rounded solids, one highlight, read-out instead of labels).
    pub line: bool,
    /// Line style: how far apart modules rest (fraction of the full explode).
    pub rest: f32,
    /// Line style: how high a touched module lifts (world units).
    pub reach: f32,
}

/// A 0..=1 value easing between two targets on a spring. `t0` is NaN until the next frame
/// stamps it (handlers run between frames, when the clock may be stale).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anim {
    pub from: f32,
    pub to: f32,
    pub t0: f64,
}

impl Anim {
    pub const REST: Anim = Anim { from: 0.0, to: 0.0, t0: -10.0 };

    pub fn value(&self, clock: f64) -> f32 {
        if self.t0.is_nan() { self.from } else { Spring::CALM.value(self.from, self.to, (clock - self.t0).max(0.0) as f32) }
    }
    fn settled(&self, clock: f64) -> bool {
        !self.t0.is_nan() && clock - self.t0 >= SETTLE
    }
    fn toward(&self, to: f32, clock: f64) -> Anim {
        Anim { from: self.value(clock), to, t0: f64::NAN }
    }
}

/// Seconds a step rests before autoplay moves on.
pub const AUTOPLAY_HOLD: f64 = 2.6;

impl State {
    pub fn new(subjects: Vec<SubjectEntry>, workspace: Option<PathBuf>) -> Self {
        Self {
            subjects,
            workspace,
            route: Route::dashboard(),
            dark: None,
            sidebar_open: true,
            cite_pane_open: true,
            collapsed_units: HashSet::new(),
            selected_cite: None,
            step: 0,
            from_step: 0,
            step_t0: -10.0,
            step_pending: false,
            clock: 0.0,
            status: None,
            cite_text: None,
            revealed: HashSet::new(),
            picks: HashMap::new(),
            autoplay: false,
            figure: None,
            explode: Anim::REST,
            pulls: Vec::new(),
            pulled: None,
            hover: None,
            pointer: None,
            lifts: Vec::new(),
        }
    }

    /// `AppSpec::init`: the embedded bundle (web) or the workspace on disk (native).
    pub fn init() -> State {
        let launch = LAUNCH.get().cloned().unwrap_or_default();
        let embedded: Option<Bundle> = serde_json::from_str(EMBEDDED_BUNDLE).ok().flatten();
        let mut s = if let Some(b) = embedded {
            let id = b.subject.id.clone();
            State::new(vec![SubjectEntry { id, root: None, bundle: Some(b), error: None, issues: vec![] }], None)
        } else {
            let ws = launch.workspace.clone();
            let subjects = ws.as_deref().map(load_workspace).unwrap_or_default();
            State::new(subjects, ws)
        };
        s.dark = launch.dark;
        let single = (s.subjects.len() == 1).then(|| s.subjects[0].id.clone());
        let default_subject = launch.subject.clone().or(single);
        let mut route = launch.route.as_deref().map(|h| Route::parse(h, default_subject.as_deref())).unwrap_or_default();
        if route.subject.is_none() {
            route.subject = launch.subject.clone();
        }
        s.go(route);
        s
    }

    pub fn reload(&mut self) {
        if let Some(ws) = &self.workspace {
            self.subjects = load_workspace(ws);
            let r = self.route.clone();
            self.go(r);
            self.refresh_figure();
        }
    }

    pub fn single_subject(&self) -> bool {
        self.subjects.len() == 1
    }

    pub fn subject(&self) -> Option<&SubjectEntry> {
        let id = self.route.subject.as_deref()?;
        self.subjects.iter().find(|s| s.id == id)
    }

    pub fn bundle(&self) -> Option<&Bundle> {
        self.subject()?.bundle.as_ref()
    }

    pub fn topic(&self) -> Option<&LoadedTopic> {
        let b = self.bundle()?;
        let id = self.route.topic.as_deref()?;
        b.topics.iter().find(|t| t.topic.id == id)
    }

    pub fn progress(&self) -> Option<&Progress> {
        self.bundle().map(|b| &b.progress)
    }

    pub fn status_of(&self, topic: &str) -> TopicStatus {
        self.progress().and_then(|p| p.topics.get(topic)).map(|t| t.status).unwrap_or_default()
    }

    /// `(unit id, topic id, title)` in syllabus order, for the sidebar and pagination.
    pub fn topic_order(&self) -> Vec<(String, String, String)> {
        self.bundle()
            .map(|b| b.subject.topic_refs().map(|(u, t)| (u.id.clone(), t.id.clone(), t.title.clone())).collect())
            .unwrap_or_default()
    }

    /// Navigates, normalising the route (a bare subject opens its first topic).
    pub fn go(&mut self, mut route: Route) {
        if route.subject.is_some() && route.topic.is_none() {
            self.route = route.clone();
            if let Some((u, t, _)) = self.topic_order().into_iter().next() {
                route.unit = Some(u);
                route.topic = Some(t);
            }
        }
        let topic_changed = route.topic != self.route.topic || route.subject != self.route.subject;
        let step = route.step.unwrap_or(0);
        self.route = route;
        if topic_changed || self.route.step.is_some() {
            self.step = step.min(self.step_count().saturating_sub(1));
            self.from_step = self.step;
            self.step_t0 = -10.0;
            self.step_pending = false;
            self.selected_cite = None;
            self.cite_text = None;
        }
        if topic_changed {
            self.revealed.clear();
            self.picks.clear();
            self.autoplay = false;
            self.refresh_figure();
        }
    }

    /// Recomputes the cached figure for the open topic and puts it back together.
    pub fn refresh_figure(&mut self) {
        self.figure = self.topic().and_then(|t| t.scene.as_ref()).map(|scene| {
            let line = scene.style == isostudy_core::Style::Line;
            let answer = scene.answer.clone().unwrap_or_default();
            Figure {
                asm: Assembly::of(scene),
                frame: if line { isostudy_iso::line::frame_bounds(scene) } else { isostudy_iso::frame_bounds(scene) },
                line,
                rest: if line { answer.rest } else { 0.0 },
                reach: if line { answer.reach } else { 0.0 },
            }
        });
        self.explode = Anim::REST;
        self.pulls.clear();
        self.lifts.clear();
        self.pulled = None;
        self.hover = None;
        self.pointer = None;
    }

    pub fn open_subject(&mut self, id: &str) {
        self.go(Route { subject: Some(id.into()), ..Default::default() });
    }

    pub fn open_topic(&mut self, unit: &str, topic: &str) {
        let subject = self.route.subject.clone().unwrap_or_default();
        self.go(Route::topic(&subject, unit, topic));
    }

    fn neighbour(&self, delta: isize) -> Option<(String, String)> {
        let order = self.topic_order();
        let here = order.iter().position(|(_, t, _)| Some(t.as_str()) == self.route.topic.as_deref())?;
        let i = here as isize + delta;
        (0..order.len() as isize).contains(&i).then(|| (order[i as usize].0.clone(), order[i as usize].1.clone()))
    }

    pub fn has_prev_topic(&self) -> bool {
        self.neighbour(-1).is_some()
    }
    pub fn has_next_topic(&self) -> bool {
        self.neighbour(1).is_some()
    }
    pub fn prev_topic(&mut self) {
        if let Some((u, t)) = self.neighbour(-1) {
            self.open_topic(&u, &t);
        }
    }
    pub fn next_topic(&mut self) {
        if let Some((u, t)) = self.neighbour(1) {
            self.open_topic(&u, &t);
        }
    }

    pub fn step_count(&self) -> usize {
        self.topic().and_then(|t| t.scene.as_ref()).map(|s| s.effective_steps().len()).unwrap_or(0)
    }

    pub fn set_step(&mut self, step: usize) {
        let step = step.min(self.step_count().saturating_sub(1));
        if step != self.step {
            self.from_step = self.step;
            self.step = step;
            self.step_t0 = self.clock;
            self.step_pending = true;
        }
    }

    pub fn next_step(&mut self) {
        self.set_step(self.step + 1);
    }
    pub fn prev_step(&mut self) {
        self.set_step(self.step.saturating_sub(1));
    }

    pub fn animating(&self) -> bool {
        self.step_pending
            || self.clock - self.step_t0 < SETTLE
            || !self.explode.settled(self.clock)
            || self.pulls.iter().any(|(_, a)| !a.settled(self.clock))
            || self.lifts.iter().any(|(_, a)| !a.settled(self.clock))
    }

    /// Per-frame clock tick (Rune's `poll`). Returns whether anything is moving.
    pub fn tick(&mut self, now: f64) -> bool {
        self.clock = now;
        if self.step_pending {
            self.step_t0 = now;
            self.step_pending = false;
        }
        for a in std::iter::once(&mut self.explode).chain(self.pulls.iter_mut().map(|(_, a)| a)).chain(self.lifts.iter_mut().map(|(_, a)| a)) {
            if a.t0.is_nan() {
                a.t0 = now;
            }
        }
        // A module that has finished going back in is simply assembled again.
        self.pulls.retain(|(_, a)| !(a.to == 0.0 && a.settled(now)));
        self.lifts.retain(|(_, a)| !(a.to == 0.0 && a.settled(now)));
        if self.autoplay && !self.step_pending && now - self.step_t0 >= AUTOPLAY_HOLD {
            if self.step + 1 < self.step_count() {
                self.next_step();
            } else {
                self.autoplay = false;
            }
        }
        self.animating() || self.autoplay
    }

    /// Starts autoplay (from the first step if at the end) or stops it.
    pub fn toggle_autoplay(&mut self) {
        self.autoplay = !self.autoplay;
        if self.autoplay {
            if self.step + 1 >= self.step_count() {
                self.set_step(0);
            } else {
                self.step_t0 = self.clock;
                self.step_pending = true;
            }
        }
    }

    pub fn toggle_answer(&mut self, i: usize) {
        if !self.revealed.remove(&i) {
            self.revealed.insert(i);
        }
    }

    /// Records the first pick for a quiz item; later clicks don't change it until reset.
    pub fn pick(&mut self, item: usize, option: usize) {
        self.picks.entry(item).or_insert(option);
    }

    pub fn reset_quiz(&mut self) {
        self.picks.clear();
    }

    /// (correct, answered, total) for the open topic's quiz.
    pub fn quiz_score(&self) -> (usize, usize, usize) {
        let Some(t) = self.topic() else { return (0, 0, 0) };
        let correct = t.topic.quiz.iter().enumerate().filter(|(i, q)| self.picks.get(i) == Some(&q.answer)).count();
        (correct, self.picks.len(), t.topic.quiz.len())
    }

    pub fn select_cite(&mut self, id: &str) {
        if self.selected_cite.as_deref() == Some(id) {
            self.selected_cite = None;
            self.cite_text = None;
            return;
        }
        self.selected_cite = Some(id.to_string());
        self.cite_pane_open = true;
        self.cite_text = self.subject().and_then(|s| s.root.as_deref()).and_then(|root| chunk_text(root, id));
    }

    /// What the viewer has done to the figure, as values for this frame.
    pub fn interaction(&self) -> Interaction {
        let rest = self.figure.as_ref().map(|f| f.rest).unwrap_or(0.0);
        let line = self.is_line();
        Interaction {
            explode: rest + (1.0 - rest) * self.explode.value(self.clock),
            // Line style: a pulled module rises (see `pose`) instead of flying out.
            pulls: if line { vec![] } else { self.pulls.iter().map(|(m, a)| (*m, a.value(self.clock))).collect() },
            focus: self.pulled,
            hover: self.hover.filter(|h| Some(*h) != self.pulled),
        }
    }

    /// The scene's pose right now.
    pub fn pose(&self) -> Option<Pose> {
        let scene = self.topic()?.scene.as_ref()?;
        let fig = self.figure.as_ref()?;
        let t = (self.clock - self.step_t0).max(0.0) as f32;
        let mut pose = pose_full(scene, &fig.asm, self.from_step, self.step, t, Spring::CALM, &self.interaction());
        // Line style: touched modules rise (pulled ones twice as high), and their cables follow.
        let mut rises: Vec<(usize, f32)> = self.lifts.iter().map(|(m, a)| (*m, a.value(self.clock))).collect();
        if fig.line {
            rises.extend(self.pulls.iter().map(|(m, a)| (*m, isostudy_iso::line::PULL_LIFT * a.value(self.clock))));
        }
        for (m, v) in &rises {
            let z = fig.reach * v;
            if z.abs() < 1e-4 {
                continue;
            }
            for &p in fig.asm.parts_of(*m) {
                pose.offsets.entry(scene.parts[p].id.clone()).or_insert([0.0; 3])[2] += z;
            }
            for &(p, ma, mb) in &fig.asm.links {
                if ma == *m || mb == *m {
                    let e = pose.links.entry(scene.parts[p].id.clone()).or_insert(([0.0; 3], [0.0; 3]));
                    if ma == *m {
                        e.0[2] += z;
                    }
                    if mb == *m {
                        e.1[2] += z;
                    }
                }
            }
        }
        Some(pose)
    }

    /// Line style: the figure as drawn now, and its fit.
    pub fn draw_line(&self) -> Option<(isostudy_iso::line::LineList, Fit)> {
        let scene = self.topic()?.scene.as_ref()?;
        let list = isostudy_iso::line::build(scene, self.step, &self.pose()?);
        let frame = self.figure.as_ref().and_then(|f| f.frame).or(list.bounds)?;
        Some((list, Fit::new(frame, CANVAS_W, CANVAS_H, 24.0)))
    }

    pub fn is_line(&self) -> bool {
        self.figure.as_ref().is_some_and(|f| f.line)
    }

    /// The figure as drawn now, and the transform that fits it into the canvas.
    pub fn draw(&self) -> Option<(DrawList, Fit)> {
        let scene = self.topic()?.scene.as_ref()?;
        let list = isostudy_iso::build(scene, self.step, &self.pose()?);
        let frame = self.figure.as_ref().and_then(|f| f.frame).or(list.bounds)?;
        Some((list, Fit::new(frame, CANVAS_W, CANVAS_H, 24.0)))
    }

    pub fn exploded(&self) -> bool {
        self.explode.to > 0.5
    }

    pub fn toggle_explode(&mut self) {
        self.explode = self.explode.toward(if self.exploded() { 0.0 } else { 1.0 }, self.clock);
    }

    fn set_pull(&mut self, m: usize, to: f32) {
        let current = self.pulls.iter().find(|(x, _)| *x == m).map(|(_, a)| *a).unwrap_or(Anim::REST);
        let next = current.toward(to, self.clock);
        self.pulls.retain(|(x, _)| *x != m);
        self.pulls.push((m, next));
    }

    /// Pulls a module out of the figure (re-docking any other), or re-docks it if it is out.
    pub fn pull(&mut self, m: usize) {
        let movable = self.figure.as_ref().and_then(|f| f.asm.modules.get(m)).is_some_and(|x| !x.fixed);
        if !movable {
            return;
        }
        if self.pulled == Some(m) {
            self.redock();
        } else {
            self.redock();
            self.set_pull(m, 1.0);
            self.pulled = Some(m);
        }
    }

    pub fn redock(&mut self) {
        if let Some(m) = self.pulled.take() {
            self.set_pull(m, 0.0);
        }
    }

    pub fn pulled_module(&self) -> Option<&Module> {
        self.figure.as_ref()?.asm.modules.get(self.pulled?)
    }

    pub fn hovered_module(&self) -> Option<&Module> {
        self.figure.as_ref()?.asm.modules.get(self.hover?)
    }

    /// The module drawn at canvas point (x, y).
    pub fn module_at(&self, x: f32, y: f32) -> Option<usize> {
        if self.is_line() {
            // Hit-test the resting pose (nothing lifted), so a rising part can't slip out from
            // under the pointer and flicker.
            let scene = self.topic()?.scene.as_ref()?;
            let fig = self.figure.as_ref()?;
            let t = (self.clock - self.step_t0).max(0.0) as f32;
            let pose = pose_full(scene, &fig.asm, self.from_step, self.step, t, Spring::CALM, &self.interaction());
            let list = isostudy_iso::line::build(scene, self.step, &pose);
            let frame = fig.frame.or(list.bounds)?;
            let part = isostudy_iso::line::hit(&list, &Fit::new(frame, CANVAS_W, CANVAS_H, 24.0), [x, y])?;
            return fig.asm.module_of(part);
        }
        let (list, fit) = self.draw()?;
        let part = isostudy_iso::hit(&list, &fit, [x, y])?;
        self.figure.as_ref()?.asm.module_of(part)
    }

    pub fn hover_at(&mut self, x: f32, y: f32) {
        self.pointer = Some([x, y]);
        let hover = self.module_at(x, y).filter(|m| self.figure.as_ref().is_some_and(|f| !f.asm.modules[*m].fixed));
        if self.is_line() && hover != self.hover {
            let ms: Vec<usize> = self.lifts.iter().map(|(m, _)| *m).chain(hover).collect();
            for m in ms {
                let cur = self.lifts.iter().find(|(x, _)| *x == m).map(|(_, a)| *a).unwrap_or(Anim::REST);
                let next = cur.toward(if Some(m) == hover { 1.0 } else { 0.0 }, self.clock);
                self.lifts.retain(|(x, _)| *x != m);
                self.lifts.push((m, next));
            }
        }
        self.hover = hover;
    }

    /// A click on the canvas: pull out the module under the pointer, or re-dock on empty space.
    pub fn click_canvas(&mut self) {
        match self.hover {
            Some(m) => self.pull(m),
            None => self.redock(),
        }
    }

    pub fn toggle_unit(&mut self, unit: &str) {
        if !self.collapsed_units.remove(unit) {
            self.collapsed_units.insert(unit.to_string());
        }
    }
}

/// Looks a citation's full text up in `extracted/chunks/*.json` (written by ingest).
pub fn chunk_text(subject_root: &std::path::Path, citation: &str) -> Option<String> {
    let dir = subject_root.join("extracted").join("chunks");
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let Ok(text) = std::fs::read_to_string(entry.path()) else { continue };
        let Ok(chunks) = serde_json::from_str::<Vec<serde_json::Value>>(&text) else { continue };
        if let Some(c) = chunks.iter().find(|c| c["citation"] == citation) {
            return c["text"].as_str().map(str::to_string);
        }
    }
    None
}

pub fn load_workspace(ws: &std::path::Path) -> Vec<SubjectEntry> {
    isostudy_core::list_subjects(ws).iter().map(SubjectEntry::load).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> State {
        let ws = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        State::new(load_workspace(&ws), Some(ws))
    }

    #[test]
    fn demo_subject_loads_and_paginates() {
        let mut s = demo();
        let e = s.subjects.iter().find(|e| e.id == "demo-subject").expect("demo subject");
        assert!(e.error.is_none(), "{:?}", e.error);
        assert!(e.issues.is_empty(), "{:?}", e.issues);
        s.open_subject("demo-subject");
        assert_eq!(s.route.topic.as_deref(), Some("unit-1-topic-1"));
        assert_eq!(s.step_count(), 3);
        s.next_step();
        assert_eq!(s.step, 1);
        // Autoplay advances once the step has rested, then stops at the end.
        s.set_step(0);
        s.tick(10.0);
        s.toggle_autoplay();
        s.tick(10.1);
        s.tick(10.1 + AUTOPLAY_HOLD + 0.01);
        assert_eq!(s.step, 1);
        s.tick(20.0);
        s.tick(20.0 + AUTOPLAY_HOLD + 0.01);
        assert_eq!(s.step, 2);
        s.tick(30.0);
        assert!(s.autoplay, "rests on the last step first");
        s.tick(30.0 + AUTOPLAY_HOLD + 0.01);
        assert!(!s.autoplay, "then stops");

        // Explode and pull animate on springs and re-seat exactly.
        let rest = s.draw().unwrap().0;
        s.toggle_explode();
        s.tick(40.0);
        s.tick(45.0);
        assert!(s.exploded() && !s.animating());
        assert_ne!(s.draw().unwrap().0, rest);
        s.toggle_explode();
        s.tick(50.0);
        s.tick(55.0);
        assert_eq!(s.draw().unwrap().0, rest, "assembling restores the authored figure");
        let cpu = s.figure.as_ref().unwrap().asm.index("cpu").unwrap();
        s.pull(cpu);
        s.tick(60.0);
        s.tick(65.0);
        assert_eq!(s.pulled_module().unwrap().id, "cpu");
        s.pull(cpu);
        s.tick(70.0);
        s.tick(75.0);
        assert!(s.pulls.is_empty() && s.pulled.is_none());
        assert_eq!(s.draw().unwrap().0, rest, "re-docked exactly");
        s.step = 1;
        assert!(!s.has_prev_topic() && s.has_next_topic());
        s.next_topic();
        assert_eq!(s.route.topic.as_deref(), Some("unit-1-topic-2"));
        assert_eq!(s.step, 0);
        assert!(s.topic().is_none(), "topic 2 isn't written yet");
    }
}
