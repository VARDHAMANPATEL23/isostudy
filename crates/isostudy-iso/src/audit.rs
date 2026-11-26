//! Geometry checks an agent runs before calling a scene done (a small subset of the anatomy
//! kit's `audit.mjs`): interpenetrating parts, ambiguous painter's order, overlapping or
//! clipped labels, and degenerate faces. `isostudy validate` prints these.

use crate::kinematics::{Spring, pose};
use crate::primitives::solid_of;
use crate::projection::Camera;
use crate::{DrawList, Fit, build, label_rect};
use isostudy_core::SceneManifest;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Warn,
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub severity: Severity,
    pub step: Option<usize>,
    pub message: String,
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sev = match self.severity {
            Severity::Warn => "warn",
            Severity::Error => "error",
        };
        match self.step {
            Some(s) => write!(f, "{sev} [step {}]: {}", s + 1, self.message),
            None => write!(f, "{sev}: {}", self.message),
        }
    }
}

/// Audits every step at rest, as rendered into a `w × h` canvas.
pub fn audit(scene: &SceneManifest, w: f32, h: f32) -> Vec<Finding> {
    let mut out = Vec::new();
    let cam = Camera::new(scene.camera);
    let solids: Vec<_> = scene.parts.iter().map(|p| solid_of(&p.shape)).collect();

    for (i, s) in solids.iter().enumerate() {
        for f in &s.faces {
            let pts: Vec<_> = f.pts.iter().map(|p| cam.project(*p)).collect();
            let area: f32 = (0..pts.len())
                .map(|k| {
                    let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
                    a[0] * b[1] - b[0] * a[1]
                })
                .sum::<f32>()
                .abs()
                / 2.0;
            if !area.is_finite() {
                out.push(Finding {
                    severity: Severity::Error,
                    step: None,
                    message: format!("part `{}` has a non-finite face", scene.parts[i].id),
                });
                break;
            }
        }
    }

    let steps = scene.effective_steps();
    for (si, _) in steps.iter().enumerate() {
        let p = pose(scene, si, si, f32::MAX, Spring::CALM);
        // Interpenetration (AABB volume, so it over-reports for round parts: a warning).
        for a in 0..scene.parts.len() {
            for b in a + 1..scene.parts.len() {
                let off = |i: usize| p.offsets.get(&scene.parts[i].id).copied().unwrap_or([0.0; 3]);
                let (ba, bb) = (solids[a].bounds.translate(off(a)), solids[b].bounds.translate(off(b)));
                let v = ba.overlap_volume(&bb);
                let smaller = |x: &crate::primitives::Aabb| {
                    (0..3).map(|k| x.max[k] - x.min[k]).product::<f32>()
                };
                if v > 0.05 * smaller(&ba).min(smaller(&bb)).max(1e-6) {
                    out.push(Finding {
                        severity: Severity::Warn,
                        step: Some(si),
                        message: format!(
                            "parts `{}` and `{}` overlap in 3D (bounding boxes); painter's order may be wrong",
                            scene.parts[a].id, scene.parts[b].id
                        ),
                    });
                }
            }
        }
        // The line style writes no labels into the figure (names go to the read-out), so only
        // the solid style's callouts are checked for overlap, clipping and hidden pins.
        let line = scene.style == isostudy_core::Style::Line;
        if !line {
            let list = build(scene, si, &p);
            labels(&list, w, h, si, &mut out);
            occluded_pins(scene, &list, si, &p, &mut out);
        }
        exploded(scene, si, w, h, &mut out);
    }
    out
}

/// The exploded view must separate cleanly: no two modules may still overlap, and labels must
/// stay readable.
fn exploded(scene: &SceneManifest, step: usize, w: f32, h: f32, out: &mut Vec<Finding>) {
    use crate::assembly::Assembly;
    use crate::kinematics::{Interaction, pose_full};
    let asm = Assembly::of(scene);
    if asm.modules.iter().filter(|m| !m.fixed && !m.parts.is_empty()).count() < 2 {
        return;
    }
    let ix = Interaction { explode: 1.0, ..Default::default() };
    let p = pose_full(scene, &asm, step, step, f32::MAX, Spring::CALM, &ix);
    let offs = asm.module_offsets(1.0, &[]);
    for a in 0..asm.modules.len() {
        for b in a + 1..asm.modules.len() {
            let (ma, mb) = (&asm.modules[a], &asm.modules[b]);
            if ma.parts.is_empty() || mb.parts.is_empty() || (ma.fixed && mb.fixed) {
                continue;
            }
            let (ba, bb) = (ma.bounds.translate(offs[a]), mb.bounds.translate(offs[b]));
            let vol = |x: &crate::primitives::Aabb| (0..3).map(|k| x.max[k] - x.min[k]).product::<f32>();
            if ba.overlap_volume(&bb) > 0.05 * vol(&ba).min(vol(&bb)).max(1e-6) {
                out.push(Finding {
                    severity: Severity::Warn,
                    step: Some(step),
                    message: format!("modules `{}` and `{}` still overlap when exploded (set `explode` on one)", ma.id, mb.id),
                });
            }
        }
    }
    if scene.style == isostudy_core::Style::Line {
        return;
    }
    let before = out.len();
    labels(&build(scene, step, &p), w, h, step, out);
    for f in &mut out[before..] {
        f.message.push_str(" (exploded view)");
    }
}

fn labels(list: &DrawList, w: f32, h: f32, step: usize, out: &mut Vec<Finding>) {
    let Some(bounds) = list.bounds else { return };
    let fit = Fit::new(bounds, w, h, 24.0);
    let rects: Vec<_> = list
        .labels
        .iter()
        .map(|l| {
            let r = label_rect(l);
            let [x, y] = fit.label(l);
            crate::Rect { x, y: y - r.h / 2.0, ..r }
        })
        .collect();
    for (i, r) in rects.iter().enumerate() {
        if r.x < 0.0 || r.y < 0.0 || r.x + r.w > w || r.y + r.h > h {
            out.push(Finding {
                severity: Severity::Warn,
                step: Some(step),
                message: format!("label `{}` is clipped by the {w}×{h} canvas", list.labels[i].id),
            });
        }
        for (j, o) in rects.iter().enumerate().skip(i + 1) {
            if r.intersects(o) {
                out.push(Finding {
                    severity: Severity::Error,
                    step: Some(step),
                    message: format!("labels `{}` and `{}` overlap", list.labels[i].id, list.labels[j].id),
                });
            }
        }
    }
}

use crate::inside;

/// A callout pin hidden behind another part's face points at the wrong thing on screen.
/// Exact test: walk the view ray from the pin toward the viewer and see whether it crosses a
/// front-facing face of another part (at that face's plane, inside its outline).
fn occluded_pins(scene: &SceneManifest, list: &DrawList, step: usize, pose: &crate::kinematics::Pose, out: &mut Vec<Finding>) {
    use crate::projection::{dot, sub};
    let cam = Camera::new(scene.camera);
    let v = cam.toward_viewer();
    for l in &list.labels {
        let hit = scene.parts.iter().enumerate().find_map(|(i, part)| {
            if Some(i) == l.part || pose.opacity.get(&part.id).copied().unwrap_or(1.0) < 0.5 {
                return None;
            }
            let mut solid = solid_of(&part.shape);
            if let Some(off) = pose.offsets.get(&part.id) {
                solid = solid.translated(*off);
            }
            solid.faces.iter().any(|f| {
                let nv = dot(f.normal, v);
                if nv.abs() < 1e-5 || (!f.two_sided && nv <= 0.0) {
                    return false;
                }
                let t = dot(f.normal, sub(f.pts[0], l.world)) / nv;
                let screen: Vec<[f32; 2]> = f.pts.iter().map(|p| cam.project(*p)).collect();
                t > 0.02 && inside(l.anchor, &screen)
            })
            .then_some(i)
        });
        if let Some(b) = hit {
            out.push(Finding {
                severity: Severity::Warn,
                step: Some(step),
                message: format!("callout `{}` pin is hidden behind part `{}`", l.id, scene.parts[b].id),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_scene_is_clean_and_overlaps_are_caught() {
        let mut s: SceneManifest = serde_json::from_str(include_str!("../tests/demo.scene.json")).unwrap();
        let clean = audit(&s, 720.0, 480.0);
        assert!(clean.iter().all(|f| f.severity != Severity::Error), "{clean:#?}");

        // Two callouts on the same anchor: auto-placement separates them...
        let mut twin = s.callouts[0].clone();
        twin.id = "twin".into();
        s.callouts.push(twin);
        for st in &mut s.steps {
            st.callouts = s.callouts.iter().map(|c| c.id.clone()).collect();
        }
        assert!(!audit(&s, 720.0, 480.0).iter().any(|f| f.message.contains("overlap")));
        // ...but authored offsets are respected, so forcing both onto one spot is caught.
        for c in &mut s.callouts {
            c.offset = Some([28.0, -34.0]);
        }
        let n = s.callouts.len();
        s.callouts[n - 1].anchor = s.callouts[0].anchor;
        assert!(audit(&s, 720.0, 480.0).iter().any(|f| f.message.contains("overlap") && f.severity == Severity::Error));
    }

    #[test]
    fn pins_behind_other_parts_are_reported() {
        let mut s: SceneManifest = serde_json::from_str(include_str!("../tests/demo.scene.json")).unwrap();
        assert!(!audit(&s, 720.0, 480.0).iter().any(|f| f.message.contains("hidden")));
        // On the base between CPU and memory, behind memory from this camera.
        let bus = s.callouts.iter_mut().find(|c| c.id == "c-bus").unwrap();
        bus.anchor = [5.0, 3.0, 0.5];
        bus.part = None;
        let found = audit(&s, 720.0, 480.0);
        assert!(found.iter().any(|f| f.message.contains("`c-bus` pin is hidden behind part `memory`")), "{found:#?}");
    }
}
