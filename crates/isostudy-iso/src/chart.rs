//! 2-D chart layout, shared by the notes page (SVG) and the app (Rune canvas): where the
//! plot sits, the ticks, each series in screen points, the legend and end labels, and the
//! notes. Pure math; colours and text rendering belong to the backends.
//!
//! The marks follow the data-viz method the page uses: 2 px lines, ≥ 8 px markers with a
//! surface ring, columns ≤ 24 px wide with a rounded data end and a square baseline,
//! hairline grid and axes, a legend for two or more series and direct end labels.

use crate::Rect;
use crate::projection::P2;
use isostudy_core::{Chart, NoteKind, SeriesKind};

#[derive(Clone, Debug, PartialEq)]
pub struct SeriesLayout {
    pub name: String,
    /// Categorical slot (0-based, fixed order).
    pub slot: usize,
    pub kind: SeriesKind,
    /// Screen points (lines, markers); bar tops for bars.
    pub pts: Vec<P2>,
    /// Lines: the polyline clipped to the plot, as one or more runs.
    pub runs: Vec<Vec<P2>>,
    /// Bars: screen rectangles (x, y, w, h) from the baseline.
    pub bars: Vec<Rect>,
    /// Where the direct end label sits (left-aligned at this point), if any.
    pub label_at: Option<P2>,
    /// The series' last point, where a leader to a nudged label starts.
    pub end: Option<P2>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NoteLayout {
    pub kind: NoteKind,
    pub at: P2,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChartLayout {
    pub w: f32,
    pub h: f32,
    pub plot: Rect,
    pub xticks: Vec<(f32, String)>,
    pub yticks: Vec<(f32, String)>,
    pub series: Vec<SeriesLayout>,
    pub notes: Vec<NoteLayout>,
    /// Screen y of the value 0 when it is inside the y range (a baseline), else the bottom.
    pub base_y: f32,
    pub legend: bool,
}

/// A short, clean number: at most three significant decimals, no trailing zeros.
pub fn fmt(v: f32) -> String {
    if v.abs() < 1e-6 {
        return "0".into();
    }
    let s = if v.abs() >= 1000.0 { format!("{v:.0}") } else if v.abs() >= 10.0 { format!("{v:.1}") } else { format!("{v:.3}") };
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    s.replace('-', "−")
}

/// About `n` round ticks covering [min, max].
pub fn nice_ticks(min: f32, max: f32, n: usize) -> Vec<f32> {
    let span = (max - min).max(1e-6);
    let raw = span / n.max(1) as f32;
    let mag = 10f32.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * mag).find(|s| span / s <= n as f32 + 0.5).unwrap_or(10.0 * mag);
    let mut v = (min / step).ceil() * step;
    let mut out = Vec::new();
    while v <= max + step * 1e-3 {
        out.push(if v.abs() < step * 1e-4 { 0.0 } else { v });
        v += step;
    }
    out
}

fn inside(p: P2, r: Rect) -> bool {
    p[0] >= r.x - 0.5 && p[0] <= r.x + r.w + 0.5 && p[1] >= r.y - 0.5 && p[1] <= r.y + r.h + 0.5
}

/// A polyline cut to a rectangle (Liang–Barsky per segment), as the runs that stay inside.
pub fn clip_runs(pts: &[P2], r: Rect) -> Vec<Vec<P2>> {
    let mut runs: Vec<Vec<P2>> = Vec::new();
    let mut cur: Vec<P2> = Vec::new();
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        let mut keep = true;
        for (p, q) in [(-dx, a[0] - r.x), (dx, r.x + r.w - a[0]), (-dy, a[1] - r.y), (dy, r.y + r.h - a[1])] {
            if p.abs() < 1e-9 {
                if q < 0.0 {
                    keep = false;
                    break;
                }
            } else {
                let t = q / p;
                if p < 0.0 { t0 = t0.max(t) } else { t1 = t1.min(t) }
            }
        }
        if !keep || t0 > t1 {
            if cur.len() > 1 {
                runs.push(std::mem::take(&mut cur));
            }
            cur.clear();
            continue;
        }
        let pa = [a[0] + dx * t0, a[1] + dy * t0];
        let pb = [a[0] + dx * t1, a[1] + dy * t1];
        if cur.last().is_none_or(|l: &P2| (l[0] - pa[0]).abs() > 0.01 || (l[1] - pa[1]).abs() > 0.01) {
            if cur.len() > 1 {
                runs.push(std::mem::take(&mut cur));
            }
            cur = vec![pa];
        }
        cur.push(pb);
        if t1 < 1.0 {
            runs.push(std::mem::take(&mut cur));
        }
    }
    if cur.len() > 1 {
        runs.push(cur);
    }
    runs
}

pub fn layout(c: &Chart, w: f32, h: f32) -> ChartLayout {
    let legend = c.series.len() > 1;
    let lines = c.series.iter().filter(|s| s.kind == SeriesKind::Line).count();
    let longest = c.series.iter().filter(|s| s.kind == SeriesKind::Line).map(|s| s.name.chars().count()).max().unwrap_or(0) as f32;
    let right = if lines > 1 { (longest * 6.6 + 18.0).clamp(60.0, 190.0) } else { 18.0 };
    let top = if legend { 34.0 } else { 14.0 };
    let plot = Rect { x: 54.0, y: top, w: (w - 54.0 - right).max(40.0), h: (h - top - 46.0).max(40.0) };
    let sx = |x: f32| plot.x + (x - c.x.min) / (c.x.max - c.x.min) * plot.w;
    let sy = |y: f32| plot.y + plot.h - (y - c.y.min) / (c.y.max - c.y.min) * plot.h;
    let ticks = |a: &isostudy_core::ChartAxis, n| -> Vec<(f32, String)> {
        if a.ticks.is_empty() {
            nice_ticks(a.min, a.max, n).into_iter().map(|v| (v, fmt(v))).collect()
        } else {
            a.ticks.iter().enumerate().map(|(i, v)| (*v, a.tick_labels.get(i).cloned().unwrap_or_else(|| fmt(*v)))).collect()
        }
    };
    let xticks = ticks(&c.x, 6).into_iter().map(|(v, s)| (sx(v), s)).collect();
    let yticks = ticks(&c.y, 5).into_iter().map(|(v, s)| (sy(v), s)).collect();
    let base_y = if c.y.min <= 0.0 && c.y.max >= 0.0 { sy(0.0) } else { plot.y + plot.h };
    let bar_series: Vec<usize> = c.series.iter().enumerate().filter(|(_, s)| s.kind == SeriesKind::Bars).map(|(i, _)| i).collect();
    let mut series: Vec<SeriesLayout> = c
        .series
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let pts: Vec<P2> = s.points.iter().map(|p| [sx(p[0]), sy(p[1])]).collect();
            let mut bars = Vec::new();
            if s.kind == SeriesKind::Bars {
                // Bars share each x slot side by side, ≤ 24 px each, with a 2 px gap.
                let k = bar_series.iter().position(|j| *j == i).unwrap_or(0) as f32;
                let nb = bar_series.len() as f32;
                let xs: Vec<f32> = s.points.iter().map(|p| sx(p[0])).collect();
                let pitch = xs.windows(2).map(|w| (w[1] - w[0]).abs()).fold(plot.w, f32::min);
                let bw = ((pitch * 0.7 - 2.0 * (nb - 1.0)) / nb).clamp(4.0, 24.0);
                for (j, p) in s.points.iter().enumerate() {
                    let x = xs[j] - (nb * bw + (nb - 1.0) * 2.0) / 2.0 + k * (bw + 2.0);
                    let (y0, y1) = (base_y, sy(p[1]));
                    bars.push(Rect { x, y: y0.min(y1), w: bw, h: (y1 - y0).abs() });
                }
            }
            let runs = if s.kind == SeriesKind::Line { clip_runs(&pts, plot) } else { vec![] };
            let pts: Vec<P2> = if s.kind == SeriesKind::Points { pts.into_iter().filter(|p| inside(*p, plot)).collect() } else { pts };
            let end = runs.last().and_then(|r| r.last()).copied();
            SeriesLayout { name: s.name.clone(), slot: i, kind: s.kind, pts, runs, bars, label_at: None, end }
        })
        .collect();
    // Direct end labels for lines (2+ lines): at each line's end, pushed apart to 14 px.
    if lines > 1 {
        let mut ends: Vec<(usize, f32)> = series.iter().enumerate().filter_map(|(i, s)| s.end.map(|e| (i, e[1]))).collect();
        ends.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut last = f32::NEG_INFINITY;
        for (i, y) in ends {
            let y = y.max(last + 14.0).min(plot.y + plot.h);
            last = y;
            series[i].label_at = Some([plot.x + plot.w + 10.0, y]);
        }
    }
    let notes = c
        .notes
        .iter()
        .map(|n| NoteLayout {
            kind: n.kind,
            at: match n.kind {
                NoteKind::Point => [sx(n.at[0]), sy(n.at[1])],
                NoteKind::Vline => [sx(n.at[0]), plot.y],
                NoteKind::Hline => [plot.x + plot.w, sy(n.at[1])],
            },
            text: n.text.clone(),
        })
        .collect();
    ChartLayout { w, h, plot, xticks, yticks, series, notes, base_y, legend }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isostudy_core::{ChartAxis, ChartSeries};

    fn axis(min: f32, max: f32) -> ChartAxis {
        ChartAxis { label: "a".into(), min, max, ticks: vec![], tick_labels: vec![] }
    }

    #[test]
    fn sigmoid_spans_the_plot_and_ticks_are_round() {
        let pts: Vec<[f32; 2]> = (0..=40).map(|i| { let x = -6.0 + i as f32 * 0.3; [x, 1.0 / (1.0 + (-x).exp())] }).collect();
        let c = Chart { title: "σ".into(), caption: String::new(), x: axis(-6.0, 6.0), y: axis(0.0, 1.0), series: vec![ChartSeries { name: "σ".into(), kind: SeriesKind::Line, points: pts }], notes: vec![] };
        let l = layout(&c, 640.0, 300.0);
        let p = &l.series[0].pts;
        assert!((p[0][0] - l.plot.x).abs() < 0.5 && (p[40][0] - (l.plot.x + l.plot.w)).abs() < 0.5);
        assert!(p[0][1] > p[40][1], "rising curve goes up the screen");
        assert_eq!(nice_ticks(0.0, 1.0, 5), vec![0.0, 0.2, 0.4, 0.6, 0.8, 1.0].into_iter().map(|v: f32| v).collect::<Vec<_>>().iter().map(|v| (v * 10.0).round() / 10.0).collect::<Vec<_>>());
        assert_eq!(fmt(0.5), "0.5");
        assert_eq!(fmt(-2.0), "−2");
        assert!(!l.legend);
    }
}
