//! A 2-D chart in the app: the same layout as the notes page (`isostudy_iso::chart`), painted
//! as one Rune vector shape with text laid over it. Hairline grid, 2 px lines, ≥ 8 px markers,
//! columns ≤ 24 px, a legend for two or more series and direct end labels.

use super::{LABEL, SMALL, Ui, srgb};
use isostudy_core::{Chart, NoteKind, SeriesKind};
use isostudy_iso::chart::layout;
use rune::{El, LineCap, Shape, canvas, col, el, text};

const W: f32 = 680.0;
const H: f32 = 300.0;

fn hex(s: &str) -> [u8; 3] {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

fn disc(c: [f32; 2], r: f32) -> Vec<[f32; 2]> {
    (0..16).map(|i| { let t = i as f32 / 16.0 * std::f32::consts::TAU; [c[0] + r * t.cos(), c[1] + r * t.sin()] }).collect()
}

pub fn view(key: String, c: &Chart, ui: &Ui) -> El {
    let l = layout(c, W, H);
    let (surf, grid, axis, ink2, mute, slots) = if ui.dark {
        ("#1a1a19", "#2c2c2a", "#383835", "#c3c2b7", "#898781", ["#3987e5", "#d95926", "#199e70", "#c98500"])
    } else {
        ("#fcfcfb", "#e1e0d9", "#c3c2b7", "#52514e", "#898781", ["#2a78d6", "#eb6834", "#1baf7a", "#eda100"])
    };
    let mut sh = Shape::new();
    for (y, _) in &l.yticks {
        sh = sh.line([l.plot.x, *y], [l.plot.x + l.plot.w, *y], 1.0, LineCap::Butt, srgb(hex(grid)));
    }
    sh = sh
        .line([l.plot.x, l.base_y], [l.plot.x + l.plot.w, l.base_y], 1.0, LineCap::Butt, srgb(hex(axis)))
        .line([l.plot.x, l.plot.y], [l.plot.x, l.plot.y + l.plot.h], 1.0, LineCap::Butt, srgb(hex(axis)));
    for n in &l.notes {
        match n.kind {
            NoteKind::Vline => sh = sh.line(n.at, [n.at[0], l.plot.y + l.plot.h], 1.0, LineCap::Butt, srgb(hex(mute))),
            NoteKind::Hline => sh = sh.line([l.plot.x, n.at[1]], n.at, 1.0, LineCap::Butt, srgb(hex(mute))),
            NoteKind::Point => {}
        }
    }
    for s in &l.series {
        let col = srgb(hex(slots[s.slot.min(3)]));
        match s.kind {
            SeriesKind::Line => {
                for r in &s.runs {
                    sh = sh.stroke(r.clone(), 2.0, col);
                }
            }
            SeriesKind::Points => {
                for p in &s.pts {
                    sh = sh.fill(disc(*p, 6.0), srgb(hex(surf))).fill(disc(*p, 4.0), col);
                }
            }
            SeriesKind::Bars => {
                for b in &s.bars {
                    sh = sh.fill(vec![[b.x, b.y], [b.x + b.w, b.y], [b.x + b.w, b.y + b.h], [b.x, b.y + b.h]], col);
                }
            }
        }
        if let (Some(at), Some(end)) = (s.label_at, s.end)
            && ((at[1] - end[1]).abs() > 2.0 || at[0] - end[0] > 12.0)
        {
            sh = sh.line([end[0] + 3.0, end[1]], [at[0] - 3.0, at[1]], 1.0, LineCap::Butt, srgb(hex(mute)));
        }
    }
    for n in l.notes.iter().filter(|n| n.kind == NoteKind::Point) {
        let ring: Vec<[f32; 2]> = disc(n.at, 5.0).into_iter().chain(std::iter::once([n.at[0] + 5.0, n.at[1]])).collect();
        sh = sh.stroke(ring, 1.5, ui.t.text);
    }
    let mut stage = el().size(W, H).child(canvas(sh.view_box(W, H)).size(W, H).absolute(0.0, 0.0));
    let t = |s: &str, x: f32, y: f32, c: [u8; 3]| text(s.to_string()).font(LABEL).color(srgb(c)).absolute(x, y);
    for (x, s) in &l.xticks {
        stage = stage.child(t(s, x - s.chars().count() as f32 * 3.2, l.plot.y + l.plot.h + 6.0, hex(mute)));
    }
    for (y, s) in &l.yticks {
        stage = stage.child(t(s, l.plot.x - 8.0 - s.chars().count() as f32 * 6.4, y - 7.0, hex(mute)));
    }
    stage = stage.child(t(&c.x.label, l.plot.x + l.plot.w / 2.0 - c.x.label.chars().count() as f32 * 3.2, H - 18.0, hex(ink2)));
    stage = stage.child(t(&c.y.label, 2.0, l.plot.y - 12.0, hex(ink2)));
    for s in &l.series {
        if let Some(at) = s.label_at {
            stage = stage.child(t(&s.name, at[0], at[1] - 7.0, hex(ink2)));
        }
    }
    if l.legend {
        let mut x = l.plot.x;
        let mut keys = Shape::new();
        for s in &l.series {
            keys = keys.line([x, 15.0], [x + 14.0, 15.0], 2.0, LineCap::Round, srgb(hex(slots[s.slot.min(3)])));
            stage = stage.child(t(&s.name, x + 19.0, 8.0, hex(ink2)));
            x += 30.0 + s.name.chars().count() as f32 * 6.4;
        }
        stage = stage.child(canvas(keys.view_box(W, H)).size(W, H).absolute(0.0, 0.0));
    }
    for n in &l.notes {
        let (x, y) = match n.kind {
            NoteKind::Point => (n.at[0] + 9.0, n.at[1] - 18.0),
            NoteKind::Vline => (n.at[0] + 4.0, l.plot.y),
            NoteKind::Hline => (n.at[0] - n.text.chars().count() as f32 * 6.2 - 4.0, n.at[1] - 16.0),
        };
        stage = stage.child(t(&n.text, x, y, hex(ink2)));
    }
    let mut card = col().key(key).w_full().gap(6.0).padding(12.0).radius(12.0).fill(srgb(hex(surf)))
        .child(text(c.title.clone()).font(SMALL).color(ui.t.text))
        .child(stage);
    if !c.caption.is_empty() {
        card = card.child(text(c.caption.clone()).font(SMALL).color(ui.t.text_secondary).wrap().w_full());
    }
    card
}
