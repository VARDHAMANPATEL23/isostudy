//! `notes.html`: one self-contained, GPU-free page for a whole subject. Opens from `file://`
//! on any device (phone, exam-hall tablet), light and dark, searchable.
//!
//! Figures stay interactive with plain JS and CSS: steps, autoplay, explode/assemble, and
//! click-to-pull-out of any module. Every pose is a translation of whole parts, and the
//! projection is linear, so moving a part's 2D faces by its projected offset is exactly what
//! the 3D move looks like. Only paint order changes, and `isostudy-iso` precomputes it for
//! the assembled and exploded states of every step. (Link cables, which stretch in the app,
//! fade out here while their modules are apart.)

use isostudy_core::{Bundle, LoadedTopic, SceneManifest};
use isostudy_iso::assembly::Assembly;
use isostudy_iso::kinematics::{Interaction, Spring, pose_full};
use isostudy_iso::projection::Camera;
use isostudy_iso::{DrawList, Fit, Tone, build, frame_bounds, label_rect, palette};
use serde_json::{Value, json};
use std::fmt::Write;

const CSS: &str = include_str!("../assets/notes.css");
const JS: &str = include_str!("../assets/notes.js");
const LINE_JS: &str = include_str!("../assets/line.js");

/// Figure canvas size (matches the app).
pub const W: f32 = 680.0;
pub const H: f32 = 400.0;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn r1(x: f32) -> f32 {
    (x * 10.0).round() / 10.0
}

/// Paint order of parts in a draw list (first appearance).
fn order(list: &DrawList) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for p in &list.polys {
        if out.last() != Some(&p.part) && !out.contains(&p.part) {
            out.push(p.part);
        }
    }
    out
}

/// Everything the page script needs to run one figure.
pub fn figure_json(scene: &SceneManifest) -> Value {
    let asm = Assembly::of(scene);
    let cam = Camera::new(scene.camera);
    let steps = scene.effective_steps();
    let rest = |st: usize, ix: &Interaction| pose_full(scene, &asm, st, st, f32::MAX, Spring::CALM, ix);
    let Some(frame) = frame_bounds(scene) else { return Value::Null };
    let fit = Fit::new(frame, W, H, 24.0);
    // A world vector as a screen vector in the fitted frame.
    let vec2 = |v: [f32; 3]| {
        let (a, b) = (cam.project(v), cam.project([0.0; 3]));
        [r1((a[0] - b[0]) * fit.scale), r1((a[1] - b[1]) * fit.scale)]
    };

    // Geometry once, unposed: faces per part with their colour class.
    let plain = build(scene, 0, &kinematics_free(scene));
    let mut faces: Vec<Vec<Value>> = vec![Vec::new(); scene.parts.len()];
    for p in &plain.polys {
        let pts: String = p.points.iter().map(|q| fit.apply(*q)).map(|[x, y]| format!("{:.1},{:.1}", x, y)).collect::<Vec<_>>().join(" ");
        faces[p.part].push(json!([pts, format!("f{}{}", p.color.min(7), p.tone as u8)]));
    }
    let parts: Vec<Value> = scene
        .parts
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let link = asm.links.iter().find(|l| l.0 == i).map(|l| json!([l.1, l.2]));
            json!({ "m": asm.part_module[i].map(|m| m as i64).unwrap_or(-1), "link": link, "f": faces[i] })
        })
        .collect();
    let modules: Vec<Value> = asm
        .modules
        .iter()
        .map(|m| json!({ "id": m.id, "title": m.title, "info": m.info, "fixed": m.fixed || m.parts.is_empty(), "ex": vec2(m.explode), "pull": vec2(m.pull) }))
        .collect();

    let step_data: Vec<Value> = steps
        .iter()
        .enumerate()
        .map(|(si, st)| {
            let pose = rest(si, &Interaction::default());
            let list = build(scene, si, &pose);
            let exploded = build(scene, si, &rest(si, &Interaction { explode: 1.0, ..Default::default() }));
            let off: Vec<[f32; 2]> = scene.parts.iter().map(|p| vec2(pose.offsets.get(&p.id).copied().unwrap_or([0.0; 3]))).collect();
            let vis: Vec<u8> = scene.parts.iter().map(|p| u8::from(pose.opacity.get(&p.id).copied().unwrap_or(1.0) > 0.5)).collect();
            let hl: Vec<usize> = scene.parts.iter().enumerate().filter(|(_, p)| st.highlight.contains(&p.id)).map(|(i, _)| i).collect();
            let labels: Vec<Value> = list
                .labels
                .iter()
                .map(|l| {
                    let a = fit.apply(l.anchor);
                    let at = fit.label(l);
                    json!({ "t": l.text, "a": [r1(a[0]), r1(a[1])], "at": [r1(at[0]), r1(at[1])], "w": r1(label_rect(l).w) })
                })
                .collect();
            json!({
                "title": st.title, "caption": st.caption, "hl": hl, "off": off, "vis": vis,
                "order": order(&list), "orderX": order(&exploded), "labels": labels,
                "explode": st.explode, "pull": st.pull.as_deref().and_then(|p| asm.index(p)),
            })
        })
        .collect();
    json!({ "title": scene.title, "w": W, "h": H, "parts": parts, "modules": modules, "steps": step_data,
            "modular": asm.modules.iter().filter(|m| !m.fixed && !m.parts.is_empty()).count() > 1 })
}

/// Everything the page script needs to run one line-style figure (`LineFigure` in the page
/// script): outlines and creases in the fitted frame, module vectors, per-step offsets, paint
/// orders and notes, and the figure's answer. Motion is done by the page, on springs and
/// tweens, as translations of these outlines (tracks and tubes between modules re-stretch).
pub fn figure_json_line(scene: &SceneManifest) -> Value {
    use isostudy_core::AnswerKind;
    use isostudy_iso::line::{self, LineKind};
    let asm = Assembly::of(scene);
    let cam = Camera::new(scene.camera);
    let steps = scene.effective_steps();
    let Some(frame) = line::frame_bounds(scene) else { return Value::Null };
    let fit = Fit::new(frame, W, H, 22.0);
    let vec2 = |v: [f32; 3]| {
        let (a, b) = (cam.project(v), cam.project([0.0; 3]));
        [r1((a[0] - b[0]) * fit.scale), r1((a[1] - b[1]) * fit.scale)]
    };
    let flat = |pts: &[[f32; 2]]| -> Vec<f32> { pts.iter().flat_map(|q| { let [x, y] = fit.apply(*q); [r1(x), r1(y)] }).collect() };
    let at = |q: [f32; 2]| { let [x, y] = fit.apply(q); [r1(x), r1(y)] };

    let answer = scene.answer.clone().unwrap_or_default();
    let plain = line::build(scene, 0, &kinematics_free(scene));
    let mut geo: Vec<Value> = vec![Value::Null; scene.parts.len()];
    let mut centre: Vec<Option<(f32, f32, f32, f32)>> = vec![None; asm.modules.len()];
    for s in &plain.solids {
        let link = asm.links.iter().find(|l| l.0 == s.part).map(|l| json!([l.1, l.2]));
        let m = asm.part_module[s.part];
        let p = &scene.parts[s.part];
        let mut v = json!({
            "m": m.map(|m| m as i64).unwrap_or(-1),
            "link": link,
            "s": flat(&s.sil),
            "c": flat(&s.crease),
            "col": p.color,
            "id": p.id,
        });
        if let Some(lbl) = &p.label {
            v["lbl"] = json!(lbl);
        }
        match &s.kind {
            LineKind::Solid => v["k"] = json!("s"),
            LineKind::Track { a, b, w } => { v["k"] = json!("t"); v["a"] = json!(at(*a)); v["b"] = json!(at(*b)); v["w"] = json!(r1(w * fit.scale)); }
            LineKind::Tube { path, w } => { v["k"] = json!("u"); v["p"] = json!(flat(path)); v["w"] = json!(r1(w * fit.scale)); }
            LineKind::Marks { segs, style } => {
                v["k"] = json!("m");
                v["g"] = json!(segs.iter().map(|sg| flat(sg)).collect::<Vec<_>>());
                v["st"] = json!(style);
            }
            LineKind::Dots { rings, tones } => {
                v["k"] = json!("d");
                v["g"] = json!(rings.iter().map(|r| flat(r)).collect::<Vec<_>>());
                v["t"] = json!(tones);
            }
        }
        if !s.edge.is_empty() {
            v["e"] = json!(flat(&s.edge));
        }
        if s.lid {
            v["lid"] = json!(true);
        }
        if let Some(m) = m {
            for q in &s.sil {
                let [x, y] = fit.apply(*q);
                let c = centre[m].get_or_insert((x, y, x, y));
                *c = (c.0.min(x), c.1.min(y), c.2.max(x), c.3.max(y));
            }
        }
        geo[s.part] = v;
    }
    let modules: Vec<Value> = asm
        .modules
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let c = centre[i].map(|(a, b, c, d)| [r1((a + c) / 2.0), r1((b + d) / 2.0)]).unwrap_or([0.0, 0.0]);
            let pull = vec2([0.0, 0.0, line::PULL_LIFT * answer.reach]);
            json!({ "id": m.id, "title": m.title, "info": m.info, "fixed": m.fixed || m.parts.is_empty(), "ex": vec2(m.explode), "pull": pull, "c": c })
        })
        .collect();

    let rest_pose = |st: usize, explode: f32| {
        pose_full(scene, &asm, st, st, f32::MAX, Spring::CALM, &Interaction { explode, ..Default::default() })
    };
    let order_of = |l: &line::LineList| l.solids.iter().map(|s| s.part).collect::<Vec<_>>();
    let step_data: Vec<Value> = steps
        .iter()
        .enumerate()
        .map(|(si, st)| {
            let pose = rest_pose(si, if st.explode { 0.0 } else { answer.rest });
            let flag = if st.explode { 1.0 } else { 0.0 };
            let pulled = st.pull.as_deref().and_then(|p| asm.index(p));
            let lift = line::PULL_LIFT * answer.reach;
            let mo: Vec<[f32; 2]> = asm
                .module_offsets(flag, &[])
                .into_iter()
                .enumerate()
                .map(|(m, o)| vec2(if Some(m) == pulled { [o[0], o[1], o[2] + lift] } else { o }))
                .collect();
            let off: Vec<[f32; 2]> = scene.parts.iter().map(|p| vec2(st.offsets.iter().find(|o| o.part == p.id).map(|o| o.by).unwrap_or([0.0; 3]))).collect();
            let vis: Vec<u8> = scene.parts.iter().map(|p| u8::from(pose.opacity.get(&p.id).copied().unwrap_or(1.0) > 0.5)).collect();
            let mut hl: Vec<usize> = scene.parts.iter().enumerate().filter(|(_, p)| st.highlight.contains(&p.id)).filter_map(|(i, _)| asm.part_module[i]).collect();
            hl.dedup();
            hl.sort_unstable();
            hl.dedup();
            let notes: Vec<Value> = scene
                .callouts
                .iter()
                .filter(|c| st.callouts.contains(&c.id))
                .map(|c| {
                    let m = c.part.as_ref().and_then(|p| scene.parts.iter().position(|x| &x.id == p)).and_then(|i| {
                        asm.part_module[i].or_else(|| asm.links.iter().find(|l| l.0 == i).map(|l| l.1))
                    });
                    json!({ "t": c.text, "m": m.map(|m| m as i64).unwrap_or(-1) })
                })
                .collect();
            json!({
                "title": st.title, "caption": st.caption, "hl": hl, "off": off, "mo": mo, "vis": vis, "notes": notes,
                "order": order_of(&line::build(scene, si, &pose)),
                "orderX": order_of(&line::build(scene, si, &rest_pose(si, 1.0))),
                "explode": st.explode,
            })
        })
        .collect();
    let idx = |id: &String| asm.index(id).map(|m| m as i64).unwrap_or(-1);
    let up = vec2([0.0, 0.0, 1.0]);
    json!({
        "style": "line", "title": scene.title, "w": W, "h": H, "parts": geo, "modules": modules, "steps": step_data,
        "modular": asm.modules.iter().filter(|m| !m.fixed && !m.parts.is_empty()).count() > 1,
        "up": up,
        "answer": {
            "kind": match answer.kind { AnswerKind::Lift => "lift", AnswerKind::Field => "field" },
            "rest": answer.rest,
            "mark": answer.mark.as_ref().map(idx).unwrap_or(-1),
            "tour": answer.tour.iter().map(idx).collect::<Vec<_>>(),
            "reach": [r1(up[0] * answer.reach), r1(up[1] * answer.reach)],
        },
    })
}

/// The figure data for a scene in its own style.
pub fn figure_data(scene: &SceneManifest) -> Value {
    match scene.style {
        isostudy_core::Style::Line => figure_json_line(scene),
        isostudy_core::Style::Solid => figure_json(scene),
    }
}

/// A pose with nothing moved and everything visible (the authored figure).
fn kinematics_free(scene: &SceneManifest) -> isostudy_iso::kinematics::Pose {
    let mut p = isostudy_iso::kinematics::Pose::default();
    for part in &scene.parts {
        p.opacity.insert(part.id.clone(), 1.0);
    }
    p
}

/// Face colours as CSS, from the same palette the app uses (normal and dimmed, both themes).
fn palette_css() -> String {
    let mut css = String::new();
    for (theme, dark) in [(":root", true), (":root[data-theme=light]", false)] {
        for c in 0..8u8 {
            for (ti, tone) in [Tone::Hi, Tone::Mid, Tone::Lo, Tone::Faint].into_iter().enumerate() {
                let fill = palette::rgb(c, tone, dark);
                let edge = palette::edge(c, false, dark);
                let _ = writeln!(
                    css,
                    "{theme} .fig .f{c}{ti}{{fill:{};stroke:{}}} {theme} .fig g.dim .f{c}{ti}{{fill:{};stroke:{}}}",
                    palette::hex(fill),
                    palette::hex(edge),
                    palette::hex(palette::dimmed(fill, dark)),
                    palette::hex(palette::dimmed(edge, dark))
                );
            }
        }
    }
    css
}

/// A 2-D chart as inline SVG (static: prints and works without JS), with its values table and
/// the data the page script uses for the hover crosshair.
pub fn chart_html(c: &isostudy_core::Chart) -> String {
    use isostudy_core::{NoteKind, SeriesKind};
    use isostudy_iso::chart::{fmt, layout};
    let (w, h) = (680.0, 300.0);
    let l = layout(c, w, h);
    let mut s = String::new();
    let _ = write!(s, r#"<figure class="chart"><figcaption class="chart-title">{}</figcaption><div class="chart-stage"><svg viewBox="0 0 {w} {h}" role="img" aria-label="{}">"#, esc(&c.title), esc(&c.title));
    // grid and axes: hairlines, recessive
    for (y, _) in &l.yticks {
        let _ = write!(s, r#"<line class="cg" x1="{:.1}" x2="{:.1}" y1="{y:.1}" y2="{y:.1}"/>"#, l.plot.x, l.plot.x + l.plot.w);
    }
    let _ = write!(s, r#"<line class="cb" x1="{:.1}" x2="{:.1}" y1="{:.1}" y2="{:.1}"/><line class="cb" x1="{x:.1}" x2="{x:.1}" y1="{:.1}" y2="{:.1}"/>"#,
        l.plot.x, l.plot.x + l.plot.w, l.base_y, l.base_y, l.plot.y, l.plot.y + l.plot.h, x = l.plot.x);
    for (x, t) in &l.xticks {
        let _ = write!(s, r#"<text class="ct" x="{x:.1}" y="{:.1}" text-anchor="middle">{}</text>"#, l.plot.y + l.plot.h + 16.0, esc(t));
    }
    for (y, t) in &l.yticks {
        let _ = write!(s, r#"<text class="ct" x="{:.1}" y="{:.1}" text-anchor="end">{}</text>"#, l.plot.x - 8.0, y + 4.0, esc(t));
    }
    let _ = write!(s, r#"<text class="cl" x="{:.1}" y="{:.1}" text-anchor="middle">{}</text>"#, l.plot.x + l.plot.w / 2.0, h - 6.0, esc(&c.x.label));
    let _ = write!(s, r#"<text class="cl" transform="translate(13 {:.1}) rotate(-90)" text-anchor="middle">{}</text>"#, l.plot.y + l.plot.h / 2.0, esc(&c.y.label));
    // reference lines go under the data
    for n in &l.notes {
        match n.kind {
            NoteKind::Vline => {
                let _ = write!(s, r#"<line class="cn" x1="{x:.1}" x2="{x:.1}" y1="{:.1}" y2="{:.1}"/><text class="cnt" x="{:.1}" y="{:.1}">{}</text>"#, l.plot.y, l.plot.y + l.plot.h, n.at[0] + 4.0, l.plot.y + 11.0, esc(&n.text), x = n.at[0]);
            }
            NoteKind::Hline => {
                let _ = write!(s, r#"<line class="cn" x1="{:.1}" x2="{:.1}" y1="{y:.1}" y2="{y:.1}"/><text class="cnt" x="{:.1}" y="{:.1}" text-anchor="end">{}</text>"#, l.plot.x, l.plot.x + l.plot.w, l.plot.x + l.plot.w - 4.0, n.at[1] - 5.0, esc(&n.text), y = n.at[1]);
            }
            NoteKind::Point => {}
        }
    }
    for sl in &l.series {
        match sl.kind {
            SeriesKind::Line => {
                let d: String = sl.runs.iter().flat_map(|r| r.iter().enumerate().map(|(i, p)| format!("{}{:.1} {:.1}", if i == 0 { "M" } else { "L" }, p[0], p[1]))).collect();
                let _ = write!(s, r#"<path class="cs s{}" d="{d}"/>"#, sl.slot);
            }
            SeriesKind::Points => {
                for p in &sl.pts {
                    let _ = write!(s, r#"<circle class="cp s{}" cx="{:.1}" cy="{:.1}" r="4"/>"#, sl.slot, p[0], p[1]);
                }
            }
            SeriesKind::Bars => {
                for b in &sl.bars {
                    // 4 px rounded data end, square at the baseline
                    let r = 4f32.min(b.w / 2.0).min(b.h);
                    let up = b.y < l.base_y - 0.5;
                    let d = if up {
                        format!("M{:.1} {:.1}V{:.1}Q{:.1} {:.1} {:.1} {:.1}H{:.1}Q{:.1} {:.1} {:.1} {:.1}V{:.1}Z", b.x, b.y + b.h, b.y + r, b.x, b.y, b.x + r, b.y, b.x + b.w - r, b.x + b.w, b.y, b.x + b.w, b.y + r, b.y + b.h)
                    } else {
                        format!("M{:.1} {:.1}V{:.1}Q{:.1} {:.1} {:.1} {:.1}H{:.1}Q{:.1} {:.1} {:.1} {:.1}V{:.1}Z", b.x, b.y, b.y + b.h - r, b.x, b.y + b.h, b.x + r, b.y + b.h, b.x + b.w - r, b.x + b.w, b.y + b.h, b.x + b.w, b.y + b.h - r, b.y)
                    };
                    let _ = write!(s, r#"<path class="cbar s{}" d="{d}"/>"#, sl.slot);
                }
            }
        }
        if let (Some(at), Some(end)) = (sl.label_at, sl.end) {
            if (at[1] - end[1]).abs() > 2.0 || at[0] - end[0] > 12.0 {
                let _ = write!(s, r#"<line class="clead" x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}"/>"#, end[0] + 3.0, end[1], at[0] - 3.0, at[1]);
            }
            let _ = write!(s, r#"<text class="cel" x="{:.1}" y="{:.1}">{}</text>"#, at[0], at[1] + 4.0, esc(&sl.name));
        }
    }
    for n in l.notes.iter().filter(|n| n.kind == NoteKind::Point) {
        let right = n.at[0] < l.plot.x + l.plot.w * 0.7;
        let _ = write!(s, r#"<circle class="cnp" cx="{:.1}" cy="{:.1}" r="5"/><text class="cnt" x="{:.1}" y="{:.1}" text-anchor="{}">{}</text>"#,
            n.at[0], n.at[1], n.at[0] + if right { 9.0 } else { -9.0 }, n.at[1] - 8.0, if right { "start" } else { "end" }, esc(&n.text));
    }
    if l.legend {
        let mut x = l.plot.x;
        for sl in &l.series {
            let key = if sl.kind == SeriesKind::Bars {
                format!(r#"<rect class="cbar s{}" x="{x:.1}" y="10" width="12" height="10" rx="2"/>"#, sl.slot)
            } else if sl.kind == SeriesKind::Points {
                format!(r#"<circle class="cp s{}" cx="{:.1}" cy="15" r="4"/>"#, sl.slot, x + 6.0)
            } else {
                format!(r#"<line class="cs s{}" x1="{x:.1}" x2="{:.1}" y1="15" y2="15"/>"#, sl.slot, x + 14.0)
            };
            let _ = write!(s, r#"{key}<text class="clg" x="{:.1}" y="19">{}</text>"#, x + 19.0, esc(&sl.name));
            x += 30.0 + sl.name.chars().count() as f32 * 6.4;
        }
    }
    // hover data: plot box and each series' points (data and screen)
    let data = json!({
        "plot": [l.plot.x, l.plot.y, l.plot.w, l.plot.h],
        "series": c.series.iter().zip(&l.series).map(|(cs, sl)| json!({ "n": cs.name, "s": sl.slot, "d": cs.points, "p": sl.pts.iter().map(|p| [r1(p[0]), r1(p[1])]).collect::<Vec<_>>() })).collect::<Vec<_>>(),
    });
    let _ = write!(s, r#"<line class="cx" y1="{:.1}" y2="{:.1}" x1="-10" x2="-10"/><rect class="chit" x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" data-chart="{}"/></svg><div class="ctip" hidden></div></div>"#,
        l.plot.y, l.plot.y + l.plot.h, l.plot.x, l.plot.y, l.plot.w, l.plot.h, esc(&data.to_string()));
    if !c.caption.is_empty() {
        let _ = write!(s, r#"<p class="chart-cap">{}</p>"#, esc(&c.caption));
    }
    // the table view: every value reachable without hovering
    let xs: Vec<f32> = {
        let first = &c.series[0].points;
        let step = (first.len() as f32 / 12.0).ceil().max(1.0) as usize;
        let mut v: Vec<f32> = first.iter().step_by(step).map(|p| p[0]).collect();
        if let Some(last) = first.last()
            && v.last() != Some(&last[0])
        {
            v.push(last[0]);
        }
        v
    };
    let _ = write!(s, r#"<details class="chart-values"><summary>Values</summary><table><tr><th>{}</th>"#, esc(&c.x.label));
    for cs in &c.series {
        let _ = write!(s, "<th>{}</th>", esc(&cs.name));
    }
    s.push_str("</tr>");
    for x in xs {
        let _ = write!(s, "<tr><td>{}</td>", fmt(x));
        for cs in &c.series {
            let near = cs.points.iter().min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs()));
            match near {
                Some(p) if (p[0] - x).abs() < (c.x.max - c.x.min) / 200.0 => { let _ = write!(s, "<td>{}</td>", fmt(p[1])); }
                _ => s.push_str("<td>–</td>"),
            }
        }
        s.push_str("</tr>");
    }
    s.push_str("</table></details></figure>");
    s
}

fn paragraphs(body: &str) -> String {
    body.split("\n\n")
        .filter(|p| !p.trim().is_empty())
        .map(|p| format!("<p>{}</p>", esc(p.trim()).replace('\n', "<br>")))
        .collect()
}

fn topic_html(h: &mut String, lt: &LoadedTopic, has_sources: bool) {
    let t = &lt.topic;
    let _ = write!(h, r#"<article class="topic" id="{id}" data-title="{title}" hidden><h1>{title}</h1><p class="summary">{}</p>"#, esc(&t.summary), id = esc(&t.id), title = esc(&t.title));
    if lt.scene.is_some() {
        let _ = write!(h, r#"<section class="figure-card" data-figure="{}"></section>"#, esc(&t.id));
    }
    for s in &t.sections {
        let _ = write!(h, "<h2>{}</h2>{}", esc(&s.heading), paragraphs(&s.body));
        for c in &s.charts {
            h.push_str(&chart_html(c));
        }
        if !s.cites.is_empty() {
            h.push_str(r#"<p class="cites">"#);
            for c in &s.cites {
                if let Some(c) = t.citations.iter().find(|x| &x.id == c) {
                    let label = format!("{} {}", c.source.trim_start_matches("materials/"), c.locator.fragment().replace("#", "· ").replace('=', " "));
                    if has_sources {
                        let _ = write!(h, r#"<a href="sources/{}{}" title="{}">↳ {}</a>"#, esc(&c.source), c.locator.fragment(), esc(c.excerpt.as_deref().unwrap_or("")), esc(&label));
                    } else {
                        let _ = write!(h, r#"<span title="{}">↳ {}</span>"#, esc(c.excerpt.as_deref().unwrap_or("")), esc(&label));
                    }
                }
            }
            h.push_str("</p>");
        }
    }
    if !t.key_points.is_empty() {
        h.push_str(r#"<section class="keypoints"><h2>Key points</h2><ul>"#);
        for k in &t.key_points {
            let _ = write!(h, "<li>{}</li>", esc(k));
        }
        h.push_str("</ul></section>");
    }
    if !t.questions.is_empty() {
        h.push_str("<h2>Practice questions</h2><ol class=questions>");
        for q in &t.questions {
            let marks = q.marks.map(|m| format!(r#" <span class="marks">{m} marks</span>"#)).unwrap_or_default();
            let ans = q.answer.as_ref().map(|a| format!("<details><summary>Show answer</summary>{}</details>", paragraphs(a))).unwrap_or_default();
            let _ = write!(h, "<li><p>{}{marks}</p>{ans}</li>", esc(&q.prompt));
        }
        h.push_str("</ol>");
    }
    if !t.quiz.is_empty() {
        h.push_str(r#"<section class="quiz"><div class="quiz-head"><h2>Quick check</h2><span class="score"></span><button class="retry" hidden>Retry</button></div>"#);
        for (i, q) in t.quiz.iter().enumerate() {
            let _ = write!(h, r#"<div class="q" data-answer="{}"><p>{}. {}</p>"#, q.answer, i + 1, esc(&q.prompt));
            for (j, o) in q.options.iter().enumerate() {
                let _ = write!(h, r#"<button class="opt" data-i="{j}">{}</button>"#, esc(o));
            }
            let _ = write!(h, r#"<p class="explain" hidden>{}</p></div>"#, esc(&q.explain));
        }
        h.push_str("</section>");
    }
    h.push_str(r#"<nav class="pager"><a class="prev"></a><a class="next"></a></nav></article>"#);
}

/// The whole page. `has_sources`: cited files were copied to `sources/` beside it.
pub fn page(b: &Bundle, has_sources: bool) -> String {
    let mut h = String::new();
    let title = esc(&b.subject.title);
    let _ = write!(
        h,
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{title}</title><link rel="icon" href="data:,"><style>{CSS}{}</style></head><body>
<header><button class="menu" aria-label="Topics">☰</button><strong>{title}</strong><span class="ready"></span><input id="search" type="search" placeholder="Search topics…" aria-label="Search topics"><button id="theme" aria-label="Toggle theme">◐</button></header>
<div class="layout"><nav id="sidebar">"#,
        palette_css()
    );
    for u in &b.subject.units {
        let _ = write!(h, r#"<div class="unit"><p class="unit-title">{}</p>"#, esc(&u.title));
        for t in &u.topics {
            let status = b.progress.topics.get(&t.id).map(|p| p.status.as_str()).unwrap_or("todo");
            let written = b.topics.iter().any(|x| x.topic.id == t.id);
            let _ = write!(h, r##"<a href="#{id}" data-id="{id}" class="{status}{}">{}</a>"##, if written { "" } else { " missing" }, esc(&t.title), id = esc(&t.id));
        }
        h.push_str("</div>");
    }
    h.push_str(r#"</nav><main id="main">"#);
    let mut figures = serde_json::Map::new();
    for u in &b.subject.units {
        for r in &u.topics {
            match b.topics.iter().find(|t| t.topic.id == r.id) {
                Some(lt) => {
                    topic_html(&mut h, lt, has_sources);
                    if let Some(scene) = &lt.scene {
                        figures.insert(lt.topic.id.clone(), figure_data(scene));
                    }
                }
                None => {
                    let _ = write!(h, r#"<article class="topic" id="{id}" data-title="{t}" hidden><h1>{t}</h1><p class="summary">Not written yet.</p><nav class="pager"><a class="prev"></a><a class="next"></a></nav></article>"#, id = esc(&r.id), t = esc(&r.title));
                }
            }
        }
    }
    let data = serde_json::to_string(&Value::Object(figures)).unwrap_or_else(|_| "{}".into()).replace("</", "<\\/");
    let _ = write!(h, r#"</main></div><script id="figures" type="application/json">{data}</script><script>{JS}{LINE_JS}route();</script></body></html>"#);
    h.push('\n');
    h
}

/// One row of the comparison page: the same topic's figure in the old and the new style.
pub struct CompareItem {
    pub subject: String,
    pub unit: String,
    pub topic: String,
    pub old: SceneManifest,
    pub new: SceneManifest,
    /// What changed, in a few lines (hand-written; generated facts are added after them).
    pub remarks: Vec<String>,
}

/// Facts about what the new figure does differently, read off the two scenes.
fn changes(old: &SceneManifest, new: &SceneManifest) -> Vec<String> {
    use isostudy_core::{AnswerKind, IsoPrimitive};
    let mut out = Vec::new();
    let labels: usize = old.effective_steps().iter().map(|s| s.callouts.len()).sum();
    if labels > 0 {
        out.push(format!("{labels} callout label(s) left the drawing: names now live in the corner read-out and in notes under the stage, each lighting its part on hover."));
    }
    let arrows = new.parts.iter().filter(|p| p.link.is_some() && matches!(p.shape, IsoPrimitive::Arrow { .. })).count();
    if arrows > 0 {
        out.push(format!("{arrows} flow arrow(s) became tracks: tapered strips with dots travelling along them while the figure is on screen."));
    }
    let a = new.answer.clone().unwrap_or_default();
    out.push(match a.kind {
        AnswerKind::Lift => "Answers the pointer: the touched module lifts on a 700 ms ease and its neighbours lean away, staggered by distance; hit-testing uses the rest pose, so nothing flickers.".into(),
        AnswerKind::Field => "Answers the pointer as a field: parts rise on springs with their distance to the pointer, clamped to a set reach.".into(),
    });
    out.push(format!(
        "Rest is composed: modules sit {:.0} % apart with one bright mark{}; ▶ Tour walks every step and touches the parts each step names.",
        a.rest * 100.0,
        a.mark.as_ref().and_then(|m| new.modules.iter().find(|x| &x.id == m)).map(|m| format!(" on “{}”", m.title)).unwrap_or_default()
    ));
    let (po, pn) = (old.parts.len(), new.parts.len());
    if pn != po {
        out.push(format!("Anatomy: {po} → {pn} parts."));
    }
    out
}

/// A page that shows each item's old (solid) figure beside its new (line) figure.
pub fn compare_page(title: &str, intro: &str, items: &[CompareItem]) -> String {
    let mut h = String::new();
    let _ = write!(
        h,
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{t}</title><link rel="icon" href="data:,"><style>{CSS}{}</style></head><body class="cmp">
<header><strong>{t}</strong><button id="theme" aria-label="Toggle theme" style="margin-left:auto">◐</button></header><main><p class="intro">{}</p>"#,
        palette_css(),
        esc(intro),
        t = esc(title)
    );
    let mut figures = serde_json::Map::new();
    for (i, it) in items.iter().enumerate() {
        let mut new = it.new.clone();
        new.style = isostudy_core::Style::Line;
        let mut old = it.old.clone();
        old.style = isostudy_core::Style::Solid;
        let (a, b) = (format!("old-{i}"), format!("new-{i}"));
        figures.insert(a.clone(), figure_json(&old));
        figures.insert(b.clone(), figure_json_line(&new));
        let _ = write!(
            h,
            r#"<section class="pair"><h2>{}</h2><p class="where">{} · {}</p><div class="two"><div><p class="tag">v1 · solid</p><section class="figure-card" data-figure="{a}"></section></div><div><p class="tag">v2 · anatomy + hairline</p><section class="figure-card" data-figure="{b}"></section></div></div><ul class="changes">"#,
            esc(&it.topic),
            esc(&it.subject),
            esc(&it.unit)
        );
        for r in it.remarks.iter().cloned().chain(changes(&old, &new)) {
            let _ = write!(h, "<li>{}</li>", esc(&r));
        }
        h.push_str("</ul></section>");
    }
    let data = serde_json::to_string(&Value::Object(figures)).unwrap_or_else(|_| "{}".into()).replace("</", "<\\/");
    let _ = write!(
        h,
        r#"</main><script id="figures" type="application/json">{data}</script><script>{JS}{LINE_JS}
document.querySelectorAll(".figure-card[data-figure]").forEach(card => {{ const f = FIGURES[card.dataset.figure]; if (!f) return; const fig = f.style === "line" ? new LineFigure(card, f) : new Figure(card, f); card.addEventListener("pointerenter", () => setCurrent(fig)); }});</script></body></html>"#
    );
    h.push('\n');
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_figure_has_geometry_orders_and_modules() {
        let scene: SceneManifest = serde_json::from_str(include_str!("../../isostudy-iso/tests/demo.scene.json")).unwrap();
        let f = figure_json(&scene);
        let n = scene.parts.len();
        assert_eq!(f["parts"].as_array().unwrap().len(), n);
        for st in f["steps"].as_array().unwrap() {
            let visible = st["vis"].as_array().unwrap().iter().filter(|v| **v == json!(1)).count();
            assert_eq!(st["order"].as_array().unwrap().len(), visible, "paint order lists exactly the visible parts");
            assert_eq!(st["off"].as_array().unwrap().len(), n);
        }
        assert!(f["modular"].as_bool().unwrap());
        let mut line = scene.clone();
        line.style = isostudy_core::Style::Line;
        let l = figure_data(&line);
        assert_eq!(l["style"], json!("line"));
        assert_eq!(l["parts"].as_array().unwrap().len(), n);
        for st in l["steps"].as_array().unwrap() {
            assert_eq!(st["mo"].as_array().unwrap().len(), l["modules"].as_array().unwrap().len());
        }
        let page = compare_page("t", "i", &[CompareItem { subject: "s".into(), unit: "u".into(), topic: "x".into(), old: scene.clone(), new: line, remarks: vec![] }]);
        assert!(page.contains("LineFigure") && page.contains("old-0") && page.contains("new-0"));
        assert!(f["modules"].as_array().unwrap().iter().any(|m| m["fixed"] == json!(true)));
    }
}
