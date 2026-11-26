//! Solid primitives as planar faces with outward normals. Port of the kit's `extrude`,
//! `cylinder`, `lathe.mjs` and `tube.mjs` ideas, reduced to flat-shaded polygons.

use crate::projection::{P3, add, cross, dot, norm, scale, sub};
use isostudy_core::IsoPrimitive;

#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub pts: Vec<P3>,
    /// Outward unit normal.
    pub normal: P3,
    /// Drawn whatever way it faces (flat arrows).
    pub two_sided: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: P3,
    pub max: P3,
}

impl Aabb {
    pub fn of(points: impl IntoIterator<Item = P3>) -> Self {
        let mut b = Aabb { min: [f32::INFINITY; 3], max: [f32::NEG_INFINITY; 3] };
        for p in points {
            for i in 0..3 {
                b.min[i] = b.min[i].min(p[i]);
                b.max[i] = b.max[i].max(p[i]);
            }
        }
        b
    }
    pub fn center(&self) -> P3 {
        scale(add(self.min, self.max), 0.5)
    }
    /// Overlap volume with another box (0 when merely touching).
    pub fn overlap_volume(&self, o: &Aabb) -> f32 {
        (0..3).map(|i| (self.max[i].min(o.max[i]) - self.min[i].max(o.min[i])).max(0.0)).product()
    }
    pub fn translate(&self, by: P3) -> Self {
        Aabb { min: add(self.min, by), max: add(self.max, by) }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    pub faces: Vec<Face>,
    /// Convex solids need no intra-part sorting once back faces are culled.
    pub convex: bool,
    pub bounds: Aabb,
}

impl Solid {
    fn new(faces: Vec<Face>, convex: bool) -> Self {
        let bounds = Aabb::of(faces.iter().flat_map(|f| f.pts.iter().copied()));
        Self { faces, convex, bounds }
    }

    pub fn translated(&self, by: P3) -> Self {
        let faces = self
            .faces
            .iter()
            .map(|f| Face { pts: f.pts.iter().map(|p| add(*p, by)).collect(), ..f.clone() })
            .collect();
        Self { faces, convex: self.convex, bounds: self.bounds.translate(by) }
    }
}

fn quad(a: P3, b: P3, c: P3, d: P3, normal: P3) -> Face {
    Face { pts: vec![a, b, c, d], normal, two_sided: false }
}

/// Axis-aligned box.
pub struct Box3D {
    pub min: P3,
    pub size: P3,
}

impl Box3D {
    pub fn solid(&self) -> Solid {
        let [x0, y0, z0] = self.min;
        let [x1, y1, z1] = add(self.min, self.size);
        let p = |x, y, z| [x, y, z];
        Solid::new(
            vec![
                quad(p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1), [0.0, 0.0, 1.0]),
                quad(p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), p(x1, y0, z0), [0.0, 0.0, -1.0]),
                quad(p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1), [1.0, 0.0, 0.0]),
                quad(p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1), p(x0, y1, z0), [-1.0, 0.0, 0.0]),
                quad(p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1), p(x1, y1, z0), [0.0, 1.0, 0.0]),
                quad(p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1), [0.0, -1.0, 0.0]),
            ],
            true,
        )
    }
}

/// Surface of revolution about an upright axis. `profile` is `[radius, z]` bottom to top.
pub struct Lathe3D {
    pub base: P3,
    pub profile: Vec<[f32; 2]>,
    pub segments: u32,
}

impl Lathe3D {
    pub fn solid(&self) -> Solid {
        let n = self.segments.max(3) as usize;
        let [cx, cy, cz] = self.base;
        let at = |r: f32, z: f32, j: usize| {
            let a = j as f32 / n as f32 * std::f32::consts::TAU;
            [cx + r * a.cos(), cy + r * a.sin(), cz + z]
        };
        let mut faces = Vec::new();
        for w in self.profile.windows(2) {
            let ([r0, z0], [r1, z1]) = (w[0], w[1]);
            for j in 0..n {
                let (a, b, c, d) = (at(r0, z0, j), at(r0, z0, j + 1), at(r1, z1, j + 1), at(r1, z1, j));
                // Outward normal: perpendicular to the profile slope, pointing away from the axis.
                let mid = (j as f32 + 0.5) / n as f32 * std::f32::consts::TAU;
                let radial = [mid.cos(), mid.sin(), 0.0];
                let (dr, dz) = (r1 - r0, z1 - z0);
                let normal = norm(add(scale(radial, dz), [0.0, 0.0, -dr]));
                let normal = if dz < 0.0 { scale(normal, -1.0) } else { normal };
                faces.push(quad(a, b, c, d, normal));
            }
        }
        let ring = |r: f32, z: f32| (0..n).map(|j| at(r, z, j)).collect::<Vec<_>>();
        if let Some(&[r, z]) = self.profile.first()
            && r > 0.0
        {
            let mut pts = ring(r, z);
            pts.reverse();
            faces.push(Face { pts, normal: [0.0, 0.0, -1.0], two_sided: false });
        }
        if let Some(&[r, z]) = self.profile.last()
            && r > 0.0
        {
            faces.push(Face { pts: ring(r, z), normal: [0.0, 0.0, 1.0], two_sided: false });
        }
        let monotone = self.profile.windows(2).all(|w| w[1][1] >= w[0][1]);
        let convex = monotone && self.profile.windows(3).all(|w| {
            // Radius as a function of z must be concave (bulging outward or straight).
            let ([r0, z0], [r1, z1], [r2, z2]) = (w[0], w[1], w[2]);
            (r1 - r0) * (z2 - z1) - (r2 - r1) * (z1 - z0) >= -1e-4
        });
        Solid::new(faces, convex)
    }
}

/// Upright cylinder (a two-point lathe).
pub struct Cylinder3D {
    pub base: P3,
    pub radius: f32,
    pub height: f32,
    pub segments: u32,
}

impl Cylinder3D {
    pub fn solid(&self) -> Solid {
        Lathe3D { base: self.base, profile: vec![[self.radius, 0.0], [self.radius, self.height]], segments: self.segments }
            .solid()
    }
}

/// Square-section tube along a polyline: one prism per segment plus end caps.
pub struct Tube3D {
    pub path: Vec<P3>,
    pub radius: f32,
}

impl Tube3D {
    pub fn solid(&self) -> Solid {
        let r = self.radius;
        let mut faces = Vec::new();
        for (i, w) in self.path.windows(2).enumerate() {
            let (p, q) = (w[0], w[1]);
            let d = norm(sub(q, p));
            let up = if d[2].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
            let s = norm(cross(d, up));
            let u = cross(s, d);
            let corner = |c: P3, a: f32, b: f32| add(c, add(scale(s, a * r), scale(u, b * r)));
            let signs = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
            for k in 0..4 {
                let (a0, b0) = signs[k];
                let (a1, b1) = signs[(k + 1) % 4];
                let normal = norm(add(scale(s, a0 + a1), scale(u, b0 + b1)));
                faces.push(quad(corner(p, a0, b0), corner(p, a1, b1), corner(q, a1, b1), corner(q, a0, b0), normal));
            }
            let cap = |c: P3, n: P3| {
                let mut pts: Vec<P3> = signs.iter().map(|&(a, b)| corner(c, a, b)).collect();
                if dot(cross(sub(pts[1], pts[0]), sub(pts[2], pts[0])), n) < 0.0 {
                    pts.reverse();
                }
                Face { pts, normal: n, two_sided: false }
            };
            if i == 0 {
                faces.push(cap(p, scale(d, -1.0)));
            }
            if i + 2 == self.path.len() {
                faces.push(cap(q, d));
            }
        }
        let convex = self.path.len() == 2;
        Solid::new(faces, convex)
    }
}

/// Flat arrow lying level at `from.z`.
pub struct Arrow3D {
    pub from: P3,
    pub to: P3,
    pub width: f32,
}

impl Arrow3D {
    pub fn solid(&self) -> Solid {
        let d = sub(self.to, self.from);
        let len = dot(d, d).sqrt().max(1e-6);
        let f = scale(d, 1.0 / len);
        let side = [-f[1], f[0], 0.0];
        let w = self.width * 0.5;
        let head = (self.width * 2.0).min(len * 0.5);
        let neck = add(self.from, scale(f, len - head));
        let o = |p: P3, s: f32| add(p, scale(side, s));
        let pts = vec![o(self.from, -w), o(neck, -w), o(neck, -w * 2.5), self.to, o(neck, w * 2.5), o(neck, w), o(self.from, w)];
        Solid::new(vec![Face { pts, normal: [0.0, 0.0, 1.0], two_sided: true }], true)
    }
}

/// A callout's pin: the anchor point and where its label sits on screen.
#[derive(Clone, Debug, PartialEq)]
pub struct CalloutPin {
    pub id: String,
    pub anchor: [f32; 2],
    pub label_at: [f32; 2],
    pub text: String,
    pub depth: f32,
}

/// Builds the solid for a manifest primitive.
pub fn solid_of(p: &IsoPrimitive) -> Solid {
    match p {
        IsoPrimitive::Box { min, size } => Box3D { min: *min, size: *size }.solid(),
        IsoPrimitive::Cylinder { base, radius, height, segments } => {
            Cylinder3D { base: *base, radius: *radius, height: *height, segments: *segments }.solid()
        }
        IsoPrimitive::Lathe { base, profile, segments } => {
            Lathe3D { base: *base, profile: profile.clone(), segments: *segments }.solid()
        }
        IsoPrimitive::Tube { path, radius } => Tube3D { path: path.clone(), radius: *radius }.solid(),
        IsoPrimitive::Arrow { from, to, width } => Arrow3D { from: *from, to: *to, width: *width }.solid(),
        // Marks and dots lie on other parts' faces: no faces of their own, only a footprint.
        IsoPrimitive::Marks { segs, .. } => Solid { faces: vec![], convex: true, bounds: Aabb::of(segs.iter().flatten().copied()) },
        IsoPrimitive::Dots { at, radius, face, .. } => {
            let r = *radius;
            let e = match face {
                isostudy_core::Axis3::X => [0.0, r, r],
                isostudy_core::Axis3::Y => [r, 0.0, r],
                isostudy_core::Axis3::Z => [r, r, 0.0],
            };
            Solid { faces: vec![], convex: true, bounds: Aabb::of(at.iter().flat_map(|p| [[p[0] - e[0], p[1] - e[1], p[2] - e[2]], [p[0] + e[0], p[1] + e[1], p[2] + e[2]]])) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_normals_point_outward() {
        let s = Box3D { min: [0.0; 3], size: [2.0, 2.0, 2.0] }.solid();
        let c = s.bounds.center();
        for f in &s.faces {
            let fc = scale(f.pts.iter().fold([0.0; 3], |a, p| add(a, *p)), 0.25);
            assert!(dot(sub(fc, c), f.normal) > 0.0);
        }
    }

    #[test]
    fn cylinder_has_side_and_caps() {
        let s = Cylinder3D { base: [0.0; 3], radius: 1.0, height: 2.0, segments: 12 }.solid();
        assert_eq!(s.faces.len(), 12 + 2);
        assert!(s.convex);
        assert!((s.bounds.max[2] - 2.0).abs() < 1e-6);
    }
}
