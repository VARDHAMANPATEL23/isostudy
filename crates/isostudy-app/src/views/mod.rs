//! Rune views. `view` is the app's single `AppSpec::view`; each module draws one region.

pub mod citation_pane;
pub mod dashboard;
pub mod chart;
pub mod iso_canvas;
pub mod study_layout;

use crate::state::State;
use rune::tok::{self, TextStyle};
use rune::{Color, Cx, El, Key, KeyEvent, Tx, col, el, row, text};

pub const H1: TextStyle = TextStyle::new(22.0, 650.0);
pub const H2: TextStyle = TextStyle::new(16.0, 600.0);
pub const H3: TextStyle = TextStyle::new(14.0, 600.0);
pub const BODY: TextStyle = TextStyle::new(14.5, 400.0).lh(22.0);
pub const SMALL: TextStyle = TextStyle::new(12.0, 450.0);
pub const LABEL: TextStyle = TextStyle::new(12.5, 550.0);

/// Theme tokens for one frame.
#[derive(Clone, Copy)]
pub struct Ui {
    pub dark: bool,
    pub t: tok::Theme,
    pub accent: Color,
}

impl Ui {
    pub fn new(dark: bool) -> Self {
        Self { dark, t: tok::theme(dark), accent: tok::accent(0, dark) }
    }
}

/// sRGB bytes → Rune's linear colour.
pub fn srgb([r, g, b]: [u8; 3]) -> Color {
    use isostudy_iso::palette::linear;
    Color { r: linear(r), g: linear(g), b: linear(b), a: 1.0 }
}

pub fn button(key: impl Into<String>, label: &str, ui: &Ui, f: impl Fn(&mut State) + 'static) -> El {
    el().key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .h(30.0)
        .px(12.0)
        .center()
        .radius(8.0)
        .fill(ui.t.control_off)
        .hover(ui.t.hover)
        .child(text(label.to_string()).font(LABEL).color(ui.t.text))
        .on_press(f)
}

pub fn disabled_button(key: impl Into<String>, label: &str, ui: &Ui) -> El {
    el().key(key)
        .h(30.0)
        .px(12.0)
        .center()
        .radius(8.0)
        .fill(ui.t.control_off)
        .opacity(0.4)
        .child(text(label.to_string()).font(LABEL).color(ui.t.text_secondary))
}

fn top_bar(s: &State, ui: &Ui) -> El {
    let mut crumbs = row().gap(8.0).center_y().grow(1.0).child(
        el().key("home")
            .role("button")
            .label("Dashboard")
            .child(text("isostudy").font(H3).color(ui.t.text))
            .on_press(|s: &mut State| s.go(crate::router::Route::dashboard())),
    );
    if let Some(sub) = s.subject() {
        crumbs = crumbs.child(text("/").font(H3).color(ui.t.text_secondary)).child(
            text(sub.title().to_string()).font(H3).color(ui.t.text_secondary),
        );
    }
    let mut bar = row().key("top-bar").w_full().h(48.0).px(16.0).gap(8.0).center_y().fill(ui.t.card).child(crumbs);
    if !s.route.is_dashboard() {
        bar = bar
            .child(button("toggle-sidebar", if s.sidebar_open { "Hide topics" } else { "Topics" }, ui, |s| {
                s.sidebar_open = !s.sidebar_open
            }))
            .child(button("toggle-cites", if s.cite_pane_open { "Hide sources" } else { "Sources" }, ui, |s| {
                s.cite_pane_open = !s.cite_pane_open
            }));
    }
    let dark = ui.dark;
    bar.child(button("theme", if dark { "Light" } else { "Dark" }, ui, move |s| s.dark = Some(!dark)))
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = s.dark.unwrap_or_else(|| cx.system_dark());
    let ui = Ui::new(dark);
    let body = if s.route.is_dashboard() || s.subject().is_none() {
        dashboard::view(s, &ui)
    } else {
        study_layout::view(s, &ui)
    };
    col().w_full().h_full().fill(ui.t.bg).child(top_bar(s, &ui)).child(body.grow(1.0).shrink())
}

/// `AppSpec::poll`: advances the scene clock and keeps frames coming while a step moves.
pub fn poll(s: &mut State, now: f64, tx: &mut Tx) -> bool {
    let moving = s.tick(now);
    if moving {
        tx.wake_after(std::time::Duration::from_millis(16));
    }
    moving
}

/// Keys: ←/→ scene steps, Space play/pause, E explode/assemble, Esc re-dock,
/// [ / ] previous/next topic.
pub fn on_key(s: &mut State, e: &KeyEvent, _tx: &mut Tx) -> bool {
    if s.topic().is_none() {
        return false;
    }
    match &e.key {
        Key::Right => s.next_step(),
        Key::Left => s.prev_step(),
        Key::Text(t) if t == " " => s.toggle_autoplay(),
        Key::Text(t) if t == "e" || t == "E" => s.toggle_explode(),
        Key::Escape if s.pulled.is_some() => s.redock(),
        Key::Text(t) if t == "]" => s.next_topic(),
        Key::Text(t) if t == "[" => s.prev_topic(),
        _ => return false,
    }
    true
}
