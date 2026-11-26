//! Modular assemblies: which parts move together, where each module goes when the figure
//! explodes, and where it goes when pulled out on its own.
//!
//! Every move is a pure translation of whole modules, so an exploded or pulled figure always
//! re-seats exactly into its authored, assembled shape. Link parts (cables, pipes, arrows that
//! join two modules) are not translated: their ends follow their two modules, so they stretch
//! while the modules are apart and lie exactly as authored once they re-seat.

use crate::primitives::{Aabb, solid_of};
use crate::projection::{P3, add, scale};
use isostudy_core::SceneManifest;

#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    pub id: String,
    pub title: String,
    pub info: String,
    /// Part indices.
    pub parts: Vec<usize>,
    /// World offset at full explode.
    pub explode: P3,
    /// World offset when pulled out on its own.
    pub pull: P3,
    pub fixed: bool,
    pub bounds: Aabb,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Assembly {
    pub modules: Vec<Module>,
    /// Module of each part; `None` for links.
    pub part_module: Vec<Option<usize>>,
    /// `(part, module a, module b)` for every link part.
    pub links: Vec<(usize, usize, usize)>,
}

/// How far modules spread relative to their distance from the figure's centre.
const SPREAD: f32 = 0.6;

impl Assembly {
    pub fn of(scene: &SceneManifest) -> Self {
        let bounds: Vec<Aabb> = scene.parts.iter().map(|p| solid_of(&p.shape).bounds).collect();
        let mut modules: Vec<Module> = scene
            .modules
            .iter()
            .map(|m| Module {
                id: m.id.clone(),
                title: m.title.clone(),
                info: m.info.clone(),
                parts: vec![],
                explode: m.explode.unwrap_or([f32::NAN; 3]),
                pull: [0.0; 3],
                fixed: m.fixed,
                bounds: Aabb { min: [f32::INFINITY; 3], max: [f32::NEG_INFINITY; 3] },
            })
            .collect();
        let mut part_module = vec![None; scene.parts.len()];
        let mut links = Vec::new();
        let index = |modules: &Vec<Module>, id: &str| modules.iter().position(|m| m.id == id);

        // Footprint of the whole figure, to recognise an implicit base slab.
        let all = Aabb::of(bounds.iter().flat_map(|b| [b.min, b.max]));
        let footprint = |b: &Aabb| (b.max[0] - b.min[0]) * (b.max[1] - b.min[1]);

        for (i, p) in scene.parts.iter().enumerate() {
            if let Some([a, b]) = &p.link
                && let (Some(a), Some(b)) = (index(&modules, a), index(&modules, b))
            {
                links.push((i, a, b));
                continue;
            }
            let m = match p.module.as_deref().and_then(|id| index(&modules, id)) {
                Some(m) => m,
                None => {
                    // An implicit single-part module. A wide part at the bottom is the base.
                    let b = &bounds[i];
                    let base = b.min[2] <= all.min[2] + 1e-3 && footprint(b) >= 0.3 * footprint(&all);
                    modules.push(Module {
                        id: p.id.clone(),
                        title: p.label.clone().unwrap_or_else(|| p.id.replace(['-', '_'], " ")),
                        info: String::new(),
                        parts: vec![],
                        explode: [f32::NAN; 3],
                        pull: [0.0; 3],
                        fixed: base,
                        bounds: Aabb { min: [f32::INFINITY; 3], max: [f32::NEG_INFINITY; 3] },
                    });
                    modules.len() - 1
                }
            };
            part_module[i] = Some(m);
            let mb = &mut modules[m];
            mb.parts.push(i);
            mb.bounds = Aabb::of([mb.bounds.min, mb.bounds.max, bounds[i].min, bounds[i].max].into_iter().filter(|p| p[0].is_finite()));
        }

        // Default explode: radially out from the centre of the moving modules, and up in
        // proportion to height so stacked modules separate vertically too.
        let moving: Vec<&Module> = modules.iter().filter(|m| !m.fixed && !m.parts.is_empty()).collect();
        let centre = if moving.is_empty() {
            all.center()
        } else {
            scale(moving.iter().map(|m| m.bounds.center()).fold([0.0; 3], add), 1.0 / moving.len() as f32)
        };
        let base_z = all.min[2];
        let top_z = all.max[2];
        for m in modules.iter_mut() {
            let c = m.bounds.center();
            let d = [c[0] - centre[0], c[1] - centre[1]];
            let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
            if m.explode[0].is_nan() {
                m.explode = if m.fixed {
                    [0.0; 3]
                } else if len < 0.3 {
                    // A central module rises clear above the others.
                    [0.0, 0.0, 1.2 + (m.bounds.min[2] - base_z) * 0.8]
                } else {
                    [d[0] * SPREAD, d[1] * SPREAD, 0.6 + (m.bounds.min[2] - base_z) * 0.8]
                };
            }
            // Pull: lift the module clear of everything, nudged out along its explode direction.
            let out = if len > 1e-3 { [d[0] / len * 0.8, d[1] / len * 0.8] } else { [0.0, 0.0] };
            m.pull = [out[0], out[1], (top_z - m.bounds.min[2]) + 1.2];
        }

        Self { modules, part_module, links }
    }

    pub fn index(&self, id: &str) -> Option<usize> {
        self.modules.iter().position(|m| m.id == id)
    }

    /// World offset of each module for an explode amount (0..=1) and pull amounts per module.
    pub fn module_offsets(&self, explode: f32, pulls: &[(usize, f32)]) -> Vec<P3> {
        let e = explode.clamp(0.0, 1.0);
        self.modules
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let mut o = scale(m.explode, e);
                for &(pm, v) in pulls {
                    if pm == i && !m.fixed {
                        o = add(o, scale(m.pull, v.clamp(0.0, 1.2)));
                    }
                }
                o
            })
            .collect()
    }

    /// Parts of a module.
    pub fn parts_of(&self, module: usize) -> &[usize] {
        self.modules.get(module).map(|m| m.parts.as_slice()).unwrap_or(&[])
    }

    /// The module a part belongs to; for a link, its first module.
    pub fn module_of(&self, part: usize) -> Option<usize> {
        self.part_module.get(part).copied().flatten().or_else(|| self.links.iter().find(|l| l.0 == part).map(|l| l.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> SceneManifest {
        serde_json::from_str(
            r#"{ "id": "s", "title": "S",
              "modules": [ {"id": "a", "title": "A"}, {"id": "b", "title": "B", "info": "the b"} ],
              "parts": [
                {"id": "base", "shape": {"kind": "box", "min": [0,0,0], "size": [10,6,0.4]}},
                {"id": "a1", "module": "a", "shape": {"kind": "box", "min": [1,1,0.4], "size": [2,2,1]}},
                {"id": "a2", "module": "a", "shape": {"kind": "box", "min": [1,1,1.4], "size": [1,1,0.5]}},
                {"id": "b1", "module": "b", "shape": {"kind": "box", "min": [7,3,0.4], "size": [2,2,1]}},
                {"id": "w", "link": ["a","b"], "shape": {"kind": "tube", "path": [[3,2,0.8],[7,4,0.8]], "radius": 0.1}}
              ] }"#,
        )
        .unwrap()
    }

    #[test]
    fn modules_links_and_implicit_base() {
        let s = scene();
        assert!(s.validate().is_empty(), "{:?}", s.validate());
        let asm = Assembly::of(&s);
        let ids: Vec<_> = asm.modules.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "base"]);
        assert!(asm.modules[2].fixed, "the wide bottom slab is the base");
        assert_eq!(asm.modules[0].parts, [1, 2]);
        assert_eq!(asm.links, [(4, 0, 1)]);
        assert_eq!(asm.module_of(4), Some(0));
    }

    #[test]
    fn explode_moves_apart_and_rest_is_exact() {
        let asm = Assembly::of(&scene());
        let rest = asm.module_offsets(0.0, &[]);
        assert!(rest.iter().all(|o| *o == [0.0; 3]), "assembled = authored");
        let out = asm.module_offsets(1.0, &[]);
        assert!(out[0][0] < 0.0 && out[1][0] > 0.0, "a and b move away from each other");
        assert_eq!(out[2], [0.0; 3], "base stays");
        let pulled = asm.module_offsets(0.0, &[(1, 1.0)]);
        assert!(pulled[1][2] > 1.0 && pulled[0] == [0.0; 3]);
    }
}
