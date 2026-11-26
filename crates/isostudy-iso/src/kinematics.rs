//! Analytic damped springs and the step timeline. Closed-form (no integration), so any time
//! `t` can be sampled directly: a headless render at `--at 0.4` and a live window agree.
//! Same model as the anatomy kit's motion reference (`references/motion.md`).

use crate::projection::P3;
use isostudy_core::{SceneManifest, Step};
use crate::assembly::Assembly;
use crate::projection::add;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// Angular frequency ω₀ (rad/s). Higher settles faster.
    pub omega: f32,
    /// Damping ratio ζ. 1 = critically damped (no overshoot), < 1 bounces.
    pub zeta: f32,
}

impl Spring {
    /// Calm, no overshoot: the default for explanatory motion.
    pub const CALM: Spring = Spring { omega: 9.0, zeta: 1.0 };
    /// A little life; ~4% overshoot.
    pub const LIVELY: Spring = Spring { omega: 12.0, zeta: 0.72 };

    /// Displacement from target at time `t` for initial displacement `x0` and velocity `v0`.
    pub fn displacement(&self, x0: f32, v0: f32, t: f32) -> f32 {
        let (w, z) = (self.omega, self.zeta);
        if t <= 0.0 {
            return x0;
        }
        if (z - 1.0).abs() < 1e-4 {
            (x0 + (v0 + w * x0) * t) * (-w * t).exp()
        } else if z < 1.0 {
            let wd = w * (1.0 - z * z).sqrt();
            (-z * w * t).exp() * (x0 * (wd * t).cos() + (v0 + z * w * x0) / wd * (wd * t).sin())
        } else {
            let s = (z * z - 1.0).sqrt();
            let (r1, r2) = (-w * (z - s), -w * (z + s));
            let c2 = (v0 - r1 * x0) / (r2 - r1);
            let c1 = x0 - c2;
            c1 * (r1 * t).exp() + c2 * (r2 * t).exp()
        }
    }

    /// Value moving from `from` to `to`, `t` seconds after release from rest.
    pub fn value(&self, from: f32, to: f32, t: f32) -> f32 {
        to + self.displacement(from - to, 0.0, t)
    }

    /// Seconds until a unit move stays within `eps` of its target. For ζ < 1 this uses the
    /// decay envelope e^{-ζωt}/√(1-ζ²) (the oscillation itself crosses zero); for ζ ≥ 1 the
    /// motion is monotone, so the displacement is its own bound. Scanned at 1 ms.
    pub fn settle_time(&self, eps: f32) -> f32 {
        let bound = |t: f32| {
            if self.zeta < 1.0 {
                (-self.zeta * self.omega * t).exp() / (1.0 - self.zeta * self.zeta).sqrt()
            } else {
                self.displacement(1.0, 0.0, t).abs()
            }
        };
        let mut t = 0.0;
        while bound(t) > eps && t < 60.0 {
            t += 0.001;
        }
        t
    }
}

/// Part offsets and visibility for one moment of a step transition.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pose {
    pub offsets: HashMap<String, P3>,
    /// Per-part opacity 0..=1 (fading in/out when `show` changes).
    pub opacity: HashMap<String, f32>,
    /// End offsets `(from end, to end)` of link parts, which stretch between their modules.
    pub links: HashMap<String, (P3, P3)>,
    /// Parts emphasised with the others dimmed; replaces the step's `highlight` when set.
    pub focus: Option<HashSet<String>>,
    /// Parts outlined (hover) without dimming anything.
    pub hover: HashSet<String>,
}

/// What the viewer adds on top of the authored steps: an explode amount, modules being
/// pulled out (module index, 0..=1), the module in focus and the module under the pointer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Interaction {
    pub explode: f32,
    pub pulls: Vec<(usize, f32)>,
    pub focus: Option<usize>,
    pub hover: Option<usize>,
}

fn offsets_of(step: &Step) -> HashMap<&str, P3> {
    step.offsets.iter().map(|o| (o.part.as_str(), o.by)).collect()
}

fn visible(step: &Step, part: &str) -> bool {
    step.show.is_empty() || step.show.iter().any(|s| s == part)
}

/// Pose `t` seconds into the transition from step `from` to step `to` (both indices into
/// [`SceneManifest::effective_steps`]). `from == to` gives the resting pose.
pub fn pose(scene: &SceneManifest, from: usize, to: usize, t: f32, spring: Spring) -> Pose {
    pose_full(scene, &Assembly::of(scene), from, to, t, spring, &Interaction::default())
}

/// [`pose`] plus module motion: the steps' own `explode`/`pull`, and the viewer's interaction.
pub fn pose_full(
    scene: &SceneManifest,
    asm: &Assembly,
    from: usize,
    to: usize,
    t: f32,
    spring: Spring,
    ix: &Interaction,
) -> Pose {
    let steps = scene.effective_steps();
    let last = steps.len().saturating_sub(1);
    let (a, b) = (&steps[from.min(last)], &steps[to.min(last)]);
    let (oa, ob) = (offsets_of(a), offsets_of(b));
    let mut pose = Pose::default();

    // Step-driven module motion, eased like everything else.
    let flag = |x: bool| if x { 1.0 } else { 0.0 };
    let explode = spring.value(flag(a.explode), flag(b.explode), t) + ix.explode;
    let mut pulls = ix.pulls.clone();
    let pulled = |st: &Step| st.pull.as_deref().and_then(|id| asm.index(id));
    match (pulled(a), pulled(b)) {
        (Some(x), Some(y)) if x == y => pulls.push((x, 1.0)),
        (pa, pb) => {
            if let Some(x) = pa {
                pulls.push((x, spring.value(1.0, 0.0, t)));
            }
            if let Some(y) = pb {
                pulls.push((y, spring.value(0.0, 1.0, t)));
            }
        }
    }
    let module_off = asm.module_offsets(explode, &pulls);

    for (i, part) in scene.parts.iter().enumerate() {
        let id = part.id.as_str();
        let pa = oa.get(id).copied().unwrap_or([0.0; 3]);
        let pb = ob.get(id).copied().unwrap_or([0.0; 3]);
        let mut p = [0, 1, 2].map(|k| spring.value(pa[k], pb[k], t));
        if let Some(m) = asm.part_module[i] {
            p = add(p, module_off[m]);
        }
        if p != [0.0; 3] {
            pose.offsets.insert(part.id.clone(), p);
        }
        let va = if visible(a, id) { 1.0 } else { 0.0 };
        let vb = if visible(b, id) { 1.0 } else { 0.0 };
        pose.opacity.insert(part.id.clone(), Spring::CALM.value(va, vb, t).clamp(0.0, 1.0));
    }
    for &(part, ma, mb) in &asm.links {
        let (x, y) = (module_off[ma], module_off[mb]);
        if x != [0.0; 3] || y != [0.0; 3] {
            pose.links.insert(scene.parts[part].id.clone(), (x, y));
        }
    }
    let names = |m: usize| -> HashSet<String> {
        let mut set: HashSet<String> = asm.parts_of(m).iter().map(|&p| scene.parts[p].id.clone()).collect();
        set.extend(asm.links.iter().filter(|l| l.1 == m || l.2 == m).map(|l| scene.parts[l.0].id.clone()));
        set
    };
    pose.focus = ix.focus.map(names);
    if let Some(h) = ix.hover {
        pose.hover = names(h);
    }
    pose
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn springs_start_at_from_and_settle_at_to() {
        for s in [Spring::CALM, Spring::LIVELY, Spring { omega: 6.0, zeta: 1.6 }] {
            assert!((s.value(0.0, 1.0, 0.0) - 0.0).abs() < 1e-6);
            let settle = s.settle_time(1e-3);
            assert!((s.value(0.0, 1.0, settle) - 1.0).abs() < 2e-3, "{s:?} at {settle}");
        }
    }

    #[test]
    fn lively_overshoots_calm_does_not() {
        let peak = |s: Spring| (0..200).map(|i| s.value(0.0, 1.0, i as f32 / 100.0)).fold(0.0f32, f32::max);
        assert!(peak(Spring::LIVELY) > 1.01);
        assert!(peak(Spring::CALM) <= 1.0 + 1e-5);
    }
}
