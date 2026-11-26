//! Dependency-free SVG backend: a quick way for agents to look at a scene without a GPU
//! (`isostudy scene-svg`). The Rune canvas is the real renderer; both read the same DrawList.
//! (The interactive notes page builds its own SVG from the same data in `isostudy-export`.)

use crate::{DrawList, Fit, label_rect, palette};
use std::fmt::Write;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn to_svg(list: &DrawList, w: f32, h: f32, dark: bool) -> String {
    let mut out = String::new();
    let bg = palette::hex(palette::background(dark));
    let ink = if dark { "#e8eaf0" } else { "#1a1d24" };
    let _ = writeln!(out, r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"#);
    let _ = writeln!(out, r#"<rect width="100%" height="100%" fill="{bg}"/>"#);
    let Some(bounds) = list.bounds else {
        out.push_str("</svg>\n");
        return out;
    };
    let fit = Fit::new(bounds, w, h, 24.0);
    for p in &list.polys {
        let (fill, edge) = palette::face(p, dark);
        let pts: Vec<String> = p.points.iter().map(|q| fit.apply(*q)).map(|[x, y]| format!("{x:.2},{y:.2}")).collect();
        let _ = writeln!(
            out,
            r#"<polygon points="{}" fill="{}" stroke="{}" stroke-width="{}" stroke-linejoin="round" opacity="{:.3}"/>"#,
            pts.join(" "),
            palette::hex(fill),
            palette::hex(edge),
            if p.highlighted { 1.5 } else { 0.75 },
            p.opacity
        );
    }
    for l in &list.labels {
        let [ax, ay] = fit.apply(l.anchor);
        let r = label_rect(l);
        // Labels keep their screen size; only their position follows the fit.
        let [lx, ly] = fit.label(l);
        let _ = writeln!(out, r#"<line x1="{ax:.2}" y1="{ay:.2}" x2="{lx:.2}" y2="{ly:.2}" stroke="{ink}" stroke-width="1"/>"#);
        let _ = writeln!(out, r#"<circle cx="{ax:.2}" cy="{ay:.2}" r="2.5" fill="{ink}"/>"#);
        let _ = writeln!(
            out,
            r#"<rect x="{lx:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="6" fill="{bg}" stroke="{ink}" stroke-width="0.75"/>"#,
            ly - r.h / 2.0,
            r.w,
            r.h
        );
        let _ = writeln!(
            out,
            r#"<text x="{:.2}" y="{:.2}" font-family="system-ui, Inter, sans-serif" font-size="12" fill="{ink}">{}</text>"#,
            lx + 6.0,
            ly + 4.0,
            esc(&l.text)
        );
    }
    out.push_str("</svg>\n");
    out
}
