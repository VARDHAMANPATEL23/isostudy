//! The line style: every part drawn as a rounded solid, the way the Hairline figures are
//! drawn. A solid is the hull of two rounded rings (its base and its top), so the vertical
//! corners are never drawn; the top edge comes back as one dim crease inset from the
//! silhouette. Plates are filled with the ground colour and painted back to front, so a nearer
//! solid hides a farther one honestly. Flows (arrows) become tracks: flat tapered strips that
//! narrow toward where they go, along which the page moves dots.
//!
//! Backends get, per part, a closed silhouette and an open crease in screen points, plus the
//! centreline of tracks and tubes so they can move or re-stretch them. Nothing here colours
//! anything: the highlight is a flag, and the palette belongs to the backend.

use crate::kinematics::Pose;
use crate::primitives::solid_of;
use crate::projection::{Camera, P2, P3, add, dot, norm, sub};
use crate::{Rect, paint_order, stretch};
use isostudy_core::{IsoPrimitive, Part, SceneManifest};

/// One sample of a ring in the ground plane, with its outward normal.
#[derive(Clone, Copy, Debug)]
struct Q {
    u: f32,
    v: f32,
    nu: f32,
    nv: f32,
}

/// A rounded rectangle as a ring of samples, `n` steps per corner.
fn rrect(u0: f32, v0: f32, u1: f32, v1: f32, r: f32, n: usize) -> Vec<Q> {
    let r = r.max(0.0).min((u1 - u0) / 2.0).min((v1 - v0) / 2.0).max(1e-4);
    let mut out = Vec::with_capacity(4 * (n + 1));
    for (cu, cv, a0) in [(u1 - r, v1 - r, 0.0f32), (u0 + r, v1 - r, 90.0), (u0 + r, v0 + r, 180.0), (u1 - r, v0 + r, 270.0)] {
        for k in 0..=n {
            let a = (a0 + 90.0 * k as f32 / n as f32).to_radians();
            out.push(Q { u: cu + r * a.cos(), v: cv + r * a.sin(), nu: a.cos(), nv: a.sin() });
        }
    }
    out
}

fn circ(cu: f32, cv: f32, r: f32, n: usize) -> Vec<Q> {
    (0..n)
        .map(|k| {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            Q { u: cu + r * a.cos(), v: cv + r * a.sin(), nu: a.cos(), nv: a.sin() }
        })
        .collect()
}

/// Convex hull (monotone chain) of screen points, counter-clockwise on screen.
pub fn hull(pts: &[P2]) -> Vec<P2> {
    let mut p: Vec<P2> = pts.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5);
    if p.len() < 3 {
        return p;
    }
    let x = |o: P2, a: P2, b: P2| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut lo: Vec<P2> = Vec::new();
    for &q in &p {
        while lo.len() > 1 && x(lo[lo.len() - 2], lo[lo.len() - 1], q) <= 0.0 {
            lo.pop();
        }
        lo.push(q);
    }
    let mut up: Vec<P2> = Vec::new();
    for &q in p.iter().rev() {
        while up.len() > 1 && x(up[up.len() - 2], up[up.len() - 1], q) <= 0.0 {
            up.pop();
        }
        up.push(q);
    }
    lo.pop();
    up.pop();
    lo.extend(up);
    lo
}

/// The one cyclic run of samples that pass `keep`.
fn run(ring: &[Q], keep: impl Fn(&Q) -> bool) -> Vec<Q> {
    let n = ring.len();
    let start = (0..n).find(|&i| keep(&ring[i]) && !keep(&ring[(i + n - 1) % n]));
    match start {
        None => {
            if ring.first().is_some_and(&keep) {
                ring.to_vec()
            } else {
                vec![]
            }
        }
        Some(s) => (0..n).map(|k| ring[(s + k) % n]).take_while(&keep).collect(),
    }
}

/// How a part is drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum LineKind {
    /// A rounded solid: silhouette and crease.
    Solid,
    /// A flat strip lying on the ground from `a` to `b` (screen), narrowing toward `b`. The page
    /// moves dots from `a` to `b`; `w` is the strip's half width at `a`, in screen points.
    Track { a: P2, b: P2, w: f32 },
    /// A round tube along a screen polyline, `w` its half width in screen points.
    Tube { path: Vec<P2>, w: f32 },
    /// Lines on a surface (no fill): `style` 0 dim, 1 ordinary, 2 dashed.
    Marks { segs: Vec<[P2; 2]>, style: u8 },
    /// Flat dots: each a projected circle (closed screen ring), and a tone per dot (0 off, 1 mid, 2 bright).
    Dots { rings: Vec<Vec<P2>>, tones: Vec<u8> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct LineSolid {
    /// Index into `scene.parts`.
    pub part: usize,
    /// Closed outline, filled with the ground colour and stroked.
    pub sil: Vec<P2>,
    /// The dim inner edge: open, or for a lidded slab the closed lip ring. May be empty.
    pub crease: Vec<P2>,
    /// Open polyline drawn with the silhouette: a lidded slab's front lid edge. May be empty.
    pub edge: Vec<P2>,
    /// Drawn as a slab: the lid whole, the crease a closed lip.
    pub lid: bool,
    pub kind: LineKind,
    pub highlighted: bool,
    pub opacity: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineList {
    /// Back to front.
    pub solids: Vec<LineSolid>,
    pub bounds: Option<Rect>,
}

/// Default corner radius and crease inset for a footprint of `w × d` world units.
fn radii(part: &Part, w: f32, d: f32) -> (f32, f32) {
    let short = w.min(d);
    let r = part.round.unwrap_or((short * 0.22).clamp(0.05, 0.45));
    let b = (short * 0.14).clamp(0.04, 0.32).min(short * 0.4);
    (r, b)
}

/// One part's drawing: silhouette, crease, the slab's lid edge, and how to draw it.
pub struct Drawn {
    pub sil: Vec<P2>,
    pub crease: Vec<P2>,
    pub edge: Vec<P2>,
    pub kind: LineKind,
}

/// The geometry of one part at a world offset.
pub fn draw_part(cam: &Camera, part: &Part, shape: &IsoPrimitive, off: P3) -> Drawn {
    let (sil, crease, kind) = draw_core(cam, part, shape, off);
    let mut d = Drawn { sil, crease, edge: vec![], kind };
    if part.lid {
        // A slab: the lid's front edge joins the silhouette, and the lip is the inset ring all round.
        let view = cam.toward_viewer();
        let front = |q: &Q| q.nu * view[0] + q.nv * view[1] >= -1e-6;
        let at = |q: &Q, z: f32| cam.project([q.u + off[0], q.v + off[1], z + off[2]]);
        let (outer, inner, z1) = match shape {
            IsoPrimitive::Box { min, size } => {
                let (r, b) = radii(part, size[0], size[1]);
                let (x0, y0, x1, y1) = (min[0], min[1], min[0] + size[0], min[1] + size[1]);
                (rrect(x0, y0, x1, y1, r, 6), rrect(x0 + b, y0 + b, x1 - b, y1 - b, (r - b).max(0.02), 6), min[2] + size[2])
            }
            IsoPrimitive::Cylinder { base, radius, height, .. } => {
                let b = (radius * 0.16).clamp(0.03, 0.3).min(radius * 0.4);
                (circ(base[0], base[1], *radius, 48), circ(base[0], base[1], radius - b, 48), base[2] + height)
            }
            _ => return d,
        };
        d.edge = run(&outer, front).iter().map(|q| at(q, z1)).collect();
        let mut lip: Vec<P2> = inner.iter().map(|q| at(q, z1)).collect();
        if let Some(f) = lip.first().copied() {
            lip.push(f);
        }
        d.crease = lip;
    }
    d
}

fn draw_core(cam: &Camera, part: &Part, shape: &IsoPrimitive, off: P3) -> (Vec<P2>, Vec<P2>, LineKind) {
    let view = cam.toward_viewer();
    let front = |q: &Q| q.nu * view[0] + q.nv * view[1] >= -1e-6;
    let at = |q: &Q, z: f32| cam.project([q.u + off[0], q.v + off[1], z + off[2]]);
    let ring_at = |ring: &[Q], z: f32| ring.iter().map(|q| at(q, z)).collect::<Vec<P2>>();
    let solid = |ring: &[Q], inner: &[Q], z0: f32, z1: f32| {
        let mut pts = ring_at(ring, z1);
        pts.extend(ring_at(ring, z0));
        (hull(&pts), ring_at(&run(inner, front), z1))
    };
    match shape {
        IsoPrimitive::Box { min, size } => {
            let (r, b) = radii(part, size[0], size[1]);
            let (x0, y0, x1, y1) = (min[0], min[1], min[0] + size[0], min[1] + size[1]);
            let ring = rrect(x0, y0, x1, y1, r, 4);
            let inner = rrect(x0 + b, y0 + b, x1 - b, y1 - b, (r - b).max(0.02), 4);
            let (s, c) = solid(&ring, &inner, min[2], min[2] + size[2]);
            (s, c, LineKind::Solid)
        }
        IsoPrimitive::Cylinder { base, radius, height, .. } => {
            let b = (radius * 0.18).clamp(0.03, 0.3).min(radius * 0.45);
            let ring = circ(base[0], base[1], *radius, 48);
            let inner = circ(base[0], base[1], radius - b, 48);
            let (s, c) = solid(&ring, &inner, base[2], base[2] + height);
            (s, c, LineKind::Solid)
        }
        IsoPrimitive::Lathe { base, profile, .. } => {
            let n = 36;
            let rings: Vec<Vec<P2>> = profile.iter().map(|[r, z]| ring_at(&circ(base[0], base[1], r.max(1e-4), n), base[2] + z)).collect();
            let unit = circ(0.0, 0.0, 1.0, n);
            // Bottom: the near half of the base ring; top: the far half of the top ring.
            let near: Vec<usize> = (0..n).filter(|&k| front(&unit[k])).collect();
            let far: Vec<usize> = (0..n).filter(|&k| !front(&unit[k])).collect();
            let extreme = |ring: &[P2], right: bool| {
                *ring.iter().max_by(|a, b| if right { a[0].total_cmp(&b[0]) } else { b[0].total_cmp(&a[0]) }).unwrap()
            };
            let mut bottom: Vec<P2> = near.iter().map(|&k| rings[0][k]).collect();
            bottom.sort_by(|a, b| b[0].total_cmp(&a[0])); // right → left
            let last = rings.len() - 1;
            let mut top: Vec<P2> = if profile[last][0] > 1e-3 { far.iter().map(|&k| rings[last][k]).collect() } else { vec![rings[last][0]] };
            top.sort_by(|a, b| a[0].total_cmp(&b[0])); // left → right
            let mut sil = vec![extreme(&rings[0], true)];
            sil.extend(bottom);
            sil.push(extreme(&rings[0], false));
            sil.extend(rings[1..last].iter().map(|r| extreme(r, false)));
            sil.push(extreme(&rings[last], false));
            sil.extend(top);
            sil.push(extreme(&rings[last], true));
            sil.extend(rings[1..last].iter().rev().map(|r| extreme(r, true)));
            // The crease: the near half of the widest ring in the upper half (a shoulder, a rim).
            let half = profile.len() / 2;
            let k = (half..profile.len())
                .filter(|&i| profile[i][0] > 1e-3)
                .max_by(|&a, &b| profile[a][0].total_cmp(&profile[b][0]));
            let crease = match k {
                Some(i) => {
                    let ring = circ(base[0], base[1], profile[i][0] * 0.86, n);
                    ring_at(&run(&ring, front), base[2] + profile[i][1])
                }
                None => vec![],
            };
            (sil, crease, LineKind::Solid)
        }
        IsoPrimitive::Tube { path, radius } => {
            let pts: Vec<P2> = path.iter().map(|p| cam.project(add(*p, off))).collect();
            let w = (radius * scale_of(cam)).max(1.2);
            (tube_outline(&pts, w), vec![], LineKind::Tube { path: pts, w })
        }
        IsoPrimitive::Arrow { from, to, width } => {
            let (a, b) = (add(*from, off), add(*to, off));
            let d = norm(sub(b, a));
            let len = dot(sub(b, a), sub(b, a)).sqrt();
            let (w0, w1) = (width / 2.0, (width * 0.22).max(0.03));
            // A tapered capsule: hull of a wide disc at the tail and a narrow one at the head.
            let disc = |c: P3, r: f32| (0..24).map(move |k| {
                let t = k as f32 / 24.0 * std::f32::consts::TAU;
                [c[0] + r * t.cos(), c[1] + r * t.sin(), c[2]]
            });
            let tail = add(a, [d[0] * w0, d[1] * w0, 0.0]);
            let head = add(a, [d[0] * (len - w1), d[1] * (len - w1), 0.0]);
            let pts: Vec<P2> = disc(tail, w0).chain(disc(head, w1)).map(|p| cam.project(p)).collect();
            let k = scale_of(cam);
            (hull(&pts), vec![], LineKind::Track { a: cam.project(tail), b: cam.project(head), w: w0 * k })
        }
        IsoPrimitive::Marks { segs, style } => {
            let segs = segs.iter().map(|[a, b]| [cam.project(add(*a, off)), cam.project(add(*b, off))]).collect();
            let style = match style {
                isostudy_core::MarkStyle::Lo => 0,
                isostudy_core::MarkStyle::Mid => 1,
                isostudy_core::MarkStyle::Dash => 2,
            };
            (vec![], vec![], LineKind::Marks { segs, style })
        }
        IsoPrimitive::Dots { at, radius, tones, face } => {
            let rings = at
                .iter()
                .map(|c| {
                    (0..12)
                        .map(|i| {
                            let a = i as f32 / 12.0 * std::f32::consts::TAU;
                            let (u, v) = (radius * a.cos(), radius * a.sin());
                            let d = match face {
                                isostudy_core::Axis3::X => [0.0, u, v],
                                isostudy_core::Axis3::Y => [u, 0.0, v],
                                isostudy_core::Axis3::Z => [u, v, 0.0],
                            };
                            cam.project(add(add(*c, off), d))
                        })
                        .collect()
                })
                .collect();
            let tones = if tones.is_empty() { vec![1; at.len()] } else { tones.clone() };
            (vec![], vec![], LineKind::Dots { rings, tones })
        }
    }
}

/// Screen points per world unit along the ground (the camera's scale).
fn scale_of(cam: &Camera) -> f32 {
    let a = cam.project([0.0; 3]);
    let b = cam.project([1.0, 0.0, 0.0]);
    let c = cam.project([0.0, 1.0, 0.0]);
    ((b[0] - a[0]).hypot(b[1] - a[1])).max((c[0] - a[0]).hypot(c[1] - a[1]))
}

/// Outline of a polyline thickened to half width `w`, with round ends (screen space).
pub fn tube_outline(pts: &[P2], w: f32) -> Vec<P2> {
    if pts.len() < 2 {
        return vec![];
    }
    let normal = |a: P2, b: P2| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy).max(1e-6);
        [-dy / l, dx / l]
    };
    let n = pts.len();
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        let na = if i > 0 { normal(pts[i - 1], pts[i]) } else { normal(pts[0], pts[1]) };
        let nb = if i + 1 < n { normal(pts[i], pts[i + 1]) } else { na };
        let m = [na[0] + nb[0], na[1] + nb[1]];
        let ml = m[0].hypot(m[1]).max(1e-6);
        let m = [m[0] / ml, m[1] / ml];
        let k = (w / (m[0] * na[0] + m[1] * na[1]).max(0.35)).min(w * 2.5);
        left.push([pts[i][0] + m[0] * k, pts[i][1] + m[1] * k]);
        right.push([pts[i][0] - m[0] * k, pts[i][1] - m[1] * k]);
    }
    let cap = |c: P2, from: P2, steps: usize, out: &mut Vec<P2>| {
        let a0 = (from[1] - c[1]).atan2(from[0] - c[0]);
        for s in 1..steps {
            let a = a0 - std::f32::consts::PI * s as f32 / steps as f32;
            out.push([c[0] + w * a.cos(), c[1] + w * a.sin()]);
        }
    };
    let mut out = left.clone();
    cap(pts[n - 1], left[n - 1], 8, &mut out);
    out.extend(right.iter().rev());
    cap(pts[0], right[0], 8, &mut out);
    out
}

/// The line-style draw list for `step` in `pose` (the same poses the solid style uses).
pub fn build(scene: &SceneManifest, step: usize, pose: &Pose) -> LineList {
    let cam = Camera::new(scene.camera);
    let view = cam.toward_viewer();
    let steps = scene.effective_steps();
    let st = &steps[step.min(steps.len() - 1)];

    let parts: Vec<(usize, IsoPrimitive, P3, crate::primitives::Aabb, f32)> = scene
        .parts
        .iter()
        .enumerate()
        .filter(|(_, p)| pose.opacity.get(&p.id).copied().unwrap_or(1.0) > 0.001)
        .map(|(i, p)| {
            let shape = match pose.links.get(&p.id) {
                Some(&(a, b)) => stretch(&p.shape, a, b),
                None => p.shape.clone(),
            };
            let off = pose.offsets.get(&p.id).copied().unwrap_or([0.0; 3]);
            let b = solid_of(&shape).bounds.translate(off);
            let d = cam.depth(b.center());
            (i, shape, off, b, d)
        })
        .collect();
    let order = paint_order(&parts.iter().map(|(_, _, _, b, d)| (*b, *d)).collect::<Vec<_>>(), view);

    let mut list = LineList::default();
    for k in order {
        let (i, shape, off, _, _) = &parts[k];
        let part = &scene.parts[*i];
        // One highlight: what the pointer touches, else what is in focus, else the step's.
        let highlighted = if !pose.hover.is_empty() {
            pose.hover.contains(&part.id)
        } else {
            match &pose.focus {
                Some(f) => f.contains(&part.id),
                None => st.highlight.iter().any(|h| h == &part.id),
            }
        };
        let d = draw_part(&cam, part, shape, *off);
        list.solids.push(LineSolid {
            part: *i,
            sil: d.sil,
            crease: d.crease,
            edge: d.edge,
            lid: part.lid,
            kind: d.kind,
            highlighted,
            opacity: pose.opacity.get(&part.id).copied().unwrap_or(1.0),
        });
    }
    let mut bounds: Option<Rect> = None;
    for s in &list.solids {
        let extra: Vec<P2> = match &s.kind {
            LineKind::Marks { segs, .. } => segs.iter().flatten().copied().collect(),
            LineKind::Dots { rings, .. } => rings.iter().flatten().copied().collect(),
            _ => vec![],
        };
        for q in s.sil.iter().chain(extra.iter()) {
            let r = Rect { x: q[0], y: q[1], w: 0.0, h: 0.0 };
            bounds = Some(bounds.map_or(r, |b| b.union(&r)));
        }
    }
    list.bounds = bounds;
    list
}

/// The part whose outline holds viewer point `p` (in the fitted frame), front first.
pub fn hit(list: &LineList, fit: &crate::Fit, p: P2) -> Option<usize> {
    let q = [(p[0] - fit.dx) / fit.scale, (p[1] - fit.dy) / fit.scale];
    list.solids.iter().rev().find(|s| s.opacity > 0.5 && crate::inside(q, &s.sil)).map(|s| s.part)
}

/// Screen bounds covering every step at rest, fully exploded and resting apart, and each
/// module pulled out: a viewer fixes its framing once and nothing leaves the frame.
pub fn frame_bounds(scene: &SceneManifest) -> Option<Rect> {
    use crate::kinematics::{Interaction, Spring, pose_full};
    let asm = crate::assembly::Assembly::of(scene);
    let lift = scene.answer.clone().unwrap_or_default().reach;
    let mut out: Option<Rect> = None;
    let mut add_list = |l: LineList| {
        if let Some(b) = l.bounds {
            out = Some(out.map_or(b, |o| o.union(&b)));
        }
    };
    for st in 0..scene.effective_steps().len() {
        for explode in [0.0, 1.0] {
            let ix = Interaction { explode, ..Default::default() };
            let mut pose = pose_full(scene, &asm, st, st, f32::MAX, Spring::CALM, &ix);
            add_list(build(scene, st, &pose));
            if lift > 0.0 {
                // A pulled module rises twice the lift (line style has no far pull-out).
                for p in &scene.parts {
                    let o = pose.offsets.entry(p.id.clone()).or_insert([0.0; 3]);
                    o[2] += PULL_LIFT * lift;
                }
                add_list(build(scene, st, &pose));
            }
        }
    }
    out
}

/// How much higher than a touch a pulled-out module rises, in the line style.
pub const PULL_LIFT: f32 = 2.0;

/// Line-style SVG of a draw list, fitted into `w × h` (for headless checks and sheets).
pub fn to_svg(list: &LineList, w: f32, h: f32, dark: bool) -> String {
    use std::fmt::Write;
    let (plate, hi, edge, lo, bg) = if dark { ("#08090a", "#d0d6e0", "#5b5d64", "#29292d", "#08090a") } else { ("#ffffff", "#232327", "#a4a4ac", "#e0e0e4", "#ffffff") };
    let fit = list.bounds.map(|b| crate::Fit::new(b, w, h, 20.0));
    let mut s = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="{bg}"/><g stroke-linejoin="round" stroke-linecap="round" stroke-width="1.1">"#);
    let Some(fit) = fit else { return s + "</g></svg>" };
    let d = |pts: &[P2], close: bool| {
        let mut out = String::new();
        for (i, p) in pts.iter().enumerate() {
            let q = fit.apply(*p);
            let _ = write!(out, "{}{:.1} {:.1}", if i == 0 { "M" } else { "L" }, q[0], q[1]);
        }
        if close && !out.is_empty() {
            out.push('Z');
        }
        out
    };
    for sol in &list.solids {
        let stroke = if sol.highlighted { hi } else { edge };
        match &sol.kind {
            LineKind::Marks { segs, style } => {
                let mut p = String::new();
                for sg in segs {
                    p.push_str(&d(sg, false));
                }
                let (c, dash) = match style { 0 => (lo, ""), 1 => (edge, ""), _ => (edge, r#" stroke-dasharray="1 3""#) };
                let _ = write!(s, r#"<path d="{p}" fill="none" stroke="{}"{dash} opacity="{:.2}"/>"#, if sol.highlighted { hi } else { c }, sol.opacity);
                continue;
            }
            LineKind::Dots { rings, tones } => {
                for (r, t) in rings.iter().zip(tones) {
                    let col = match t { 0 => lo, 1 => edge, _ => hi };
                    let _ = write!(s, r#"<path d="{}" fill="{col}" stroke="none"/>"#, d(r, true));
                }
                continue;
            }
            _ => {}
        }
        let _ = write!(s, r#"<g opacity="{:.2}"><path d="{}{}" fill="{plate}" stroke="{stroke}"/>"#, sol.opacity, d(&sol.sil, true), d(&sol.edge, false));
        if !sol.crease.is_empty() {
            let _ = write!(s, r#"<path d="{}" fill="none" stroke="{lo}"/>"#, d(&sol.crease, false));
        }
        if let LineKind::Track { a, b, .. } = &sol.kind {
            for t in [0.2f32, 0.5, 0.8] {
                let p = fit.apply([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
                let _ = write!(s, r#"<circle cx="{:.1}" cy="{:.1}" r="1.8" fill="{}" stroke="none"/>"#, p[0], p[1], if sol.highlighted { hi } else { edge });
            }
        }
        s.push_str("</g>");
    }
    s + "</g></svg>"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build_at_rest;

    #[test]
    fn every_part_gets_a_closed_silhouette_and_boxes_a_crease() {
        let scene = crate::tests::demo();
        let pose = crate::kinematics::pose(&scene, 0, 0, f32::MAX, crate::kinematics::Spring::CALM);
        let list = build(&scene, 0, &pose);
        assert_eq!(list.solids.len(), build_at_rest(&scene, 0).polys.iter().map(|p| p.part).collect::<std::collections::HashSet<_>>().len());
        for s in &list.solids {
            assert!(s.sil.len() >= 3, "part {} has an outline", scene.parts[s.part].id);
            if matches!(scene.parts[s.part].shape, IsoPrimitive::Box { .. }) {
                assert!(s.crease.len() >= 2, "a box shows one crease");
            }
        }
        assert!(list.bounds.is_some());
        let svg = to_svg(&list, 400.0, 320.0, true);
        assert!(svg.contains("<path") && !svg.contains("<text"), "no words in the figure");
    }

    #[test]
    fn hull_of_a_square_is_the_square() {
        let h = hull(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.5, 0.5]]);
        assert_eq!(h.len(), 4);
    }

    #[test]
    fn tube_outline_closes_around_its_path() {
        let o = tube_outline(&[[0.0, 0.0], [10.0, 0.0]], 2.0);
        assert!(o.iter().all(|p| p[1].abs() <= 2.01));
        assert!(o.iter().any(|p| p[0] > 11.5) && o.iter().any(|p| p[0] < -1.5), "round caps");
    }
}
