//! The interactive isometric figure. `isostudy-iso` builds a depth-sorted draw list for the
//! current pose (steps, explode, pulled modules); this paints it as one Rune vector `Shape`,
//! overlays callout labels, and wires the controls:
//!
//! - hover a module to see its name; click it to pull it out (its info card opens below);
//!   click it again, empty space, "Re-dock" or Esc to seat it back;
//! - "Explode" / "Assemble" (key E) separates every module and puts them back together;
//! - ← / → steps, ▶ Play.

use super::{H3, LABEL, SMALL, Ui, button, disabled_button, srgb};
use crate::state::{CANVAS_H as H, CANVAS_W as W, State};
use isostudy_core::SceneManifest;
use isostudy_iso::palette;
use rune::{El, LineCap, Shape, canvas, col, el, row, text};

/// Must match `isostudy_export::video_fallback::NEXT_STEP_KEY`.
pub const NEXT_KEY: &str = "scene-next";
pub const PREV_KEY: &str = "scene-prev";
pub const PLAY_KEY: &str = "scene-play";
pub const EXPLODE_KEY: &str = "scene-explode";

fn circle(c: [f32; 2], r: f32) -> Vec<[f32; 2]> {
    (0..12)
        .map(|i| {
            let a = i as f32 / 12.0 * std::f32::consts::TAU;
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

/// The line style: plates in the ground colour, one stroke weight, one highlight, no words in
/// the drawing; the read-out in the corner names what the pointer touches.
fn line_figure(s: &State, ui: &Ui) -> El {
    use isostudy_iso::line::LineKind;
    let Some((list, fit)) = s.draw_line() else {
        return text("Empty scene").font(SMALL).color(ui.t.text_secondary);
    };
    let (plate, hi, edge, mid, lo) = palette::line_palette(ui.dark);
    let mut shape = Shape::new();
    for sol in &list.solids {
        let a = sol.opacity;
        match &sol.kind {
            LineKind::Marks { segs, style } => {
                let c = if sol.highlighted { hi } else if *style == 0 { lo } else { edge };
                for [p0, p1] in segs {
                    let (p0, p1) = (fit.apply(*p0), fit.apply(*p1));
                    if *style == 2 {
                        // dashed: short dashes along the segment
                        let len = (p1[0] - p0[0]).hypot(p1[1] - p0[1]);
                        let n = (len / 4.0).floor() as usize;
                        for k in 0..n {
                            let (t0, t1) = (k as f32 * 4.0 / len, (k as f32 * 4.0 + 1.2) / len);
                            let q = |t: f32| [p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t];
                            shape = shape.line(q(t0), q(t1.min(1.0)), 1.0, LineCap::Round, srgb(c).alpha(a));
                        }
                    } else {
                        shape = shape.line(p0, p1, 1.0, LineCap::Round, srgb(c).alpha(a));
                    }
                }
                continue;
            }
            LineKind::Dots { rings, tones } => {
                for (r, tone) in rings.iter().zip(tones) {
                    let ring: Vec<[f32; 2]> = r.iter().map(|q| fit.apply(*q)).collect();
                    shape = shape.fill(ring, srgb(match tone { 0 => lo, 1 => edge, _ => hi }).alpha(a));
                }
                continue;
            }
            _ => {}
        }
        let sil: Vec<[f32; 2]> = sol.sil.iter().map(|q| fit.apply(*q)).collect();
        let mut ring = sil.clone();
        if let Some(f) = sil.first() {
            ring.push(*f);
        }
        let stroke = if sol.highlighted { hi } else { edge };
        shape = shape.fill(sil, srgb(plate).alpha(a)).stroke(ring, 1.0, srgb(stroke).alpha(a));
        if sol.edge.len() >= 2 {
            shape = shape.stroke(sol.edge.iter().map(|q| fit.apply(*q)).collect::<Vec<_>>(), 1.0, srgb(stroke).alpha(a));
        }
        if sol.crease.len() >= 2 {
            shape = shape.stroke(sol.crease.iter().map(|q| fit.apply(*q)).collect::<Vec<_>>(), 1.0, srgb(lo).alpha(a));
        }
        if let (LineKind::Track { a: p0, b: p1, .. }, true) = (&sol.kind, s.topic().and_then(|t| t.scene.as_ref()).is_some_and(|sc| sc.parts[sol.part].link.is_some())) {
            for t in [0.2f32, 0.5, 0.8] {
                let c = fit.apply([p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t]);
                shape = shape.fill(circle(c, 2.0), srgb(if sol.highlighted { hi } else { mid }).alpha(a));
            }
        }
    }
    let steps = s.topic().and_then(|t| t.scene.as_ref()).map(|sc| sc.effective_steps()).unwrap_or_default();
    let read = match (s.pulled_module(), s.hovered_module()) {
        (Some(m), _) | (None, Some(m)) => m.title.clone(),
        _ => steps.get(s.step).map(|st| st.title.clone()).unwrap_or_default(),
    };
    el().key("scene")
        .role("button")
        .label("Figure: touch a part to lift it, click to pull it out")
        .size(W, H)
        .radius(12.0)
        .fill(srgb(plate))
        .child(canvas(shape.view_box(W, H)).size(W, H).absolute(0.0, 0.0))
        .child(text(read).key("scene-readout").font(LABEL).color(if s.hover.is_some() { ui.t.text } else { ui.t.text_secondary }).absolute(12.0, 9.0))
        .on_pointer_move_local(|s: &mut State, e: rune::PointerEvent, _tx: &mut rune::Tx| s.hover_at(e.x, e.y))
        .on_press(|s: &mut State| s.click_canvas())
}

/// Line style: the step's notes, which name parts without writing on the figure.
fn line_notes(s: &State, scene: &SceneManifest, ui: &Ui) -> Option<El> {
    let steps = scene.effective_steps();
    let st = steps.get(s.step)?;
    if st.callouts.is_empty() {
        return None;
    }
    let mut r = row().gap(6.0).w_full().wrap();
    for c in scene.callouts.iter().filter(|c| st.callouts.contains(&c.id)) {
        r = r.child(text(c.text.clone()).key(format!("note-{}", c.id)).font(LABEL).color(ui.t.text_secondary).px(10.0).py(3.0).radius(10.0).border(0.75, ui.t.separator));
    }
    Some(r)
}

pub fn figure(s: &State, ui: &Ui) -> El {
    if s.is_line() {
        return line_figure(s, ui);
    }
    let Some((list, fit)) = s.draw() else {
        return text("Empty scene").font(SMALL).color(ui.t.text_secondary);
    };
    let ink = ui.t.text;

    let mut shape = Shape::new();
    for p in &list.polys {
        let pts: Vec<[f32; 2]> = p.points.iter().map(|q| fit.apply(*q)).collect();
        let (fill, edge) = palette::face(p, ui.dark);
        let (fill, edge) = (srgb(fill).alpha(p.opacity), srgb(edge).alpha(p.opacity));
        let mut ring = pts.clone();
        ring.push(pts[0]);
        shape = shape.fill(pts, fill).stroke(ring, if p.highlighted { 1.6 } else { 0.8 }, edge);
    }
    let mut labels = Vec::new();
    for l in &list.labels {
        let a = fit.apply(l.anchor);
        let at = fit.label(l);
        shape = shape.line(a, at, 1.0, LineCap::Round, ink).fill(circle(a, 2.6), ink);
        labels.push(
            text(l.text.clone())
                .key(format!("callout-{}", l.id))
                .font(SMALL)
                .color(ink)
                .px(6.0)
                .py(3.0)
                .radius(6.0)
                .fill(ui.t.card)
                .border(0.75, ui.t.separator)
                .absolute(at[0], at[1] - 11.0),
        );
    }
    let mut stack = el()
        .key("scene")
        .role("button")
        .label("Figure: click a part to pull it out")
        .size(W, H)
        .radius(12.0)
        .fill(ui.t.bg)
        .child(canvas(shape.view_box(W, H)).size(W, H).absolute(0.0, 0.0))
        .on_pointer_move_local(|s: &mut State, e: rune::PointerEvent, _tx: &mut rune::Tx| s.hover_at(e.x, e.y))
        .on_press(|s: &mut State| s.click_canvas());
    for l in labels {
        stack = stack.child(l);
    }
    // Name of the module under the pointer, beside the pointer.
    if let (Some(m), Some([x, y])) = (s.hovered_module(), s.pointer)
        && s.hover != s.pulled
    {
        let tip = format!("{}  ·  click to pull out", m.title);
        let w = tip.chars().count() as f32 * 6.6 + 16.0;
        stack = stack.child(
            text(tip)
                .key("scene-hover")
                .font(SMALL)
                .color(ui.t.text)
                .px(8.0)
                .py(4.0)
                .radius(6.0)
                .fill(ui.t.card)
                .border(0.75, ui.accent)
                .absolute((x + 14.0).min(W - w).max(0.0), (y + 14.0).min(H - 26.0)),
        );
    }
    stack
}

/// Card for the pulled-out module: what it is, and a way to seat it back.
fn dossier(s: &State, ui: &Ui) -> Option<El> {
    let m = s.pulled_module()?;
    let body = if m.info.is_empty() { "A sub-assembly of this figure.".to_string() } else { m.info.clone() };
    Some(
        col()
            .key("scene-dossier")
            .w_full()
            .gap(6.0)
            .padding(14.0)
            .radius(10.0)
            .fill(ui.t.bg)
            .border(1.0, ui.accent)
            .child(
                row().w_full().gap(10.0).center_y()
                    .child(text(m.title.clone()).font(H3).color(ui.t.text).grow(1.0))
                    .child(button("scene-redock", "✕ Re-dock", ui, |s| s.redock())),
            )
            .child(text(body).font(SMALL).color(ui.t.text_secondary).wrap().w_full()),
    )
}

pub fn view(s: &State, scene: &SceneManifest, ui: &Ui) -> El {
    let steps = scene.effective_steps();
    let n = steps.len();
    let step = &steps[s.step.min(n - 1)];
    let prev = if s.step > 0 { button(PREV_KEY, "← Prev", ui, |s| s.prev_step()) } else { disabled_button(PREV_KEY, "← Prev", ui) };
    let next = if s.step + 1 < n { button(NEXT_KEY, "Next →", ui, |s| s.next_step()) } else { disabled_button(NEXT_KEY, "Next →", ui) };
    let mut dots = row().gap(6.0).center_y();
    for i in 0..n {
        let on = i == s.step;
        dots = dots.child(
            el().key(format!("step-dot-{i}"))
                .role("button")
                .label(format!("Step {}", i + 1))
                .size(if on { 18.0 } else { 8.0 }, 8.0)
                .radius(4.0)
                .fill(if on { ui.accent } else { ui.t.control_off })
                .on_press(move |s: &mut State| s.set_step(i)),
        );
    }
    let modular = s.figure.as_ref().is_some_and(|f| f.asm.modules.iter().filter(|m| !m.fixed && !m.parts.is_empty()).count() > 1);
    let mut tools = row().gap(8.0).center_y()
        .child(button(PLAY_KEY, if s.autoplay { "❚❚ Pause" } else { "▶ Play" }, ui, |s| s.toggle_autoplay()));
    if modular {
        tools = tools.child(button(EXPLODE_KEY, if s.exploded() { "⊙ Assemble" } else { "✣ Explode" }, ui, |s| s.toggle_explode()));
    }
    let controls = row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(prev)
        .child(dots)
        .child(col().grow(1.0).gap(2.0)
            .child(text(format!("Step {} of {n}: {}", s.step + 1, step.title)).font(H3).color(ui.t.text))
            .child(text(step.caption.clone()).font(SMALL).color(ui.t.text_secondary).wrap().w_full()))
        .child(next);
    let mut card = col().key("scene-card")
        .w(W + 32.0)
        .padding(16.0)
        .gap(12.0)
        .radius(14.0)
        .fill(ui.t.card)
        .child(row().w_full().gap(8.0).center_y()
            .child(text(scene.title.clone()).font(H3).color(ui.t.text_secondary).wrap().grow(1.0).shrink())
            .child(tools))
        .child(figure(s, ui));
    if s.is_line()
        && let Some(n) = line_notes(s, scene, ui)
    {
        card = card.child(n);
    }
    let mut card = card.child(controls);
    if let Some(d) = dossier(s, ui) {
        card = card.child(d);
    } else if modular {
        card = card.child(text("Tip: hover the figure and click a part to pull it out · E explodes · Esc re-docks").font(LABEL).color(ui.t.text_secondary));
    }
    card
}
