//! `isostudy-iso`: turns a [`SceneManifest`] into a flat, depth-sorted [`DrawList`] that any
//! 2D backend can paint — the Rune GPU canvas in `isostudy-app`, or [`svg::to_svg`] for quick
//! headless checks. Pure math, no rendering dependencies.

pub mod assembly;
pub mod chart;
pub mod audit;
pub mod kinematics;
pub mod line;
pub mod palette;
pub mod primitives;
pub mod projection;
pub mod svg;

use isostudy_core::SceneManifest;
use kinematics::Pose;
use primitives::{Solid, solid_of};
use projection::{Camera, P2, dot};

/// Face tone, brightest first (the kit's `hi | mid | lo | faint`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tone {
    Hi = 0,
    Mid = 1,
    Lo = 2,
    Faint = 3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrawPoly {
    /// Index into `scene.parts`.
    pub part: usize,
    pub points: Vec<P2>,
    pub tone: Tone,
    pub color: u8,
    pub highlighted: bool,
    /// Other parts are highlighted: backends mix this face toward the background
    /// ([`palette::dimmed`]) and keep it opaque, so dimmed solids still occlude correctly.
    pub dimmed: bool,
    /// 0..=1; below 1 only while a part fades in or out between steps.
    pub opacity: f32,
    pub depth: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DrawLabel {
    pub id: String,
    pub anchor: P2,
    pub at: P2,
    pub text: String,
    /// World anchor including the part's pose offset (for the occlusion audit).
    pub world: [f32; 3],
    /// Index of the part the callout describes, if any.
    pub part: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn intersects(&self, o: &Rect) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
    pub fn union(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Rect { x, y, w: (self.x + self.w).max(o.x + o.w) - x, h: (self.y + self.h).max(o.y + o.h) - y }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawList {
    /// Back to front.
    pub polys: Vec<DrawPoly>,
    pub labels: Vec<DrawLabel>,
    /// Screen bounds of polys and label boxes together.
    pub bounds: Option<Rect>,
}

/// Approximate label box (13 pt UI text): what the audit and the backends lay out with.
pub fn label_rect(l: &DrawLabel) -> Rect {
    let w = l.text.chars().count() as f32 * 6.6 + 12.0;
    Rect { x: l.at[0], y: l.at[1] - 11.0, w, h: 22.0 }
}

/// Where a label sits relative to its anchor, in screen points (up and to the right, as in
/// the kit's callout leaders).
pub const LABEL_OFFSET: P2 = [28.0, -34.0];

fn tone_of(n: [f32; 3]) -> Tone {
    // Light from above, slightly from the viewer's left: top faces brightest.
    let l = projection::norm([-0.35, 0.25, 1.0]);
    let b = dot(n, l);
    if b > 0.75 {
        Tone::Hi
    } else if b > 0.2 {
        Tone::Mid
    } else if b > -0.3 {
        Tone::Lo
    } else {
        Tone::Faint
    }
}

/// Builds the draw list for `step` (index into `effective_steps`) in `pose`.
pub fn build(scene: &SceneManifest, step: usize, pose: &Pose) -> DrawList {
    let cam = Camera::new(scene.camera);
    let view = cam.toward_viewer();
    let steps = scene.effective_steps();
    let st = &steps[step.min(steps.len() - 1)];

    // Solids in posed position, with a sort key per part.
    let parts: Vec<(usize, Solid, f32)> = scene
        .parts
        .iter()
        .enumerate()
        .filter(|(_, p)| pose.opacity.get(&p.id).copied().unwrap_or(1.0) > 0.001)
        .map(|(i, p)| {
            let mut s = match pose.links.get(&p.id) {
                Some(&(a, b)) => solid_of(&stretch(&p.shape, a, b)),
                None => solid_of(&p.shape),
            };
            if let Some(off) = pose.offsets.get(&p.id) {
                s = s.translated(*off);
            }
            let key = cam.depth(s.bounds.center());
            (i, s, key)
        })
        .collect();
    let order = paint_order(&parts.iter().map(|(_, s, d)| (s.bounds, *d)).collect::<Vec<_>>(), view);
    let mut slots: Vec<Option<(usize, Solid, f32)>> = parts.into_iter().map(Some).collect();
    let parts: Vec<(usize, Solid, f32)> = order.into_iter().filter_map(|k| slots[k].take()).collect();

    let mut list = DrawList::default();
    for (i, solid, _) in parts {
        let part = &scene.parts[i];
        let (highlighted, dim) = match &pose.focus {
            Some(f) => (f.contains(&part.id), !f.contains(&part.id)),
            None => {
                let h = st.highlight.iter().any(|h| h == &part.id);
                (h, !st.highlight.is_empty() && !h)
            }
        };
        let highlighted = highlighted || pose.hover.contains(&part.id);
        let opacity = pose.opacity.get(&part.id).copied().unwrap_or(1.0);
        let mut faces: Vec<_> = solid
            .faces
            .iter()
            .filter(|f| f.two_sided || dot(f.normal, view) > 1e-4)
            .map(|f| {
                let c = f.pts.iter().fold([0.0; 3], |a, p| projection::add(a, *p));
                let c = projection::scale(c, 1.0 / f.pts.len() as f32);
                (f, cam.depth(c))
            })
            .collect();
        if !solid.convex {
            faces.sort_by(|a, b| a.1.total_cmp(&b.1));
        }
        for (f, depth) in faces {
            let n = if f.two_sided && dot(f.normal, view) < 0.0 { projection::scale(f.normal, -1.0) } else { f.normal };
            list.polys.push(DrawPoly {
                part: i,
                points: f.pts.iter().map(|p| cam.project(*p)).collect(),
                tone: tone_of(n),
                color: part.color,
                highlighted,
                dimmed: dim,
                opacity,
                depth,
            });
        }
    }

    // Labels: an authored offset wins; otherwise try sides around the pin (leaning away from
    // the figure's centre) and take the first that overlaps no placed label or pin.
    let centre_x = {
        let xs: Vec<f32> = list.polys.iter().flat_map(|p| p.points.iter().map(|q| q[0])).collect();
        if xs.is_empty() { 0.0 } else { (xs.iter().cloned().fold(f32::INFINITY, f32::min) + xs.iter().cloned().fold(f32::NEG_INFINITY, f32::max)) / 2.0 }
    };
    let anchors: Vec<P2> = scene
        .callouts
        .iter()
        .filter(|c| st.callouts.iter().any(|id| id == &c.id))
        .map(|c| {
            let off = c.part.as_ref().and_then(|p| pose.offsets.get(p)).copied().unwrap_or([0.0; 3]);
            cam.project(projection::add(c.anchor, off))
        })
        .collect();
    let mut placed: Vec<Rect> = Vec::new();
    for c in scene.callouts.iter().filter(|c| st.callouts.iter().any(|id| id == &c.id)) {
        let off = c.part.as_ref().and_then(|p| pose.offsets.get(p)).copied().unwrap_or([0.0; 3]);
        let world = projection::add(c.anchor, off);
        let a = cam.project(world);
        let mut label = DrawLabel {
            id: c.id.clone(),
            anchor: a,
            at: a,
            text: c.text.clone(),
            world,
            part: c.part.as_ref().and_then(|id| scene.parts.iter().position(|p| &p.id == id)),
        };
        let w = label_rect(&label).w;
        let place = |o: P2| [a[0] + if o[0] < 0.0 { o[0] - w } else { o[0] }, a[1] + o[1]];
        label.at = match c.offset {
            Some(o) => place(o),
            None => {
                let right = a[0] >= centre_x;
                let side = |o: P2| if right { o } else { [-o[0], o[1]] };
                let candidates = [[28.0, -34.0], [28.0, 30.0], [-28.0, -34.0], [-28.0, 30.0], [40.0, -66.0], [-40.0, -66.0], [48.0, 0.0], [-48.0, 0.0], [40.0, 62.0], [-40.0, 62.0]];
                let free = |at: P2| {
                    let r = label_rect(&DrawLabel { at, ..label.clone() });
                    !placed.iter().any(|p| p.intersects(&r))
                        && !anchors.iter().any(|q| q[0] > r.x - 4.0 && q[0] < r.x + r.w + 4.0 && q[1] > r.y - 4.0 && q[1] < r.y + r.h + 4.0)
                };
                candidates.iter().map(|o| place(side(*o))).find(|at| free(*at)).unwrap_or_else(|| place(side(LABEL_OFFSET)))
            }
        };
        placed.push(label_rect(&label));
        list.labels.push(label);
    }

    let mut bounds: Option<Rect> = None;
    let mut grow = |r: Rect| bounds = Some(bounds.map_or(r, |b| b.union(&r)));
    for p in &list.polys {
        for q in &p.points {
            grow(Rect { x: q[0], y: q[1], w: 0.0, h: 0.0 });
        }
    }
    for l in &list.labels {
        grow(label_rect(l));
    }
    list.bounds = bounds;
    list
}

/// Even-odd point-in-polygon test.
pub fn inside(p: P2, poly: &[P2]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let mut odd = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            odd = !odd;
        }
        j = i;
    }
    odd
}

/// The part drawn on top at viewer point `p` (in the fitted frame), if any.
pub fn hit(list: &DrawList, fit: &Fit, p: P2) -> Option<usize> {
    let q = [(p[0] - fit.dx) / fit.scale, (p[1] - fit.dy) / fit.scale];
    list.polys.iter().rev().find(|poly| poly.opacity > 0.5 && inside(q, &poly.points)).map(|poly| poly.part)
}

/// A link's shape with its two ends moved by `a` and `b` (tube points in between move in
/// proportion to their distance along the path).
pub(crate) fn stretch(shape: &isostudy_core::IsoPrimitive, a: [f32; 3], b: [f32; 3]) -> isostudy_core::IsoPrimitive {
    use isostudy_core::IsoPrimitive as P;
    let lerp = |t: f32| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
    match shape {
        P::Tube { path, radius } => {
            let seg: Vec<f32> = path.windows(2).map(|w| projection::dot(projection::sub(w[1], w[0]), projection::sub(w[1], w[0])).sqrt()).collect();
            let total: f32 = seg.iter().sum::<f32>().max(1e-6);
            let mut run = 0.0;
            let path = path
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    if i > 0 {
                        run += seg[i - 1];
                    }
                    projection::add(*p, lerp(run / total))
                })
                .collect();
            P::Tube { path, radius: *radius }
        }
        P::Arrow { from, to, width } => P::Arrow { from: projection::add(*from, a), to: projection::add(*to, b), width: *width },
        other => other.clone(),
    }
}

/// Screen bounds covering every step assembled and exploded, and each module pulled out, so a
/// viewer can fix its framing once and nothing jumps or leaves the frame while parts move.
pub fn frame_bounds(scene: &SceneManifest) -> Option<Rect> {
    use kinematics::{Interaction, Spring, pose_full};
    let asm = assembly::Assembly::of(scene);
    let mut out: Option<Rect> = None;
    let mut add = |l: DrawList| {
        if let Some(b) = l.bounds {
            out = Some(out.map_or(b, |o| o.union(&b)));
        }
    };
    for st in 0..scene.effective_steps().len() {
        for explode in [0.0, 1.0] {
            let ix = Interaction { explode, ..Default::default() };
            add(build(scene, st, &pose_full(scene, &asm, st, st, f32::MAX, Spring::CALM, &ix)));
        }
    }
    for m in 0..asm.modules.len() {
        if asm.modules[m].fixed {
            continue;
        }
        let ix = Interaction { pulls: vec![(m, 1.0)], ..Default::default() };
        add(build(scene, 0, &pose_full(scene, &asm, 0, 0, f32::MAX, Spring::CALM, &ix)));
    }
    out
}

/// Whether box `a` is wholly behind box `b` for a viewer looking along `-view`: separated on
/// some axis the view isn't edge-on to, with `a` on the far side. `None` if they interpenetrate
/// (no separating axis), which `audit` reports.
fn behind(a: &primitives::Aabb, b: &primitives::Aabb, view: [f32; 3]) -> Option<bool> {
    const EPS: f32 = 1e-4;
    for k in 0..3 {
        if view[k].abs() < 1e-4 {
            continue;
        }
        let far_side = |p: &primitives::Aabb, q: &primitives::Aabb| p.max[k] <= q.min[k] + EPS;
        if far_side(a, b) {
            return Some(view[k] > 0.0);
        }
        if far_side(b, a) {
            return Some(view[k] < 0.0);
        }
    }
    None
}

/// Back-to-front order of parts: a topological sort of the "is behind" relation between
/// bounding boxes (exact for separable boxes, e.g. a part resting on a large slab, where
/// centre-depth sorting fails), choosing the farthest centre among ready parts; cycles and
/// interpenetrating pairs fall back to centre depth.
pub(crate) fn paint_order(items: &[(primitives::Aabb, f32)], view: [f32; 3]) -> Vec<usize> {
    let n = items.len();
    let mut before: Vec<Vec<usize>> = vec![vec![]; n]; // before[b] = parts that must precede b
    for a in 0..n {
        for b in a + 1..n {
            match behind(&items[a].0, &items[b].0, view) {
                Some(true) => before[b].push(a),
                Some(false) => before[a].push(b),
                None => {}
            }
        }
    }
    let mut done = vec![false; n];
    let mut out = Vec::with_capacity(n);
    while out.len() < n {
        let ready = (0..n).filter(|&i| !done[i] && before[i].iter().all(|&j| done[j]));
        let pick = ready
            .min_by(|&i, &j| items[i].1.total_cmp(&items[j].1))
            // A cycle: break it at the part with the fewest parts still due before it, then the
            // farthest, so one bad pair doesn't drag a whole chain out of order.
            .or_else(|| {
                let unmet = |i: usize| before[i].iter().filter(|&&j| !done[j]).count();
                (0..n).filter(|&i| !done[i]).min_by(|&i, &j| unmet(i).cmp(&unmet(j)).then(items[i].1.total_cmp(&items[j].1)))
            })
            .expect("a part remains");
        done[pick] = true;
        out.push(pick);
    }
    out
}

/// Resting draw list for a step (no transition in progress).
pub fn build_at_rest(scene: &SceneManifest, step: usize) -> DrawList {
    let pose = kinematics::pose(scene, step, step, f32::MAX, kinematics::Spring::CALM);
    build(scene, step, &pose)
}

/// Uniform transform that fits `bounds` into a `w × h` box with `pad` points of margin.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub scale: f32,
    pub dx: f32,
    pub dy: f32,
    /// Canvas size the fit targets.
    pub w: f32,
    pub h: f32,
}

impl Fit {
    pub fn new(bounds: Rect, w: f32, h: f32, pad: f32) -> Fit {
        let s = ((w - 2.0 * pad) / bounds.w.max(1.0)).min((h - 2.0 * pad) / bounds.h.max(1.0)).min(4.0);
        Fit {
            scale: s,
            dx: (w - bounds.w * s) / 2.0 - bounds.x * s,
            dy: (h - bounds.h * s) / 2.0 - bounds.y * s,
            w,
            h,
        }
    }
    pub fn apply(&self, p: P2) -> P2 {
        [p[0] * self.scale + self.dx, p[1] * self.scale + self.dy]
    }
    /// Where a label's box starts (left edge, vertical centre) on the canvas. Labels keep
    /// their size while the figure scales, so the box is kept inside the canvas; its leader
    /// line still runs to the pin.
    pub fn label(&self, l: &DrawLabel) -> P2 {
        let [x, y] = self.apply(l.at);
        let r = label_rect(l);
        [x.min(self.w - r.w - 4.0).max(4.0), y.min(self.h - r.h / 2.0 - 4.0).max(r.h / 2.0 + 4.0)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn demo() -> SceneManifest {
        serde_json::from_str(include_str!("../tests/demo.scene.json")).unwrap()
    }

    #[test]
    fn links_stretch_and_reseat_exactly() {
        use kinematics::{Interaction, Spring, pose_full};
        let s: SceneManifest = serde_json::from_str(
            r#"{ "id": "s", "title": "S",
              "modules": [ {"id": "a", "title": "A"}, {"id": "b", "title": "B"} ],
              "parts": [
                {"id": "a1", "module": "a", "shape": {"kind": "box", "min": [0,0,0], "size": [2,2,1]}},
                {"id": "b1", "module": "b", "shape": {"kind": "box", "min": [6,0,0], "size": [2,2,1]}},
                {"id": "w", "link": ["a","b"], "shape": {"kind": "tube", "path": [[2,1,0.5],[6,1,0.5]], "radius": 0.1}}
              ] }"#,
        )
        .unwrap();
        let asm = assembly::Assembly::of(&s);
        let at = |e: f32| build(&s, 0, &pose_full(&s, &asm, 0, 0, f32::MAX, Spring::CALM, &Interaction { explode: e, ..Default::default() }));
        let rest = at(0.0);
        assert_eq!(rest, build_at_rest(&s, 0), "explode 0 is the authored figure");
        let out = at(1.0);
        let wire = |l: &DrawList| l.polys.iter().filter(|p| p.part == 2).flat_map(|p| p.points.iter().map(|q| q[0])).fold(f32::NEG_INFINITY, f32::max)
            - l.polys.iter().filter(|p| p.part == 2).flat_map(|p| p.points.iter().map(|q| q[0])).fold(f32::INFINITY, f32::min);
        assert!(wire(&out) > wire(&rest) + 1.0, "the cable stretches as the modules part");
    }

    #[test]
    fn box_on_slab_draws_after_slab_and_culls_back_faces() {
        let s = demo();
        let list = build_at_rest(&s, 0);
        // A box shows exactly 3 faces from an isometric camera.
        let base_faces = list.polys.iter().filter(|p| s.parts[p.part].id == "base").count();
        assert_eq!(base_faces, 3);
        let first_cpu = list.polys.iter().position(|p| s.parts[p.part].id == "cpu").unwrap();
        let last_base = list.polys.iter().rposition(|p| s.parts[p.part].id == "base").unwrap();
        assert!(last_base < first_cpu, "the part resting on the base draws after it");
        assert!(list.bounds.is_some());
    }
}
