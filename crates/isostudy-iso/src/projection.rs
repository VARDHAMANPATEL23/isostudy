//! Camera and projection, matching the anatomy kit (`kit/iso-kit.ts`: `cameraOf`, `iso`,
//! `depthOf`) so figures authored with either agree point for point.
//!
//! World: +z up. Screen: +x right, +y down (SVG / Rune convention).

use isostudy_core::CameraSpec;

pub type P3 = [f32; 3];
pub type P2 = [f32; 2];

/// The kit's per-unit factor: `UNIT = sqrt(1.6)`.
pub const UNIT: f32 = 1.264_911_1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    sin_a: f32,
    cos_a: f32,
    sin_e: f32,
    cos_e: f32,
    k: f32,
    pub origin: P2,
}

impl Camera {
    pub fn new(spec: CameraSpec) -> Self {
        let a = spec.azimuth.to_radians();
        let e = spec.elevation.to_radians();
        Self { sin_a: a.sin(), cos_a: a.cos(), sin_e: e.sin(), cos_e: e.cos(), k: spec.scale * UNIT, origin: [0.0, 0.0] }
    }

    /// World → screen.
    pub fn project(&self, [x, y, z]: P3) -> P2 {
        [
            self.origin[0] + (x * self.sin_a - y * self.cos_a) * self.k,
            self.origin[1] + ((x * self.cos_a + y * self.sin_a) * self.sin_e - z * self.cos_e) * self.k,
        ]
    }

    /// Distance toward the viewer; larger is nearer. Painter's order draws ascending depth.
    pub fn depth(&self, [x, y, z]: P3) -> f32 {
        (x * self.cos_a + y * self.sin_a) * self.cos_e + z * self.sin_e
    }

    /// Unit vector from the scene toward the viewer (for back-face culling).
    pub fn toward_viewer(&self) -> P3 {
        [self.cos_a * self.cos_e, self.sin_a * self.cos_e, self.sin_e]
    }
}

pub(crate) fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub(crate) fn add(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub(crate) fn scale(a: P3, s: f32) -> P3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub(crate) fn dot(a: P3, b: P3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn cross(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub(crate) fn norm(a: P3) -> P3 {
    let l = dot(a, a).sqrt();
    if l < 1e-9 { [0.0, 0.0, 1.0] } else { scale(a, 1.0 / l) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_is_up_and_nearer_is_deeper() {
        let c = Camera::new(CameraSpec::default());
        let ground = c.project([0.0, 0.0, 0.0]);
        let raised = c.project([0.0, 0.0, 1.0]);
        assert!(raised[1] < ground[1], "z up moves up the screen");
        let v = c.toward_viewer();
        assert!(c.depth(v) > c.depth([0.0; 3]));
        assert!((dot(v, v) - 1.0).abs() < 1e-5);
    }
}
